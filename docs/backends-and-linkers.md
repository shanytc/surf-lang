# Backends and linkers

## The pipeline

```text
 hello.sf ──► sulfur-lang ──► hello.asm ──► assembler ──► hello.obj / hello.o ──► linker ──► hello(.exe)
              (parse, IR,                   ml / ml64 /                          masm / msvc / lld /
               x86 or x64 codegen)          nasm / fasm                          golink / cc

                                            fasm ──────────────── (direct, Windows) ──────────► hello.exe
```

1. **Sulfur** parses the program and generates x86 assembly for the chosen [target](targets.md):
   32-bit for `windows-x86` and `linux-x86`, 64-bit for `windows-x64`, `linux-x64` and `macos-x64`.
   This is the only step the compiler does itself.
2. **The assembler** of the chosen backend turns the assembly into machine code: an object file
   (COFF on Windows, ELF on Linux, Mach-O on macOS).
3. **A linker** turns the object into a console program: it writes the executable headers and
   connects calls such as `printf` to the C library.

On Windows, FASM can also do steps 2 and 3 in one go (`direct`): it writes the finished `.exe` itself.

## Backends

| Backend | Assembler | Targets | Generated syntax |
|---|---|---|---|
| `masm` | `ml.exe` (MASM32's 6.14 or Visual Studio's), `ml64.exe` (Visual Studio) | Windows | `dword ptr [x]`, `offset lit0`, `name proc` / `endp`; 32-bit adds `.model flat, c` |
| `nasm` | `nasm` (`-f win32/win64/elf32/elf64/macho64`) | all | `dword [x]`, `extern printf`, `section .text`; 64-bit adds `default rel` |
| `fasm` | `FASM.EXE` / `fasm` | Windows, Linux | `format MS COFF`, `MS64 COFF`, `ELF`, `ELF64`, or `PE`/`PE64 console` for `direct` |

There are **two code generators**, one per word size: `src/backend/x86.rs` (32-bit) and
`src/backend/x64.rs` (64-bit). Each decides the instructions, stack frames and calls; a dialect layer
(`src/backend/dialect.rs`) only spells them for each assembler and object format. So every feature
and fix reaches all assemblers at once, and the test suite checks every target and backend against C.

Conventions:

- **Calls:** 32-bit uses `cdecl` (arguments on the stack). 64-bit uses the Microsoft x64 ABI on
  Windows (`rcx`, `rdx`, `r8`, `r9`, 32-byte shadow space) and System V AMD64 on Linux and macOS
  (`rdi`, `rsi`, `rdx`, `rcx`, `r8`, `r9`; doubles in `xmm0`-`xmm7`). The stack is 16-byte aligned at
  every 64-bit call.
- **Entry point** `main`; Sulfur's `main` returns the program's exit code. On Windows `main` is the
  process's entry point itself (there's no C startup code), so it ends by calling `exit(code)`:
  just returning would end only the main thread, leaving the process waiting on Windows' loader
  threads with its output still unflushed. On Linux and macOS, C's startup code calls `main` and
  then `exit`.
- **Names:** Sulfur functions get an `sf_` prefix in the assembly (`fn add` becomes `sf_add`), so
  names like `add`, `push` or `label` never clash with instructions or directives. C symbols get a
  leading underscore where the platform expects one (32-bit Windows and macOS: `_printf`, `_main`).
