//! Public entry-points for use by the CLI **and** the test-harness.

pub mod fast;
pub mod frontend;      // Lexer / Parser / IR definitions (exact code you already have)
pub mod backend;
pub mod shared_runtime; // Surf's math as a DLL beside the program (`--shared-runtime`)
pub mod assembler; // 64-bit MASM code made into objects without ml64.exe
pub mod import_library; // import libraries for Windows linkers
pub mod linker; // the objects of a 64-bit Windows program put together without a linker
pub mod small_c; // the part of C's library most programs use, for 64-bit Windows
pub mod toolchain;     // assemblers + linkers, shared by the CLI and the tests
pub mod incremental; // a big program built again: only the functions that changed
pub mod ready; // the runtime's functions made as the compiler is built
pub mod practice; // a small program compiled beside the one asked for
pub mod setup;         // `--setup`: download and install assemblers/linkers
pub mod diagnostics;   // compile errors with source locations, rendered like rustc's
mod sha256;
mod shared;

use frontend::Parser;
use backend::{ir_translator::IRTranslator as IR, Backend, Cpu, Format, Opt, Target};
pub use diagnostics::{CompileError, Diagnostic, Span};

/// Check Surf source and return `(assembly_source, libraries)` for `backend` on `target`, in
/// `format` (see `Backend::supports`), or every error found in the source.
pub fn try_compile_for(src: &str, backend: Backend, target: Target, format: Format) -> Result<(String, Vec<String>), CompileError> {
    try_compile_at(src, backend, target, format, Opt::default())
}

/// Like `try_compile_for`, optimized as much as `opt` says.
pub fn try_compile_at(src: &str, backend: Backend, target: Target, format: Format, opt: Opt) -> Result<(String, Vec<String>), CompileError> {
    try_compile_with(src, backend, target, format, opt, Cpu::default())
}

