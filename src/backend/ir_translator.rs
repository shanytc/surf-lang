use std::collections::{HashMap, HashSet};
use crate::backend::{generate, Dialect};
use crate::frontend::{IRNode, Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    JavaScript,
    /// MASM (ml.exe) 32-bit COFF; the three x86 backends share one code generator
    MASM32,
    /// NASM (`nasm -f win32`) 32-bit COFF
    NASM,
    /// FASM (`format MS COFF`) 32-bit COFF
    FASM,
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
    pub fn translate(
        nodes: &[IRNode],
        functions: &HashMap<String, (Vec<(String, Type)>, Type)>,
        ptr_vars: &HashSet<String>,
        backend: Backend) -> (String, Vec<String>) {
        match backend {
            Backend::JavaScript => todo!(),
            Backend::MASM32 => generate(nodes, functions, ptr_vars, Dialect::Masm),
            Backend::NASM => generate(nodes, functions, ptr_vars, Dialect::Nasm),
            Backend::FASM => generate(nodes, functions, ptr_vars, Dialect::Fasm),
        }
    }
}