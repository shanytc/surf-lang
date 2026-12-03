# Command line

```text
usage: sulfur-lang [options] [FILE]
       sulfur-lang --setup [all|masm|nasm|fasm|golink|llvm] [--force]
```

`sulfur-lang FILE` compiles a Sulfur program to a Windows executable: it generates assembly for the
chosen backend, assembles it, and links it. Options can come in any order.

## Options at a glance

| Option | Default | What it does |
|---|---|---|
| `FILE` | `src/main.sf` | the program to compile |
| `-b`, `--backend <masm\|nasm\|fasm>` | `masm` | which assembler's syntax to generate (and which assembler to run) |
| `-l`, `--linker <masm\|direct\|msvc\|lld\|golink>` | the backend's own toolchain | how the `.exe` is made; see [Linkers](#choosing-a-linker--l) |
| `-o`, `--output <path>` | `FILE`'s name, in the current directory | where the result goes |
| `--emit <asm\|obj\|exe>` | `exe` | stop after generating assembly, after assembling, or build the program |
| `-r`, `--run` | off | run the program after building it, and exit with its exit code |
| `-v`, `--verbose` | off | print the IR, the generated assembly and the tools used |
| `--assembler <path>` | found automatically | use this assembler executable |
| `--linker-path <path>` | found automatically | use this linker executable |
| `--setup [target]` | `all` | download and install tools, then exit; see [Installing tools](setup.md) |
| `--force` | off | with `--setup`: reinstall even if already installed |
| `-h`, `--help` | | print the usage text |

Options that take a value accept both `--backend nasm` and `--backend=nasm`. Names are
case-insensitive (`-b NASM` works), and `masm32` is accepted as a spelling of `masm`.

## Input and output files

- With no `FILE`, the compiler builds `src/main.sf`.
- The output is named after the input and written to the **current directory**:
  `sulfur-lang src\demo.sf` makes `demo.exe` here.
- Intermediate files are kept next to the output, with the same name: `demo.asm` (always) and
  `demo.obj` (when a linker is used). They are useful for looking at what the compiler did.
- `-o` picks the output path; folders are created as needed:

```console
> sulfur-lang hello.sf -o build/hello.exe
built build/hello.exe (masm backend, masm linker)
> dir /b build
hello.asm
hello.exe
hello.obj
```

`-o` can't name a file the build would overwrite with an intermediate, e.g.
`-o hello.asm` while building an `.exe` (use `--emit asm` for that).

## Choosing a backend: `-b`

```console
> sulfur-lang hello.sf -b masm     # MASM (ml.exe), the default
> sulfur-lang hello.sf -b nasm     # NASM
> sulfur-lang hello.sf -b fasm     # FASM
```

All three backends share one code generator, so they compile every program the same way; only
the assembly syntax differs. [Backends and linkers](backends-and-linkers.md) shows the differences.

## Choosing a linker: `-l`

By default each backend uses its own toolchain:

| Backend | Default linker |
|---|---|
| `masm` | `masm`: MASM32's `link.exe` |
| `fasm` | `direct`: FASM writes the `.exe` itself, no linker |
| `nasm` | NASM ships no linker; the first installed of `masm`, `msvc`, `golink`, `lld` |

Any backend can use any linker (`direct` is FASM only):

```console
> sulfur-lang hello.sf -b nasm -l lld --run
built hello.exe (nasm backend, lld linker)
1 squared is 1
2 squared is 4
3 squared is 9

> sulfur-lang hello.sf -b masm -l msvc --run
built hello.exe (masm backend, msvc linker)
...

> sulfur-lang hello.sf -b fasm -l masm --run
built hello.exe (fasm backend, masm linker)
...
```

| Linker | Tool | Notes |
|---|---|---|
| `masm` | MASM32's `link.exe` | uses MASM32's import libraries |
| `msvc` | Visual Studio's x86 `link.exe` | import libraries are generated with Visual Studio's `lib.exe` |
| `lld` | LLVM's `lld-link.exe` | import libraries are generated with `llvm-lib.exe`; no MASM32 needed |
| `golink` | GoLink | links straight against the DLLs; no import libraries |
| `direct` | none | FASM assembles straight to a PE executable |

## What to produce: `--emit`

### `--emit asm`: just the assembly

Nothing is assembled, so no tools are needed:

```console
> sulfur-lang hello.sf --emit asm -b nasm -o hello_nasm.asm
wrote hello_nasm.asm (nasm assembly)
```

The start of that file:

```nasm
bits 32

extern _printf
global _main

section .data
lit0 db "%d squared is %d",13,10,0

section .text
_sf_square:
    push ebp
    mov ebp, esp
    ...
```

