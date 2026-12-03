//! Shared helpers for the integration tests.
//!
//! Builds and runs Sulfur programs (Sulfur -> MASM/NASM/FASM -> COFF object -> link.exe -> exe)
//! and C reference programs (gcc/clang). Every run has a timeout, and a crash or non-zero exit is
//! an error, so a broken program fails its test instead of hanging the suite or passing by accident.
//!
//! Tools (override with environment variables):
//!   MASM32 SDK  C:\masm32 (ml.exe, link.exe, libs)              SULFUR_ML
//!   NASM        %LOCALAPPDATA%\bin\NASM or C:\Program Files\NASM  SULFUR_NASM
//!   FASM        C:\fasm                                          SULFUR_FASM
//!   C compiler  gcc on PATH                                      SULFUR_CC
#![allow(dead_code)] // each test binary uses a different subset

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};
use sulfur_lang::backend::Backend;

const LINK: &str = r"C:\masm32\bin\link.exe";
const MASM_LIB_DIR: &str = r"C:\masm32\lib";

/// Every assembler backend; differential tests run each program through all of them.
pub const BACKENDS: [Backend; 3] = [Backend::MASM32, Backend::NASM, Backend::FASM];

pub fn backend_name(backend: Backend) -> &'static str {
    match backend {
        Backend::MASM32 => "masm",
        Backend::NASM => "nasm",
        Backend::FASM => "fasm",
        Backend::JavaScript => "javascript",
    }
}

/// How long a compiled program may run before it counts as hung.
pub const RUN_TIMEOUT: Duration = Duration::from_secs(10);

/// Lines of tool or program output kept in error messages.
const MAX_LINES: usize = 15;

/// A fresh, empty scratch directory under cargo's tmp dir for integration tests.
pub fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("cannot create {}: {e}", dir.display()));
    dir
}

/// Compile Sulfur for `backend`; a compiler panic becomes an `Err` carrying its message.
pub fn compile_sulfur(src: &str, backend: Backend) -> Result<(String, Vec<String>), String> {
    std::panic::catch_unwind(|| sulfur_lang::compile(src, backend))
        .map_err(|payload| format!("Sulfur compiler panicked: {}", panic_message(payload.as_ref())))
}

/// Compile and run a Sulfur program through `backend`; returns its stdout.
pub fn run_sulfur(name: &str, src: &str, backend: Backend) -> Result<String, String> {
    let (asm, libs) = compile_sulfur(src, backend)?;
    run_asm(name, &asm, &libs, backend)
}

/// Assemble (with `backend`'s assembler), link and run generated assembly; returns its stdout.
pub fn run_asm(name: &str, asm: &str, libs: &[String], backend: Backend) -> Result<String, String> {
    assert!(
        Path::new(LINK).exists(),
        "{LINK} not found: execution tests need the MASM32 SDK installed in C:\\masm32"
    );

    let dir = scratch_dir(&format!("{name}/{}", backend_name(backend)));
    std::fs::write(dir.join("prog.asm"), asm).map_err(|e| format!("cannot write prog.asm: {e}"))?;

    let (assembler, args): (PathBuf, &[&str]) = match backend {
        Backend::MASM32 => (find_tool("SULFUR_ML", &[r"C:\masm32\bin\ml.exe".into()], "MASM32 ml.exe"),
                            &["/nologo", "/c", "/coff", "/Foprog.obj", "prog.asm"]),
        Backend::NASM => (find_tool("SULFUR_NASM", &nasm_locations(), "NASM"),
                          &["-f", "win32", "-o", "prog.obj", "prog.asm"]),
        Backend::FASM => (find_tool("SULFUR_FASM", &[r"C:\fasm\FASM.EXE".into()], "FASM"),
                          &["prog.asm", "prog.obj"]),
        Backend::JavaScript => panic!("the JavaScript backend is not implemented"),
    };
    let assembled = Command::new(&assembler)
        .current_dir(&dir)
        .args(args)
        .output()
        .map_err(|e| format!("cannot start {}: {e}", assembler.display()))?;
    if !assembled.status.success() {
        return Err(format!("{} assembler failed:\n{}", backend_name(backend), tool_output(&assembled)));
    }

    let link = Command::new(LINK)
        .current_dir(&dir)
        .args(["/nologo", "prog.obj"])
        .args(libs.iter().map(|lib| format!(r"{MASM_LIB_DIR}\{lib}")))
        .args(["/SUBSYSTEM:CONSOLE", "/ENTRY:main", "/NODEFAULTLIB", "/OUT:prog.exe"])
        .output()
        .map_err(|e| format!("cannot start link.exe: {e}"))?;
    if !link.status.success() {
        return Err(format!("linker failed:\n{}", tool_output(&link)));
    }

    run_exe(&dir.join("prog.exe"), &dir)
}

/// An assembler: `$env_var` if set, otherwise the first existing default location.
fn find_tool(env_var: &str, locations: &[String], what: &str) -> PathBuf {
    if let Ok(path) = std::env::var(env_var) {
        return PathBuf::from(path);
    }
    locations
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
        .unwrap_or_else(|| panic!("{what} not found in {locations:?}: install it there or set {env_var}"))
}

