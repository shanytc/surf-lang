use std::collections::{HashMap, HashSet};
use crate::backend::dialect::{Dialect, Syntax};
use crate::backend::target::{Os, Target};
use crate::backend::{x64, x86};
use crate::frontend::{IRNode, Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    JavaScript,
    /// MASM: ml.exe (32-bit) or ml64.exe (64-bit), Windows only
    MASM32,
    /// NASM: every target
    NASM,
    /// FASM: Windows and Linux (it can't write macOS Mach-O files)
    FASM,
}

/// What the generated assembly assembles into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    /// An object file (COFF, ELF or Mach-O), to be linked.
    #[default]
    Object,
    /// A finished Windows executable, no linker needed (FASM only).
    Executable,
}

impl Backend {
    /// Every assembler backend.
    pub const ALL: [Backend; 3] = [Backend::MASM32, Backend::NASM, Backend::FASM];

    /// Short lowercase name, as accepted by `--backend`.
    pub fn name(self) -> &'static str {
        match self {
            Backend::MASM32 => "masm",
            Backend::NASM => "nasm",
            Backend::FASM => "fasm",
            Backend::JavaScript => "javascript",
        }
    }

    /// Whether this backend can generate code for `target`.
    pub fn supports_target(self, target: Target) -> bool {
        match self {
            Backend::MASM32 => target.os == Os::Windows,
            Backend::NASM => true,
            Backend::FASM => target.os != Os::MacOs,
            Backend::JavaScript => false,
        }
    }

    /// Whether this backend can produce `format` for `target`.
    pub fn supports(self, target: Target, format: Format) -> bool {
        self.supports_target(target)
            && match format {
                Format::Object => true,
                Format::Executable => self == Backend::FASM && target.os == Os::Windows,
            }
    }

    /// The backend `--backend` defaults to on `target`: MASM on Windows, NASM elsewhere.
    pub fn default_for(target: Target) -> Backend {
        if target.os == Os::Windows { Backend::MASM32 } else { Backend::NASM }
    }

    fn syntax(self) -> Syntax {
        match self {
            Backend::MASM32 => Syntax::Masm,
            Backend::NASM => Syntax::Nasm,
            Backend::FASM => Syntax::Fasm,
            Backend::JavaScript => unreachable!("the JavaScript backend has no assembler syntax"),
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
    /// Generate 32-bit Windows assembly that assembles into an object file.
    pub fn translate(
        nodes: &[IRNode],
        functions: &HashMap<String, (Vec<(String, Type)>, Type)>,
        ptr_vars: &HashSet<String>,
        backend: Backend) -> (String, Vec<String>) {
        Self::translate_for(nodes, functions, ptr_vars, backend, Target::WINDOWS_X86, Format::Object)
    }

    /// Generate assembly for `backend` and `target` that assembles into `format`.
    /// Panics if the combination isn't supported (see `Backend::supports`).
    pub fn translate_for(
        nodes: &[IRNode],
        functions: &HashMap<String, (Vec<(String, Type)>, Type)>,
        ptr_vars: &HashSet<String>,
        backend: Backend,
        target: Target,
        format: Format) -> (String, Vec<String>) {
        if backend == Backend::JavaScript {
            todo!("the JavaScript backend is not implemented");
        }
        assert!(
            backend.supports(target, format),
            "the {} backend can't produce {format:?} for {target}", backend.name()
        );
        let dialect = Dialect::new(backend.syntax(), target, format);
        if target.is_64_bit() {
            x64::generate(nodes, functions, ptr_vars, dialect)
        } else {
            x86::generate(nodes, functions, ptr_vars, dialect)
        }
    }
}
