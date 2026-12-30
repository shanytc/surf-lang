//! Shared helpers for the integration tests.
//!
//! Builds and runs Surf programs (Surf -> MASM/NASM/FASM -> object -> linker -> executable)
//! and C reference programs (gcc/clang). Every run has a timeout, and a crash or non-zero exit is
//! an error, so a broken program fails its test instead of hanging the suite or passing by accident.
//!
//! The differential tests run every program on each `Config` (target x backend, with the
//! backend's default linker) that can run on this machine: windows-x86 and windows-x64 on
//! Windows, linux-x86 and linux-x64 on Linux, macos-x64 on macOS. Configurations whose tools
//! aren't installed are skipped with a note, or fail the tests if SURF_REQUIRE_ALL is set (CI).
//!
//! Assemblers and linkers are found and run by `surf_lang::toolchain` (the same code the
//! CLI uses). The C compiler is `SURF_CC`, else gcc on Windows and cc elsewhere.
#![allow(dead_code)] // each test binary uses a different subset

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use surf_lang::backend::{Backend, Cpu, Format, Opt, Target};
use surf_lang::toolchain::{self, Linker};

/// One way of building a program: a target, a backend, that backend's default linker, how much
/// to optimize, and the instruction sets the program may use (`--cpu`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub target: Target,
    pub backend: Backend,
    pub linker: Linker,
    pub opt: Opt,
    pub cpu: Cpu,
}

impl Config {
    pub fn new(target: Target, backend: Backend) -> Config {
        Config { target, backend, linker: toolchain::default_linker(backend, target), opt: Opt::default(), cpu: Cpu::default() }
    }

    /// Whether it's Surf's own way of making programs for 64-bit Linux, all in the compiler (see `toolchain::linux_program`).
    pub fn made_here(&self) -> bool {
        self.backend == Backend::MASM32 && self.target == Target::LINUX_X64
    }

    /// e.g. `windows-x64/nasm+msvc/O2`, or `windows-x64/nasm+msvc/O3+avx2`
    pub fn label(&self) -> String {
        let cpu = if self.cpu == Cpu::default() { String::new() } else { format!("+{}", self.cpu.name()) };
        format!("{}/{}+{}/{}{cpu}", self.target, self.backend.name(), self.linker.name(), &self.opt.name()[1..])
    }

    /// Why this configuration can't be built here, if it can't.
    /// Why this can't be built here (a missing assembler, linker or C library), if it can't.
    pub fn missing(&self) -> Option<String> {
        if let Err(e) = toolchain::find_assembler(self.backend, self.target) {
            return Some(e);
        }
        if self.linker != Linker::Direct {
            if let Err(e) = toolchain::find_linker(self.linker, self.target) {
                return Some(e);
            }
        }
        if self.target == Target::LINUX_X86 && !linux_x86_libc() {
            return Some("no 32-bit C library (install gcc-multilib)".to_string());
        }
        None
    }
}

/// Every configuration that can run on this machine and whose tools are installed.
pub fn configs() -> &'static [Config] {
    static CONFIGS: OnceLock<Vec<Config>> = OnceLock::new();
    CONFIGS.get_or_init(|| {
        let require_all = std::env::var_os("SURF_REQUIRE_ALL").is_some();
        let mut available = Vec::new();
        for target in Target::ALL.into_iter().filter(|t| t.runs_on_host()) {
            for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
                let config = Config::new(target, backend);
                match config.missing() {
                    None => available.push(config),
                    Some(why) if require_all => panic!("{} can't be tested: {why}", config.label()),
                    Some(why) => eprintln!("note: skipping {}: {why}", config.label()),
                }
            }
        }
        assert!(!available.is_empty(), "no target/backend can be built on this machine");
        available
    })
}

