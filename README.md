<p align="center">
  <img alt="Surf" src="https://github.com/user-attachments/assets/4e7cfd9d-b0b7-4d3e-b99e-743672514e03" />
</p>

<h1 align="center">Surf Programming Language</h1>

<p align="center">
  <b>C's control, Rust's clarity and Python's readability, compiled to small, fast native programs.</b>
</p>

<p align="center">
  <a href="https://github.com/shanytc/surf-lang/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/shanytc/surf-lang/actions/workflows/ci.yml/badge.svg?branch=master" /></a>
</p>

<p align="center">
  <a href="#performance">Performance</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="docs/guide/README.md">Language guide</a> ·
  <a href="docs/examples.md">Examples</a> ·
  <a href="docs/README.md">Documentation</a>
</p>

Surf is a compiled, statically typed language that accepts the spelling you already know. Where C,
Rust and Python write something differently, all of them work, and styles mix freely in one program.
The compiler turns `.sf` files into native programs for Windows, Linux and macOS.

```c
int square(int n) {                   // C
    return n * n;
}

fn main() {
    const limit = 5;                  // read-only
    for i in 1..=limit {              // Rust
        if i % 2 == 1 and i > 1 {     // Python
            print("{} squared is {}", i, square(i));
        }
    }
}
```

```bash
3 squared is 9
5 squared is 25
```

- **Write it your way.** Types, loops, classes, lambdas and collections in the style of C, C++, Rust, Python, JavaScript, TypeScript, Java, C# or Go.
- **Fast and small.** Its own optimizing compiler, measured against [six others](#performance).
- **Checked by default.** A wrong index, a division by zero or a null pointer stops the program and says where.
- **Clear errors.** [Messages](docs/errors.md) with the line, the spot and a hint, as Rust's are.
- **A lot built in.** Big integers, exact decimals, matrices, threads and channels need no packages.
- **Tested against C.** Each language test has a twin in C and must print the same, on Windows, Linux and macOS.

> [!NOTE]
> Surf is a work in progress and still changes. Not there yet: exceptions (`try` / `raise`), networking, ARM processors, and namespaces of their own for files.

## Performance

<!-- rivals:start -->
18 programs, each with a variation on other data, so 36 results for each compiler. Surf against the best of the others in each:

| | Won | Tied | Lost |
|---|---:|---:|---:|
| **Speed** | 33 | 3 | 0 |
| **Memory** | 35 | 1 | 0 |
| **File size** | 36 | 0 | 0 |
| **Build time** | 0 | 0 | 36 |

What each compiler's programs take for every 1.00 that Surf's do (geometric mean; above 1.00, Surf is better):

| | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Speed** | 2.31 | 2.55 | 2.53 | 1.98 | 1.85 | 2.31 | 2.03 |
| **Memory** | 1.35 | 1.29 | 1.40 | 1.39 | 1.30 | 1.28 | 1.35 |
| **File size** | 2.93 | 20.37 | 19.34 | 19.28 | 4.56 | 84.32 | 16.99 |
| **Build time** | 3.63 | 2.84 | 13.62 | 13.49 | 0.41 | 56.14 | 15.71 |

Milliseconds a run takes, the quickest in bold:

| Program | Surf | gcc | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](bench/bytes) | **49** | 170 | 501 | 555 | 56 | 593 | 503 | 554 |
| [fib](bench/fib) | **271** | 357 | 998 | 554 | 555 | 293 | 650 | 565 |
| [intmap](bench/intmap) | **126** | 151 | 158 | 300 | 160 | 160 | 191 | 143 |
| [sort](bench/sort) | **105** | 1,362 | 1,220 | 286 | 198 | 836 | 550 | 175 |
| [strings](bench/strings) | **70** | 324 | 326 | 393 | 393 | 130 | 210 | 124 |
| [wordcount](bench/wordcount) | **137** | 429 | 432 | 612 | 306 | 216 | 215 | 214 |
| [trees](bench/trees) | **97** | 719 | 782 | 781 | 780 | 122 | 307 | 168 |
| [sieve](bench/sieve) | **103** | 123 | 143 | 325 | 324 | 151 | 158 | 171 |
| [mandelbrot](bench/mandelbrot) | **59** | 176 | 184 | 177 | 176 | 175 | 176 | 176 |
| [nbody](bench/nbody) | **162** | 262 | 281 | 270 | 270 | 239 | 165 | 260 |
| [heapsort](bench/heapsort) | **309** | 425 | 394 | 430 | 426 | 484 | 395 | 452 |
| [sum](bench/sum) | **310** | 559 | 363 | 346 | 333 | 362 | 2,180 | 381 |
| [text](bench/text) | **99** | 155 | 186 | 399 | 254 | 166 | 169 | 160 |
| [records](bench/records) | **84** | 248 | 246 | 248 | 253 | 182 | 287 | 248 |
| [queues](bench/queues) | **62** | 65 | 68 | 71 | 71 | 67 | 79 | 88 |
| [algorithms](bench/algorithms) | **263** | 854 | 948 | 441 | 394 | 593 | 667 | 937 |
| [random](bench/random) | **227** | 403 | 491 | 342 | 271 | 429 | 332 | 469 |
| [hello](bench/hello) | **8** | 9 | 9 | 9 | 9 | **8** | **8** | 9 |

