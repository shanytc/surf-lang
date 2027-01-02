//! Assembler syntax for the code generators.
//!
//! `x86.rs` / `x64.rs` decide *what* to emit; a `Dialect` decides how an assembler spells it
//! for a target: operand syntax (MASM, NASM, FASM), object format (COFF, ELF, Mach-O, or a
//! finished PE executable for FASM), sections, and symbol names (C symbols carry a leading
//! underscore on 32-bit Windows and on macOS).

use crate::backend::common::{library_for, sized_register};
use crate::backend::target::{Arch, Os, Target};
use crate::backend::Format;
use crate::frontend::runtime;

/// An assembler's syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Masm,
    Nasm,
    Fasm,
}

/// How the code's section starts in 64-bit MASM assembly, and in that of a small program nothing in is aligned.
pub const MASM_CODE: [&str; 2] = ["\nsurf_text segment align(64) alias(\".text$mn\") 'CODE'\n", "\nsurf_text segment align(1) alias(\".text$mn\") 'CODE'\n"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dialect {
    pub syntax: Syntax,
    pub target: Target,
    pub format: Format,
    /// whether the program may print text that isn't ASCII (see `common::prints_unicode`): only
    /// then does `main` set a Windows console to UTF-8
    pub unicode: bool,
    /// whether there's no `main` (a library, or an object without one)
    pub library: bool,
    /// the shared runtime itself: what its functions' names start with (`surf_`: `__sf_exp` is
    /// `surf_exp` in it)
    pub shared: Option<&'static str>,
}

/// The name of function `name` in assembly, after what all begin with (see `Dialect::function_symbol`).
pub fn plain_name(name: &str) -> String {
    // (most are as they are)
    if name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return name.to_string();
    }
    let mut plain = String::with_capacity(name.len() + 16);
    for c in name.chars() {
        match c {
            '<' => plain.push_str("_of_"),
            '>' | '[' | ']' | ';' | ' ' | ',' | '(' | ')' | '-' => plain.push('_'),
            '*' => plain.push_str("ptr_"),
            crate::frontend::clib::OWN => {}
            c => plain.push(c),
        }
    }
    plain
}

impl Dialect {
    pub fn new(syntax: Syntax, target: Target, format: Format) -> Dialect {
        Dialect { syntax, target, format, unicode: true, library: false, shared: None }
    }

    fn x64(self) -> bool {
        self.target.arch == Arch::X64
    }

    /// FASM writing a finished Windows executable (no linker).
    fn direct(self) -> bool {
        self.format == Format::Executable
    }

    /// A 32-bit memory operand: `dword ptr [ebp-4]` (MASM) or `dword [ebp-4]`.
    pub fn dword(self, mem: &str) -> String {
        if let Some(register) = sized_register(mem, 4) {
            return register.to_string();
        }
        match self.syntax {
            Syntax::Masm => format!("dword ptr {mem}"),
            _ => format!("dword {mem}"),
        }
    }

    /// A 16-bit memory operand: `word ptr [x]` (MASM) or `word [x]`.
    pub fn word(self, mem: &str) -> String {
        if let Some(register) = sized_register(mem, 2) {
            return register.to_string();
        }
        match self.syntax {
            Syntax::Masm => format!("word ptr {mem}"),
            _ => format!("word {mem}"),
        }
    }

    /// An 8-bit memory operand: `byte ptr [x]` (MASM) or `byte [x]`.
    pub fn byte(self, mem: &str) -> String {
        if let Some(register) = sized_register(mem, 1) {
            return register.to_string();
        }
        match self.syntax {
            Syntax::Masm => format!("byte ptr {mem}"),
            _ => format!("byte {mem}"),
        }
    }

    /// A 64-bit memory operand: `qword ptr [x]` (MASM) or `qword [x]`.
    pub fn qword(self, mem: &str) -> String {
        if let Some(register) = sized_register(mem, 8) {
            return register.to_string();
        }
        match self.syntax {
            Syntax::Masm => format!("qword ptr {mem}"),
            _ => format!("qword {mem}"),
        }
    }

