//! End-to-end tests of the `surf` command line: every target x backend x linker
//! combination this machine can run, assembly and objects for every target (including other
//! operating systems), `--emit`, `-o`, `--run`, error reporting and `--setup`.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use surf_lang::backend::{Backend, Cpu, Os, Target};
use surf_lang::toolchain::{self, Linker};

/// Uses recursion, the heap, pointers to pointers and printf: enough to exercise calls,
/// imports, relocations and 64-bit pointer handling.
const PROGRAM: &str = r#"
fn fib(n) -> int {
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

fn bump(**pp) {
    (*pp)[2] = (*pp)[0] + (*pp)[1];
}

fn main() {
    let a = malloc(3 * sizeof(int));
    a[0] = fib(10);
    a[1] = 7;
    let pa = &a;
    bump(pa);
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

fn surf(args: &[&str], cwd: &Path) -> Outcome {
    let out = Command::new(env!("CARGO_BIN_EXE_surf"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run surf");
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

fn linker_installed(linker: Linker, target: Target) -> bool {
    linker == Linker::Direct || toolchain::find_linker(linker, target).is_ok()
}

fn exe_name(target: Target) -> String {
    format!("prog{}", target.exe_suffix())
}

#[test]
fn every_target_backend_and_linker_runs() {
    let mut failures = Vec::new();
    let mut built = Vec::new();
    let mut skipped = Vec::new();

    for target in Target::ALL.into_iter().filter(|t| common::target_usable(*t)) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            for linker in Linker::ALL.into_iter().filter(|l| l.supports(backend, target)) {
                let combo = format!("{target}/{}+{}", backend.name(), linker.name());
                if toolchain::find_assembler(backend, target).is_err() || !linker_installed(linker, target) {
                    skipped.push(combo);
                    continue;
                }
                let dir = workspace(&combo.replace('/', "-"), PROGRAM);
                let out = format!("out/{}", exe_name(target));
                let r = surf(&["prog.sf", "-t", target.name(), "-b", backend.name(), "-l", linker.name(), "-o", &out, "--run"], &dir);
                if r.code == 0 && r.stdout == EXPECTED {
                    built.push(combo);
                } else {
                    failures.push(format!("{combo}: exit {}, stdout {:?}\n{}", r.code, r.stdout, r.stderr));
                }
            }
        }
    }

    println!("built and ran: {}", built.join(", "));
    if !skipped.is_empty() {
        eprintln!("skipped (tools not installed): {}", skipped.join(", "));
    }
    assert!(failures.is_empty(), "{} combination(s) failed:\n\n{}", failures.len(), failures.join("\n\n"));
    // the default toolchains must have been built
    for config in common::configs() {
        // (built at the default level: the label without it)
        let combo = format!("{}/{}+{}", config.target, config.backend.name(), config.linker.name());
        assert!(built.contains(&combo), "the default toolchain {combo} wasn't built");
    }
}

/// Globals that start as zeroes take no room in the file (they are in `.bss`, which the system
/// zeroes as it loads the program), with every target, backend and linker: a 400 KB array
/// leaves the executable small, and starts as zeroes.
#[test]
fn zeroed_globals_take_no_room_in_the_executable() {
    const ZEROED: &str = "int big[100000];\nint count;\nfn main() {\n    big[99999] = 7;\n    count += 3;\n    print(big[99999] + big[50000] + count);\n}\n";
    let mut failures = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| common::target_usable(*t)) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            for linker in Linker::ALL.into_iter().filter(|l| l.supports(backend, target)) {
                let combo = format!("{target}/{}+{}", backend.name(), linker.name());
                if toolchain::find_assembler(backend, target).is_err() || !linker_installed(linker, target) {
                    continue;
                }
                let dir = workspace(&format!("zeroed-{}", combo.replace(['/', '+'], "-")), ZEROED);
                let out = format!("out/{}", exe_name(target));
                let r = surf(&["prog.sf", "-t", target.name(), "-b", backend.name(), "-l", linker.name(), "-o", &out, "--run"], &dir);
                let bytes = std::fs::metadata(dir.join(&out)).map(|m| m.len()).unwrap_or(0);
                if r.code != 0 || r.stdout != "10\n" || bytes == 0 || bytes > 100_000 {
                    failures.push(format!("{combo}: exit {}, stdout {:?}, {bytes} bytes\n{}", r.code, r.stdout, r.stderr));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} combination(s) failed:\n\n{}", failures.len(), failures.join("\n\n"));
}

/// With nothing asked for, a program for 64-bit Linux is made whole by the compiler, on whatever system it runs, and
/// that's all it writes; one that uses C functions Surf hasn't of its own is made with the system's tools.
#[test]
fn programs_for_linux_are_made_without_other_tools() {
    let dir = workspace("linux-alone", PROGRAM);
    std::fs::write(dir.join("more.sf"), "fn less(a: *int, b: *int) -> int { return *a - *b; }\nfn main() {\n    let a: [int; 3] = [3, 1, 2];\n    qsort(a, 3, 4, less);\n    printf(\"%d%d%d\\n\", a[0], a[1], a[2]);\n}\n").unwrap();
    for level in ["-O0", "-O2", "-Os"] {
        let r = surf(&["prog.sf", "-t", "linux-x64", level], &dir);
        assert!(r.code == 0 && r.stderr.contains("built prog (linux-x64, by surf alone)"), "{level}: {}", r.stderr);
        assert!(std::fs::read(dir.join("prog")).unwrap().starts_with(b"\x7fELF"));
        assert!(!dir.join("prog.asm").exists() && !dir.join("prog.o").exists(), "{level}: only the program");
        if Target::LINUX_X64.runs_on_host() {
            let out = Command::new(dir.join("prog")).output().unwrap();
            assert_eq!(common::normalise(&out.stdout), EXPECTED, "{level}");
            let r = surf(&["more.sf", "-v", level, "--run"], &dir);
            assert!(r.stderr.contains("qsort of C's library") && r.stdout == "123\n", "{level}: {}\n{}", r.stdout, r.stderr.lines().last().unwrap_or(""));
        }
    }
}

#[test]
fn defaults_build_an_executable_named_after_the_input() {
    for config in common::configs() {
        let (target, backend) = (config.target, config.backend);
        let dir = workspace(&format!("default-names-{}", config.label().replace(['/', '+'], "-")), PROGRAM);
        let r = surf(&["prog.sf", "-t", target.name(), "-b", backend.name()], &dir);
        assert_eq!(r.code, 0, "{}: {}", config.label(), r.stderr);
        let exe = dir.join(exe_name(target));
        assert!(r.stderr.contains(&format!("built {}", exe_name(target))), "{}: {}", config.label(), r.stderr);
        assert!(exe.exists(), "{}: missing outputs", config.label());
        // where Surf assembles and links itself, the program is all it writes
        let alone = target == Target::WINDOWS_X64 && backend == Backend::MASM32;
        assert_eq!(dir.join("prog.asm").exists(), !alone, "{}: assembly", config.label());
        // the object file is kept, except when FASM writes the executable itself
        let obj = dir.join(format!("prog.{}", target.obj_extension()));
        assert_eq!(obj.exists(), !alone && config.linker != Linker::Direct, "{}: object file", config.label());

        let out = Command::new(&exe).output().unwrap();
        assert_eq!(common::normalise(&out.stdout), EXPECTED, "{}", config.label());
    }
}

/// Assembly for every target, including other operating systems (no tools needed).
#[test]
fn emit_asm_for_every_target() {
    let cases: &[(Target, &str, Option<&str>, &[&str])] = &[
        (Target::WINDOWS_X86, "masm", None, &[".model flat, c", "main proc", "extrn printf:PROC"]),
        (Target::WINDOWS_X86, "nasm", None, &["bits 32", "global _main", "extern _printf"]),
        (Target::WINDOWS_X86, "fasm", None, &["format PE console", "entry _main"]),
        (Target::WINDOWS_X86, "fasm", Some("masm"), &["format MS COFF", "public _main"]),
        (Target::WINDOWS_X64, "masm", None, &["extrn printf:proc", "main proc", "\nend\n"]),
        (Target::WINDOWS_X64, "nasm", None, &["bits 64", "default rel", "global main", "extern printf"]),
        (Target::WINDOWS_X64, "fasm", None, &["format PE64 console", "entry main", "dq RVA"]),
        (Target::WINDOWS_X64, "fasm", Some("lld"), &["format MS64 COFF", "public main"]),
        (Target::LINUX_X86, "nasm", None, &["bits 32", "global main", "extern printf"]),
        (Target::LINUX_X86, "fasm", None, &["format ELF\n", "public main", "section '.text' executable"]),
        (Target::LINUX_X64, "nasm", None, &["bits 64", "default rel", "global main"]),
        (Target::LINUX_X64, "fasm", None, &["format ELF64", "public main"]),
        (Target::MACOS_X64, "nasm", None, &["bits 64", "default rel", "global _main", "extern _printf", "call _printf"]),
    ];
    for (target, backend, linker, markers) in cases {
        let name = format!("emit-asm-{target}-{backend}-{}", linker.unwrap_or("default"));
        let dir = workspace(&name, PROGRAM);
        let mut args = vec!["prog.sf", "-t", target.name(), "-b", backend, "--emit", "asm", "-o", "gen/out.s"];
        if let Some(l) = linker {
            args.extend(["-l", l]);
        }
        let r = surf(&args, &dir);
        assert_eq!(r.code, 0, "{name}: {}", r.stderr);
        let asm = std::fs::read_to_string(dir.join("gen/out.s")).unwrap();
        for marker in *markers {
            assert!(asm.contains(marker), "{name}: the assembly lacks `{marker}`");
        }
    }
}

/// Object files for every target whose assembler is installed here, checked by their headers;
/// this assembles Linux and macOS code on Windows (and vice versa).
#[test]
fn objects_for_every_target_assemble() {
    let mut checked = Vec::new();
    for target in Target::ALL {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            if toolchain::find_assembler(backend, target).is_err() {
                continue;
            }
            let name = format!("{target}-{}", backend.name());
            let dir = workspace(&format!("emit-obj-{name}"), PROGRAM);
            let r = surf(&["prog.sf", "-t", target.name(), "-b", backend.name(), "--emit", "obj"], &dir);
            assert_eq!(r.code, 0, "{name}: {}", r.stderr);
            let obj = std::fs::read(dir.join(format!("prog.{}", target.obj_extension()))).unwrap();
            let format_ok = match (target.os, target.is_64_bit()) {
                (Os::Windows, false) => obj[..2] == [0x4c, 0x01],                  // COFF i386
                (Os::Windows, true) => obj[..2] == [0x64, 0x86],                   // COFF AMD64
                (Os::Linux, false) => obj[..5] == [0x7f, b'E', b'L', b'F', 1],     // ELF32
                (Os::Linux, true) => obj[..5] == [0x7f, b'E', b'L', b'F', 2],      // ELF64
                (Os::MacOs, _) => obj[..4] == [0xcf, 0xfa, 0xed, 0xfe],           // Mach-O 64
            };
            assert!(format_ok, "{name}: unexpected object header {:02x?}", &obj[..8.min(obj.len())]);
            assert!(!dir.join(exe_name(target)).exists());
            checked.push(name);
        }
    }
    println!("assembled: {}", checked.join(", "));
    assert!(!checked.is_empty());
}

#[test]
fn run_returns_the_programs_exit_code() {
    let dir = workspace("exit-code", "fn main() -> int {\n    print(\"bye\\n\");\n    return 7;\n}\n");
    for config in common::every_level() {
        let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "--run"], &dir);
        assert_eq!((r.code, r.stdout.as_str()), (7, "bye\n"), "{}: {}", config.label(), r.stderr);
    }
}

