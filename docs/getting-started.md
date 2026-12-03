# Getting started

## 1. What you need

- **Windows, Linux or macOS.** Sulfur builds 64-bit x86 programs by default, 32-bit ones for Windows
  and Linux on request, and 64-bit programs for macOS (Apple Silicon Macs run them through
  Rosetta 2). See [Targets](targets.md).
- **Rust** (`cargo`), to build the compiler: <https://rustup.rs>.
- **The tools for at least one backend.** Sulfur writes assembly; an assembler and (usually) a linker
  turn it into a program:

  | System | You need | Install |
  |---|---|---|
  | Windows, `masm` backend (default) | 64-bit (default): Visual Studio's C++ tools (`ml64`); 32-bit: the MASM32 SDK or Visual Studio | Visual Studio installer; `sulfur-lang --setup masm` for MASM32 |
  | Windows, `nasm` backend | NASM, plus any supported linker (MASM32's, Visual Studio's, LLVM's or GoLink) | `sulfur-lang --setup nasm` (adds GoLink if you have no linker) |
  | Windows, `fasm` backend | FASM only; it writes the `.exe` itself | `sulfur-lang --setup fasm` |
  | Linux | NASM and/or FASM, and a C compiler; for 32-bit programs also the 32-bit C library | `sudo apt install nasm fasm gcc gcc-multilib` (or your distribution's equivalent) |
  | macOS | NASM and the Xcode command line tools | `brew install nasm` and `xcode-select --install` |

  See [Backends and linkers](backends-and-linkers.md) for every combination.

## 2. Build the compiler

From the repository root, either install it on your `PATH`:

```console
> cargo install --path .
> sulfur-lang --help
```

or build it and run it from `target\release`:

```console
> cargo build --release
> target\release\sulfur-lang --help
```

Inside the repository you can also use `cargo run -- <options>`, e.g. `cargo run -- hello.sf --run`.
With no file, `sulfur-lang` compiles `src/main.sf`.

## 3. Install the assemblers

```console
> sulfur-lang --setup
masm: already installed at C:\masm32
nasm: already installed at C:\Users\you\AppData\Local\bin\NASM\nasm.exe
fasm: already installed at C:\fasm\FASM.EXE
```

On Windows, anything missing is downloaded from its official site, checked against a pinned SHA-256
and installed; tools you already have are left alone. Install a single backend with `--setup masm`,
`--setup nasm` or `--setup fasm`. On Linux `--setup` installs FASM itself and tells you the package
manager command for NASM; on macOS it runs `brew install nasm`. Details: [Installing tools](setup.md).

## 4. Your first program

Save this as `hello.sf`:

```c
fn square(x) -> int {
    return x * x;
}

fn main() {
    let i = 1;
    while (i <= 3) {
        print("{} squared is {}\n", i, square(i));
        i += 1;
    }
}
```

```bash
1 squared is 1
2 squared is 4
3 squared is 9
```

Build it and run it:

```console
> sulfur-lang hello.sf --run
built hello.exe (windows-x64, masm backend, msvc linker)
1 squared is 1
2 squared is 4
3 squared is 9
```

That built a 64-bit program, the default. That made three files next to each other:

| File | What it is |
|---|---|
| `hello.asm` | the assembly Sulfur generated (MASM syntax here) |
| `hello.obj` | the object file the assembler made from it (`hello.o` on Linux and macOS) |
| `hello.exe` | the program (`hello` on Linux and macOS) |

Run it again any time without rebuilding. Status lines such as `built hello.exe ...` go to
stderr, so `sulfur-lang hello.sf --run > out.txt` captures only the program's own output.

On Linux and macOS the same command builds a 64-bit program with NASM, linked by the system C
compiler: `built hello (linux-x64, nasm backend, cc linker)`.

## 5. Try the other backends and targets

```console
> sulfur-lang hello.sf -b nasm --run
built hello.exe (windows-x64, nasm backend, msvc linker)
1 squared is 1
2 squared is 4
3 squared is 9

> sulfur-lang hello.sf -b fasm --run
built hello.exe (windows-x64, fasm backend, direct: no linker)
1 squared is 1
2 squared is 4
3 squared is 9

> sulfur-lang hello.sf -t windows-x86 --run
built hello.exe (windows-x86, masm backend, masm linker)
1 squared is 1
2 squared is 4
3 squared is 9
```

All backends share a code generator per word size, so a program behaves the same whichever you pick.

## Next

- [Command line](cli.md): output names, `--emit asm` to read the generated assembly, linkers, exit codes.
- [Error messages](errors.md): what a mistake in your program looks like, and what the compiler checks.
- [Backends and linkers](backends-and-linkers.md): how the pieces fit together and how to pick them.
