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