/// The optimization levels the tests check for `target`: `-O0`, the default, and `-O1`, `-O3` and `-Os`
/// where they're other ways of making the code (64-bit targets).
pub fn levels(target: Target) -> Vec<Opt> {
    let mut levels = vec![Opt::O0, Opt::default()];
    if target.is_64_bit() && !levels.contains(&Opt::O3) {
        levels.push(Opt::O1);
        levels.push(Opt::O3);
        levels.push(Opt::Os);
    }
    levels
}

/// The instruction sets above SSE2 that `-O3` programs are also checked with (see `cpus`).
pub const WIDER: [Cpu; 2] = [Cpu::Avx2, Cpu::Avx512];

/// The levels of `--cpu` the tests run programs with: the default, whose loops are done with AVX2 where the CPU has it,
/// SSE2 alone, and each wider one this machine's CPU has (`-O3` on 64-bit targets does loops in vector registers as wide
/// as those).
pub fn cpus() -> Vec<Cpu> {
    [Cpu::default(), Cpu::Sse2].into_iter().chain(WIDER.into_iter().filter(|c| *c <= Cpu::native())).collect()
}

/// The program `asm`, made for any CPU, as it runs on one without AVX2: what it finds out of its CPU as it starts is
/// left out (`x64::CodeGen::wider`, `by_cpu`). None if it doesn't ask.
pub fn without_avx2(asm: &str) -> Option<String> {
    let mut asks = 0;
    let mut out = String::with_capacity(asm.len());
    for line in asm.lines() {
        let code = line.trim_start();
        if code.starts_with("mov ") && code.contains("__sf_cpu_fused") && code.ends_with(", ebx") {
            asks += 1;
            continue;
        }
        if code.starts_with("call") && code.contains("__sf_cpu_has_fma") {
            asks += 1;
            out.push_str("    xor eax, eax\n");
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    assert!(asks <= 1, "the processor is asked {asks} times");
    (asks == 1).then_some(out)
}

/// Every configuration of `configs`, at each optimization level the tests check (see `levels`),
/// and at `-O3` on 64-bit targets with each wider `--cpu` this machine has (see `cpus`): an
/// optimized program must do exactly what the unoptimized one does.
pub fn every_level() -> &'static [Config] {
    static ALL: OnceLock<Vec<Config>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Vec::new();
        for c in configs() {
            for opt in levels(c.target) {
                all.push(Config { opt, ..*c });
            }
            if c.target.is_64_bit() {
                for cpu in cpus().into_iter().skip(1) {
                    all.push(Config { opt: Opt::O3, cpu, ..*c });
                }
            }
        }
        all
    })
}

/// Every configuration of `every_level`, and on 64-bit Linux Surf's own way of making a program, all in the compiler, at
/// the same levels (see `Config::made_here`): what `surf prog.sf` does there. (Not for AVX-512, whose instructions its
/// assembler doesn't know: `surf` makes such a program with NASM and `cc`, which is another of these.)
pub fn every_way() -> &'static [Config] {
    static ALL: OnceLock<Vec<Config>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = every_level().to_vec();
        let others: Vec<Config> = all.iter().filter(|c| c.target == Target::LINUX_X64 && c.backend == Backend::NASM && c.cpu != Cpu::Avx512).copied().collect();
        all.extend(others.into_iter().map(|c| Config { backend: Backend::MASM32, linker: Linker::Surf, ..c }));
        all
    })
}

/// Whether programs for `target` can be built and run here (32-bit Linux needs gcc-multilib).
pub fn target_usable(target: Target) -> bool {
    target.runs_on_host() && (target != Target::LINUX_X86 || linux_x86_libc())
}