/// `%hhd` and its like take a value's low 8 bits, as in C: Surf's own `printf`, and Linux's. (On Windows the one of
/// `ntdll.dll`, which other forms are left to at -Os, and that of `msvcrt.dll`, which 32-bit programs and FASM's have, take
/// 16.)
#[test]
fn small_forms_of_printf_are_c_s() {
    let source = "int main(void) {\n    int x = -300;\n    printf(\"%hhd %hhu %hhx %hhi\\n\", x, x, x, 127);\n    printf(\"%5hhd|%-5hhu|%02hhx|%d\\n\", 200, 300, 10, 5);\n    return 0;\n}\n";
    let dir = workspace("small-forms", source);
    for config in common::every_level().iter().filter(|c| c.target.is_64_bit() && !(cfg!(windows) && c.backend.name() == "fasm")) {
        let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "--run"], &dir);
        assert_eq!((r.code, r.stdout.as_str()), (0, "-44 212 d4 127\n  -56|44   |0a|5\n"), "{}: {}", config.label(), r.stderr);
    }
}

#[test]
fn division_by_zero_stops_the_program_with_its_location() {
    let cases = [
        ("int", "fn half(a, b) -> int {\n    return a div b;\n}\n\nfn main() {\n    print(\"before\");\n    print(half(1, 0));\n}\n", "prog.sf:2:14"),
        ("float", "fn main() {\n    let zero = 0.0;\n    print(\"before\");\n    print(1.5 / zero);\n}\n", "prog.sf:4:15"),
        ("remainder", "fn main() {\n    let n = 0;\n    print(\"before\");\n    print(7 % n);\n}\n", "prog.sf:4:13"),
        ("i64", "fn main() {\n    let n: i64 = 0;\n    print(\"before\");\n    let r: i64 = 7 div n;\n    print(r);\n}\n", "prog.sf:4:20"),
        ("i128", "fn main() {\n    let n: i128 = 0;\n    print(\"before\");\n    print(7 % n);\n}\n", "prog.sf:4:13"),
        ("u32", "fn main() {\n    let n: u32 = 0;\n    print(\"before\");\n    print(7 div n);\n}\n", "prog.sf:4:13"),
        // a vector's lane
        ("vector", "fn main() {\n    let a = i32x4(8, 6, 4, 2);\n    let b = i32x4(2, 1, 0, 1);\n    print(\"before\");\n    print(a / b);\n}\n", "prog.sf:5:13"),
        // a divisor that's a loop's counter, from 0
        ("counted", "fn main() {\n    let total = 0;\n    print(\"before\");\n    for d in 0..3 {\n        total += 10 div d;\n    }\n    print(total);\n}\n", "prog.sf:5:21"),
    ];
    for (name, source, at) in cases {
        let dir = workspace(&format!("division-{name}"), source);
        for config in common::every_level() {
            let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "--run"], &dir);
            let label = format!("{name} on {}", config.label());
            assert_eq!((r.code, r.stdout.as_str()), (1, "before\n"), "{label}: {}", r.stderr);
            assert!(r.stderr.contains(&format!("error: division by zero at {at}\n")), "{label}: {}", r.stderr);
        }
    }
}

/// Loops that divide in vector registers, a number that's 0 at any place among those divided by: the program stops there as it
/// does a number at a time, with the same message (that of the first of two), or goes on where it isn't divided by.
#[test]
fn a_division_by_zero_in_a_loop_stops_the_program_where_it_is() {
    let source = r#"fn plain(c: *f64, a: *f64, b: *f64, n: int) {
    for i in 0..n { c[i] = a[i] / b[i]; }
}
fn single(c: *f32, a: *f32, b: *f32, n: int) {
    for i in 0..n { c[i] = a[i] / b[i]; }
}
fn two(c: *f64, a: *f64, b: *f64, d: *f64, n: int) {
    for i in 0..n {
        let x = a[i] / b[i];
        c[i] = x + 1.0 / d[i];
    }
}
fn sum(a: *f64, b: *f64, n: int) -> f64 {
    let s = 0.0;
    for i in 0..n { s += a[i] / b[i]; }
    return s;
}
fn guarded(c: *f64, a: *f64, b: *f64, d: *f64, n: int) {
    for i in 0..n { c[i] = b[i] != 0.0 ? a[i] / b[i] : a[i] / d[i]; }
}
fn known(c: *f64, a: *f64, b: *f64) {
    for i in 0..40 { c[i] = a[i] / b[i]; }
}
fn one(c: *f64, a: *f64, n: int, k: f64) {
    for i in 0..n { c[i] = a[i] / k; }
}
fn main(argc: int, argv: **u8) {
    let a: [f64; 48];
    let b: [f64; 48];
    let d: [f64; 48];
    let c: [f64; 48];
    let p: [f32; 48];
    let q: [f32; 48];
    let r: [f32; 48];
    let kind = atoi(argv[1]);
    let place = atoi(argv[2]);
    for i in 0..48 {
        a[i] = i - 20.5;
        b[i] = i == place ? 0.0 : i + 0.5;
        d[i] = i == place - 1 ? -0.0 : 3.0;
        p[i] = a[i];
        q[i] = b[i];
    }
    print("before");
    if kind == 0 { plain(&c[0], &a[0], &b[0], 40); }
    if kind == 1 { single(&r[0], &p[0], &q[0], 40); }
    if kind == 2 { two(&c[0], &a[0], &b[0], &d[0], 40); }
    if kind == 3 { c[0] = sum(&a[0], &b[0], 40); }
    if kind == 4 { guarded(&c[0], &a[0], &b[0], &d[0], 40); }
    if kind == 5 { known(&c[0], &a[0], &b[0]); }
    if kind == 6 { one(&c[0], &a[0], place, b[place]); }
    if kind == 7 { d[place] = 0.0; guarded(&c[0], &a[0], &b[0], &d[0], 40); }
    print("after");
    let s = 0.0;
    for i in 0..48 { s = s * 0.5 + c[i] + r[i]; }
    print(s);
}
"#;
    // (the kind of loop, and where in the code a zero at a place stops it, if it does)
    let stops = |kind: usize, place: usize| match kind {
        0 if place < 40 => Some("2:33"),
        1 if place < 40 => Some("5:33"),
        2 if place == 0 => Some("9:22"),
        2 if place <= 40 => Some("10:24"),
        3 if place < 40 => Some("15:31"),
        5 if place < 40 => Some("22:34"),
        6 if place > 0 => Some("25:33"),
        7 if place < 40 => Some("19:61"),
        _ => None,
    };
    let dir = workspace("zero-in-a-loop", source);
    for config in common::every_level() {
        let exe = format!("{}-{}", config.label().replace(|c: char| !c.is_ascii_alphanumeric(), "-"), exe_name(config.target));
        let built = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "-o", &exe], &dir);
        assert_eq!(built.code, 0, "{}: {}", config.label(), built.stderr);
        for kind in 0..8 {
            for place in [0, 1, 6, 19, 38, 39, 40, 47] {
                let ran = Command::new(dir.join(&exe)).args([kind.to_string(), place.to_string()]).output().expect("run the program");
                let (stdout, stderr) = (common::normalise(&ran.stdout), common::normalise(&ran.stderr));
                let label = format!("{}: loop {kind}, place {place}: {stdout}{stderr}", config.label());
                match stops(kind, place) {
                    Some(at) => {
                        assert_eq!((ran.status.code(), stdout.as_str()), (Some(1), "before\n"), "{label}");
                        assert!(stderr.contains(&format!("error: division by zero at prog.sf:{at}\n")), "{label}");
                    }
                    None => assert!(ran.status.success() && stdout.starts_with("before\nafter\n"), "{label}"),
                }
            }
        }
    }
}

