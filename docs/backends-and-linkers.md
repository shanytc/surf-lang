# Backends and linkers

## The pipeline

```text
 hello.sf ──► surf ──► hello.asm ──► assembler ──► hello.obj / hello.o ──► linker ──► hello(.exe)
              (parse, IR,                   ml / ml64 /                          masm / msvc / lld /
               x86 or x64 codegen)          nasm / fasm                          golink / cc

                                            fasm ──────────────── (direct, Windows) ──────────► hello.exe
```

1. **Surf** parses the program and generates x86 assembly for the chosen [target](targets.md):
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
| `masm` | 32-bit: `ml.exe` (MASM32's 6.14 or Visual Studio's); 64-bit: built into the compiler, or `ml64.exe` (Visual Studio) | Windows | `dword ptr [x]`, `offset lit0`, `name proc` / `endp`; 32-bit adds `.model flat, c` |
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
- **Entry point** `main`; Surf's `main` returns the program's exit code. On Windows `main` is the
  process's entry point itself (there's no C startup code), so it ends by calling `exit(code)`:
  just returning would end only the main thread, leaving the process waiting on Windows' loader
  threads with its output still unflushed. On Linux and macOS, C's startup code calls `main` and
  then `exit`.
- **Names:** Surf functions get an `sf_` prefix in the assembly (`fn add` becomes `sf_add`), so
  names like `add`, `push` or `label` never clash with instructions or directives. C symbols get a
  leading underscore where the platform expects one (32-bit Windows and macOS: `_printf`, `_main`).
- **C library:** `msvcrt.dll` on Windows, libc on Linux, libSystem on macOS (`printf`, `malloc`, `free`); 64-bit
  programs for Windows and Linux that use no more of it than Surf has of its own load none.
