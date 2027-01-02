//! Turning generated assembly into an executable: finding the assemblers and linkers, and
//! running them. Shared by the CLI (`main.rs`) and the test suite, so both build the same way.
//!
//! Assemblers (looked for in this order):
//!   masm   32-bit: $SURF_ML, <MASM32>\bin\ml.exe, Visual Studio's x86 ml.exe
//!          64-bit: built in (see `crate::assembler`); $SURF_ML64, or for what that doesn't know
//!                  Visual Studio's x64 ml64.exe                       (Windows only)
//!   nasm   $SURF_NASM, <tools>/nasm, then Windows: %LOCALAPPDATA%\bin\NASM (winget),
//!          C:\Program Files\NASM; elsewhere: `nasm` on PATH, /usr/local/bin, /opt/homebrew/bin
//!   fasm   $SURF_FASM, <tools>/fasm, then C:\fasm\FASM.EXE or `fasm` on PATH
//!
//! Linkers:
//!   surf    built in (windows-x64, see `crate::linker`)
//!   masm    MASM32's link.exe + its import libraries (windows-x86)   <MASM32>: $SURF_MASM32 or C:\masm32
//!   msvc    Visual Studio's link.exe (Windows)                       $SURF_MSVC, or found by its installer's files
//!   lld     LLVM's lld-link.exe (Windows)                            $SURF_LLVM or C:\Program Files\LLVM\bin
//!   golink  GoLink.exe, links against DLLs directly (Windows)        $SURF_GOLINK, <tools>\golink
//!   direct  no linker: FASM writes the executable itself (Windows)
//!   cc      the system C compiler driver (Linux, macOS)              $SURF_LINK_CC, $CC, or `cc`
//!
//! <tools> is where `--setup` installs: $SURF_TOOLS_DIR, else %LOCALAPPDATA%\surf\tools on
//! Windows and ~/.local/share/surf/tools elsewhere.

use crate::backend::{library_for, Arch, Backend, Format, Os, Target};
use crate::backend::dialect::Syntax;
use crate::frontend::runtime::is_shared_library;
use crate::fast::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Lines of tool output kept in error messages.
const MAX_LINES: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linker {
    /// MASM32's link.exe (Microsoft LINK 5.12) with import libraries made by MASM32's lib.exe
    /// (32-bit Windows)
    Masm,
    /// Visual Studio's link.exe, with import libraries made by its lib.exe
    Msvc,
    /// LLVM's lld-link, with import libraries made by llvm-lib
    Lld,
    /// GoLink, which links against the DLLs directly (no import libraries)
    GoLink,
    /// No linker: the assembler writes the executable (FASM on Windows)
    Direct,
    /// The system C compiler driver (`cc`), which links against libc (Linux, macOS)
    Cc,
    /// The one built in, for 64-bit Windows (see `crate::linker`)
    Surf,
}

impl Linker {
    pub const ALL: [Linker; 7] = [Linker::Surf, Linker::Masm, Linker::Msvc, Linker::Lld, Linker::GoLink, Linker::Direct, Linker::Cc];

    /// Name as accepted by `--linker`.
    pub fn name(self) -> &'static str {
        match self {
            Linker::Masm => "masm",
            Linker::Msvc => "msvc",
            Linker::Lld => "lld",
            Linker::GoLink => "golink",
            Linker::Direct => "direct",
            Linker::Cc => "cc",
            Linker::Surf => "surf",
        }
    }

    /// Whether `backend`'s output for `target` can be linked this way.
    pub fn supports(self, backend: Backend, target: Target) -> bool {
        backend.supports_target(target)
            && match self {
                Linker::Masm => target == Target::WINDOWS_X86,
                Linker::Msvc | Linker::Lld | Linker::GoLink => target.os == Os::Windows,
                Linker::Direct => backend.supports(target, Format::Executable),
                Linker::Cc => target.os != Os::Windows,
                Linker::Surf => target == Target::WINDOWS_X64,
            }
    }

    /// What the backend's assembly must assemble into for this linker.
    pub fn input_format(self) -> Format {
        match self {
            Linker::Direct => Format::Executable,
            _ => Format::Object,
        }
    }
}

impl std::str::FromStr for Linker {
    type Err = String;

    fn from_str(name: &str) -> Result<Self, String> {
        Linker::ALL
            .into_iter()
            .find(|l| l.name().eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("unknown linker `{name}` (expected surf, masm, msvc, lld, golink, direct or cc)"))
    }
}

/// The linker a backend uses for a target unless told otherwise: its own toolchain.
/// - Linux, macOS: `cc`
/// - windows, fasm: `direct` (FASM writes the .exe itself)
/// - windows-x86, masm: MASM32's link.exe (else msvc, lld, golink, whichever is installed)
/// - windows-x86, nasm: NASM ships no linker; its docs target Microsoft's LINK, so the first
///   installed of masm, msvc, golink, lld
/// - windows-x64, masm/nasm: `surf`, the one built in
pub fn default_linker(backend: Backend, target: Target) -> Linker {
    if target == Target::WINDOWS_X64 && backend != Backend::FASM { Linker::Surf } else { outside_linker(backend, target) }
}

/// The linker for what the one built in doesn't do (see `default_linker`): on windows-x64 the first installed
/// of msvc, lld, golink (MASM32 is 32-bit only).
pub fn outside_linker(backend: Backend, target: Target) -> Linker {
    if target.os != Os::Windows {
        return Linker::Cc;
    }
    if backend == Backend::FASM {
        return Linker::Direct;
    }
    let order: &[Linker] = match (target.arch, backend) {
        (Arch::X86, Backend::MASM32) => &[Linker::Masm, Linker::Msvc, Linker::Lld, Linker::GoLink],
        (Arch::X86, _) => &[Linker::Masm, Linker::Msvc, Linker::GoLink, Linker::Lld],
        (Arch::X64, _) => &[Linker::Msvc, Linker::Lld, Linker::GoLink],
    };
    order.iter().copied().find(|l| find_linker(*l, target).is_ok()).unwrap_or(order[0])
}

/// Where `--setup` installs tools.
pub fn tools_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SURF_TOOLS_DIR") {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
        Path::new(&local).join("surf").join("tools")
    } else {
        let data = std::env::var("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| Path::new(&std::env::var("HOME").unwrap_or_else(|_| ".".to_string())).join(".local/share"));
        data.join("surf").join("tools")
    }
}

/// The MASM32 SDK directory: $SURF_MASM32 or C:\masm32.
pub fn masm32_dir() -> PathBuf {
    PathBuf::from(std::env::var("SURF_MASM32").unwrap_or_else(|_| r"C:\masm32".to_string()))
}

