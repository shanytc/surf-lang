use std::path::{Path, PathBuf};
use std::process::ExitCode;
use sulfur_lang::backend::{Backend, Format, IRTranslator as IR};
use sulfur_lang::frontend::{Lexer, Parser};
use sulfur_lang::setup;
use sulfur_lang::toolchain::{self, Linker, LinkerTools};

const USAGE: &str = "\
usage: sulfur-lang [options] [FILE]
       sulfur-lang --setup [all|masm|nasm|fasm|golink|llvm] [--force]

Compiles a Sulfur program (FILE, default src/main.sf) to an executable.

build options:
  -b, --backend <name>      assembler to generate code for (default: masm)
                              masm   MASM (ml.exe)
                              nasm   NASM
                              fasm   FASM
  -l, --linker <name>       how the executable is made (default: the backend's own toolchain)
                              masm    MASM32's link.exe         default for masm
                              direct  FASM writes the .exe      default for fasm (fasm only)
                              msvc    Visual Studio's link.exe
                              lld     LLVM's lld-link
                              golink  GoLink
                            nasm has no linker of its own; by default it uses the first
                            installed of masm, msvc, golink, lld
  -o, --output <path>       output file (default: FILE's name with .asm/.obj/.exe, in the
                            current directory; .asm/.obj intermediates go next to it)
      --emit <kind>         what to produce: asm, obj or exe (default: exe)
  -r, --run                 run the program after building it; exit with its exit code
  -v, --verbose             print the IR, the generated assembly and the tools used
      --assembler <path>    use this assembler executable instead of looking for one
      --linker-path <path>  use this linker executable instead of looking for one

setup:
      --setup [target]      download, verify (SHA-256) and install tools, then exit;
                            target: all (default: masm, nasm, fasm), masm, nasm, fasm,
                            golink or llvm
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
            "obj" => Ok(Emit::Obj),
            "exe" => Ok(Emit::Exe),
            _ => Err(format!("unknown --emit kind `{s}` (expected asm, obj or exe)")),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Options {
    input: PathBuf,
    output: Option<PathBuf>,
    backend: Backend,
    /// None: the backend's default (`toolchain::default_linker`)
    linker: Option<Linker>,
    emit: Emit,
    run: bool,
    verbose: bool,
    assembler: Option<PathBuf>,
    linker_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq)]
enum Action {
    Build(Options),
    Setup { target: String, force: bool },
    Help,
}

