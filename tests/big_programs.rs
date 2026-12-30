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