/// The assembler for `backend` when generating for `target` (see the module docs).
pub fn find_assembler(backend: Backend, target: Target) -> Result<PathBuf, String> {
    let tools = tools_dir();
    let (env_var, mut candidates): (&str, Vec<PathBuf>) = match backend {
        Backend::MASM32 if target.is_64_bit() => ("SURF_ML64", msvc_bin_dir(Arch::X64).map(|d| d.join("ml64.exe")).into_iter().collect()),
        Backend::MASM32 => {
            let mut c = vec![masm32_dir().join(r"bin\ml.exe")];
            c.extend(msvc_bin_dir(Arch::X86).map(|d| d.join("ml.exe")));
            ("SURF_ML", c)
        }
        Backend::NASM => {
            let mut c = vec![tools.join("nasm").join(exe("nasm"))];
            if cfg!(windows) {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    c.push(Path::new(&local).join(r"bin\NASM\nasm.exe")); // winget per-user install
                }
                c.push(PathBuf::from(r"C:\Program Files\NASM\nasm.exe"));
            }
            ("SURF_NASM", c)
        }
        Backend::FASM => {
            let mut c = Vec::new();
            if cfg!(windows) {
                c.push(tools.join("fasm").join("FASM.EXE"));
                c.push(PathBuf::from(r"C:\fasm\FASM.EXE"));
            } else {
                // the Linux package has a 64-bit build (fasm.x64) next to the 32-bit one
                c.push(tools.join("fasm").join("fasm.x64"));
                c.push(tools.join("fasm").join("fasm"));
            }
            ("SURF_FASM", c)
        }
        Backend::JavaScript => return Err("the JavaScript backend has no assembler".to_string()),
    };
    if !cfg!(windows) {
        let name = backend.name();
        candidates.extend(which(name));
        for dir in ["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"] {
            candidates.push(Path::new(dir).join(name));
        }
    }
    if backend == Backend::MASM32 && target.is_64_bit() {
        let hint = "64-bit MASM (ml64.exe) comes with Visual Studio's C++ tools (MASM32 is 32-bit only); install them, use -b nasm or -b fasm, or -t windows-x86";
        return find_tool(env_var, &candidates, "the masm assembler (ml64.exe)", hint);
    }
    find_tool(env_var, &candidates, &format!("the {} assembler", backend.name()), &setup_hint(backend))
}

/// Kept for callers of the earlier API: the assembler for the host target.
pub fn assembler(backend: Backend) -> Result<PathBuf, String> {
    find_assembler(backend, Target::host())
}

/// The executables a linker needs.
#[derive(Debug, Clone)]
pub struct LinkerTools {
    /// the linker itself
    pub linker: PathBuf,
    /// lib.exe, to make import libraries (masm: the others' are made by `import_library`)
    pub librarian: Option<PathBuf>,
    /// directory of ready-made import libraries (masm: MASM32's lib directory)
    pub lib_dir: Option<PathBuf>,
}

impl LinkerTools {
    /// Use the linker at `path`; its librarian / libraries are looked for next to it.
    pub fn at(linker: Linker, path: PathBuf) -> LinkerTools {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        match linker {
            Linker::Masm => LinkerTools { lib_dir: dir.parent().map(|d| d.join("lib")), librarian: Some(dir.join("lib.exe")), linker: path },
            Linker::Msvc => LinkerTools { linker: path, librarian: None, lib_dir: None },
            Linker::Lld => LinkerTools { linker: path, librarian: None, lib_dir: None },
            Linker::GoLink | Linker::Direct | Linker::Cc | Linker::Surf => LinkerTools { linker: path, librarian: None, lib_dir: None },
        }
    }
}

/// Find an installed linker for `target` (see the module docs).
pub fn find_linker(linker: Linker, target: Target) -> Result<LinkerTools, String> {
    let found = |path: PathBuf| -> Result<LinkerTools, String> {
        let tools = LinkerTools::at(linker, path);
        for needed in [Some(&tools.linker), tools.librarian.as_ref()].into_iter().flatten() {
            if !needed.exists() {
                return Err(format!("{} not found", needed.display()));
            }
        }
        Ok(tools)
    };
    match linker {
        Linker::Masm => found(masm32_dir().join(r"bin\link.exe"))
            .map_err(|e| format!("{e}: the masm linker needs the MASM32 SDK in {} (surf --setup masm, or set SURF_MASM32)", masm32_dir().display())),
        Linker::Msvc => match msvc_bin_dir(target.arch) {
            Some(dir) => found(dir.join("link.exe")),
            None => Err("Visual Studio's C++ tools not found: install Visual Studio (or its Build Tools) with the C++ workload, or set SURF_MSVC to the folder holding link.exe".to_string()),
        },
        Linker::Lld => {
            let dir = std::env::var("SURF_LLVM").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(r"C:\Program Files\LLVM\bin"));
            found(dir.join("lld-link.exe"))
                .map_err(|e| format!("{e}: install LLVM (surf --setup llvm) or set SURF_LLVM to its bin folder"))
        }
        Linker::GoLink => {
            let candidates = vec![tools_dir().join(r"golink\GoLink.exe"), PathBuf::from(r"C:\GoLink\GoLink.exe")];
            find_tool("SURF_GOLINK", &candidates, "GoLink", "surf --setup golink").map(|p| LinkerTools::at(linker, p))
        }
        Linker::Surf => Ok(LinkerTools { linker: PathBuf::from("built in"), librarian: None, lib_dir: None }),
        Linker::Direct => Err("the direct linker has no tools: FASM writes the executable itself".to_string()),
        Linker::Cc => {
            for var in ["SURF_LINK_CC", "CC"] {
                if let Ok(cc) = std::env::var(var) {
                    let path = PathBuf::from(&cc);
                    if path.exists() {
                        return Ok(LinkerTools::at(linker, path));
                    }
                    if let Some(p) = which(&cc) {
                        return Ok(LinkerTools::at(linker, p));
                    }
                }
            }
            which("cc")
                .or_else(|| which("gcc"))
                .or_else(|| which("clang"))
                .map(|p| LinkerTools::at(linker, p))
                .ok_or_else(|| "no C compiler (cc, gcc or clang) on PATH to link with; install one (Linux: your distribution's build-essential/gcc package; macOS: xcode-select --install)".to_string())
        }
    }
}

/// Assemble `asm` with `backend`'s assembler (`tool`) into `out`: an object file for `target`,
/// or, for FASM generating `Format::Executable`, the finished program.
pub fn assemble(backend: Backend, target: Target, tool: &Path, asm: &Path, out: &Path) -> Result<(), String> {
    let (asm, out) = (absolute(asm)?, absolute(out)?);
    // run in the source's directory with a bare file name: no quoting issues for the input
    let mut cmd = Command::new(tool);
    cmd.current_dir(parent_dir(&asm));
    let asm_name = file_name(&asm);
    match backend {
        Backend::MASM32 if target.is_64_bit() => cmd.args(["/nologo", "/c"]).arg(format!("/Fo{}", out.display())).arg(asm_name),
        Backend::MASM32 => cmd.args(["/nologo", "/c", "/coff"]).arg(format!("/Fo{}", out.display())).arg(asm_name),
        Backend::NASM => {
            let format = match (target.os, target.arch) {
                (Os::Windows, Arch::X86) => "win32",
                (Os::Windows, Arch::X64) => "win64",
                (Os::Linux, Arch::X86) => "elf32",
                (Os::Linux, Arch::X64) => "elf64",
                (Os::MacOs, _) => "macho64",
            };
            cmd.args(["-f", format, "-o"]).arg(&out).arg(asm_name)
        }
        Backend::FASM => cmd.arg(asm_name).arg(&out),
        Backend::JavaScript => return Err("the JavaScript backend has no assembler".to_string()),
    };
    let result = cmd.output().map_err(|e| format!("cannot start {}: {e}", tool.display()))?;
    if !result.status.success() || !out.exists() {
        return Err(format!("the {} assembler failed:\n{}", backend.name(), tool_output(&result)));
    }
    Ok(())
}

/// Link the object `obj` (for `target`) into the console executable `exe`.
pub fn link(linker: Linker, target: Target, tools: &LinkerTools, obj: &Path, libs: &[String], exe: &Path) -> Result<(), String> {
    link_all(linker, target, tools, &[obj], libs, exe)
}

/// The line between a program's own assembly and its runtime's: each part is assembled into an
/// object of its own and the two are linked, as a C program and C's library are (see
/// `backend::x64::generate`).
pub const RUNTIME_PART: &str = "; ---------------- the runtime: an object of its own ----------------";

/// Generated assembly as the program's own part and its runtime's, if it has one (each assembled
/// into an object of its own: see `dialect::RUNTIME_PART`).
pub fn split_runtime(asm: &str) -> (&str, Option<&str>) {
    match asm.find(RUNTIME_PART) {
        Some(at) => (&asm[..at], Some(&asm[at..])),
        None => (asm, None),
    }
}

