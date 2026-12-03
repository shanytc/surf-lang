//! Turning generated assembly into an executable: finding the assemblers and linkers, and
//! running them. Shared by the CLI (`main.rs`) and the test suite, so both build the same way.
//!
//! Assemblers (one per backend) and where they are looked for, in order:
//!   masm   $SULFUR_ML, <MASM32>\bin\ml.exe, Visual Studio's x86 ml.exe
//!   nasm   $SULFUR_NASM, <tools>\nasm\nasm.exe, %LOCALAPPDATA%\bin\NASM\nasm.exe (winget),
//!          C:\Program Files\NASM\nasm.exe
//!   fasm   $SULFUR_FASM, <tools>\fasm\FASM.EXE, C:\fasm\FASM.EXE
//!
//! Linkers:
//!   masm    MASM32's link.exe + its import libraries     <MASM32> = $SULFUR_MASM32 or C:\masm32
//!   msvc    Visual Studio's x86 link.exe + lib.exe       $SULFUR_MSVC (bin dir) or found via vswhere
//!   lld     LLVM's lld-link.exe + llvm-lib.exe           $SULFUR_LLVM (bin dir) or C:\Program Files\LLVM\bin
//!   golink  GoLink.exe (links against DLLs directly)     $SULFUR_GOLINK, <tools>\golink\GoLink.exe
//!   direct  no linker: FASM writes the executable itself
//!
//! <tools> is where `--setup` installs: $SULFUR_TOOLS_DIR or %LOCALAPPDATA%\sulfur\tools.

use crate::backend::{library_for, Backend, Format};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Lines of tool output kept in error messages.
const MAX_LINES: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linker {
    /// MASM32's link.exe (Microsoft LINK 5.12) with MASM32's import libraries
    Masm,
    /// Visual Studio's link.exe, with import libraries made by its lib.exe
    Msvc,
    /// LLVM's lld-link, with import libraries made by llvm-lib
    Lld,
    /// GoLink, which links against the DLLs directly (no import libraries)
    GoLink,
    /// No linker: the assembler writes the executable (FASM only)
    Direct,
}

impl Linker {
    pub const ALL: [Linker; 5] = [Linker::Masm, Linker::Msvc, Linker::Lld, Linker::GoLink, Linker::Direct];

    /// Name as accepted by `--linker`.
    pub fn name(self) -> &'static str {
        match self {
            Linker::Masm => "masm",
            Linker::Msvc => "msvc",
            Linker::Lld => "lld",
            Linker::GoLink => "golink",
            Linker::Direct => "direct",
        }
    }

    /// Whether `backend` can be linked this way (`direct` needs FASM).
    pub fn supports(self, backend: Backend) -> bool {
        match self {
            Linker::Direct => backend.supports(Format::Executable),
            _ => backend.supports(Format::Object),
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
            .ok_or_else(|| format!("unknown linker `{name}` (expected masm, msvc, lld, golink or direct)"))
    }
}

/// The linker a backend uses unless told otherwise: each backend's own toolchain.
/// - masm: MASM32's link.exe (the MASM32 package)
/// - fasm: direct (FASM writes the .exe itself)
/// - nasm: NASM ships no linker; its docs target Microsoft's LINK, so the first installed of
///   MASM32's link.exe, Visual Studio's link.exe, GoLink, LLVM's lld-link (MASM32 if none is)
pub fn default_linker(backend: Backend) -> Linker {
    match backend {
        Backend::FASM => Linker::Direct,
        Backend::NASM => [Linker::Masm, Linker::Msvc, Linker::GoLink, Linker::Lld]
            .into_iter()
            .find(|l| find_linker(*l).is_ok())
            .unwrap_or(Linker::Masm),
        _ => Linker::Masm,
    }
}

/// Where `--setup` installs tools: $SULFUR_TOOLS_DIR or %LOCALAPPDATA%\sulfur\tools.
pub fn tools_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("SULFUR_TOOLS_DIR") {
        return PathBuf::from(dir);
    }
    let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".to_string());
    Path::new(&local).join("sulfur").join("tools")
}

