# Sulfur documentation

How to build, run and test Sulfur programs with the `sulfur-lang` compiler.

| Guide | What's in it |
|---|---|
| [Getting started](getting-started.md) | Install the compiler and its tools, then build and run a first program |
| [Command line](cli.md) | Every `sulfur-lang` option, with examples and real output |
| [Backends and linkers](backends-and-linkers.md) | MASM, NASM and FASM; the `masm`, `msvc`, `lld`, `golink` and `direct` linkers; defaults; where tools are found |
| [Installing tools (`--setup`)](setup.md) | What `--setup` downloads, from where, how it is verified and where it goes |
| [Testing](testing.md) | The test suite: comparison against C, random programs, CLI and README checks |

The language itself is shown by example in the [main README](../README.md).

## In one minute

```console
> cargo install --path .           # puts sulfur-lang on PATH
> sulfur-lang --setup              # installs MASM32, NASM and FASM if they're missing
> sulfur-lang hello.sf --run       # build hello.exe with MASM, then run it
> sulfur-lang hello.sf -b fasm     # same program, built with FASM
```