/// Where the runtime's object goes, beside the program's: `prog.obj`'s is `prog.runtime.obj`.
pub fn runtime_object(obj: &Path) -> PathBuf {
    let ext = obj.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    obj.with_extension(format!("runtime.{ext}"))
}

/// Whether the built-in assembler is used if no other is asked for (see `crate::assembler`).
fn built_in(backend: Backend, target: Target) -> bool {
    backend == Backend::MASM32 && target == Target::WINDOWS_X64 && std::env::var_os("SURF_ML64").is_none()
}

/// The assembler for `backend`, if there's one or none is needed: the message says how to get one.
pub fn can_assemble(backend: Backend, target: Target) -> Result<(), String> {
    if built_in(backend, target) { Ok(()) } else { find_assembler(backend, target).map(|_| ()) }
}

/// What assembles for `backend`, for `-v` to say: `tool`, the one built in, or the one found.
pub fn assembler_name(backend: Backend, target: Target, tool: Option<&Path>) -> String {
    match tool {
        Some(path) => path.display().to_string(),
        None if built_in(backend, target) => "built in".to_string(),
        None => find_assembler(backend, target).map_or_else(|e| e, |path| path.display().to_string()),
    }
}

/// Assembly `text` made into object `out` by `tool`; with none, by the assembler built in, if `text` is for
/// that and it knows all of it, or else by the one for `backend`. The text is written to `asm` if it's to be
/// kept (`keep`), or for the assembler to read.
fn assemble_to(backend: Backend, target: Target, tool: Option<&Path>, text: &str, asm: &Path, out: &Path, keep: bool) -> Result<(), String> {
    let write = |path: &Path, bytes: &[u8]| std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()));
    let made = if tool.is_none() && built_in(backend, target) { crate::assembler::assemble(text).ok() } else { None };
    if keep || made.is_none() {
        write(asm, text.as_bytes())?;
    }
    match (made, tool) {
        (Some(object), _) => write(out, &object),
        (None, Some(tool)) => assemble(backend, target, tool, asm, out),
        (None, None) => assemble(backend, target, &find_assembler(backend, target)?, asm, out),
    }
}

/// Write generated assembly to `asm_path` and assemble it into `product` (with `tool`, or if none is given as
/// `assemble_to` does): the program's own part
/// there, and its runtime's (if it has one) beside them (see `runtime_object`). The objects made,
/// the program's first.
pub fn assemble_text(backend: Backend, target: Target, tool: Option<&Path>, asm: &str, asm_path: &Path, product: &Path) -> Result<Vec<PathBuf>, String> {
    let (own, runtime) = split_runtime(asm);
    assemble_to(backend, target, tool, own, asm_path, product, true)?;
    let mut made = vec![product.to_path_buf()];
    if let Some(text) = runtime {
        let (path, obj) = (runtime_object(asm_path), runtime_object(product));
        assemble_to(backend, target, tool, text, &path, &obj, true)?;
        made.push(obj);
    }
    Ok(made)
}

/// How much of a program's assembly is worth an object of its own (see `code_parts`).
const PART: usize = 1 << 18;

/// Whether a program with this assembly of its own is made in parts (see `code_parts`).
pub fn is_big(own: &str) -> bool {
    own.len() / PART >= 2
}

/// Whether code in this syntax for `target` is ever cut in parts.
fn has_parts(syntax: Syntax, target: Target) -> bool {
    target.is_64_bit() && syntax != Syntax::Fasm && target.os != Os::MacOs
}

/// Whether a program with so much code and data may be made in parts: what else there is in its assembly isn't known yet.
pub(crate) fn may_have_parts(bytes: usize, syntax: Syntax, target: Target) -> bool {
    bytes >= PART && has_parts(syntax, target)
}

/// A big program's own assembly in parts, each to be assembled into an object of its own, all at once: the
/// data and the first functions, then the other functions in the order they're in. (How many there are
/// depends on the program alone, so the executable is the same on every machine.) A small one's, or
/// another assembler's than MASM's or NASM's 64-bit ones, is one part.
pub fn code_parts(backend: Backend, target: Target, own: &str) -> Vec<String> {
    let whole = || vec![own.to_string()];
    let masm = backend == Backend::MASM32;
    let n = (own.len() / PART).min(64);
    if !is_big(own) || !has_parts(backend.syntax(), target) {
        return whole();
    }
    let sections = if masm { crate::backend::dialect::MASM_CODE } else { ["\nsection .text\n"; 2] };
    let Some((section, start)) = sections.iter().find_map(|section| own.find(section).map(|at| (section, at + section.len()))) else { return whole() };
    let end = if masm { own.rfind("\nsurf_text ends\nend\n").map(|at| at + 1) } else { own.rfind("\nsection .note").or(Some(own.len())) };
    let Some(end) = end.filter(|end| *end > start) else { return whole() };
    let (header, code, footer) = (&own[..start], &own[start..end], &own[end..]);

    // what the header says of each symbol: MASM's kinds of those other objects have, and which
    // are for other objects to see
    let mut known: HashMap<&str, &str> = HashMap::default();
    let mut seen: HashSet<&str> = HashSet::default();
    let mut in_table: HashSet<&str> = HashSet::default();
    for line in header.lines() {
        if let Some(name) = line.strip_prefix("extrn ").or_else(|| line.strip_prefix("extern ")) {
            let (name, kind) = name.split_once(':').unwrap_or((name, ""));
            known.insert(name, kind);
        } else if let Some(name) = line.strip_prefix("public ").or_else(|| line.strip_prefix("global ")) {
            known.insert(name, "byte");
            seen.insert(name);
        } else if line.contains("dq ") {
            in_table.extend(symbols(line));
        }
    }
    // (the function that starts on a line; or another name of the one after it, whose code is the same: see `fold`)
    let function = |line: &'_ str| -> Option<usize> {
        let name = if masm { line.strip_suffix(" proc").or_else(|| line.strip_suffix(" label near")) } else { line.strip_suffix(':').filter(|name| seen.contains(name)) };
        name.map(str::len)
    };

    // cut where a function starts
    let mut cuts = vec![0];
    for i in 1..n {
        let mut at = code.len() / n * i;
        while !code.is_char_boundary(at) {
            at += 1;
        }
        // (not between two one of which goes on into the other: see `fold`)
        let ended = |k: usize| code[..k].lines().rev().find(|line| line.starts_with("    ")).is_none_or(crate::backend::fold::is_end);
        let found = code[at..].match_indices("\n\n").map(|(k, _)| at + k + 2).find(|k| code[*k..].lines().next().is_some_and(|line| function(line).is_some()) && ended(*k));
        if let Some(found) = found.filter(|f| f > cuts.last().unwrap()) {
            cuts.push(found);
        }
    }
    cuts.push(code.len());
    let pieces: Vec<&str> = cuts.windows(2).map(|w| &code[w[0]..w[1]]).collect();
    // what each defines that another may name: its functions, and its traps, which the data names
    let looked: Vec<(Vec<&str>, HashSet<&str>)> = crate::fast::abreast(pieces.len(), |i| {
        let mut defined = Vec::new();
        for line in pieces[i].lines().filter(|l| !l.starts_with(' ')) {
            if let Some(end) = function(line) {
                defined.push(&line[..end]);
            } else if let Some(name) = line.strip_suffix(':').map(|l| l.trim_end_matches(':')).filter(|l| in_table.contains(l)) {
                defined.push(name);
            }
        }
        (defined, symbols(pieces[i]).collect())
    });
    known.extend(looked.iter().flat_map(|(defined, _)| defined.iter().map(|name| (*name, "proc"))));
    let names = |i: usize, used: &mut dyn Iterator<Item = &str>, declared: &dyn Fn(&str) -> bool| -> String {
        let own: HashSet<&str> = looked[i].0.iter().copied().collect();
        let mut wanted: Vec<&str> = used.filter(|name| known.contains_key(name) && !own.contains(name) && !declared(name)).collect();
        wanted.sort_unstable();
        wanted.dedup();
        wanted.iter().map(|name| if masm { format!("extrn {name}:{}\n", known[name]) } else { format!("extern {name}\n") }).collect()
    };
    let word = if masm { "public" } else { "global" };
    let elsewhere: HashSet<&str> = looked[1..].iter().flat_map(|(defined, _)| defined.iter().copied()).collect();
    let mut kept: HashSet<&str> = HashSet::default();
    let mut first = String::with_capacity(header.len());
    let mut top = 0;
    for line in header.split_inclusive('\n') {
        let name = ["public ", "global ", "extrn ", "extern "].iter().find_map(|w| line.strip_prefix(w)).map(|l| l.trim_end().split(':').next().unwrap_or(""));
        if name.is_some() && top == 0 {
            top = first.len();
        }
        if name.is_some_and(|name| elsewhere.contains(name)) {
            continue;
        }
        kept.extend(name);
        first.push_str(line);
    }
    let start_line = if masm { "option casemap:none\n\n" } else { &header[..header.find("\n\n").map_or(0, |at| at + 2)] };
    first.insert_str(top, &names(0, &mut looked[0].1.iter().copied().chain(in_table.iter().copied()), &|name| kept.contains(name)));
    first.push_str(pieces[0]);
    first.push_str(footer);
    let mut parts = vec![first];
    parts.extend((1..pieces.len()).map(|i| {
        let mut part = String::with_capacity(pieces[i].len() + (1 << 16));
        part.push_str(start_line);
        part.push_str(&names(i, &mut looked[i].1.iter().copied(), &|_| false));
        looked[i].0.iter().for_each(|name| part.push_str(&format!("{word} {name}\n")));
        part.push_str(&section[1..]);
        part.push_str(pieces[i]);
        part.push_str(footer);
        part
    }));
    parts
}

