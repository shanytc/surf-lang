//! A program big enough that its code is made on several threads and assembled in parts (see
//! `toolchain::code_parts`): it must do what it says, and stop where a check fails in any part.

use std::fmt::Write;
use std::path::Path;
use std::process::Command;

const FUNCTIONS: i64 = 4000;

fn program() -> String {
    let mut s = String::from("let calls: int = 0;\n");
    for n in 0..FUNCTIONS {
        let loops = "for i in 0..3 { held[i] += x ^ i; }";
        match n % 50 {
            // (a lambda that changes a variable of the function's: its part is read in order)
            30 => writeln!(s, "fn step{n}(x: int, at: int) -> int {{\n    let held = [{n}, 2, 3, x];\n    calls += 1;\n    {loops}\n    let more = 10;\n    let add = |k: int| {{ more += k; }};\n    add(x);\n    held[0] += more - 10 - x;\n    return held[at] + held[3];\n}}"),
            // (an indented function, which goes on after the braces in it)
            8 if n % 1000 == 8 => writeln!(s, "def step{n}(x: int, at: int) -> int:\n    let held = [{n}, 2, 3, x]\n    calls += 1\n    {loops}\n    return held[at] + held[3]"),
            _ => writeln!(s, "fn step{n}(x: int, at: int) -> int {{\n    let held = [{n}, 2, 3, x];\n    calls += 1;\n    {loops}\n    if x == -1 {{ print(\"step {n}\"); }}\n    return held[at] + held[3];\n}}"),
        }
        .unwrap();
        // (and something else than functions between them)
        if n % 1000 == 8 {
            writeln!(s, "let after{n}: int = {n};").unwrap();
        }
    }
    s.push_str("fn main() {\n    let total: i64 = 0;\n");
    for n in 0..FUNCTIONS {
        writeln!(s, "    total += step{n}({}, total % 4 as i64 as int);", n % 17).unwrap();
    }
    write!(s, "    print(total, calls);\n    print(step{}(1, calls));\n}}\n", FUNCTIONS - 1).unwrap();
    s
}

fn expected() -> i64 {
    (0..FUNCTIONS).fold(0, |total, n| {
        let x = n % 17;
        let held = [n + x, 2 + (x ^ 1), 3 + (x ^ 2), x];
        total + held[(total % 4) as usize] + x
    })
}

#[test]
fn a_program_in_parts_works() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("big_programs");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("big.sf");
    std::fs::write(&source, program()).unwrap();
    for level in ["-O0", "-O3"] {
        let exe = dir.join(format!("big{level}{}", std::env::consts::EXE_SUFFIX));
        let built = Command::new(env!("CARGO_BIN_EXE_surf")).arg(level).arg("-o").arg(&exe).arg(&source).output().unwrap();
        let told = String::from_utf8_lossy(&built.stderr);
        if told.contains("not found") && std::env::var_os("SURF_REQUIRE_ALL").is_none() {
            eprintln!("skipped: {told}");
            return;
        }
        assert!(built.status.success(), "{level}: {told}");
        let ran = Command::new(&exe).output().unwrap();
        let (out, err) = (String::from_utf8_lossy(&ran.stdout), String::from_utf8_lossy(&ran.stderr));
        assert_eq!(out.lines().next(), Some(format!("{}{FUNCTIONS}", expected()).as_str()), "{level}: {err}");
        assert!(!ran.status.success() && (out.to_string() + &err).contains("out of range"), "{level}: {out}{err}");
        let left = std::fs::read_dir(&dir).unwrap().filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().contains(".part")).count();
        assert_eq!(left, 0, "{level}: the parts' files are left");
    }
}

/// One that calls none of the runtime's functions: its parts still know each other's functions, texts and numbers, and the flag
/// that says what the processor can do, which loops in vector registers ask.
#[test]
fn a_program_without_the_runtime_works_in_parts() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("big_without");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("big.sf");
    let functions = 600;
    let mut s = String::new();
    for n in 0..functions {
        writeln!(s, "int step{n}(int *a, float *b, int n) {{ int s = {n}; for (int i = 0; i < n; i++) {{ s += a[i] * {}; }} for (int i = 0; i < n; i++) {{ b[i] = b[i] * 0.5 + {n}.25; }} if (s == 0 - 1) {{ printf(\"step {n}\\n\"); }} return s; }}", n % 7 + 1).unwrap();
    }
    s.push_str("int main() { int a[40]; float b[40]; long long total = 0; for (int i = 0; i < 40; i++) { a[i] = i; b[i] = 0.0; }\n");
    for n in 0..functions {
        writeln!(s, "    total += step{n}(&a[0], &b[0], {});", n % 40).unwrap();
    }
    s.push_str("    printf(\"%lld %.6f\\n\", total, b[0]); return 0; }\n");
    std::fs::write(&source, s).unwrap();
    let total: i64 = (0..functions).map(|n| n + (n % 7 + 1) * (0..n % 40).sum::<i64>()).sum();
    let real = (0..functions).filter(|n| n % 40 > 0).fold(0.0, |b, n| b * 0.5 + n as f64 + 0.25);
    for level in ["-O0", "-O1", "-O2", "-O3", "-Os"] {
        let exe = dir.join(format!("big{level}{}", std::env::consts::EXE_SUFFIX));
        let built = Command::new(env!("CARGO_BIN_EXE_surf")).arg(level).arg("-o").arg(&exe).arg(&source).output().unwrap();
        let told = String::from_utf8_lossy(&built.stderr);
        if told.contains("not found") && std::env::var_os("SURF_REQUIRE_ALL").is_none() {
            eprintln!("skipped: {told}");
            return;
        }
        assert!(built.status.success(), "{level}: {}", told.chars().take(2000).collect::<String>());
        let ran = Command::new(&exe).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&ran.stdout).trim(), format!("{total} {real:.6}"), "{level}");
    }
}

