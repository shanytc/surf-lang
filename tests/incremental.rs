//! A program built again after a change (see `surf_lang::incremental`) must do what it does when it's all built from
//! the start: changes made one after another to a program written for it, and random ones to the test programs, at
//! every level.
#![cfg(windows)]

mod common;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const LEVELS: [&str; 5] = ["-O0", "-O1", "-O2", "-O3", "-Os"];

/// Build `source` as `exe`: whether it could be, and what the compiler said.
fn build(source: &Path, exe: &Path, level: &str, clean: bool) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_surf"));
    // (a small program has no record unless it's asked for)
    command.env("SURF_RECORD", "1").env_remove("SURF_TIMES").args(clean.then_some("--clean")).arg(level).arg("-o").arg(exe).arg(source);
    let built = command.current_dir(source.parent().unwrap()).output().unwrap();
    (built.status.success(), String::from_utf8_lossy(&built.stderr).into_owned())
}

/// Run `exe`, but for no longer than a few seconds.
fn run(exe: &Path) -> Option<Output> {
    use std::process::Stdio;
    let mut child = Command::new(exe).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let read = |from: &mut dyn std::io::Read| {
        let mut all = Vec::new();
        from.read_to_end(&mut all).unwrap();
        all
    };
    std::thread::scope(|s| {
        let (out, err) = (s.spawn(move || read(&mut out)), s.spawn(move || read(&mut err)));
        let begun = std::time::Instant::now();
        let status = loop {
            match child.try_wait().unwrap() {
                Some(status) => break Some(status),
                None if begun.elapsed().as_secs() >= 10 => {
                    child.kill().unwrap();
                    child.wait().unwrap();
                    break None;
                }
                None => std::thread::sleep(std::time::Duration::from_millis(2)),
            }
        };
        let (stdout, stderr) = (out.join().unwrap(), err.join().unwrap());
        status.map(|status| Output { status, stdout, stderr })
    })
}

fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("incremental").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Build `text`, the program in `dir` changed, again and from the start: whether only what changed was made; or how
/// the two differ. None if it's no program.
fn changed(dir: &Path, name: &str, text: &str, level: &str) -> Result<Option<bool>, String> {
    let (source, again, clean) = (dir.join(name), dir.join("again.exe"), dir.join("clean.exe"));
    std::fs::write(&source, text).unwrap();
    let ((good, said), (wanted, _)) = (build(&source, &again, level, false), build(&source, &clean, level, true));
    if good != wanted {
        return Err(format!("built from the start: {wanted}, again: {good}\n{said}"));
    }
    if !good {
        return Ok(None);
    }
    let (Some(ran), Some(wanted)) = (run(&again), run(&clean)) else { return Ok(None) };
    if ran != wanted {
        let text = |o: &Output| format!("{}: {}{}", o.status, String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        return Err(format!("{said}\n{}", common::diff_report(&text(&wanted), &text(&ran))));
    }
    Ok(Some(said.contains("made again")))
}

const PROGRAM: &str = r#"fn bump(x: int) -> int {
    return x + 1;
}
fn half(x: int) -> int {
    let t = 0;
    for i in 0..x { if i % 2 == 0 { t += bump(i); } }
    return t;
}
fn dead(x: int) -> int {
    let t = 7;
    for i in 0..x { t = t * 3 + i; if t > 1000 { t -= 990; } }
    return t;
}
fn work(x: int) -> int {
    return x * 3;
}
fn rec(n: int) -> int {
    if n < 2 { return n; }
    return rec(n - 1) + rec(n - 2) + work(n);
}
fn at(i: int) -> int {
    let few = [3, 1, 4, 1, 5];
    return few[i];
}
fn say(name: string) -> string {
    return f"{name}, {work(2)}!";
}
fn main() {
    print(work(5), half(9), rec(9), at(2));
    print(say("one"), 1.5);
}
"#;

