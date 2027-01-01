# Surf documentation

How to build, run and test Surf programs with the `surf` compiler, on Windows, Linux and macOS.

| Guide | What's in it |
|---|---|
| [Getting started](getting-started.md) | Install the compiler and its tools, then build and run a first program |
| [Command line](cli.md) | Every `surf` option, with examples and real output |
| [Error messages](errors.md) | How mistakes are reported (file, line, column, the source line, a hint), and what is checked |
| [Targets](targets.md) | Windows, Linux and macOS, 32- and 64-bit; what each needs; building for another system |
| [Backends and linkers](backends-and-linkers.md) | MASM, NASM and FASM; the `masm`, `msvc`, `lld`, `golink`, `direct` and `cc` linkers; defaults; where tools are found |
| [Installing tools (`--setup`)](setup.md) | What `--setup` downloads, from where, how it is verified and where it goes |
| [Language guide](guide/README.md) | The language by example, a page for each part of it |
| [Example programs](examples.md) | A game, algorithms, twelve sorts |
| [Benchmarks](benchmarks.md) | Surf measured against gcc, g++, clang, MSVC, Rust, FTLC, Zig and Blood |
| [Optimizing](optimizing.md) | What each level does, and the code it makes |
| [Testing](testing.md) | The test suite: comparison against C on every target, random programs, CLI and README checks, CI |

The language itself is shown by example in the [language guide](guide/README.md).

## In one minute

```console
> cargo install --path .        # puts surf on PATH
> surf --setup                  # installs the assemblers this system supports
> surf hello.sf --run           # build for this machine and run it
> surf hello.sf -t windows-x86  # 32-bit Windows
> surf hello.sf -b fasm         # same program, built with FASM
```
