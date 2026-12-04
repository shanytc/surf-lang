# Command line

```text
usage: sulfur-lang [options] [FILE]
       sulfur-lang --setup [all|masm|nasm|fasm|golink|llvm] [--force]
```

`sulfur-lang FILE` compiles a Sulfur program to an executable: it generates assembly for the chosen
target and backend, assembles it, and links it. Options can come in any order.

## Options at a glance

| Option | Default | What it does |
|---|---|---|
| `FILE` | `src/main.sf` | the program to compile |
| `-t`, `--target <name>` | this machine, 64-bit | `windows-x86`, `windows-x64`, `linux-x86`, `linux-x64` or `macos-x64`; see [Targets](targets.md) |
| `-b`, `--backend <masm\|nasm\|fasm>` | `masm` on Windows, `nasm` elsewhere | which assembler's syntax to generate (and which assembler to run) |
| `-l`, `--linker <name>` | the backend's own toolchain | how the executable is made: `masm`, `direct`, `msvc`, `lld`, `golink` or `cc`; see [Linkers](#choosing-a-linker--l) |
| `-o`, `--output <path>` | `FILE`'s name, in the current directory | where the result goes |
| `--emit <asm\|obj\|exe>` | `exe` | stop after generating assembly, after assembling, or build the program |
| `-O0`, `-O1`, `-O2`, `-O3` (`-O` is `-O2`) | `-O2` | how much to optimize: not at all, the instructions only, also working out what can be while compiling and keeping variables in registers, or (64-bit targets) every value in a register chosen for the whole function, small functions in place of their calls and no frame pointer; every level gives the same results; see [Optimizing](../README.md#optimizing) |
| `-r`, `--run` | off | run the program after building it, and exit with its exit code |
| `-v`, `--verbose` | off | print the IR, the generated assembly and the tools used |
| `--assembler <path>` | found automatically | use this assembler executable |
| `--linker-path <path>` | found automatically | use this linker executable |
| `--no-checks` | off | don't check indexes and divisors while the program runs, as C doesn't: smaller and faster code, but an index out of range or a division by zero goes unnoticed (or crashes) instead of stopping the program with its message |
| `-D NAME[=value]` (also `-DNAME`) | | define `NAME` (as `1`, or as `value`) for the program's `#ifdef`s and macros; see [the preprocessor](../README.md#the-preprocessor-and-macros) |
| `--setup [target]` | `all` | download and install tools, then exit; see [Installing tools](setup.md) |
| `--force` | off | with `--setup`: reinstall even if already installed |
| `-h`, `--help` | | print the usage text |

Options that take a value accept both `--backend nasm` and `--backend=nasm`. Names are
case-insensitive (`-b NASM` works); `masm32` is accepted for `masm`, and targets have aliases such
as `win64`, `linux` and `macos`.

## Input and output files

- With no `FILE`, the compiler builds `src/main.sf`.
- The output is named after the input and written to the **current directory**:
  `sulfur-lang src\demo.sf` makes `demo.exe` on Windows, `demo` on Linux and macOS.
- Intermediate files are kept next to the output, with the same name: `demo.asm` (always) and the
  object file when a linker is used (`demo.obj` on Windows, `demo.o` elsewhere).
- `-o` picks the output path; folders are created as needed:

```console
> sulfur-lang hello.sf -o build/hello.exe
built build/hello.exe (windows-x64, masm backend, msvc linker)
> dir /b build
hello.asm
hello.exe
hello.obj
```

`-o` can't name a file the build would overwrite with an intermediate, e.g. `-o hello.asm` while
building an executable (use `--emit asm` for that).

## Choosing a target: `-t`

```console
> sulfur-lang hello.sf                    # this machine, 64-bit: windows-x64 here
> sulfur-lang hello.sf -t windows-x86     # 32-bit Windows
> sulfur-lang hello.sf -t linux-x64 --emit obj    # an object for 64-bit Linux, made on Windows
```

Programs can only be linked and run on the system they're for, but assembly and object files can be
made for any target anywhere. [Targets](targets.md) covers each system and what it needs.

## Choosing a backend: `-b`

```console
> sulfur-lang hello.sf -b masm     # MASM: ml.exe / ml64.exe (Windows targets)
> sulfur-lang hello.sf -b nasm     # NASM (every target)
> sulfur-lang hello.sf -b fasm     # FASM (Windows and Linux targets)
```

The backends share one code generator per word size, so they compile every program the same way;
only the assembly syntax differs. [Backends and linkers](backends-and-linkers.md) shows the differences.

## Choosing a linker: `-l`

By default each backend uses its own toolchain:

| Target | Backend | Default linker |
|---|---|---|
| `windows-x86` | `masm` | `masm`: MASM32's `link.exe` |
| `windows-x86` | `nasm` | NASM ships no linker: the first installed of `masm`, `msvc`, `golink`, `lld` |
| `windows-x64` | `masm`, `nasm` | the first installed of `msvc`, `lld`, `golink` (MASM32's linker is 32-bit only) |
| `windows-*` | `fasm` | `direct`: FASM writes the `.exe` itself, no linker |
| `linux-*`, `macos-x64` | any | `cc`: the system C compiler driver |

Other linkers can be picked where they apply:

```console
> sulfur-lang hello.sf -b nasm -l lld --run
built hello.exe (windows-x64, nasm backend, lld linker)
1 squared is 1
2 squared is 4
3 squared is 9

> sulfur-lang hello.sf -t windows-x86 -b fasm -l golink --run
built hello.exe (windows-x86, fasm backend, golink linker)
...
```

| Linker | Tool | Targets | Notes |
|---|---|---|---|
| `masm` | MASM32's `link.exe` | `windows-x86` | uses MASM32's import libraries |
| `msvc` | Visual Studio's `link.exe` | Windows | import libraries are generated with Visual Studio's `lib.exe` |
| `lld` | LLVM's `lld-link.exe` | Windows | import libraries are generated with `llvm-lib.exe`; no MASM32 needed |
| `golink` | GoLink | Windows | links straight against the DLLs; no import libraries |
| `direct` | none | Windows, `fasm` only | FASM assembles straight to an executable |
| `cc` | `cc` / `gcc` / `clang` | Linux, macOS | links against the C library |

## What to produce: `--emit`

### `--emit asm`: just the assembly

Nothing is assembled, so no tools are needed, for any target:

```console
> sulfur-lang hello.sf -t macos-x64 --emit asm -o mac.asm
wrote mac.asm (nasm assembly for macos-x64)
```

The start of that file:

```nasm
bits 64
default rel

extern _printf
global _main

section .data
lit0 db "%d squared is %d",10,0

section .text
_sf_square:
    push rbp
    mov rbp, rsp
    sub rsp, 16
    mov qword [rbp-8], rdi
    ...
```

With FASM on Windows, the assembly matches the linker you'd use: with the default (`direct`) it is a
complete program you can assemble yourself with `fasm hello.asm hello.exe`; with any other linker it
is an object-file source (`format MS COFF` / `MS64 COFF`).

### `--emit obj`: an object file

```console
> sulfur-lang hello.sf --emit obj -b fasm
wrote hello.obj (fasm object for windows-x64)
> sulfur-lang hello.sf -t linux-x64 --emit obj
wrote hello.o (nasm object for linux-x64)
```

Link it yourself with any linker for its system, for example:

```console
> lld-link /nologo hello.obj msvcrt.lib /SUBSYSTEM:CONSOLE /ENTRY:main /NODEFAULTLIB /MACHINE:X64 /OUT:hello.exe
> C:\masm32\bin\link.exe /nologo hello.obj C:\masm32\lib\msvcrt.lib /SUBSYSTEM:CONSOLE /ENTRY:main /NODEFAULTLIB /OUT:hello.exe
$ cc -no-pie hello.o -o hello
```

(the first needs a 64-bit `msvcrt.lib` import library; the second is for a 32-bit object, `-t windows-x86`).

### `--emit exe`: the program (default)

Generates, assembles and links.

## Running the program: `--run`

`--run` builds the program, runs it in the same console, and exits with **the program's** exit
code. A Sulfur `main` declared `-> int` sets it:

```console
> type code.sf
fn main() -> int {
    return 3;
}
> sulfur-lang code.sf --run
built code.exe (windows-x64, masm backend, msvc linker)
> echo %ERRORLEVEL%
3
```

`--run` can't be combined with `--emit asm` or `--emit obj`, or with a target this machine can't
run (`error: --run can't run a linux-x64 program on this machine; build it here and run it there`).

## Seeing what happens: `--verbose`

`-v` prints the parsed program (IR), the generated assembly and the exact tools used, to stderr:

```console
> sulfur-lang hello.sf -b nasm -v
--------------- IR ---------------
[Function { name: "square", ... }]
--------------- NASM (windows-x64) ---------------
bits 64
default rel
...
assembler: C:\Users\you\AppData\Local\bin\NASM\nasm.exe
linker: msvc (C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\link.exe)
built hello.exe (windows-x64, nasm backend, msvc linker)
```

## Using specific tools: `--assembler`, `--linker-path`

Tools are found automatically (see [where tools are looked for](backends-and-linkers.md#where-tools-are-found)).
To use a particular one, point at it:

```console
> sulfur-lang hello.sf -b masm --assembler "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x86\ml.exe" -l msvc
> sulfur-lang hello.sf -b nasm -l lld --linker-path D:\llvm\bin\lld-link.exe
$ sulfur-lang hello.sf --linker-path /usr/bin/clang
```

For `msvc` and `lld`, the librarian (`lib.exe` / `llvm-lib.exe`) is taken from the same folder as the
linker; for `masm`, the import libraries from the `lib` folder next to its `bin`.
The same can be set for every build with environment variables:

| Variable | Meaning |
|---|---|
| `SULFUR_ML`, `SULFUR_ML64` | path of MASM's `ml.exe` / `ml64.exe` |
| `SULFUR_NASM`, `SULFUR_FASM` | path of the NASM or FASM assembler |
| `SULFUR_MASM32` | the MASM32 folder (default `C:\masm32`), for the `masm` linker |
| `SULFUR_MSVC` | Visual Studio's tools folder (the one with `link.exe` and `lib.exe`) |
| `SULFUR_LLVM` | LLVM's `bin` folder (default `C:\Program Files\LLVM\bin`) |
| `SULFUR_GOLINK` | path of `GoLink.exe` |
| `SULFUR_LINK_CC`, `CC` | the C compiler the `cc` linker runs (default `cc`, then `gcc`, `clang`) |
| `SULFUR_TOOLS_DIR` | where `--setup` installs (default `%LOCALAPPDATA%\sulfur\tools`, or `~/.local/share/sulfur/tools`) |

## Errors and exit codes

| Exit code | Meaning |
|---|---|
| `0` | success |
| `1` | the build failed: unreadable file, compile error, assembler or linker error |
| `2` | bad arguments (the usage text is printed too) |
| anything | with `--run`, the program's own exit code |

Mistakes in the program are shown with the file, line and column, the source line and a hint,
like Rust's compiler shows them; one run reports all of them. Nothing is written. See
[Error messages](errors.md).

```console
> sulfur-lang sum.sf
error: cannot find variable `totl` in this scope
 --> sum.sf:8:24
  |
8 |     print("sum: {}
", totl);
  |                        ^^^^ not found in this scope
  |
  = help: a variable with a similar name exists: `total`

error: could not compile `sum.sf` due to 1 previous error
```

Other errors are one line, prefixed with `error:`:

```console
> sulfur-lang nope.sf
error: cannot read nope.sf: The system cannot find the file specified. (os error 2)

> sulfur-lang hello.sf -t linux -b masm
error: the masm backend only targets Windows; for linux-x64 use nasm or fasm

usage: sulfur-lang [options] [FILE]
...
```

If a tool is missing, the error says where it looked and how to install it, e.g.
`... was not found (looked in: ...); install it with 'sulfur-lang --setup nasm', or set SULFUR_NASM`.

## Recipes

| Goal | Command |
|---|---|
| Build and run | `sulfur-lang prog.sf --run` |
| 32-bit Windows | `sulfur-lang prog.sf -t windows-x86 --run` |
| Smallest Windows toolchain: FASM only | `sulfur-lang prog.sf -b fasm` |
| No Visual Studio, 64-bit | `sulfur-lang prog.sf -b nasm -l lld` (or `-l golink`), or `-b fasm` |
| Only MASM32 installed | `sulfur-lang prog.sf -t windows-x86` (MASM32 is 32-bit) |
| Linux, 32-bit | `sulfur-lang prog.sf -t linux-x86 --run` (needs `gcc-multilib`) |
| An object for another system | `sulfur-lang prog.sf -t macos-x64 --emit obj` |
| Read the generated assembly | `sulfur-lang prog.sf --emit asm -t linux-x64 -b fasm` |
| Inside the repository | `cargo run -- prog.sf --run` (old behaviour: `cargo run -- --run --verbose`) |
