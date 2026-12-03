//! Compilation targets: which operating system and CPU the generated program is for.
//!
//! | Target        | Code                         | Object / executable      |
//! |---------------|------------------------------|--------------------------|
//! | windows-x86   | 32-bit x86, cdecl            | COFF / PE                |
//! | windows-x64   | 64-bit x86, Microsoft x64    | COFF / PE                |
//! | linux-x86     | 32-bit x86, System V i386    | ELF32                    |
//! | linux-x64     | 64-bit x86, System V AMD64   | ELF64                    |
//! | macos-x64     | 64-bit x86, System V AMD64   | Mach-O 64 (Rosetta 2 on Apple Silicon) |

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Os {
    Windows,
    Linux,
    MacOs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arch {
    /// 32-bit x86 (i386)
    X86,
    /// 64-bit x86 (x86-64 / AMD64)
    X64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Target {
    pub os: Os,
    pub arch: Arch,
}

impl Target {
    pub const WINDOWS_X86: Target = Target { os: Os::Windows, arch: Arch::X86 };
    pub const WINDOWS_X64: Target = Target { os: Os::Windows, arch: Arch::X64 };
    pub const LINUX_X86: Target = Target { os: Os::Linux, arch: Arch::X86 };
    pub const LINUX_X64: Target = Target { os: Os::Linux, arch: Arch::X64 };
    pub const MACOS_X64: Target = Target { os: Os::MacOs, arch: Arch::X64 };

    /// Every supported target (macOS has no 32-bit target: it can't run 32-bit programs).
    pub const ALL: [Target; 5] = [
        Target::WINDOWS_X86,
        Target::WINDOWS_X64,
        Target::LINUX_X86,
        Target::LINUX_X64,
        Target::MACOS_X64,
    ];

    /// Name as accepted by `--target`.
    pub fn name(self) -> &'static str {
        match (self.os, self.arch) {
            (Os::Windows, Arch::X86) => "windows-x86",
            (Os::Windows, Arch::X64) => "windows-x64",
            (Os::Linux, Arch::X86) => "linux-x86",
            (Os::Linux, Arch::X64) => "linux-x64",
            (Os::MacOs, Arch::X86) => "macos-x86",
            (Os::MacOs, Arch::X64) => "macos-x64",
        }
    }

    /// The default target: the machine the compiler runs on, 64-bit (32-bit only on a 32-bit
    /// Windows installation).
    pub fn host() -> Target {
        if cfg!(target_os = "linux") {
            Target::LINUX_X64
        } else if cfg!(target_os = "macos") {
            Target::MACOS_X64
        } else if windows_is_64_bit() {
            Target::WINDOWS_X64
        } else {
            Target::WINDOWS_X86
        }
    }

    /// Whether programs for this target can run on the machine the compiler runs on.
    pub fn runs_on_host(self) -> bool {
        match self.os {
            Os::Windows => cfg!(windows) && (self.arch == Arch::X86 || windows_is_64_bit()),
            Os::Linux => cfg!(target_os = "linux"),
            Os::MacOs => cfg!(target_os = "macos"),
        }
    }

    pub fn is_64_bit(self) -> bool {
        self.arch == Arch::X64
    }

    /// Size of a pointer in bytes.
    pub fn pointer_size(self) -> i64 {
        if self.is_64_bit() { 8 } else { 4 }
    }

    /// File name suffix of executables: `.exe` on Windows, none elsewhere.
    pub fn exe_suffix(self) -> &'static str {
        if self.os == Os::Windows { ".exe" } else { "" }
    }

    /// Extension of object files: `obj` on Windows, `o` elsewhere.
    pub fn obj_extension(self) -> &'static str {
        if self.os == Os::Windows { "obj" } else { "o" }
    }
}

/// Whether this Windows installation runs 64-bit programs. Asks Windows rather than looking at
/// how the compiler itself was built: a 32-bit `sulfur-lang.exe` on 64-bit Windows still
/// targets 64-bit (Windows sets PROCESSOR_ARCHITEW6432 for such processes).
fn windows_is_64_bit() -> bool {
    if !cfg!(windows) {
        return false;
    }
    let arch = |var: &str| std::env::var(var).map(|v| v.to_ascii_uppercase()).ok();
    let native = arch("PROCESSOR_ARCHITEW6432").or_else(|| arch("PROCESSOR_ARCHITECTURE"));
    // ARM64 Windows runs x64 programs through emulation
    matches!(native.as_deref(), Some("AMD64") | Some("ARM64") | Some("IA64")) || cfg!(target_pointer_width = "64")
}

impl std::fmt::Display for Target {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl std::str::FromStr for Target {
    type Err = String;

    /// `windows-x86` (also `win32`, `windows`), `windows-x64` (`win64`), `linux-x86` (`linux32`),
    /// `linux-x64` (`linux64`, `linux`), `macos-x64` (`macos`, `darwin`, `osx`).
    fn from_str(name: &str) -> Result<Self, String> {
        Ok(match name.to_ascii_lowercase().replace('_', "-").as_str() {
            "windows-x86" | "win32" | "windows" | "windows-i386" => Target::WINDOWS_X86,
            "windows-x64" | "win64" | "windows-x86-64" | "windows-amd64" => Target::WINDOWS_X64,
            "linux-x86" | "linux32" | "linux-i386" | "linux-i686" => Target::LINUX_X86,
            "linux-x64" | "linux64" | "linux" | "linux-x86-64" | "linux-amd64" => Target::LINUX_X64,
            "macos-x64" | "macos" | "darwin" | "osx" | "macos-x86-64" => Target::MACOS_X64,
            "macos-x86" | "macos32" => return Err("macOS can't run 32-bit programs; use --target macos-x64".to_string()),
            _ => return Err(format!(
                "unknown target `{name}` (expected windows-x86, windows-x64, linux-x86, linux-x64 or macos-x64)"
            )),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for t in Target::ALL {
            assert_eq!(t.name().parse::<Target>(), Ok(t));
        }
        assert_eq!("linux".parse::<Target>(), Ok(Target::LINUX_X64));
        assert_eq!("Win64".parse::<Target>(), Ok(Target::WINDOWS_X64));
        assert_eq!("x".parse::<Target>().unwrap_err().contains("unknown target"), true);
        assert!("macos-x86".parse::<Target>().unwrap_err().contains("32-bit"));
    }

    #[test]
    fn host_target_runs_on_host() {
        assert!(Target::host().runs_on_host());
    }
}