/// Matrices used where numpy raises an error stop the program with numpy's message, exit code 1,
/// after what was printed before, on every target and level.
#[test]
fn matrix_errors_stop_the_program() {
    let cases = [
        ("shapes", "fn main() {\n    let a = Matrix<int>::zeros(2, 2);\n    let b = Matrix<int>::zeros(3, 3);\n    print(\"before\");\n    print(a + b);\n}\n", "error: operands could not be broadcast together with shapes (2,2) (3,3)\n"),
        ("matmul", "fn main() {\n    let a = Matrix<int>::zeros(2, 3);\n    print(\"before\");\n    print(a @ a);\n}\n", "error: matmul: the shapes (2,3) and (2,3) don't fit (3 is not 2)\n"),
        ("singular", "fn main() {\n    let a = Matrix<int>::of(2, 2, [1, 2, 2, 4]);\n    print(\"before\");\n    print(a.inv());\n}\n", "error: Singular matrix\n"),
        ("index", "fn main() {\n    let a = Matrix<int>::eye(2);\n    print(\"before\");\n    print(a.get(2, 0));\n}\n", "error: index (2, 0) is out of bounds for a matrix of shape (2,2)\n"),
        ("cholesky", "fn main() {\n    let a = Matrix<int>::of(2, 2, [1, 2, 2, 1]);\n    print(\"before\");\n    print(a.cholesky());\n}\n", "error: Matrix is not positive definite\n"),
    ];
    for (name, source, message) in cases {
        let dir = workspace(&format!("matrix-{name}"), source);
        for config in common::every_level() {
            let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "--run"], &dir);
            let label = format!("{name} on {}", config.label());
            assert_eq!((r.code, r.stdout.as_str()), (1, "before\n"), "{label}: {}", r.stderr);
            assert!(r.stderr.ends_with(message), "{label}: {}", r.stderr);
        }
    }
}

/// A key read that isn't in a map stops the program (Python's `KeyError`), and so does a key put
/// in Go's nil map (`var m map[K]V`), with Go's message, and one added twice with C#'s `d.Add`,
/// with C#'s, after what was printed before, on every target and level; a map made Go's way reads
/// a value of zeros instead.
#[test]
fn map_errors_stop_the_program() {
    let cases = [
        ("added twice", "fn main() {\n    Dictionary<string, int> d = new Dictionary<string, int>();\n    d.Add(\"ann\", 1);\n    print(\"before\");\n    d.Add(\"ann\", 2);\n    print(d);\n}\n", "error: An item with the same key has already been added. Key: ann\n"),
        ("missing", "fn main() {\n    let m: dict[str, int] = {\"a\": 1};\n    print(\"before\");\n    print(m[\"b\"]);\n}\n", "error: a key that isn't in the map\n"),
        ("added", "fn main() {\n    let m: dict[str, int] = {\"a\": 1};\n    print(\"before\");\n    m[\"b\"] += 1;\n    print(m);\n}\n", "error: a key that isn't in the map\n"),
        ("nil", "fn main() {\n    var m map[string]int;\n    print(\"before\");\n    if m[\"a\"] == 0 {\n        m[\"a\"] = 1;\n    }\n    print(m);\n}\n", "error: assignment to entry in nil map\n"),
    ];
    for (name, source, message) in cases {
        let dir = workspace(&format!("map-{name}"), source);
        for config in common::every_level() {
            let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "--run"], &dir);
            let label = format!("{name} on {}", config.label());
            assert_eq!((r.code, r.stdout.as_str()), (1, "before\n"), "{label}: {}", r.stderr);
            assert!(r.stderr.ends_with(message), "{label}: {}", r.stderr);
        }
    }
}

