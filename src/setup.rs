//! `sulfur-lang --setup [target]`: download and install the tools the backends need.
//!
//! Targets:
//!   all (default)  every backend this OS supports: masm, nasm, fasm on Windows; nasm, fasm on
//!                  Linux; nasm on macOS
//!   masm           the MASM32 SDK (Windows; runs its installer)
//!   nasm           NASM (Windows: plus GoLink if no linker is installed; Linux: prints the
//!                  package-manager command; macOS: `brew install nasm`)
//!   fasm           FASM (Windows and Linux)
//!   golink         GoLink, a standalone linker (Windows)
//!   llvm           LLVM (lld-link), via winget (Windows)
//!
//! Every download comes from the project's official site and must match a pinned SHA-256
//! before anything is extracted or run; a mismatch aborts the install. Archives are unpacked
//! into the tools folder (`toolchain::tools_dir()`); MASM32's own installer puts it in
//! C:\masm32. Downloads use curl and tar (built into Windows 10+, standard elsewhere).

use crate::backend::{Backend, Target};
use crate::sha256;
use crate::toolchain::{self, Linker};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Package {
    Masm32,
    Nasm,
    Fasm,
    GoLink,
    Llvm,
}

/// A pinned download.
struct Download {
    url: &'static str,
    sha256: &'static str,
    /// the program that must exist after unpacking, and the folder name under the tools dir
    program: &'static str,
    folder: &'static str,
}

const NASM_WINDOWS: Download = Download {
    url: "https://www.nasm.us/pub/nasm/releasebuilds/3.02/win64/nasm-3.02-win64.zip",
    sha256: "161d0bfaff53c2f9e9f3e69fd0672323ebabafd1268976a5cec11be92a19aee7",
    program: "nasm.exe",
    folder: "nasm",
};

const FASM_WINDOWS: Download = Download {
    url: "https://flatassembler.net/fasmw17332.zip",
    sha256: "57cbffd990908b7526de48fb642937887bf9298f463c2f4039c8c19534406baa",
    program: "FASM.EXE",
    folder: "fasm",
};

const FASM_LINUX: Download = Download {
    url: "https://flatassembler.net/fasm-1.73.32.tgz",
    sha256: "5955cbe143565daf5eecadcc492d025cade573382883d5785d4a180a1befca6f",
    program: "fasm",
    folder: "fasm",
};

const GOLINK: Download = Download {
    url: "https://www.godevtool.com/Golink.zip",
    sha256: "f0f682c5fc55217f5b93922475910840f5dcd8467f7891df12d7856554c3d160",
    program: "GoLink.exe",
    folder: "golink",
};

/// masm32.com's HTTPS certificate has expired, so this is plain HTTP; the pinned SHA-256 is
/// what guarantees the file is the expected one.
const MASM32: Download = Download {
    url: "http://www.masm32.com/download/masm32v11r.zip",
    sha256: "362a88632cd646d46d580d3da8342e0b95bc666a8f54764e5c4153b6d8c7fdeb",
    program: "install.exe",
    folder: "masm32-installer",
};

impl Package {
    pub fn name(self) -> &'static str {
        match self {
            Package::Masm32 => "masm",
            Package::Nasm => "nasm",
            Package::Fasm => "fasm",
            Package::GoLink => "golink",
            Package::Llvm => "llvm",
        }
    }

    /// Where it is installed, if it is.
    fn installed(self) -> Option<PathBuf> {
        let host = Target::host();
        match self {
            Package::Masm32 => toolchain::find_linker(Linker::Masm, Target::WINDOWS_X86)
                .ok()
                .filter(|_| toolchain::masm32_dir().join(r"bin\ml.exe").exists())
                .map(|_| toolchain::masm32_dir()),
            Package::Nasm => toolchain::find_assembler(Backend::NASM, host).ok(),
            Package::Fasm => toolchain::find_assembler(Backend::FASM, host).ok(),
            Package::GoLink => toolchain::find_linker(Linker::GoLink, Target::WINDOWS_X86).ok().map(|t| t.linker),
            Package::Llvm => toolchain::find_linker(Linker::Lld, Target::WINDOWS_X86).ok().map(|t| t.linker),
        }
    }
}