- **C library:** `msvcrt.dll` on Windows, libc on Linux, libSystem on macOS (`printf`, `malloc`, `free`).
- **64-bit values:** ints stay 32-bit, pointers are 64-bit; see [How 64-bit code works](targets.md#how-64-bit-code-works).

## Linkers

| Linker | Tool | Import libraries | Targets |
|---|---|---|---|
| `masm` | MASM32's `link.exe` (Microsoft LINK 5.12) | made on the fly with MASM32's `lib.exe` | `windows-x86` |
| `msvc` | Visual Studio's `link.exe` | made on the fly with Visual Studio's `lib.exe` | Windows |
| `lld` | LLVM's `lld-link.exe` | made on the fly with `llvm-lib.exe` | Windows |
| `golink` | GoLink | none: GoLink reads the DLLs directly | Windows |
| `direct` | none | FASM writes the import table into the `.exe` | Windows, `fasm` only |
| `cc` | the system C compiler driver (`cc`, `gcc` or `clang`) | the C library is linked by the driver | Linux, macOS |

For `msvc` and `lld`, the compiler reads the object file's symbol table to see which C functions it
calls, writes a `.def` file per DLL and has the librarian turn it into an import library (in a
temporary folder that is removed afterwards). Nothing from MASM32 is needed.

Generated code calls Windows functions such as `SetConsoleOutputCP` by their plain names, as it
calls C functions, on every target. MASM32's ready-made `kernel32.lib` only has the 32-bit stdcall
names (`_SetConsoleOutputCP@4`), so the `masm` linker gets import libraries made the same way, with
MASM32's own `lib.exe`.

Structs and traits never reach the code generators: `src/frontend/lower.rs` turns them into what
they already handle. A struct (or trait view) lives in memory, and a value of that type is its
address: a local is an area of the stack (an array of bytes), a field a load or store at its
offset, a copy a call to the runtime's `__sf_copy`. A function taking a struct gets the address of a
copy; one returning a struct gets where to put it as an extra, last argument. Struct literals,
`==`, and calling a trait's method or reading a trait's field become calls to functions generated
for them; a trait view is a pointer and the struct's number, which the generated function compares
with each struct that fits the trait (Rust's vtables, as a chain of comparisons). Layouts are C's,
except that a `float` is 8-byte aligned on every target. A class made from another (or that others
are made from) starts with a 4-byte number saying which class it is, written when one is made or
copied; a method called through a pointer, a view or `self` goes through a generated function that
compares that number with each class made from the one called. A value whose class has a destructor
gets a hidden flag saying it still holds it (cleared when it's moved out): where its block ends, or
`return`, `break` or `continue` leave it, a generated function cleans it up if the flag is set. So
structs and classes work the same with every assembler, object format and linker.

Sulfur's runtime (functions written in Sulfur, in `src/frontend/runtime.sf`: float text, the
division-by-zero error, Python's `round`, ...) is compiled into a program only when it uses them.
It avoids C functions whose names start with `_` (`_write`, `_hypot`): GoLink can't import those on
32-bit Windows, since it drops the underscore.

`cc` links Linux programs as non-PIE executables (`-no-pie`, plus `-m32` for `linux-x86`) and macOS
programs with `-arch x86_64`.

### Defaults: each backend's own toolchain

| Target | Backend | Default | Why |
|---|---|---|---|
| `windows-x86` | `masm` | `masm` | the MASM32 package: `ml.exe` + `link.exe` + libraries (falls back to `msvc`, `lld`, `golink`) |
| `windows-x86` | `nasm` | first installed of `masm`, `msvc`, `golink`, `lld` | NASM ships no linker; its documentation targets Microsoft's LINK |
| `windows-x64` | `masm`, `nasm` | first installed of `msvc`, `lld`, `golink` | MASM32's linker is 32-bit only |
| Windows | `fasm` | `direct` | FASM needs nothing else; the result is a small self-contained `.exe` |
| Linux, macOS | any | `cc` | the system's own linker setup, which knows where the C library is |

`sulfur-lang --setup nasm` installs GoLink on Windows when no linker is installed, so NASM works on its own.

### Verified combinations

The CLI tests (`tests/cli.rs`) build and run a program with every target × backend × linker
combination whose tools are installed, and the differential tests run every program on each target
with each backend's default.

| Target | `masm` | `msvc` | `lld` | `golink` | `direct` | `cc` |
|---|---|---|---|---|---|---|
| `windows-x86` (masm, nasm, fasm) | ✔ | ✔ | ✔ | ✔ | ✔ (fasm) | — |
| `windows-x64` (masm, nasm, fasm) | — | ✔ | ✔ | ✔ | ✔ (fasm) | — |
| `linux-x86`, `linux-x64` (nasm, fasm) | — | — | — | — | — | CI |
| `macos-x64` (nasm) | — | — | — | — | — | CI |

Linux and macOS combinations are tested by [continuous integration](targets.md#continuous-integration);
on Windows, the tests also assemble Linux and macOS objects with NASM and FASM and check their
headers. Visual Studio's MASM (`--assembler ...\ml.exe` / `ml64.exe`) is verified with every
Windows linker that takes its output.

### SafeSEH and exception handling

SafeSEH is a table of approved exception handlers that 32-bit Windows linkers can write into an
executable; Windows then refuses any other handler. It only applies to 32-bit images that have the
table, and turning it off never stops exception handling from working.

- 32-bit NASM and FASM objects are marked SafeSEH-compatible (`@feat.00`), so `msvc` and `lld` keep
  SafeSEH on.
- MASM 6.14 can't write that marker, so for its objects `msvc` and `lld` link with `/SAFESEH:NO`. The
  compiler decides this per object by reading its symbol table.
- MASM32's `link.exe` (1998) and GoLink don't write SafeSEH tables; `direct` executables have none.
  64-bit Windows uses table-based unwinding instead of SafeSEH.

When Sulfur gets `try`/`catch`, it can either keep its own handler chain (works the same on every
target, backend and linker), or use the platform's mechanisms (Windows SEH, which SafeSEH applies
to, or DWARF unwinding on Linux and macOS).

## Where tools are found

Each tool is looked for in this order; the first one that exists is used. `--assembler` and
`--linker-path` override the search for one build.

| Tool | Search order |
|---|---|
| MASM `ml.exe` | `$SULFUR_ML`, `<MASM32>\bin\ml.exe`, Visual Studio's x86 `ml.exe` |
| MASM `ml64.exe` | `$SULFUR_ML64`, Visual Studio's x64 `ml64.exe` |
| NASM | `$SULFUR_NASM`, `<tools>/nasm`; Windows: `%LOCALAPPDATA%\bin\NASM\nasm.exe` (winget), `C:\Program Files\NASM\nasm.exe`; elsewhere: `nasm` on `PATH`, `/usr/local/bin`, `/opt/homebrew/bin`, `/usr/bin` |
| FASM | `$SULFUR_FASM`, `<tools>/fasm`; Windows: `C:\fasm\FASM.EXE`; elsewhere: `fasm` on `PATH` and the same folders |
| `masm` linker | `<MASM32>\bin\link.exe` and `<MASM32>\lib` |
| `msvc` linker | `$SULFUR_MSVC`, else the newest Visual Studio with C++ tools (found with `vswhere`): `VC\Tools\MSVC\<version>\bin\Hostx64\x86` (or `\x64` for 64-bit) |
| `lld` linker | `$SULFUR_LLVM`, else `C:\Program Files\LLVM\bin` (`lld-link.exe`, `llvm-lib.exe`) |
| `golink` linker | `$SULFUR_GOLINK`, `<tools>\golink\GoLink.exe`, `C:\GoLink\GoLink.exe` |
| `cc` linker | `$SULFUR_LINK_CC`, `$CC`, then `cc`, `gcc`, `clang` on `PATH` |

`<MASM32>` is `$SULFUR_MASM32` or `C:\masm32`; `<tools>` is `$SULFUR_TOOLS_DIR`, else
`%LOCALAPPDATA%\sulfur\tools` on Windows and `~/.local/share/sulfur/tools` elsewhere, where `--setup`
installs.

## Using it from Rust

```rust
use sulfur_lang::backend::{Backend, Format, Target};
use sulfur_lang::toolchain::{self, Linker};

let target = Target::LINUX_X64;
let (asm, libs) = sulfur_lang::compile_for(source, Backend::NASM, target, Format::Object);
// write asm to prog.asm, then:
let nasm = toolchain::find_assembler(Backend::NASM, target)?;
toolchain::assemble(Backend::NASM, target, &nasm, "prog.asm".as_ref(), "prog.o".as_ref())?;
let cc = toolchain::find_linker(Linker::Cc, target)?;
toolchain::link(Linker::Cc, target, &cc, "prog.o".as_ref(), &libs, "prog".as_ref())?;
```

`Format::Executable` (FASM on Windows only) produces assembly that FASM turns straight into an `.exe`;
`toolchain::default_linker(backend, target)` gives the default linker.
