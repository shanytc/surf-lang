# Testing

The test suite checks Surf against **C**: the same program is written in both languages, the C
version is compiled with a real C compiler and run, and the Surf version must print exactly the
same thing on every target and backend this machine can run. Expected output never comes from
hand-written expectations.

```console
> cargo test                          # everything (a couple of minutes)
> cargo test --test cases             # hand-written programs vs their C twins
> cargo test --test fuzz              # 60 random programs vs C
> cargo test --test readme            # every example in README.md and docs/ prints its output
> cargo test --test cli               # the surf command line, every target x backend x linker
> cargo test --test cli -- --ignored  # also: real --setup downloads (network)
```

## What runs where

Each program is built in every configuration (target × backend, with the backend's default linker)
that can run on the machine:

| Machine | Configurations |
|---|---|
| Windows | `windows-x86` and `windows-x64`, each with `masm`, `nasm` and `fasm` |
| Linux | `linux-x86` and `linux-x64`, each with `nasm` and `fasm` |
| macOS | `macos-x64` with `nasm` |

Each is built at every level that makes its code another way: unoptimized (`-O0`), at the
default level (`-O2`) and, on 64-bit targets, at `-O1`, `-O3` and `-Os` (see
[Optimizing](optimizing.md)), so optimizing can't change what a program does: the
cases, the fuzzer's programs, the guide's examples and Snake all run at each level, and so do
the programs that must stop with an error (an index out of range, a division by zero); every
case and Snake also assemble at each level for the targets the machine can't run. On 64-bit
targets everything also runs at `-O3` with SSE2 alone and with each wider `--cpu` (`avx2`, `avx512`)
the machine's processor has, since loops are done in vector registers that wide; every case whose
loops ask for AVX2 as it runs also runs as it would on a processor without it; each case is assembled with the
ones it hasn't, and a program built for one of those must stop as it starts, saying so
(`tests/cli.rs`). What can't be
run is checked as far as it can be without running it: in every 64-bit target's code, each
function gives the stack back as it found it and keeps it aligned where it calls
(`tests/cases.rs`).

Configurations whose tools aren't installed are skipped with a note (`note: skipping ...`); set
`SURF_REQUIRE_ALL=1` to make that a failure instead, as CI does. `tests/cli.rs` also tries every
other linker that's installed, and on every machine assembles objects for **all** targets (Linux and
macOS ones included) and checks their file headers.

The tests build and run their programs on every processor at once; `SURF_TEST_THREADS=4 cargo test`
keeps them to four.

## Continuous integration

`.github/workflows/ci.yml` runs `cargo test` on every push and pull request, on GitHub's Windows,
Linux and macOS runners:

- **Windows:** Visual Studio's MASM and linkers, NASM (Chocolatey), FASM (`--setup fasm`), LLVM.
- **Linux:** `nasm`, `fasm`, `gcc-multilib` and `valgrind` from apt; both 32- and 64-bit targets.
- **macOS:** `nasm` from Homebrew; the x86-64 programs run through Rosetta 2 on Apple Silicon.

## What you need

Everything [the targets need](targets.md#what-you-need-on-each-system), plus a C compiler: `gcc` on
Windows (Cygwin, MSYS2 or MinGW all work) and `cc` elsewhere; set `SURF_CC` to use another one,
e.g. `clang`. The C side is compiled with `-fwrapv`, so integer overflow wraps the way it does in
Surf's 32-bit ints.

On Windows, where MinGW-w64's gcc is installed too (MSYS2's, in `C:\msys64\ucrt64` or
`C:\msys64\mingw64`, or the one `SURF_MINGW` names), each C program is also made with that one and
must print the same as with the first: Cygwin's gcc compiles a program's POSIX code, MinGW's its
`_WIN32` code, as Surf does. `SURF_MINGW=` (empty) leaves it out.
[`scripts/compare.py`](../scripts/compare.py) measures both gccs too, and takes the better of the
two for each of gcc's numbers.

## The suites

