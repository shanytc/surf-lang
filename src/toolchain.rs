//! Turning generated assembly into an executable: finding each backend's assembler and the
//! MASM32 linker, and running them. Shared by the CLI (`main.rs`) and the test suite, so both
//! build every backend the same way.
//!
//! Tool locations (each can be overridden with an environment variable):
//!   MASM   C:\masm32\bin\ml.exe                                        SULFUR_ML
//!   NASM   %LOCALAPPDATA%\bin\NASM\nasm.exe or C:\Program Files\NASM   SULFUR_NASM
//!   FASM   C:\fasm\FASM.EXE                                            SULFUR_FASM
//! Every backend links with C:\masm32\bin\link.exe against the libraries in C:\masm32\lib.

use crate::backend::Backend;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The MASM32 SDK: ml.exe, link.exe and the import libraries every backend links against.
pub const MASM32_DIR: &str = r"C:\masm32";

/// Lines of tool output kept in error messages.
const MAX_LINES: usize = 15;

/// The assembler for `backend`: its environment override if set, otherwise the first default
/// install location that exists.
pub fn assembler(backend: Backend) -> Result<PathBuf, String> {
    let (env_var, locations, what) = match backend {
        Backend::MASM32 => ("SULFUR_ML", vec![format!(r"{MASM32_DIR}\bin\ml.exe")], "MASM32 ml.exe"),
        Backend::NASM => ("SULFUR_NASM", nasm_locations(), "NASM"),
        Backend::FASM => ("SULFUR_FASM", vec![r"C:\fasm\FASM.EXE".to_string()], "FASM"),
        Backend::JavaScript => return Err("the JavaScript backend has no assembler".to_string()),
    };
    if let Ok(path) = std::env::var(env_var) {
        return Ok(PathBuf::from(path));
    }
    locations
        .iter()
        .map(PathBuf::from)
        .find(|p| p.exists())
        .ok_or_else(|| format!("{what} not found in {locations:?}: install it there or set {env_var}"))
}

fn nasm_locations() -> Vec<String> {
    let mut locations = Vec::new();
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        locations.push(format!(r"{local}\bin\NASM\nasm.exe")); // winget per-user install
    }
    locations.push(r"C:\Program Files\NASM\nasm.exe".to_string());
    locations
}

/// Assemble `asm` (e.g. `dir\prog.asm`) with `backend`'s assembler into a COFF object next to
/// it; returns the object's path.
pub fn assemble(backend: Backend, asm: &Path) -> Result<PathBuf, String> {
    let tool = assembler(backend)?;
    let obj = asm.with_extension("obj");
    let (asm_name, obj_name) = (file_name(asm), file_name(&obj));

    // run inside the file's directory with bare file names: no path quoting issues
    let mut cmd = Command::new(&tool);
    cmd.current_dir(parent_dir(asm));
    match backend {
        Backend::MASM32 => cmd.args(["/nologo", "/c", "/coff"]).arg(format!("/Fo{obj_name}")).arg(&asm_name),
        Backend::NASM => cmd.args(["-f", "win32", "-o"]).arg(&obj_name).arg(&asm_name),
        Backend::FASM => cmd.arg(&asm_name).arg(&obj_name),
        Backend::JavaScript => unreachable!("assembler() rejects JavaScript"),
    };

    let out = cmd.output().map_err(|e| format!("cannot start {}: {e}", tool.display()))?;
    if !out.status.success() {
        return Err(format!("{} assembler failed:\n{}", backend.name(), tool_output(&out)));
    }
    Ok(obj)
}

/// Link a COFF object into a console executable against the MASM32 import libraries.
pub fn link(obj: &Path, libs: &[String], exe: &Path) -> Result<(), String> {
    let linker = PathBuf::from(format!(r"{MASM32_DIR}\bin\link.exe"));
    if !linker.exists() {
        return Err(format!("{} not found: install the MASM32 SDK in {MASM32_DIR}", linker.display()));
    }

    let out = Command::new(&linker)
        .current_dir(parent_dir(obj))
        .arg("/nologo")
        .arg(file_name(obj))
        .args(libs.iter().map(|lib| format!(r"{MASM32_DIR}\lib\{lib}")))
        .args(["/SUBSYSTEM:CONSOLE", "/ENTRY:main", "/NODEFAULTLIB"])
        .arg(format!("/OUT:{}", exe.display()))
        .output()
        .map_err(|e| format!("cannot start {}: {e}", linker.display()))?;
    if !out.status.success() {
        return Err(format!("linker failed:\n{}", tool_output(&out)));
    }
    Ok(())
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
    let lines: Vec<&str> = text.lines().collect();
    let mut s = lines.iter().take(MAX_LINES).copied().collect::<Vec<_>>().join("\n");
    if lines.len() > MAX_LINES {
        s.push_str(&format!("\n... ({} more lines)", lines.len() - MAX_LINES));
    }
    s
}