/// The MASM32 SDK directory: $SULFUR_MASM32 or C:\masm32.
pub fn masm32_dir() -> PathBuf {
    PathBuf::from(std::env::var("SULFUR_MASM32").unwrap_or_else(|_| r"C:\masm32".to_string()))
}

/// The assembler for `backend` (see the module docs for the search order).
pub fn find_assembler(backend: Backend) -> Result<PathBuf, String> {
    let (env_var, mut candidates) = match backend {
        Backend::MASM32 => ("SULFUR_ML", vec![masm32_dir().join("bin").join("ml.exe")]),
        Backend::NASM => {
            let mut c = vec![tools_dir().join("nasm").join("nasm.exe")];
            if let Ok(local) = std::env::var("LOCALAPPDATA") {
                c.push(Path::new(&local).join(r"bin\NASM\nasm.exe")); // winget per-user install
            }
            c.push(PathBuf::from(r"C:\Program Files\NASM\nasm.exe"));
            ("SULFUR_NASM", c)
        }
        Backend::FASM => ("SULFUR_FASM", vec![tools_dir().join("fasm").join("FASM.EXE"), PathBuf::from(r"C:\fasm\FASM.EXE")]),
        Backend::JavaScript => return Err("the JavaScript backend has no assembler".to_string()),
    };
    if backend == Backend::MASM32 {
        if let Some(dir) = msvc_bin_dir() {
            candidates.push(dir.join("ml.exe")); // Visual Studio's MASM
        }
    }
    find_tool(env_var, &candidates, &format!("the {} assembler", backend.name()), setup_hint_for_backend(backend))
}

/// Kept for callers of the earlier API.
pub fn assembler(backend: Backend) -> Result<PathBuf, String> {
    find_assembler(backend)
}

/// The executables a linker needs.
#[derive(Debug, Clone)]
pub struct LinkerTools {
    /// the linker itself
    pub linker: PathBuf,
    /// lib.exe / llvm-lib.exe, to make import libraries (msvc, lld)
    pub librarian: Option<PathBuf>,
    /// directory of ready-made import libraries (masm: MASM32's lib directory)
    pub lib_dir: Option<PathBuf>,
}

impl LinkerTools {
    /// Use the linker at `path`; its librarian / libraries are looked for next to it.
    pub fn at(linker: Linker, path: PathBuf) -> LinkerTools {
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
        match linker {
            Linker::Masm => LinkerTools { lib_dir: dir.parent().map(|d| d.join("lib")), linker: path, librarian: None },
            Linker::Msvc => LinkerTools { librarian: Some(dir.join("lib.exe")), linker: path, lib_dir: None },
            Linker::Lld => LinkerTools { librarian: Some(dir.join("llvm-lib.exe")), linker: path, lib_dir: None },
            Linker::GoLink | Linker::Direct => LinkerTools { linker: path, librarian: None, lib_dir: None },
        }
    }
}

/// Find an installed linker (see the module docs for the search order).
pub fn find_linker(linker: Linker) -> Result<LinkerTools, String> {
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
            .map_err(|e| format!("{e}: the masm linker needs the MASM32 SDK in {} (sulfur-lang --setup masm, or set SULFUR_MASM32)", masm32_dir().display())),
        Linker::Msvc => match msvc_bin_dir() {
            Some(dir) => found(dir.join("link.exe")),
            None => Err("Visual Studio's C++ x86 tools not found: install Visual Studio (or its Build Tools) with the C++ workload, or set SULFUR_MSVC to the folder holding the x86 link.exe".to_string()),
        },
        Linker::Lld => {
            let dir = std::env::var("SULFUR_LLVM").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(r"C:\Program Files\LLVM\bin"));
            found(dir.join("lld-link.exe"))
                .map_err(|e| format!("{e}: install LLVM (sulfur-lang --setup llvm) or set SULFUR_LLVM to its bin folder"))
        }
        Linker::GoLink => {
            let candidates = vec![tools_dir().join(r"golink\GoLink.exe"), PathBuf::from(r"C:\GoLink\GoLink.exe")];
            find_tool("SULFUR_GOLINK", &candidates, "GoLink", "sulfur-lang --setup golink").map(|p| LinkerTools::at(linker, p))
        }
        Linker::Direct => Err("the direct linker has no tools: FASM writes the executable itself".to_string()),
    }
}