/// The packages a `--setup` target installs on this OS, in order.
pub fn packages(target: &str) -> Result<Vec<Package>, String> {
    Ok(match target.to_ascii_lowercase().as_str() {
        "all" if cfg!(windows) => vec![Package::Masm32, Package::Nasm, Package::Fasm],
        "all" if cfg!(target_os = "macos") => vec![Package::Nasm],
        "all" => vec![Package::Nasm, Package::Fasm],
        "masm" | "masm32" => vec![Package::Masm32],
        "nasm" => vec![Package::Nasm],
        "fasm" => vec![Package::Fasm],
        "golink" => vec![Package::GoLink],
        "llvm" | "lld" => vec![Package::Llvm],
        _ => return Err(format!("unknown setup target `{target}` (expected all, masm, nasm, fasm, golink or llvm)")),
    })
}

/// Install everything `target` names; `force` reinstalls packages that are already present.
pub fn setup(target: &str, force: bool) -> Result<(), String> {
    for package in packages(target)? {
        install(package, force)?;
        // on Windows NASM has no linker of its own: make sure it can link
        if cfg!(windows) && package == Package::Nasm && !nasm_can_link() {
            println!("nasm: no linker for NASM is installed (MASM32, Visual Studio, GoLink or LLVM); installing GoLink");
            install(Package::GoLink, force)?;
        }
    }
    if cfg!(target_os = "linux") && target.eq_ignore_ascii_case("all") {
        print_linux_extras();
    }
    Ok(())
}

fn nasm_can_link() -> bool {
    [Linker::Masm, Linker::Msvc, Linker::GoLink, Linker::Lld]
        .into_iter()
        .any(|l| toolchain::find_linker(l, Target::WINDOWS_X86).is_ok())
}

fn install(package: Package, force: bool) -> Result<(), String> {
    let name = package.name();
    if !force {
        if let Some(path) = package.installed() {
            println!("{name}: already installed at {}", path.display());
            return Ok(());
        }
    }
    let windows_only = || Err(format!("{name}: only available on Windows"));
    match package {
        Package::Nasm if cfg!(windows) => unpack(name, &NASM_WINDOWS),
        Package::Nasm => install_nasm_with_package_manager(),
        Package::Fasm if cfg!(windows) => unpack(name, &FASM_WINDOWS),
        Package::Fasm if cfg!(target_os = "linux") => unpack(name, &FASM_LINUX),
        Package::Fasm => Err("fasm: FASM can't produce macOS (Mach-O) programs, so it isn't available on macOS; use nasm".to_string()),
        Package::GoLink if cfg!(windows) => unpack(name, &GOLINK),
        Package::Masm32 if cfg!(windows) => install_masm32(),
        Package::Llvm if cfg!(windows) => install_llvm(),
        Package::GoLink | Package::Masm32 | Package::Llvm => windows_only(),
    }?;
    match package.installed() {
        Some(path) => {
            println!("{name}: installed at {}", path.display());
            Ok(())
        }
        None => Err(format!("{name}: the install finished but the tools still weren't found")),
    }
}

/// Download, verify and unpack an archive into `<tools>/<folder>`.
fn unpack(name: &str, download: &Download) -> Result<(), String> {
    let tools = toolchain::tools_dir();
    let staging = tools.join(format!(".staging-{}", download.folder));
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("cannot create {}: {e}", staging.display()))?;

    let result = (|| {
        let archive = staging.join("download");
        fetch(name, download, &archive)?;
        let unpacked = staging.join("files");
        extract(&archive, &unpacked)?;

        // the program may sit in a subfolder (nasm-3.02/nasm.exe): install that folder
        let folder = find_file(&unpacked, download.program, 2)
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .ok_or_else(|| format!("{name}: {} not found in the download", download.program))?;
        let target = tools.join(download.folder);
        let _ = std::fs::remove_dir_all(&target);
        std::fs::rename(&folder, &target).map_err(|e| format!("cannot move {} to {}: {e}", folder.display(), target.display()))
    })();

    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// Linux: NASM comes from the distribution (installing needs root). macOS: Homebrew.