#[test]
fn nothing_used_stops_the_program_with_its_location() {
    // (what stops it, and where the message says it is)
    let cases = [
        ("deref", "fn main() {\n    let p: *int = null;\n    print(\"before\");\n    print(*p);\n}\n", "null pointer used at prog.sf:4:5"),
        ("field", "struct Node { value: int, next: *Node }\n\nfn main() {\n    let n = Node { value: 1, next: nullptr };\n    print(\"before\");\n    print(n.next.value);\n}\n", "null pointer used at prog.sf:6:5"),
        ("index", "fn main() {\n    let a: *int = NULL;\n    print(\"before\");\n    a[2] = 5;\n}\n", "null pointer used at prog.sf:4:6"),
        // (known not to be null where it was checked, null again after it's given a new value)
        ("changed", "struct Node { value: int, next: *Node }\n\nfn main() {\n    let n = Node { value: 1, next: None };\n    let p = &n;\n    print(\"before\");\n    let total = p.value;\n    p = p.next;\n    total += p.value;\n    print(total);\n}\n", "null pointer used at prog.sf:9:5"),
        ("forced", "fn find(id: int) -> int? {\n    return id > 0 ? id : null;\n}\n\nfn main() {\n    print(\"before\");\n    print(find(-1)!);\n}\n", "nothing where a value is needed at prog.sf:7:19"),
        ("unwrap", "fn main() {\n    let x: Option<int> = None;\n    print(\"before\");\n    print(x.unwrap());\n}\n", "nothing where a value is needed at prog.sf:4:13"),
        ("expect", "fn main() {\n    let x: Option<int> = None;\n    print(\"before\");\n    print(x.expect(\"no such id\"));\n}\n", "no such id at prog.sf:4:13"),
        // used in one side of a condition only (the side not taken): still checked after it
        ("branch", "struct Node { value: int, next: *Node }

fn main() {
    let p: *Node = null;
    let yes = true;
    let a = yes ? 1 : p.value;
    print(\"before\");
    print(a + p.value);
}
", "null pointer used at prog.sf:8:5"),
        // in a loop's step, reached by a `continue` that skips the body's own use
        ("step", "struct Node { value: int, next: *Node }

fn main() {
    let p: *Node = null;
    print(\"before\");
    for (let i = 0; i < 3; i += p.value) {
        if i == 0 {
            continue;
        }
        print(p.value);
    }
}
", "null pointer used at prog.sf:6:5"),
        // twice in one call (whose arguments are worked out left to right)
        ("twice", "struct Node { value: int, next: *Node }

fn add(a: int, b: int) -> int {
    return a + b;
}

fn main() {
    let p: *Node = null;
    print(\"before\");
    print(add(p.value, p.value));
}
", "null pointer used at prog.sf:10:5"),
        // made null through its address, after it was used
        ("address", "struct Node { value: int, next: *Node }

fn clear(pp: **Node) {
    *pp = null;
}

fn main() {
    let n = Node { value: 4, next: null };
    let p = &n;
    let a = p.value;
    clear(&p);
    print(\"before\");
    print(a + p.value);
}
", "null pointer used at prog.sf:13:5"),
        // a list's index past its end: by a count that goes past the greatest int, and where a loop strikes out places
        // of a big one, some of them put off (see `strikes.rs`)
        ("list-count", "fn added(xs: list[int], c: int, r: int) -> int {\n    let sum = 0;\n    for (; r > 0; r--, c++) { sum += xs[c]; }\n    return sum;\n}\n\nfn main() {\n    let xs = vec![1; 100];\n    print(\"before\");\n    print(added(xs, 10, 2147483647));\n}\n", "index 100 is out of range for a list of length 100 at prog.sf:3:40"),
        ("list-struck", "fn main() {\n    let xs = vec![true; 300000];\n    let n = 299999;\n    print(\"before\");\n    for i in 2..600 {\n        let j = i;\n        if i == 500 { n += 1000; }\n        while j <= n { xs[j] = false; j += i; }\n    }\n    print(xs[7]);\n}\n", "index 300000 is out of range for a list of length 300000 at prog.sf:8:26"),
        ("list-read", "fn main() {\n    let xs = vec![true; 300000];\n    print(\"before\");\n    for i in 2..400000 {\n        if xs[i] {\n            let j = i;\n            while j < 300000 { xs[j] = false; j += i; }\n        }\n    }\n    print(xs[7]);\n}\n", "index 300000 is out of range for a list of length 300000 at prog.sf:5:14"),
        // an index made with what may change unseen (another list's length, a global, a variable whose address something has),
        // beside the counter, which is in range by itself
        ("list-other", "fn added(a: list[int], b: list[int], n: int) -> int {\n    let s = 0;\n    for i in 0..n { s += a[i] + b[i] + a[i + len(b)]; }\n    return s;\n}\n\nfn main() {\n    let a = vec![1; 10];\n    let b = vec![2; 6];\n    print(added(a, b, 4) == 16 ? \"before\" : \"wrong\");\n    print(added(a, b, 6));\n}\n", "index 10 is out of range for a list of length 10 at prog.sf:3:41"),
        ("list-global", "let g = 5;\n\nfn added(a: list[int], n: int) -> int {\n    let s = 0;\n    for i in 0..n { s += a[i] + a[i + g]; }\n    return s;\n}\n\nfn main() {\n    let a = vec![1; 10];\n    print(added(a, 5) == 10 ? \"before\" : \"wrong\");\n    g = 7;\n    print(added(a, 9));\n}\n", "index 10 is out of range for a list of length 10 at prog.sf:5:34"),
        ("list-taken", "fn set(p: *int) { *p = 7; }\n\nfn added(a: list[int], n: int) -> int {\n    let g = 5;\n    set(&g);\n    let s = 0;\n    for i in 0..n { s += a[i] + a[i + g]; }\n    return s;\n}\n\nfn main() {\n    let a = vec![1; 10];\n    print(added(a, 3) == 6 ? \"before\" : \"wrong\");\n    print(added(a, 9));\n}\n", "index 10 is out of range for a list of length 10 at prog.sf:7:34"),
        // gone through from its end: a place before the first (up to -40 they count from the end), and one past the last
        ("list-before", "fn turn(c: list[int], a: list[int], n: int, k: int) {\n    for i in 0..n { c[i] = a[k - 1 - i]; }\n}\n\nfn main() {\n    let a: list[int] = [];\n    for i in 0..40 { a.push(i); }\n    let c = vec![0; 90];\n    turn(c, a, 80, 40);\n    print(c[39] == 0 && c[40] == 39 && c[79] == 0 ? \"before\" : \"wrong\");\n    turn(c, a, 81, 40);\n}\n", "index -41 is out of range for a list of length 40 at prog.sf:2:29"),
        ("list-behind", "fn turn(c: list[int], a: list[int], n: int, k: int) {\n    for i in 0..n { c[i] = a[k - 1 - i]; }\n}\n\nfn main() {\n    let a = vec![1; 40];\n    let c = vec![0; 60];\n    turn(c, a, 40, 40);\n    print(c[39] == 1 ? \"before\" : \"wrong\");\n    turn(c, a, 40, 41);\n}\n", "index 40 is out of range for a list of length 40 at prog.sf:2:29"),
        // strings and enums: an index past the end, text that spells no number, a number no value has
        ("character", "fn main() {\n    let s = \"h\u{e9}llo\";\n    let i = 5;\n    print(\"before\");\n    print(s[i]);\n}\n", "index 5 is out of range for a string of length 5 at prog.sf:5:12"),
        ("number", "fn main() {\n    let s = \"12x\";\n    print(\"before\");\n    print(int(s));\n}\n", "can't turn \"12x\" into an int at prog.sf:4:15"),
        // in a loop done several elements at a time (-O3): checked only once it runs
        ("vector", "fn fill(p: *int, n: int) {\n    for (int i = 0; i < n; i++) p[i] = i * 3;\n}\n\nfn main() {\n    let p: *int = null;\n    fill(p, 0);\n    print(\"before\");\n    fill(p, 40);\n}\n", "null pointer used at prog.sf:2:34"),
        // a vector loaded from a null pointer
        ("vector-load", "fn main() {\n    let p: *int = null;\n    print(\"before\");\n    let v = i32x4::load(p, 0);\n    print(v);\n}\n", "null pointer used at prog.sf:4:13"),
        ("value", "enum Color { Red, Green }\n\nfn main() {\n    let n = 7;\n    print(\"before\");\n    print(Color(n));\n}\n", "7 isn't the number of any value of `Color` at prog.sf:6:17"),
    ];
    for (name, source, message) in cases {
        let dir = workspace(&format!("nothing-{name}"), source);
        for config in common::every_level() {
            let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "--run"], &dir);
            let label = format!("{name} on {}", config.label());
            assert_eq!((r.code, r.stdout.as_str()), (1, "before\n"), "{label}: {}", r.stderr);
            assert!(r.stderr.contains(&format!("error: {message}\n")), "{label}: {}", r.stderr);
        }
    }
}

#[test]
fn index_out_of_range_stops_the_program_with_its_location() {
    let cases = [
        ("read", "fn main() {\n    let a = [1, 2, 3];\n    let i = 3;\n    print(\"before\");\n    print(a[i]);\n}\n", 3, 3, "prog.sf:5:12"),
        ("write", "int table[4];\n\nfn main() {\n    let i = -1;\n    print(\"before\");\n    table[i] = 5;\n}\n", -1, 4, "prog.sf:6:10"),
        ("grid", "fn main() {\n    int m[2][3];\n    let j = 3;\n    print(\"before\");\n    m[1][j] += 1;\n}\n", 3, 3, "prog.sf:5:9"),
        // functions of the program's own named as C's that write the error
        ("named-like-c", "fn write(a: int) -> int { return a * 2; }\nfn exit(a: int) -> int { return a + 1; }\nfn malloc(a: int) -> int { return a; }\n\nfn main() {\n    let a = [1, 2, 3];\n    let i = malloc(exit(write(2)));\n    print(\"before\");\n    print(a[i]);\n}\n", 5, 3, "prog.sf:9:12"),
        // an index that changes while the program runs (kept in a register when optimizing)
        ("loop", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for i in 0..5 {\n        total += a[i];\n    }\n    print(total);\n}\n", 3, 3, "prog.sf:6:19"),
        // checked once, changed, and used again: checked again
        (
            "changed",
            "fn start() -> int {\n    return 1;\n}\n\nfn main() {\n    let a = [1, 2, 3];\n    let i = start();\n    print(\"before\");\n    let total = a[i];\n    i += 5;\n    total += a[i];\n    print(total);\n}\n",
            6,
            3,
            "prog.sf:11:15",
        ),
        // checked before a loop, and changed at the end of each round: checked in each round
        (
            "again",
            "fn start() -> int {\n    return 1;\n}\n\nfn main() {\n    let a = [1, 2, 3];\n    let i = start();\n    print(\"before\");\n    let total = a[i];\n    for round in 0..2 {\n        total += a[i];\n        i += 3;\n    }\n    print(total);\n}\n",
            4,
            3,
            "prog.sf:11:19",
        ),
        // loops that count: an index their bounds keep in range isn't checked when optimizing (see
        // `x64::lir`), so each way of getting that wrong: one round too many
        ("counted", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for (int i = 0; i <= 3; i++) {\n        total += a[i];\n    }\n    print(total);\n}\n", 3, 3, "prog.sf:6:19"),
        // the counter changed in the loop's body
        ("body", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for (int i = 0; i < 3; i++) {\n        if (i == 1) i = 7;\n        total += a[i];\n    }\n    print(total);\n}\n", 7, 3, "prog.sf:7:19"),
        // a loop that counts down, one round too many
        ("down", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for (int i = 2; i >= -1; i--) {\n        total += a[i];\n    }\n    print(total);\n}\n", -1, 3, "prog.sf:6:19"),
        // steps of 3: the last round is past the end
        ("stride", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for (int i = 0; i < 4; i += 3) {\n        total += a[i];\n    }\n    print(total);\n}\n", 3, 3, "prog.sf:6:19"),
        // an index made of two counters
        ("product", "fn main() {\n    int g[6];\n    let total = 0;\n    print(\"before\");\n    for y in 0..2 {\n        for x in 0..4 {\n            total += g[y * 3 + x];\n        }\n    }\n    print(total);\n}\n", 6, 6, "prog.sf:7:23"),
        // a counter that wraps around and is in the loop again, while another goes on
        ("wrap", "fn main() {\n    let a = [1, 2];\n    let total = 0;\n    print(\"before\");\n    int j = 0;\n    for (int i = 0; i <= 2147483647; i += 1073741824, j++) {\n        total += a[j];\n    }\n    print(total);\n}\n", 2, 2, "prog.sf:7:19"),
        // a second counter that goes one further than the array
        ("linked", "fn main() {\n    let a = [1, 2];\n    let total = 0;\n    print(\"before\");\n    int j = 0;\n    for (int i = 0; i < 3; i++, j++) {\n        total += a[j];\n    }\n    print(total);\n}\n", 2, 2, "prog.sf:7:19"),
        // a counter given a number, then something only known when the program runs, before its
        // loop; or two numbers, one after the other
        ("restarted", "int from[2] = {-1, 5};\n\nfn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    int i = 0;\n    i = from[0];\n    for (; i < 3; i++) {\n        total += a[i];\n    }\n    print(total);\n}\n", -1, 3, "prog.sf:10:19"),
        ("twice", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    int i = 2;\n    int j = 7;\n    i = -1;\n    for (; i < 3; i++) {\n        total += a[i];\n    }\n    print(total + j);\n}\n", -1, 3, "prog.sf:9:19"),
        // two indexes past the end in one call: the first, as arguments are worked out left to right
        ("first", "fn pair(a: int, b: int) -> int {
    return a * 10 + b;
}

fn main() {
    let a = [1, 2, 3];
    let b = [4, 5];
    let i = 7;
    print(\"before\");
    print(pair(a[i], b[i + 2]));
}
", 7, 3, "prog.sf:10:17"),
        // a counter used after its loop, where it's past the loop's bound
        ("after", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    int i = 0;\n    for (i = 0; i < 3; i++) {\n        total += a[i];\n    }\n    total += a[i];\n    print(total);\n}\n", 3, 3, "prog.sf:9:15"),
        // an index that's the difference of two counters, or the product of two that go below 0
        ("difference", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for i in 0..3 {\n        for j in 0..3 {\n            total += a[i - j];\n        }\n    }\n    print(total);\n}\n", -1, 3, "prog.sf:7:23"),
        ("negatives", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for i in 0..3 {\n        for j in 0..3 {\n            total += a[(i - 1) * (j - 1)];\n        }\n    }\n    print(total);\n}\n", -1, 3, "prog.sf:7:23"),
        // a `while` that counts with its body's last statement: one round too many, or the counter
        // changed earlier in the body
        ("while", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    let i = 0;\n    while i <= 3 {\n        total += a[i];\n        i += 1;\n    }\n    print(total);\n}\n", 3, 3, "prog.sf:7:19"),
        ("while-body", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    let i = 0;\n    while i < 3 {\n        if i == 1 {\n            i = 6;\n        }\n        total += a[i];\n        i += 1;\n    }\n    print(total);\n}\n", 6, 3, "prog.sf:10:19"),
        // a loop bounded on one side only: an index a little below its counter, and a counter that
        // starts below 0
        ("below", "int from[2] = {5, -2};\n\nfn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for (int i = from[0]; i > 0; i--) {\n        total += a[i - 3];\n    }\n    print(total);\n}\n", -1, 3, "prog.sf:8:19"),
        ("start-below", "int from[2] = {5, -2};\n\nfn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    int n = from[0];\n    for (int i = -1; i < n; i++) {\n        total += a[i];\n    }\n    print(total);\n}\n", -1, 3, "prog.sf:9:19"),
        // an index two below a counter that's above 0
        ("above", "fn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    for (int i = 3; i > 0; i--) {\n        total += a[i - 2];\n    }\n    print(total);\n}\n", -1, 3, "prog.sf:6:19"),
        // a counter kept from 0 up by the condition, and going up by steps
        ("both", "int from[2] = {5, -2};\n\nfn main() {\n    let a = [1, 2, 3];\n    let total = 0;\n    print(\"before\");\n    int n = from[0];\n    for (int i = 0; i >= 0 && i < n; i += 2) {\n        total += a[i];\n    }\n    print(total);\n}\n", 4, 3, "prog.sf:9:19"),
        // a vector's lanes read from an array, or written into one, past its end
        ("vector-load", "fn main() {\n    int a[10];\n    print(\"before\");\n    let v = i32x4::load(a, 8);\n    print(v);\n}\n", 10, 10, "prog.sf:4:13"),
        ("vector-store-lanes", "fn main() {\n    int a[10];\n    let v = i32x8(1);\n    print(\"before\");\n    v.store(a, 5);\n}\n", 10, 10, "prog.sf:5:7"),
        ("vector-simd", "fn main() {\n    u8 a[20];\n    print(\"before\");\n    let v = a.simd(-1);\n    print(v);\n}\n", -1, 20, "prog.sf:4:15"),
        // in a loop done several elements at a time (-O3): it stops where it always does
        ("vector-store", "fn main() {\n    int a[100];\n    int b[200];\n    for (int i = 0; i < 200; i++) b[i] = i;\n    print(\"before\");\n    for (int i = 0; i < 150; i++) a[i] = b[i] * 2;\n    print(a[3]);\n}\n", 100, 100, "prog.sf:6:36"),
        // (an array of less than a round, and a loop whose limit is only known as it runs)
        ("vector-short", "fn main() {\n    int a[5];\n    int b[200];\n    for (int i = 0; i < 200; i++) b[i] = i;\n    print(\"before\");\n    for (int i = 0; i < 150; i++) a[i] = b[i] * 2;\n    print(a[3]);\n}\n", 5, 5, "prog.sf:6:36"),
        ("vector-given", "int to[2] = {150, 3};\n\nfn main() {\n    int a[100];\n    int n = to[0];\n    print(\"before\");\n    for (int i = 0; i < n; i++) a[i] = 7;\n    print(a[3]);\n}\n", 100, 100, "prog.sf:7:34"),
        ("vector-offset", "fn main() {\n    int a[100];\n    int b[200];\n    for (int i = 0; i < 200; i++) b[i] = i;\n    print(\"before\");\n    for (int i = 0; i < 100; i++) a[i] = b[i + 120];\n    print(a[3]);\n}\n", 200, 200, "prog.sf:6:43"),
        ("vector-sum", "fn main() {\n    int a[100];\n    for (int i = 0; i < 100; i++) a[i] = i;\n    int total = 0;\n    print(\"before\");\n    for (int i = 0; i < 120; i++) total += a[i];\n    print(total);\n}\n", 100, 100, "prog.sf:6:45"),
        ("vector-bytes", "fn main() {\n    u8 a[50];\n    u8 b[90];\n    print(\"before\");\n    for (int i = 0; i < 90; i++) a[i] = b[i] ^ 7;\n    print(a[3]);\n}\n", 50, 50, "prog.sf:5:35"),
    ];
    for (name, source, index, len, at) in cases {
        let dir = workspace(&format!("index-{name}"), source);
        for config in common::every_level() {
            let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", config.cpu.name(), "--run"], &dir);
            let label = format!("{name} on {}", config.label());
            assert_eq!((r.code, r.stdout.as_str()), (1, "before\n"), "{label}: {}", r.stderr);
            let message = format!("error: index {index} is out of range for an array of {len} at {at}\n");
            assert!(r.stderr.contains(&message), "{label}: {}", r.stderr);
        }
    }
}

/// A failed check is a trap (`ud2`, caught as the program runs: see `x64::CodeGen::trapping`) where
/// the program is optimized for a 64-bit Windows or Linux, and a jump to code that reports it
/// everywhere else; and a program that checks nothing (`--no-checks`) has no traps, nor what
/// catches them. (What's reported is the same either way: the tests above.)
#[test]
fn failed_checks_are_traps_where_they_can_be_caught() {
    let source = "fn main() {
    let a = [1, 2, 3];
    let total = 0;
    for i in 0..5 {
        total += a[i];
    }
    print(total);
}
";
    let dir = workspace("traps", source);
    for target in Target::ALL {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            for (opt, checks) in [("-O0", true), ("-O3", true), ("-Os", true), ("-O3", false)] {
                let mut args = vec!["prog.sf", "-t", target.name(), "-b", backend.name(), opt, "--emit", "asm", "-o", "prog.asm"];
                if !checks {
                    args.push("--no-checks");
                }
                let r = surf(&args, &dir);
                let label = format!("{} {} {opt} checks={checks}", target.name(), backend.name());
                assert_eq!(r.code, 0, "{label}: {}", r.stderr);
                let asm = std::fs::read_to_string(dir.join("prog.asm")).unwrap();
                let traps = checks && target.is_64_bit() && matches!(target.os, Os::Windows | Os::Linux);
                assert_eq!(asm.contains("    call sf___sf_trapped"), traps, "{label}: a failed check's call in the program's code");
                assert_eq!(asm.contains("__sf_traps"), traps, "{label}: the traps' table");
            }
        }
    }
    // (checks that are known to hold: nothing of what would report one, nor what that needs)
    std::fs::write(dir.join("prog.sf"), source.replace("0..5", "0..3")).unwrap();
    for target in ["windows-x64", "linux-x64"] {
        for opt in ["-O1", "-O2", "-O3", "-Os"] {
            let name = format!("held{target}{opt}");
            let r = surf(&["prog.sf", "-t", target, opt, "--emit", "asm", "-o", &format!("{name}.asm")], &dir);
            assert_eq!(r.code, 0, "{target} {opt}: {}", r.stderr);
            let asm = std::fs::read_to_string(dir.join(format!("{name}.asm"))).unwrap() + &std::fs::read_to_string(dir.join(format!("{name}.runtime.asm"))).unwrap_or_default();
            assert!(!asm.contains("__sf_trap") && !asm.contains("__sf_tell") && !asm.contains("malloc"), "{target} {opt}: what reports a failed check, where none can fail");
        }
    }
}

/// `--cpu`: a program built for instruction sets this CPU has runs as it always does; one built
/// for some it hasn't stops as it starts, saying so (whatever the target, backend and level). An
/// unknown name is an error.
#[test]
fn programs_check_the_cpu_they_were_built_for() {
    let source = "fn main() {\n    int a[40];\n    for (int i = 0; i < 40; i++) a[i] = i;\n    int total = 0;\n    for (int i = 0; i < 40; i++) total += a[i];\n    print(total);\n}\n";
    let dir = workspace("cpu", source);
    for config in common::every_level().iter().filter(|c| c.cpu == Cpu::default()) {
        for cpu in common::WIDER {
            let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), config.opt.name(), "--cpu", cpu.name(), "--run"], &dir);
            let label = format!("--cpu {} on {}", cpu.name(), config.label());
            if cpu <= Cpu::native() {
                assert_eq!((r.code, r.stdout.as_str()), (0, "780\n"), "{label}: {}", r.stderr);
            } else {
                assert_eq!((r.code, r.stdout.as_str()), (1, ""), "{label}: {}", r.stderr);
                let needs = if cpu == Cpu::Avx2 { "AVX2" } else { "AVX-512" };
                let message = format!("error: this program needs a CPU with {needs} (it was built with --cpu {})\n", cpu.name());
                assert!(r.stderr.contains(&message), "{label}: {}", r.stderr);
            }
        }
    }
    // (one for any CPU looks once, for the loops it has with AVX2 too; one for SSE2 has neither, and no program has them
    // that has no such loop)
    std::fs::write(dir.join("loop.sf"), "fn total(a: list[int]) -> int { let s = 0; for x in a { s += x; } return s; }\nfn main() { let a: list[int] = []; for i in 0..1000 { a.push(i); } print(total(a)); }\n").unwrap();
    std::fs::write(dir.join("plain.sf"), "fn main() { print(42); }\n").unwrap();
    for target in ["windows-x64", "linux-x64"] {
        for opt in ["-O1", "-O2", "-O3", "-Os"] {
            for (program, cpu, asks) in [("loop", "any", opt != "-Os"), ("loop", "sse2", false), ("plain", "any", false)] {
                let name = format!("{program}{target}{opt}{cpu}");
                let r = surf(&[&format!("{program}.sf"), "-t", target, opt, "--cpu", cpu, "--emit", "asm", "-o", &format!("{name}.asm")], &dir);
                assert_eq!(r.code, 0, "{name}: {}", r.stderr);
                let asm = std::fs::read_to_string(dir.join(format!("{name}.asm"))).unwrap() + &std::fs::read_to_string(dir.join(format!("{name}.runtime.asm"))).unwrap_or_default();
                assert_eq!(asm.contains("ymm"), asks, "{name}: a loop with AVX2");
                assert_eq!(asm.matches("__sf_cpu_known:").count(), usize::from(asks), "{name}: the CPU looked at once");
            }
        }
    }
    let r = surf(&["prog.sf", "--cpu", "avx3"], &dir);
    assert_eq!(r.code, 2);
    assert!(r.stderr.contains("unknown cpu `avx3` (expected any, sse2, avx2, avx512 or native)"), "{}", r.stderr);
}

/// `--no-checks`: the program runs the same (its indexes are in range, its divisors aren't 0),
/// and the code that checks them, with its messages, is gone from the assembly.
#[test]
fn no_checks_leaves_out_the_run_time_checks() {
    // (indexes and divisors read from memory: nothing shows they're fine before the program runs;
    // `order` written to, it isn't data the program starts with, whose numbers are known)
    let source = "fn main() {\n    let a = [3, 1, 4, 1, 5];\n    let order = [4, 3, 2, 1, 0];\n    order[0] = 4;\n    let total = 0;\n    for i in 0..5 {\n        total += a[order[i]] div (order[i] + 1);\n    }\n    print(total);\n}\n";
    let dir = workspace("no-checks", source);
    for config in common::configs() {
        let label = config.label();
        let base = ["prog.sf", "-t", config.target.name(), "-b", config.backend.name()];
        for (checks, extra) in [(true, &[][..]), (false, &["--no-checks"][..])] {
            for level in common::levels(config.target).iter().map(|opt| opt.name()) {
                let run: Vec<&str> = base.iter().chain(extra).chain(&[level, "--run"]).copied().collect();
                let r = surf(&run, &dir);
                assert_eq!((r.code, r.stdout.as_str()), (0, "5\n"), "{label} {level} checks={checks}: {}", r.stderr);
                let emit: Vec<&str> = base.iter().chain(extra).chain(&[level, "--emit", "asm", "-o", "checks.asm"]).copied().collect();
                let r = surf(&emit, &dir);
                assert_eq!(r.code, 0, "{label}: {}", r.stderr);
                let asm = std::fs::read_to_string(dir.join("checks.asm")).unwrap();
                for message in ["is out of range", "division by zero"] {
                    assert_eq!(asm.contains(message), checks, "{label} {level} checks={checks}: `{message}` in the assembly");
                }
            }
        }
    }
}

/// `--clib`: C's math functions are the system C library's, as C's are (the program calls the
/// library's `exp`), but for those it lacks (Windows' has no `log2`), which are Surf's own, so
/// the program still starts; without it, each is Surf's own. Both print the same here.
#[test]
fn clib_calls_the_c_librarys_math() {
    let source = "fn main() {\n    printf(\"%.6f %.6f\\n\", exp(1.0), log2(8.0));\n}\n";
    let dir = workspace("clib", source);
    for config in common::configs() {
        let label = config.label();
        let base = ["prog.sf", "-t", config.target.name(), "-b", config.backend.name()];
        for (clib, extra) in [(false, &[][..]), (true, &["--clib"][..])] {
            let run: Vec<&str> = base.iter().chain(extra).chain(&["--run"]).copied().collect();
            let r = surf(&run, &dir);
            assert_eq!((r.code, r.stdout.as_str()), (0, "2.718282 3.000000\n"), "{label} clib={clib}: {}", r.stderr);
            let emit: Vec<&str> = base.iter().chain(extra).chain(&["--emit", "asm", "-o", "clib.asm"]).copied().collect();
            let _ = std::fs::remove_file(dir.join("clib.runtime.asm"));
            let r = surf(&emit, &dir);
            assert_eq!(r.code, 0, "{label}: {}", r.stderr);
            let asm = std::fs::read_to_string(dir.join("clib.asm")).unwrap() + &std::fs::read_to_string(dir.join("clib.runtime.asm")).unwrap_or_default();
            // (the function itself, not one whose name starts with it: `log2` uses `__sf_exponent`)
            let own_exp = asm.split("__sf_exp").skip(1).any(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'));
            assert_eq!(own_exp, !clib, "{label} clib={clib}: Surf's own exp in the assembly");
            let own_log2 = !clib || config.target.os == Os::Windows;
            assert_eq!(asm.contains("__sf_log2"), own_log2, "{label} clib={clib}: Surf's own log2 in the assembly");
        }
    }
}

/// `--shared-runtime`: C's math functions are Surf's own, in a library beside the program, with
/// every assembler and linker and each kind of CPU; they give the same as those in the program.
#[test]
fn shared_runtime_gives_the_same_math() {
    let math = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("math");
    let source = std::fs::read_to_string(math.join("calls.sf")).unwrap();
    let expected = common::normalise(&std::fs::read(math.join("calls_expected.txt")).unwrap());
    let mut builds = Vec::new();
    for config in common::configs() {
        for linker in Linker::ALL.into_iter().filter(|l| l.supports(config.backend, config.target) && linker_installed(*l, config.target)) {
            for cpu in common::cpus().into_iter().filter(|c| *c == Cpu::default() || config.target.is_64_bit()) {
                builds.push((config, linker, cpu));
            }
        }
    }
    let failures: Vec<String> = common::parallel_map(&builds, |(config, linker, cpu)| {
        let label = format!("{}-{}-{}", config.label().replace(['/', '+'], "-"), linker.name(), cpu.name());
        let dir = workspace(&format!("shared-{label}"), &source);
        let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), "-l", linker.name(), "--cpu", cpu.name(), "--shared-runtime", "--run"], &dir);
        let library = surf_lang::shared_runtime::file_name(config.target, *cpu);
        if r.code != 0 || r.stdout != expected {
            return Some(format!("{label}: exit code {}\n{}\n{}", r.code, r.stderr, common::diff_report(&expected, &r.stdout)));
        }
        let program = std::fs::metadata(dir.join(exe_name(config.target))).unwrap().len();
        let library = std::fs::metadata(dir.join(library)).map_or(0, |m| m.len());
        (library <= program).then(|| format!("{label}: the math isn't in the library ({library} bytes, the program {program})"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(!builds.is_empty());
    assert!(failures.is_empty(), "{} of {} builds failed:\n\n{}", failures.len(), builds.len(), failures.join("\n\n"));
}

/// The shared library's functions, those for every CPU and those with AVX2 and FMA, give what the ones in
/// a program do, for 60,000 values each: enough for their first stages to leave many to the next
/// ones; and they leave the registers a caller keeps values in as they were.
#[test]
fn shared_runtime_gives_the_same_for_many_values() {
    let functions = [
        ("exp", "exp(x * 23.0)"), ("exp2", "exp2(x * 33.0)"), ("expm1", "expm1(x * 20.0)"), ("log", "log(exp(x * 20.0))"), ("log2", "log2(exp(x * 20.0))"),
        ("log10", "log10(exp(x * 20.0))"), ("log1p", "log1p(exp(x * 5.0) - 0.999)"), ("pow", "pow(x + 30.5, x * 3.7)"), ("sin", "sin(x * 3.0)"), ("cos", "cos(x * 3.0)"),
        ("tan", "tan(x * 3.0)"), ("asin", "asin(x * 0.0333)"), ("acos", "acos(x * 0.0333)"), ("atan", "atan(x * 3.0)"), ("atan2", "atan2(x, 3.3 - x * x)"),
        ("sinh", "sinh(x * 20.0)"), ("cosh", "cosh(x * 20.0)"), ("tanh", "tanh(x * 0.7)"), ("asinh", "asinh(x * 3.0)"), ("acosh", "acosh(1.0 + x * x)"),
        ("atanh", "atanh(x * 0.0333)"), ("cbrt", "cbrt(x * x * x)"),
    ];
    let mut source = String::from("fn main() {\n    let h = 0;\n    let v = [0.0; 1];\n    let q = &v[0] as *int;\n    let a = 1.0;\n    let b = 2.0;\n    let d = 3.0;\n");
    for (name, call) in functions {
        source.push_str(&format!(
            "    h = 7;\n    a = 1.0;\n    b = 2.0;\n    d = 3.0;\n    for i in 0..60000 {{\n        let x = -29.99 + (i as float) * 0.00099973;\n        v[0] = {call};\n        \
             h = ((h << 5) ^ (h >> 27)) ^ q[0] ^ (q[1] << 7);\n        a += x;\n        b += a * 0.001;\n        d = d * 0.999 + b;\n    }}\n    \
             printf(\"{name} %d %.17g %.17g %.3f %12.4e|\\n\", h, a, b, d, v[0]);\n"
        ));
    }
    source.push_str("}\n");
    for config in common::configs().into_iter().filter(|c| c.target.is_64_bit()) {
        let label = config.label().replace(['/', '+'], "-");
        let build = |name: &str, more: &[&str]| {
            let dir = workspace(&format!("shared-many-{name}-{label}"), &source);
            let r = surf(&[&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), "-O3", "--no-checks", "--run"], more].concat(), &dir);
            assert_eq!(r.code, 0, "{label}: {}", r.stderr);
            (dir, r.stdout)
        };
        let (_, expected) = build("own", &[]);
        assert_eq!(expected.lines().count(), functions.len());
        let (dir, got) = build("library", &["--shared-runtime"]);
        assert!(got == expected, "{label}: {}", common::diff_report(&expected, &got));
        // (the ones for every CPU, on one that has the others: `inc r9d`, before the comparison that
        // chooses, made `mov r9b, 1`: what it finds is then that the CPU hasn't got them)
        let library = dir.join(surf_lang::shared_runtime::file_name(config.target, Cpu::default()));
        let mut data = std::fs::read(&library).unwrap();
        let places: Vec<usize> = data.windows(4).enumerate().filter(|(_, w)| *w == [0x5b, 0x41, 0xff, 0xc1]).map(|(i, _)| i).collect();
        if let [at] = places[..]
            && !cfg!(target_os = "macos")
        {
            data[at + 2..at + 4].copy_from_slice(&[0xb1, 0x01]);
            std::fs::write(&library, data).unwrap();
            let r = std::process::Command::new(dir.join(exe_name(config.target))).current_dir(&dir).output().unwrap();
            let got = common::normalise(&r.stdout);
            assert!(got == expected, "{label}, every CPU's: {}", common::diff_report(&expected, &got));
        }
    }
}

/// The shared library is made when it isn't there or was made from other code, kept when it's the
/// one wanted, and never put in place of something else by its name; a program without math has none.
#[test]
fn shared_runtime_is_made_only_when_needed() {
    let config = common::configs()[0];
    let dir = workspace("shared-made", "fn main() {\n    printf(\"%.6f\\n\", exp(1.0));\n}\n");
    let library = dir.join(surf_lang::shared_runtime::file_name(config.target, Cpu::default()));
    let build = |file: &str| surf(&[file, "-t", config.target.name(), "-b", config.backend.name(), "--shared-runtime", "--run"], &dir);
    let _ = std::fs::remove_file(&library);

    std::fs::write(dir.join("plain.sf"), "fn main() {\n    print(3);\n}\n").unwrap();
    let r = build("plain.sf");
    assert_eq!((r.code, r.stdout.as_str()), (0, "3\n"), "{}", r.stderr);
    assert!(!library.exists(), "a program without math needs no library");

    let r = build("prog.sf");
    assert_eq!((r.code, r.stdout.as_str()), (0, "2.718282\n"), "{}", r.stderr);
    assert!(r.stderr.contains("Surf's runtime"), "{}", r.stderr);
    let made = std::fs::read(&library).unwrap();

    let r = build("prog.sf");
    assert_eq!((r.code, r.stdout.as_str()), (0, "2.718282\n"), "{}", r.stderr);
    assert!(!r.stderr.contains("Surf's runtime"), "made again: {}", r.stderr);

    // (another version's: the stamp at its end is another)
    let mut older = made.clone();
    let at = older.len() - 2;
    older[at] = b'x';
    std::fs::write(&library, older).unwrap();
    let r = build("prog.sf");
    assert_eq!((r.code, r.stdout.as_str()), (0, "2.718282\n"), "{}", r.stderr);
    assert!(r.stderr.contains("Surf's runtime"), "not made again: {}", r.stderr);

    std::fs::write(&library, "something else").unwrap();
    let r = build("prog.sf");
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains("is not Surf's runtime"), "{}", r.stderr);
    assert_eq!(std::fs::read(&library).unwrap(), b"something else");

    let r = surf(&["prog.sf", "--clib", "--shared-runtime"], &dir);
    assert_eq!(r.code, 2);
    assert!(r.stderr.contains("can't be combined"), "{}", r.stderr);
    let left: Vec<String> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(".surf-runtime")).collect();
    assert!(left.is_empty(), "folders left behind: {left:?}");
}