/// The names in assembly `text` (and its instructions, registers and numbers).
fn symbols(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '@' | '?' | '.'))).filter(|w| w.len() > 1 && !w.as_bytes()[0].is_ascii_digit())
}

/// Assemble each of `texts` (see `code_parts`) and the runtime's, all at once; the objects, the first at
/// `product`, the others beside it (`prog.part2.obj`).
pub fn assemble_parts(backend: Backend, target: Target, tool: Option<&Path>, texts: &[String], runtime: Option<&str>, asm_path: &Path, product: &Path) -> Result<Vec<PathBuf>, String> {
    let part = |path: &Path, i: usize| if i == 0 { path.to_path_buf() } else { path.with_extension(format!("part{}.{}", i + 1, path.extension().unwrap_or_default().to_string_lossy())) };
    let count = texts.len() + usize::from(runtime.is_some());
    let made = crate::fast::abreast(count, |i| {
        let (text, asm, obj) = match (texts.get(i), runtime) {
            (Some(text), _) => (text.as_str(), part(asm_path, i), part(product, i)),
            (None, text) => (text.unwrap_or_default(), runtime_object(asm_path), runtime_object(product)),
        };
        // (the parts' files aren't kept: see `main`)
        assemble_to(backend, target, tool, text, &asm, &obj, i == 0 || i == texts.len())?;
        Ok(obj)
    });
    made.into_iter().collect()
}

/// The objects of `texts` and the runtime's, as `assemble_parts` makes them, by the assembler built into the
/// compiler, in memory. None if there's something in them it doesn't know.
pub fn objects_of(texts: &[String], runtime: Option<&str>) -> Option<Vec<Vec<u8>>> {
    let all: Vec<&str> = texts.iter().map(String::as_str).chain(runtime).collect();
    crate::fast::abreast(all.len(), |i| crate::assembler::assemble(all[i]).map_err(|what| crate::fast::done(&what)).ok()).into_iter().collect()
}

/// `objects_of` for a program made small, linked into `exe`: a file is whole pieces of 512 bytes, and what the last one
/// of its code has left is for loops to start where they're the fastest (see `assembler::assemble_in_room`). None if it
/// has to be made another way.
pub fn small_program(texts: &[String], runtime: Option<&str>, libs: &[String], exe: &Path) -> Option<()> {
    let objects = objects_of(texts, runtime)?;
    crate::fast::done("assembled");
    let (ready, own_c) = (crate::ready::linked(), small_c(libs));
    let program = linked(&objects, ready.as_ref(), None, own_c, exe).ok()?;
    let texts: Vec<&str> = texts.iter().map(String::as_str).chain(runtime).collect();
    // (what's put after the code starts at 16s, which may take some of it)
    let room = crate::linker::room_after_code(&program);
    crate::fast::done("linked");
    let better = [room, room.saturating_sub(16)].into_iter().filter(|room| *room > 0).find_map(|room| {
        let objects = crate::assembler::assemble_in_room(&texts, room)?;
        linked(&objects, ready.as_ref(), None, own_c, exe).ok().filter(|p| p.len() <= program.len())
    });
    crate::fast::done("loops moved into the room left");
    write_program(exe, &better.unwrap_or(program)).ok()
}

/// The program `exe` for 64-bit Linux, all of it made here: `texts` and `runtime` (see `objects_of`) are for the assembler
/// built in, and what it uses of C's library is Surf's own (see `small_c`). An error if there's something in it that these
/// don't know: it's made by NASM and `cc` then.
pub fn linux_program(texts: &[String], runtime: Option<&str>, libs: &[String], exe: &Path) -> Result<(), String> {
    let forms = small_c(libs).ok_or("all of C's library")?;
    let objects = objects_of(texts, runtime).ok_or("some of its assembly")?;
    crate::fast::done("assembled");
    let program = crate::linker::link_linux(&objects, Some(forms))?;
    let failed = |e| format!("cannot write {}: {e}", exe.display());
    // (a program that's running keeps the file it's from: it's a new one)
    let _ = std::fs::remove_file(exe);
    std::fs::write(exe, program).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // (may be run by whoever may read it)
        let mode = std::fs::metadata(exe).map_err(failed)?.permissions().mode();
        std::fs::set_permissions(exe, std::fs::Permissions::from_mode(mode | (mode & 0o444) >> 2)).map_err(failed)?;
    }
    crate::fast::done("linked");
    Ok(())
}

/// Link `objects` into the program `exe` with the linker built into the compiler.
pub fn link_objects<O: AsRef<[u8]> + Sync>(objects: &[O], libs: &[String], exe: &Path) -> Result<(), String> {
    link_here(objects, crate::ready::linked().as_ref(), None, small_c(libs), exe)
}

/// Whether a program with libraries `libs` can have the small C library, and then what its `printf` has to know (see
/// `small_c`).
fn small_c(libs: &[String]) -> Option<crate::small_c::Forms> {
    use crate::small_c::{EVERY_FORM, Forms, SYSTEM_FORMS, WHOLE};
    let has = |library: &str| libs.iter().any(|lib| lib == library);
    let forms = if has(EVERY_FORM) { Forms::Every } else if has(SYSTEM_FORMS) { Forms::System } else if has(crate::small_c::LONG_FORMS) { Forms::Long } else { Forms::Plain };
    (!has(WHOLE) && !libs.iter().any(|lib| is_shared_library(lib))).then_some(forms)
}

fn link_here<O: AsRef<[u8]> + Sync>(objects: &[O], ready: Option<&crate::ready::Linked>, exports: Option<&[String]>, small_c: Option<crate::small_c::Forms>, exe: &Path) -> Result<(), String> {
    let program = linked(objects, ready, exports, small_c, exe)?;
    write_program(exe, &program).map_err(|e| format!("cannot write {}: {e}", exe.display()))
}