fn install_nasm_with_package_manager() -> Result<(), String> {
    if cfg!(target_os = "macos") {
        if toolchain::which("brew").is_some() {
            println!("nasm: installing with Homebrew (brew install nasm)");
            let status = Command::new("brew").args(["install", "nasm"]).status().map_err(|e| format!("cannot start brew: {e}"))?;
            return if status.success() { Ok(()) } else { Err("brew could not install nasm".to_string()) };
        }
        return Err("nasm: install Homebrew (https://brew.sh) and run `brew install nasm`, or download NASM from https://www.nasm.us".to_string());
    }
    Err(format!("nasm: install it with your package manager (it needs root), then run --setup again:\n  {}", linux_install_command("nasm")))
}

fn print_linux_extras() {
    println!("linux-x86: 32-bit programs also need the 32-bit C library; if it's missing:\n  {}", linux_install_command("gcc-multilib"));
}

/// `sudo <package manager> install <package>` for the package manager on this system.
fn linux_install_command(package: &str) -> String {
    let package = if package == "gcc-multilib" {
        // the name differs between distributions
        if toolchain::which("dnf").is_some() || toolchain::which("yum").is_some() {
            "glibc-devel.i686 libgcc.i686"
        } else if toolchain::which("pacman").is_some() {
            "lib32-gcc-libs lib32-glibc"
        } else {
            "gcc-multilib"
        }
    } else {
        package
    };
    for (tool, command) in [
        ("apt-get", "sudo apt-get install -y"),
        ("dnf", "sudo dnf install -y"),
        ("yum", "sudo yum install -y"),
        ("pacman", "sudo pacman -S --noconfirm"),
        ("zypper", "sudo zypper install -y"),
        ("apk", "sudo apk add"),
    ] {
        if toolchain::which(tool).is_some() {
            return format!("{command} {package}");
        }
    }
    format!("(install the `{package}` package with your package manager)")
}

/// MASM32 ships as an interactive installer: download, verify, then run it.
fn install_masm32() -> Result<(), String> {
    let staging = toolchain::tools_dir().join(".staging-masm32");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("cannot create {}: {e}", staging.display()))?;

    let result = (|| {
        let zip = staging.join("masm32v11r.zip");
        fetch("masm", &MASM32, &zip)?;
        extract(&zip, &staging)?;
        let installer = staging.join(MASM32.program);
        println!("masm: starting the MASM32 installer; follow its prompts (it installs to C:\\masm32)");
        // Start-Process handles the installer's elevation (UAC) prompt and waits for it
        let status = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command"])
            .arg(format!("Start-Process -FilePath '{}' -Wait", installer.display()))
            .status()
            .map_err(|e| format!("cannot start the MASM32 installer: {e}"))?;
        if !status.success() {
            return Err("the MASM32 installer did not complete".to_string());
        }
        Ok(())
    })();

    let _ = std::fs::remove_dir_all(&staging);
    result
}

/// LLVM's installer is large and well maintained in winget, which verifies it itself.
fn install_llvm() -> Result<(), String> {
    println!("llvm: installing with winget (LLVM.LLVM)");
    let status = Command::new("winget")
        .args(["install", "--id", "LLVM.LLVM", "-e", "--accept-package-agreements", "--accept-source-agreements"])
        .status()
        .map_err(|e| format!("cannot start winget ({e}); install LLVM from https://llvm.org instead"))?;
    if !status.success() {
        return Err("winget could not install LLVM".to_string());
    }
    Ok(())
}

