# Backends and linkers

## The pipeline

```text
 hello.sf ──► sulfur-lang ──► hello.asm ──► assembler ──► hello.obj ──► linker ──► hello.exe
              (parse, IR,                   ml / nasm /                 masm / msvc /
               x86 codegen)                 fasm                        lld / golink

                                            fasm ─────────────── (direct) ──────────► hello.exe
```

1. **Sulfur** parses the program and generates 32-bit x86 assembly. This is the only step the
   compiler does itself.
2. **The assembler** of the chosen backend turns the assembly into machine code: a 32-bit COFF
   object file.
3. **A linker** turns the object into a Windows console program: it writes the executable headers and
   connects calls such as `printf` to `msvcrt.dll`.

FASM can also do steps 2 and 3 in one go (`direct`): it writes the finished `.exe` itself.

## Backends

| Backend | Assembler | Generated syntax |
|---|---|---|
| `masm` | `ml.exe`: MASM32's MASM 6.14, or Visual Studio's MASM 14 | `.model flat, c`, `dword ptr [x]`, `offset lit0`, `name proc` / `endp` |
| `nasm` | `nasm.exe` (`-f win32`) | `bits 32`, `dword [x]`, `extern _printf`, `section .text` |
| `fasm` | `FASM.EXE` | `format MS COFF` for a linker, or `format PE console` for `direct` |

All three come from **one code generator** (`src/backend/x86.rs`), which decides the instructions,
stack frames and calls; a small dialect layer (`src/backend/dialect.rs`) only spells them for each
assembler. So every feature and fix reaches all backends at once, and the test suite checks that all
of them print exactly what the equivalent C program prints.

Shared conventions:

- 32-bit x86, `cdecl` calls: arguments pushed right to left, caller cleans up, result in `eax`.
- Entry point `main`; Sulfur's `main` returns the program's exit code.
- Sulfur functions get an `sf_` prefix in the assembly (`fn add` becomes `sf_add`), so names like
  `add`, `push` or `label` never clash with instructions or directives. C functions keep their names.
- The C runtime is `msvcrt.dll` (`printf`, `malloc`, `free`, ...).

## Linkers

| Linker | Tool | Import libraries | Works with |
|---|---|---|---|
| `masm` | MASM32's `link.exe` (Microsoft LINK 5.12) | MASM32's ready-made `msvcrt.lib` | masm, nasm, fasm |
| `msvc` | Visual Studio's x86 `link.exe` | made on the fly with Visual Studio's `lib.exe` | masm, nasm, fasm |
| `lld` | LLVM's `lld-link.exe` | made on the fly with `llvm-lib.exe` | masm, nasm, fasm |
| `golink` | GoLink | none: GoLink reads the DLLs directly | masm, nasm, fasm |
| `direct` | none | FASM writes the import table into the `.exe` | fasm |

For `msvc` and `lld`, the compiler reads the object file's symbol table to see which C functions it
calls, writes a `.def` file per DLL and has the librarian turn it into an import library (in a
temporary folder that is removed afterwards). Nothing from MASM32 is needed.

### Defaults: each backend's own toolchain

| Backend | Default | Why |
|---|---|---|
| `masm` | `masm` | the MASM32 package: `ml.exe` + `link.exe` + libraries |
| `fasm` | `direct` | FASM needs nothing else; the result is a small self-contained `.exe` |
| `nasm` | first installed of `masm`, `msvc`, `golink`, `lld` | NASM ships no linker; its documentation targets Microsoft's LINK, which MASM32 and Visual Studio provide. GoLink and LLVM are the fallbacks |

`sulfur-lang --setup nasm` installs GoLink when no linker is installed, so NASM works on its own.

### Verified combinations

The CLI tests (`tests/cli.rs`) build and run a program with every backend × linker combination whose
tools are installed, and the differential tests run every program with each backend's default.

| | `masm` | `msvc` | `lld` | `golink` | `direct` |
|---|---|---|---|---|---|
| **masm** | ✔ | ✔ | ✔ | ✔ | — |
| **nasm** | ✔ | ✔ | ✔ | ✔ | — |
| **fasm** | ✔ | ✔ | ✔ | ✔ | ✔ |

Visual Studio's MASM (`--assembler ...\ml.exe`) is verified with `msvc`, `lld` and `masm`.
Combinations whose tools aren't installed are skipped (and listed) by the tests.

### SafeSEH and exception handling

SafeSEH is a table of approved exception handlers that 32-bit linkers can write into an executable;
Windows then refuses any other handler. It only applies to images that have the table, and turning it
off never stops exception handling from working.

- NASM and FASM objects are marked SafeSEH-compatible (`@feat.00`), so `msvc` and `lld` keep SafeSEH on.
- MASM 6.14 can't write that marker, so for its objects `msvc` and `lld` link with `/SAFESEH:NO`. The
  compiler decides this per object by reading its symbol table.
- MASM32's `link.exe` (1998) and GoLink don't write SafeSEH tables; `direct` executables have none.

When Sulfur gets `try`/`catch`, it can either keep its own handler chain (works the same on every
backend and linker, nothing to register), or use Windows SEH, in which case each handler must be
registered for SafeSEH (MASM `.safeseh`, NASM `safeseh` directive) wherever the table is used.

## Where tools are found

Each tool is looked for in this order; the first one that exists is used. `--assembler` and
`--linker-path` override the search for one build.

| Tool | Search order |
|---|---|
| MASM `ml.exe` | `$SULFUR_ML`, `<MASM32>\bin\ml.exe`, Visual Studio's x86 `ml.exe` |
| NASM | `$SULFUR_NASM`, `<tools>\nasm\nasm.exe`, `%LOCALAPPDATA%\bin\NASM\nasm.exe` (winget), `C:\Program Files\NASM\nasm.exe` |
| FASM | `$SULFUR_FASM`, `<tools>\fasm\FASM.EXE`, `C:\fasm\FASM.EXE` |
| `masm` linker | `<MASM32>\bin\link.exe` and `<MASM32>\lib` |
| `msvc` linker | `$SULFUR_MSVC`, else the newest Visual Studio with C++ tools (found with `vswhere`): `VC\Tools\MSVC\<version>\bin\Hostx64\x86` |
| `lld` linker | `$SULFUR_LLVM`, else `C:\Program Files\LLVM\bin` (`lld-link.exe`, `llvm-lib.exe`) |
| `golink` linker | `$SULFUR_GOLINK`, `<tools>\golink\GoLink.exe`, `C:\GoLink\GoLink.exe` |

`<MASM32>` is `$SULFUR_MASM32` or `C:\masm32`; `<tools>` is `$SULFUR_TOOLS_DIR` or
`%LOCALAPPDATA%\sulfur\tools`, where `--setup` installs.

## Using it from Rust

```rust
use sulfur_lang::backend::{Backend, Format};
use sulfur_lang::toolchain::{self, Linker};

let (asm, libs) = sulfur_lang::compile_to(source, Backend::NASM, Format::Object);
// write asm to prog.asm, then:
let nasm = toolchain::find_assembler(Backend::NASM)?;
toolchain::assemble(Backend::NASM, &nasm, "prog.asm".as_ref(), "prog.obj".as_ref())?;
let lld = toolchain::find_linker(Linker::Lld)?;
toolchain::link(Linker::Lld, &lld, "prog.obj".as_ref(), &libs, "prog.exe".as_ref())?;
```

`Format::Executable` (FASM only) produces assembly that FASM turns straight into an `.exe`.