/// The file of the program being built: its path, and once it's opened, the file and whether it's a new one.
type Opened = crate::fast::Later<'static, Option<(std::fs::File, bool)>>;
thread_local! {
    static PROGRAM: std::cell::RefCell<Option<(PathBuf, Option<Opened>)>> = const { std::cell::RefCell::new(None) };
    /// Whether the program made on this thread is wanted as objects, not as assembly, if it can be; and those.
    static OBJECTS: std::cell::RefCell<(bool, Option<Vec<Vec<u8>>>)> = const { std::cell::RefCell::new((false, None)) };
}

thread_local! {
    static UNCUT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A big program's own code goes in one object too, not in one for each thread to put together: for tests, which compare it with
/// what's made of its assembly. (Each object starts where a cache line does, which is all that differs.)
pub fn leave_uncut(whole: bool) {
    UNCUT.set(whole);
}

/// Whether it does.
pub(crate) fn is_uncut() -> bool {
    UNCUT.get()
}

/// Whether the program made next on this thread may be made as objects (see `made_objects`), with no assembly.
pub fn want_objects(wanted: bool) {
    OBJECTS.set((wanted, None));
}

pub(crate) fn wants_objects() -> bool {
    OBJECTS.with_borrow(|(wanted, _)| *wanted)
}

pub(crate) fn objects_are(objects: Vec<Vec<u8>>) {
    OBJECTS.with_borrow_mut(|(_, made)| *made = Some(objects));
}

/// The program can't be made as objects: it's asked for as assembly the next time.
pub(crate) fn no_objects() {
    want_objects(false);
}

/// The objects the program was made as, its own and its runtime's: its assembly is empty then.
pub fn made_objects() -> Option<Vec<Vec<u8>>> {
    OBJECTS.with_borrow_mut(|(_, made)| made.take())
}

/// The program is going to be `exe`, linked here: `open_early` may open it.
pub fn program_is(exe: &Path) {
    // (a build that starts over)
    not_written();
    PROGRAM.set(Some((exe.to_path_buf(), None)));
}

/// Have the program's file opened while its code is made, which takes Windows longer than writing it. There are no errors in
/// the program any more; what's in the file stays until there's another program to put there.
pub fn open_early() {
    PROGRAM.with_borrow_mut(|program| {
        if let Some((exe, opened @ None)) = program {
            let exe = exe.clone();
            *opened = Some(crate::fast::begin(move || {
                let open = |new: bool| std::fs::OpenOptions::new().write(true).create_new(new).open(&exe).ok().map(|file| (file, new));
                open(false).or_else(|| open(true))
            }));
        }
    });
}

/// The file `open_early` opened, if it could: it's no longer waiting for the program.
fn opened() -> Option<(PathBuf, std::fs::File, bool)> {
    let (exe, opened) = PROGRAM.take()?;
    let (file, new) = opened?.get()?;
    Some((exe, file, new))
}

/// The program isn't written to the file `open_early` opened, if it did: closed, and gone if it wasn't there before.
pub fn not_written() {
    if let Some((exe, file, new)) = opened() {
        drop(file);
        if new {
            let _ = std::fs::remove_file(exe);
        }
    }
}

/// Write `program` to the file `exe`.
fn write_program(exe: &Path, program: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    match opened() {
        Some((path, mut file, new)) if path == exe => {
            let before = if new { 0 } else { file.metadata()?.len() };
            file.write_all(program)?;
            if before > program.len() as u64 {
                file.set_len(program.len() as u64)?;
            }
            Ok(())
        }
        _ => std::fs::write(exe, program),
    }
}

/// The bytes of the program made of `objects`, those of the program compiled last on this thread (for tests).
pub fn program_of(objects: &[Vec<u8>], libs: &[String]) -> Result<Vec<u8>, String> {
    linked(objects, crate::ready::linked().as_ref(), None, small_c(libs), Path::new("program.exe"))
}

/// The bytes of the program `exe` made of `objects`.
fn linked<O: AsRef<[u8]> + Sync>(objects: &[O], ready: Option<&crate::ready::Linked>, exports: Option<&[String]>, small_c: Option<crate::small_c::Forms>, exe: &Path) -> Result<Vec<u8>, String> {
    let name = file_name(exe).to_string();
    crate::linker::link(objects, ready, &|f| library_for(f).trim_end_matches(".lib").to_string() + ".dll", exports.map(|e| (name.as_str(), e)), small_c).map_err(|what| format!("the built-in linker doesn't know {what}"))
}

/// Link object files (in one folder) into an executable, as `link` does one.
pub fn link_all(linker: Linker, target: Target, tools: &LinkerTools, objs: &[&Path], libs: &[String], exe: &Path) -> Result<(), String> {
    link_product(linker, target, tools, objs, libs, &Product::Program, exe)
}

/// As `link_all`, for a program that uses the shared library `library`, in the program's folder
/// (see `shared_runtime`).
pub fn link_with(linker: Linker, target: Target, tools: &LinkerTools, objs: &[&Path], libs: &[String], library: &Path, exe: &Path) -> Result<(), String> {
    link_product(linker, target, tools, objs, libs, &Product::ProgramWith(library), exe)
}

/// Link object files (in one folder) into a shared library whose functions `exports` programs call.
pub fn link_library(linker: Linker, target: Target, tools: &LinkerTools, objs: &[&Path], exports: &[String], library: &Path) -> Result<(), String> {
    link_product(linker, target, tools, objs, &[], &Product::Library(exports), library)
}

/// What a linker makes.
enum Product<'a> {
    Program,
    /// a program that uses this shared library, in the program's folder
    ProgramWith(&'a Path),
    /// a shared library with these functions for programs
    Library(&'a [String]),
}

fn link_product(linker: Linker, target: Target, tools: &LinkerTools, objs: &[&Path], libs: &[String], product: &Product, exe: &Path) -> Result<(), String> {
    let exports: Option<&[String]> = if let Product::Library(names) = product { Some(*names) } else { None };
    let objs = objs.iter().map(|o| absolute(o)).collect::<Result<Vec<PathBuf>, String>>()?;
    let exe = absolute(exe)?;
    let obj = objs[0].clone();
    if linker == Linker::Surf {
        let threads = crate::fast::threads(objs.len(), 4);
        let read = crate::fast::abreast(threads, |thread| objs.iter().enumerate().skip(thread).step_by(threads).map(|(i, o)| (i, std::fs::read(o).map_err(|e| format!("cannot read {}: {e}", o.display())))).collect::<Vec<_>>());
        let read: std::collections::BTreeMap<usize, Result<Vec<u8>, String>> = read.into_iter().flatten().collect();
        let objects = read.into_values().collect::<Result<Vec<_>, String>>()?;
        return link_here(&objects, None, exports, if matches!(product, Product::Program) { small_c(libs) } else { None }, &exe);
    }
    let mut names: Vec<std::ffi::OsString> = objs.iter().map(|o| std::ffi::OsString::from(file_name(o))).collect();
    let mut cmd = Command::new(&tools.linker);
    cmd.current_dir(parent_dir(&obj));
    let mut temp_dir = None;
    let x64 = target.is_64_bit();
    match linker {
        Linker::Masm => {
            let lib_dir = tools.lib_dir.clone().unwrap_or_else(|| masm32_dir().join("lib"));
            cmd.arg("/nologo").args(&names);
            // import libraries made here with MASM32's lib.exe, ahead of MASM32's own: its
            // kernel32.lib names Windows functions the stdcall way (`_SetConsoleOutputCP@4`) while
            // Surf imports them by their plain names, as C functions are, and its msvcrt.lib
            // predates some functions (`_set_output_format`)
            let info = read_coffs(&objs)?;
            if !info.imports.is_empty() {
                let librarian = tools.librarian.as_ref().ok_or("no librarian to make import libraries")?;
                let dir = unique_temp_dir("surf-implib")?;
                let implibs = import_libraries(librarian, &info.imports, &dir);
                temp_dir = Some(dir);
                cmd.args(implibs?);
            }
            // (the shared runtime's import library is made here, with the others)
            cmd.args(libs.iter().filter(|lib| !is_shared_library(lib) && ![crate::small_c::WHOLE, crate::small_c::EVERY_FORM, crate::small_c::SYSTEM_FORMS, crate::small_c::LONG_FORMS].contains(&lib.as_str())).map(|lib| lib_dir.join(lib)));
            entry_options(&mut cmd, exports);
            cmd.arg(format!("/OUT:{}", exe.display()));
        }
        Linker::Msvc | Linker::Lld => {
            let info = read_coffs(&objs)?;
            let dir = unique_temp_dir("surf-implib")?;
            let implibs = own_import_libraries(&info.imports, x64, &dir);
            temp_dir = Some(dir);
            let implibs = implibs?;
            cmd.arg("/nologo").args(&names).args(&implibs);
            entry_options(&mut cmd, exports);
            cmd.arg(if x64 { "/MACHINE:X64" } else { "/MACHINE:X86" });
            // (Visual Studio's linker writes what made the program into it, which no program
            // reads: the "Rich" header of its tools' versions, a debug record of its sections, and
            // "volatile metadata"; left out, as other linkers do: with the "Rich" header gone the
            // headers fit in 512 bytes, the file's smallest piece)
            if linker == Linker::Msvc {
                cmd.args(["/EMITTOOLVERSIONINFO:NO", "/EMITPOGOPHASEINFO", "/EMITVOLATILEMETADATA:NO"]);
            }
            // (`SURF_LINK_MAP` set: a map of where each function is, beside the executable, for
            // a profiler to say which function a sampled address is in)
            if std::env::var_os("SURF_LINK_MAP").is_some() {
                cmd.arg(format!("/MAP:{}", exe.with_extension("map").display()));
            }
            if !x64 && !info.safeseh {
                // objects without @feat.00 (MASM 6.14's) can't take part in SafeSEH
                cmd.arg("/SAFESEH:NO");
            }
            cmd.arg(format!("/OUT:{}", exe.display()));
        }
        Linker::GoLink => {
            let info = read_coffs(&objs)?;
            objs.iter().try_for_each(|obj| static_labels(obj))?;
            if !x64 {
                cmd.arg("/mix");
            }
            match exports {
                Some(exports) => {
                    cmd.arg("/dll");
                    for name in exports {
                        cmd.args(["/export", name]);
                    }
                }
                None => {
                    cmd.args(["/console", "/entry", if x64 { "main" } else { "_main" }]);
                }
            }
            cmd.arg("/fo");
            cmd.arg(&exe).args(&names);
            cmd.args(dlls_for(&info.imports).into_iter().map(|(dll, _)| dll));
        }
        Linker::Cc => {
            match (target.os, target.arch) {
                // the generated code uses absolute addresses: link a non-PIE executable
                (Os::Linux, Arch::X86) if exports.is_some() => cmd.args(["-m32", "-Wl,-z,notext"]),
                (Os::Linux, Arch::X64) if exports.is_some() => &mut cmd,
                (Os::Linux, Arch::X86) => cmd.args(["-m32", "-no-pie"]),
                (Os::Linux, Arch::X64) => cmd.args(["-no-pie"]),
                (Os::MacOs, _) => cmd.args(["-arch", "x86_64"]),
                (Os::Windows, _) => return Err("the cc linker is for Linux and macOS targets".to_string()),
            };
            match product {
                Product::Program => {}
                // (looked for where the program is, wherever that is)
                Product::ProgramWith(library) => {
                    names.push(absolute(library)?.into_os_string());
                    if target.os == Os::Linux {
                        cmd.arg("-Wl,-rpath,$ORIGIN");
                    }
                }
                Product::Library(exports) => {
                    let name = file_name(&exe);
                    // (only the functions for programs are seen from outside: the rest call each
                    // other directly)
                    let dir = unique_temp_dir("surf-exports")?;
                    let list = dir.join("exports.txt");
                    let text = if target.os == Os::MacOs {
                        exports.iter().map(|e| format!("_{e}\n")).collect()
                    } else {
                        format!("{{ global: {}; local: *; }};\n", exports.join("; "))
                    };
                    std::fs::write(&list, text).map_err(|e| format!("cannot write {}: {e}", list.display()))?;
                    if target.os == Os::MacOs {
                        cmd.arg("-dynamiclib").arg(format!("-Wl,-install_name,@executable_path/{name}"));
                        cmd.arg(format!("-Wl,-exported_symbols_list,{}", list.display()));
                    } else {
                        cmd.arg("-shared").arg(format!("-Wl,-soname,{name}")).arg("-nostartfiles");
                        cmd.arg(format!("-Wl,--version-script={}", list.display()));
                    }
                    temp_dir = Some(dir);
                }
            }
            // (nothing in a program for no one to read: the names of its functions and labels, half of the file, which a
            // profiler wants; an identifier of the build; and up to a page left empty between its parts, its code and what it
            // only reads being mapped together. What's only written as it starts is still made read-only then: RELRO)
            if target.os == Os::Linux {
                cmd.args(["-Wl,-z,noseparate-code", "-Wl,--build-id=none", "-Wl,--hash-style=gnu"]);
                if std::env::var_os("SURF_LINK_MAP").is_none() {
                    cmd.arg("-s");
                }
            }
            // -lm: C's math functions (sqrt, ...) are in their own library on Linux (and it's only loaded by a program that
            // calls one: 0.3 MB of the memory a small one holds)
            cmd.args(&names).arg("-o").arg(&exe);
            if target.os == Os::Linux {
                cmd.arg("-Wl,--as-needed");
            }
            cmd.arg("-lm");
        }
        Linker::Surf => unreachable!("done above"),
        Linker::Direct => return Err("nothing to link: with the direct linker FASM writes the executable itself".to_string()),
    }

    let result = cmd.output().map_err(|e| format!("cannot start {}: {e}", tools.linker.display()));
    if let Some(dir) = temp_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    let result = result?;
    if !result.status.success() || !exe.exists() {
        let mut message = format!("the {} linker failed:\n{}", linker.name(), tool_output(&result));
        if linker == Linker::Cc && target == Target::LINUX_X86 {
            message.push_str("\n(32-bit Linux programs need the 32-bit C library: e.g. `sudo apt install gcc-multilib`)");
        }
        return Err(message);
    }
    Ok(())
}

/// Microsoft's linkers' options for a console program that starts at `main`, or for a DLL with the
/// functions `exports`, which has nothing to do as it's loaded.
fn entry_options(cmd: &mut Command, exports: Option<&[String]>) {
    match exports {
        Some(exports) => {
            cmd.args(["/DLL", "/NOENTRY", "/NODEFAULTLIB"]).args(exports.iter().map(|e| format!("/EXPORT:{e}")));
        }
        None => {
            cmd.args(["/SUBSYSTEM:CONSOLE", "/ENTRY:main", "/NODEFAULTLIB"]);
        }
    }
}

/// What linking needs to know about a COFF object file.
struct CoffInfo {
    /// undecorated names of the functions it imports (`_printf` -> `printf` on x86)
    imports: Vec<String>,
    /// whether it carries the SafeSEH-compatible marker (`@feat.00` bit 0)
    safeseh: bool,
    /// undecorated names of the external symbols it defines
    defined: Vec<String>,
}

/// What linking needs to know about COFF objects linked together: what they import that none of
/// them defines (the program's object uses its runtime's functions, the runtime's its data).
fn read_coffs(objs: &[PathBuf]) -> Result<CoffInfo, String> {
    let threads = if objs.len() > 2 { crate::fast::threads(objs.len(), 1) } else { 1 };
    let read = crate::fast::abreast(threads, |i| objs.iter().skip(i).step_by(threads).map(|o| read_coff(o)).collect::<Vec<_>>());
    let mut read: Vec<_> = read.into_iter().map(Vec::into_iter).collect();
    let infos = (0..objs.len()).filter_map(|i| read[i % threads].next()).collect::<Result<Vec<CoffInfo>, String>>()?;
    let mut imports: Vec<String> = Vec::new();
    {
        let mut known: HashSet<&String> = infos.iter().flat_map(|i| &i.defined).collect();
        imports.extend(infos.iter().flat_map(|i| &i.imports).filter(|name| known.insert(name)).cloned());
    }
    let safeseh = infos.iter().all(|i| i.safeseh);
    Ok(CoffInfo { imports, safeseh, defined: infos.into_iter().flat_map(|i| i.defined).collect() })
}

/// Read the symbol table of an x86 or x64 COFF object.
fn read_coff(obj: &Path) -> Result<CoffInfo, String> {
    let data = std::fs::read(obj).map_err(|e| format!("cannot read {}: {e}", obj.display()))?;
    let u16_at = |at: usize| data.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let corrupt = || format!("{} is not a valid COFF object", obj.display());

    let decorated = match u16_at(0) {
        Some(0x14c) => true,   // x86: C symbols have a leading underscore
        Some(0x8664) => false, // x64
        _ => return Err(format!("{} is not an x86/x64 COFF object", obj.display())),
    };
    let symbols = u32_at(8).ok_or_else(corrupt)? as usize;
    let count = u32_at(12).ok_or_else(corrupt)? as usize;
    let strings = symbols + count * 18;

    let mut info = CoffInfo { imports: Vec::new(), safeseh: false, defined: Vec::new() };
    let mut imported: HashSet<String> = HashSet::default();
    let mut i = 0;
    while i < count {
        let at = symbols + i * 18;
        let entry = data.get(at..at + 18).ok_or_else(corrupt)?;
        let name = if entry[..4] == [0, 0, 0, 0] {
            let offset = strings + u32_at(at + 4).ok_or_else(corrupt)? as usize;
            let tail = data.get(offset..).ok_or_else(corrupt)?;
            String::from_utf8_lossy(&tail[..tail.iter().position(|&b| b == 0).unwrap_or(tail.len())]).into_owned()
        } else {
            String::from_utf8_lossy(&entry[..entry[..8].iter().position(|&b| b == 0).unwrap_or(8)]).into_owned()
        };
        let value = u32_at(at + 8).ok_or_else(corrupt)?;
        let section = i16::from_le_bytes([entry[12], entry[13]]);
        let storage_class = entry[16];

        if name == "@feat.00" && value & 1 != 0 {
            info.safeseh = true;
        }
        // (defined external: in a section, class IMAGE_SYM_CLASS_EXTERNAL)
        if section > 0 && storage_class == 2 {
            let plain = if decorated { name.strip_prefix('_').unwrap_or(&name).to_string() } else { name.clone() };
            info.defined.push(plain);
        }
        // undefined external: section 0, class IMAGE_SYM_CLASS_EXTERNAL, value 0
        if section == 0 && storage_class == 2 && value == 0 {
            let plain = if decorated { name.strip_prefix('_').unwrap_or(&name).to_string() } else { name.clone() };
            // (called through the table of addresses: see `dialect::called`)
            let plain = plain.strip_prefix("__imp_").map(str::to_string).unwrap_or(plain);
            if imported.insert(plain.clone()) {
                info.imports.push(plain);
            }
        }
        i += 1 + entry[17] as usize; // skip auxiliary records
    }
    Ok(info)
}

/// Make the labels in COFF object `obj`'s functions static symbols. MASM gives them a class of their own
/// (IMAGE_SYM_CLASS_LABEL), whose addresses in the data GoLink leaves as they are in the object, without a word:
/// a failed check's call wouldn't be found where the traps' table says.
fn static_labels(obj: &Path) -> Result<(), String> {
    const LABEL: u8 = 6;
    const STATIC: u8 = 3;
    let mut data = std::fs::read(obj).map_err(|e| format!("cannot read {}: {e}", obj.display()))?;
    let u32_at = |at: usize| data.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (symbols, count) = (u32_at(8), u32_at(12));
    let mut changed = false;
    let mut i = 0;
    while i < count
        && let Some(entry) = data.get_mut(symbols + i * 18..symbols + i * 18 + 18)
    {
        if entry[16] == LABEL {
            entry[16] = STATIC;
            changed = true;
        }
        i += 1 + entry[17] as usize;
    }
    if changed {
        std::fs::write(obj, data).map_err(|e| format!("cannot write {}: {e}", obj.display()))?;
    }
    Ok(())
}

/// Imported functions grouped by DLL: `[("msvcrt.dll", ["printf", "free"])]`.
fn dlls_for(imports: &[String]) -> Vec<(String, Vec<&String>)> {
    let mut dlls: Vec<(String, Vec<&String>)> = Vec::new();
    for f in imports {
        let dll = library_for(f).trim_end_matches(".lib").to_string() + ".dll";
        match dlls.iter_mut().find(|(d, _)| *d == dll) {
            Some((_, funcs)) => funcs.push(f),
            None => dlls.push((dll, vec![f])),
        }
    }
    dlls
}

/// Make one import library per DLL in `dir`; returns their paths.
fn own_import_libraries(imports: &[String], x64: bool, dir: &Path) -> Result<Vec<PathBuf>, String> {
    let made = dlls_for(imports).into_iter().map(|(dll, functions)| {
        let functions: Vec<&str> = functions.into_iter().map(String::as_str).collect();
        let lib = dir.join(dll.trim_end_matches(".dll").to_string() + ".lib");
        std::fs::write(&lib, crate::import_library::import_library(&dll, &functions, x64)).map_err(|e| format!("cannot write {}: {e}", lib.display()))?;
        Ok(lib)
    });
    made.collect()
}

/// Make one import library per DLL (via a .def file) in `dir`, for MASM32's linker, with its own `lib.exe`:
/// it's older than the libraries `own_import_libraries` makes. Returns their paths.
fn import_libraries(librarian: &Path, imports: &[String], dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut libs = Vec::new();
    for (dll, funcs) in dlls_for(imports) {
        let stem = dll.trim_end_matches(".dll");
        let def = dir.join(format!("{stem}.def"));
        let lib = dir.join(format!("{stem}.lib"));
        let mut text = format!("LIBRARY {dll}\nEXPORTS\n");
        for f in funcs {
            text.push_str(&format!("    {f}\n"));
        }
        std::fs::write(&def, text).map_err(|e| format!("cannot write {}: {e}", def.display()))?;
        // file names relative to `dir`: MASM32's old lib.exe fails on long paths
        let out = Command::new(librarian)
            .current_dir(dir)
            .arg("/nologo")
            .arg(format!("/def:{stem}.def"))
            .arg("/machine:x86")
            .arg(format!("/out:{stem}.lib"))
            .output()
            .map_err(|e| format!("cannot start {}: {e}", librarian.display()))?;
        if !out.status.success() {
            return Err(format!("making the import library for {dll} failed:\n{}", tool_output(&out)));
        }
        libs.push(lib);
    }
    Ok(libs)
}

/// Visual Studio's tools folder for `arch` (`...\VC\Tools\MSVC\<newest>\bin\Hostx64\x86` or
/// `...\x64`), or $SURF_MSVC.
pub fn msvc_bin_dir(arch: Arch) -> Option<PathBuf> {
    // (looked for once: the assembler and the linker are both there, and asking takes a while)
    static FOUND: std::sync::Mutex<Vec<(Arch, Option<PathBuf>)>> = std::sync::Mutex::new(Vec::new());
    let mut found = FOUND.lock().unwrap();
    if let Some((_, dir)) = found.iter().find(|(a, _)| *a == arch) {
        return dir.clone();
    }
    let dir = look_for_msvc(arch);
    found.push((arch, dir.clone()));
    dir
}

fn look_for_msvc(arch: Arch) -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("SURF_MSVC") {
        return Some(PathBuf::from(dir));
    }
    if !cfg!(windows) {
        return None;
    }
    // (`vswhere` takes longer to say it than a small program to compile)
    if let Some(dir) = installed_msvc().and_then(|install| msvc_tools(&install, arch)) {
        return Some(dir);
    }
    let vswhere = PathBuf::from(r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe");
    let out = Command::new(vswhere)
        .args(["-latest", "-products", "*", "-requires", CPP_TOOLS, "-property", "installationPath"])
        .output()
        .ok()?;
    let install = String::from_utf8_lossy(&out.stdout).lines().next()?.trim().to_string();
    if install.is_empty() {
        return None;
    }
    msvc_tools(Path::new(&install), arch)
}

/// The part of Visual Studio with its C++ tools.
const CPP_TOOLS: &str = "Microsoft.VisualStudio.Component.VC.Tools.x86.x64";

/// The newest Visual Studio with C++ tools, from what its installer keeps of each, as `vswhere` finds it. None
/// if that can't be read or isn't as expected, or if one isn't a release (`vswhere` knows which count).
fn installed_msvc() -> Option<PathBuf> {
    let kept = PathBuf::from(std::env::var_os("ProgramData")?).join(r"Microsoft\VisualStudio\Packages\_Instances");
    let mut newest: Option<(Vec<u32>, PathBuf)> = None;
    for instance in std::fs::read_dir(kept).ok()? {
        let state = std::fs::read_to_string(instance.ok()?.path().join("state.json")).ok()?;
        let (version, path) = vs_instance(&state)?;
        if state.contains(&format!("\"{CPP_TOOLS}\"")) && newest.as_ref().is_none_or(|(v, _)| version > *v) {
            newest = Some((version, path));
        }
    }
    newest.map(|(_, path)| path)
}

/// The version and folder of the Visual Studio whose installer's `state.json` is `state`, if it's a release.
fn vs_instance(state: &str) -> Option<(Vec<u32>, PathBuf)> {
    let value = |name: &str| {
        let start = state.find(&format!("\"{name}\":\""))? + name.len() + 4;
        let text = &state[start..start + state[start..].find('"')?];
        // (a folder's `\\`; anything else written with a `\` isn't looked into)
        let plain = text.replace("\\\\", "/");
        (!plain.contains('\\')).then(|| plain.replace('/', "\\"))
    };
    let version: Vec<u32> = value("installationVersion")?.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    value("channelId")?.ends_with(".Release").then_some((version, PathBuf::from(value("installationPath")?)))
}

/// The folder of the newest C++ tools for `arch` in the Visual Studio in `install`.
fn msvc_tools(install: &Path, arch: Arch) -> Option<PathBuf> {
    let msvc = install.join(r"VC\Tools\MSVC");
    let newest = std::fs::read_dir(&msvc)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .max_by_key(|v| v.split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>())?;
    let target_dir = if arch == Arch::X64 { "x64" } else { "x86" };
    ["Hostx64", "Hostx86"]
        .iter()
        .map(|host| msvc.join(&newest).join("bin").join(host).join(target_dir))
        .find(|dir| dir.join("link.exe").exists())
}

/// A program on PATH.
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(exe(name)))
        .find(|p| p.is_file())
}