/// Changes, each made to what the ones before left.
const CHANGES: [&[(&str, &str)]; 7] = [
    &[("return x * 3;", "return bump(x) * 3;"), ("return x + 1;", "return x + 10;")],
    &[("return x * 3;", "return dead(x) * 3;"), ("let t = 7;", "let t = 5;"), ("t * 3 + i", "t * 3 + bump(i)"), ("return x + 1;", "return x + 4;")],
    &[("return x * 3;", "return half(x) * 3;"), ("let t = 0;", "let t = 2;"), ("return x + 1;", "return x - 4;")],
    &[("return x + 1;", "return x + 6 * x * x;"), ("work(n)", "bump(n)"), ("return x + 6", "return x + 5")],
    &[("work(5)", "dead(5)"), ("let t = 7;", "let t = 5;"), ("dead(5)", "half(5)"), ("let t = 5;", "let t = 6;"), ("half(5)", "dead(5)")],
    &[("return x * 3;", "let f = |a| bump(a) + 2; return f(x);"), ("return x + 1;", "return x + 11;"), ("a) + 2", "a) + 3")],
    // (a check that fails, in a function changed and in another after it)
    &[("at(2)", "at(4)"), ("4, 1, 5]", "4, 1]"), ("3, 1,", "3, 2,"), ("{name}, ", "dear {name}: "), ("at(4)", "at(1)"), ("1.5", "1.25")],
];

#[test]
fn changes_one_after_another() {
    let jobs: Vec<(&str, usize)> = LEVELS.iter().flat_map(|level| (0..CHANGES.len()).map(move |n| (*level, n))).collect();
    let results = common::parallel_map(&jobs, |(level, n)| {
        let dir = folder(&format!("steps{level}-{n}"));
        let mut text = PROGRAM.to_string();
        std::fs::write(dir.join("p.sf"), &text).unwrap();
        let (good, said) = build(&dir.join("p.sf"), &dir.join("again.exe"), level, true);
        assert!(good, "{said}");
        let mut again = 0;
        for (from, to) in CHANGES[*n] {
            assert!(text.contains(from), "{from}");
            text = text.replacen(from, to, 1);
            match changed(&dir, "p.sf", &text, level) {
                Ok(made) => again += usize::from(made.expect("a program")),
                Err(why) => panic!("{level}: `{from}` to `{to}`: {why}"),
            }
        }
        again
    });
    // (where it can't be told what a change does, all is built: that must stay seldom)
    let (again, all) = (results.iter().sum::<usize>(), jobs.iter().map(|(_, n)| CHANGES[*n].len()).sum::<usize>());
    assert!(again * 10 >= all * 8, "only {again} of {all} changes didn't build it all");
}

/// A function whose types aren't written and are a list's, a set's or a text's: what calls it is made again alone, and
/// knows them.
#[test]
fn types_that_are_not_written() {
    let functions = [
        "def made(n):\n    return [x + 1 for x in range(n)]\n",
        "def made(n) -> list[int]:\n    return [x + 1 for x in range(n)]\n",
        "def made(n):\n    return set(x % 3 for x in range(n))\n",
        "def made(n):\n    return \"a\" * n\n",
        "def made(n):\n    return n * 0.5\n",
        "class Dice:\n    def __init__(self, seed):\n        self.at = seed\n    def roll(self, n):\n        return [self.at * x for x in range(n)]\n\ndef made(n):\n    return Dice(n).roll(3)\n",
    ];
    let jobs: Vec<(usize, &str)> = (0..functions.len()).flat_map(|n| LEVELS.iter().map(move |level| (n, *level))).collect();
    let made = common::parallel_map(&jobs, |(n, level)| {
        let dir = folder(&format!("unwritten{level}-{n}"));
        let text = |k: i32| format!("{}\ndef main():\n    print(made({k}))\n    print(made({k}), \" \", {k})\n", functions[*n]);
        std::fs::write(dir.join("p.sf"), text(4)).unwrap();
        let (good, said) = build(&dir.join("p.sf"), &dir.join("again.exe"), level, true);
        assert!(good, "{said}");
        match changed(&dir, "p.sf", &text(5), level) {
            Ok(made) => made.expect("a program"),
            Err(why) => panic!("{level}: {}: {why}", functions[*n]),
        }
    });
    // (at -O0, where nothing is put in place of a call, none needs all of it)
    let whole: Vec<&(usize, &str)> = jobs.iter().zip(&made).filter(|((_, level), made)| *level == "-O0" && !**made).map(|(job, _)| job).collect();
    assert!(whole.is_empty(), "built from the start: {whole:?}");
}