/// A file of C so long that several threads read it, each a piece; and what it has to print.
fn program_of_c() -> (String, i64) {
    const FUNCTIONS: i64 = 3000;
    let mut s = String::from("#include <stdio.h>\n#define TWICE(x) ((x) + (x))\n#define JOIN(a, b) a##b\n#define NAME(n) JOIN(step, n)\n#define PICK(a, b) ((a) * 3 + (b))\n#define K 0\n");
    let (mut k, mut counter) = (0, 0);
    let mut given: Vec<Box<dyn Fn(i64) -> i64>> = Vec::new();
    for n in 0..FUNCTIONS {
        let from = s.len();
        // (a macro that's another one from here on: every piece has to know which)
        if n % 97 == 5 {
            k = n;
            write!(s, "#undef K\n#define K {n}\n").unwrap();
        }
        // (a comment with the ends of functions in it, a good place to start a piece by the look of it)
        if n % 7 == 3 {
            s.push_str("/* not code:\n");
            (0..40).for_each(|i| write!(s, "static int step{n}(int x)\n{{\n    return \"{i};\n}}\n").unwrap());
            s.push_str("*/\n");
        }
        let line = |s: &str| s.matches('\n').count() as i64 + 1;
        match n % 5 {
            0 => {
                let at = line(&s) + 2;
                write!(s, "static int NAME({n})(int x)\n{{\n    return TWICE(x) + K + __LINE__;\n}}\n").unwrap();
                given.push(Box::new(move |x| 2 * x + k + at));
            }
            1 => {
                let count = counter;
                counter += 1;
                write!(s, "static int step{n}(int x)\n{{\n    const char *text = \"/* \\\"}}\\\n}}\";\n    return x + __COUNTER__ + text[0] + (int)sizeof \"a\\\nb\";\n}}\n").unwrap();
                given.push(Box::new(move |x| x + count + 47 + 3));
            }
            // (a call of a macro over several lines, some of them for the preprocessor)
            2 => {
                write!(s, "static int step{n}(int x)\n{{\n    return PICK(x +\n#if K > 1000\n        1\n#else\n        2\n#endif\n        , // the other\n        K);\n}}\n").unwrap();
                given.push(Box::new(move |x| (x + if k > 1000 { 1 } else { 2 }) * 3 + k));
            }
            3 => {
                let packed = n % 2 == 0;
                let (before, after) = if packed { ("#pragma pack(push, 1)\n", "#pragma pack(pop)\n") } else { ("", "") };
                write!(s, "{before}struct s{n} {{ char a; int b; }};\n{after}static int step{n}(int x)\n{{\n    struct s{n} s = {{ 1, x }};\n    return s.b + (int)sizeof s;\n}}\n").unwrap();
                given.push(Box::new(move |x| x + if packed { 5 } else { 8 }));
            }
            _ => {
                write!(s, "static int step{n}(int x)\n{{\n    int i, all = 0;\n    for (i = 0; i < x; i++)\n        all += i ^ {n};\n    return all;\n}}\n").unwrap();
                given.push(Box::new(move |x| (0..x).map(|i| i ^ n).sum()));
            }
        }
        // (lines that end as Windows' do)
        if n % 3 == 1 {
            let lines = s.split_off(from).replace('\n', "\r\n");
            s.push_str(&lines);
        }
    }
    s.push_str("static int (*const table[])(int) = {\n");
    (0..FUNCTIONS).for_each(|n| writeln!(s, "    step{n},").unwrap());
    write!(s, "}};\nint main(void)\n{{\n    long long all = 0;\n    int i;\n    for (i = 0; i < {FUNCTIONS}; i++)\n        all = (all * 31 + table[i](i % 17)) % 1000000007;\n    printf(\"%lld %d\\n\", all, __COUNTER__);\n    return 0;\n}}\n").unwrap();
    let all = given.iter().enumerate().fold(0, |all, (i, step)| (all * 31 + step(i as i64 % 17)) % 1_000_000_007);
    (s, all)
}

/// It's the same program by one thread and by all there are, and does what it says. (`SURF_BUILT`: a folder to build it in.)
#[test]
fn a_long_file_of_c_is_read_in_pieces() {
    let dir = std::env::var_os("SURF_BUILT").map_or_else(|| Path::new(env!("CARGO_TARGET_TMPDIR")).join("big_programs"), std::path::PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("long.c");
    let (text, all) = program_of_c();
    assert!(text.len() > 1 << 19, "{} bytes", text.len());
    std::fs::write(&source, text).unwrap();
    for level in ["-O0", "-O2"] {
        let build = |threads: &str| {
            let exe = dir.join(format!("long{level}_{threads}{}", std::env::consts::EXE_SUFFIX));
            let mut surf = Command::new(env!("CARGO_BIN_EXE_surf"));
            surf.args([level, "--clean", "-o"]).arg(&exe).arg(&source);
            if threads != "all" {
                surf.env("SURF_THREADS", threads);
            }
            let built = surf.output().unwrap();
            assert!(built.status.success(), "{level}: {}", String::from_utf8_lossy(&built.stderr));
            exe
        };
        let (one, many) = (build("1"), build("all"));
        assert!(std::fs::read(&one).unwrap() == std::fs::read(&many).unwrap(), "{level}: another program by several threads");
        let ran = Command::new(&many).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&ran.stdout).trim_end(), format!("{all} 600"), "{level}: {}", String::from_utf8_lossy(&ran.stderr));
    }
}
