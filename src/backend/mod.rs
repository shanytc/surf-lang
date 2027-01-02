pub mod ir_translator;
pub(crate) mod common;
pub mod fold;
mod peephole;
mod tidy;
pub(crate) mod dialect;
pub mod target;
mod x64;
mod x86;

pub use common::library_for;
pub use dialect::{Dialect, Syntax};
pub use ir_translator::{IRTranslator, Backend, Cpu, Format, Opt};
pub use target::{Arch, Os, Target};