/// A program's arrays and texts that nothing writes to are in its fixed part: a change that writes to one, or that lets a
/// text be written to through a pointer to bytes, moves them.
#[test]
fn what_was_only_read_is_written_to() {
    const PROGRAM: &str = "let sizes = [3, 1, 4, 1, 5];\nlet shades = [9, 8, 7];\nfn sum() -> int {\n    let t = 0;\n    for i in 0..5 { t += sizes[i] * shades[i % 3]; }\n    return t;\n}\n\
        fn change(k: int) -> int {\n    return k + 1;\n}\nfn name(k: int) -> string {\n    return k > 3 ? \"a text longer than seven\" : \"few\";\n}\n\
        fn main() {\n    print(sum(), \" \", change(2), \" \", name(4), \" \", name(1));\n    print(sum());\n}\n";
    const CHANGES: [&[(&str, &str)]; 3] = [
        &[("return k + 1;", "sizes[k] = 50; return k + 1;"), ("sizes[k] = 50;", "sizes[k] += 5;"), ("sizes[k] += 5;", "shades[1] = k;"), ("shades[1] = k;", "")],
        &[("return k + 1;", "let p = &shades[0]; p[k] = 60; return k + 1;"), ("p[k] = 60;", "p[0] = 6;"), ("p[0] = 6;", "")],
        &[("return k + 1;", "let p: *u8 = \"some letters here\" as *u8; p[k] = 74u8; printf(\"%s\\n\", p); return k + 1;"), ("p[k]", "p[k - 1]"), ("p[k - 1] = 74u8;", "")],
    ];
    let jobs: Vec<(&str, usize)> = LEVELS.iter().flat_map(|level| (0..CHANGES.len()).map(move |n| (*level, n))).collect();
    common::parallel_map(&jobs, |(level, n)| {
        let dir = folder(&format!("fixed{level}-{n}"));
        let mut text = PROGRAM.to_string();
        std::fs::write(dir.join("p.sf"), &text).unwrap();
        let (good, said) = build(&dir.join("p.sf"), &dir.join("again.exe"), level, true);
        assert!(good, "{said}");
        for (from, to) in CHANGES[*n] {
            assert!(text.contains(from), "{from}");
            text = text.replacen(from, to, 1);
            if let Err(why) = changed(&dir, "p.sf", &text, level).map(|made| made.expect("a program")) {
                panic!("{level}: `{from}` to `{to}`: {why}");
            }
        }
    });
}

/// Numbers that look random, the same each time.
struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

/// Another program than `text`: a number in a function, or a `+` or `-`, is another. (Not in a loop's head: it may
/// never end. Nor the 0 that ends a text, `line[10] = 0`: it would be read past its end.)
fn edited(text: &str, random: &mut Random) -> Option<String> {
    let mut places: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let inside = line.starts_with("    ") && !["for", "while", "\"", "//", "case", "do", "] = 0;"].iter().any(|w| line.contains(w));
        let bytes = line.as_bytes();
        for i in 1..bytes.len().saturating_sub(1) {
            if !inside {
                break;
            }
            let word = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'\'' | b'"' | b'%');
            if bytes[i].is_ascii_digit() && !word(bytes[i - 1]) && !word(bytes[i + 1]) || matches!(bytes[i], b'+' | b'-') && bytes[i - 1] == b' ' && bytes[i + 1] == b' ' {
                places.push((at + i, i));
            }
        }
        at += line.len();
    }
    let (at, _) = *places.get(random.below(places.len().max(1)))?;
    let new = match text.as_bytes()[at] {
        b'+' => "-".to_string(),
        b'-' => "+".to_string(),
        digit => (digit - b'0' + 1).to_string(),
    };
    Some(format!("{}{new}{}", &text[..at], &text[at + 1..]))
}