/// Whether `cc -m32` can build programs (32-bit Linux needs gcc-multilib).
fn linux_x86_libc() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| {
        let dir = scratch_dir("probe-m32");
        let _ = std::fs::write(dir.join("p.c"), "int main(void) { return 0; }\n");
        Command::new("cc")
            .current_dir(&dir)
            .args(["-m32", "-o", "p", "p.c"])
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

/// How long a compiled program may run before it counts as hung: of processor time, where that can be asked (one
/// that a busy machine keeps waiting for a processor isn't hung).
pub const RUN_TIMEOUT: Duration = Duration::from_secs(10);

/// How long one may take by the clock that hasn't had `RUN_TIMEOUT` of processor time: it waits for something.
const WAIT_TIMEOUT: Duration = Duration::from_secs(60);

/// Lines of tool or program output kept in error messages.
const MAX_LINES: usize = 15;

/// A fresh, empty scratch directory under cargo's tmp dir for integration tests.
pub fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("cannot create {}: {e}", dir.display()));
    dir
}

/// Compile Surf; compile errors (rendered) and compiler panics become an `Err`.
pub fn compile_surf(src: &str, backend: Backend, target: Target, format: Format, opt: Opt) -> Result<(String, Vec<String>), String> {
    compile_surf_for(src, backend, target, format, opt, Cpu::default())
}