    /// The address of a data label as an immediate (32-bit code): `offset lit0` or `lit0`.
    pub fn address_of(self, label: &str) -> String {
        match self.syntax {
            Syntax::Masm => format!("offset {label}"),
            _ => label.to_string(),
        }
    }

    /// The name a C function has in the source: `_printf` where C symbols are decorated
    /// (32-bit Windows and macOS; MASM's `.model flat, c` adds it by itself), else `printf`.
    pub fn extern_symbol(self, name: &str) -> String {
        let decorated = match self.target.os {
            Os::MacOs => true,
            Os::Windows => self.target.arch == Arch::X86 && self.syntax != Syntax::Masm,
            Os::Linux => false,
        };
        if decorated { format!("_{name}") } else { name.to_string() }
    }

    /// Whether it's a program for Linux that the assembler and the linker built into the compiler make (see
    /// `toolchain::linux_program`): MASM's own knows no other system than Windows.
    pub fn linked_here(self) -> bool {
        self.syntax == Syntax::Masm && self.target.os == Os::Linux
    }

    /// Whether C function `name` is called through the program's table of the addresses of DLLs'
    /// functions, in one step, not by a jump the linker makes there: the shared runtime's, in
    /// 64-bit programs for Windows.
    fn direct_import(self, name: &str) -> bool {
        self.x64() && self.target.os == Os::Windows && runtime::shared_function(name).is_some()
    }

    /// What a `call` of C function `name` names.
    pub fn called(self, name: &str) -> String {
        if self.direct_import(name) { self.qword(&format!("[__imp_{name}]")) } else { self.extern_symbol(name) }
    }

    /// The lines that say C functions `externs` are defined elsewhere.
    fn extern_lines(self, externs: &[String]) -> String {
        let line = |e: &String| {
            let (symbol, kind) = if self.direct_import(e) { (format!("__imp_{e}"), "qword") } else { (self.extern_symbol(e), "proc") };
            match self.syntax {
                Syntax::Masm => format!("extrn {symbol}:{kind}\n"),
                Syntax::Nasm => format!("extern {symbol}\n"),
                Syntax::Fasm => format!("extrn {symbol}\n"),
            }
        };
        externs.iter().map(line).collect()
    }

    /// The source-level name of a Surf function. Everything except the entry point `main`
    /// gets an `sf_` prefix, so user names can't collide with instructions (`add`, `sub`),
    /// assembler directives or C runtime functions.
    pub fn function_symbol(self, name: &str) -> String {
        if name == "main" {
            return self.extern_symbol("main");
        }
        // (the shared runtime's, by the name programs call it)
        if let Some(start) = self.shared
            && let Some(shared) = runtime::shared_name(name)
        {
            return self.extern_symbol(&format!("{start}{shared}"));
        }
        // (a function made for a type such as `Option<*int>` has the type's name in its own:
        // the characters assemblers don't take in a name are written as letters)
        let plain = plain_name(name);
        self.extern_symbol(&format!("sf_{plain}"))
    }

