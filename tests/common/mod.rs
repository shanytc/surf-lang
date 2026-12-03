//! Shared helpers for the integration tests.
//!
//! Builds and runs Sulfur programs (Sulfur -> MASM/NASM/FASM -> COFF object -> link.exe -> exe)
//! and C reference programs (gcc/clang). Every run has a timeout, and a crash or non-zero exit is
//! an error, so a broken program fails its test instead of hanging the suite or passing by accident.
//!
//! Assemblers and the linker are found and run by `sulfur_lang::toolchain` (the same code the
//! CLI uses; see there for tool locations). The C compiler is gcc on PATH, or `SULFUR_CC`.
#![allow(dead_code)] // each test binary uses a different subset

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};
use sulfur_lang::backend::{Backend, Format};
use sulfur_lang::toolchain::{self, Linker};

/// Every assembler backend; differential tests run each program through all of them, each
/// with its default toolchain (`toolchain::default_linker`).
pub const BACKENDS: [Backend; 3] = [Backend::MASM32, Backend::NASM, Backend::FASM];

/// `backend+linker`, e.g. `fasm+direct`, for test messages.
pub fn label(backend: Backend) -> String {
    format!("{}+{}", backend.name(), toolchain::default_linker(backend).name())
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

/// Compile Sulfur for `backend` into `format`; a compiler panic becomes an `Err` with its message.
pub fn compile_sulfur(src: &str, backend: Backend, format: Format) -> Result<(String, Vec<String>), String> {
    std::panic::catch_unwind(|| sulfur_lang::compile_to(src, backend, format))
        .map_err(|payload| format!("Sulfur compiler panicked: {}", panic_message(payload.as_ref())))
}

/// Compile and run a Sulfur program with `backend` and its default linker; returns its stdout.
pub fn run_sulfur(name: &str, src: &str, backend: Backend) -> Result<String, String> {
    run_sulfur_with(name, src, backend, toolchain::default_linker(backend))
}

/// Compile and run a Sulfur program with `backend` and `linker`; returns its stdout.
pub fn run_sulfur_with(name: &str, src: &str, backend: Backend, linker: Linker) -> Result<String, String> {
    let (asm, libs) = compile_sulfur(src, backend, linker.input_format())?;
    run_asm_with(name, &asm, &libs, backend, linker)
}

/// Assemble generated object-format assembly, link it with MASM32's linker and run it.
pub fn run_asm(name: &str, asm: &str, libs: &[String], backend: Backend) -> Result<String, String> {
    run_asm_with(name, asm, libs, backend, Linker::Masm)
}

/// Assemble generated assembly, link it with `linker` (or, for `direct`, let FASM write the
/// executable) and run it; returns its stdout.
pub fn run_asm_with(name: &str, asm: &str, libs: &[String], backend: Backend, linker: Linker) -> Result<String, String> {
    // a missing tool stops the whole test with one clear message instead of failing every case
    let assembler = toolchain::find_assembler(backend).unwrap_or_else(|e| panic!("{e}"));

    let dir = scratch_dir(&format!("{name}/{}-{}", backend.name(), linker.name()));
    let asm_path = dir.join("prog.asm");
    std::fs::write(&asm_path, asm).map_err(|e| format!("cannot write prog.asm: {e}"))?;
    let exe = dir.join("prog.exe");

    if linker == Linker::Direct {
        toolchain::assemble(backend, &assembler, &asm_path, &exe)?;
    } else {
        let obj = dir.join("prog.obj");
        toolchain::assemble(backend, &assembler, &asm_path, &obj)?;
        let tools = toolchain::find_linker(linker).unwrap_or_else(|e| panic!("{e}"));
        toolchain::link(linker, &tools, &obj, libs, &exe)?;
    }
    run_exe(&exe, &dir)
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
