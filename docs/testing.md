# Testing

The test suite checks Sulfur against **C**: the same program is written in both languages, the C
version is compiled with a real C compiler and run, and the Sulfur version must print exactly the same
thing with every backend. Expected output never comes from hand-written expectations.

```console
> cargo test                                   # everything (about a minute)
> cargo test --test cases                      # hand-written programs vs their C twins
> cargo test --test fuzz                       # 60 random programs vs C
> cargo test --test readme                     # every example in README.md and docs/ prints its output
> cargo test --test cli                        # the sulfur-lang command line, every backend x linker
> cargo test --test cli -- --ignored           # also: real --setup downloads (network)
```

## What you need

Everything [the backends need](getting-started.md#1-what-you-need) (MASM32, NASM and FASM), plus a
C compiler on `PATH`: `gcc` by default (Cygwin, MSYS2 or MinGW all work); set `SULFUR_CC` to use
another one, e.g. `clang`. The C side is compiled with `-fwrapv`, so integer overflow wraps the way
it does in Sulfur's 32-bit code.

## The suites

| Suite | What it checks |
|---|---|
| `tests/cases.rs` | every `tests/cases/<name>.sf` against its C twin `<name>.c`, on every backend |
| `tests/fuzz.rs` | random programs (helper functions with loops, early returns and recursion; heap arrays; nested `if`/`while`), generated from a seed in both languages |
| `tests/readme.rs` | every ```` ```c ```` example in `README.md` and `docs/*.md` is followed by a ```` ```bash ```` block with its output, and prints it on every backend |
| `tests/cli.rs` | the command line: every backend × linker combination that is installed, `--emit`, `-o`, `--run` exit codes, error messages, `--setup` |
| `tests/masm32.rs` | MASM-specific checks of the generated assembly |
| unit tests | argument parsing, SHA-256, setup targets and checksum refusal |

The differential suites run each backend with its default linker (`masm+masm`, `nasm+<first
installed>`, `fasm+direct`); `tests/cli.rs` covers the other linkers. Every program runs with a
10-second timeout, and a crash or non-zero exit counts as a failure, so a broken compiler fails the
tests instead of hanging them.

## Adding a test

Put `name.sf` and an equivalent `name.c` in `tests/cases/`:

- end every C `printf` with `\n`: Sulfur's `print` adds a newline when the format doesn't end with one;
- Sulfur `int` is 32-bit and pointers are 4 bytes; if the C build is 64-bit, don't print pointer sizes.

## Known bugs: `xfail`

A known bug is recorded by adding a line to the `.sf` file:

```text
// xfail: `&&` and `||` share one precedence level (C: `&&` binds tighter)
```

The case must then still differ from C on every backend. When a fix makes it match, the suite fails
and asks you to remove the line, so fixed bugs are noticed and stay fixed. List the open ones with
`dir tests\cases\xfail_*.sf` (or `cargo test --test cases -- --nocapture`, which prints how each one fails).

## Random programs

```console
> set "SULFUR_FUZZ_COUNT=2000" && cargo test --test fuzz    # a longer run (cmd)
> set "SULFUR_FUZZ_SEED=17" && cargo test --test fuzz       # reproduce one program
PS> $env:SULFUR_FUZZ_SEED=17; cargo test --test fuzz        # the same in PowerShell
```

Each seed always generates the same program. A failing seed's Sulfur and C sources are kept in
`target\tmp\fuzz\<seed>\` for inspection. Use `SULFUR_FUZZ_START` to start from another seed.
