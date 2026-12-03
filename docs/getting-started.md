# Getting started

## 1. What you need

- **Windows** (the compiler targets 32-bit x86 Windows console programs; they run on 64-bit Windows too).
- **Rust** (`cargo`), to build the compiler: <https://rustup.rs>.
- **The tools for at least one backend.** Sulfur writes assembly; an assembler and (usually) a linker turn it into a `.exe`:

  | Backend | You need | Installed by |
  |---|---|---|
  | `masm` (default) | the MASM32 SDK (`ml.exe`, `link.exe`, import libraries) | `sulfur-lang --setup masm` |
  | `nasm` | NASM, plus any supported linker (MASM32's, Visual Studio's, LLVM's or GoLink) | `sulfur-lang --setup nasm` (adds GoLink if you have no linker) |
  | `fasm` | FASM only; it writes the `.exe` itself | `sulfur-lang --setup fasm` |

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

Anything missing is downloaded from its official site, checked against a pinned SHA-256 and installed;
tools you already have are left alone. Install a single backend with `--setup masm`, `--setup nasm`
or `--setup fasm`. Details: [Installing tools](setup.md).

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
built hello.exe (masm backend, masm linker)
1 squared is 1
2 squared is 4
3 squared is 9
```

That made three files next to each other:

| File | What it is |
|---|---|
| `hello.asm` | the assembly Sulfur generated (MASM syntax here) |
| `hello.obj` | the object file the assembler made from it |
| `hello.exe` | the program, linked against `msvcrt.dll` |

Run `hello.exe` again any time without rebuilding. Status lines such as `built hello.exe ...` go to
stderr, so `sulfur-lang hello.sf --run > out.txt` captures only the program's own output.

## 5. Try the other backends

```console
> sulfur-lang hello.sf -b nasm --run
built hello.exe (nasm backend, masm linker)
1 squared is 1
2 squared is 4
3 squared is 9

> sulfur-lang hello.sf -b fasm --run
built hello.exe (fasm backend, direct: no linker)
1 squared is 1
2 squared is 4
3 squared is 9
```

All backends share one code generator, so a program behaves the same whichever you pick.

## Next

- [Command line](cli.md): output names, `--emit asm` to read the generated assembly, linkers, exit codes.
- [Backends and linkers](backends-and-linkers.md): how the pieces fit together and how to pick them.
