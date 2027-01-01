<p align="center">
  <img alt="Surf" src="docs/images/logo.png" width="180" />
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
- **Fast and small.** Its own optimizing compiler, measured against [eight others](#performance).
- **Checked by default.** A wrong index, a division by zero or a null pointer stops the program and says where.
- **Clear errors.** [Messages](docs/errors.md) with the line, the spot and a hint, as Rust's are.
- **A lot built in.** Big integers, exact decimals, matrices, threads and channels need no packages.
- **Tested against C.** Each language test has a twin in C and must print the same, on Windows, Linux and macOS.

> [!NOTE]
> Surf is a work in progress and still changes. Not there yet: exceptions (`try` / `raise`), networking, ARM processors, and namespaces of their own for files.

## Performance

<!-- rivals:start -->
18 programs, each with a variation on other data, so 36 results for each compiler. Surf against the best of the others in each (a difference below 1% is a tie):

| | Won | Tied | Lost |
|---|---:|---:|---:|
| **Speed** | 36 | 0 | 0 |
| **Memory** | 30 | 6 | 0 |
| **File size** | 36 | 0 | 0 |
| **Build time** | 30 | 3 | 3 |

What each compiler's programs take for every 1.00 that Surf's do (geometric mean; above 1.00, Surf is better):

| | gcc | g++ | clang | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Speed** | 2.67 | 2.88 | 2.94 | 2.95 | 2.94 | 2.29 | 2.13 | 2.67 | 2.36 |
| **Memory** | 1.35 | 1.35 | 1.30 | 1.30 | 1.41 | 1.39 | 1.31 | 1.28 | 1.35 |
| **File size** | 3.36 | 3.36 | 23.27 | 23.43 | 22.25 | 22.17 | 5.25 | 96.98 | 19.54 |
| **Build time** | 11.67 | 13.91 | 11.01 | 9.20 | 44.07 | 43.51 | 1.32 | 183.18 | 52.88 |

Milliseconds a run takes, the quickest in bold:

| Program | Surf | gcc | g++ | clang | MSVC | Rust | Rust+ | FTLC | Zig | Blood |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| [bytes](bench/bytes) | **27** | 178 | 188 | 184 | 526 | 588 | 60 | 620 | 524 | 588 |
| [fib](bench/fib) | **259** | 357 | 379 | 630 | 1,012 | 562 | 582 | 297 | 658 | 573 |
| [intmap](bench/intmap) | **111** | 149 | 178 | 212 | 157 | 296 | 167 | 165 | 195 | 154 |
| [sort](bench/sort) | **106** | 1,400 | 1,500 | 1,385 | 1,229 | 290 | 197 | 854 | 570 | 178 |
| [strings](bench/strings) | **69** | 340 | 357 | 374 | 332 | 407 | 401 | 126 | 213 | 136 |
| [wordcount](bench/wordcount) | **132** | 435 | 479 | 487 | 446 | 626 | 314 | 228 | 217 | 220 |
| [trees](bench/trees) | **96** | 726 | 789 | 809 | 779 | 793 | 809 | 104 | 308 | 170 |
| [sieve](bench/sieve) | **50** | 125 | 133 | 155 | 147 | 337 | 329 | 155 | 161 | 181 |
| [mandelbrot](bench/mandelbrot) | **60** | 177 | 187 | 188 | 187 | 178 | 178 | 179 | 177 | 178 |
| [nbody](bench/nbody) | **161** | 268 | 283 | 274 | 289 | 276 | 276 | 247 | 169 | 265 |
| [heapsort](bench/heapsort) | **322** | 443 | 474 | 451 | 429 | 452 | 449 | 507 | 413 | 470 |
| [sum](bench/sum) | **292** | 575 | 607 | 417 | 372 | 369 | 351 | 387 | 2,224 | 391 |
| [text](bench/text) | **103** | 158 | 173 | 181 | 188 | 402 | 256 | 166 | 168 | 163 |
| [records](bench/records) | **84** | 261 | 271 | 276 | 284 | 296 | 259 | 190 | 335 | 283 |
| [queues](bench/queues) | **63** | 67 | 71 | 69 | 69 | 72 | 73 | 68 | 79 | 88 |
| [algorithms](bench/algorithms) | **264** | 876 | 884 | 867 | 958 | 443 | 393 | 600 | 688 | 977 |
| [random](bench/random) | **201** | 410 | 436 | 472 | 497 | 347 | 278 | 437 | 342 | 476 |
| [hello](bench/hello) | **7.7** | 10 | 11 | 12 | 10 | 10 | 10 | 9.0 | 9.0 | 10 |

Flags: Surf `-O2`, gcc `-O2`, clang `-O2`, MSVC `/O2`, Rust `2`, FTLC `-O3`, Zig `ReleaseFast`, Blood `--opt=2`, each as it makes a program for any 64-bit CPU. SSE2+: the program runs on every 64-bit CPU, and looks as it runs whether it has more: Surf's loops then use AVX2, MSVC's SSE4.2, and its library AVX2. The other compilers' programs use SSE2 alone unless they're told of the CPU. Each number is the median of 7 runs on one core of the same machine (64-bit Windows); build times are the quickest of three clean builds (Zig and Blood: one). Rust+ is Rust with what a Rust programmer would change for speed.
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
