# Targets: Windows, Linux and macOS

`surf` builds programs for five targets. Pick one with `-t`/`--target`; the default is the
machine you're on, 64-bit (32-bit only on a 32-bit Windows installation).

| Target | Runs on | Code | File format | Backends |
|---|---|---|---|---|
| `windows-x64` (default on Windows) | 64-bit Windows | 64-bit, Microsoft x64 ABI | PE / COFF | masm, nasm, fasm |
| `windows-x86` | Windows | 32-bit x86, cdecl | PE / COFF | masm, nasm, fasm |
| `linux-x86` | Linux with 32-bit libraries | 32-bit x86, System V i386 | ELF32 | nasm, fasm |
| `linux-x64` (default on Linux) | Linux | 64-bit, System V AMD64 | ELF64 | nasm, fasm |
| `macos-x64` (default on macOS) | Intel Macs, and Apple Silicon through Rosetta 2 | 64-bit, System V AMD64 | Mach-O 64 | nasm |

Aliases: `win32`/`windows`, `win64`, `linux32`, `linux64`/`linux`, `macos`/`darwin`/`osx`.

Why some combinations are missing:

- **MASM** is a Microsoft tool; it only makes Windows objects.
- **FASM** can't write macOS (Mach-O) files.
- **macOS** has no 32-bit target: it stopped running 32-bit programs in 2019 (Catalina).
- **Apple Silicon** (M1 and later) runs the x86-64 programs through Rosetta 2, which macOS installs on
  first use (or `softwareupdate --install-rosetta`). A native ARM64 backend may come later.

## What you need on each system

| System | Compiler | Assembler | Linking |
|---|---|---|---|
| Windows | Rust | 64-bit MASM: built in; MASM32 or Visual Studio (32-bit MASM), NASM, FASM (`surf --setup`) | 64-bit: built in; Visual Studio's or MASM32's linker, LLVM, GoLink, or FASM itself |
| Linux | Rust | 64-bit: built in; else `sudo apt install nasm fasm` (or your distribution's equivalent) | 64-bit: built in; else the system C compiler: `sudo apt install gcc`; for `linux-x86` also `gcc-multilib` |
| macOS | Rust | `brew install nasm` | the Xcode command line tools: `xcode-select --install` |

On macOS, and on Linux where the compiler doesn't make the program itself (32-bit programs, and those that use
[more of C's library](backends-and-linkers.md#built-in-64-bit-linux) than Surf has of its own), programs are
linked with the system C compiler driver (the `cc` linker), which also links the C library that `print` and
`malloc` come from.

## Examples

```console
# on Linux
$ surf hello.sf --run                  # linux-x64, made by Surf alone
$ surf hello.sf -b nasm --run          # linux-x64 with NASM
$ surf hello.sf -b fasm --run          # linux-x64 with FASM
$ surf hello.sf -t linux-x86 --run     # 32-bit (needs gcc-multilib)

# on macOS
$ surf hello.sf --run                  # macos-x64 with NASM

# on Windows
> surf hello.sf --run                  # windows-x64 with MASM
built hello.exe (windows-x64, masm backend, surf linker)
1 squared is 1
2 squared is 4
3 squared is 9
> surf hello.sf -t windows-x86 --run   # 32-bit
built hello.exe (windows-x86, masm backend, masm linker)
...
```

On Linux and macOS the program is named after the source file without an extension (`hello`), and
the object file is `hello.o`.

## Building for another system

Programs for 64-bit Linux can be built on any system, but those that need more of C's library than Surf has of its
own: `surf hello.sf -t linux-x64` makes `hello`, ready to copy there. Assembly and object files can be made for any
target on any machine; only linking (the others) and running need the target system:

```console
> surf hello.sf -t linux-x64 --emit obj
wrote hello.o (nasm object for linux-x64)
> surf hello.sf -t macos-x64 --emit obj
wrote hello.o (nasm object for macos-x64)
> surf hello.sf -t linux-x64 --run
error: --run can't run a linux-x64 program on this machine; build it here and run it there
```

Copy the `.o` to the target system and link it there:

```console
$ cc -no-pie hello.o -o hello                 # linux-x64
$ cc -m32 -no-pie hello.o -o hello            # linux-x86
$ cc -arch x86_64 hello.o -o hello            # macos-x64
```

## How 64-bit code works

On 32-bit targets ints and pointers are both 4 bytes. On 64-bit targets:

- **Ints stay 32-bit.** Arithmetic is done on 32 bits and sign-extended, so `2147483647 + 1` wraps to
  `-2147483648` on every target, and `malloc(n * 4)` arrays of ints work everywhere.
- **Pointers are 64-bit.** The compiler knows which values are pointers, and what they point to, from
  their [types](guide/types.md#types): written ones (`p: **int`, `int* q`), and for variables declared
  without one, from how values are made and used (`&x`, `malloc(...)`, `*p` and `p[i]`, stores
  through pointers, values passed to and returned from functions). So `(*pp)[0]` loads an 8-byte
  pointer and then a 4-byte int, and `p + 1` steps 8 bytes for a pointer to pointers but 4 for a
  pointer to ints.
- `sizeof(string)` (a pointer) is 4 on 32-bit targets and 8 on 64-bit ones; `sizeof(int)` is 4 and
  `sizeof(float)` 8 everywhere.
- **Floats** are doubles (an `f32` is stored in 4 bytes and rounded to that precision after each
  operation, as C does). 64-bit targets compute with SSE2; 32-bit ones with the x87 FPU, which
  MASM32's assembler knows (it has no SSE2), set to 53-bit precision so results are the same.
  Floats are turned into text by Surf's runtime, not by the C library, so `{}`, `{:.2}`,
  `%.2f` and `%e` print the same digits everywhere (Windows' C runtime rounds `%.0f` of 2.5 to 3,
  where the others give 2).

The same test suite runs on every target and checks each against C, so a program prints the same
thing whichever target builds it.

## Big blocks of memory on Linux

Linux gives a program its memory in pages of 4 KB, and pages of 2 MB only where it asks. A Surf program for
Linux asks for each block of 4 MB or more that a list, a map, a set or a sort takes: there are far fewer
pages for the system to hand out and for the CPU to look up, so a program that sorts or looks things up
in tens of megabytes is often a fifth to a half quicker. (Up to 2 MB of a list's room that isn't used yet may be held for it.)
A system that has no such pages, or has them switched off, gives the usual ones.

## Text on a Windows console

Strings and characters are UTF-8, but a Windows console reads a program's output in its code page,
an old one by default (437 in the US), where `é` would show as `├⌐`. So on Windows, a program that
may print text beyond ASCII (a string or character that isn't ASCII, a `char` value, or text read
with `getchar`, `fgets`, `scanf` and the like; not keys read with `_getch`) has `main` switch the console to UTF-8 as
it starts, and a function registered with `atexit` writes out everything
printed and switches the console back to the code page it had, however the program ends (a
division by zero included). Text beyond ASCII shows correctly in any console without
`chcp 65001`, and the shell is left as it was. Output sent to a file or a pipe is UTF-8 either way:
a program that only prints ASCII prints the same bytes, and leaves the console alone.
`tests/console.rs` checks this on a real console for every Windows target, backend and linker.

## Continuous integration

`.github/workflows/ci.yml` runs the whole test suite on every push, on Windows (`windows-x86`,
`windows-x64`), Linux (`linux-x86`, `linux-x64`) and macOS (`macos-x64` through Rosetta 2).