/// Assemble `asm` with `backend`'s assembler (`tool`) into `out`: an object file, or for
/// FASM in `Format::Executable` the finished program.
pub fn assemble(backend: Backend, tool: &Path, asm: &Path, out: &Path) -> Result<(), String> {
    let (asm, out) = (absolute(asm)?, absolute(out)?);
    // run in the source's directory with a bare file name: no quoting issues for the input
    let mut cmd = Command::new(tool);
    cmd.current_dir(parent_dir(&asm));
    let asm_name = file_name(&asm);
    match backend {
        Backend::MASM32 => cmd.args(["/nologo", "/c", "/coff"]).arg(format!("/Fo{}", out.display())).arg(asm_name),
        Backend::NASM => cmd.args(["-f", "win32", "-o"]).arg(&out).arg(asm_name),
        Backend::FASM => cmd.arg(asm_name).arg(&out),
        Backend::JavaScript => return Err("the JavaScript backend has no assembler".to_string()),
    };
    let result = cmd.output().map_err(|e| format!("cannot start {}: {e}", tool.display()))?;
    if !result.status.success() || !out.exists() {
        return Err(format!("the {} assembler failed:\n{}", backend.name(), tool_output(&result)));
    }
    Ok(())
}

/// Link the COFF object `obj` into the console executable `exe`.
pub fn link(linker: Linker, tools: &LinkerTools, obj: &Path, libs: &[String], exe: &Path) -> Result<(), String> {
    let (obj, exe) = (absolute(obj)?, absolute(exe)?);
    let info = read_coff(&obj)?;

    let mut cmd = Command::new(&tools.linker);
    cmd.current_dir(parent_dir(&obj));
    let mut temp_dir = None;
    match linker {
        Linker::Masm => {
            let lib_dir = tools.lib_dir.clone().unwrap_or_else(|| masm32_dir().join("lib"));
            cmd.arg("/nologo").arg(file_name(&obj));
            cmd.args(libs.iter().map(|lib| lib_dir.join(lib)));
            cmd.args(["/SUBSYSTEM:CONSOLE", "/ENTRY:main", "/NODEFAULTLIB"]);
            cmd.arg(format!("/OUT:{}", exe.display()));
        }
        Linker::Msvc | Linker::Lld => {
            let librarian = tools.librarian.as_ref().ok_or("no librarian to make import libraries")?;
            let dir = unique_temp_dir("sulfur-implib")?;
            let implibs = import_libraries(librarian, &info.imports, &dir)?;
            temp_dir = Some(dir);
            cmd.arg("/nologo").arg(file_name(&obj)).args(&implibs);
            cmd.args(["/SUBSYSTEM:CONSOLE", "/ENTRY:main", "/NODEFAULTLIB", "/MACHINE:X86"]);
            if !info.safeseh {
                // objects without @feat.00 (MASM 6.14's) can't take part in SafeSEH
                cmd.arg("/SAFESEH:NO");
            }
            cmd.arg(format!("/OUT:{}", exe.display()));
        }
        Linker::GoLink => {
            cmd.args(["/console", "/mix", "/entry", "_main", "/fo"]).arg(&exe).arg(file_name(&obj));
            cmd.args(dlls_for(&info.imports).into_iter().map(|(dll, _)| dll));
        }
        Linker::Direct => return Err("nothing to link: with the direct linker FASM writes the executable itself".to_string()),
    }

    let result = cmd.output().map_err(|e| format!("cannot start {}: {e}", tools.linker.display()));
    if let Some(dir) = temp_dir {
        let _ = std::fs::remove_dir_all(dir);
    }
    let result = result?;
    if !result.status.success() || !exe.exists() {
        return Err(format!("the {} linker failed:\n{}", linker.name(), tool_output(&result)));
    }
    Ok(())
}