With FASM, the assembly matches the linker you'd use: with the default (`direct`) it is a complete
program you can assemble yourself with `fasm hello.asm hello.exe`; with `-l masm` (or any other
linker) it is an object-file source (`format MS COFF`).

### `--emit obj`: an object file

```console
> sulfur-lang hello.sf --emit obj -b fasm
wrote hello.obj (fasm object)
```

Every backend produces the same kind of object (32-bit COFF, entry point `main`, calling
`msvcrt.dll`), so you can link it yourself with any linker, for example:

```console
> C:\masm32\bin\link.exe /nologo hello.obj C:\masm32\lib\msvcrt.lib /SUBSYSTEM:CONSOLE /ENTRY:main /NODEFAULTLIB /OUT:hello.exe
```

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
built code.exe (masm backend, masm linker)
> echo %ERRORLEVEL%
3
```

`--run` can't be combined with `--emit asm` or `--emit obj`.

## Seeing what happens: `--verbose`

`-v` prints the parsed program (IR), the generated assembly and the exact tools used, to stderr:

```console
> sulfur-lang hello.sf -b nasm -v
--------------- IR ---------------
[Function { name: "square", ... }]
--------------- NASM ---------------
bits 32
...
assembler: C:\Users\you\AppData\Local\bin\NASM\nasm.exe
linker: masm (C:\masm32\bin\link.exe)
built hello.exe (nasm backend, masm linker)
```

## Using specific tools: `--assembler`, `--linker-path`

Tools are found automatically (see [where tools are looked for](backends-and-linkers.md#where-tools-are-found)).
To use a particular one, point at it:

```console
> sulfur-lang hello.sf -b masm --assembler "C:\Program Files\Microsoft Visual Studio\2022\Professional\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x86\ml.exe" -l msvc
> sulfur-lang hello.sf -b nasm -l lld --linker-path D:\llvm\bin\lld-link.exe
```

For `msvc` and `lld`, the librarian (`lib.exe` / `llvm-lib.exe`) is taken from the same folder as the
linker; for `masm`, the import libraries from the `lib` folder next to its `bin`.
The same can be set for every build with environment variables:

| Variable | Meaning |
|---|---|
| `SULFUR_ML`, `SULFUR_NASM`, `SULFUR_FASM` | path of the MASM, NASM or FASM assembler |
| `SULFUR_MASM32` | the MASM32 folder (default `C:\masm32`), for the `masm` linker |
| `SULFUR_MSVC` | Visual Studio's x86 tools folder (the one with `link.exe` and `lib.exe`) |
| `SULFUR_LLVM` | LLVM's `bin` folder (default `C:\Program Files\LLVM\bin`) |
| `SULFUR_GOLINK` | path of `GoLink.exe` |
| `SULFUR_TOOLS_DIR` | where `--setup` installs (default `%LOCALAPPDATA%\sulfur\tools`) |

## Errors and exit codes

| Exit code | Meaning |
|---|---|
| `0` | success |
| `1` | the build failed: unreadable file, compile error, assembler or linker error |
| `2` | bad arguments (the usage text is printed too) |
| anything | with `--run`, the program's own exit code |

Errors are one line, prefixed with `error:`:

```console
> sulfur-lang broken.sf
error: Variable 'main_y_var' hasn't been declared!

> sulfur-lang nope.sf
error: cannot read nope.sf: The system cannot find the file specified. (os error 2)

> sulfur-lang hello.sf -b nasm -l direct
error: the direct linker doesn't work with the nasm backend (only FASM can write an executable itself)

usage: sulfur-lang [options] [FILE]
...
```

If a tool is missing, the error says where it looked and how to install it, e.g.
`... was not found (looked in: ...); install it with 'sulfur-lang --setup nasm' or set SULFUR_NASM`.

## Recipes

| Goal | Command |
|---|---|
| Build and run | `sulfur-lang prog.sf --run` |
| Smallest toolchain: FASM only | `sulfur-lang prog.sf -b fasm` |
| No MASM32 at all, with NASM | `sulfur-lang prog.sf -b nasm -l lld` (or `-l golink`, or `-l msvc`) |
| Only Visual Studio installed | `sulfur-lang prog.sf -b masm -l msvc` (MASM found in Visual Studio) |
| Read the generated assembly | `sulfur-lang prog.sf --emit asm -b fasm` |
| Compare backends | `sulfur-lang prog.sf -b nasm -o nasm/prog.exe` and `-b fasm -o fasm/prog.exe` |
| Inside the repository | `cargo run -- prog.sf --run` (old behaviour: `cargo run -- --run --verbose`) |
