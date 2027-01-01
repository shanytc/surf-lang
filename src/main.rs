use std::path::{Path, PathBuf};
use std::process::ExitCode;
use surf_lang::backend::{Backend, Cpu, Format, IRTranslator as IR, Opt, Target};
use surf_lang::diagnostics::{CompileError, Diagnostic};
use surf_lang::frontend::runtime::MathFrom;
use surf_lang::frontend::{c, preprocess, Parser};
use surf_lang::incremental;
use surf_lang::{setup, shared_runtime};
use surf_lang::toolchain::{self, Linker, LinkerTools};

const USAGE: &str = "\
usage: surf [options] [FILE]
       surf --setup [all|masm|nasm|fasm|golink|llvm] [--force]

Compiles a Surf program (FILE, default src/main.sf) to an executable.

build options:
  -t, --target <name>       what to build for (default: this machine, 64-bit)
                              windows-x86  windows-x64  linux-x86  linux-x64  macos-x64
  -b, --backend <name>      assembler to generate code for (default: masm on Windows,
                            nasm elsewhere)
                              masm   MASM (ml.exe / ml64.exe), Windows targets
                              nasm   NASM, every target
                              fasm   FASM, Windows and Linux targets
  -l, --linker <name>       how the executable is made (default: the backend's own toolchain)
                              surf    the one built in          default on windows-x64 (not fasm)
                              masm    MASM32's link.exe         default for masm, windows-x86
                              direct  FASM writes the .exe      default for fasm on Windows
                              msvc    Visual Studio's link.exe  Windows
                              lld     LLVM's lld-link           Windows
                              golink  GoLink                    Windows
                              cc      the system C compiler     default on Linux and macOS
                            nasm has no linker of its own: for windows-x86 it uses the first
                            installed of masm, msvc, golink, lld
  -o, --output <path>       output file (default: FILE's name, in the current directory, with
                            .asm / .obj or .o / .exe or nothing; intermediates go next to it)
      --emit <kind>         what to produce: asm, obj or exe (default: exe)
  -r, --run                 run the program after building it; exit with its exit code
  -v, --verbose             print the IR, the generated assembly and the tools used
      --assembler <path>    use this assembler executable instead of looking for one
      --linker-path <path>  use this linker executable instead of looking for one
  -D NAME[=value]           define NAME (as 1, or as value) for the program's `#ifdef`s and
                            macros; also -DNAME
  -O0, -O1, -O2, -O3, -Os   how much to optimize (default: -O2; -O0 is the quickest
                            to build, -O2 and -O3 give the fastest code, -Os the
                            smallest); -O alone is -O2
      --no-checks           don't check indexes, divisors and null pointers while the
                            program runs (as C doesn't): smaller and faster, but a
                            mistake goes unnoticed
      --clean               build all of the program: a big one built again after a change
                            has only the functions that changed made again, with what's
                            kept beside it in FILE.surf-cache
      --clib                C's math functions (exp, log, sin, pow, ...) are the
                            system's C library's, as C's are, not Surf's own (which
                            give the double nearest the true value on every system)
      --shared-runtime      C's math functions are Surf's own, in a library beside the
                            program (surf.dll, libsurf.so or libsurf.dylib, made if
                            it isn't there), not in the program: smaller, and programs
                            in one folder share it
      --cpu <name>          the instruction sets the program may use: any (default:
                            every 64-bit x86 CPU, and AVX2 where it has it), sse2,
                            avx2, avx512, or native (this machine's); a program for
                            avx2 or avx512 checks the CPU as it starts

setup:
      --setup [target]      download, verify (SHA-256) and install tools, then exit;
                            target: all (default), masm, nasm, fasm, golink or llvm
      --force               with --setup: reinstall even if already installed

  -h, --help                print this help

exit status: 0 success, 1 build error, 2 bad arguments; with --run, the program's own.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Emit {
    Asm,
    Obj,
    Exe,
}

impl std::str::FromStr for Emit {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        match s.to_ascii_lowercase().as_str() {
            "asm" => Ok(Emit::Asm),
            "obj" | "o" => Ok(Emit::Obj),
            "exe" => Ok(Emit::Exe),
            _ => Err(format!("unknown --emit kind `{s}` (expected asm, obj or exe)")),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Options {
    input: PathBuf,
    output: Option<PathBuf>,
    target: Target,
    /// None: the target's default (`Backend::default_for`)
    backend: Option<Backend>,
    /// None: the backend's default (`toolchain::default_linker`)
    linker: Option<Linker>,
    emit: Emit,
    run: bool,
    verbose: bool,
    assembler: Option<PathBuf>,
    linker_path: Option<PathBuf>,
    /// `-D NAME=value`: names the program's `#ifdef`s and macros see
    defines: Vec<(String, String)>,
    /// `-O0`, `-O1`, `-O2`, `-O3`: how much to optimize
    opt: Opt,
    /// `--cpu`: the instruction sets the program may use
    cpu: Cpu,
    /// `--no-checks` turns this off: indexes, divisors and null pointers aren't checked while the
    /// program runs
    checks: bool,
    /// `--clean`: build it all, whatever is left of an earlier build
    clean: bool,
    /// where C's math functions (`exp`, `sin`, ...) come from: `--clib`, `--shared-runtime`
    math: Math,
}

/// Where a program's math functions come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Math {
    /// Surf's own, in the program
    #[default]
    Own,
    /// `--clib`: the system's C library
    CLibrary,
    /// `--shared-runtime`: Surf's own, in a library beside the program (see `shared_runtime`)
    Shared,
}

impl Options {
    fn math_from(&self) -> MathFrom {
        match self.math {
            Math::Own => MathFrom::Own,
            Math::CLibrary => MathFrom::CLibrary,
            Math::Shared => MathFrom::Shared(self.cpu),
        }
    }

    fn backend(&self) -> Backend {
        self.backend.unwrap_or_else(|| Backend::default_for(self.target))
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Action {
    Build(Options),
    Setup { target: String, force: bool },
    Help,
}

#[global_allocator]
static MEMORY: surf_lang::fast::Blocks = surf_lang::fast::Blocks;

/// The compiler runs on a thread with room for code nested deeply (a sum of thousands of parts, say): Windows' first
/// thread has 1 MB. What isn't used is only addresses, which a 32-bit compiler has fewer of.
fn main() -> ExitCode {
    let room = if cfg!(target_pointer_width = "64") { 512 << 20 } else { 128 << 20 };
    if room_here() >= room {
        return started();
    }
    match std::thread::Builder::new().stack_size(room).spawn(started).map(|thread| thread.join()) {
        Ok(Ok(code)) => code,
        Ok(Err(_)) => ExitCode::FAILURE,
        Err(_) => started(),
    }
}

/// The room the thread it's called on has in all, where it can be asked: as much as a thread would be started for, if
/// the compiler was linked to have it at once (see `build.rs`).
fn room_here() -> usize {
    #[cfg(all(windows, target_pointer_width = "64"))]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
        }
        let (mut low, mut high) = (0, 0);
        // SAFETY: it writes the two numbers it's given places for
        unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
        high - low
    }
    #[cfg(not(all(windows, target_pointer_width = "64")))]
    0
}

fn started() -> ExitCode {
    surf_lang::fast::done("started");
    match parse_args(std::env::args().skip(1)) {
        Ok(Action::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Action::Setup { target, force }) => match setup::setup(&target, force) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        Ok(Action::Build(options)) => match build(&options) {
            Ok(Some(exe)) if options.run => run(&exe),
            // (the memory isn't taken apart: it goes with the process)
            Ok(_) => std::process::exit(0),
            Err(BuildError::Message(e)) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
            Err(BuildError::Compile(errors)) => {
                eprint!("{errors}");
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// `NAME` or `NAME=value` (`-D`): the name, and its value (1 if none).
fn define(text: &str) -> Result<(String, String), String> {
    let (name, value) = text.split_once('=').unwrap_or((text, "1"));
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("`-D {text}`: expected a name, as in `-D DEMO` or `-D LEVEL=2`"));
    }
    Ok((name.to_string(), value.to_string()))
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Action, String> {
    let mut options = Options {
        input: PathBuf::from("src/main.sf"),
        output: None,
        target: Target::host(),
        backend: None,
        linker: None,
        emit: Emit::Exe,
        run: false,
        verbose: false,
        assembler: None,
        linker_path: None,
        defines: Vec::new(),
        opt: Opt::default(),
        cpu: Cpu::default(),
        checks: true,
        clean: false,
        math: Math::Own,
    };
    let mut input: Option<PathBuf> = None;
    let mut setup_target: Option<String> = None;
    let mut force = false;
    let mut build_flags = Vec::new(); // to reject mixing --setup with a build

    let mut pending: Vec<String> = Vec::new(); // a value split off `--flag=value`
    loop {
        let arg = match pending.pop().or_else(|| args.next()) {
            Some(a) => a,
            None => break,
        };
        // `--flag=value` -> `--flag` `value`
        if let Some((flag, value)) = arg.split_once('=').filter(|(f, _)| f.starts_with("--")) {
            pending.push(value.to_string());
            if !matches!(flag, "--backend" | "--target" | "--linker" | "--output" | "--emit" | "--assembler" | "--linker-path" | "--setup" | "--cpu") {
                return Err(format!("`{flag}` doesn't take a value"));
            }
            pending.push(flag.to_string());
            continue;
        }

        let mut value = |flag: &str| -> Result<String, String> {
            pending.pop().or_else(|| args.next()).ok_or_else(|| format!("`{flag}` needs a value"))
        };
        match arg.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "-t" | "--target" => options.target = value(&arg)?.parse()?,
            "-b" | "--backend" => options.backend = Some(value(&arg)?.parse()?),
            "-l" | "--linker" => options.linker = Some(value(&arg)?.parse()?),
            "-o" | "--output" => options.output = Some(PathBuf::from(value(&arg)?)),
            "--emit" => options.emit = value(&arg)?.parse()?,
            "-r" | "--run" => options.run = true,
            "-v" | "--verbose" => options.verbose = true,
            "--assembler" => options.assembler = Some(PathBuf::from(value(&arg)?)),
            "--linker-path" => options.linker_path = Some(PathBuf::from(value(&arg)?)),
            "--no-checks" => options.checks = false,
            "--clean" => options.clean = true,
            "--clib" | "--shared-runtime" => {
                let math = if arg == "--clib" { Math::CLibrary } else { Math::Shared };
                if options.math != Math::Own && options.math != math {
                    return Err("--clib and --shared-runtime can't be combined: the math functions come from one of them".to_string());
                }
                options.math = math;
            }
            "--cpu" => options.cpu = value(&arg)?.parse()?,
            "-D" => options.defines.push(define(&value(&arg)?)?),
            flag if flag.starts_with("-D") => options.defines.push(define(&flag[2..])?),
            flag if flag.starts_with("-O") => {
                options.opt = Opt::parse(&flag[2..]).ok_or_else(|| format!("unknown optimization level `{flag}` (expected -O0, -O1, -O2, -O3 or -Os)"))?;
            }
            "--setup" => {
                // the target is optional: take the next argument only if it names one
                let next = pending.pop().or_else(|| args.next());
                match next {
                    Some(t) if setup::packages(&t).is_ok() => setup_target = Some(t),
                    Some(other) => {
                        pending.push(other);
                        setup_target = Some("all".to_string());
                    }
                    None => setup_target = Some("all".to_string()),
                }
                continue;
            }
            "--force" => {
                force = true;
                continue;
            }
            flag if flag.starts_with('-') && flag != "-" => return Err(format!("unknown option `{flag}`")),
            file => {
                if let Some(first) = &input {
                    return Err(format!("only one input file can be given (got `{}` and `{file}`)", first.display()));
                }
                input = Some(PathBuf::from(file));
            }
        }
        build_flags.push(arg);
    }

    if let Some(target) = setup_target {
        if let Some(flag) = build_flags.first() {
            return Err(format!("--setup only installs tools; it can't be combined with `{flag}`"));
        }
        return Ok(Action::Setup { target, force });
    }
    if force {
        return Err("--force only applies to --setup".to_string());
    }
    if let Some(file) = input {
        options.input = file;
    }

    let (target, backend) = (options.target, options.backend());
    if !backend.supports_target(target) {
        return Err(match backend {
            Backend::MASM32 => format!("the masm backend only targets Windows; for {target} use nasm or fasm"),
            _ => format!("the {} backend doesn't support {target} (FASM can't write macOS programs; use nasm)", backend.name()),
        });
    }
    if options.run && options.emit != Emit::Exe {
        return Err("--run needs an executable: it can't be combined with --emit asm/obj".to_string());
    }
    if options.run && !target.runs_on_host() {
        return Err(format!("--run can't run a {target} program on this machine; build it here and run it there"));
    }
    if let Some(linker) = options.linker {
        if !linker.supports(backend, target) {
            return Err(match linker {
                Linker::Direct => format!("the direct linker only works with the fasm backend for Windows targets (only FASM can write an executable itself), not {} for {target}", backend.name()),
                Linker::Cc => format!("the cc linker is for Linux and macOS targets, not {target}"),
                Linker::Surf => format!("the surf linker is 64-bit Windows only, not {target}"),
                Linker::Masm => format!("the masm linker (MASM32's link.exe) is 32-bit Windows only, not {target}"),
                _ => format!("the {} linker is for Windows targets, not {target}", linker.name()),
            });
        }
        if linker == Linker::Direct && options.linker_path.is_some() {
            return Err("--linker-path can't be used with the direct linker: there is no linker".to_string());
        }
        if linker == Linker::Surf && options.linker_path.is_some() {
            return Err("--linker-path can't be used with the surf linker: it's built in".to_string());
        }
    }
    // the .asm/.obj intermediates are written next to the output, with its name
    if let Some(output) = &options.output {
        let ext = output.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let obj = target.obj_extension();
        let intermediates: Vec<&str> = match options.emit {
            Emit::Asm => vec![],
            Emit::Obj => vec!["asm"],
            Emit::Exe => vec!["asm", obj],
        };
        if intermediates.contains(&ext.as_str()) {
            return Err(format!(
                "-o {} would be overwritten by the .{ext} file the build writes next to it; use another name, or --emit {}",
                output.display(),
                if ext == "asm" { "asm" } else { "obj" }
            ));
        }
    }
    Ok(Action::Build(options))
}

/// Why a build failed.
enum BuildError {
    /// a problem outside the program (a missing tool, a file that can't be written...)
    Message(String),
    /// errors in the program, already rendered with their source lines
    Compile(String),
}

impl From<String> for BuildError {
    fn from(message: String) -> Self {
        BuildError::Message(message)
    }
}

/// The runtime's functions made as the compiler was built (see `build.rs`).
static READY: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ready.bin"));
/// The tokens of Surf's libraries, made then too.
static TOKENS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/tokens.bin"));

/// Build the program; returns the executable's path if one was made.
fn build(o: &Options) -> Result<Option<PathBuf>, BuildError> {
    let (target, backend) = (o.target, o.backend());
    let mut linker = o.linker.unwrap_or_else(|| toolchain::default_linker(backend, target));
    // (a linker given by its path is one of the others, and only those make a map for a profiler)
    if o.linker.is_none() && linker == Linker::Surf && (o.linker_path.is_some() || std::env::var_os("SURF_LINK_MAP").is_some()) {
        linker = toolchain::outside_linker(backend, target);
    }
    if !linker.supports(backend, target) {
        return Err(format!("the {} linker doesn't work with the {} backend for {target}", linker.name(), backend.name()).into());
    }
    // an object file is linked; with the direct linker FASM assembles straight to an executable
    let format = if o.emit == Emit::Obj { Format::Object } else { linker.input_format() };
    // (a big program built before: only what changed is made again, see `incremental`)
    let recorded = o.emit == Emit::Exe && linker == Linker::Surf && o.linker.is_none() && o.assembler.is_none() && !o.verbose && o.math == Math::Own;
    let recorded = recorded && backend == Backend::MASM32 && target == Target::WINDOWS_X64;
    // what was made as the compiler was built, for a program that's all to be built; and a small one, beside it
    let begin = || {
        surf_lang::frontend::libraries::lexed::start(TOKENS);
        if recorded && o.checks && !surf_lang::free_all() && std::env::var_os("SURF_RECORD").is_none() {
            surf_lang::ready::start(READY, o.opt, o.cpu);
        }
        surf_lang::practice::begin(backend, target, format, o.opt, o.cpu);
    };
    if !recorded || o.clean {
        begin();
    }
    let source = std::fs::read_to_string(&o.input).map_err(|e| format!("cannot read {}: {e}", o.input.display()))?;

    // paths: the output, and the intermediates next to it
    let stem = PathBuf::from(o.input.file_stem().ok_or_else(|| format!("{} has no file name", o.input.display()))?);
    let output = o.output.clone().unwrap_or_else(|| match o.emit {
        Emit::Asm => stem.with_extension("asm"),
        Emit::Obj => stem.with_extension(target.obj_extension()),
        Emit::Exe => PathBuf::from(format!("{}{}", stem.display(), target.exe_suffix())),
    });
    let asm_path = if o.emit == Emit::Asm { output.clone() } else { output.with_extension("asm") };
    let obj_path = if o.emit == Emit::Obj { output.clone() } else { output.with_extension(target.obj_extension()) };
    if o.emit != Emit::Asm && asm_path == output {
        return Err(format!("the output {} would be overwritten by the generated assembly; use another extension", output.display()).into());
    }
    if o.emit == Emit::Exe && format == Format::Object && obj_path == output {
        return Err(format!("the output {} would be overwritten by the object file; use another extension", output.display()).into());
    }
    // (its folder is made while the program is read: that takes Windows as long as reading a file)
    let folder = output.parent().filter(|dir| !dir.as_os_str().is_empty()).map(Path::to_path_buf);
    let folder = std::cell::Cell::new(folder.map(|dir| surf_lang::fast::begin(move || std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display())))));
    let folder = std::cell::LazyCell::new(move || folder.take().map_or(Ok(()), surf_lang::fast::Later::get));

    let file = o.input.display().to_string();
    // (a program for 64-bit Linux is made here whole, with nothing beside it; one that uses more than is known here of C's
    // library, or any tool asked for, by NASM and `cc`)
    let asked = ["SURF_NASM", "SURF_LINK_CC", "SURF_LINK_MAP"].iter().any(|name| std::env::var_os(name).is_some());
    if o.emit == Emit::Exe && target == Target::LINUX_X64 && o.backend.is_none() && o.linker.is_none() && o.assembler.is_none() && o.linker_path.is_none() && !asked {
        let own = Backend::MASM32;
        match compile(&source, &file, &o.input, &o.defines, own, target, Format::Object, o.opt, o.cpu, o.checks, o.math_from(), true, o.verbose) {
            Ok((ir, asm, libs)) => {
                (*folder).clone()?;
                let (text, runtime) = toolchain::split_runtime(&asm);
                match toolchain::linux_program(&toolchain::code_parts(own, target, text), runtime, &libs, &output) {
                    Ok(()) => {
                        if o.verbose {
                            eprintln!("--------------- IR ---------------\n{ir}");
                            eprintln!("--------------- {} ({target}) ---------------\n{asm}", own.name().to_uppercase());
                        }
                        eprintln!("built {} ({target}, by surf alone)", output.display());
                        return Ok(Some(output));
                    }
                    Err(what) if o.verbose => eprintln!("not made by the assembler and linker built in: {what}"),
                    Err(what) => surf_lang::fast::done(&format!("not made here: {what}")),
                }
            }
            Err(errors @ BuildError::Compile(_)) => return Err(errors),
            Err(BuildError::Message(what)) => surf_lang::fast::done(&format!("not made here: {what}")),
        }
    }
    let key = std::cell::LazyCell::new(|| build_key(o));
    // (a program of C's is built whole each time)
    let kept = recorded && !surf_lang::frontend::c::is_c(&o.input);
    if kept && !o.clean {
        let compiled = |source: &str| compile(source, &file, &o.input, &o.defines, backend, target, format, o.opt, o.cpu, o.checks, o.math_from(), true, false).ok().map(|(_, asm, libs)| (asm, libs));
        let linked = |objects: &[&[u8]], libs: &[String]| toolchain::link_objects(objects, libs, &output).ok();
        if let Some(count) = incremental::again(&output, || &**key, compiled, linked) {
            let what = match count {
                0 => "nothing changed".to_string(),
                1 => "1 function made again".to_string(),
                n => format!("{n} functions made again"),
            };
            eprintln!("built {} ({target}, {} backend, {} linker): {what}", output.display(), backend.name(), linker.name());
            return Ok(Some(output));
        }
        surf_lang::fast::done("all to be built");
        begin();
    } else if recorded && !o.clean {
        begin();
    }
    if kept {
        incremental::keep();
    }
    if recorded {
        toolchain::program_is(&output);
        // (a small one is made as objects at once, with no assembly to be read again)
        toolchain::want_objects(o.opt != Opt::Os && std::env::var_os("SURF_RECORD").is_none() && !given_up());
    }
    let compiled = || compile(&source, &file, &o.input, &o.defines, backend, target, format, o.opt, o.cpu, o.checks, o.math_from(), o.emit == Emit::Exe, o.verbose);
    let mut made = compiled();
    // (one big enough for a record has all the runtime's functions it calls in it, to be built again from; and whatever goes
    // wrong with those made ahead, a program can be made without them)
    let without = |made: &Result<(String, String, Vec<String>), BuildError>| match made {
        Ok((_, asm, _)) => toolchain::is_big(toolchain::split_runtime(asm).0),
        Err(e) => matches!(e, BuildError::Message(_)),
    };
    let mut objects = toolchain::made_objects();
    if made.as_ref().is_ok_and(|(_, asm, _)| asm.is_empty()) && objects.is_none() {
        surf_lang::fast::done("not made as objects: made again, as assembly");
        toolchain::want_objects(false);
        made = compiled();
    }
    if surf_lang::ready::is_used() && without(&made) {
        surf_lang::fast::done(if made.is_ok() { "a big one: made again, whole" } else { "not made: made again, whole" });
        surf_lang::ready::stop();
        toolchain::want_objects(false);
        made = compiled();
        objects = None;
    }
    if made.is_err() {
        toolchain::not_written();
    }
    let (ir, asm, libs) = made?;
    (*folder).clone()?;
    if o.verbose {
        eprintln!("--------------- IR ---------------\n{ir}");
        eprintln!("--------------- {} ({target}) ---------------\n{asm}", backend.name().to_uppercase());
    }
    // (the program's own part, and its runtime's in a file beside it: `prog.runtime.asm`)
    let (own, runtime) = toolchain::split_runtime(&asm);
    let runtime_asm = runtime.map(|_| toolchain::runtime_object(&asm_path));
    let write = |path: &Path, text: &str| std::fs::write(path, text).map_err(|e| format!("cannot write {}: {e}", path.display()));
    if o.emit == Emit::Asm || format == Format::Executable {
        write(&asm_path, own)?;
        if let (Some(path), Some(text)) = (&runtime_asm, runtime) {
            write(path, text)?;
        }
    }
    surf_lang::fast::done("written");
    if o.emit == Emit::Asm {
        match &runtime_asm {
            Some(path) => eprintln!("wrote {} and {} ({} assembly for {target}: the program and its runtime)", asm_path.display(), path.display(), backend.name()),
            None => eprintln!("wrote {} ({} assembly for {target})", asm_path.display(), backend.name()),
        }
        return Ok(None);
    }

    toolchain::can_assemble(backend, target)?;
    let assembler = o.assembler.as_deref();
    if o.verbose {
        eprintln!("assembler: {}", toolchain::assembler_name(backend, target, assembler));
    }

    // the shared runtime, if the program uses it, in the program's folder
    let shared = |linker: Linker, linker_tools: Option<&LinkerTools>| -> Result<Option<PathBuf>, String> {
        if !shared_runtime::needed(&libs) {
            return Ok(None);
        }
        let dir = output.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let (path, made) = shared_runtime::provide(dir, target, o.cpu, &shared_runtime::Tools { backend, assembler, linker, linker_tools })?;
        if made {
            eprintln!("built {} (Surf's runtime: {} needs it beside it)", path.display(), output.display());
        }
        Ok(Some(path))
    };
    if format == Format::Executable {
        shared(linker, None)?;
        // FASM writes the program itself
        let tool = match assembler {
            Some(path) => path.to_path_buf(),
            None => toolchain::find_assembler(backend, target)?,
        };
        toolchain::assemble(backend, target, &tool, &asm_path, &output)?;
        eprintln!("built {} ({target}, {} backend, direct: no linker)", output.display(), backend.name());
        return Ok(Some(output));
    }

    // (a big program's code in parts, unless its object is what's wanted: see `toolchain::code_parts`)
    let parts = if o.emit == Emit::Exe { toolchain::code_parts(backend, target, own) } else { vec![own.to_string()] };
    // (all of it here, if it's a big program for this machine's tools: nothing goes through files but the record)
    if recorded && (parts.len() > 1 || std::env::var_os("SURF_RECORD").is_some()) {
        let text = runtime.unwrap_or_default();
        // (the record is made and written while the objects are made and linked: they wait for nothing of it)
        let objects: std::sync::OnceLock<Option<Vec<Vec<u8>>>> = std::sync::OnceLock::new();
        let (ready, made) = std::sync::mpsc::channel();
        let (output, key, libs, parts) = (&output, key.as_str(), &libs, &parts);
        let linked = std::thread::scope(|at_once| {
            let kept = at_once.spawn(move || {
                let record = std::panic::catch_unwind(|| incremental::record(output, &o.input, key, libs, parts, text)).ok().flatten();
                surf_lang::fast::done("(record made)");
                let objects: Option<&Vec<Vec<u8>>> = made.recv().ok()?;
                let kept = incremental::keep_record(output, record?, objects?);
                surf_lang::fast::done("(record kept)");
                kept
            });
            // (the record has a runtime of every program, one that calls nothing of it too: a change may)
            let made = objects.get_or_init(|| toolchain::objects_of(parts, Some(runtime.unwrap_or_default()))).as_ref();
            surf_lang::fast::done("assembled");
            let _ = ready.send(made);
            let linked = made.map(|objects| {
                let tools = toolchain::find_linker(linker, target)?;
                shared(linker, Some(&tools))?;
                toolchain::link_objects(objects, libs, output)
            });
            surf_lang::fast::done("linked");
            let kept = kept.join().ok().flatten().is_some();
            incremental::recorded(output, matches!(linked, Some(Ok(()))) && kept);
            linked
        });
        drop(ready);
        std::mem::forget(objects);
        surf_lang::fast::done("recorded");
        if let Some(Ok(())) = linked {
            eprintln!("built {} ({target}, {} backend, {} linker)", output.display(), backend.name(), linker.name());
            return Ok(Some(output.clone()));
        }
    }
    // (a small one's: its objects needn't be files either)
    if recorded && parts.len() == 1 {
        let done = if o.opt == Opt::Os {
            toolchain::small_program(&parts, runtime, &libs, &output).is_some()
        } else {
            let objects = objects.or_else(|| toolchain::objects_of(&parts, runtime));
            surf_lang::fast::done("assembled");
            objects.is_some_and(|objects| toolchain::link_objects(&objects, &libs, &output).is_ok())
        };
        if done {
            surf_lang::fast::done("linked");
            eprintln!("built {} ({target}, {} backend, {} linker)", output.display(), backend.name(), linker.name());
            return Ok(Some(output));
        }
        // (only what's linked here has the functions made ahead)
        if surf_lang::ready::is_used() {
            surf_lang::fast::done("not linked: made again, whole");
            surf_lang::ready::stop();
            return build(o);
        }
        // (another linker's to do: it's given the assembly's objects)
        if own.is_empty() {
            surf_lang::fast::done("not linked: made again, as assembly");
            GIVEN_UP.store(true, std::sync::atomic::Ordering::Relaxed);
            return build(o);
        }
    }
    // (another linker may write the program)
    toolchain::not_written();
    let made = toolchain::assemble_parts(backend, target, assembler, &parts, runtime, &asm_path, &obj_path)?;
    let runtime_obj = toolchain::runtime_object(&obj_path);
    surf_lang::fast::done("assembled");
    if o.emit == Emit::Obj {
        match &runtime_asm {
            Some(_) => eprintln!("wrote {} and {} ({} objects for {target}: the program and its runtime, linked together)", obj_path.display(), runtime_obj.display(), backend.name()),
            None => eprintln!("wrote {} ({} object for {target})", obj_path.display(), backend.name()),
        }
        return Ok(None);
    }

    let objects: Vec<&Path> = made.iter().map(PathBuf::as_path).collect();
    if o.linker.is_none() && linker == Linker::Surf {
        // (`link_with` is the same for it: a program says itself which library its functions are from)
        let linked = toolchain::find_linker(linker, target).and_then(|tools| {
            shared(linker, Some(&tools))?;
            toolchain::link_all(linker, target, &tools, &objects, &libs, &output)
        });
        if let Err(what) = linked {
            // (something in the program it doesn't know: another's to do)
            if o.verbose {
                eprintln!("{what}");
            }
            linker = toolchain::outside_linker(backend, target);
        } else {
            surf_lang::fast::done("linked");
            parts_gone(&made, parts.len());
            eprintln!("built {} ({target}, {} backend, {} linker)", output.display(), backend.name(), linker.name());
            return Ok(Some(output));
        }
    }
    let tools = match &o.linker_path {
        Some(path) => LinkerTools::at(linker, path.clone()),
        None => toolchain::find_linker(linker, target)?,
    };
    if o.verbose {
        eprintln!("linker: {} ({})", linker.name(), tools.linker.display());
    }
    match shared(linker, Some(&tools))? {
        Some(library) => toolchain::link_with(linker, target, &tools, &objects, &libs, &library, &output)?,
        None => toolchain::link_all(linker, target, &tools, &objects, &libs, &output)?,
    }
    parts_gone(&made, parts.len());
    surf_lang::fast::done("linked");
    eprintln!("built {} ({target}, {} backend, {} linker)", output.display(), backend.name(), linker.name());
    Ok(Some(output))
}

/// Whether the program was made as objects, and couldn't be linked here: it's made as assembly then.
static GIVEN_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn given_up() -> bool {
    GIVEN_UP.load(std::sync::atomic::Ordering::Relaxed)
}

/// What a program's record says it was built with: this compiler, and each option.
fn build_key(o: &Options) -> String {
    let compiler = std::env::current_exe().ok().and_then(|exe| incremental::state(&exe));
    let folder = std::env::current_dir().unwrap_or_default();
    let free = if surf_lang::free_all() { " free all" } else { "" };
    format!("{} {compiler:?} {folder:?}{free} {:?}", env!("CARGO_PKG_VERSION"), Options { run: false, clean: false, output: None, ..o.clone() })
}

/// Remove the files of the `parts` parts of a big program `made` starts with, but the first's: that and the
/// runtime's are what a small program leaves.
fn parts_gone(made: &[PathBuf], parts: usize) {
    for obj in made.iter().take(parts).skip(1) {
        let _ = (std::fs::remove_file(obj), std::fs::remove_file(obj.with_extension("asm")));
    }
}

/// Check the program and generate its assembly; returns (IR dump, assembly, libraries).
/// Errors in the program come back rendered with their source lines (`file` names the source).
#[allow(clippy::too_many_arguments)]
fn compile(source: &str, file: &str, path: &Path, defines: &[(String, String)], backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu, checks: bool, math: MathFrom, need_main: bool, dump: bool) -> Result<(String, String, Vec<String>), BuildError> {
    surf_lang::fast::done("started");
    let options = |whole| preprocess::Options { defines: defines.to_vec(), target, dir: PathBuf::from("."), whole, fast: (!whole).then_some(opt != Opt::Os) };
    if c::is_c(path) {
        if !target.is_64_bit() {
            return Err(BuildError::Message(format!("programs of C are built for 64-bit targets, not {target}")));
        }
        let read = || c::read(file, path, source, &c::Options { defines, target, small: opt == Opt::Os, folders: &[], heap: !matches!(math, MathFrom::CLibrary), sorts: opt != Opt::O0 && !matches!(math, MathFrom::CLibrary), copies: !matches!(opt, Opt::O0 | Opt::Os) && target.os == surf_lang::backend::Os::Windows && !matches!(math, MathFrom::CLibrary), own: &[] }).map_err(|errors| BuildError::Compile(errors.render(file)));
        let program = read()?;
        // (without the checks of Surf's programs: C has none; and of Surf's runtime only what it comes to use, as any program
        // of Surf's: the rest is read and looked through for nothing)
        // (not a big one: it has all of them that it calls itself)
        let big = program.is_big();
        if big {
            surf_lang::ready::stop();
        }
        for (whole, program) in [(dump || big, Some(program)), (true, None)] {
            let program = match program {
                Some(program) => program,
                None => read()?,
            };
            surf_lang::frontend::clib::declare(Default::default(), Default::default());
            let parser = Parser::from_source(file, &program.start(), None, &options(whole)).named(file);
            if let Some(made) = compile_read(parser, Some(program), file, target, backend, format, opt, cpu, false, math, need_main, dump)? {
                return Ok(made);
            }
            surf_lang::fast::done("to be read again, whole");
        }
        unreachable!("a program read whole is made");
    }
    // (without the bodies of the libraries' methods nothing in it seems to call; if one turns out to be called,
    // or the program has errors, which may be told by what's in them, it's read again with all)
    let mut parser = Parser::from_source(file, source, Some(path), &options(dump)).named(file);
    let abridged = parser.abridged();
    if abridged || parser.runtime_abridged() {
        match compile_read(parser, None, file, target, backend, format, opt, cpu, checks, math, need_main, dump) {
            Ok(Some(made)) => return Ok(made),
            Err(errors @ BuildError::Compile(_)) if !abridged => return Err(errors),
            other => {
                if let Err(BuildError::Compile(why) | BuildError::Message(why)) = other {
                    surf_lang::fast::done(&format!("not read: {}", why.lines().next().unwrap_or_default()));
                }
                surf_lang::fast::done("to be read again, whole");
            }
        }
        parser = Parser::from_source(file, source, Some(path), &options(true)).named(file);
    }
    compile_read(parser, None, file, target, backend, format, opt, cpu, checks, math, need_main, dump).map(|made| made.expect("a program read whole"))
}

/// `compile`, for the program `parser` is to read (or that of C `program`, which `parser` has what it needs for); None if
/// it has to be read whole (see `Parser::abridged`).
#[allow(clippy::too_many_arguments)]
fn compile_read(mut parser: Parser, program: Option<c::Program>, file: &str, target: Target, backend: Backend, format: Format, opt: Opt, cpu: Cpu, checks: bool, math: MathFrom, need_main: bool, dump: bool) -> Result<Option<(String, String, Vec<String>)>, BuildError> {
    let mut ir = parser.parse_program().map_err(|errors| BuildError::Compile(CompileError::in_sources(parser.sources().clone(), errors).render(file)))?;
    if let Some(program) = program {
        // (looked at beside this, by what C's functions are for a program of Surf's: this one may say something else of them)
        if parser.has_wrong_values() {
            return Ok(None);
        }
        program.join(&mut ir, &mut parser.functions, &mut parser.defs);
    }
    surf_lang::fast::done("the runtime read");
    if need_main && !parser.functions.contains_key("main") {
        let error = Diagnostic::error(format!("`main` function not found in `{file}`")).help("add `fn main() { ... }`: the program starts there");
        return Err(BuildError::Compile(CompileError::in_sources(parser.sources().clone(), vec![error]).render(file)));
    }

    let globals = ir.iter().filter_map(|n| if let surf_lang::frontend::IRNode::VarDecl(locals) = n { Some(locals.iter().map(|l| &l.name)) } else { None }).flatten();
    incremental::parsed(parser.sources(), &parser.written, globals);
    incremental::settle_shapes(parser.defs.structs.iter().map(|s| (s.name.to_string(), format!("{:?}", s.fields.iter().map(|f| (&f.name, &f.ty)).collect::<Vec<_>>()))));

    let shown = if dump { format!("{ir:?}") } else { String::new() };

    // the program is valid, so a panic in code generation is a compiler bug (or an unsupported feature)
    let previous_hook = std::panic::take_hook();
    // (the message is reported below, with where in the compiler it was: the first place, if more than one thread stopped)
    static STOPPED_AT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    std::panic::set_hook(Box::new(|info| {
        if let Some(place) = info.location() {
            let file = place.file().replace('\\', "/");
            let _ = STOPPED_AT.set(format!(" ({}:{})", file.rsplit_once("src/").map_or(&*file, |(_, rest)| rest), place.line()));
        }
    }));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // (nothing's done with the libraries' methods nothing calls)
        parser.leave_unreached(&mut ir);
        surf_lang::fast::done("what's called found");
        // (lists of structs in two parts, where that's quicker: see `layout`; not at -O0 in a program built again in parts, as a change to one that has some builds it all)
        let whole = opt != Opt::O0 || incremental::is_alone(&ir);
        if whole {
            surf_lang::frontend::layout::split(&mut ir, &mut parser.functions, &mut parser.defs);
        }
        // (only the fields used of a struct read from a list)
        surf_lang::frontend::fields::read(&mut ir, &parser.defs);
        let (mut ir, functions) = surf_lang::frontend::lower::lower(ir, &parser.functions, &parser.defs, target.pointer_size(), opt == Opt::Os, !surf_lang::free_all(), surf_lang::frontend::known::Copies::at(opt, whole));
        // (a function that's neither the program's, Surf's, nor the C library's: see `clib`)
        surf_lang::fast::done("lowered");
        if parser.has_wrong_values() || parser.asked_for_more() || surf_lang::ready::missed() {
            return Ok(None);
        }
        let unknown = surf_lang::frontend::clib::unknown(&ir, &functions);
        if !unknown.is_empty() {
            return Err(parser.unknown_calls(&unknown));
        }
        if target.os == surf_lang::backend::Os::Windows {
            let missing = parser.missing_on_windows(&ir, &functions);
            if !missing.is_empty() {
                return Err(parser.unknown_calls(&missing));
            }
        }
        toolchain::open_early();
        parser.stand_ins(&mut ir);
        if !checks {
            surf_lang::frontend::optimize::remove_checks(&mut ir);
        }
        surf_lang::frontend::optimize::own_math(&mut ir, target, math);
        let made = IR::translate_all(ir, &functions, backend, target, format, opt, cpu);
        surf_lang::fast::done("generated");
        std::mem::forget(functions);
        if parser.is_wrong_apart() {
            return Ok(None);
        }
        Ok(made)
    }));
    std::panic::set_hook(previous_hook);
    let result = match result {
        Ok(Err(errors)) => return Err(BuildError::Compile(CompileError::in_sources(parser.sources().clone(), errors).render(file))),
        Ok(Ok(built)) => Ok(built),
        Err(payload) => Err(payload),
    };
    let made = result.map_err(|payload| {
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "code generation failed".to_string());
        let at = STOPPED_AT.get().map_or("", String::as_str);
        BuildError::Message(format!("internal compiler error: {message}{at}
  = note: this is a bug in surf, or something it doesn't support yet"))
    })?;
    // (what's left of the program goes when the compiler ends, all at once, not piece by piece)
    std::mem::forget(parser);
    Ok(made.map(|(asm, libs)| (shown, asm, libs)))
}

/// Run the built program with the console attached; exit with its exit code.
fn run(exe: &Path) -> ExitCode {
    let exe = std::path::absolute(exe).unwrap_or_else(|_| exe.to_path_buf());
    match std::process::Command::new(&exe).status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(e) => {
            eprintln!("error: cannot run {}: {e}", exe.display());
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Action, String> {
        parse_args(args.iter().map(|a| a.to_string()))
    }

    fn build_options(args: &[&str]) -> Options {
        match parse(args) {
            Ok(Action::Build(o)) => o,
            other => panic!("expected a build for {args:?}, got {other:?}"),
        }
    }

    #[test]
    fn optimization_levels() {
        assert_eq!(build_options(&["x.sf"]).opt, Opt::O2);
        assert_eq!(build_options(&["-O0", "x.sf"]).opt, Opt::O0);
        assert_eq!(build_options(&["-O1", "x.sf"]).opt, Opt::O1);
        assert_eq!(build_options(&["-O", "x.sf"]).opt, Opt::O2);
        assert_eq!(build_options(&["-O3", "x.sf"]).opt, Opt::O3);
        assert_eq!(build_options(&["-Os", "x.sf"]).opt, Opt::Os);
        assert!(parse(&["-O9", "x.sf"]).is_err());
    }

    #[test]
    fn defines() {
        let o = build_options(&["-D", "DEMO", "-DLEVEL=2", "-D", "NAME=snake", "game.sf"]);
        assert_eq!(o.defines, vec![("DEMO".to_string(), "1".to_string()), ("LEVEL".to_string(), "2".to_string()), ("NAME".to_string(), "snake".to_string())]);
        assert!(parse(&["-D", "2X", "game.sf"]).is_err());
        assert!(parse(&["-D", "=1", "game.sf"]).is_err());
    }

    #[test]
    fn defaults() {
        let o = build_options(&[]);
        assert_eq!(o.input, PathBuf::from("src/main.sf"));
        assert_eq!(o.target, Target::host());
        assert_eq!(o.backend(), Backend::default_for(Target::host()));
        assert_eq!(o.linker, None);
        assert_eq!(o.emit, Emit::Exe);
        assert_eq!(o.output, None);
        assert!(!o.run && !o.verbose);
    }

    #[test]
    fn all_build_options() {
        let o = build_options(&[
            "hello.sf", "-t", "windows-x64", "-b", "nasm", "--linker", "lld", "-o", "out/hi.exe", "-v",
            "--assembler", "C:/x/nasm.exe", "--linker-path=C:/llvm/lld-link.exe",
        ]);
        assert_eq!(o.input, PathBuf::from("hello.sf"));
        assert_eq!(o.target, Target::WINDOWS_X64);
        assert_eq!(o.backend(), Backend::NASM);
        assert_eq!(o.linker, Some(Linker::Lld));
        assert_eq!(o.output, Some(PathBuf::from("out/hi.exe")));
        assert!(o.verbose);
        assert_eq!(o.assembler, Some(PathBuf::from("C:/x/nasm.exe")));
        assert_eq!(o.linker_path, Some(PathBuf::from("C:/llvm/lld-link.exe")));
    }

    #[test]
    fn value_spellings() {
        assert_eq!(build_options(&["-t", "windows-x86", "--backend=FASM"]).backend(), Backend::FASM);
        assert_eq!(build_options(&["-t", "win32", "-b", "masm32"]).backend(), Backend::MASM32);
        assert_eq!(build_options(&["--emit=obj"]).emit, Emit::Obj);
        assert_eq!(build_options(&["--emit", "asm"]).emit, Emit::Asm);
        assert_eq!(build_options(&["-t", "win32", "-l", "GoLink"]).linker, Some(Linker::GoLink));
        assert_eq!(build_options(&["-t", "win64", "-b", "fasm", "-l", "direct"]).linker, Some(Linker::Direct));
        assert_eq!(build_options(&["-t", "linux", "-b", "nasm", "-b", "fasm", "--emit", "asm"]).backend(), Backend::FASM);
        assert_eq!(build_options(&["--target=macos", "--emit", "asm"]).target, Target::MACOS_X64);
        assert_eq!(build_options(&["-t", "linux32", "--emit", "asm"]).backend(), Backend::NASM);
    }

    #[test]
    fn help() {
        assert_eq!(parse(&["--help"]), Ok(Action::Help));
        assert_eq!(parse(&["-b", "nasm", "-h"]), Ok(Action::Help));
    }

    #[test]
    fn setup() {
        assert_eq!(parse(&["--setup"]), Ok(Action::Setup { target: "all".into(), force: false }));
        assert_eq!(parse(&["--setup", "nasm"]), Ok(Action::Setup { target: "nasm".into(), force: false }));
        assert_eq!(parse(&["--setup=fasm", "--force"]), Ok(Action::Setup { target: "fasm".into(), force: true }));
        assert_eq!(parse(&["--force", "--setup", "golink"]), Ok(Action::Setup { target: "golink".into(), force: true }));
        assert!(parse(&["--setup", "nasm", "hello.sf"]).unwrap_err().contains("can't be combined"));
        assert!(parse(&["--setup", "-b", "nasm"]).unwrap_err().contains("can't be combined"));
        assert!(parse(&["--force"]).unwrap_err().contains("only applies to --setup"));
    }

    #[test]
    fn rejects_bad_input() {
        let err = |args: &[&str]| parse(args).unwrap_err();
        assert!(err(&["--backend"]).contains("needs a value"));
        assert!(err(&["--backend", "gas"]).contains("unknown backend `gas`"));
        assert!(err(&["--target", "beos"]).contains("unknown target `beos`"));
        assert!(err(&["--linker", "ld"]).contains("unknown linker `ld`"));
        assert!(err(&["--emit", "dll"]).contains("unknown --emit kind"));
        assert!(err(&["--bogus"]).contains("unknown option `--bogus`"));
        assert!(err(&["--run=yes"]).contains("doesn't take a value"));
        assert!(err(&["a.sf", "b.sf"]).contains("only one input file"));
        assert!(err(&["--emit", "asm", "--run"]).contains("--run needs an executable"));
        assert!(err(&["-t", "win32", "-b", "nasm", "-l", "direct"]).contains("direct linker only works with the fasm backend"));
        assert!(err(&["-t", "win32", "-b", "masm", "-l", "direct"]).contains("direct linker only works with the fasm backend"));
        assert!(err(&["-t", "linux", "-b", "masm"]).contains("only targets Windows"));
        assert!(err(&["-t", "macos", "-b", "fasm"]).contains("macOS"));
        assert!(err(&["-t", "linux", "-l", "msvc"]).contains("for Windows targets"));
        assert!(err(&["-t", "win64", "-b", "nasm", "-l", "masm"]).contains("32-bit Windows only"));
        assert!(err(&["-t", "win32", "-l", "cc"]).contains("for Linux and macOS"));
        assert!(err(&["-t", "win32", "-b", "fasm", "-l", "direct", "--linker-path", "x"]).contains("no linker"));
        assert!(err(&["-t", "win32", "-o", "prog.asm"]).contains("would be overwritten"));
        assert!(err(&["-t", "win32", "-o", "prog.OBJ"]).contains("would be overwritten"));
        assert!(err(&["-t", "linux", "-o", "prog.o"]).contains("would be overwritten"));
        assert!(err(&["--emit", "obj", "-o", "x.asm"]).contains("would be overwritten"));
        assert!(parse(&["--emit", "asm", "-o", "x.asm"]).is_ok());
        assert!(parse(&["-t", "win32", "--emit", "obj", "-o", "x.obj"]).is_ok());
        // a program for another OS can be built but not run here
        let elsewhere = Target::ALL.into_iter().find(|t| !t.runs_on_host()).unwrap();
        assert!(err(&["-t", elsewhere.name(), "--run"]).contains("can't run"));
    }
}