    /// Everything before the data section: target, object format, external symbols.
    /// `externs` are C function names (undecorated, e.g. `printf`).
    pub fn file_header(self, externs: &[String], libraries: &[String]) -> String {
        let main = self.function_symbol("main");
        let mut s = String::new();
        match self.syntax {
            Syntax::Masm if self.x64() => {
                // (names as they're written: `Add` and `add` are two methods)
                s.push_str("option casemap:none

");
                s.push_str(&self.extern_lines(externs));
            }
            Syntax::Masm => {
                // .686: the Pentium Pro's instructions, with the x87 FPU that floats use
                s.push_str(".686\n.model flat, c\noption casemap:none\n\n");
                for e in externs {
                    s.push_str(&format!("extrn {}:PROC\n", self.extern_symbol(e)));
                }
                for lib in libraries {
                    s.push_str(&format!("includelib lib\\{lib}\n"));
                }
            }
            Syntax::Nasm => {
                // (code aligned with `nop`s of several bytes, as MASM does: those before a loop
                // are run on the way in)
                s.push_str(if self.x64() { "bits 64\ndefault rel\n%use smartalign\nalignmode p6\n\n" } else { "bits 32\n\n" });
                s.push_str(&self.extern_lines(externs));
                if !self.library {
                    s.push_str(&format!("global {main}\n"));
                }
            }
            Syntax::Fasm if self.direct() => {
                let format = if self.x64() { "PE64" } else { "PE" };
                if self.library {
                    s.push_str(&format!("format {format} console DLL\nentry surf_library_start\n\n"));
                    return s;
                }
                // reserve a 1 MB stack, like Microsoft's linker (FASM's default is smaller)
                s.push_str(&format!("format {format} console\nentry {main}\nstack 100000h\n"));
            }
            Syntax::Fasm => {
                let format = match (self.target.os, self.x64()) {
                    (Os::Windows, false) => "MS COFF",
                    (Os::Windows, true) => "MS64 COFF",
                    (_, false) => "ELF",
                    (_, true) => "ELF64",
                };
                s.push_str(&format!("format {format}\n\n"));
                s.push_str(&self.extern_lines(externs));
                if !self.library {
                    s.push_str(&format!("public {main}\n"));
                }
                if self.target == Target::WINDOWS_X86 {
                    // mark the object SafeSEH-compatible (it registers no exception handlers),
                    // so linkers can keep SafeSEH on
                    s.push_str("feat_00 = 1\npublic feat_00 as '@feat.00'\n");
                }
            }
        }
        s.push('\n');
        s
    }

    pub fn data_section(self) -> &'static str {
        match self.syntax {
            Syntax::Masm => ".data\n",
            Syntax::Nasm => "section .data\n",
            // (in an object file a section is only 4-aligned unless it says so, and data
            // that starts with values is 16-aligned; a program FASM writes whole has pages)
            Syntax::Fasm if self.target.os == Os::Windows && self.format != Format::Executable => {
                "section '.data' data readable writeable align 16\n"
            }
            Syntax::Fasm if self.target.os == Os::Windows => "section '.data' data readable writeable\n",
            // 32-bit ELF sections are only 4-aligned unless they say so; pairs of doubles need 16
            Syntax::Fasm => "section '.data' writeable align 16\n",
        }
    }