/// A program's own functions may have the shared library's names: `exp` is then Surf's own, in it.
#[test]
fn shared_runtime_leaves_a_programs_names_alone() {
    let source = "fn surf_exp(x: int) -> int {\n    return x + 1;\n}\n\nfn main() {\n    printf(\"%d %.6f %.6f\\n\", surf_exp(4), exp(1.0), log(2.0));\n}\n";
    for config in common::configs() {
        let dir = workspace(&format!("shared-names-{}", config.label().replace(['/', '+'], "-")), source);
        let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), "--shared-runtime", "--run"], &dir);
        assert_eq!((r.code, r.stdout.as_str()), (0, "5 2.718282 0.693147\n"), "{}: {}", config.label(), r.stderr);
    }
}

#[test]
fn verbose_shows_ir_assembly_and_tools() {
    let config = common::configs()[0];
    let dir = workspace("verbose", PROGRAM);
    let r = surf(&["prog.sf", "-t", config.target.name(), "-b", config.backend.name(), "-v"], &dir);
    assert_eq!(r.code, 0, "{}", r.stderr);
    let section = format!("---- {} ({})", config.backend.name().to_uppercase(), config.target);
    for expected in ["---- IR ----", "Function", section.as_str(), "assembler: "] {
        assert!(r.stderr.contains(expected), "missing {expected:?} in:\n{}", r.stderr);
    }
}