/// What linking needs to know about an object file.
struct CoffInfo {
    /// undecorated names of the functions it imports (`_printf` -> `printf`)
    imports: Vec<String>,
    /// whether it carries the SafeSEH-compatible marker (`@feat.00` bit 0)
    safeseh: bool,
}

/// Read the symbol table of a 32-bit x86 COFF object.
fn read_coff(obj: &Path) -> Result<CoffInfo, String> {
    let data = std::fs::read(obj).map_err(|e| format!("cannot read {}: {e}", obj.display()))?;
    let u16_at = |at: usize| data.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let corrupt = || format!("{} is not a valid COFF object", obj.display());

    if u16_at(0) != Some(0x14c) {
        return Err(format!("{} is not a 32-bit x86 COFF object", obj.display()));
    }
    let symbols = u32_at(8).ok_or_else(corrupt)? as usize;
    let count = u32_at(12).ok_or_else(corrupt)? as usize;
    let strings = symbols + count * 18;

    let mut info = CoffInfo { imports: Vec::new(), safeseh: false };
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
        // undefined external: section 0, class IMAGE_SYM_CLASS_EXTERNAL, value 0
        if section == 0 && storage_class == 2 && value == 0 {
            let plain = name.strip_prefix('_').unwrap_or(&name).to_string();
            if !info.imports.contains(&plain) {
                info.imports.push(plain);
            }
        }
        i += 1 + entry[17] as usize; // skip auxiliary records
    }
    Ok(info)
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

/// Make one import library per DLL (via a .def file) in `dir`; returns their paths.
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
        let out = Command::new(librarian)
            .arg("/nologo")
            .arg(format!("/def:{}", def.display()))
            .arg("/machine:x86")
            .arg(format!("/out:{}", lib.display()))
            .output()
            .map_err(|e| format!("cannot start {}: {e}", librarian.display()))?;
        if !out.status.success() {
            return Err(format!("making the import library for {dll} failed:\n{}", tool_output(&out)));
        }
        libs.push(lib);
    }
    Ok(libs)
}

/// Visual Studio's x86-targeting tools folder (`...\VC\Tools\MSVC\<newest>\bin\Hostx64\x86`),
/// or $SULFUR_MSVC.
pub fn msvc_bin_dir() -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("SULFUR_MSVC") {
        return Some(PathBuf::from(dir));
    }
    let vswhere = PathBuf::from(r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe");
    let out = Command::new(vswhere)
        .args(["-latest", "-products", "*", "-requires", "Microsoft.VisualStudio.Component.VC.Tools.x86.x64", "-property", "installationPath"])
        .output()
        .ok()?;
    let install = String::from_utf8_lossy(&out.stdout).lines().next()?.trim().to_string();
    if install.is_empty() {
        return None;
    }
    let msvc = Path::new(&install).join(r"VC\Tools\MSVC");
    let newest = std::fs::read_dir(&msvc)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .max_by_key(|v| v.split('.').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>())?;
    ["Hostx64", "Hostx86"]
        .iter()
        .map(|host| msvc.join(&newest).join("bin").join(host).join("x86"))
        .find(|dir| dir.join("link.exe").exists())
}

fn find_tool(env_var: &str, candidates: &[PathBuf], what: &str, hint: &str) -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var(env_var) {
        let path = PathBuf::from(path);
        return if path.exists() { Ok(path) } else { Err(format!("{env_var} points to {}, which doesn't exist", path.display())) };
    }
    candidates.iter().find(|p| p.exists()).cloned().ok_or_else(|| {
        let looked: Vec<String> = candidates.iter().map(|p| p.display().to_string()).collect();
        format!("{what} was not found (looked in: {}); install it with `{hint}` or set {env_var}", looked.join(", "))
    })
}

fn setup_hint_for_backend(backend: Backend) -> &'static str {
    match backend {
        Backend::MASM32 => "sulfur-lang --setup masm",
        Backend::NASM => "sulfur-lang --setup nasm",
        Backend::FASM => "sulfur-lang --setup fasm",
        Backend::JavaScript => "",
    }
}

fn unique_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    Ok(dir)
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
