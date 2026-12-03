//! Assembler syntax for the x86 code generator.
//!
//! `x86.rs` decides *what* to emit; a `Dialect` decides how MASM, NASM or FASM spell it.
//! Masm, Nasm and Fasm produce 32-bit COFF objects with the same symbol names, so any
//! COFF linker can link them (`/ENTRY:main` against msvcrt). FasmPe makes FASM write the
//! finished PE executable itself, with its own import table, so no linker is needed.

use crate::backend::library_for;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Masm,
    Nasm,
    /// FASM, `format MS COFF` (an object file for a linker)
    Fasm,
    /// FASM, `format PE console` (a complete executable, no linker)
    FasmPe,
}

impl Dialect {
    /// A 32-bit memory operand: `dword ptr [ebp-4]` (MASM) or `dword [ebp-4]`.
    pub fn dword(self, mem: &str) -> String {
        match self {
            Dialect::Masm => format!("dword ptr {mem}"),
            _ => format!("dword {mem}"),
        }
    }

    /// A 64-bit memory operand: `qword ptr [x]` (MASM) or `qword [x]`.
    pub fn qword(self, mem: &str) -> String {
        match self {
            Dialect::Masm => format!("qword ptr {mem}"),
            _ => format!("qword {mem}"),
        }
    }

    /// The address of a data label as an immediate: `offset lit0` (MASM) or `lit0`.
    pub fn address_of(self, label: &str) -> String {
        match self {
            Dialect::Masm => format!("offset {label}"),
            _ => label.to_string(),
        }
    }

    /// The source-level name of a C runtime function. 32-bit C symbols carry a leading
    /// underscore: MASM's `.model flat, c` adds it, NASM and FASM need it spelled out.
    /// (For FasmPe, `_printf` is a local stub that jumps through the import table.)
    pub fn extern_symbol(self, name: &str) -> String {
        match self {
            Dialect::Masm => name.to_string(),
            _ => format!("_{name}"),
        }
    }

    /// The source-level name of a Sulfur function. Everything except the entry point `main`
    /// gets an `sf_` prefix, so user names can't collide with instructions (`add`, `sub`),
    /// assembler directives or C runtime functions.
    pub fn function_symbol(self, name: &str) -> String {
        if name == "main" {
            self.extern_symbol("main")
        } else {
            self.extern_symbol(&format!("sf_{name}"))
        }
    }

    /// Everything before the data section: target, external symbols, libraries.
    /// `externs` are C runtime function names (undecorated, e.g. `printf`).
    pub fn file_header(self, externs: &[String], libraries: &[String]) -> String {
        let mut s = String::new();
        match self {
            Dialect::Masm => {
                s.push_str(".386\n.model flat, c\noption casemap:none\n\n");
                for e in externs {
                    s.push_str(&format!("extrn {}:PROC\n", self.extern_symbol(e)));
                }
                for lib in libraries {
                    s.push_str(&format!("includelib lib\\{lib}\n"));
                }
            }
            Dialect::Nasm => {
                s.push_str("bits 32\n\n");
                for e in externs {
                    s.push_str(&format!("extern {}\n", self.extern_symbol(e)));
                }
                s.push_str(&format!("global {}\n", self.function_symbol("main")));
            }
            Dialect::Fasm => {
                s.push_str("format MS COFF\n\n");
                for e in externs {
                    s.push_str(&format!("extrn {}\n", self.extern_symbol(e)));
                }
                s.push_str(&format!("public {}\n", self.function_symbol("main")));
                // mark the object SafeSEH-compatible (it registers no exception handlers),
                // so linkers can keep SafeSEH on
                s.push_str("feat_00 = 1\npublic feat_00 as '@feat.00'\n");
            }
            Dialect::FasmPe => {
                s.push_str(&format!("format PE console\nentry {}\n", self.function_symbol("main")));
            }
        }
        s.push('\n');
        s
    }

    pub fn data_section(self) -> &'static str {
        match self {
            Dialect::Masm => ".data\n",
            Dialect::Nasm => "section .data\n",
            Dialect::Fasm | Dialect::FasmPe => "section '.data' data readable writeable\n",
        }
    }

    pub fn code_section(self) -> &'static str {
        match self {
            Dialect::Masm => "\n.code\n",
            Dialect::Nasm => "\nsection .text\n",
            Dialect::Fasm | Dialect::FasmPe => "\nsection '.text' code readable executable\n",
        }
    }

    pub fn function_start(self, symbol: &str) -> String {
        match self {
            Dialect::Masm => format!("{symbol} proc\n"),
            _ => format!("{symbol}:\n"),
        }
    }

    pub fn function_end(self, symbol: &str) -> String {
        match self {
            Dialect::Masm => format!("{symbol} endp\n\n"),
            _ => "\n".to_string(),
        }
    }

    /// Everything after the last function. For FasmPe: a stub per imported function
    /// (`_printf: jmp dword [__imp__printf]`) and the import section, grouped by DLL.
    pub fn file_footer(self, externs: &[String]) -> String {
        match self {
            Dialect::Masm => "end main\n".to_string(),
            Dialect::Nasm | Dialect::Fasm => String::new(),
            Dialect::FasmPe => fasm_pe_imports(externs),
        }
    }
}

fn fasm_pe_imports(externs: &[String]) -> String {
    if externs.is_empty() {
        return String::new();
    }

    // group functions by the DLL that exports them (msvcrt.lib -> msvcrt.dll)
    let mut dlls: Vec<(String, Vec<&String>)> = Vec::new();
    for e in externs {
        let dll = library_for(e).trim_end_matches(".lib").to_string() + ".dll";
        match dlls.iter_mut().find(|(d, _)| *d == dll) {
            Some((_, funcs)) => funcs.push(e),
            None => dlls.push((dll, vec![e])),
        }
    }

    let mut s = String::from("; imported functions: call the stub, which jumps through the import table\n");
    for e in externs {
        s.push_str(&format!("_{e}: jmp dword [__imp__{e}]\n"));
    }

    s.push_str("\nsection '.idata' import data readable writeable\n");
    for (i, _) in dlls.iter().enumerate() {
        s.push_str(&format!("    dd 0,0,0,RVA __dll_{i},RVA __iat_{i}\n"));
    }
    s.push_str("    dd 0,0,0,0,0\n");
    for (i, (_, funcs)) in dlls.iter().enumerate() {
        s.push_str(&format!("__iat_{i}:\n"));
        for f in funcs {
            s.push_str(&format!("__imp__{f} dd RVA __name_{f}\n"));
        }
        s.push_str("    dd 0\n");
    }
    for (i, (dll, funcs)) in dlls.iter().enumerate() {
        s.push_str(&format!("__dll_{i} db '{dll}',0\n"));
        for f in funcs {
            s.push_str(&format!("align 2\n__name_{f} dw 0\n    db '{f}',0\n"));
        }
    }
    s
}