/// `name` with the host's executable suffix.
fn exe(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn find_tool(env_var: &str, candidates: &[PathBuf], what: &str, hint: &str) -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var(env_var) {
        let path = PathBuf::from(path);
        return if path.exists() { Ok(path) } else { Err(format!("{env_var} points to {}, which doesn't exist", path.display())) };
    }
    candidates.iter().find(|p| p.is_file()).cloned().ok_or_else(|| {
        let looked: Vec<String> = candidates.iter().map(|p| p.display().to_string()).collect();
        format!("{what} was not found (looked in: {}); {hint}, or set {env_var}", looked.join(", "))
    })
}

fn setup_hint(backend: Backend) -> String {
    match backend {
        Backend::MASM32 => "MASM is Windows-only: install it with `surf --setup masm` or Visual Studio's C++ tools".to_string(),
        _ => format!("install it with `surf --setup {}`", backend.name()),
    }
}

/// A new, empty folder in the system temp dir, never shared with another build: threads of one
/// process can read the same clock tick, so a counter tells them apart, and `create_dir` (not
/// `create_dir_all`) fails instead of reusing a folder that already exists.
fn unique_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    unique_dir_in(&std::env::temp_dir(), prefix)
}

/// A new, empty folder in folder `parent`: see `unique_temp_dir`.
pub fn unique_dir_in(parent: &Path, prefix: &str) -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    loop {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = parent.join(format!("{prefix}-{}-{nanos}-{n}", std::process::id()));
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("cannot create {}: {e}", dir.display())),
        }
    }
}