| Suite | What it checks |
|---|---|
| `tests/cases.rs` | every `tests/cases/<name>.sf` against its C twin `<name>.c` (or, for a program of several files, `tests/cases/<name>/main.sf` against `main.c`), in every configuration; and every case assembled for the targets this machine can't run, with each installed assembler, so code that only CI would build still assembles |
| `tests/fuzz.rs` | random programs (helper functions with early returns and recursion; arrays from `malloc` or of a fixed size in C's, Rust's or Go's style, their indexes checked; a struct copied, compared, printed, passed to functions and changed by methods, declared in each struct style or as a class in C++'s, Java's, TypeScript's or Python's (indented) style, or made from another class; nested `if`s; loops in every style, with `break`/`continue` to labelled outer loops; `++`/`--`; block-local variables hiding outer ones; variables, parameters and functions declared in every style: `let`, `auto`, `int x`, `let x: int`, `x: int`, `fn f(a: int) -> int`, `int f(int a)`; integer division as `div` and `~/`; conversions to bytes and characters; floats printed as Python prints them, checked against a C `repr()` built on the C library's exact `printf` and `strtod`), generated from a seed in both languages |
| `tests/examples.rs` | the programs in `examples/`: Snake builds as a game in every configuration (and assembles for the other targets), and its demo (`-D DEMO`) prints exactly what `snake.c`'s demo does, for both of its Surf versions (`main.sf`, in every style Surf has, and `plain.sf`, written as `snake.c` is) |
| `tests/demos.rs` | the programs written twice, in C and in Surf as the C is written (`examples/blocks`, `mines`, `words`, `crunch`), and `examples/sorts`, twelve sorts that are a file each in Surf and one file of C: each demo (`-D DEMO`) must print exactly what its C version's does, in every configuration and at every level; each program builds without `DEMO` too, and assembles for the targets this machine can't run |
| `tests/memory.rs` | Linux only, under valgrind: the cases that hold strings (in variables, structs, classes, arrays, globals and the data of enums' values) give back every block they got by the time they end, and none reads or writes memory it doesn't hold, in every 64-bit configuration at every level. (A string freed too late or too early shows in no program's output.) Cases that leave their own `malloc`s unfreed, as their C twins do, are checked for bad reads and writes only; and two C programs with those mistakes check that valgrind reports them |
| `tests/readme.rs` | every ```` ```c ```` example in `README.md`, `docs/*.md` and `docs/guide/*.md` is followed by a ```` ```bash ```` block with its output, and prints it in every configuration |
| `tests/errors.rs` | every `tests/errors/<name>.sf` fails to compile with exactly the errors in `<name>.stderr` |
| `tests/cli.rs` | the command line: every target × backend × linker combination that is installed, objects for every target, `--emit`, `-o`, `--run` exit codes, division by zero stopping a program (exit code 1, the message and its location on stderr), error messages, `--setup` |
| `tests/masm32.rs` | MASM-specific checks of the generated 32-bit assembly (and that `-O2` folds constants away) |
| `tests/console.rs` | Windows only: text beyond ASCII shows correctly on a real console set to code page 437, with every Windows target × backend × linker installed, and the console gets its code page back, also when a division by zero stops the program (the other suites read output through pipes, which a console's code page doesn't affect) |
| unit tests | targets, type inference (written types, `*_`, pointer differences), argument parsing, SHA-256, setup targets and checksum refusal |

Every program runs with a 10-second timeout, and a crash or non-zero exit counts as a failure, so a
broken compiler fails the tests instead of hanging them.

## Adding a test

Put `name.sf` and an equivalent `name.c` in `tests/cases/`:

- end every C `printf` with `\n`: Surf's `print` adds a newline when the format doesn't end with one;
- Surf ints are 32-bit on every target; don't print pointer sizes or addresses, which differ
  between 32- and 64-bit targets.

## Error messages

Each file in `tests/errors/` is a program with one kind of mistake (or several, to show that the
compiler carries on after an error), next to the exact output `surf` must print for it:

```text
tests/errors/undeclared_variable.sf       the program
tests/errors/undeclared_variable.stderr   its errors, as `surf undeclared_variable.sf` prints them
```

After changing a message on purpose, regenerate the `.stderr` files and review the diff:

```console
$ SURF_BLESS=1 cargo test --test errors                  # Linux / macOS
PS> $env:SURF_BLESS=1; cargo test --test errors; Remove-Item Env:SURF_BLESS
```

To add one, write `tests/errors/<name>.sf`, bless, and check the new `.stderr` points at the right
place and says how to fix the mistake.

## Known bugs: `xfail`

A known bug is recorded by adding a line to the `.sf` file:

```text
// xfail: `&&` and `||` share one precedence level (C: `&&` binds tighter)
```

The case must then still differ from C in every configuration. When a fix makes it match, the suite
fails and asks you to remove the line (and the `xfail_` from the file names), so fixed bugs are
noticed and stay fixed. List the open ones
with `dir tests\cases\xfail_*.sf` (or `cargo test --test cases -- --nocapture`, which prints how each
one fails).

## Random programs

```console
> set "SURF_FUZZ_COUNT=2000" && cargo test --test fuzz  # a longer run (cmd)
> set "SURF_FUZZ_SEED=17" && cargo test --test fuzz     # reproduce one program
PS> $env:SURF_FUZZ_SEED=17; cargo test --test fuzz        # the same in PowerShell
$ SURF_FUZZ_SEED=17 cargo test --test fuzz                # Linux / macOS
```

Each seed always generates the same program. A failing seed's Surf and C sources are kept in
`target/tmp/fuzz/<seed>/` for inspection. Use `SURF_FUZZ_START` to start from another seed.