#[test]
fn errors_are_reported_cleanly() {
    let dir = workspace("errors", "fn main() {\n    let x = 1;\n    y = 1;\n}\n");

    // errors in the program: rustc-style, with the file, line, column and source line
    let r = surf(&["prog.sf"], &dir);
    assert_eq!(r.code, 1);
    assert_eq!(
        r.stderr.replace("\r\n", "\n"),
        "error: cannot find variable `y` in this scope\n \
         --> prog.sf:3:5\n  \
          |\n\
         3 |     y = 1;\n  \
          |     ^ not found in this scope\n  \
          |\n  \
          = help: a variable with a similar name exists: `x`\n\
         \n\
         error: could not compile `prog.sf` due to 1 previous error\n"
    );
    assert!(!dir.join("prog.asm").exists(), "nothing is written when the program has errors");

    // no `main`: an error only when building a program
    std::fs::write(dir.join("lib.sf"), "fn helper() {\n}\n").unwrap();
    let r = surf(&["lib.sf"], &dir);
    assert_eq!(r.code, 1);
    assert!(r.stderr.starts_with("error: `main` function not found in `lib.sf`"), "{}", r.stderr);
    assert_eq!(surf(&["lib.sf", "--emit", "asm"], &dir).code, 0);

    let r = surf(&["missing.sf"], &dir);
    assert_eq!(r.code, 1);
    assert!(r.stderr.contains("error: cannot read missing.sf"), "{}", r.stderr);

    for (args, message) in [
        (&["--backend", "gas"][..], "unknown backend"),
        (&["--target", "beos"], "unknown target"),
        (&["-t", "win32", "-b", "nasm", "-l", "direct"], "direct linker only works with the fasm backend"),
        (&["-t", "linux", "-b", "masm"], "only targets Windows"),
        (&["-t", "macos", "-b", "fasm"], "macOS"),
        (&["--emit", "asm", "--run"], "--run needs an executable"),
        (&["prog.sf", "-o", "prog.asm"], "would be overwritten"),
    ] {
        let r = surf(args, &dir);
        assert_eq!(r.code, 2, "{args:?}: {}", r.stderr);
        assert!(r.stderr.contains(message) && r.stderr.contains("usage:"), "{args:?}: {}", r.stderr);
    }
}