fn absolute(path: &Path) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|e| format!("bad path {}: {e}", path.display()))
}

fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The tool's stdout and stderr, cut to the first few lines.
fn tool_output(out: &Output) -> String {
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut s = lines.iter().take(MAX_LINES).copied().collect::<Vec<_>>().join("\n");
    if lines.len() > MAX_LINES {
        s.push_str(&format!("\n... ({} more lines)", lines.len() - MAX_LINES));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A big program is cut only after functions that end: one that goes on into the next stays before it.
    #[test]
    fn parts_end_where_functions_do() {
        let mut own = String::from("option casemap:none\n\n");
        own.push_str(crate::backend::dialect::MASM_CODE[0]);
        for i in 0..39_999 {
            // (two of three go on into the next, not the last)
            let end = if i % 3 == 2 { "    ret\n" } else { "" };
            own.push_str(&format!("sf_f{i} proc\n    mov eax, {i}\n    add eax, ecx\n{end}sf_f{i} endp\n\n"));
        }
        own.push_str("surf_text ends\nend\n");
        let parts = code_parts(Backend::MASM32, Target::WINDOWS_X64, &own);
        assert!(parts.len() > 4, "{}", parts.len());
        for part in &parts {
            assert_eq!(part.lines().rev().find(|line| line.starts_with("    ")), Some("    ret"));
        }
        assert_eq!(parts.iter().map(|p| p.matches(" proc\n").count()).sum::<usize>(), 39_999);
    }

    #[test]
    fn visual_studio_from_its_installers_state() {
        let state = |channel: &str, path: &str| format!(r#"{{"installedChannelId":"x","installationPath":"{path}","installationVersion":"17.14.36908.2","channelId":"{channel}"}}"#);
        let found = vs_instance(&state("VisualStudio.17.Release", r"C:\\Program Files\\VS"));
        assert_eq!(found, Some((vec![17, 14, 36908, 2], PathBuf::from(r"C:\Program Files\VS"))));
        // (`vswhere` is asked about others)
        assert_eq!(vs_instance(&state("VisualStudio.17.Preview", r"C:\\VS")), None);
        assert_eq!(vs_instance(&state("VisualStudio.17.Release", r"C:\\V\u00e9")), None);
        assert_eq!(vs_instance("{}"), None);
    }
}
