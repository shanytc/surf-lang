use std::collections::{HashMap, HashSet};
use crate::backend::{generate, Dialect};
use crate::frontend::{IRNode, Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    JavaScript,
    /// MASM (ml.exe); the three x86 backends share one code generator
    MASM32,
    /// NASM (`nasm -f win32`)
    NASM,
    /// FASM (`format MS COFF`, or `format PE console` for a direct executable)
    FASM,
}

/// What the generated assembly assembles into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    /// A 32-bit COFF object file, to be linked (every x86 backend).
    #[default]
    Object,
    /// A finished 32-bit PE console executable, no linker needed (FASM only).
    Executable,
}

impl Backend {
    /// Short lowercase name, as accepted by `--backend`.
    pub fn name(self) -> &'static str {
        match self {
            Backend::MASM32 => "masm",
            Backend::NASM => "nasm",
            Backend::FASM => "fasm",
            Backend::JavaScript => "javascript",
        }
    }

    /// Whether this backend can produce `format`.
    pub fn supports(self, format: Format) -> bool {
        match format {
            Format::Object => self != Backend::JavaScript,
            Format::Executable => self == Backend::FASM,
        }
    }
}

impl std::str::FromStr for Backend {
    type Err = String;

    /// Parse a backend name (case-insensitive): `masm` (or `masm32`), `nasm`, `fasm`.
    fn from_str(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "masm" | "masm32" => Ok(Backend::MASM32),
            "nasm" => Ok(Backend::NASM),
            "fasm" => Ok(Backend::FASM),
            _ => Err(format!("unknown backend `{name}` (expected masm, nasm or fasm)")),
        }
    }
}

pub struct IRTranslator;

impl IRTranslator {
    /// Generate assembly that assembles into an object file.
    pub fn translate(
        nodes: &[IRNode],
        functions: &HashMap<String, (Vec<(String, Type)>, Type)>,
        ptr_vars: &HashSet<String>,
        backend: Backend) -> (String, Vec<String>) {
        Self::translate_to(nodes, functions, ptr_vars, backend, Format::Object)
    }

    /// Generate assembly for `backend` that assembles into `format`.
    /// Panics if the backend doesn't support the format (see `Backend::supports`).
    pub fn translate_to(
        nodes: &[IRNode],
        functions: &HashMap<String, (Vec<(String, Type)>, Type)>,
        ptr_vars: &HashSet<String>,
        backend: Backend,
        format: Format) -> (String, Vec<String>) {
        assert!(backend.supports(format), "the {} backend can't produce {format:?}", backend.name());
        let dialect = match (backend, format) {
            (Backend::MASM32, _) => Dialect::Masm,
            (Backend::NASM, _) => Dialect::Nasm,
            (Backend::FASM, Format::Object) => Dialect::Fasm,
            (Backend::FASM, Format::Executable) => Dialect::FasmPe,
            (Backend::JavaScript, _) => todo!(),
        };
        generate(nodes, functions, ptr_vars, dialect)
    }
}