#[test]
fn setup_skips_installed_tools() {
    let dir = common::scratch_dir("cli/setup-installed");
    // NASM is installed on every machine that runs the tests
    let r = surf(&["--setup", "nasm"], &dir);
    assert_eq!(r.code, 0, "{}{}", r.stdout, r.stderr);
    assert!(r.stdout.contains("nasm: already installed at"), "{}", r.stdout);
}

/// Downloads the real packages (network) into a scratch tools folder and checks they unpack;
/// nothing downloaded is run. `cargo test --test cli -- --ignored`
#[test]
#[ignore]
fn setup_downloads_and_verifies_packages() {
    let tools = common::scratch_dir("cli/setup-download/tools");
    let packages: &[(&str, &str)] = if cfg!(windows) {
        &[("fasm", r"fasm\FASM.EXE"), ("golink", r"golink\GoLink.exe"), ("nasm", r"nasm\nasm.exe")]
    } else if cfg!(target_os = "linux") {
        &[("fasm", "fasm/fasm.x64")]
    } else {
        &[]
    };
    for (target, file) in packages {
        let out = Command::new(env!("CARGO_BIN_EXE_surf"))
            .args(["--setup", target, "--force"])
            .env("SURF_TOOLS_DIR", &tools)
            .output()
            .unwrap();
        let stdout = common::normalise(&out.stdout);
        assert!(out.status.success(), "{target}: {stdout}{}", common::normalise(&out.stderr));
        assert!(stdout.contains("checksum ok"), "{target}: {stdout}");
        assert!(tools.join(file).exists(), "{target}: {file} missing after setup");
    }
}