#[test]
fn random_changes_to_the_test_programs() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases");
    let mut programs: Vec<(String, String)> = std::fs::read_dir(cases)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|f| f.extension().is_some_and(|e| e == "sf"))
        .map(|f| (f.file_stem().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&f).unwrap()))
        // (a change to one that uses pointers may have it read what isn't its own, which gives anything; one that uses
        // threads or the time may do another thing each time)
        .filter(|(_, text)| !["*)", " *", "&", "alloc", "->next", "thread", "Atomic", "clock", "time"].iter().any(|word| text.lines().any(|l| !l.trim_start().starts_with("//") && l.contains(word) && (*word != " *" || l.split(" *").skip(1).any(|r| r.starts_with(|c: char| c.is_alphabetic()))))))
        .collect();
    programs.sort();
    assert!(programs.len() > 20, "only {} programs", programs.len());
    let jobs: Vec<(usize, &str)> = (0..programs.len()).flat_map(|p| [LEVELS[p % 5], LEVELS[(p + 2) % 5]].map(|level| (p, level))).collect();
    let results = common::parallel_map(&jobs, |(p, level)| {
        let (name, text) = &programs[*p];
        let dir = folder(&format!("{name}{level}"));
        let file = format!("{name}.sf");
        std::fs::write(dir.join(&file), text).unwrap();
        if !build(&dir.join(&file), &dir.join("again.exe"), level, true).0 {
            return Ok((0, 0));
        }
        let mut random = Random(*p as u64 * 5 + level.len() as u64);
        let (mut text, mut again, mut all) = (text.clone(), 0, 0);
        for _ in 0..3 {
            let Some(next) = edited(&text, &mut random) else { break };
            match changed(&dir, &file, &next, level) {
                Ok(Some(made)) => (again, all, text) = (again + usize::from(made), all + 1, next),
                Ok(None) => {}
                Err(why) => return Err(format!("{name} {level} ({}): {why}", dir.display())),
            }
        }
        Ok((again, all))
    });
    let wrong: Vec<&String> = results.iter().filter_map(|r| r.as_ref().err()).collect();
    assert!(wrong.is_empty(), "{} programs built again differ:\n{}", wrong.len(), wrong.iter().map(|w| w.as_str()).collect::<Vec<_>>().join("\n"));
    let (again, all) = results.iter().flatten().fold((0, 0), |sum, r| (sum.0 + r.0, sum.1 + r.1));
    assert!(again * 10 >= all * 8, "only {again} of {all} changes didn't build it all");
}

/// `--clean` builds all of it, and a program that didn't change isn't built.
#[test]
fn clean_and_unchanged() {
    let dir = folder("clean");
    let (source, exe) = (dir.join("p.sf"), dir.join("again.exe"));
    std::fs::write(&source, PROGRAM).unwrap();
    assert!(build(&source, &exe, "-O2", true).0);
    let (_, said) = build(&source, &exe, "-O2", false);
    assert!(said.contains("nothing changed"), "{said}");
    let (_, said) = build(&source, &exe, "-O2", true);
    assert!(!said.contains("nothing changed") && !said.contains("made again"), "{said}");
    // (another level is another program; and one that isn't there is built, whatever the record says)
    let (_, said) = build(&source, &exe, "-O1", false);
    assert!(!said.contains("nothing changed") && !said.contains("made again"), "{said}");
    std::fs::remove_file(&exe).unwrap();
    assert!(build(&source, &exe, "-O1", false).0 && exe.exists());
}