fn main() -> ExitCode {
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
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Action, String> {
    let mut options = Options {
        input: PathBuf::from("src/main.sf"),
        output: None,
        backend: Backend::MASM32,
        linker: None,
        emit: Emit::Exe,
        run: false,
        verbose: false,
        assembler: None,
        linker_path: None,
    };
    let mut input = None;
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
            if !matches!(flag, "--backend" | "--linker" | "--output" | "--emit" | "--assembler" | "--linker-path" | "--setup") {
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
            "-b" | "--backend" => options.backend = value(&arg)?.parse()?,
            "-l" | "--linker" => options.linker = Some(value(&arg)?.parse()?),
            "-o" | "--output" => options.output = Some(PathBuf::from(value(&arg)?)),
            "--emit" => options.emit = value(&arg)?.parse()?,
            "-r" | "--run" => options.run = true,
            "-v" | "--verbose" => options.verbose = true,
            "--assembler" => options.assembler = Some(PathBuf::from(value(&arg)?)),
            "--linker-path" => options.linker_path = Some(PathBuf::from(value(&arg)?)),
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
                if input.is_some() {
                    return Err(format!("only one input file can be given (got `{}` and `{file}`)", input.as_ref().map(|p: &PathBuf| p.display().to_string()).unwrap_or_default()));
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
    if options.run && options.emit != Emit::Exe {
        return Err("--run needs an executable: it can't be combined with --emit asm/obj".to_string());
    }
    // the .asm/.obj intermediates are written next to the output, with its name
    if let Some(output) = &options.output {
        let ext = output.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let intermediates: &[&str] = match options.emit {
            Emit::Asm => &[],
            Emit::Obj => &["asm"],
            Emit::Exe => &["asm", "obj"],
        };
        if intermediates.contains(&ext.as_str()) {
            return Err(format!(
                "-o {} would be overwritten by the .{ext} file the build writes next to it; use another name, or --emit {ext}",
                output.display()
            ));
        }
    }
    if let Some(linker) = options.linker {
        if !linker.supports(options.backend) {
            return Err(format!("the {} linker doesn't work with the {} backend (only FASM can write an executable itself)", linker.name(), options.backend.name()));
        }
        if linker == Linker::Direct && options.linker_path.is_some() {
            return Err("--linker-path can't be used with the direct linker: there is no linker".to_string());
        }
    }
    Ok(Action::Build(options))
}

/// Build the program; returns the executable's path if one was made.
fn build(o: &Options) -> Result<Option<PathBuf>, String> {
    let source = std::fs::read_to_string(&o.input).map_err(|e| format!("cannot read {}: {e}", o.input.display()))?;
    let linker = o.linker.unwrap_or_else(|| toolchain::default_linker(o.backend));
    if !linker.supports(o.backend) {
        return Err(format!("the {} linker doesn't work with the {} backend", linker.name(), o.backend.name()));
    }
    // an object file is linked; with the direct linker FASM assembles straight to an executable
    let format = if o.emit == Emit::Obj { Format::Object } else { linker.input_format() };

    // paths: the output, and the intermediates next to it
    let extension = match o.emit {
        Emit::Asm => "asm",
        Emit::Obj => "obj",
        Emit::Exe => "exe",
    };
    let stem = o.input.file_stem().ok_or_else(|| format!("{} has no file name", o.input.display()))?;
    let output = o.output.clone().unwrap_or_else(|| PathBuf::from(stem).with_extension(extension));
    let asm_path = if o.emit == Emit::Asm { output.clone() } else { output.with_extension("asm") };
    let obj_path = if o.emit == Emit::Obj { output.clone() } else { output.with_extension("obj") };
    if o.emit != Emit::Asm && asm_path == output {
        return Err(format!("the output {} would be overwritten by the generated assembly; use another extension", output.display()));
    }
    if o.emit == Emit::Exe && format == Format::Object && obj_path == output {
        return Err(format!("the output {} would be overwritten by the object file; use another extension", output.display()));
    }
    if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }

    let (ir, asm, libs) = compile(&source, o.backend, format)?;
    if o.verbose {
        eprintln!("--------------- IR ---------------\n{ir}");
        eprintln!("--------------- {} ---------------\n{asm}", o.backend.name().to_uppercase());
    }
    std::fs::write(&asm_path, &asm).map_err(|e| format!("cannot write {}: {e}", asm_path.display()))?;
    if o.emit == Emit::Asm {
        eprintln!("wrote {} ({} assembly)", asm_path.display(), o.backend.name());
        return Ok(None);
    }

    let assembler = match &o.assembler {
        Some(path) => path.clone(),
        None => toolchain::find_assembler(o.backend)?,
    };
    if o.verbose {
        eprintln!("assembler: {}", assembler.display());
    }

    if format == Format::Executable {
        // FASM writes the program itself
        toolchain::assemble(o.backend, &assembler, &asm_path, &output)?;
        eprintln!("built {} ({} backend, direct: no linker)", output.display(), o.backend.name());
        return Ok(Some(output));
    }

    toolchain::assemble(o.backend, &assembler, &asm_path, &obj_path)?;
    if o.emit == Emit::Obj {
        eprintln!("wrote {} ({} object)", obj_path.display(), o.backend.name());
        return Ok(None);
    }

    let tools = match &o.linker_path {
        Some(path) => LinkerTools::at(linker, path.clone()),
        None => toolchain::find_linker(linker)?,
    };
    if o.verbose {
        eprintln!("linker: {} ({})", linker.name(), tools.linker.display());
    }
    toolchain::link(linker, &tools, &obj_path, &libs, &output)?;
    eprintln!("built {} ({} backend, {} linker)", output.display(), o.backend.name(), linker.name());
    Ok(Some(output))
}

/// Parse and generate code; a compiler panic becomes an error message.
fn compile(source: &str, backend: Backend, format: Format) -> Result<(String, String, Vec<String>), String> {
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {})); // report the message ourselves, without a backtrace hint
    let result = std::panic::catch_unwind(|| {
        let mut parser = Parser::new(Lexer::new(source));
        let ir = parser.parse_program();
        let (asm, libs) = IR::translate_to(&ir, &parser.functions, &parser.ptr_vars, backend, format);
        (format!("{ir:?}"), asm, libs)
    });
    std::panic::set_hook(previous_hook);
    result.map_err(|payload| {
        payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "the compiler failed".to_string())
    })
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
    fn defaults() {
        let o = build_options(&[]);
        assert_eq!(o.input, PathBuf::from("src/main.sf"));
        assert_eq!(o.backend, Backend::MASM32);
        assert_eq!(o.linker, None);
        assert_eq!(o.emit, Emit::Exe);
        assert_eq!(o.output, None);
        assert!(!o.run && !o.verbose);
    }

    #[test]
    fn all_build_options() {
        let o = build_options(&[
            "hello.sf", "-b", "nasm", "--linker", "lld", "-o", "out/hi.exe", "--run", "-v",
            "--assembler", "C:/x/nasm.exe", "--linker-path=C:/llvm/lld-link.exe",
        ]);
        assert_eq!(o.input, PathBuf::from("hello.sf"));
        assert_eq!(o.backend, Backend::NASM);
        assert_eq!(o.linker, Some(Linker::Lld));
        assert_eq!(o.output, Some(PathBuf::from("out/hi.exe")));
        assert!(o.run && o.verbose);
        assert_eq!(o.assembler, Some(PathBuf::from("C:/x/nasm.exe")));
        assert_eq!(o.linker_path, Some(PathBuf::from("C:/llvm/lld-link.exe")));
    }

    #[test]
    fn value_spellings() {
        assert_eq!(build_options(&["--backend=FASM"]).backend, Backend::FASM);
        assert_eq!(build_options(&["-b", "masm32"]).backend, Backend::MASM32);
        assert_eq!(build_options(&["--emit=obj"]).emit, Emit::Obj);
        assert_eq!(build_options(&["--emit", "asm"]).emit, Emit::Asm);
        assert_eq!(build_options(&["-l", "GoLink"]).linker, Some(Linker::GoLink));
        assert_eq!(build_options(&["-b", "fasm", "-l", "direct"]).linker, Some(Linker::Direct));
        assert_eq!(build_options(&["-b", "nasm", "-b", "fasm"]).backend, Backend::FASM);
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
        assert!(err(&["--linker", "ld"]).contains("unknown linker `ld`"));
        assert!(err(&["--emit", "dll"]).contains("unknown --emit kind"));
        assert!(err(&["--bogus"]).contains("unknown option `--bogus`"));
        assert!(err(&["--run=yes"]).contains("doesn't take a value"));
        assert!(err(&["a.sf", "b.sf"]).contains("only one input file"));
        assert!(err(&["--emit", "asm", "--run"]).contains("--run needs an executable"));
        assert!(err(&["-b", "nasm", "-l", "direct"]).contains("doesn't work with the nasm backend"));
        assert!(err(&["-b", "masm", "-l", "direct"]).contains("doesn't work with the masm backend"));
        assert!(err(&["-b", "fasm", "-l", "direct", "--linker-path", "x"]).contains("no linker"));
        assert!(err(&["-o", "prog.asm"]).contains("would be overwritten"));
        assert!(err(&["-o", "prog.OBJ"]).contains("would be overwritten"));
        assert!(err(&["--emit", "obj", "-o", "x.asm"]).contains("would be overwritten"));
        assert!(parse(&["--emit", "asm", "-o", "x.asm"]).is_ok());
        assert!(parse(&["--emit", "obj", "-o", "x.obj"]).is_ok());
    }
}