/// Like `compile_surf`, for a CPU with the instruction sets of `cpu`.
pub fn compile_surf_for(src: &str, backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Result<(String, Vec<String>), String> {
    match std::panic::catch_unwind(|| surf_lang::try_compile_with(src, backend, target, format, opt, cpu)) {
        Ok(Ok(compiled)) => Ok(compiled),
        Ok(Err(errors)) => Err(format!("Surf reported errors:
{}", errors.render("input.sf"))),
        Err(payload) => Err(format!("Surf compiler panicked: {}", panic_message(payload.as_ref()))),
    }
}

/// Compile and run a Surf program with `config`; returns its stdout.
pub fn run_surf(name: &str, src: &str, config: &Config) -> Result<String, String> {
    let exe = build_surf(name, src, config)?;
    run_exe(&exe, exe.parent().unwrap())
}

/// Compile the Surf program in file `path` (and the files it uses), with names `defines`
/// defined (`-D`); compile errors (rendered) and compiler panics become an `Err`.
pub fn compile_surf_file(path: &Path, defines: &[(String, String)], backend: Backend, target: Target, format: Format, opt: Opt) -> Result<(String, Vec<String>), String> {
    compile_surf_file_for(path, defines, backend, target, format, opt, Cpu::default())
}

/// Like `compile_surf_file`, for a CPU with the instruction sets of `cpu`.
pub fn compile_surf_file_for(path: &Path, defines: &[(String, String)], backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Result<(String, Vec<String>), String> {
    match std::panic::catch_unwind(|| surf_lang::try_compile_file_with(path, defines, backend, target, format, opt, cpu)) {
        Ok(Ok(compiled)) => Ok(compiled),
        Ok(Err(errors)) => Err(format!("Surf reported errors:
{}", errors.render(&path.file_name().unwrap().to_string_lossy()))),
        Err(payload) => Err(format!("Surf compiler panicked: {}", panic_message(payload.as_ref()))),
    }
}

/// Compile and run the Surf program in file `path` with `config` and `defines`; returns its stdout.
pub fn run_surf_file(name: &str, path: &Path, defines: &[(String, String)], config: &Config) -> Result<String, String> {
    let exe = build_surf_file(name, path, defines, config)?;
    run_exe(&exe, exe.parent().unwrap())
}

/// Compile the Surf program in file `path` with `config` and `defines` into an executable; returns its path.
pub fn build_surf_file(name: &str, path: &Path, defines: &[(String, String)], config: &Config) -> Result<PathBuf, String> {
    let (asm, libs) = compile_surf_file_for(path, defines, config.backend, config.target, config.linker.input_format(), config.opt, config.cpu)?;
    if config.made_here() {
        return match make_here(name, &asm, &libs)? {
            Some(exe) => Ok(exe),
            None => build_surf_file(name, path, defines, &by_others(config)),
        };
    }
    build_asm_with(name, &asm, &libs, config.target, config.backend, config.linker)
}

/// The program of `asm` for 64-bit Linux, made by Surf alone; None where it uses more of C's library than Surf has of its
/// own, and others make it. (There's nothing else it doesn't know of.)
fn make_here(name: &str, asm: &str, libs: &[String]) -> Result<Option<PathBuf>, String> {
    let exe = scratch_dir(&format!("{name}/linux-x64-surf")).join("prog");
    let (own, runtime) = toolchain::split_runtime(asm);
    match toolchain::linux_program(&toolchain::code_parts(Backend::MASM32, Target::LINUX_X64, own), runtime, libs, &exe) {
        Ok(()) => Ok(Some(exe)),
        Err(what) if what.contains("C's library") => Ok(None),
        Err(what) => Err(format!("Surf's own assembler and linker don't know {what}")),
    }
}

/// How `config`'s program is made where Surf doesn't make it alone.
fn by_others(config: &Config) -> Config {
    Config { backend: Backend::NASM, linker: Linker::Cc, ..*config }
}

/// Compile and run a Surf program for `target` with `backend` and `linker`; returns its stdout.
pub fn run_surf_with(name: &str, src: &str, target: Target, backend: Backend, linker: Linker) -> Result<String, String> {
    let (asm, libs) = compile_surf(src, backend, target, linker.input_format(), Opt::default())?;
    run_asm_with(name, &asm, &libs, target, backend, linker)
}

/// Assemble 32-bit Windows assembly, link it with the backend's default linker and run it.
pub fn run_asm(name: &str, asm: &str, libs: &[String], backend: Backend) -> Result<String, String> {
    let target = Target::WINDOWS_X86;
    run_asm_with(name, asm, libs, target, backend, toolchain::default_linker(backend, target))
}

/// Assemble generated assembly, link it with `linker` (or, for `direct`, let FASM write the
/// executable) and run it; returns its stdout.
pub fn run_asm_with(name: &str, asm: &str, libs: &[String], target: Target, backend: Backend, linker: Linker) -> Result<String, String> {
    let exe = build_asm_with(name, asm, libs, target, backend, linker)?;
    run_exe(&exe, exe.parent().unwrap())
}

/// Compile a Surf program with `config` into an executable; returns its path.
pub fn build_surf(name: &str, src: &str, config: &Config) -> Result<PathBuf, String> {
    let (asm, libs) = compile_surf_for(src, config.backend, config.target, config.linker.input_format(), config.opt, config.cpu)?;
    if config.made_here() {
        return match make_here(name, &asm, &libs)? {
            Some(exe) => Ok(exe),
            None => build_surf(name, src, &by_others(config)),
        };
    }
    build_asm_with(name, &asm, &libs, config.target, config.backend, config.linker)
}

/// Assemble generated assembly and link it with `linker` (or, for `direct`, let FASM write the
/// executable); returns the executable's path.
pub fn build_asm_with(name: &str, asm: &str, libs: &[String], target: Target, backend: Backend, linker: Linker) -> Result<PathBuf, String> {
    // a missing tool stops the whole test with one clear message instead of failing every case
    // (the one a build uses: for MASM's 64-bit code the one built in, which `tests/assembler.rs` compares with `ml64`)
    toolchain::can_assemble(backend, target).unwrap_or_else(|e| panic!("{e}"));

    let dir = scratch_dir(&format!("{name}/{target}-{}-{}", backend.name(), linker.name()));
    let asm_path = dir.join("prog.asm");
    let exe = dir.join(format!("prog{}", target.exe_suffix()));

    if linker == Linker::Direct {
        toolchain::assemble_text(backend, target, None, asm, &asm_path, &exe)?;
    } else {
        // (the program's object and its runtime's, linked together)
        let obj = dir.join(format!("prog.{}", target.obj_extension()));
        let objs = toolchain::assemble_text(backend, target, None, asm, &asm_path, &obj)?;
        let objs: Vec<&Path> = objs.iter().map(PathBuf::as_path).collect();
        let tools = toolchain::find_linker(linker, target).unwrap_or_else(|e| panic!("{e}"));
        toolchain::link_all(linker, target, &tools, &objs, libs, &exe)?;
    }
    Ok(exe)
}

/// The C compiler used for reference programs: `SURF_CC`, else gcc on Windows and cc elsewhere.
pub fn c_compiler() -> String {
    std::env::var("SURF_CC").unwrap_or_else(|_| if cfg!(windows) { "gcc" } else { "cc" }.to_string())
}

const REF_EXE: &str = if cfg!(windows) { "ref.exe" } else { "ref" };

/// On Windows, MinGW-w64's gcc, a second C compiler for reference programs, if there is one:
/// `SURF_MINGW` (empty for none), else MSYS2's (in `C:\msys64\ucrt64` or `mingw64`). It
/// compiles a program's `_WIN32` code, as Surf does, where Cygwin's gcc compiles its POSIX code.
pub fn mingw_compiler() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    if let Ok(path) = std::env::var("SURF_MINGW") {
        return (!path.is_empty()).then(|| PathBuf::from(path));
    }
    [r"C:\msys64\ucrt64\bin\gcc.exe", r"C:\msys64\mingw64\bin\gcc.exe"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists() && p.as_os_str() != c_compiler().as_str())
}

/// Compile and run a C reference program; returns its stdout. With a second C compiler
/// (`mingw_compiler`), the program is made and run with that one too, and must print the same.
pub fn run_c(name: &str, src: &str) -> Result<String, String> {
    let exe = compile_c(name, src)?;
    let printed = run_exe(&exe, exe.parent().unwrap())?;
    if let Some(mingw) = mingw_compiler() {
        let mingw = mingw.to_string_lossy().into_owned();
        let exe = compile_c_with(&format!("{name}/mingw"), src, &mingw)?;
        let theirs = run_exe(&exe, exe.parent().unwrap())?;
        if theirs != printed {
            let at = printed.lines().zip(theirs.lines()).position(|(a, b)| a != b).unwrap_or(printed.lines().count().min(theirs.lines().count()));
            let line = |text: &str| text.lines().nth(at).unwrap_or("(nothing)").to_string();
            return Err(format!(
                "the C program prints differently made by `{mingw}`, at line {}:\n  {}: {:?}\n  {mingw}: {:?}",
                at + 1,
                c_compiler(),
                line(&printed),
                line(&theirs)
            ));
        }
    }
    Ok(printed)
}

/// Compile a C program (without running it); returns the executable's path.
pub fn compile_c(name: &str, src: &str) -> Result<PathBuf, String> {
    compile_c_with(name, src, &c_compiler())
}

/// Compile a C program with C compiler `cc`; returns the executable's path.
pub fn compile_c_with(name: &str, src: &str, cc: &str) -> Result<PathBuf, String> {
    let dir = scratch_dir(&format!("{name}/c"));
    std::fs::write(dir.join("ref.c"), src).map_err(|e| format!("cannot write ref.c: {e}"))?;

    // -fwrapv: signed overflow wraps around, like Surf's 32-bit x86 arithmetic;
    // -ffp-contract=off: `a * b + c` rounded twice, as Surf does (clang on an ARM Mac fuses it
    // into one multiply-add by default, which rounds once)
    let mut command = Command::new(cc);
    command.current_dir(&dir).args(["-O0", "-fwrapv", "-ffp-contract=off", "-w", "-o", REF_EXE, "ref.c", "-lm"]);
    // (a program with threads: POSIX's, which MinGW's gcc has too)
    if src.contains("#include <pthread.h>") {
        command.arg("-pthread");
    }
    // (the compiler's own folder first on the PATH: MinGW's finds its DLLs there)
    if let Some(folder) = Path::new(cc).parent().filter(|f| !f.as_os_str().is_empty()) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let joined = std::env::join_paths(std::iter::once(folder.to_path_buf()).chain(std::env::split_paths(&path))).expect("a PATH");
        command.env("PATH", joined);
    }
    let out = command.output().unwrap_or_else(|e| panic!("cannot start C compiler `{cc}` ({e}); put gcc or clang on PATH or set SURF_CC"));
    if !out.status.success() {
        return Err(format!("C compiler `{cc}` failed:\n{}", tool_output(&out)));
    }
    Ok(dir.join(REF_EXE))
}

/// Run an executable with a timeout; returns its stdout with line endings normalised to `\n`.
fn run_exe(exe: &Path, dir: &Path) -> Result<String, String> {
    let mut command = Command::new(exe);
    command.current_dir(dir).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // (a program this process has just written may be "busy" on Linux: another thread was starting a program of its own
    // meanwhile, which has the file open too until it's that program. It's a matter of milliseconds)
    let first = Instant::now();
    let mut child = loop {
        match command.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && first.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(2)),
            started => break started.map_err(|e| format!("cannot start {}: {e}", exe.display()))?,
        }
    };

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
            Ok(None) if start.elapsed() > RUN_TIMEOUT && (start.elapsed() > WAIT_TIMEOUT || processor_time(&child).is_none_or(|used| used > RUN_TIMEOUT)) => {
                let doing = what_it_does(child.id());
                let _ = child.kill();
                let _ = child.wait();
                let partial = normalise(&reader.join().unwrap_or_default());
                return Err(format!(
                    "program timed out after {}s (infinite loop?); {doing}last output:\n{}",
                    start.elapsed().as_secs(),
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

/// The processor time `child` has used, all its threads together (none where it can't be asked).
#[cfg(windows)]
fn processor_time(child: &std::process::Child) -> Option<Duration> {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetProcessTimes(process: *mut std::ffi::c_void, made: *mut u64, ended: *mut u64, system: *mut u64, user: *mut u64) -> i32;
    }
    // (in tenths of a microsecond)
    let (mut made, mut ended, mut system, mut user) = (0u64, 0u64, 0u64, 0u64);
    let told = unsafe { GetProcessTimes(child.as_raw_handle(), &mut made, &mut ended, &mut system, &mut user) };
    (told != 0).then(|| Duration::from_nanos((system + user) * 100))
}

#[cfg(not(windows))]
fn processor_time(_: &std::process::Child) -> Option<Duration> {
    None
}

/// What a program that didn't end in time is doing: the processor time it has used (seconds: it goes round and
/// round; none: it waits, or never began) and what each of its threads waits for.
fn what_it_does(id: u32) -> String {
    if !cfg!(windows) {
        return String::new();
    }
    let ask = format!(
        "$p = Get-Process -Id {id}; 'processor time ' + $p.TotalProcessorTime.TotalSeconds + ' s, started ' + ((Get-Date) - $p.StartTime).TotalSeconds + ' s ago, libraries: ' + (($p.Modules | % ModuleName) -join ' '); \
         $p.Threads | % {{ 'thread ' + $_.Id + ': ' + $_.ThreadState + ' ' + $_.WaitReason + ', ' + $_.TotalProcessorTime.TotalSeconds + ' s, from ' + $_.StartAddress.ToString('x') }}"
    );
    match Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &ask]).output() {
        Ok(out) => format!("{}\n", String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n").trim()),
        Err(e) => format!("(can't ask what it does: {e})\n"),
    }
}

/// Unify line endings. Surf currently prints `\n` as `\r\r\n`; C on Windows prints `\r\n`.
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

/// How many builds and runs go on at once: one for each processor, or what `SURF_TEST_THREADS`
/// says (`SURF_TEST_THREADS=4 cargo test` to leave the machine some room).
fn workers() -> usize {
    let wanted = std::env::var("SURF_TEST_THREADS").ok().and_then(|n| n.parse::<usize>().ok());
    wanted.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get())).clamp(1, 64)
}

/// Map `f` over `items` on a thread pool (see `workers`), keeping the input order.
pub fn parallel_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new(items.iter().map(|_| None).collect());
    let workers = workers();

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