/// Visual Studio's own MASM (ml.exe / ml64.exe), with every linker that can take its output.
#[cfg(windows)]
#[test]
fn visual_studio_masm_works_with_every_linker() {
    use surf_lang::backend::Arch;
    let mut tried = 0;
    for (target, arch, assembler) in [(Target::WINDOWS_X86, Arch::X86, "ml.exe"), (Target::WINDOWS_X64, Arch::X64, "ml64.exe")] {
        let Some(dir) = toolchain::msvc_bin_dir(arch) else { continue };
        let ml = dir.join(assembler);
        for linker in Linker::ALL.into_iter().filter(|l| l.supports(Backend::MASM32, target) && linker_installed(*l, target)) {
            let ws = workspace(&format!("vs-ml-{target}-{}", linker.name()), PROGRAM);
            let r = surf(&["prog.sf", "-t", target.name(), "-b", "masm", "--assembler", &ml.display().to_string(), "-l", linker.name(), "--run"], &ws);
            assert_eq!((r.code, r.stdout.as_str()), (0, EXPECTED), "VS {assembler} + {}: {}", linker.name(), r.stderr);
            tried += 1;
        }
    }
    if tried == 0 {
        eprintln!("skipped: Visual Studio's C++ tools are not installed");
    }
}

/// A program's arguments, in every language's way of reading them: the same on every target, at every level.
#[test]
fn programs_read_their_arguments() {
    let given = ["a b", "say \"hi\"", "été 😀", "", "c:\\d\\", "\\\\\"q", "-x"];
    let all = given.map(|a| format!("{a}\n")).concat();
    let programs = [
        ("c", "int main(int argc, char** argv) { for (int i = 1; i < argc; i++) printf(\"%s\\n\", argv[i]); return argc; }", 8),
        ("pointers", "fn main(argc: int, argv: **u8) -> int { let i = 1; while argv[i] != null { print(str(argv[i])); i += 1; } return i - argc; }", 0),
        ("python", "import sys\ndef main():\n    for a in sys.argv[1:]:\n        print(a)\n    sys.exit(len(sys.argv))\n", 8),
        ("rust", "use std::env;\nfn main() { let args: Vec<String> = env::args().collect(); for a in std::env::args().skip(1) { print(a); } std::process::exit(args.len()); }", 8),
        // (a global reads them before `main`'s first line)
        ("go", "import \"os\"\nlet args = os.Args[1:];\nfn main() { for _, a := range args { print(a); } os.Exit(len(os.Args)); }", 8),
        ("javascript", "fn main() { const args = process.argv.slice(2); for (const a of args) { print(a); } process.exit(process.argv.length); }", 9),
        ("java", "class Program { public static void main(String[] args) { for (String a : args) { print(a); } } }", 0),
        ("csharp", "class Program { static int Main(string[] args) { foreach (string a in args) { print(a); } return args.Length; } }", 7),
    ];
    let mut jobs = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| common::target_usable(*t)) {
        for level in ["-O0", "-O1", "-O2", "-O3", "-Os"] {
            jobs.extend(programs.iter().map(|p| (target, level, p)));
        }
    }
    let failures: Vec<String> = common::parallel_map(&jobs, |(target, level, (name, source, code))| {
        let dir = workspace(&format!("arguments-{target}{level}-{name}"), source);
        let exe = exe_name(*target);
        let built = surf(&["prog.sf", "-t", target.name(), level, "-o", &exe], &dir);
        if built.code != 0 {
            return Some(format!("{target} {level} {name}: {}", built.stderr));
        }
        let ran = Command::new(dir.join(&exe)).args(given).output().expect("run the program");
        let (stdout, exit) = (common::normalise(&ran.stdout), ran.status.code());
        (stdout != all || exit != Some(*code)).then(|| format!("{target} {level} {name}: exit {exit:?}, printed {stdout:?}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(!jobs.is_empty());
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// What several threads print at once, more than any buffer holds, comes out whole, each line once.
#[test]
fn what_threads_print_at_once_comes_out_whole() {
    let source = r#"fn work(k: int) {
    for i in 0..3000 { printf("thread %d says line %d, and there's no more to say\n", k, i); }
}
fn main() {
    var wg sync.WaitGroup;
    for k in 0..8 {
        wg.Add(1);
        go func() { work(k); wg.Done(); }();
    }
    wg.Wait();
    puts("done");
}
"#;
    let mut all: Vec<String> = (0..8).flat_map(|k| (0..3000).map(move |i| format!("thread {k} says line {i}, and there's no more to say"))).collect();
    all.sort();
    for target in Target::ALL.into_iter().filter(|t| common::target_usable(*t)) {
        let dir = workspace(&format!("threads-print-{target}"), source);
        for level in ["-O0", "-O2", "-Os"] {
            let r = surf(&["prog.sf", "-t", target.name(), level, "--run"], &dir);
            let mut lines: Vec<&str> = r.stdout.lines().collect();
            assert_eq!((r.code, lines.pop()), (0, Some("done")), "{target} {level}: {}", r.stderr);
            lines.sort();
            assert!(lines == all, "{target} {level}: {} lines, not {}", lines.len(), all.len());
        }
    }
}

/// What a program printed is written out where it ends, though threads that nothing waits for are
/// still using the output just then. (Windows stops them before msvcrt writes out the rest, which
/// it doesn't if one held its lock: one run in seven of this program printed nothing.)
#[test]
fn threads_still_running_lose_no_output() {
    let source = r#"fn main() {
    let started = 0;
    for k in 0..4 {
        go func() {
            atomic.AddInt32(&started, 1);
            loop { fflush(0); }
        }();
    }
    while atomic.LoadInt32(&started) < 4 { }
    print("all of it");
}
"#;
    for target in Target::ALL.into_iter().filter(|t| common::target_usable(*t)) {
        let dir = workspace(&format!("still-running-{target}"), source);
        let exe = exe_name(target);
        let built = surf(&["prog.sf", "-t", target.name(), "-o", &exe], &dir);
        assert_eq!(built.code, 0, "{}", built.stderr);
        let runs: Vec<usize> = (0..60).collect();
        let lost: Vec<String> = common::parallel_map(&runs, |_| {
            let ran = Command::new(dir.join(&exe)).output().expect("run the program");
            let stdout = common::normalise(&ran.stdout);
            (stdout != "all of it\n" || ran.status.code() != Some(0)).then(|| format!("{:?}, printed {stdout:?}", ran.status.code()))
        })
        .into_iter()
        .flatten()
        .collect();
        assert!(lost.is_empty(), "{target}: {} of {} runs: {}", lost.len(), runs.len(), lost[0]);
    }
}

/// The main file is known by whatever name it's reached: a file it reads may read it in turn, however the program was
/// named; and the folder of the output is made, if there's none, but not where a file is in its place.
#[test]
fn a_main_file_read_again_and_an_output_folder_that_is_not_there() {
    let dir = workspace("main-again", "#pragma once\n#include \"other.sf\"\nfn one() -> int { return 1; }\nfn main() { printf(\"%d %d\\n\", one(), two()); }\n");
    std::fs::write(dir.join("other.sf"), "#pragma once\n#include \"prog.sf\"\nfn two() -> int { return 2; }\n").unwrap();
    std::fs::write(dir.join("first.sf"), "import second\nfn main() { printf(\"%d\\n\", three()); }\n").unwrap();
    std::fs::write(dir.join("second.sf"), "import first\nfn three() -> int { return 3; }\n").unwrap();
    std::fs::write(dir.join("itself.sf"), "#include \"itself.sf\"\nfn main() { }\n").unwrap();
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let _ = std::fs::remove_dir_all(dir.join("made"));
    let host = Target::host();
    let exe = format!("made/deep/{}", exe_name(host));
    for (at, main, printed) in [(".", "prog.sf", "1 2\n"), ("sub", "../prog.sf", "1 2\n"), (".", "first.sf", "3\n"), ("sub", "../first.sf", "3\n")] {
        let at = dir.join(at);
        let built = surf(&[main, "-o", &exe], &at);
        assert_eq!(built.code, 0, "{main}: {}", built.stderr);
        let ran = Command::new(at.join(&exe)).output().expect("run the program");
        assert_eq!(common::normalise(&ran.stdout), printed, "{main}");
    }
    let itself = surf(&["itself.sf"], &dir);
    assert!(itself.code != 0 && itself.stderr.contains("`itself.sf` includes itself"), "{}", itself.stderr);
    let in_a_file = surf(&["first.sf", "-o", &format!("prog.sf/deep/{}", exe_name(host))], &dir);
    assert!(in_a_file.code != 0 && in_a_file.stderr.contains("cannot create prog.sf"), "{}", in_a_file.stderr);
}
