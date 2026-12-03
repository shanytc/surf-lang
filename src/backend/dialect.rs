//! Assembler syntax for the x86 code generator.
//!
//! `x86.rs` decides *what* to emit; a `Dialect` decides how MASM, NASM or FASM spell it.
//! All three produce 32-bit COFF objects with the same symbol names, so they link the same
//! way (`link.exe ... msvcrt.lib /ENTRY:main`).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Masm,
    Nasm,
    Fasm,
}

impl Dialect {
    /// A 32-bit memory operand: `dword ptr [ebp-4]` (MASM) or `dword [ebp-4]`.
    pub fn dword(self, mem: &str) -> String {
        match self {
            Dialect::Masm => format!("dword ptr {mem}"),
            Dialect::Nasm | Dialect::Fasm => format!("dword {mem}"),
        }
    }

    /// A 64-bit memory operand: `qword ptr [x]` (MASM) or `qword [x]`.
    pub fn qword(self, mem: &str) -> String {
        match self {
            Dialect::Masm => format!("qword ptr {mem}"),
            Dialect::Nasm | Dialect::Fasm => format!("qword {mem}"),
        }
    }

    /// The address of a data label as an immediate: `offset lit0` (MASM) or `lit0`.
    pub fn address_of(self, label: &str) -> String {
        match self {
            Dialect::Masm => format!("offset {label}"),
            Dialect::Nasm | Dialect::Fasm => label.to_string(),
        }
    }

    /// The source-level name of a C runtime function. 32-bit C symbols carry a leading
    /// underscore: MASM's `.model flat, c` adds it, NASM and FASM need it spelled out.
    pub fn extern_symbol(self, name: &str) -> String {
        match self {
            Dialect::Masm => name.to_string(),
            Dialect::Nasm | Dialect::Fasm => format!("_{name}"),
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
    pub fn file_header(self, externs: &[String], libraries: &[String]) -> String {
        let mut s = String::new();
        match self {
            Dialect::Masm => {
                s.push_str(".386\n.model flat, c\noption casemap:none\n\n");
                for e in externs {
                    s.push_str(&format!("extrn {e}:PROC\n"));
                }
                for lib in libraries {
                    s.push_str(&format!("includelib lib\\{lib}\n"));
                }
            }
            Dialect::Nasm => {
                s.push_str("bits 32\n\n");
                for e in externs {
                    s.push_str(&format!("extern {e}\n"));
                }
                s.push_str(&format!("global {}\n", self.function_symbol("main")));
            }
            Dialect::Fasm => {
                s.push_str("format MS COFF\n\n");
                for e in externs {
                    s.push_str(&format!("extrn {e}\n"));
                }
                s.push_str(&format!("public {}\n", self.function_symbol("main")));
            }
        }
        s.push('\n');
        s
    }

    pub fn data_section(self) -> &'static str {
        match self {
            Dialect::Masm => ".data\n",
            Dialect::Nasm => "section .data\n",
            Dialect::Fasm => "section '.data' data readable writeable\n",
        }
    }

    pub fn code_section(self) -> &'static str {
        match self {
            Dialect::Masm => "\n.code\n",
            Dialect::Nasm => "\nsection .text\n",
            Dialect::Fasm => "\nsection '.text' code readable executable\n",
        }
    }

    pub fn function_start(self, symbol: &str) -> String {
        match self {
            Dialect::Masm => format!("{symbol} proc\n"),
            Dialect::Nasm | Dialect::Fasm => format!("{symbol}:\n"),
        }
    }

    pub fn function_end(self, symbol: &str) -> String {
        match self {
            Dialect::Masm => format!("{symbol} endp\n\n"),
            Dialect::Nasm | Dialect::Fasm => "\n".to_string(),
        }
    }

    pub fn file_footer(self) -> &'static str {
        match self {
            Dialect::Masm => "end main\n",
            Dialect::Nasm | Dialect::Fasm => "",
        }
    }
}
