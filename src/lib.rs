//! Public entry-points for use by the CLI **and** the test-harness.

pub mod frontend;      // Lexer / Parser / IR definitions (exact code you already have)
pub mod backend;
pub mod toolchain;     // assemblers + linkers, shared by the CLI and the tests
pub mod setup;         // `--setup`: download and install assemblers/linkers
pub mod diagnostics;   // compile errors with source locations, rendered like rustc's
mod sha256;
mod shared;

use frontend::{Lexer, Parser};
use backend::{ir_translator::IRTranslator as IR, Backend, Format, Target};
pub use diagnostics::{CompileError, Diagnostic, Span};

/// Check Sulfur source and return `(assembly_source, libraries)` for `backend` on `target`, in
/// `format` (see `Backend::supports`), or every error found in the source.
pub fn try_compile_for(src: &str, backend: Backend, target: Target, format: Format) -> Result<(String, Vec<String>), CompileError> {
    let mut p = Parser::new(Lexer::new(src));
    let ir = p.parse_program().map_err(|errors| CompileError::new(src, errors))?;
    let (ir, functions) = frontend::lower::lower(ir, &p.functions, &p.defs, target.pointer_size());
    Ok(IR::translate_for(&ir, &functions, backend, target, format))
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

/// Parse Sulfur source and return `(masm_source, libraries)` for 32-bit Windows.
pub fn compile_to_masm(src: &str) -> (String, Vec<String>) {
    compile_for(src, Backend::MASM32, Target::WINDOWS_X86, Format::Object)
}