/// Like `try_compile_at`, for a CPU with the instruction sets of `cpu` (`--cpu`).
pub fn try_compile_with(src: &str, backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Result<(String, Vec<String>), CompileError> {
    let options = frontend::preprocess::Options { target, ..frontend::preprocess::Options::default() };
    compile_reading(&|options| Parser::from_source("input.sf", src, None, options), options, backend, target, format, opt, cpu)
}

/// `try_compile_with` for a program all of whose libraries are made, also what it doesn't call (see `ready::make`).
pub(crate) fn compile_whole(src: &str, backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Result<(String, Vec<String>), CompileError> {
    let options = frontend::preprocess::Options { target, whole: true, fast: Some(opt != Opt::Os), ..frontend::preprocess::Options::default() };
    compile_parser(Parser::from_source("input.sf", src, None, &options), backend, target, format, opt, cpu).map(|made| made.expect("a program read whole"))
}

/// Like `try_compile_for`, for the program in file `path` (and the files it uses), with the
/// names `defines` defined (`-D`).
pub fn try_compile_file(path: &std::path::Path, defines: &[(String, String)], backend: Backend, target: Target, format: Format, opt: Opt) -> Result<(String, Vec<String>), CompileError> {
    try_compile_file_with(path, defines, backend, target, format, opt, Cpu::default())
}

/// Like `try_compile_file`, for a CPU with the instruction sets of `cpu` (`--cpu`).
pub fn try_compile_file_with(path: &std::path::Path, defines: &[(String, String)], backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Result<(String, Vec<String>), CompileError> {
    let src = std::fs::read_to_string(path).map_err(|e| CompileError::new("", vec![Diagnostic::error(format!("cannot read {}: {e}", path.display()))]))?;
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string());
    let options = frontend::preprocess::Options { defines: defines.to_vec(), target, ..frontend::preprocess::Options::default() };
    compile_reading(&|options| Parser::from_source(&name, &src, Some(path), options), options, backend, target, format, opt, cpu)
}

/// Like `try_compile_file`, for the program file `name` with text `src`, at `path` (if it's one:
/// the files it uses are looked for next to it).
#[allow(clippy::too_many_arguments)]
pub fn try_compile_source(
    name: &str,
    src: &str,
    path: Option<&std::path::Path>,
    defines: &[(String, String)],
    backend: Backend,
    target: Target,
    format: Format,
    opt: Opt,
) -> Result<(String, Vec<String>), CompileError> {
    let options = frontend::preprocess::Options { defines: defines.to_vec(), target, ..frontend::preprocess::Options::default() };
    compile_reading(&|options| Parser::from_source(name, src, path, options), options, backend, target, format, opt, Cpu::default())
}

/// The program `read` gives a parser of, compiled: read first without the bodies of the libraries' methods nothing in
/// it seems to call, and again with all if one turns out to be called or there are errors.
#[allow(clippy::too_many_arguments)]
fn compile_reading(read: &dyn Fn(&frontend::preprocess::Options) -> Parser, options: frontend::preprocess::Options, backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Result<(String, Vec<String>), CompileError> {
    let options = frontend::preprocess::Options { whole: false, fast: Some(opt != Opt::Os), ..options };
    let parser = read(&options);
    let abridged = parser.abridged();
    // (code that calls a function that wasn't read can't be made: with all of them it can)
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compile_parser(parser, backend, target, format, opt, cpu))) {
        Ok(Ok(Some(made))) => return Ok(made),
        Ok(Err(errors)) if !abridged => return Err(errors),
        _ => {}
    }
    let options = frontend::preprocess::Options { whole: true, fast: None, ..options };
    compile_parser(read(&options), backend, target, format, opt, cpu).map(|made| made.expect("a program read whole"))
}

/// Whether programs free all they got before they end, at every level (`SURF_FREE_ALL=1`, for a check for leaks), not
/// only at `-O0`: `main` otherwise leaves to the system what it still holds.
pub fn free_all() -> bool {
    std::env::var_os("SURF_FREE_ALL").is_some_and(|v| !v.is_empty() && v != "0")
}

fn compile_parser(mut p: Parser, backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Result<Option<(String, Vec<String>)>, CompileError> {
    let mut ir = p.parse_program().map_err(|errors| CompileError::in_sources(p.sources().clone(), errors))?;
    // (nothing's done with the libraries' methods nothing calls)
    p.leave_unreached(&mut ir);
    // (lists of structs in two parts, where that's quicker: see `layout`; not at -O0 in a program built again in parts, as a change to one that has some builds it all)
    let whole = opt != Opt::O0 || incremental::is_alone(&ir);
    if whole {
        frontend::layout::split(&mut ir, &mut p.functions, &mut p.defs);
    }
    // (only the fields used of a struct read from a list)
    frontend::fields::read(&mut ir, &p.defs);
    let (mut ir, functions) = frontend::lower::lower(ir, &p.functions, &p.defs, target.pointer_size(), opt == Opt::Os, !free_all(), frontend::known::Copies::at(opt, whole));
    if p.has_wrong_values() || p.asked_for_more() || ready::missed() {
        return Ok(None);
    }
    // (a function that's neither the program's, Surf's, nor the C library's: see `clib`)
    let unknown = frontend::clib::unknown(&ir, &functions);
    if !unknown.is_empty() {
        return Err(CompileError::in_sources(p.sources().clone(), p.unknown_calls(&unknown)));
    }
    if target.os == backend::Os::Windows {
        let missing = p.missing_on_windows(&ir, &functions);
        if !missing.is_empty() {
            return Err(CompileError::in_sources(p.sources().clone(), p.unknown_calls(&missing)));
        }
    }
    p.stand_ins(&mut ir);
    frontend::optimize::own_math(&mut ir, target, frontend::runtime::MathFrom::Own);
    let made = IR::translate_all(ir, &functions, backend, target, format, opt, cpu);
    Ok(if p.is_wrong_apart() { None } else { made })
}

/// Like `try_compile_for`, but panics with the rendered errors if the source has any.
pub fn compile_for(src: &str, backend: Backend, target: Target, format: Format) -> (String, Vec<String>) {
    try_compile_for(src, backend, target, format).unwrap_or_else(|e| panic!("{e}"))
}

/// Like `compile_for`, for the machine the compiler runs on (`Target::host()`).
pub fn compile_to(src: &str, backend: Backend, format: Format) -> (String, Vec<String>) {
    compile_for(src, backend, Target::host(), format)
}

/// Like `compile_for`, for the machine the compiler runs on, as an object file.
pub fn compile(src: &str, backend: Backend) -> (String, Vec<String>) {
    compile_to(src, backend, Format::Object)
}

/// Parse Surf source and return `(masm_source, libraries)` for 32-bit Windows.
pub fn compile_to_masm(src: &str) -> (String, Vec<String>) {
    compile_for(src, Backend::MASM32, Target::WINDOWS_X86, Format::Object)
}
