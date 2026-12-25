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
