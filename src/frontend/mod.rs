mod token;
mod lexer;
mod ast;
mod ir;
mod parser;
mod typecheck;
pub mod types;
pub mod format;
pub mod runtime;
pub mod structs;
pub mod lower;
pub mod preprocess;
pub mod optimize;

pub use lexer::Lexer;
pub use parser::Parser;
pub use ir::{IRNode, Local};
pub use ast::{Type, Expr, Heap, Literal, PrintArg};
pub use token::Token;