- **64-bit values:** ints stay 32-bit, pointers are 64-bit; see [How 64-bit code works](targets.md#how-64-bit-code-works).

## Linkers

| Linker | Tool | Import libraries | Targets |
|---|---|---|---|
| `surf` | built into the compiler | none: it writes the import table itself | `windows-x64` |
| `masm` | MASM32's `link.exe` (Microsoft LINK 5.12) | made on the fly with MASM32's `lib.exe` | `windows-x86` |
| `msvc` | Visual Studio's `link.exe` | made on the fly by the compiler | Windows |
| `lld` | LLVM's `lld-link.exe` | made on the fly by the compiler | Windows |
| `golink` | GoLink | none: GoLink reads the DLLs directly | Windows |
| `direct` | none | FASM writes the import table into the `.exe` | Windows, `fasm` only |
| `cc` | the system C compiler driver (`cc`, `gcc` or `clang`) | the C library is linked by the driver | Linux, macOS |

For `msvc` and `lld`, the compiler reads the object file's symbol table to see which C functions it
calls and writes an import library per DLL (in a temporary folder that is removed afterwards).
Nothing from MASM32 is needed.

### Built in: 64-bit Windows

For `windows-x64` the compiler needs no other tool: it assembles MASM's code itself
(`src/assembler.rs`: the same bytes as `ml64`, which `tests/assembler.rs` compares it with) and puts
the program together itself (`src/linker.rs`). That's most of a small program's build time saved:
starting `ml64.exe` and `link.exe` takes longer than compiling it.

What the built-in assembler doesn't know (AVX-512, so far) goes to `ml64.exe`; if the linker isn't
named and the built-in one meets something it doesn't know, `msvc`, `lld` or `golink` links the program.
`--assembler <path>` or `$SURF_ML64` makes the compiler use `ml64.exe` for all of it, and
`-l msvc` (or another) that linker. `$SURF_LINK_MAP` (a map for a profiler) also uses `msvc`.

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

Surf's runtime (functions written in Surf, in `src/frontend/runtime.sf`: float text, the
division-by-zero error, Python's `round`, ...) is compiled into a program only when it uses them.
It avoids C functions whose names start with `_` (`_write`, `_hypot`): GoLink can't import those on
32-bit Windows, since it drops the underscore.

`cc` links Linux programs as non-PIE executables (`-no-pie`, plus `-m32` for `linux-x86`) and macOS
programs with `-arch x86_64`.

### Built in: 64-bit Linux

For `linux-x64`, unless a backend or linker is asked for, the compiler makes the whole program too, on Linux or
on any other system: it assembles the code, writes the ELF file, and what the program uses of C's library is
Surf's own (`src/small_c_linux.asm`), which asks the system itself. Such a program loads nothing beside it:

| `hello` at `-O2` | Surf | gcc | Rust |
|---|---:|---:|---:|
| File, bytes | 999 | 14,472 | 337,216 |
| Memory it holds, KB | 16 | 1,444 | 2,056 |
| Time to run, ms | 0.2 | 0.5 | 0.7 |

It has `printf`, `sprintf`, `puts`, `malloc` and what goes with it, `memcpy` and what goes over bytes, `exit`,
`atexit`, `write`, `read`, `signal`, `time`, `usleep` and a few more. A program that uses more (threads, files,
floats in C's own `printf`, keys read as they're pressed) is made by NASM and the system's `cc`, with libc, and
needs both installed; `-v` says which function it was. So is one built with `-b`, `-l`, `--assembler` or
`--linker-path`, and one with loops for `--cpu avx512`, whose instructions the built-in assembler doesn't know
yet. What it prints is the same either way: the tests build every program both ways.

### Defaults: each backend's own toolchain

| Target | Backend | Default | Why |
|---|---|---|---|
| `windows-x86` | `masm` | `masm` | the MASM32 package: `ml.exe` + `link.exe` + libraries (falls back to `msvc`, `lld`, `golink`) |
| `windows-x86` | `nasm` | first installed of `masm`, `msvc`, `golink`, `lld` | NASM ships no linker; its documentation targets Microsoft's LINK |
| `windows-x64` | `masm`, `nasm` | `surf` | built in: nothing to install, and the fastest |
| Windows | `fasm` | `direct` | FASM needs nothing else; the result is a small self-contained `.exe` |
| `linux-x64` | none asked for | no other tool | [built in](#built-in-64-bit-linux) |
| Linux, macOS | any | `cc` | the system's own linker setup, which knows where the C library is |

`surf --setup nasm` installs GoLink on Windows when no linker is installed, so NASM works on its own for
`windows-x86` too.

### Verified combinations

The CLI tests (`tests/cli.rs`) build and run a program with every target × backend × linker
combination whose tools are installed, and the differential tests run every program on each target
with each backend's default.

| Target | `surf` | `masm` | `msvc` | `lld` | `golink` | `direct` | `cc` |
|---|---|---|---|---|---|---|---|
| `windows-x86` (masm, nasm, fasm) | — | ✔ | ✔ | ✔ | ✔ | ✔ (fasm) | — |
| `windows-x64` (masm, nasm, fasm) | ✔ | — | ✔ | ✔ | ✔ | ✔ (fasm) | — |
| `linux-x86`, `linux-x64` (nasm, fasm) | — | — | — | — | — | — | CI |
| `macos-x64` (nasm) | — | — | — | — | — | — | CI |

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

When Surf gets `try`/`catch`, it can either keep its own handler chain (works the same on every
target, backend and linker), or use the platform's mechanisms (Windows SEH, which SafeSEH applies
to, or DWARF unwinding on Linux and macOS).

## Where tools are found

Each tool is looked for in this order; the first one that exists is used. `--assembler` and
`--linker-path` override the search for one build.

| Tool | Search order |
|---|---|
| MASM `ml.exe` | `$SURF_ML`, `<MASM32>\bin\ml.exe`, Visual Studio's x86 `ml.exe` |
| MASM, 64-bit | `$SURF_ML64`, the one built in; for what that doesn't know, Visual Studio's x64 `ml64.exe` |
| NASM | `$SURF_NASM`, `<tools>/nasm`; Windows: `%LOCALAPPDATA%\bin\NASM\nasm.exe` (winget), `C:\Program Files\NASM\nasm.exe`; elsewhere: `nasm` on `PATH`, `/usr/local/bin`, `/opt/homebrew/bin`, `/usr/bin` |
| FASM | `$SURF_FASM`, `<tools>/fasm`; Windows: `C:\fasm\FASM.EXE`; elsewhere: `fasm` on `PATH` and the same folders |
| `masm` linker | `<MASM32>\bin\link.exe` and `<MASM32>\lib` |
| `msvc` linker | `$SURF_MSVC`, else the newest Visual Studio with C++ tools (found by its installer's files, or `vswhere`): `VC\Tools\MSVC\<version>\bin\Hostx64\x86` (or `\x64` for 64-bit) |
| `lld` linker | `$SURF_LLVM`, else `C:\Program Files\LLVM\bin` (`lld-link.exe`) |
| `golink` linker | `$SURF_GOLINK`, `<tools>\golink\GoLink.exe`, `C:\GoLink\GoLink.exe` |
| `cc` linker | `$SURF_LINK_CC`, `$CC`, then `cc`, `gcc`, `clang` on `PATH` |

`<MASM32>` is `$SURF_MASM32` or `C:\masm32`; `<tools>` is `$SURF_TOOLS_DIR`, else
`%LOCALAPPDATA%\surf\tools` on Windows and `~/.local/share/surf/tools` elsewhere, where `--setup`
installs.

## Using it from Rust

The compiler is a library too, the package in the folder `src` (`surf-compiler = { path = "surf-lang/src" }` under
`[dependencies]`):

```rust
use surf_lang::backend::{Backend, Format, Target};
use surf_lang::toolchain::{self, Linker};

let target = Target::LINUX_X64;
let (asm, libs) = surf_lang::compile_for(source, Backend::NASM, target, Format::Object);
// write asm to prog.asm, then:
let nasm = toolchain::find_assembler(Backend::NASM, target)?;
toolchain::assemble(Backend::NASM, target, &nasm, "prog.asm".as_ref(), "prog.o".as_ref())?;
let cc = toolchain::find_linker(Linker::Cc, target)?;
toolchain::link(Linker::Cc, target, &cc, "prog.o".as_ref(), &libs, "prog".as_ref())?;
```

`Format::Executable` (FASM on Windows only) produces assembly that FASM turns straight into an `.exe`;
`toolchain::default_linker(backend, target)` gives the default linker.