Flags: Surf `-O2`, gcc `-O2`, MSVC `/O2`, Rust `2`, FTLC `-O3`, Zig `ReleaseFast`, Blood `--opt=2`, for the same kind of CPU (SSE2). Each number is the median of 5 runs on one core of the same machine (64-bit Windows); build times are the quickest of three clean builds (Zig and Blood: one). Rust+ is Rust with what a Rust programmer would change for speed.
<!-- rivals:end -->

**[All the numbers](docs/benchmarks.md)**: every variation, memory, file sizes and build times, larger
programs against gcc, and how to measure on your own machine.

## Getting started

The compiler is built with [Rust](https://rustup.rs):

```console
> cargo install --path .        # put surf on PATH
> surf --setup                  # install the assemblers this system supports
> surf hello.sf --run           # build a 64-bit program for this machine and run it
```

The default is `-O2`; `-Os` makes the smallest program and `--emit asm` shows the assembly. The
[getting started guide](docs/getting-started.md) has the details for each system, and the
[command line reference](docs/cli.md) every option.

## The language

The [language guide](docs/guide/README.md) shows each feature by example, with what it prints.

| | |
|---|---|
| **Types** | [written or worked out](docs/guide/types.md#types), [whole numbers of every size](docs/guide/types.md#bools-and-whole-numbers-of-every-size) up to 128 bits, [floats](docs/guide/types.md#floats), [characters and bytes](docs/guide/types.md#characters-and-bytes), [strings](docs/guide/types.md#strings), [aliases and new types](docs/guide/types.md#type-aliases-and-new-types) |
| **Exact numbers** | [big integers](docs/guide/types.md#big-integers), [decimals](docs/guide/types.md#decimals), [fractions](docs/guide/types.md#fractions), [complex numbers](docs/guide/types.md#complex-numbers) |
| **Control flow** | [loops](docs/guide/basics.md#loops) and [ranges](docs/guide/basics.md#ranges), [`match` and `switch`](docs/guide/structs-and-classes.md#match-and-switch) with patterns, [labels and `loop`](docs/guide/basics.md#break-continue-loop-and-do-while), [`defer`](docs/guide/basics.md#defer), [pipes](docs/guide/basics.md#pipes-and-chaining) |
| **Data** | [structs](docs/guide/structs-and-classes.md#structs) and [methods](docs/guide/structs-and-classes.md#methods), [traits and interfaces](docs/guide/structs-and-classes.md#traits-and-interfaces), [enums](docs/guide/structs-and-classes.md#enums) that carry data, [optionals](docs/guide/structs-and-classes.md#nothing-null-and-optionals), [tuples](docs/guide/collections.md#tuples), [classes](docs/guide/structs-and-classes.md#classes) with [inheritance](docs/guide/structs-and-classes.md#inheritance) |
| **Collections** | [arrays](docs/guide/arrays-and-pointers.md#arrays), [lists](docs/guide/collections.md#lists), [maps](docs/guide/collections.md#maps), [sets](docs/guide/collections.md#sets), [queues, stacks and heaps](docs/guide/collections.md#queues-stacks-and-heaps), freed automatically |
| **Functions** | [lambdas and closures](docs/guide/functions.md#functions-as-values-and-lambdas), [generics](docs/guide/functions.md#generics), [macros](docs/guide/programs.md#the-preprocessor-and-macros) |
| **Algorithms** | [C++'s `<algorithm>`](docs/guide/collections.md#cs-algorithms), [sorting in seven languages' styles](docs/guide/collections.md#sorting-in-your-languages-style), [random numbers](docs/guide/collections.md#random-numbers), [bit counting](docs/guide/collections.md#counting-and-turning-bits) |
| **Threads** | [threads](docs/guide/threads.md#threads), [locks and atomics](docs/guide/threads.md#locks-and-atomics), [channels](docs/guide/threads.md#channels), [parallel loops](docs/guide/threads.md#parallel-loops), [data races found while compiling](docs/guide/threads.md#data-races) |
| **Low level** | [pointers](docs/guide/arrays-and-pointers.md#pointers), [SIMD vectors](docs/guide/arrays-and-pointers.md#vectors), [`new` and `delete`](docs/guide/structs-and-classes.md#making-and-freeing-objects), [C's preprocessor](docs/guide/programs.md#the-preprocessor-and-macros), C's library |
| **Mathematics** | [matrices](docs/guide/arrays-and-pointers.md#matrices) and linear algebra, with [numpy's spelling](docs/guide/arrays-and-pointers.md#numpys-way) |
| **Compiler** | [optimizing](docs/optimizing.md) at five levels, only what changed built again (64-bit Windows), 32- and 64-bit code |

## Documentation

| | |
|---|---|
| [Getting started](docs/getting-started.md) | install the compiler and run a first program |
| [Language guide](docs/guide/README.md) | the language by example |
| [Example programs](docs/examples.md) | a game, twelve sorts, graphs and trees |
| [Benchmarks](docs/benchmarks.md) | every measurement, and how it's made |
| [Optimizing](docs/optimizing.md) | what each level does, with the assembly it makes |
| [Command line](docs/cli.md) | every option, output files, exit codes |
| [Error messages](docs/errors.md) | what they look like and what is checked |
| [Targets](docs/targets.md), [backends and linkers](docs/backends-and-linkers.md), [tools](docs/setup.md) | systems, assemblers and what `--setup` installs |
| [Testing](docs/testing.md) | the tests, and how to run them |