    /// The section of data nothing writes to, for a program the linker puts it beside the code of; None where
    /// it's in the section with the other data.
    pub fn fixed_section(self) -> Option<&'static str> {
        if !(self.target.os == Os::Windows || self.linked_here()) || !self.target.is_64_bit() || self.format == Format::Executable {
            return None;
        }
        Some(match self.syntax {
            Syntax::Masm => ".const\n",
            Syntax::Nasm => "section .rdata rdata align=16\n",
            Syntax::Fasm => "section '.rdata' data readable align 16\n",
        })
    }

    /// The section of data that starts as zeroes, which takes no room in the file (the system
    /// zeroes it as it loads the program): `.bss`.
    pub fn zeroed_section(self) -> &'static str {
        match self.syntax {
            Syntax::Masm => ".data?\n",
            Syntax::Nasm => "section .bss\n",
            // (no `data` in an object: FASM would mark the section as holding values too, and
            // linkers would read 0s that aren't in the file)
            Syntax::Fasm if self.target.os == Os::Windows && self.format != Format::Executable => {
                "section '.bss' readable writeable align 8\n"
            }
            Syntax::Fasm if self.target.os == Os::Windows => "section '.bss' data readable writeable\n",
            Syntax::Fasm => "section '.bss' writeable align 8\n",
        }
    }

    /// `bytes` zeroed bytes labelled `symbol` in the zeroed section, aligned for any value (8
    /// bytes; 4 for 32-bit MASM, whose sections are only that aligned, which doubles don't need).
    pub fn zeroed(self, symbol: &str, bytes: i64) -> String {
        match self.syntax {
            Syntax::Masm if self.x64() => format!("align 8\n{symbol} db {bytes} dup(?)\n"),
            Syntax::Masm => format!("align 4\n{symbol} db {bytes} dup(?)\n"),
            Syntax::Nasm => format!("alignb 8\n{symbol}: resb {bytes}\n"),
            Syntax::Fasm => format!("align 8\n{symbol} rb {bytes}\n"),
        }
    }

    /// A global variable of `bytes` bytes that starts with `data` (the rest are 0), 8-byte aligned
    /// as `zeroed` ones are.
    pub fn bytes(self, symbol: &str, data: &[u8], bytes: i64) -> String {
        let mut all = data.to_vec();
        all.resize((bytes.max(0) as usize).max(data.len()), 0);
        // (tables start where 16 bytes do: two doubles of a row are read at once)
        let start = if self.x64() && all.len() >= 1024 { 16 } else { 8 };
        let mut text = match self.syntax {
            Syntax::Masm if self.x64() => format!("align {start}\n"),
            Syntax::Masm => "align 4\n".to_string(),
            Syntax::Nasm => format!("align {start}, db 0\n"),
            Syntax::Fasm => format!("align {start}\n"),
        };
        // (short lines: MASM limits their length)
        text.reserve(symbol.len() + 2 + 5 * all.len() + 9 * (all.len() / 16 + 1));
        for (i, line) in all.chunks(16).enumerate() {
            text.push_str(if i == 0 { symbol } else { "   " });
            text.push_str(if i == 0 && self.syntax == Syntax::Nasm { ": db " } else { " db " });
            for (i, byte) in line.iter().enumerate() {
                text.push_str(if i == 0 { "" } else { ", " });
                for (least, by) in [(100, 100), (10, 10), (0, 1)] {
                    if *byte >= least {
                        text.push(char::from(b'0' + byte / by % 10));
                    }
                }
            }
            text.push('\n');
        }
        text
    }

    /// Global `symbol` of `bytes` bytes, starting with the addresses `at` (a symbol and a number
    /// of bytes past it, each as wide as a pointer: the linker writes them), the rest 0.
    pub fn addresses(self, symbol: &str, at: &[(String, i64)], bytes: i64) -> String {
        let (word, size) = if self.x64() { ("dq", 8) } else { ("dd", 4) };
        let mut text = match self.syntax {
            Syntax::Masm if self.x64() => "align 8\n".to_string(),
            Syntax::Masm => "align 4\n".to_string(),
            Syntax::Nasm => "align 8, db 0\n".to_string(),
            Syntax::Fasm => "align 8\n".to_string(),
        };
        for (i, (target, offset)) in at.iter().enumerate() {
            let label = match (i, self.syntax) {
                (0, Syntax::Nasm) => format!("{symbol}: "),
                (0, _) => format!("{symbol} "),
                _ => "    ".to_string(),
            };
            // (a number with no address: a short string's value)
            if target.is_empty() {
                text.push_str(&format!("{label}{word} {offset}\n"));
            } else {
                text.push_str(&format!("{label}{word} {target}+{offset}\n"));
            }
        }
        let rest = (bytes - size * at.len() as i64).max(0) as usize;
        for line in vec![0u8; rest].chunks(16) {
            let values: Vec<String> = line.iter().map(u8::to_string).collect();
            text.push_str(&format!("    db {}\n", values.join(", ")));
        }
        text
    }

    /// `code_section` for `code` of a program made `small`: it starts wherever it comes, unless something in it is
    /// where 64 bytes start.
    pub fn code_section_of(self, code: &str, small: bool) -> &'static str {
        if small && self.x64() && self.syntax == Syntax::Masm && !code.contains("align ") { MASM_CODE[1] } else { self.code_section() }
    }

    pub fn code_section(self) -> &'static str {
        match self.syntax {
            // (`.code`, but aligned by 64: a loop can start a line the processor caches instructions by)
            Syntax::Masm if self.x64() => MASM_CODE[0],
            Syntax::Masm => "\n.code\n",
            Syntax::Nasm => "\nsection .text\n",
            // (an object's section is only 4-aligned unless it says so: loops are aligned by up to 64)
            Syntax::Fasm if self.x64() && self.target.os == Os::Windows && self.format != Format::Executable => "\nsection '.text' code readable executable align 64\n",
            Syntax::Fasm if self.x64() && self.target.os != Os::Windows => "\nsection '.text' executable align 64\n",
            Syntax::Fasm if self.target.os == Os::Windows && self.format != Format::Executable => "\nsection '.text' code readable executable align 16\n",
            Syntax::Fasm if self.target.os == Os::Windows => "\nsection '.text' code readable executable\n",
            Syntax::Fasm => "\nsection '.text' executable align 16\n",
        }
    }

    pub fn function_start(self, symbol: &str) -> String {
        match self.syntax {
            Syntax::Masm => format!("{symbol} proc\n"),
            _ => format!("{symbol}:\n"),
        }
    }

    pub fn function_end(self, symbol: &str) -> String {
        match self.syntax {
            Syntax::Masm => format!("{symbol} endp\n\n"),
            _ => "\n".to_string(),
        }
    }

    /// The start of the runtime's own object (see `toolchain::RUNTIME_PART`): as `file_header`, but with
    /// nothing of the program's (`main`).
    pub fn runtime_header(self, externs: &[String]) -> String {
        let mut s = String::new();
        match self.syntax {
            Syntax::Masm => {
                s.push_str("option casemap:none\n\n");
                s.push_str(&self.extern_lines(externs));
            }
            Syntax::Nasm => {
                s.push_str(if self.x64() { "bits 64\ndefault rel\n%use smartalign\nalignmode p6\n\n" } else { "bits 32\n\n" });
                s.push_str(&self.extern_lines(externs));
            }
            Syntax::Fasm => {
                let format = match (self.target.os, self.x64()) {
                    (Os::Windows, false) => "MS COFF",
                    (Os::Windows, true) => "MS64 COFF",
                    (_, false) => "ELF",
                    (_, true) => "ELF64",
                };
                s.push_str(&format!("format {format}\n\n"));
                s.push_str(&self.extern_lines(externs));
            }
        }
        s
    }

    /// Symbols defined in this object that the other one uses.
    pub fn exports(self, symbols: &[String]) -> String {
        let word = if self.syntax == Syntax::Nasm { "global" } else { "public" };
        // (a library's functions are marked as such on Linux, or a program would take a copy of
        // one's first bytes, as it does of data)
        let kind = if self.shared.is_some() && self.syntax == Syntax::Nasm && self.target.os == Os::Linux { ":function" } else { "" };
        symbols.iter().map(|s| format!("{word} {s}{kind}\n")).collect()
    }

    /// Symbols the other object defines: its functions (`code`) and its data.
    pub fn imports(self, code: &[String], data: &[String]) -> String {
        let mut s = String::new();
        for (list, kind) in [(code, "proc"), (data, "byte")] {
            for symbol in list {
                s.push_str(&match self.syntax {
                    Syntax::Masm => format!("extrn {symbol}:{kind}\n"),
                    Syntax::Nasm => format!("extern {symbol}\n"),
                    Syntax::Fasm => format!("extrn {symbol}\n"),
                });
            }
        }
        s
    }

    /// Everything after the last function. For FASM writing an executable: a stub per imported
    /// function (`_printf: jmp dword [__imp__printf]`) and the import section, grouped by DLL.
    pub fn file_footer(self, externs: &[String]) -> String {
        match self.syntax {
            Syntax::Masm if self.x64() => "surf_text ends\nend\n".to_string(),
            Syntax::Masm if self.library => "end\n".to_string(),
            Syntax::Masm => "end main\n".to_string(),
            Syntax::Fasm if self.direct() => self.pe_imports(externs),
            // ELF: an empty .note.GNU-stack section marks the stack non-executable (without it
            // the linker warns and makes the stack executable)
            Syntax::Nasm if self.target.os == Os::Linux => "\nsection .note.GNU-stack noalloc noexec nowrite progbits\n".to_string(),
            Syntax::Fasm if self.target.os == Os::Linux => "\nsection '.note.GNU-stack'\n".to_string(),
            _ => String::new(),
        }
    }

    /// The rest of the shared runtime's assembly. Where FASM writes it whole, for its functions:
    /// what Windows calls as it loads it (which says it may go on), the table of its functions,
    /// sorted by name, and where it has addresses in it, which move with it.
    pub fn library_footer(self) -> String {
        let Some(start) = self.shared else { return String::new() };
        let mut names: Vec<String> = runtime::shared_names(self.target).map(|name| format!("{start}{name}")).collect();
        if !self.direct() {
            // (a linker makes it: 32-bit programs are one object, whose functions aren't seen from
            // outside unless they say so)
            let seen: Vec<String> = names.iter().map(|name| self.extern_symbol(name)).collect();
            return if !self.x64() && self.syntax != Syntax::Masm { self.exports(&seen) } else { String::new() };
        }
        names.sort_unstable();
        let n = names.len();
        let mut s = String::from("\nsection '.start' code readable executable\nsurf_library_start:\n    mov eax, 1\n");
        s.push_str(if self.x64() { "    ret\n" } else { "    ret 12\n" });
        s.push_str("\nsection '.edata' export data readable\n");
        // (its own name in the table is for people to read: Windows goes by the file's)
        s.push_str(&format!("    dd 0,0,0,RVA __library,1,{n},{n},RVA __functions,RVA __names,RVA __ordinals\n__functions:\n"));
        s.extend(names.iter().map(|name| format!("    dd RVA {}\n", self.extern_symbol(name))));
        s.push_str("__names:\n");
        s.extend(names.iter().map(|name| format!("    dd RVA __name_of_{name}\n")));
        s.push_str("__ordinals:\n");
        s.extend((0..n).map(|i| format!("    dw {i}\n")));
        s.push_str("__library db 'surf.dll',0\n");
        s.extend(names.iter().map(|name| format!("__name_of_{name} db '{name}',0\n")));
        // (a table of addresses with none in it isn't one Windows takes)
        s.push_str("\nsection '.reloc' fixups data readable discardable\n    if $=$$\n    dd 0,8\n    end if\n");
        s
    }

    fn pe_imports(self, externs: &[String]) -> String {
        if externs.is_empty() {
            return String::new();
        }
        let (word, jump) = if self.x64() { ("dq", "qword") } else { ("dd", "dword") };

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
        for e in externs.iter().filter(|e| !self.direct_import(e)) {
            s.push_str(&format!("{}: jmp {jump} [__imp_{e}]\n", self.extern_symbol(e)));
        }

        s.push_str("\nsection '.idata' import data readable writeable\n");
        for (i, _) in dlls.iter().enumerate() {
            s.push_str(&format!("    dd 0,0,0,RVA __dll_{i},RVA __iat_{i}\n"));
        }
        s.push_str("    dd 0,0,0,0,0\n");
        for (i, (_, funcs)) in dlls.iter().enumerate() {
            s.push_str(&format!("__iat_{i}:\n"));
            for f in funcs {
                s.push_str(&format!("__imp_{f} {word} RVA __name_{f}\n"));
            }
            s.push_str(&format!("    {word} 0\n"));
        }
        for (i, (dll, funcs)) in dlls.iter().enumerate() {
            s.push_str(&format!("__dll_{i} db '{dll}',0\n"));
            for f in funcs {
                s.push_str(&format!("align 2\n__name_{f} dw 0\n    db '{f}',0\n"));
            }
        }
        s
    }
}