fn nasm_locations() -> Vec<String> {
    let mut locations = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        locations.push(format!(r"{local}\bin\NASM\nasm.exe")); // winget per-user install
    }
    locations.push(r"C:\Program Files\NASM\nasm.exe".to_string());
    locations
}

/// The C compiler used for reference programs: `SULFUR_CC` if set, otherwise `gcc`.
pub fn c_compiler() -> String {
    std::env::var("SULFUR_CC").unwrap_or_else(|_| "gcc".to_string())
}

/// Compile and run a C reference program; returns its stdout.
pub fn run_c(name: &str, src: &str) -> Result<String, String> {
    let dir = scratch_dir(&format!("{name}/c"));
    std::fs::write(dir.join("ref.c"), src).map_err(|e| format!("cannot write ref.c: {e}"))?;

    let cc = c_compiler();
    // -fwrapv: signed overflow wraps around, like Sulfur's 32-bit x86 arithmetic
    let out = Command::new(&cc)
        .current_dir(&dir)
        .args(["-O0", "-fwrapv", "-w", "-o", "ref.exe", "ref.c"])
        .output()
        .unwrap_or_else(|e| {
            panic!("cannot start C compiler `{cc}` ({e}); put gcc or clang on PATH or set SULFUR_CC")
        });
    if !out.status.success() {
        return Err(format!("C compiler `{cc}` failed:\n{}", tool_output(&out)));
    }

    run_exe(&dir.join("ref.exe"), &dir)
}

/// Run an executable with a timeout; returns its stdout with line endings normalised to `\n`.
fn run_exe(exe: &Path, dir: &Path) -> Result<String, String> {
    let mut child = Command::new(exe)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", exe.display()))?;

    // drain stdout on another thread so a chatty program can't block on a full pipe
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });

    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() > RUN_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                let partial = normalise(&reader.join().unwrap_or_default());
                return Err(format!(
                    "program timed out after {}s (infinite loop?); last output:\n{}",
                    RUN_TIMEOUT.as_secs(),
                    last_lines(&partial)
                ));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => return Err(format!("cannot wait for {}: {e}", exe.display())),
        }
    };

    let output = normalise(&reader.join().unwrap_or_default());
    if !status.success() {
        return Err(format!("program {}; last output:\n{}", describe_exit(status), last_lines(&output)));
    }
    Ok(output)
}

/// Unify line endings. Sulfur currently prints `\n` as `\r\r\n`; C on Windows prints `\r\n`.
pub fn normalise(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\r\n", "\n").replace("\r\n", "\n")
}

/// Explain where two outputs first differ.
pub fn diff_report(expected: &str, actual: &str) -> String {
    let exp: Vec<&str> = expected.lines().collect();
    let act: Vec<&str> = actual.lines().collect();
    let Some(i) = (0..exp.len().max(act.len())).find(|&i| exp.get(i) != act.get(i)) else {
        return "outputs differ only in trailing newlines".to_string();
    };
    let show = |lines: &[&str]| lines.get(i).map_or("<no line>".to_string(), |l| format!("{l:?}"));
    format!(
        "first difference at output line {}:\n  expected: {}\n  actual:   {}\n  ({} expected lines, {} actual lines)",
        i + 1,
        show(&exp),
        show(&act),
        exp.len(),
        act.len()
    )
}

/// Map `f` over `items` on a small thread pool, keeping the input order.
pub fn parallel_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new(items.iter().map(|_| None).collect());
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8);

    std::thread::scope(|s| {
        for _ in 0..workers {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= items.len() {
                    break;
                }
                let r = f(&items[i]);
                results.lock().unwrap()[i] = Some(r);
            });
        }
    });

    results.into_inner().unwrap().into_iter().map(|r| r.expect("every item is processed")).collect()
}

pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "<non-string panic payload>".to_string()
    }
}

fn describe_exit(status: ExitStatus) -> String {
    let Some(code) = status.code() else { return "was killed".to_string() };
    let meaning = match code as u32 {
        0xC000_0005 => " (access violation)",
        0xC000_00FD => " (stack overflow)",
        0xC000_0094 => " (integer divide by zero)",
        0xC000_0095 => " (integer overflow)",
        _ => "",
    };
    format!("exited with code {code} ({:#010X}){meaning}", code as u32)
}

fn tool_output(out: &Output) -> String {
    let text = format!("{}{}", normalise(&out.stdout), normalise(&out.stderr));
    first_lines(&text)
}

fn first_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut s = lines.iter().take(MAX_LINES).copied().collect::<Vec<_>>().join("\n");
    if lines.len() > MAX_LINES {
        s.push_str(&format!("\n... ({} more lines)", lines.len() - MAX_LINES));
    }
    s
}

fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let skip = lines.len().saturating_sub(MAX_LINES);
    if lines.is_empty() {
        return "<none>".to_string();
    }
    lines[skip..].join("\n")
}