/// Download `download.url` to `dest` and check its SHA-256.
fn fetch(name: &str, download: &Download, dest: &Path) -> Result<(), String> {
    println!("{name}: downloading {}", download.url);
    let curl = |url: &str| {
        Command::new(system_tool("curl"))
            .args(["--fail", "--location", "--silent", "--show-error", "--retry", "2", "--output"])
            .arg(dest)
            .arg(url)
            .output()
            .map_err(|e| format!("cannot start curl: {e}"))
    };
    let mut out = curl(download.url)?;
    // Some Windows TLS stacks can't talk to some sites (flatassembler.net fails on Windows Server 2025
    // with SEC_E_ILLEGAL_MESSAGE). The pinned checksum below is what makes a download trustworthy, so
    // after a TLS failure it is safe to fetch the same file over plain HTTP.
    if !out.status.success() && out.status.code().is_some_and(is_tls_failure) {
        if let Some(rest) = download.url.strip_prefix("https://") {
            let http = format!("http://{rest}");
            println!("{name}: TLS failed ({}); retrying over HTTP, the checksum still applies", String::from_utf8_lossy(&out.stderr).trim());
            out = curl(&http)?;
        }
    }
    if !out.status.success() {
        return Err(format!("{name}: download failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }

    let data = std::fs::read(dest).map_err(|e| format!("cannot read {}: {e}", dest.display()))?;
    let actual = sha256::hex_digest(&data);
    if actual != download.sha256 {
        let _ = std::fs::remove_file(dest);
        return Err(format!(
            "{name}: checksum mismatch for {}\n  expected sha256 {}\n  got      sha256 {actual}\n\
             The file is not the one this version of sulfur-lang was checked against (the publisher may have \
             updated it, or it was tampered with), so nothing was installed.",
            download.url, download.sha256
        ));
    }
    println!("{name}: checksum ok ({actual})");
    Ok(())
}

/// curl exit codes for TLS problems: handshake (35), certificates (51, 58, 59, 60, 77, 80, 83, 90, 91).
fn is_tls_failure(code: i32) -> bool {
    matches!(code, 35 | 51 | 58 | 59 | 60 | 77 | 80 | 83 | 90 | 91)
}

/// Unpack a .zip or .tgz archive (tar detects the format).
fn extract(archive: &Path, into: &Path) -> Result<(), String> {
    std::fs::create_dir_all(into).map_err(|e| format!("cannot create {}: {e}", into.display()))?;
    let out = Command::new(system_tool("tar"))
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .output()
        .map_err(|e| format!("cannot start tar: {e}"))?;
    if !out.status.success() {
        return Err(format!("cannot unpack {}: {}", archive.display(), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// `dir` or a subfolder (up to `depth` levels) containing `file` (case-insensitive).
fn find_file(dir: &Path, file: &str, depth: u32) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    if let Some(found) = entries.iter().find(|p| p.is_file() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(file))) {
        return Some(found.clone());
    }
    if depth == 0 {
        return None;
    }
    entries.iter().filter(|p| p.is_dir()).find_map(|d| find_file(d, file, depth - 1))
}

/// curl / tar: Windows' own copies (System32 comes before any other on PATH), else from PATH.
fn system_tool(program: &str) -> PathBuf {
    if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string());
        Path::new(&root).join("System32").join(format!("{program}.exe"))
    } else {
        toolchain::which(program).unwrap_or_else(|| PathBuf::from(program))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets() {
        assert!(packages("all").unwrap().contains(&Package::Nasm));
        assert_eq!(packages("NASM").unwrap(), vec![Package::Nasm]);
        assert_eq!(packages("masm32").unwrap(), vec![Package::Masm32]);
        assert_eq!(packages("lld").unwrap(), vec![Package::Llvm]);
        assert!(packages("gas").unwrap_err().contains("unknown setup target"));
    }

    #[test]
    fn checksum_mismatch_is_refused() {
        let dir = std::env::temp_dir().join(format!("sulfur-setup-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("package.zip");
        std::fs::write(&source, b"not the expected file").unwrap();
        let path = source.display().to_string().replace('\\', "/");
        let url = if path.starts_with('/') { format!("file://{path}") } else { format!("file:///{path}") };

        let good = Download { url: Box::leak(url.clone().into_boxed_str()), sha256: Box::leak(sha256::hex_digest(b"not the expected file").into_boxed_str()), program: "x", folder: "x" };
        let bad = Download { url: Box::leak(url.into_boxed_str()), sha256: "0000000000000000000000000000000000000000000000000000000000000000", program: "x", folder: "x" };

        let dest = dir.join("download.zip");
        fetch("test", &good, &dest).unwrap();
        assert!(dest.exists());

        let err = fetch("test", &bad, &dest).unwrap_err();
        assert!(err.contains("checksum mismatch") && err.contains("nothing was installed"), "{err}");
        assert!(!dest.exists(), "a download with the wrong checksum must be deleted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinned_checksums_are_well_formed() {
        for d in [&NASM_WINDOWS, &FASM_WINDOWS, &FASM_LINUX, &GOLINK, &MASM32] {
            assert_eq!(d.sha256.len(), 64, "{}", d.url);
            assert!(d.sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()), "{}", d.url);
        }
    }
}
