# Surf Programming Language
> [!Warning]
> Work in Progress

<p align="center">
  <img alt="Surf" src="https://github.com/user-attachments/assets/4e7cfd9d-b0b7-4d3e-b99e-743672514e03" />
</p>

Surf (`.sf` files) is a compiled language that mixes C, Rust and Python: C's pointers and
control over memory, Rust's `let`, ranges and error messages, and Python's readability. Where the
three spell something differently, Surf accepts every spelling, so you can write in the style you
know and mix styles in one program. The compiler turns your program into assembly, then into a
native program.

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

What works today:

- [Types](#types) written the way C, Rust or Python writes them, or worked out for you
- [Loops](#loops) from C, Rust, Python and Go, with [ranges](#ranges), [labels, `loop` and `do`-`while`](#break-continue-loop-and-do-while)
- [Operators](#conditions) from C, plus Python's `and`/`or`/`not` and chained comparisons (`0 < x < 10`)
- [Pipes](#pipes-and-chaining) (`x |> f() |> g()`, with `_` for where the value goes), and any function called as a method of its first argument (`x.f()`)
- [Bools and whole numbers of every size](#bools-and-whole-numbers-of-every-size): `bool`, `i16`, `u16`, `u32`, `i64`, `u64`, `i128`, `u128` (and C's `unsigned int`, `long long`, `size_t`), the same on every system; signed and unsigned numbers together are right by value; [`**`](#powers) for powers
- [Floats](#floats): `/` divides exactly as in Python 3 (`div` and `~/` for ints), printed as Python prints them, with math in C's, Rust's and Python's styles
- [Pointers](#pointers) with `&`, `*` and `[]`; pointer arithmetic steps over whole elements
- [Strings](#strings) that are counted, never change and are made of characters: `+`, `*`, `s[1:3]`, `"lo" in s`, methods by Python's, Rust's and JavaScript's names, and `f"{name}"`, `` `${name}` `` and `format!` to put values in them
- [Characters and bytes](#characters-and-bytes): Unicode `char`s as in Rust, `u8`/`i8`
- [Read-only variables](#read-only-variables-mut-and-dim) in every language's style
- [Global variables](#global-variables) and [arrays](#arrays) of a fixed size, whose indexes are checked
- [Vectors](#vectors) (SIMD) in Rust's style (`i32x4`, `Simd<f32, 8>`) and C's (`vector_size`): numbers side by side, worked on lane by lane, with masks, sums and lanes picked, loaded from arrays and stored back
- [Structs](#structs) with [methods](#methods), and [traits and interfaces](#traits-and-interfaces) whose methods are found while the program runs, in C's, Rust's, TypeScript's and Python's styles
- [Enums](#enums) in C's, Rust's, TypeScript's, Java's, Python's and Go's styles, whose values can carry data, and [`match` and `switch`](#match-and-switch) in each language's form, with patterns that take structs, arrays and enums apart
- [`null` and optionals](#nothing-null-and-optionals): a null pointer used stops the program saying where, and a value that may be nothing says so in its type (`Option<int>`, `int?`, `int | null`), reached by `match`, `if let`, `??`, `?.`, `!` or a condition
- [Functions as values, and lambdas](#functions-as-values-and-lambdas) in Rust's, JavaScript's, Java's, Python's, C++'s and Go's styles: closures that share the variables they use, methods taken as values, calls with `_` left out, and functions given to C
- [Generics](#generics) in Rust's, C++'s, Java's, Go's and Python's styles: a copy per type, the types written or worked out from a call's values, with defaults, numbers as parameters and generic enums
- [Lists](#lists) that grow, in Python's, Rust's, C++'s, Java's and Go's styles: shared and freed automatically, with `map`/`filter`/`reduce`, comprehensions, slices, `split` and `join`
- [Maps](#maps) and [sets](#sets) in Python's, Rust's, C++'s, Java's, C#'s and JavaScript's styles (maps in Go's too): their keys kept in the order they were added, shared and freed automatically; sets with union, intersection, difference, subsets, power sets and products; keys and values of any type (structs, lists, sets, big numbers, tuples)
- [Queues, stacks and heaps](#queues-stacks-and-heaps) in Python's, Rust's, C++'s, Java's and C#'s styles: `deque`, `VecDeque`, `ArrayDeque`, `Queue`, `Stack`, `heapq`, `BinaryHeap`, `PriorityQueue`
- [C++'s algorithms](#cs-algorithms): `std::sort`, `nth_element`, `lower_bound`, `next_permutation`, `remove_if` and the rest of `<algorithm>` and `<numeric>`, on vectors and arrays
- [Sorting](#sorting-in-your-languages-style) by an order of your own as Rust, JavaScript, Java, C#, Go, Python and C++ write it, with Rust's `Ordering`, `dedup` and `retain`
- [Tuples](#tuples) in Python's, Rust's, C#'s, C++'s and Go's styles: `(1, "a")`, `return a, b`, `a, b = b, a`, `let (q, r) = divmod(17, 5)`, `for i, (a, b) in enumerate(pairs)`, ordered as Python orders them
- [Classes](#classes) in C++'s, Java's, TypeScript's and Python's styles, with `private` and `protected` members, [inheritance](#inheritance) whose overridden methods run through pointers and views, and [`new`, `delete`, destructors and values cleaned up where their block ends](#making-and-freeing-objects), as in Rust
- Blocks in braces or, as in Python, [indented after a `:`](#blocks-braces-or-indentation)
- [Programs of several files](#programs-of-several-files), used C's way (`#include`), Python's (`import`), Rust's (`mod`, `use`) or JavaScript's (`import ... from`), and [C's preprocessor and Rust's `macro_rules!`](#the-preprocessor-and-macros)
- [Snake](#snake-a-game-in-surf), a game in Surf you can play
- [Sorts](#sorts-twelve-ways-to-sort): twelve ways to sort, each in a file and a style of its own, that you can watch at work
- [Algorithms](#algorithms-searching-lists-graphs-and-trees): searching, a linked list, graphs (BFS, DFS, Dijkstra), A*, a red-black tree and a B-tree, written with generics, lambdas and optionals
- [Programs written twice](#programs-written-twice-surf-and-gcc-compared), in C and in Surf the way the C is written, to compare what gcc and Surf make of them: a falling-blocks game, Mines, text tools and number work
- [Optimizing](#optimizing), on by default, as C compilers do with `-O`: constants worked out while compiling, code that never runs left out, small functions put where they're called, loops done several elements at a time, and in 64-bit code every value in a register, as optimizing C compilers do
- [Type aliases and new types](#type-aliases-and-new-types): `typedef`, `type X = T`, `using`, and Go's `type Celsius float`, a type of its own with methods
- Functions, recursion and stack-allocated locals
- [Error messages](docs/errors.md) in Rust's style, with the line, the spot and a hint
- Windows, Linux and macOS, 32- and 64-bit, with MASM, NASM or FASM

Not there yet: lists that grow, maps, and namespaces of their own for files.

# Using the compiler
The compiler is `surf` (`surf.exe` on Windows; `cargo build --release` makes it in `target/release`). It compiles a `.sf` file to a native program for **Windows, Linux or macOS** (64-bit x86 by default, 32-bit on request) with your choice of assembler backend (MASM, NASM or FASM) and linker:

```console
> cargo install --path .        # put surf on PATH
> surf --setup                  # install the assemblers this system supports
> surf hello.sf --run           # build a 64-bit program for this machine and run it
> surf hello.sf -t windows-x86  # 32-bit Windows (also windows-x64, linux-x64, linux-x86, macos-x64)
> surf hello.sf -b nasm -l lld  # NASM, linked with LLVM's lld-link
> surf hello.sf -b fasm         # FASM writes the .exe itself, no linker
> surf hello.sf --emit asm      # just the generated assembly
> surf hello.sf -O0             # don't optimize (the default is -O2)
```

Full documentation is in [docs/](docs/README.md):

- [Getting started](docs/getting-started.md): install, first program
- [Command line](docs/cli.md): every option, output files, exit codes
- [Error messages](docs/errors.md): mistakes reported Rust-style, with the line, the spot and a hint
- [Targets](docs/targets.md): Windows, Linux and macOS, 32- and 64-bit
- [Backends and linkers](docs/backends-and-linkers.md): MASM/NASM/FASM, the `masm`/`msvc`/`lld`/`golink`/`direct`/`cc` linkers, defaults
- [Installing tools](docs/setup.md): what `--setup` downloads and how it's verified
- [Testing](docs/testing.md): the test suite that compares Surf against C

# Code Examples

### Hello World
```c
fn main() {
    print("Hello, World!\n");
}
```

```bash
Hello, World!
```

### Comments
A line's comment starts with `//` (C, Rust) or `#` (Python). A block is C's `/* ... */`, which can
sit inside a line or go over several, or Python's `""" ... """`, which also works as a function's
docstring. A `/*` block ends at the first `*/`, as in C.
```c
/* Adds two numbers.
   (A block comment of several lines.) */
fn add(a: int, /* the second one: */ b: int) -> int {
    return a + b;
}

def twice(n: int) -> int:
    """A docstring, as Python functions have."""
    return n * 2

fn main() {
    // This is a single-line comment
    # and so is this (Python)
    """
    This block
    does nothing.
    """
    print("Comment added above!\n");
    print(add(1, 2), " ", twice(4));
}
```

```bash
Comment added above!
3 8
```

### Printing
`print` takes Rust and Python's `{}` placeholders (`{:.2}` for 2 decimals, `{:8}` for 8 columns)
or C's `%d`, `%s`, `%c`, `%.2f`, `%e`, ... It ends the line for you, unless the text already ends
with `\n`.
```c
fn main() {
    let lang = "Surf", version = 1;
    print("Hello from {} {}", lang, version);    // Rust, Python
    print("%s has %d types\n", lang, 4);         // C
    print("no newline needed");
    print(version + 1);                         // just a value
}
```

```bash
Hello from Surf 1
Surf has 4 types
no newline needed
2
```

### Fib sequence
```c
fn main() {
    let a, b, c;
    b = 1;
    while (a < 1000000) {
        print("%d\n", a);
        c = a + b;
        a = b;
        b = c;
    }
}
```

```bash
0
1
1
2
3
5
8
13
21
34
55
89
144
233
377
610
987
1597
2584
4181
6765
10946
17711
28657
46368
75025
121393
196418
317811
514229
832040
```
### FizzBuzz
```c
fn fizz_buzz(n) {
    while (n > 0) {
        if (n % 3 == 0 && n % 5 == 0) {
            print("FizzBuzz\n");
        } else if (n % 3 == 0) {
            print("Fizz\n");
        } else if (n % 5 == 0) {
            print("Buzz\n");
        } else {
            print("%d\n", n);
        }
        n = n - 1;
    }
}

fn main() {
   fizz_buzz(10);
}
```

```bash
Buzz
Fizz
8
7
Fizz
Buzz
4
Fizz
2
1
```

### Conditions
`&&`/`||`/`!` and Python's `and`/`or`/`not` mean the same thing; `&&` and `||` stop as soon as the answer is known. Comparisons chain as in Python, and C's `cond ? a : b` picks a value.
```c
fn main() {
    let age = 25, member = true;

    // C, Rust and Python spellings mean the same
    if age >= 18 && member {
        print("C: welcome\n");
    }
    if age >= 18 and not (age > 65) {
        print("Python: welcome\n");
    }

    // chained comparisons, as in Python
    if 18 <= age < 30 {
        print("{} is in their twenties\n", age);
    }

    // C's conditional expression
    let price = member ? 8 : 10;
    print("price: {}\n", price);
}
```

```bash
C: welcome
Python: welcome
25 is in their twenties
price: 8
```

### What a block gives
`if ... else ...` is a value too (Rust; Kotlin's `if (a > b) a else b`), as `match` is: each branch
gives an expression, or a block that ends with one, without a `;`. A function written `-> T { ... }`
gives what its body ends with in the same way, and `return` leaves it earlier; an `if` or a `match`
that ends it gives each branch's. A function that may end without giving its value is an error, in
every style.

```c
fn size(n: int) -> string {
    if n < 0 { return "none"; }
    let half = n div 2;
    if half > 10 { "large" } else if half > 2 { "medium" } else { "small" }
}

fn area(w: int, h: int) -> int { w * h }

fn main() {
    for n in [-1, 4, 9, 50] { print(size(n)); }
    let a = area(3, 4);
    let most = if a > 10 { let more = a + 1; more * 2 } else { a };
    print(a, " ", most);
}
```

```bash
none
small
medium
large
12 26
```

### Bit operators
`&`, `|`, `^`, `<<`, `>>` (keeps the sign) and `~`, with C's precedence, plus `&=`, `|=`, `^=`, `<<=`, `>>=`. C reads `flags & 4 != 0` as `flags & (4 != 0)` while Rust and Python read `(flags & 4) != 0`, so Surf asks for parentheses there. Numbers can be written in hexadecimal, binary or octal as C, Rust, Python and JavaScript write them (`0xFF`, `0b1010`, `0o17`), and their digits parted where that reads better (`1_000_000`, `0xffff_0000`, C++'s `1'000'000`); one with all 32 bits set is the int those bits make (`0xFFFFFFFF` is -1), and next to a `u32` or a 64-bit number the number it spells (4294967295).
```c
fn main() {
    let flags = 0b101;
    print("{} {} {}\n", flags & 4, flags | 2, flags ^ 1);
    print("{} {}\n", 1 << 4, -32 >> 2);
    print("{} {}\n", ~flags, !flags);
    if (flags & 4) != 0 {
        print("bit 2 is set\n");
    }
    print("{} {} {}\n", 0xFF, 0x1E90FF >> 16, 0o17);
}
```

```bash
4 7 4
16 -8
-6 false
bit 2 is set
255 30 15
```

### Powers
`**` is a power, as in Python and JavaScript. It binds tighter than `*` and than a `-` before it
(`-2 ** 2` is -4), and goes right to left (`2 ** 3 ** 2` is `2 ** 9`). Whole numbers stay whole and
wrap as `*` does; a float on either side, or a negative power written in the code, gives a float.
```c
fn main() {
    let n = 5;
    print("{} {} {} {}\n", 2 ** 10, n ** 2, -2 ** 2, 2 ** 3 ** 2);
    print("{} {} {}\n", 2 ** -1, 9 ** 0.5, 2 * n ** 2 + 1);
}
```

```bash
1024 25 -4 512
0.5 3.0 51
```

### Loops
Surf has the loops of C, Rust, Python and Go. Use whichever reads best, and mix them freely:
```c
fn main() {
    // C
    for (let i = 0; i < 3; i++) {
        print("C {}\n", i);
    }
    // Rust
    for i in 0..3 {
        print("Rust {}\n", i);
    }
    // Python
    for i in range(3) {
        print("Python {}\n", i);
    }
    // Go
    let n = 3;
    for n > 0 {
        print("Go {}\n", n);
        n--;
    }
}
```

```bash
C 0
C 1
C 2
Rust 0
Rust 1
Rust 2
Python 0
Python 1
Python 2
Go 3
Go 2
Go 1
```

Going through the values of an array, a list, a string or a map is written as each language
writes it too: `for x in xs` (Rust, Python), `for (const x of xs)` (JavaScript),
`for i, x := range xs` (Go), `for (auto x : xs)` (C++ and Java, with any type written) and
`foreach (var x in xs)` (C#). C++'s `auto&`
variable is where the value is: `for (auto& x : xs) { x *= 2; }` changes `xs`, and
`for (auto& [k, v] : m)` a map's values (`const auto&` and `auto` only read).

### Ranges
`a..b` stops before `b`, `a..=b` includes it; `.rev()` and `.step_by(n)` chain in any order. Python's `range()` and `reversed()` work too.
Anywhere else a `range()` is the list of its numbers, `list(range(1, 11))`, `sorted(range(3))`; `x in range(a, b)` and
`sum(range(n))` make no list. A generator goes where a list would, `sum(x * x for x in xs)`, `max(..)`, `sorted(..)`,
`set(..)`, `", ".join(..)`, and `any(..)` and `all(..)` stop at the first value that says.
```c
fn main() {
    for i in 1..=3 {
        print("1..=3 gives {}\n", i);
    }
    for i in (0..3).rev() {
        print("(0..3).rev() gives {}\n", i);
    }
    for i in (0..10).step_by(4) {
        print("(0..10).step_by(4) gives {}\n", i);
    }
    for i in range(10, 0, -4) {
        print("range(10, 0, -4) gives {}\n", i);
    }
    for i in reversed(range(2)) {
        print("reversed(range(2)) gives {}\n", i);
    }
}
```

```bash
1..=3 gives 1
1..=3 gives 2
1..=3 gives 3
(0..3).rev() gives 2
(0..3).rev() gives 1
(0..3).rev() gives 0
(0..10).step_by(4) gives 0
(0..10).step_by(4) gives 4
(0..10).step_by(4) gives 8
range(10, 0, -4) gives 10
range(10, 0, -4) gives 6
range(10, 0, -4) gives 2
reversed(range(2)) gives 1
reversed(range(2)) gives 0
```

### break, continue, loop and do-while
`break` and `continue` work in every loop. A label (`'rows:` as in Rust, or `rows:` as in C, Java and Go) lets them reach an outer loop.
```c
fn main() {
    'rows: for y in 0..3 {
        for x in 0..3 {
            if x == y {
                continue 'rows;   // next row
            }
            if y == 2 {
                break 'rows;      // leave both loops
            }
            print("({}, {})\n", x, y);
        }
    }

    let tries = 0;
    loop {
        tries++;
        if tries == 3 {
            break;
        }
    }
    print("gave up after {} tries\n", tries);

    let i = 10;
    do {
        print("a do-while body runs at least once: i = {}\n", i);
    } while (i < 5);
}
```

```bash
(0, 1)
gave up after 3 tries
a do-while body runs at least once: i = 10
```

### defer
`defer` puts off a call or a block until the block it's written in ends, however it ends: its
last line, `return`, `break` or `continue`. Several run the last one first. Go's `defer f(x)` works
out `x` when the `defer` is reached; Swift's and Zig's `defer { ... }` runs its block as it is at
the end. A `defer` not yet reached when the block ends doesn't run, and a `return`'s value is
worked out before the `defer`s run. (One in a function's own block runs at the function's end,
as Go's do; one in an inner block, when that block ends, as Swift's do.)
```c
fn count_to(n: int) -> int {
    defer print("counted");
    defer {
        print("closing");
    }
    if n > 3 {
        return -1;                          // both defers run here, last first
    }
    defer print("checked {}", n);           // only when n <= 3
    return n;
}

fn main() {
    print(count_to(9));
    print(count_to(2));
    let x = 1;
    for round in 0..2 {
        defer print("end of round {} (x was {})", round, x);
        x += 10;
    }
}
```

```bash
closing
counted
-1
checked 2
closing
counted
2
end of round 0 (x was 1)
end of round 1 (x was 11)
```

### Recursion
Every call gets its own stack frame, so functions can call themselves.
```c
fn fib(n) -> int {
    if (n < 2) {
        return n;
    }
    return fib(n - 1) + fib(n - 2);
}

fn fact(n) -> int {
    if (n <= 1) {
        return 1;
    }
    return n * fact(n - 1);
}

fn main() {
    let i = 0;
    while (i < 10) {
        print("fib({}) = {}\n", i, fib(i));
        i += 1;
    }
    print("10! = {}\n", fact(10));
}
```

```bash
fib(0) = 0
fib(1) = 1
fib(2) = 1
fib(3) = 2
fib(4) = 3
fib(5) = 5
fib(6) = 8
fib(7) = 13
fib(8) = 21
fib(9) = 34
10! = 3628800
```

### The order things happen in
Left to right, always: a call's arguments, `print`'s values, an f-string's, a struct's fields, an
array's or a list's values, and the two sides of an operator. What's written first is worked out
first, on every target and at every level. (C leaves this open, and its compilers differ.) Where
the order can't be seen (nothing in the call does anything but read), the compiler is free to do
whatever's cheapest.
```c
let now = 0;

fn tick() -> int {
    now += 1;
    return now;
}

fn three(a: int, b: int, c: int) -> int {
    return a * 100 + b * 10 + c;
}

fn main() {
    print(three(tick(), tick(), tick()));
    print(tick(), " ", now, " ", tick() - tick());
    let xs = [1, 2, 3];
    print(xs.pop(), " ", len(xs));
}
```

```bash
123
4 4 -1
3 2
```

### Pipes and chaining
`x |> f(a)` is `f(x, a)`: the value before `|>` goes into the call after it, so a chain of calls
reads in the order it runs. The value is the first argument, or goes where `_` is written
(`x |> f(a, _)`); with `_`, any expression can take it (`x |> _ * 2 + 1`), and the value is worked
out once however many `_`s there are. A pipe also goes into a function's name alone (`x |> f`), the
value's own field or method (`x |> .abs()`), a method of something else (`x |> list.push()`), a
conversion (`x |> as float`, `x |> int`) and, in a statement of its own, `print`. As in Elixir,
`|>` binds looser than arithmetic and tighter than comparisons: `a + b |> f() == c` is
`f(a + b) == c`, and parentheses take what a pipe goes into further (`x |> (_ > 0 && _ < 9)`).

And any function can be called as a method of its first argument, as in D and Nim: `x.twice()` is
`twice(x)`, on numbers, pointers, strings, arrays and structs alike (a method of the value's own
type comes first).
```c
fn twice(n: int) -> int {
    return n * 2;
}

fn add(a: int, b: int) -> int {
    return a + b;
}

fn sub(a: int, b: int) -> int {
    return a - b;
}

fn main() {
    let x = 5;
    print(x |> twice |> add(1));                  // add(twice(x), 1)
    print("{} {}", x |> sub(1), x |> sub(1, _));  // sub(x, 1) and sub(1, x)
    print(x |> _ * _ + 1);                        // any expression with `_`
    print(x + 1 |> twice == 12);                  // looser than `+`, tighter than `==`
    print(x.twice().add(1));                      // functions as methods
    print(-7 |> .abs() |> as float);              // the value's own method, then a conversion

    x                                             // over several lines, into `print`
        |> twice
        |> sub(3)
        |> print("{} left");
}
```

```bash
11
4 -4
26
true
11
7.0
7 left
```

### Local variables
Locals live on the stack: a nested call can't overwrite them, and `let` re-initialises them every time it runs.
```c
fn countdown(n) {
    let label = n * 10;     // each call gets its own `label`
    if (n > 0) {
        countdown(n - 1);   // ...so this call can't overwrite ours
    }
    print("{}\n", label);
}

fn main() {
    countdown(3);
}
```

```bash
0
10
20
30
```

### Types
Every value has a type: `int`, `float`, `char`, `u8`, `bool`, `string`, a [bigger or smaller whole number](#bools-and-whole-numbers-of-every-size), or a pointer such as `*int`. Write types the way C,
Rust or Python does, or leave them out and Surf works them out. The more you write, the stronger
the type:

| Declaration | The variable's type |
|---|---|
| `let x = 0;`, `dim x = 0` (Visual Basic) | worked out from everything assigned to it: it can start as `0` and later hold an address |
| `auto x = 0;`, `let auto x = 0;` (C++) | the type of its initial value; later values must have it too |
| `int x = 0;`, `let int x = 0;` (C), `let x: int = 0;` (Rust), `x: int = 0` (Python) | as written |

Functions are written `fn area(w: int, h: int) -> int` (Rust) or `int area(int w, int h)` (C).
Any parameter can leave its type out, and the styles can be mixed.
```c
fn area(w: int, h: int) -> int {      // Rust
    return w * h;
}

int perimeter(int w, int h) {         // C
    return 2 * (w + h);
}

string size(int n) {
    return n > 10 ? "big" : "small";
}

fn main() {
    let a = 3;                        // worked out: an int
    auto b = 4;                       // C++
    int c = 5;                        // C
    let d: int = 6;                   // Rust
    e: int = 7                        // Python
    print("{} {}\n", area(a, b), perimeter(c, d));
    print("{} is {}\n", e, size(e));
    for (int i = 0; i < 2; i++) {
        print(i);
    }
}
```

```bash
12 22
7 is small
0
1
```

The type names come from several languages:

| Type | Also written | |
|---|---|---|
| `int` | `i32`, `Integer` | a 32-bit integer |
| `float` | `f64`, `double`, `Double` | a 64-bit floating-point number, as Python's float and C's double |
| `f32` | `float32`, `Single` | a 32-bit floating-point number, as C's float |
| `char` | `rune`, `Char` | a Unicode character, as in Rust (4 bytes) |
| `u8` | `byte`, `Byte`, `uint8`, `uint8_t` | a byte, 0 to 255 |
| `i8` | `sbyte`, `SByte`, `int8`, `int8_t` | a signed byte, -128 to 127 |
| `bool` | `boolean`, `Boolean` | `true` or `false`: what comparisons give (1 byte) |
| `i16` | `short`, `int16`, `int16_t` | a 16-bit integer, -32768 to 32767 |
| `u16` | `ushort`, `uint16`, `uint16_t`, `unsigned short` | an unsigned 16-bit integer, 0 to 65535 |
| `u32` | `unsigned`, `unsigned int`, `uint`, `uint32_t` | an unsigned 32-bit integer, 0 to 4294967295 |
| `i64` | `long`, `long long`, `int64_t`, `isize` | a 64-bit integer, on every system |
| `u64` | `unsigned long`, `uint64_t`, `usize`, `size_t` | an unsigned 64-bit integer, on every system |
| `i128`, `u128` | `__int128`, `int128_t`, `uint128_t` | 128-bit integers, signed and unsigned |
| `string` | `str`, `String` | text, made of characters: `s[i]` is a `char` (see [Strings](#strings)); C's text is a `*u8` |
| `*int` | `int*` | a pointer to an `int`; `**int` (or `int**`) points to a `*int`, and so on |
| `*void` | `void*` | a pointer to anything; give it a type before reading through it |
| `void` | | what a function without a return type returns |
| `_` | | worked out by Surf: `let p: *_ = malloc(8);` is a pointer to something |

As in C, each `*` in a C-style declaration belongs to the name after it: `int *p, n;` declares a
pointer `p` and an int `n`.

Values must fit the types written for them, and the compiler says so the way Rust does:
```text
error: mismatched types
 --> types.sf:3:18
  |
3 |     let n: int = &x;
  |            ---   ^^ expected `int`, found `*int`
  |            |
  |            `n` is declared as `int` here
  |
  = help: remove the `&` to use the value itself
```

### Floats
`/` divides exactly, as in Python 3: `7 / 2` is 3.5. For an int, divide with `div` (Pascal) or `~/`
(Dart), or drop the fraction with `int(x)`; all three round toward zero, as C does. Ints and floats
mix freely (`2 * 1.5`), and an int goes where a float is needed, but a float only becomes an int
when you say so: `int x = 7 / 2;` is an error that suggests `7 div 2`.

`print` shows a float as Python does (`0.1`, `3.0`, `1e+16`), and with C's and Rust's formats
(`%.2f`, `{:.2}`). Surf works the digits out itself, so every system prints the same.
Math comes in each language's style, each with its own meaning: C's `sqrt(x)` and `floor(x)`,
Rust's `x.sqrt()` and `x.round()` (halves away from zero), Python's `math.sqrt(x)`, `math.pi`,
`math.floor(x)` (an int) and `round(x)` (halves to even, an int), plus `abs`, `min` and `max`.
C's math functions (`exp`, `log`, `pow`, `sin`, `atan2`, `cbrt` and the rest, in Rust's and
Python's spellings too: `x.ln()`, `math.log2(x)`) are Surf's own, and each gives the double
nearest the true value: the same digits on every system, where C libraries differ in the last
one now and then (and Windows' has no `log2` or `cbrt`). They're faster than newlib's too, the C
library of Cygwin's gcc: a cheap way nearly every call takes, with a test of whether it settled the
last digit, and slower ways behind it for when it didn't (`-Os` leaves the cheap way and its tables
out). `--clib` calls the system's C library's instead, as C programs do.

They're put in the program, which needs nothing beside it. With `--shared-runtime` they're in a
library in the program's folder instead (`surf.dll`, `libsurf.so` or `libsurf.dylib`; `surf-avx2`
for `--cpu avx2` and up, `surf32` for 32-bit programs), as C's are for gcc's programs: a program
that calls them all is about 130 KB smaller at `-O3` (35 KB at `-Os`), every program in the folder uses the same library, and
the results are the same. In 64-bit programs that use it, the text of the floats they print is made
there too, as C's `printf` is in C's library: one that prints `exp` of a few numbers has some 80
bytes of code in it. The build makes the library if it isn't there or another version of Surf
made it.
On 64-bit systems `surf` has each function twice, for any CPU and for those with AVX2 and FMA, and
picks the one for the CPU it runs on, as Microsoft's and GNU's C libraries do; both give the same
results, to the last bit.
```c
fn area(r: float) -> float {
    return math.pi * r * r;           // Python's math
}

fn main() {
    // `/` divides exactly (Python 3); `div` and `~/` give ints
    print("{} {} {} {}", 7 / 2, 7 div 2, 7 ~/ 2, int(7 / 2));
    print("{} {} {}", 0.1 + 0.2, 1 / 3, 2.0 * 1e16);

    let r = 2;                        // an int goes where a float is needed
    print("area: {:.2}", area(r));
    print("C: %.3f %e", sqrt(2), 12345.678);

    // C's, Rust's and Python's math
    print("{} {} {}", sqrt(2), 2.0.powf(10.0), math.floor(-2.5));
    print("{} {} {}", round(2.5), 2.5.round(), abs(-3.5));

    f32 single = 0.1;                 // 4 bytes
    print("{} {}", single, single * 3);
}
```

```bash
3.5 3 3 3
0.30000000000000004 0.3333333333333333 2e+16
area: 12.57
C: 1.414 1.234568e+04
1.4142135623730951 1024.0 -3
2 3.0 3.5
0.1 0.3
```

Dividing by zero is an error: `1.0 / 0.0` doesn't compile, and while the program runs, any `/`,
`div`, `~/` or `%` by zero stops it with exit code 1, after what it printed so far:
```text
error: division by zero at prog.sf:4:15
```

### Characters and bytes
A `char` holds any Unicode character, as in Rust: `'a'`, `'é'`, `'\n'`, `'\u{1F600}'`, and `print`
shows it as that character. A character moved by a number is a character (`'a' + 2` is `'c'`), and
the distance between two is a number (`'7' - '0'` is 7).

A [string](#strings) is made of characters (`s[i]` is a `char`); its bytes (its text in UTF-8) are
`s.bytes`, and `s.bytes[i]` is a `u8`, which prints as a number. Bytes (`u8`: 0 to 255, `i8`: -128
to 127) wrap around when they overflow, and are ints in arithmetic, as in C. `b'A'` (Rust) is the
byte 65.

Convert with whichever spelling you know: `x as char` (Rust), `(char)x` (C), `char(x)` (Go,
Python), `chr(x)` and `ord(c)` (Python).

On Windows, a program that prints such characters switches the console to UTF-8 while it runs, so
they show in any console without `chcp 65001` ([more](docs/targets.md#text-on-a-windows-console)).
```c
fn upper(c: char) -> char {
    if 'a' <= c <= 'z' {
        return c - ('a' - 'A');
    }
    return c;
}

fn main() {
    let c = 'a';
    print("{} {} {}\n", c, c + 2, '7' - '0');
    print("{} {} {}\n", '\u{1F600}', ord('A'), 66 as char);

    let s = "surf";
    print("{} is byte {}\n", s[0], s.bytes[0]);
    let loud: *u8 = malloc(5);
    for i in 0..4 {
        loud[i] = upper(s[i]) as u8;
    }
    loud[4] = 0;
    print(loud);

    let b: u8 = 250;
    b += 10;                          // wraps around: 260 - 256
    print("{} {}\n", b, b'A');
}
```

```bash
a c 7
😀 65 B
s is byte 115
SURF
4 65
```

### Strings
A `string` is text: `"héllo"`. It's made of characters, whatever bytes they take: `len(s)` counts
them, `s[i]` is a `char` (`s[-1]` the last, as in Python), and going out of range stops the
program with where it happened, as an array does. A string never changes; what works on one gives
a new one.

- **Join, repeat, compare:** `a + b` (a character joins too), `"-" * 20`, `==` and `<` on the
  text itself, `"lo" in s`. A number is joined as text with `str(n)`.
- **Parts:** `s[1:3]` and `s[-3:]` (Python), `s[1..3]` and `s[..=3]` (Rust), `s.slice(1, 3)` and
  `s.substring(1, 3)` (JavaScript). A part is cut to what's there: `s[2:100]` goes to the end.
- **Methods, by the names you know:** `s.upper()`, `s.to_uppercase()` and `s.toUpperCase()` are
  one method, and so on for `lower`, `trim`/`strip` (and one side), `find`/`index_of`/`indexOf`,
  `rfind`, `contains`/`includes`, `starts_with`/`startswith`, `ends_with`, `count`, `replace`,
  `repeat`, `reverse`, `capitalize`, `title`, `ljust`/`rjust`/`center`/`padStart`/`padEnd`,
  `zfill`, `isdigit`/`isalpha`/`isspace`, and a character's `c.isdigit()`, `c.is_alphabetic()`,
  `c.upper()`. (`split`, `lines` and `join` wait for lists.)
- **Strings with values in them:** Python's `f"{name} is {age}"`, JavaScript's
  `` `${name} is ${age}` ``, Rust's `format!("{} is {}", name, age)` and Python's
  `"{} is {}".format(name, age)`, with `print`'s formats (`{x:8}`, `{x:.2}`).
- **To and from numbers:** `str(n)`, `n.to_string()`, `String(n)`; `int(s)`, `float(s)`,
  `s.parse()`, which stop the program with where they are if `s` spells no number, and
  JavaScript's `parseInt(s)` and `parseFloat(s)`, which read the number `s` starts with.
- **Loops and input:** `for c in s`, `for i, c in enumerate(s)`, `for b in s.bytes()`;
  `input("name? ")` (Python), `prompt(...)` and `read_line()` give the line that's typed.

Assigning a string or passing it to a function copies nothing: both places hold the same text,
which is freed when the last of them lets go of it (a struct or an array that holds strings keeps
count of them too). There's nothing to free yourself, and no "moved" value to mind.

To C a string is its bytes (UTF-8, ending in a 0): it goes as it is to `printf`, `strlen` or a
`*u8` parameter, and `s.bytes` is those bytes (`s.bytes[i]` a `u8`). C's text becomes a string
with `str(p)`.
```c
fn initials(name: string) -> string {
    let out = "";
    let start = true;
    for c in name {
        if start and c.isalpha() {
            out += c.upper();
        }
        start = c == ' ';
    }
    return out;
}

fn main() {
    let s = "héllo wörld";
    print(len(s), " ", s[1], " ", s[-1], " ", s[:5], " ", s[6..], " ", s.upper());
    print(s.find("wörld"), " ", "lo" in s, " ", s.replace("l", "L"), " ", s.title(), " ", s == "héllo" + " " + "wörld");

    let name = "Ada Lovelace";
    let born = 1815;
    let line = f"{name} ({initials(name)}) was born in {born}";
    print(line, ", ", `${2026 - born} years ago`);
    print(format!("{:8}|{:5}|{:.3}", name[:3], born, 2.0 / 3), " ", "=" * 12, " ", "{}!".format(name.lower()));

    let n = int("41") + 1;
    let label = "n = " + str(n) + ", half = " + str(n / 2);
    print(label, " ", float("2.5") * 2, " ", "42".zfill(6), " ", "x".center(5, '*'));

    let other = line;                 // the same text, held by both: nothing is copied
    line = line.lower();              // a new string: `other` still has the old one
    print(other[:12], " / ", line[:12], " ", strlen(other));
}
```

```bash
11 é d héllo wörld HÉLLO WÖRLD
6 true héLLo wörLd Héllo Wörld true
Ada Lovelace (AL) was born in 1815, 211 years ago
Ada     | 1815|0.667 ============ ada lovelace!
n = 42, half = 21.0 5.0 000042 **x**
Ada Lovelace / ada lovelace 34
```

### Bools and whole numbers of every size
A comparison, `&&`, `||` and `!` give a `bool`, and `true` and `false` are bools. `print` shows one
as `true` or `false` (C's `%d` as 1 or 0). It's still a number, as in C and Python: `true + 1` is 2,
anything can be a condition (`if count`, `if pointer`), and a number going into a `bool` becomes
whether it isn't zero.

Whole numbers come in every size: `i8` and `u8`, `i16` and `u16`, `int` and `u32`, `i64` and `u64`,
`i128` and `u128` (with C's names too: `short`, `unsigned int`, `long long`, `size_t`, ...). `long`, `usize` and
`size_t` are 64 bits on every system, so a program gives the same results on each. The ones
smaller than an int are ints in arithmetic, as in C, and wrap when they're stored. A number too big
for an int is an `i64`, and one too big for that a `u64` or a 128-bit one; a suffix says the type
(`10u`, `10L`, `10u64`, `10i128`), and a variable
that starts at a number takes the type of what it's given later (`total` below).

Signed and unsigned numbers together are right by value: a comparison sees the numbers (`-1 < u`
is true, where C says false), and arithmetic is done in the signed type that holds both (an `int`
and a `u32` make an `i64`, an `i64` and a `u64` an `i128`; a `u8`, a `u16` or a `bool` is never below 0,
so next to an unsigned number it's of that number's type: `hash ^ byte` is a `u64`). Only a signed number with a `u128` has
no such type, and asks for a conversion. A number written in the code takes the other side's type
if it fits (`u + 1` is a `u32`), and so does one worked out from such numbers alone
(`u % (2 * 1024)`). 64- and 128-bit numbers work the same on 32-bit systems. On
64-bit ones, 64-bit numbers are kept in registers and worked on with single
instructions; 128-bit numbers, and 64-bit ones on 32-bit systems, are worked on by Surf's runtime, so
they're slower than ints.
```c
fn hash(text: *u8) -> u32 {               // FNV-1a: arithmetic that wraps at 2^32
    u32 h = 2166136261;
    for (int i = 0; text[i] != 0; i++) {
        h = (h ^ text[i]) * 16777619;
    }
    return h;
}

fn factorial(n: int) -> i64 {
    return n <= 1 ? 1 : n * factorial(n - 1);
}

fn main() {
    bool ready = 3 > 2;                   // a comparison gives a bool
    i16 sample = 32767;
    sample += 1;                          // 2 bytes: wraps to -32768
    print(ready, " ", !ready, " ", ready + 1, " ", sample);

    u32 big = 4000000000;                 // too big for an int
    let minus = -1;
    print(big + 5, " ", big * 2, " ", big > minus, " ", big + minus, " ", hash("surf"));

    let world = 8000000000;               // an i64: it doesn't fit an int
    u64 most = 18446744073709551615;
    unsigned long long bytes = 1ull << 40;
    print(world * 1000, " ", factorial(20), " ", most div 10, " ", bytes, " ", most > world);

    let total = 0;                        // an i64 too: what it's given below
    for i in 0..3 {
        total += world;
    }
    print(total, " ", sizeof(bool), sizeof(i16), sizeof(u32), sizeof(i64));
}
```

```bash
true false 2 -32768
4000000005 3705032704 true 3999999999 570137401
8000000000000 2432902008176640000 1844674407370955161 1099511627776 true
24000000000 1248
```

### Big integers
A whole number of any size: `bigint` (or `BigInt`). It's written `123n`, as JavaScript writes one;
it's made of a whole number (`BigInt(5)`, or a whole number where a big one is wanted: `let n:
bigint = 5`) or of its digits (`bigint("123")`); and a number written in the code too big for 128
bits is one by itself (one that fits is an `i128`, as above).

- `+ - * / % **` and comparisons work on them, and a whole number next to one is made one first
  (`n * 2`, `1 + n`). `/` (and `div`) gives the whole-number quotient and `%` the remainder,
  toward zero as Surf's ints do.
- A float doesn't mix with them: `n + 0.5` is an error asking which is meant, `float(n)` (the
  nearest float) or the float made a whole number first. `n as i64` is its lowest 64 bits.
- An operator makes a new one; `print`, `str(n)` and `f"{n}"` show its digits.
- The work is done 32 bits at a time with the processor's own multiply and divide, written by hand
  for each target as libraries such as GMP do theirs: see [Bignum](examples/bignum) in the tables
  below.
```c
fn factorial(n: int) -> bigint {
    let f: bigint = 1;                  // a whole number where a big one is wanted becomes one
    for i in 2..=n {
        f = f * i;
    }
    return f;
}

fn main() {
    print(factorial(30));
    let big = 2n ** 100;                // `123n`: a big integer, as JavaScript writes one
    print(big, " ", big / 3, " ", big % 1000, " ", -big / 7);
    print(170141183460469231731687303715884105727000, " ", big > factorial(25));
    print(float(big), " ", BigInt("12345678901234567890") * 2);
}
```

```bash
265252859812191058636308480000000
1267650600228229401496703205376 422550200076076467165567735125 376 -181092942889747057356671886482
170141183460469231731687303715884105727000 true
1.2676506002282294e+30 24691357802469135780
```

Other languages' big integers are written as they write them, and are these:

| Language | Made | Its own names |
|---|---|---|
| Java | `BigInteger.valueOf(5)`, `new BigInteger("123")`, `BigInteger.ONE` (`ZERO`, `TWO`, `TEN`) | `add`, `subtract`, `multiply`, `divide`, `remainder`, `mod`, `pow`, `modPow`, `gcd`, `sqrt`, `negate`, `abs`, `signum`, `compareTo`, `equals`, `max`, `min`, `shiftLeft`, `shiftRight`, `bitLength`, `isProbablePrime`, `nextProbablePrime`, `intValue`, `longValue`, `doubleValue`, `toString` |
| C# | `new BigInteger(5)`, `BigInteger.Parse("123")`, `BigInteger.One` (`Zero`, `MinusOne`) | `BigInteger.Pow(a, n)`, `ModPow`, `GreatestCommonDivisor`, `Remainder`, `Divide`, `Add`, `Subtract`, `Multiply`, `Negate`, `Abs`, `Max`, `Min`, `Compare`; `a.IsZero`, `IsOne`, `IsEven`, `IsPowerOfTwo`, `Sign`; `CompareTo`, `Equals`, `ToString()` |
| Go (`math/big`) | `big.NewInt(5)`, `new(big.Int)`, `var z big.Int`, `z.SetString("123", 10)` | `z.Add(x, y)` (and `Sub`, `Mul`, `Quo`, `Rem`, `Div`, `Mod`, `Exp`, `Neg`, `Abs`, `Sqrt`, `Lsh`, `Rsh`, `GCD`, `Set`, `SetInt64`): `z` made the result, which it gives; `x.Cmp(y)`, `Sign`, `BitLen`, `ProbablyPrime`, `Int64`, `String` |
| Rust (num-bigint) | `BigInt::from(5)`, `"123".parse::<BigInt>()`, `n.to_bigint()`, `BigInt::zero()`, `one()` | `&a + &b` and `x: &BigInt` (the number itself), `pow`, `modpow`, `gcd`, `lcm`, `div_floor`, `mod_floor`, `sqrt`, `bits`, `is_zero`, `is_one`, `is_even`, `is_odd`, `abs`, `clone`, `to_string` |

Their imports (`import java.math.BigInteger;`, `using System.Numerics;`, `import "math/big"`,
`use num_bigint::BigInt;`) are known and read nothing. Each keeps its language's signs: Java's
`mod`, Go's `Div` and `Mod` and Rust's `div_floor` and `mod_floor` round down, so a remainder is
never below zero for a positive divisor; `remainder`, `Quo` and `Rem` go toward zero, as `/` and
`%` do.
```c
import java.math.BigInteger;

fn main() {
    // Java
    BigInteger a = new BigInteger("123456789012345678901234567890");
    BigInteger b = BigInteger.valueOf(987654321);
    print(a.multiply(b).add(BigInteger.ONE), " ", a.negate().mod(b), " ", a.gcd(b));
    // Rust's num-bigint, and C#
    let c = BigInt::from(2).pow(100);
    print(&c + &a, " ", c.bits(), " ", BigInteger.Pow(c, 2) > a);
    // Go's math/big
    z := new(big.Int);
    z.Exp(big.NewInt(3), big.NewInt(100), nil);
    print(z, " ", z.ProbablyPrime(20), " ", BigInteger.valueOf(97).isProbablePrime(10));
}
```

```bash
121932631124828532112482853211126352691 412808652 9
1391107389240575080397937773266 101 true
515377520732011331036461129765621272702107522001 false true
```

### Decimals
Numbers kept in tens, for money and anything that must add up as it's written: `decimal` (or
Python's `Decimal`). One is written `0.1m`, as C# writes it; it's made of its digits
(`Decimal("19.99")`), of a whole number or a big integer, or of a float's shortest digits
(`Decimal(x)`: those `print(x)` shows); and a float written in the code where a decimal is
wanted is the decimal its digits write (`price + 0.05`, `let rate: decimal = 0.0825`).

- It keeps 28 digits and an exponent, as Python's decimals do: each result is the exact one rounded
  once to 28 digits, half to even (`1m / 3` is 0.3333333333333333333333333333), and the digits are
  Python's, to the last. A number written with more than 28 digits is rounded to 28 as it's made.
- `+ - * / div % **` and comparisons work on them: `div` and `%` toward zero as Surf's ints do,
  `**` with a whole number. A whole number or a big integer next to one is made one first
  (`d * 2`); a float isn't: `d * x` is an error asking which is meant, `float(d)` or `Decimal(x)`.
- Its zeros at the end say how exact it is, and are kept: `1.10m + 2.20m` is `3.30`. `print`
  shows one as Python's `str` does, with an exponent when the point is far off (`1E+3`, `1E-7`).
- `round(d, 2)` and `d.quantize(0.01m)` round to cents (half to even, or with
  `rounding=ROUND_HALF_UP` and Python's other ways), and `round(d)`, `floor`, `ceil` and `trunc`
  to whole numbers; `d.sqrt()`, `normalize()`, `adjusted()`; `float(d)` and `d as i64`.
- The work is done as for big integers, 32 bits at a time: see [Decimals](examples/decimals) in
  the tables below.
```c
fn main() {
    let price = 19.99m;
    let rate: decimal = 0.0825;                 // a float written where a decimal is wanted: its digits
    let tax = (price * 3 * rate).quantize(0.01m);
    print(price * 3, " + ", tax, " = ", price * 3 + tax);
    let total = 0m;
    for i in 0..10 {
        total += 0.1;
    }
    print(total, " ", total == 1, " ", 1m / 3, " ", 2m ** 100);
    print(Decimal("1.10") * 2, " ", round(2.675m, 2), " ", 7.5m div 2, " ", -7.5m % 2, " ", Decimal(2).sqrt());
}
```

```bash
59.97 + 4.95 = 64.92
1.0 true 0.3333333333333333333333333333 1.267650600228229401496703205E+30
2.20 2.68 3 -1.5 1.414213562373095048801688724
```

Python's and C#'s decimals are written as they write them, and are these:

| Language | Made | Its own names |
|---|---|---|
| Python (`from decimal import Decimal`) | `Decimal("1.5")`, `Decimal(5)`, `Decimal(x)`, `decimal.Decimal(...)` | `quantize(e)`, `quantize(e, rounding=ROUND_HALF_UP)` (and `ROUND_HALF_EVEN`, `ROUND_HALF_DOWN`, `ROUND_UP`, `ROUND_DOWN`, `ROUND_CEILING`, `ROUND_FLOOR`, `ROUND_05UP`), `round(d, n)`, `sqrt`, `normalize`, `to_integral_value`, `adjusted`, `is_zero`, `is_signed`, `copy_abs`, `copy_negate`, `compare`, `max`, `min` |
| C# | `1.5m`, `decimal`, `decimal.Parse("1.5")`, `(decimal)x`, `Convert.ToDecimal(x)`, `decimal.Zero` (`One`, `MinusOne`) | `Math.Round(d, n)` and `decimal.Round` (with `MidpointRounding.AwayFromZero` and C#'s other ways; C#'s rounding adds no zeros: `Math.Round(1.5m, 2)` is 1.5), `Math.Floor`, `Math.Ceiling`, `Math.Truncate`, `Math.Abs`, `decimal.Add` (`Subtract`, `Multiply`, `Divide`, `Remainder`, `Negate`, `Compare`, `Max`, `Min`), `CompareTo`, `Equals`, `ToString()` |

C#'s own decimals keep 28 or 29 digits and print no exponent; these are Python's in both, so `2m / 3
* 3` is 2.000000000000000000000000000 where C# says 2.0000000000000000000000000001.
```c
from decimal import Decimal, ROUND_HALF_UP

fn main() {
    // Python
    let amount = Decimal("1234.56");
    print((amount * Decimal("0.0725")).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP), " ", amount / 7);
    // C#
    decimal price = 19.99m;
    print(Math.Round(price * 1.0825m, 2), " ", Math.Round(2.5m), " ", Math.Round(2.5m, MidpointRounding.AwayFromZero), " ", decimal.Parse("1.50") + 1);
}
```

```bash
89.51 176.3657142857142857142857143
21.64 2 3 2.50
```

### Fractions
Exact rational numbers: Python's `Fraction` (and Go's `big.Rat`, Rust's `Ratio`), a numerator and
a denominator of any size, kept with no common divisor but 1 and the sign on top (`Fraction(6,
-4)` is -3/2). One is made of two whole numbers or big integers (`Fraction(1, 3)`), of its text
(`Fraction("3/12")`, `Fraction("-1.5e-3")`), of a whole number, or of a float's shortest digits
(`Fraction(0.1)` is 1/10: the digits `print(x)` shows, not the float's binary fraction); and a
float written in the code where a fraction is wanted is the fraction its digits write (`f - 0.5`).

- `+ - * / div % **` and comparisons work on them, as Python's: `div` and `%` round toward minus
  infinity (Python's `//`), `**` takes a whole number (a negative one turns it over). A whole
  number or a big integer next to one is made one first (`f * 3`); a float isn't, nor a decimal:
  `f * x` is an error asking which is meant, `float(f)` or `Fraction(x)`.
- `print` shows one as Python's `str` does: `1/3`, `-1/3`, and a whole one as `2`.
- `f.numerator`, `f.denominator`, `is_integer()`; `float(f)` (correctly rounded) and `int(f)`;
  `floor`, `ceil`, `trunc`, `round(f)` (half to even), `round(f, 2)` (a fraction again: 293/100),
  `abs`; `limit_denominator(1000)`: the closest one with a denominator up to 1000.
- The work is done with big integers, the common divisors taken out of what's combined before it's
  multiplied, as Python's are: see [Fractions](examples/fractions) in the tables below.
```c
from fractions import Fraction

fn main() {
    let third = Fraction(1, 3);
    print(third + Fraction(1, 6), " ", third * 3, " ", third - 0.5, " ", Fraction(0.1), " ", third ** -2);
    let h = Fraction(0);
    for k in 1..=10 {
        h += Fraction(1, k);
    }
    print(h, " ", float(h), " ", floor(h), " ", round(h, 2), " ", h.numerator);
    let pi = Fraction("3.14159265358979");
    print(pi.limit_denominator(1000), " ", pi.limit_denominator(10), " ", Fraction(-7, 2) div 2, " ", Fraction(-7, 2) % 2, " ", Fraction(2, 3) < 0.67);
}
```

```bash
1/2 1 -1/6 1/10 9
7381/2520 2.9289682539682538 2 293/100 7381
355/113 22/7 -2 1/2 true
```

Go's and Rust's fractions are written as they write them, and are these:

| Language | Made | Its own names |
|---|---|---|
| Python (`from fractions import Fraction`) | `Fraction(1, 3)`, `Fraction("1/3")`, `Fraction(5)`, `Fraction(x)`, `Fraction.from_float(x)`, `fractions.Fraction(...)` | `numerator`, `denominator`, `limit_denominator(n)` (1000000 if not given), `is_integer`, `round(f, n)` |
| Go (`import "math/big"`) | `big.NewRat(1, 3)`, `new(big.Rat)`, `*big.Rat`, and `z.SetInt64(n)`, `SetInt`, `SetFrac`, `SetFrac64`, `SetString` | `z.Add(x, y)` (and `Sub`, `Mul`, `Quo`, `Neg`, `Abs`, `Inv`, `Set`: each gives `z` the result, and is `z`), `Num`, `Denom`, `Cmp`, `Sign`, `IsInt`, `String` (always with its denominator: `4/1`), `RatString` (`4`), `FloatString(n)` (`n` decimals, half away from zero), `Float64` |
| Rust (`use num_rational::...`) | `Ratio::new(a, b)`, `BigRational::new(a, b)`, `Rational64::new(3, 9)`, `BigRational::from_integer(n)`, `Ratio<BigInt>` | `numer`, `denom`, `recip`, `to_integer`, `floor`, `ceil`, `trunc`, `round` (half away from zero), `fract`, `pow(n)`, `abs`, `signum`, `is_integer`, `is_zero`, `is_positive`, `is_negative`, `clone` |

Each is the same fraction of any size: Rust's `Rational64` doesn't overflow at 64 bits here.
```c
from fractions import Fraction
import "math/big"
use num_rational::{BigRational, Rational64};

fn main() {
    // Python
    print(Fraction("3/12") + Fraction(1, 8), " ", Fraction("-1.5e-3"), " ", round(Fraction(5, 2)), " ", round(Fraction(7, 2)));
    // Go
    x := big.NewRat(1, 3);
    y := new(big.Rat).Add(x, big.NewRat(1, 2));
    print(y, " ", y.FloatString(5), " ", new(big.Rat).SetInt64(4).String(), " ", new(big.Rat).SetInt64(4).RatString(), " ", x.Cmp(y));
    // Rust
    let r = Rational64::new(3, 9);
    print(r.recip(), " ", (r * 7).round(), " ", (r * 7).fract(), " ", r.pow(3), " ", (r - 1).signum());
}
```

```bash
3/8 -3/2000 2 4
5/6 0.83333 4/1 4 -1
3 2 1/3 1/27 -1
```

### Read-only variables, `mut` and `dim`
Variables can change unless they're declared read-only, which every language's way does:

| Read-only | Style |
|---|---|
| `const x = 5;`, `const x: int = 5;`, `const int x = 5;` | C, C++, JavaScript, Rust |
| `let const x = 5;`, `let x: const = 5;`, `let x: const int = 5;`, `x: const = 5` | |
| `let x = 5 as const;` | TypeScript |
| `enum x = 5;` | D |
| `imut x = 5;` | |

A read-only variable needs a value, which can be computed while the program runs
(`const limit = n * 2;`). It can't be assigned, and its address can't be taken, since a pointer
could change it. A read-only pointer can't move, but what it points to can still change.

`mut x = 5;` and `let mut x = 5;` (Rust) say that `x` can change, as any other variable can.
`dim x = 5` and `dim x as Integer = 5` declare variables the Visual Basic way, without a `;`.
Parameters can be read-only too: `fn area(const w: int, const int h)`.
```c
fn main() {
    const limit = 3;
    mut total = 0;
    dim step as Integer = 2
    for (let i = 0; i < limit; i++) {
        total += step;
    }
    print("{} {}\n", limit, total);
}
```

```bash
3 6
```

```text
error: can't assign to `limit`: it's read-only
 --> loop.sf:6:9
  |
2 |     const limit = 3;
  |     ----- `limit` is read-only because of this `const`
...
6 |         limit = 10;
  |         ^^^^^^^ assigned here
  |
  = help: to change `limit`, declare it as a variable: `let limit = ...;` (or `mut limit = ...;`)
```

### Global variables
A variable declared outside every function is global: declare it the way you declare a local
(`int count = 0;`, `let`, `var`, `const`), or with Rust's `static` (read-only) and `static mut`.
Globals are set top to bottom before `main` runs, so a global's value can be anything, even a call;
every function can use them, wherever they're declared, and a local of the same name hides one.
```c
int calls = 0;
const LIMIT = 3;
static mut TOTAL: int = 100;
let table = make_table();             // computed before main

fn make_table() -> int {
    calls += 1;
    return LIMIT * 10;
}

fn spend(amount: int) {
    TOTAL -= amount;
    calls += 1;
}

fn main() {
    for i in 1..=LIMIT {
        spend(i);
    }
    print("{} {} {}", TOTAL, table, calls);
}
```

```bash
94 30 4
```

## Arrays
An array holds a fixed number of values, and is written the way C, Rust, Go or Python write one.
Like a struct, an array is a value: assigning, passing or returning one copies it. Where a pointer
is needed, it's the address of its first value, as in C (`int a[]` parameters, `*int`, `a + 1`).
Every index is checked: `a[10]` on an array of 10 stops the program with
`error: index 10 is out of range for an array of 10 at prog.sf:5:7` (and doesn't compile if `10` is
written in the code). `len(a)`, `a.len()` and `a.length` give its size, `for x in a` goes through its
values, `==` compares them all, and `print` shows them as `[1, 2, 3]`. An array given values
written out (`let d = [0; 3]`, `b = [5, 6, 7, 8]`) is made where its variable is, not in a
temporary that's then copied there, and an array of zeroes is cleared.

An array's functions work on the array itself, in each language's way of writing them
([`arrays.sf`](src/frontend/arrays.sf)), and those that make a list of its values give a new
list, the array staying as it was:

- Searching: `x in a` (and `x not in a`), `a.contains(&x)` (Rust), `a.includes(x)`
  (JavaScript), `a.index(x)` and `a.indexOf(x)` (where the first value equal to `x` is, or -1,
  as a list's), `a.count(x)`, and Rust's `a.first()` and `a.last()` (optionals).
- Changing it: `a.sort()`, `a.sort_by_key(|x| ...)`, `a.reverse()`, `a.fill(x)`,
  `a.swap(i, j)`, `a.rotate_left(k)` and `a.rotate_right(k)`.
- Lists of its values: a part, `a[1:3]`, `a[1..3]`, `a[-2:]`, `a.slice(1, 3)` (a copy, as
  Python's); `a.to_vec()`, `list(a)`, `a + b`, `reversed(a)`; `a.iter()`, and a list's functions
  after it (`a.iter().map(f).filter(g).sum()`); `a.map(f)`, `a.filter(f)`, `a.windows(2)`,
  `a.chunks(2)`, and `a.join(", ")` of strings.
- With functions: `a.any(f)` and `a.all(f)` (JavaScript's `some` and `every`), `a.forEach(f)`,
  and Rust's `a.iter().position(|x| ...)`.
```c
fn total(values: [int; 4]) -> int {
    let sum = 0;
    for x in values {
        sum += x;
    }
    return sum;
}

fn main() {
    int a[4] = {1, 2, 3};             // C: the rest are 0
    let b: [int; 4] = [5, 6, 7, 8];   // Rust
    var c [3]float;                   // Go: zeros
    let d = [0; 3];                   // Rust: three zeros
    let names = ["ann", "bob"];       // Python, JavaScript
    print(a, b, c);
    print("{} {:?}", d, names);

    let e = b;                        // a copy
    e[0] = 50;
    print("{} {} {} {}", b[0], e[0], b == e, total(b));
    print("{} {} {}", len(a), b.len(), names.length);

    let grid: [[int; 3]; 2] = [[1, 2, 3], [4, 5, 6]];
    for i, row in enumerate(grid) {
        print("{} {} {}", i, row, row[2]);
    }
}
```

```bash
[1, 2, 3, 0][5, 6, 7, 8][0.0, 0.0, 0.0]
[0, 0, 0] ["ann", "bob"]
5 50 false 26
4 4 2
0 [1, 2, 3] 3
1 [4, 5, 6] 6
```

```c
struct Score { name: string, points: int }

fn main() {
    let a: [int; 6] = [5, 3, 9, 1, 7, 3];
    print(9 in a, " ", a.index(7), " ", a.count(3), " ", a.first());
    a.sort();
    a.swap(0, 5);
    print(a, " ", a[1:4], " ", a + [0], " ", a.iter().map(|x| x * 2).sum());
    let scores = [Score { name: "ann", points: 7 }, Score { name: "bob", points: 4 }];
    scores.sort_by_key(|s| s.points);
    print(scores[0].name, " ", scores.map(|s| s.points), " ", scores.any(|s| s.points > 5));
}
```

```bash
true 4 2 Some(5)
[9, 3, 3, 5, 7, 1] [3, 3, 5] [9, 3, 3, 5, 7, 1, 0] 56
bob [4, 7] true
```

## Vectors
A vector holds a few numbers of one type side by side, from 2 to 64 of them in at most 64 bytes,
and arithmetic works on all of them at once, lane by lane, as on each one alone: an `i32x4`'s
lanes wrap around as ints do and a `u8x16`'s as bytes do, and a float's lanes are rounded as
floats are. They're written as Rust's `std::simd` writes them (`i8x16` up to `f64x8`, or
`Simd<i32, 4>`) and as C's vector extension does (`typedef int v4si __attribute__((vector_size(16)));`).
A number on either side of an operator stands for a vector of it; comparisons give a mask, a
vector of -1 where they hold and 0 where they don't, with `.select(a, b)`, `.any()` and `.all()`.
`v[i]` is a lane, `.sum()`, `.min()` and `.max()` put the lanes together (a sum of floats adds them
in order, from the first lane), `.swizzle([...])` picks lanes and `.rotate_left(n)` moves them;
`i32x8::load(a, i)` and `a.simd(i)` read an array's (or a pointer's) values from index `i` on,
checked as `a[i]` is, and `v.store(a, i)` writes them back. A vector's values are a fixed array's,
so every target and level gives the same results; at `-O3` the loops that work on them are done in
vector registers (see [Optimizing](#optimizing) and `--cpu`).
```c
typedef float v4sf __attribute__((vector_size(16)));

fn main() {
    let a = i32x4(1, -2, 3, 4);           // Rust's names
    let b: Simd<i32, 4> = [10, 20, 30, 40];
    let c = a * b + 1;                    // lane by lane; 1 is 1 in every lane
    print(c, " ", c[2], " ", c.sum());

    let big = a > 2;                      // a mask: -1 where it holds
    print(big, " ", big.select(a, b), " ", big.any(), " ", big.all());

    v4sf v = {1.5, 2.5, 3.5, 4.5};        // C's vector extension
    let w = f32x4::splat(2.0);
    print(v * w, " ", (v * w).sum(), " ", v.max(w));

    let bytes = u8x16(250) + 10;          // bytes wrap around
    print(bytes[0], " ", a.swizzle([3, 2, 1, 0]), " ", a.rotate_left(1), " ", a as f32x4);

    int values[8] = {3, 1, 4, 1, 5, 9, 2, 6};
    let x = i32x4::load(values, 4);      // values[4..8]
    (x * 10).store(values, 0);
    print(x, " ", values);
}
```

```bash
[11, -39, 91, 161] 91 224
[0, 0, -1, -1] [10, 20, 3, 4] true false
[3.0, 5.0, 7.0, 9.0] 24.0 [2.0, 2.5, 3.5, 4.5]
4 [4, 3, -2, 1] [-2, 3, 4, 1] [1.0, -2.0, 3.0, 4.0]
[5, 9, 2, 6] [50, 90, 20, 60, 5, 9, 2, 6]
```

## Pointers
### Pointers and arrays
`malloc` hands back memory, and `a[i]` is the same as `*(a + i)`.
```c
fn main() {
    let a, idx = 0;
    a = malloc(10 * 4); // Allocate memory for 10 integers
    while (idx < 10) {
        *(a + idx) = idx;
        idx += 1; // Increment the index
    }

    idx = 0;
    while (idx < 10) {
        print(*(a + idx)); // Print the value at the current index
        idx += 1; // Increment the index
    }

    free(a); // Free the allocated memory
}
```

```bash
0
1
2
3
4
5
6
7
8
9
```

### Taking an address and writing through it
```c
fn main() {
    let x, p;
    x = 7;
    p = &x;          // p holds the address of x
    *p = 99;         // writes through the pointer
    print("x = {}", x);      // → x = 99
}
```

```bash
x = 99
```

### Passing a raw pointer into a function
```c
fn inc_first(*arr) {          // parameter syntax sugar
    arr[0] = arr[0] + 1;      // bracket → *(arr + 0)
}

fn main() {
    let a;
    a = malloc(4);            // room for one i32
    a[0] = 10;
    inc_first(a);             // by pointer
    print("value = {}", a[0]);    // → value = 11
}
```

```bash
value = 11
```

### Function that returns a pointer
```c
fn make_array(n) -> *int {    // returns a pointer to ints
    let p;
    p = malloc(n * 4);        // n × i32
    return p;                 // implicit & not needed
}

fn main() {
    let nums;
    nums = make_array(3);     // the pointer comes back in a register
    nums[0] = 5;
    nums[1] = 8;
    nums[2] = 13;
    print("Value is: {}", nums[1]);     // → 8
}
```

```bash
Value is: 8
```

### Pointers with types
A pointer steps over whole elements: `p + 1` is the next `int`, and `q - p` counts the elements
between two pointers.
```c
int* squares(int n) {                 // returns a pointer to n ints
    int* p = malloc(n * sizeof(int));
    for i in 0..n {
        p[i] = i * i;
    }
    return p;
}

fn swap(a: *int, b: *int) {
    let t = *a;
    *a = *b;
    *b = t;
}

fn main() {
    let sq: *int = squares(5);
    let last: *int = sq + 4;
    print("{} {}\n", *last, last - sq);
    swap(sq, last);
    print("{} {}\n", sq[0], sq[4]);
}
```

```bash
16 4
16 0
```

### Pointer-to-pointer (**)

```c
fn flip_first(**pp) {         // double dereference
    (*pp)[0] = -(*pp)[0];
}

fn main() {
    let arr, pp;
    arr = malloc(4);          // one int
    arr[0] = 42;
    pp = &arr;                // address of the *variable* arr
    flip_first(pp);           // changes arr[0] through **pp
    print("Value is: {}", arr[0]);      // → -42
}
```

```bash
Value is: -42
```

### Manual pointer arithmetic (no [] sugar)
```c
fn sum_three(*base) -> int {
    let total;
    total = *(base + 0) + *(base + 1) + *(base + 2);
    return total;
}

fn main() {
    let a;
    a = malloc(3 * 4);
    a[0] = 3;  a[1] = 4;  a[2] = 5;
    print("sum = {}", sum_three(a));   // → sum = 12
}
```

```bash
sum = 12
```

### Mixing &, *, and [] in a single expression
```c
fn main() {
    let buf, p, q;
    buf = malloc(2 * 4);     // buf : *int
    p   = &buf;              //  p : **int
    (*p)[1] = 17;            // deref once, index into the array
    q = &(*p)[1];            // q : *int  → address of that element
    print("Value is: {}", *q);         // → 17
}
```
```bash
Value is: 17
```

### Iterating over an array with a pointer variable
```c
fn main() {
    let data, i, ptr;
    data = malloc(4 * 4);
    data[0] = 10; data[1] = 20; data[2] = 30; data[3] = 40;

    i = 0;
    ptr = data;              // start pointer

    while (i < 4) {
        print("{}", *ptr);   // dereference
        ptr = ptr + 1;       // the next int, 4 bytes further
        i = i + 1;
    }
}
```
```bash
10
20
30
40

```

### Pointers' Fun
```c
fn inc_all(arr, count) {
    let i = 0, p = arr;
    while (i < count) {
        *p = *p + 1;
        p  = p + 1;
        i  = i + 1;
    }
}

fn flip_first(**pp) {
    (*pp)[0] = -(*pp)[0];
}

fn sum(arr, count) -> int {
    let i = 0, total = 0, p = arr;
    while (i < count) {
        total = total + *p;
        p = p + 1;
        i = i + 1;
    }
    return total;
}

fn main() {
    let n = 10;
    let a = malloc(4 * n);

    let i = 0;
    while (i < n) {
        *(a + i) = i * 2;
        i = i + 1;
    }

    i = 0;
    while (i < n) {
        print("{} ", a[i]);
        i = i + 1;
    }
    print("\n");

    inc_all(a, n);

    i = 0;
    let p = a;
    while (i < n) {
        print("{} ", *p);
        p = p + 1;
        i = i + 1;
    }
    print("\n");

    let pp = &a;
    flip_first(pp);
    print("after flip: {}\n", a[0]);

    let total = sum(a, n);
    print("sum = {}\n", total);

    free(a);
}
```

```bash
0 
2
4
6
8
10
12
14
16
18

1
3
5
7
9
11
13
15
17
19

after flip: -1
sum = 98
```

### sizeof
`sizeof(T)` is the size of a type in bytes: 4 for an `int`, a `u32`, a `char` or an `f32`, 1 for a `u8` or a
`bool`, 2 for an `i16`, 8 for a `float`, an `i64` or a `u64`, and 8 for a pointer on 64-bit targets (4 on 32-bit).
```c
fn main() {
    let a;
    a = malloc(1 * sizeof(int));
    a[0] = 42;
    print(*a);
}
```

```bash
42
```

## Structs
### Declaring and making structs
A struct is declared the way C, Rust or TypeScript declares one (or as a `class`, below), and made
the way C, Rust, Python or TypeScript makes one; fields left out are 0. Structs are values, as in
C and Rust: assigning, passing or returning one copies it. A pointer shares one (`&p`, `*Point`),
and `p.x` reaches through it (so does C's `p->x`). `==` compares every field, and `print` shows a
struct as Rust's `{:?}` does.
```c
struct Point { x: int, y: int }       // Rust
struct Size { int w, h; };            // C
type Pixel = { r: u8, g: u8, b: u8 }  // TypeScript

fn grow(s: *Size) {                   // through a pointer: the caller's struct
    s.w += 1;
    s->h += 1;
}

fn main() {
    let a = Point { x: 1, y: 2 };       // Rust
    let b = Point(3, 4);                // Python, or Point(x=3, y=4)
    Point c = {5, 6};                   // C, or { .x = 5, .y = 6 }
    let d: Point = { x: 7 };            // TypeScript; y is 0
    print("{} {}", a, b);
    print("{} {:?}", c, d);

    let e = a;                          // a copy
    e.x = 100;
    print("{} {} {} {}", a.x, e.x, a == e, a == Point(1, 2));

    let s = Size { w: 1, h: 1 };
    grow(&s);
    print(s);
    let p: Pixel = { r: 255 };
    print(p);
}
```

```bash
Point { x: 1, y: 2 } Point { x: 3, y: 4 }
Point { x: 5, y: 6 } Point { x: 7, y: 0 }
1 100 false true
Size { w: 2, h: 2 }
Pixel { r: 255, g: 0, b: 0 }
```

### Methods
Methods go in `impl` blocks (Rust) or inside the struct: with `fn` and a `self` parameter (`self`,
`&self` and `&mut self` all mean the struct itself, so a method can change it), TypeScript's
`area(): float { ... }` with `this`, or C++'s `float area() { ... }`. A method without `self` (or a
`static` one) belongs to the type: `Counter::new(5)` or `Counter.new(5)`. A constructor
(TypeScript's `constructor(...)`, Python's `fn __init__(self, ...)` or C++'s `Point(...)`) runs when
`Temperature(...)` or `new Temperature(...)` makes one.
```c
struct Counter {
    count: int,
    step: int,
    fn tick(&mut self) {              // Rust, inside the struct
        self.count += self.step;
    }
}

impl Counter {                        // Rust
    fn new(step: int) -> Counter {
        return Counter { step };
    }
    fn twice(&self) -> int {
        return self.count * 2;
    }
}

class Temperature {                   // TypeScript
    celsius: float;
    constructor(f: float) {
        this.celsius = (f - 32.0) * 5.0 / 9.0;
    }
    fahrenheit(): float {
        return this.celsius * 9.0 / 5.0 + 32.0;
    }
}

fn main() {
    let c = Counter::new(5);
    c.tick();
    c.tick();
    print("{} {}", c.count, c.twice());
    let t = Temperature(212.0);
    print("{} {}", t.celsius, t.fahrenheit());
}
```

```bash
10 20
100.0 212.0
```

### Traits and interfaces
A trait (Rust's `trait`, TypeScript's `interface`) lists methods, which can have a default body,
and fields. A struct fits it by having them, as in TypeScript and Go, or says that it does (`impl
Shape for Circle`, `class Square implements Shape`, `struct Square: Shape`), which is then checked.
A variable, parameter, field or array of a trait's type holds a view of any struct that fits:
calling a method runs that struct's own, found while the program runs, and the view sees the struct
itself, not a copy (as Rust's `&dyn Shape` does).
```c
trait Shape {                         // Rust
    fn area(&self) -> float;
    fn describe(&self) {              // a default method
        print("area {:.2}", self.area());
    }
}

interface Named {                     // TypeScript: a field
    name: string;
}

struct Circle { r: float, name: string }
impl Shape for Circle {               // says it fits, which is checked
    fn area(&self) -> float {
        return 3.14159 * self.r * self.r;
    }
}

class Square {                        // fits Shape and Named without saying so
    side: float;
    name: string;
    area(): float {
        return this.side * this.side;
    }
}

fn total(shapes: *Shape, n: int) -> float {
    let sum = 0.0;
    for i in 0..n {
        sum += shapes[i].area();      // each struct's own `area`
    }
    return sum;
}

fn main() {
    let c = Circle { r: 1.0, name: "circle" };
    let s = Square { side: 2.0, name: "square" };
    let shapes: *Shape = malloc(sizeof(Shape) * 2);
    shapes[0] = c;
    shapes[1] = s;
    print("{:.2}", total(shapes, 2));
    c.describe();
    shapes[1].describe();

    let n: Named = s;
    print("{} {}", n.name, n);
    s.side = 3.0;                     // the view sees `s` itself
    print(shapes[1].area());
}
```

```bash
7.14
area 3.14
area 4.00
square Square { side: 2.0, name: "square" }
9.0
```

### Operators
A struct gets `+`, `-`, `*`, `/`, `%`, `div`, `&`, `|`, `^`, `<<`, `>>`, `<`, `<=`, `>`, `>=`, `==`, `!=` and `-` alone by
having the method that each language calls for it:
- Python's `__add__`, `__sub__`, `__mul__`, `__truediv__`, `__eq__`, `__lt__`, `__neg__`, ...;
- C++'s `operator+`, `operator-()` and so on;
- Rust's `add`, `eq`, `neg`, ... in an `impl` of the operator's trait (`impl Add for Complex`).

`a + b` then calls `a`'s method with `b`. A number on the left of a struct calls the struct's
Python method for that side (`2 * z` is `z.__rmul__(2)`). `!=` without a method of its own is
`==`'s opposite. As everywhere else in Surf, the left side is worked out first.

More of Python's methods:
- `a @ b`, Python's matrix product, calls `__matmul__`.
- A static `__coerce__(x: float)` makes a number into the struct. Then a number on either
  side of its operators works without the `__r...__` methods: `z + 1` and `2 - z` are
  `z + S.__coerce__(1)` and `S.__coerce__(2) - z`.
- `__str__` (or `__repr__`, `toString`, `to_string`, `ToString`) is how `print`, `str(x)` and
  `f"{x}"` show it.
- `abs(x)` calls `__abs__`, and `sqrt(x)`, `exp(x)`, `floor(x)`, ... call the method of that
  name.
```c
use std::ops::{Add, Mul, Neg};

struct Complex { re: float, im: float }

impl Add for Complex {
    type Output = Complex;
    fn add(self, o: Complex) -> Complex {
        return Complex { re: self.re + o.re, im: self.im + o.im };
    }
}
impl Mul for Complex {
    type Output = Complex;
    fn mul(self, o: Complex) -> Complex {
        return Complex { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re };
    }
}
impl Neg for Complex {
    type Output = Complex;
    fn neg(self) -> Complex { return Complex { re: -self.re, im: -self.im }; }
}

class Money:                          # Python
    def __init__(self, cents: int):
        self.cents = cents
    def __add__(self, o: Money) -> Money:
        return Money(self.cents + o.cents)
    def __rmul__(self, k: int) -> Money:
        return Money(self.cents * k)
    def __lt__(self, o: Money) -> bool:
        return self.cents < o.cents

class Frac {                          // C++
public:
    int n, d;
    Frac(int a, int b) { n = a; d = b; }
    Frac operator+(const Frac& o) const { return Frac(n * o.d + o.n * d, d * o.d); }
    bool operator==(const Frac& o) const { return n * o.d == o.n * d; }
};

fn main() {
    let i = Complex { re: 0.0, im: 1.0 };
    let z = i * i + -i;
    print(z.re, " ", z.im);
    let price = Money(250);
    let total = 3 * price + Money(99);
    print(total.cents, " ", total < price);
    Frac half(1, 2);
    print(half + half == Frac(1, 1), " ", half != Frac(2, 4));
}
```

```bash
-1.0 -1.0
849 false
true false
```

### Complex numbers
`complex` is Python's: `3 + 4j`, `2.5j`, `complex(1, -2)`, `complex(2)`. Its parts are `.real`
and `.imag`. It works with:
- `+ - * /`, with a number on either side;
- `==`, `abs(z)`, `sqrt(z)` (the root with a real part that isn't negative) and
  `z.conjugate()` (or `z.conj()`);
- C99's `creal`, `cimag`, `cabs`, `carg` and `csqrt`.

It prints as Python prints it, `(3+4j)` or `4j`. A product rounds its parts as `a*c - b*d` and
`a*d + b*c`, and a quotient is worked out by Smith's method, as C does, so results are the same
on every system. `complex` is written in Surf ([`complex.sf`](src/frontend/complex.sf)), using
the methods above.
```c
fn main() {
    let z = 3 + 4j;
    let w = complex(1, -2);
    print(z * w, " ", z / w, " ", 1j * 1j, " ", 2 * z + 1);
    print(abs(z), " ", z.conjugate(), " ", z.real, " ", sqrt(-4 + 0j));
    let roots = [1 + 0j, -0.5 + 0.8660254037844386j, -0.5 - 0.8660254037844386j];
    print(f"a cube root of 1: {roots[1]}, cubed {roots[1] * roots[1] * roots[1]}");
}
```

```bash
(11-2j) (-1+2j) (-1+0j) (7+8j)
5.0 (3-4j) 3.0 2j
a cube root of 1: (-0.5+0.8660254037844386j), cubed (0.9999999999999998+1.1102230246251565e-16j)
```

### Matrices
`Matrix<T>` is numpy's 2-D array, for any type of number: bools, whole numbers, floats and
`complex`. It's written in Surf ([`matrix.sf`](src/frontend/matrix.sf)) and added to a program
that uses it. As in numpy:
- Operators work value by value (`a * b`), and `a @ b` is the matrix product.
- A number can be on either side, and a row or a column is stretched to fit a matrix
  (broadcasting).
- A result has numpy's type for its two sides: `Matrix<int> + Matrix<float>` is a
  `Matrix<float>`, `+ 1j` makes it complex, and `/`, `inv`, `det`, ... give floats from whole
  numbers.
- Comparisons give a `Matrix<bool>`: `(a > 0).all()`.
- It prints as numpy prints an array.
- A matrix assigned to another variable is the same matrix; `m.copy()` makes a new one.

Making them:
- `Matrix<int>::of(2, 2, [1, 2, 3, 4])` (the values row after row), `zeros(r, c)`,
  `ones(r, c)`, `full(r, c, x)`, `eye(n)`.

Using them:
- `m.rows`, `m.cols`, `m.get(i, j)` (negative counts from the end), `m.set(i, j, x)`.
- `m.T` (or `m.transpose()`), `m.row(i)`, `m.col(j)`, `m.reshape(r, c)`.
- `sum`, `prod`, `mean`, `min`, `max`, `any`, `all`, `trace`, `norm`, `allclose(b)`.

Linear algebra, as methods or as numpy's functions (`m.det()` or `det(m)`):
- `det`, `inv`, `solve(a, b)`, `power(n)`, `rank`;
- `qr()` (`.q`, `.r`), `cholesky()`, `eigh()` (`.values` from the smallest, `.vectors`),
  `svd()` (`.u`, `.s` from the largest, `.vt`);
- `eig()` and `eigvals()`, whose eigenvalues are always `complex`, since a real matrix's may be.

`qr`, `cholesky`, `eigh` and `svd` take real numbers. Where numpy would raise an error (shapes
that don't fit, a singular matrix), the program stops with numpy's message.
```c
fn main() {
    let a = Matrix<int>::of(2, 2, [1, 2, 3, 4]);
    let b = Matrix<float>::of(2, 2, [0.5, -1.5, 2.25, 4.0]);
    print(a + b);
    print(a @ a, " ", a / 2);
    print(a > 2, " ", (a > 0).all());
    print(Matrix<int>::of(1, 3, [10, 20, 30]) + Matrix<int>::of(2, 1, [1, 2]));
    print(a.det(), " ", a.inv());
    let s = a.svd();
    print(s.s, " ", (s.u @ (Matrix<int>::eye(2) * s.s) @ s.vt).allclose(a));
    print(Matrix<int>::of(2, 2, [0, -1, 1, 0]).eigvals());
}
```

```bash
[[1.5  0.5 ]
 [5.25 8.  ]]
[[ 7 10]
 [15 22]] [[0.5 1. ]
 [1.5 2. ]]
[[False False]
 [ True  True]] true
[[11 21 31]
 [12 22 32]]
-2.0000000000000004 [[-2.   1. ]
 [ 1.5 -0.5]]
[[5.4649857  0.36596619]] true
[[0.+1.j 0.-1.j]]
```

#### numpy's way
With `import numpy as np` (or `from numpy import array, zeros`), matrices are written as in
numpy, and give numpy's results to the last digit, printed as numpy prints them. A 1-D array is
a `Vector<T>`, a 2-D one a `Matrix<T>`; a third dimension is an error that says so.
- Making them: `np.array([...])` (a list of numbers makes a vector, a list of rows a matrix),
  `np.zeros((r, c))` or `np.zeros(n)`, `ones`, `full`, `empty`, `eye`, `identity`,
  `np.arange(stop)` (and `(start, stop, step)`), `np.linspace(a, b, n)`, with `dtype=int`.
- `x.shape`, `x.ndim`, `x.size`, `x.dtype`, `len(x)`, `x.T`, `x.reshape(r, c)` (`-1` works one
  out), `flatten`, `ravel`, `tolist`, `copy`.
- `m[i, j]`, `m[i]` (a row, a vector), `m[:, j]` (a column), slices with steps on either side
  (`m[::2, 1::2]`, `v[::-1]`); negative indexes count from the end.
- Writes go into the matrix: `m[i] = v`, `m[:, j] = 0`, `m[1:, :2] += 100`, `m[i][j] = x`; a
  number, or a row or column, is stretched to fit. A slice read is a copy, not a view: after
  `r = m[0]`, `r[1] = 5` leaves `m` as it was.
- Operators value by value with a number or a vector on either side, `@` the matrix product (of
  two vectors, their dot product), and `np.dot`, `np.matmul`, `np.trace`, `np.linalg.norm`,
  `np.linalg.det`, `inv`, `solve`, ... as the methods above.
- Reductions of all the values or along an axis, as methods or numpy's functions: `sum`, `prod`,
  `mean`, `std`, `var`, `min`, `max`, `argmin`, `argmax`, `any`, `all`, `cumsum`, `cumprod`,
  with `axis=` (`0` down the columns, `1` or `-1` along the rows), `keepdims=True` and `ddof=`
  (`m.sum(axis=0)`, `np.mean(m, axis=1)`, `m.max(axis=1, keepdims=True)`, `v.std(ddof=1)`).
  Sums, means and variances are numpy's to the last digit: it adds a row's values pairwise and
  the rows one after another, and so does Surf. A `nan` is numpy's too (`max` gives it,
  `argmax` its place); `@`, `dot` and `linalg` add in the plain order, where numpy has a BLAS
  library do it, in an order of its own on each machine, so long rows may differ there in the
  last digit.
- `for row in m` goes through the rows, `for x in v` through the values.

Errors are numpy's (`index 5 is out of bounds for axis 0 with size 3`, `operands could not be
broadcast together with shapes (3,4) (3,)`); with `--no-checks`, shapes and indexes aren't
checked, as an array's indexes aren't.
```c
import numpy as np

fn main() {
    let m = np.arange(12).reshape(3, 4);
    let v = np.array([0.5, 1.5, 2.5, 3.5]);
    print(m.shape, " ", v.shape, " ", m.dtype, " ", len(m));
    print(m[1, 2], " ", m[-1], " ", m[:, 1]);
    print(m[::2, 1::2]);
    print(m * 2 - v);
    m[0] = 7;
    m[:, -1] = np.array([10, 20, 30]);
    m[1:, :2] += 100;
    print(m);
    print(v @ v, " ", np.linalg.norm(v), " ", (m.T @ m).trace());
    for row in m[1:] {
        print(row.sum(), " ", row.mean());
    }
    print(np.linspace(0, 1, 5), " ", np.ones(3) / 4);
    print(m.sum(axis=0), " ", m.mean(axis=1), " ", m.argmax(axis=1), " ", m.std(), " ", m.cumsum(axis=1)[-1]);
}
```

```bash
(3, 4) (4,) int64 3
6 [ 8  9 10 11] [1 5 9]
[[ 1  3]
 [ 9 11]]
[[-0.5  0.5  1.5  2.5]
 [ 7.5  8.5  9.5 10.5]
 [15.5 16.5 17.5 18.5]]
[[  7   7   7  10]
 [104 105   6  20]
 [108 109  10  30]]
21.0 4.58257569495584 47069
235 58.75
257 64.25
[0.   0.25 0.5  0.75 1.  ] [0.25 0.25 0.25]
[219 221  23  60] [ 7.75 58.75 64.25] [3 1 1] 44.9767686947631 [108 217 227 257]
```

### Type aliases and new types
An alias is another name for a type, written the way C (`typedef`), Rust and TypeScript (`type ... =`)
or C++ (`using`) write one: it's the same type, and mixes with it freely. Go's `type Celsius float`,
without `=`, makes a new type instead: a type of its own, which mixes only with itself and with
numbers written in the code, so a `Celsius` can't be added to a `float` by mistake. `Celsius(x)` and
`float(c)` convert, arithmetic on a `Celsius` gives a `Celsius`, `print` shows its value, and like a
struct, a new type can have methods and fit traits.
```c
typedef float Meters;                 // C
type Seconds = float;                 // Rust, TypeScript
using Count = int;                    // C++
type Celsius float                    // Go: a type of its own

impl Celsius {
    fn fahrenheit(self) -> float {
        return float(self) * 9.0 / 5.0 + 32.0;
    }
}

fn speed(d: Meters, t: Seconds) -> float {
    return d / t;
}

fn main() {
    let d: Meters = 100.0;
    let t: float = 9.58;              // an alias mixes with its type
    print("{:.2}", speed(d, t));

    let c: Celsius = 21.5;            // a number written in the code mixes in
    c += 1.5;
    print("{} is {} F", c, c.fahrenheit());
    let n: Count = int(c);            // conversions both ways
    print("{} {}", n, Celsius(n) * 2);
}
```

```bash
10.44
23.0 is 73.4 F
23 46.0
```

## Enums
An enum is a type whose values are one of a few named ones. Declare it the way you know:

| Style | Example |
|---|---|
| C, C++ | `enum Color { Red, Green = 5, Blue };`, `typedef enum { ... } Color;`, `enum class Color { ... }` |
| Rust | `enum Color { Red, Green }`, methods in `impl Color { ... }`, values that carry data |
| TypeScript | `enum Color { Red, Green }`, `enum Tone { Soft = "pp" }`, `type Way = "up" \| "down";` |
| Java | `enum Planet { MERCURY, VENUS; ... methods ... }` |
| Python | `class Fruit(Enum):` with `APPLE = 1`, `PEAR = auto()` under it |
| Go | `type Weekday int` and `const ( Monday Weekday = iota; Tuesday )` |

A value is named `Color::Red`, `Color.Red`, or just `Red` when only one enum has a `Red` (if two
do, the error says to write which). An enum is a type of its own, not a number: `print` shows a
value's name, `==` and `<` compare two values of one enum, and `c + 1` or `int n = c` is an
error. `c as int` gives its number and `Color(5)` the value with that number (one no value has
stops the program, saying where); `c.name`, `c.value` and `c.ordinal` are its name, its number
(or its text, in an enum of strings) and its place. C's `enum { A, B };` without a name gives
names to ints, and so does Go's `const ( KB = 1 << iota; MB )`.

Rust's enums carry data: `Circle(float)`, `Rect { w: int, h: int }`. Such a value is made as it's
declared (`Circle(2.5)`, `Rect { w: 3, h: 4 }`), printed that way, compared whole with `==`, and
taken apart by [`match`](#match-and-switch).
```c
enum Color { Red, Green = 5, Blue };            // C: numbers count up from what's written

enum Shape {                                    // Rust: values can carry data
    Circle(float),
    Rect { w: int, h: int },
    Dot,
}

impl Shape {
    fn area(self) -> float {
        return match self {
            Circle(r) => 3.14159 * r * r,
            Rect { w, h } => float(w * h),
            Dot => 0.0,
        };
    }
}

class Fruit(Enum):                              // Python
    APPLE = 1
    PEAR = auto()

type Way = "up" | "down";                       // TypeScript: one of these strings

fn main() {
    let c = Red;
    let d = Color::Blue;
    print(c, " ", d, " ", Color.Green, " ", c == Red, " ", c < d);
    print(d as int, " ", Color(5), " ", d.name, " ", Fruit.PEAR, " ", Fruit.PEAR.value);

    let shapes = [Circle(1.0), Rect { w: 3, h: 4 }, Dot];
    for s in shapes {
        print(s, " has area ", s.area());
    }
    print(shapes[1] == Rect { w: 3, h: 4 }, " ", shapes[0] == Dot);

    Way w = "up";
    print(w, " ", w == "up");
}
```

```bash
Red Blue Green true true
6 Green Blue PEAR 2
Circle(1.0) has area 3.14159
Rect { w: 3, h: 4 } has area 12.0
Dot has area 0.0
true false
up true
```

### match and switch
One of several blocks runs, chosen by a value:

| Style | Example | What runs |
|---|---|---|
| Rust | `match x { 1 => a(), 2 \| 3 => b(), _ => c() }` | the first case that fits |
| Python | `match x:` with `case 1:`, `case 2 \| 3:`, `case _:` under it | the first case that fits |
| C, C++, Java, JavaScript | `switch (x) { case 1: ...; break; default: ... }` | from the case that fits on, until a `break` |
| Go | `switch x { case 1, 2: ... default: ... }` | the case that fits |
| Java | `switch (x) { case A, B -> ...; default -> ...; }` | the case that fits |
| Kotlin | `when (x) { 1 -> ...; in 2..9 -> ...; else -> ... }` | the first case that fits |

A case's pattern is a value (`1`, `'a'`, `"yes"`, `Color::Red`), a range (`1..=9`, `'a'..='z'`,
C's `case 1 ... 9:`), several of those (`1 | 2`), `_` for anything, or a name that stands for the
value (`n`, `n @ 1..=9`, Python's `1 | 2 as n`), maybe with a condition (`n if n > 100`). It can
also take a value apart: an enum's data (`Circle(r)`, `Rect { w, h }`), a struct's fields
(`Point { x: 0, y }`, Python's `Point(x=0, y=y)`) and an array's values (`[first, _, last]`,
`[first, ..]`), each part a pattern again.

A `match` has to take every value: each of an enum's, or anything (`_`); the error names what's
left out, so a value added to an enum shows every `match` that forgot it. C's `switch` stays
C's: if no case fits, nothing runs.

A `match` is a value too (`let name = match c { Red => "red", _ => "other" };`), anywhere a
value can be; a case is then an expression, or a block that ends with its value. So are Kotlin's
`when` and Java's `switch` with `->` (whose block gives its value with `yield`).
```c
enum Token { Number(int), Word(string), End }
struct Point { x: int, y: int }

fn size(n: int) -> string {                     // Rust: one case runs
    match n {
        0 => return "zero",
        1 | 2 => return "small",
        3..=9 => return "digit",
        big if big > 1000 => return "huge",
        _ => return "many",
    }
}

fn days(month: int) -> int {                    // C: a case falls into the next until `break`
    let n = 31;
    switch (month) {
        case 2:
            n -= 2;
        case 4: case 6: case 9: case 11:
            n -= 1;
            break;
        default:
            break;
    }
    return n;
}

fn kind(c: char) -> string {                    // Python
    match c:
        case 'a' | 'e' | 'i' | 'o' | 'u':
            return "vowel"
        case _:
            return "other"
}

fn show(t: Token) -> string {                   // a value, with what each case takes out
    return match t {
        Number(n) if n < 0 => f"minus {-n}",
        Number(n) => str(n),
        Word(w) => "'" + w + "'",
        End => "end",
    };
}

fn main() {
    print(size(0), " ", size(2), " ", size(7), " ", size(50), " ", size(5000));
    print(days(1), " ", days(2), " ", days(4), " ", kind('e'), " ", kind('x'));
    print(show(Number(42)), " ", show(Number(-3)), " ", show(Word("hi")), " ", show(End));

    let p = Point { x: 0, y: 7 };
    match p {
        Point { x: 0, y } => print("on the y axis at ", y),
        Point { x, y } => print(x, ",", y),
    }
    let n = 7;
    let parity = when (n % 2) { 0 -> "even"; else -> "odd" };       // Kotlin
    let luck = switch (n) { case 7 -> "lucky"; default -> "plain"; };  // Java
    print(parity, " ", luck);
}
```

```bash
zero small digit many huge
31 28 30 vowel other
42 minus 3 'hi' end
on the y axis at 7
odd lucky
```

### Nothing: null and optionals
`null` (Java, JavaScript), `nullptr` and `NULL` (C++, C), `None` (Python, Rust) and `nil` (Go,
Swift) all say "nothing".

A pointer can be null. Using one that is (`*p`, `p.x`, `p[i]`) stops the program with
`error: null pointer used at prog.sf:12:5` and exit code 1, the same on every system and at
every level, instead of crashing. The check is one comparison, and a pointer isn't checked again
while it's known not to be null: after a statement that used it, inside `if p != null { }`, after
`if p == null { return; }`, and all through a loop that doesn't change it. `--no-checks` leaves
it out, as it does the checks of indexes and divisors.

Any other value is never nothing, unless its type says it may be:

| Style | An int, or nothing |
|---|---|
| Rust | `Option<int>`, with `Some(5)` and `None` |
| Kotlin, Swift, C# | `int?`, with `5` or `null` |
| TypeScript, Python | `int \| null`, `int \| undefined`, `int \| None`, `Optional[int]` |
| C++, Java | `std::optional<int>`, `Optional<int>`, with `std::nullopt`, `Optional.of(5)`, `Optional.empty()` |

They're one type: `Some(5)` or `5` alone is something, and any word for nothing is nothing. An
optional isn't what it holds: `opt + 1`, or `opt` where an int is needed, is an error that says
how to handle nothing first. The ways to reach what it holds:

- `match opt { Some(x) => ..., None => ... }`, which has to take both.
- `if let Some(x) = opt { ... } else { ... }`, `while let Some(x) = next() { ... }`, and Swift's
  `if let x = opt`.
- `let Some(x) = opt else { return; };` (Rust) and `guard let x = opt else { return }` (Swift):
  `x` is the value from there on, and the `else` has to leave.
- `opt ?? 0` and Kotlin's `opt ?: 0` (a value for nothing), `opt.unwrap_or(0)`; `user?.name`
  (nothing if `user` is nothing, else an optional holding the name).
- `opt!`, `opt!!`, `opt.unwrap()`, `opt.expect("why")`: the value, or the program stops, saying
  where.
- Rust's `let x = opt?;` in a function that gives an optional: nothing leaves it with nothing.
- A condition: inside `if x != null { ... }`, after `if x == null { return; }`, to the right of
  `x != null &&`, and in `x != null ? x + 1 : 0`, a variable declared as an optional is what it
  holds. Python's `x is None`, `x is not None` and `a if x is not None else b` say the same.

An optional pointer is the pointer itself (null is its nothing), so all of these work on
pointers too: `p?.name`, `p ?? &fallback`, `while let Some(node) = list { ... }`.
```c
struct User { name: string, age: int }
struct Node { value: int, next: *Node }

fn lookup(id: int) -> User? {                   // a User, or nothing
    if id == 1 {
        return User { name: "Ann", age: 30 };
    }
    return null;
}

fn half(n: int) -> Option<int> {
    return n % 2 == 0 ? Some(n div 2) : None;
}

fn quarter(n: int) -> Option<int> {
    let h = half(n)?;                           // nothing here leaves with nothing
    return half(h);
}

fn greet(id: int) -> string {
    let Some(user) = lookup(id) else { return "who?"; };
    return "hello, " + user.name;
}

fn describe(age: int?) -> string {
    if age == null {
        return "unknown";
    }
    return age >= 18 ? "adult" : "child";       // `age` is an int here
}

fn main() {
    let a = lookup(1);
    let b = lookup(2);
    print(a, " ", b);
    print(a?.name, " ", b?.name, " ", a?.age ?? 0, " ", b?.age ?? 0, " ", a!.name);
    print(quarter(12), " ", quarter(6), " ", greet(1), " ", greet(7), " ", describe(40), " ", describe(None));

    match half(10) {
        Some(n) if n > 3 => print("big half ", n),
        Some(n) => print("half ", n),
        None => print("odd"),
    }
    if let Some(n) = half(7) {
        print(n);
    } else {
        print("7 is odd");
    }

    let c = Node { value: 3, next: nullptr };   // a pointer can be null
    let first = Node { value: 1, next: &c };
    let list: *Node = &first;
    let sum = 0;
    while let Some(node) = list {
        sum += node.value;
        list = node.next;
    }
    print(sum, " ", list == null, " ", c.next is None);
}
```

```bash
Some(User { name: "Ann", age: 30 }) None
Some("Ann") None 30 0 Ann
Some(3) None hello, Ann who? adult unknown
big half 5
7 is odd
4 true true
```

### Functions as values, and lambdas
A function's name alone is the function, as a value: kept in a variable, a field or an array,
given to another function, given back by one, and called through whatever holds it (`f(1, 2)`,
`table[i](x)`, `op.run(1, 2)`, `make_adder(5)(1)`). Its type says what it takes and gives:

| Style | A function of two ints that gives an int |
|---|---|
| Rust, Go | `fn(int, int) -> int`, `func(int, int) int` |
| Kotlin, Swift, TypeScript | `(int, int) -> int`, `(a: int, b: int) => int` |
| C, C++ | `int (*f)(int, int)`, `std::function<int(int, int)>` |
| Python, C#, Java | `Callable[[int, int], int]`, `Func<int, int, int>`, `BiFunction<int, int, int>` (and `Function`, `Action`, `Predicate`, `Supplier`, `Consumer`) |

A lambda is a function written where it's used:

| Style | A lambda that adds two numbers |
|---|---|
| Rust | `\|a, b\| a + b`, `\|a: int, b: int\| -> int { a + b }`, `move \|a, b\| a + b` |
| JavaScript, TypeScript, C# | `(a, b) => a + b`, `x => x + 1`, `(a: int, b: int) => { return a + b; }` |
| Java, Kotlin | `(a, b) -> a + b`, `x -> x + 1` |
| Python | `lambda a, b: a + b` |
| C++ | `[=](int a, int b) { return a + b; }`, `[&]`, `[n]`, `[]` |
| Go | `func(a int, b int) int { return a + b }` |

A parameter without a type takes it from where the lambda goes (`apply(|a, b| a + b, 1, 2)`), and
a body in braces may end with its value, without `return`. So is a function written inside
another one a lambda with a name (`fn helper(x) { ... }`, Python's `def helper(x):`).

A lambda uses the variables of the function around it, and both see the same variable, as in
Python, JavaScript and Go: what one changes the other sees, and the variable lives as long as a
lambda that uses it, even after the function has returned (so a counter can be given back).
A loop's counter is each lambda's own: a lambda made in the loop's body keeps the value of its
time around. Whatever C++'s `[=]` or `[&]` says, variables are shared this way.

Also:
- `let bump = counter.add;`: a method taken as a value keeps its struct, so `bump(5)` is
  `counter.add(5)`.
- `add(5, _)`: a call with `_` for some of its values is a function of those (`join(_, "-", _)`
  takes two).
- `x |> |v| v * 2` and `x |> f`: a lambda, or a variable that holds a function, is called with
  what's piped into it.
- `qsort(&numbers, 5, 4, compare)`: a function of the program, or a lambda that uses no variable
  from around it, can be given to a C function.

A function as a value is counted as a string is, and freed with what it captured when nothing
holds it. One thing isn't freed: a function written inside another that calls itself (it and
the variable that holds it hold each other). A function can't be printed or compared.
```c
struct Counter { count: int }

impl Counter {
    fn add(&mut self, n: int) -> int {
        self.count += n;
        return self.count;
    }
}

fn add(a: int, b: int) -> int {
    return a + b;
}

fn apply(f: fn(int, int) -> int, a: int, b: int) -> int {    // takes a function
    return f(a, b);
}

fn make_counter() -> fn() -> int {              // gives one back
    let count = 0;
    return || { count += 1; count };            // `count` lives on with the lambda
}

fn main() {
    let f = add;                                // a function's name alone is the function
    print(f(1, 2), " ", apply(add, 3, 4), " ", apply(|a, b| a * b, 3, 4));

    // a lambda, each language's way
    let n = 10;
    print(apply((a, b) => a + b + n, 1, 2), " ", apply(lambda a, b: a - b, 9, 4), " ",
          apply([=](int a, int b) { return a * n + b; }, 1, 2), " ",
          apply(func(a int, b int) int { return a + b }, 20, 22));

    // a lambda and the function around it see the same variable
    let total = 0;
    let more = |k: int| { total += k; };
    more(5);
    more(6);
    total += 100;
    let next = make_counter();
    next();
    next();
    print(total, " ", next());

    let counter = Counter { count: 0 };
    let bump = counter.add;                     // a method keeps its struct
    bump(5);
    let add5 = add(5, _);                       // a call with `_` is a function of what's left out
    print(counter.count, " ", add5(1), " ", 7 |> add5 |> |v| v * 2);
}
```

```bash
3 7 12
13 5 12 42
111 3
5 6 24
```

### Generics
A function, a struct or an enum can be written once for any type:

| Style | A generic function, and a generic struct |
|---|---|
| Rust, TypeScript, C# | `fn max<T>(a: T, b: T) -> T`, `struct Pair<T> { a: T, b: T }`, `impl<T> Pair<T> { ... }`, `class Stack<T> { ... }` |
| Java | `<T> T max(T a, T b) { ... }` |
| C++ | `template <typename T> T max(T a, T b) { ... }`, `template <class T, int N> struct Buffer { T items[N]; };` |
| Go | `type Box[T any] struct { value T }`, used as `Box[int]` |
| Python | `def max[T](a: T, b: T) -> T:`, `class Stack[T]:` |

It's used with its types written, `Pair<int>` and `max<float>(1.5, 2.5)`, or, for a function,
worked out from the values it's called with: `max(1, 2)` is `max<int>`. There can be several
types (`Entry<K, V>`), a type can have a default (`struct Entry<K, V = int>`), and a parameter
can be a number (`struct Grid<T, const N: int>`, C++'s `int N`). A use can be given a name:
`type IntPair = Pair<int>;`, `using IntPair = Pair<int>;`, `typedef Pair<int> IntPair;`.

Each use with types of its own is a copy, as in Rust and C++: `max<int>` and `max<float>` are
two functions, each as fast as one written by hand, and `Pair<int>` is a struct of two ints
(8 bytes; `Pair<float>` is 16). What a generic does with a value of type `T` (`a > b`,
`x.area()`) is checked in each copy, for the type it's made with: an error there says which
copies there are. A limit on a type can be written (`T: Shape`, Go's `T any`); it isn't checked
by itself yet.

Not yet: a method with a type parameter of its own (`fn map<U>(...)` inside an `impl`).
```c
struct Pair<T> { a: T, b: T }                   // a struct of two of any one type

impl<T> Pair<T> {
    fn swap(&self) -> Pair<T> {
        return Pair<T> { a: self.b, b: self.a };
    }
}

enum Maybe<T> { Nothing, Just(T) }

fn max<T>(a: T, b: T) -> T {                    // a function of any type that `>` works on
    return a > b ? a : b;
}

template <typename T> T twice(T x) { return x + x; }    // C++'s way

def or_else[T](m: Maybe[T], other: T) -> T:     # Python's
    match m:
        case Just(v): return v
        case Nothing: return other

fn main() {
    let p = Pair<int> { a: 1, b: 2 };           // `Pair<int>`: a struct of two ints
    let words = Pair<string> { a: "x", b: "y" };
    print(p.swap().a, " ", words.swap().a, " ", sizeof(Pair<int>), " ", sizeof(Pair<float>));

    // the types written, or worked out from the values
    print(max<float>(1.5, 2.5), " ", max(3, 7), " ", max("apple", "pear"), " ", twice(21), " ", twice("ab"));
    print(or_else(Maybe<int>::Just(7), 0), " ", or_else(Maybe<int>::Nothing, -1));
}
```

```bash
2 y 8 16
2.5 7 pear 42 abab
7 -1
```

### Lists
A list is values of one type in a row that grows as values are added:

| Style | A list of ints |
|---|---|
| Python, JavaScript | `[1, 2, 3]`, `list[int]`, `int[]`, `xs.append(4)`, `xs.push(4)`, `len(xs)`, `xs.length` |
| Rust | `Vec<int>`, `vec![1, 2, 3]`, `vec![0; n]`, `Vec::new()`, `xs.push(4)`, `xs.len()` |
| C++, Java | `std::vector<int> xs = {1, 2, 3};`, `xs.push_back(4)`, `xs.size()`; `ArrayList<int>`, `new ArrayList<int>()`, `xs.add(4)` |
| Go | `[]int{1, 2, 3}`, `xs = append(xs, 4)`, `make([]int, 0, 10)` |
| Surf's own name | `List<int>`, `List<int>::new()` |

`[1, 2, 3]` is decided by its use: a fixed array on the stack, as it always was, unless it's
declared as a list, given where a list is wanted, or something grows it (`push`, `append`,
`insert`, `pop`, ...); then it's a list. A list declared without values is empty, not missing.

`vec![value; count]` is a list of `count` places that all hold `value`, as in Rust: any count,
known only as the program runs or as big as memory allows. `vec![vec![0.0; 3]; rows]` is a list
of `rows` lists, each its own.

A list assigned to another variable or given to a function is the same list, as in Python,
Java and Go: a change through one name shows through the other, and the list is freed, with
its values, when nothing holds it. `xs.copy()` (or `.clone()`) makes a separate one.

- By index, from the end too: `xs[0]`, `xs[-1]`, `xs[i] = 5`; a part: `xs[1:3]`, `xs[1..3]`,
  `xs[-2:]`. An index out of range stops the program, saying where.
- `for x in xs`, `for i, x in enumerate(xs)`, `x in xs`, `print(xs)` (`[1, 2, 3]`); `xs == ys`
  and `xs != ys` compare their values, in order (Python's, Rust's), as do `xs == [1, 2, 3]` and
  `[1, 2, 3] == xs` (a list and an array of its values' type).
- Changing: `push`/`append`/`add`/`push_back`, `insert(i, x)`, `pop()`, `pop_at(i)`,
  `remove(x)`, `clear()`, `extend(other)` (and `xs += ys`), `reverse()`, `sort()`,
  `sort_by_key(|x| ...)` (Rust's: smallest key first, each key worked out once).
- Asking: `len`, `is_empty`, `contains`/`includes`, `index`/`indexOf`, `count_of` (and Python's
  `xs.count(x)`; Rust's `.count()` is how many there are), `min()`, `max()`, `sum()`, Python's
  `sum(xs)`, `sorted(xs)`.
- New lists: `xs + ys`, `list(xs)` (a copy), `reversed(xs)` (and `for x in xs.iter().rev()`),
  Rust's `xs.windows(2)` (each two side by side) and `xs.chunks(2)` (two at a time).
- Python's keyword arguments to its built-ins: `sorted(xs, key=len, reverse=True)`,
  `xs.sort(key=f, reverse=True)` (equal ones keep their order either way), `min(xs, key=f)`,
  `max(xs, default=0)` (of sets and maps too: `max(m, key=m.get)`, the key with the greatest
  value).
- With functions: `map`, `filter`, `reduce(f, start)`, `fold(start, f)`, `any`, `all` (and
  JavaScript's `some`, `every`), `forEach`, Rust's `xs.iter().filter(...).map(...).collect()` and
  `xs.iter().position(|x| ...)`, and Python's comprehensions: `[x * 2 for x in xs if x > 0]`. A
  lambda's value may have any type its own value's type says (`people.map(|p| p.age)`); Rust's
  closures read what they're lent as the values themselves (`xs.iter().filter(|x| **x > 1)`), and
  take a pair apart (`pairs.iter().map(|(a, b)| a * b)`).
- Strings: `s.split(",")`, `s.split()` (its words, as Python's and Rust's `s.split_whitespace()`),
  `s.lines()` (`s.splitlines()`), `s.chars()`, `words.join(", ")`, `", ".join(words)`.
- Of anything: strings, structs, functions, other lists; and a struct can hold lists.

Lists are written in Surf itself ([`lists.sf`](src/frontend/lists.sf), a generic struct), and a
program gets a copy for each type of value it keeps in one. Not yet: a list shown inside a
string (`f"{xs}"`).
```c
struct Team { name: string, scores: List<int> }

fn total(xs: List<int>) -> int {            // a list of ints, any language's way of writing it
    let sum = 0;
    for x in xs {
        sum += x;
    }
    return sum;
}

fn main() {
    let xs = [3, 1, 4, 1, 5];               // an array, until it grows: then it's a list
    xs.push(9);
    xs.append(2);
    let same = xs;                          // the same list under another name
    same[0] = 30;
    print(xs, " ", len(xs), " ", xs[-1], " ", xs[1:3], " ", total(xs), " ", 9 in xs);

    xs.sort();
    let last = xs.pop();
    xs.insert(0, 100);
    print(xs, " ", last, " ", xs.index(4), " ", xs.sum(), " ", xs.max());

    // with functions, and Python's comprehensions
    let doubled = xs.map(|x| x * 2);
    let big = xs.filter(|x| x > 3);
    let labels = [f"#{x}" for x in xs if x < 5];
    print(doubled, " ", big, " ", labels, " ", xs.reduce(|sum, x| sum + x, 0));

    // strings and lists
    let words = "the quick brown fox".split(" ");
    print(words, " ", words.map(|w| len(w)), " ", "-".join(words), " ", sorted(words));

    // the other languages' spellings, and a list in a struct
    std::vector<float> prices = {9.5, 2.25};
    let names: Vec<string> = vec!["Ann"];
    names.push("Bob");
    let team = Team { name: "red", scores: [3, 4] };
    team.scores.push(5);
    print(prices, " ", names, " ", team);
}
```

```bash
[30, 1, 4, 1, 5, 9, 2] 7 2 [1, 4] 52 true
[100, 1, 1, 2, 4, 5, 9] 30 4 122 100
[200, 2, 2, 4, 8, 10, 18] [100, 4, 5, 9] ["#1", "#1", "#2", "#4"] 122
["the", "quick", "brown", "fox"] [3, 5, 5, 3] the-quick-brown-fox ["brown", "fox", "quick", "the"]
[9.5, 2.25] ["Ann", "Bob"] Team { name: "red", scores: [3, 4, 5] }
```

### Maps
Keys, each with its value: Python's dictionaries (`dict[str, int]`, or Surf's `Map<string,
int>`), written `{"ann": 31, "bob": 27}` (`{}` for none) where the variable's type says what
the map holds. As lists are, a map is shared: giving it to a function or another variable gives
the same map (`m.copy()` makes another), and it's freed when nothing holds it.

- `m[k]` is the value of key `k`, and the program stops if `k` isn't there (Python's
  `KeyError`); `m[k] = v` gives it one, adding the key if it isn't there; `m[k] += 1` changes it
  where it is. `k in m`, `k not in m`, `len(m)`, `m.get(k, other)` (`other` if `k` isn't there),
  `m.setdefault(k, v)`, `m.pop(k)`, `del m[k]`, `m.keys()` and `m.values()` (as lists),
  `m.update(other)`, `m.clear()`; `a == b` and `a != b` (the same keys, each with an equal
  value, in any order), `a | b` (a new map of both's keys, `b`'s value where both have one) and
  `a |= b`; `m.popitem()` (the key added last and its value, taken out), `dict.fromkeys(keys, v)`,
  `dict(pairs)` (`dict(zip(keys, values))`), `{k: v for x in xs if c}`, and `sorted(m)`,
  `list(m)`, `reversed(m)`, `min(m)`, `max(m)` and `sum(m)`, of its keys.
- Python's `Counter(xs)` (`from collections import Counter`): how many times each value of a
  list, an array or a string is there, in a map whose keys that aren't there read as 0
  (`c[k] += 1` adds them); `c.most_common(n)` (and `c.most_common()`), `c.total()`,
  `c.elements()`, `a + b` and `a - b` (the counts above 0), printed as Python prints one, most
  common first: `Counter({"s": 4, "p": 2})`. And `defaultdict(int)` (or `list`, `str`, ...: a
  key read that isn't there is added, with a value of zeros or an empty list, as
  `d[k].append(x)` wants) and `OrderedDict()` (`od.move_to_end(k)`, `move_to_end(k,
  last=False)`, `od.popitem(last=False)`), printed as Python prints them:
  `defaultdict(<class 'list'>, {0: [0, 3]})`, `OrderedDict({"b": 2})`.
- A map whose type isn't written (`let d = {}`, `dict()`, Rust's `HashMap::new()`,
  `defaultdict(list)`) is of what's put in it first: `d[k] = v`, `d[k] += 1`, `d[k].append(x)`
  (a list of `x`'s type), `m.insert(k, v)`.
- The keys stay in the order they were first added, as Python's do: `for k in m` and
  `for k, v in m.items()` go through them in it, and `print` shows them so (`{"a": 1}`). A key
  taken out leaves a hole the loops pass over (squeezed out when the map next grows), so taking
  one out takes as long however many there are, and a loop can take keys out as it goes, as
  Go's and JavaScript's can: one it hasn't reached yet, it then doesn't reach.
- Keys may be of any type, values too: whole numbers, characters, bools, floats (`0.0` and
  `-0.0` are one key), strings, big integers, decimals (`1.5` and `1.50` are one key), fractions,
  enums, arrays, structs (by their fields, or by their own equality and hash: Python's `__eq__`
  and `__hash__`, Java's `equals` and `hashCode`, C#'s `Equals` and `GetHashCode`, Rust's `eq` in
  an `impl PartialEq`), and lists, sets and maps, by their values: a key that's a list is a copy
  of its own, so what's done to the list afterwards doesn't change it (in every language's way of
  writing a map: `HashMap<Vec<i32>, i32>`, `map[[2]int]int`, `Map<List<Integer>, String>`, and
  JavaScript's `m.set([1, 2], v)` too). The work is a hash table (each key's hash picks where to
  look first): see [Maps](examples/maps) in the tables below.
- Rust's way too: `HashMap<K, V>` and `BTreeMap<K, V>` (whose keys also stay in the order they
  were first added), `HashMap::new()` (of the types of what's inserted first, when none are
  written) and `HashMap::from([(k, v), ...])`; `m.insert(k, v)`, `m.get(&k)` and `m.remove(&k)`
  give optionals (`Some(v)` or `None`), `m.get_mut(&k)` where the value is, `m[&k]`,
  `m.contains_key(&k)`, `m.len()`, `m.is_empty()`, `*m.entry(k).or_insert(0) += 1` (and
  `.or_default()`, and `m.entry(k).and_modify(|v| *v += 1).or_insert(1)`), `m.retain(|k, v| ...)`,
  `m.extend(pairs)`, `m.drain()`, `for v in m.values_mut()` and `for (k, v) in m.iter_mut()`
  (`*v += 1` changes the value), `for (k, v) in &m` (or `m.iter()`), and `m.iter()` as a list of
  pairs, for a list's functions after it (`m.iter().filter(|(k, v)| **v > 1).count()`,
  `m.keys().cloned().collect()`, `m.values().sum()`).
- Go's way too: `map[K]V` (`map[string]int`), made with `make(map[string]int)` or written out,
  `map[string]int{"a": 1}`; such a map reads a key that isn't there as a value of zeros, as
  Go's do (`m[k]++` adds it first). `v, ok := m[k]` (and `if v, ok := m[k]; ok { ... }`),
  `delete(m, k)`, `clear(m)`, `len(m)`, `for k, v := range m`. `var m map[K]V` is Go's nil map: it reads
  as an empty one, and putting a key in it stops the program, as Go's does. Go's `maps` and
  `slices` packages: `maps.Keys(m)`, `maps.Values(m)`, `maps.Clone(m)`, `maps.Copy(dst, src)`,
  `maps.DeleteFunc(m, func(k K, v V) bool { ... })`, `maps.Equal(a, b)`, and
  `slices.Sorted(maps.Keys(m))`, `slices.Sort(s)`, `slices.Reverse(s)`, `slices.Contains(s, x)`,
  `slices.Index(s, x)` (`-1` when `x` isn't there), `slices.Max(s)`, `slices.Min(s)`,
  `slices.Equal(a, b)` (unless the program names something `maps` or `slices` itself).
- C++'s way too: `std::map<K, V>` and `std::unordered_map<K, V>` (whose keys also stay in the
  order they were first added), declared empty (`std::map<std::string, int> m;`) or given
  `{{"a", 1}, {"b", 2}}`; `m[k]` adds a key that isn't there, with a value of zeros (an empty
  list or map where the value is one), as C++'s do. `m.at(k)` (which stops the program if `k`
  isn't there), `m.count(k)`, `m.contains(k)`, `m.size()`, `m.empty()`, `m.insert({k, v})`,
  `m.emplace(k, v)`, `m.erase(k)`, `for (auto& [k, v] : m)` (whose `auto&` changes the
  values), and iterators: `m.find(k) != m.end()`, `it->first`, `it->second`, `++it`,
  `m.erase(it)` (they go stale when the map grows, as an `unordered_map`'s do).
- Java's way: `Map<K, V>` (and `HashMap`, `TreeMap`, `LinkedHashMap`), `new HashMap<>()`;
  `m.put(k, v)` and `m.get(k)` give optionals (`None` where Java gives `null`), `getOrDefault`,
  `containsKey`, `containsValue`, `putIfAbsent`, `remove`, `merge(k, 1, Integer::sum)`,
  `computeIfAbsent(k, x -> new ArrayList<>()).add(v)`, `computeIfPresent`,
  `compute(k, (k, v) -> v == null ? 1 : v + 1)` (its lambda is given `null` for a key that isn't
  there, and a `null` it gives takes the key out), `replace`,
  `replaceAll((k, v) -> ...)`, `forEach((k, v) -> ...)`, and
  `for (Map.Entry<K, V> e : m.entrySet())` with `e.getKey()`, `e.getValue()`.
- C#'s way: `Dictionary<K, V>`; `d[k]` (which stops the program if `k` isn't there), `d.Add(k, v)`
  (which stops it if `k` is, with C#'s message), `TryAdd`, `TryGetValue(k, out var v)`,
  `GetValueOrDefault`, `ContainsKey`, `Remove` (and `Remove(k, out var v)`), `Count`, `Keys`,
  `Values`, and
  `foreach (var kv in d)` (`kv.Key`, `kv.Value`) or `foreach (var (k, v) in d)`.
- JavaScript's way: `new Map()` (of the types of what's set first) and
  `new Map([[k, v], ...])`; `m.set(k, v)` (and `.set(a, 1).set(b, 2)`), `m.get(k)` (an optional,
  `None` where JavaScript gives `undefined`), `has`, `delete`, `size`, `clear`, `keys()`,
  `values()`, `for (const [k, v] of m)` and `m.forEach((v, k) => ...)`.
```c
fn main() {
    let ages: dict[str, int] = {"ann": 31, "bob": 27};
    ages["cy"] = 45;
    ages["bob"] += 1;
    print(ages, " ", len(ages), " ", "cy" in ages, " ", ages.get("dee", 0));
    for name, age in ages.items() {
        print(name, " is ", age);
    }
    let counts: dict[str, int] = {};
    for word in "a rose is a rose is a rose".split(" ") {
        counts[word] = counts.get(word, 0) + 1;
    }
    del counts["is"];
    print(counts, " ", counts.keys(), " ", counts["rose"]);
    let squares: dict[int, List<int>] = {};
    for i in 0..6 {
        let parity = i % 2;
        if parity not in squares {
            squares[parity] = [];
        }
        squares[parity].append(i * i);
    }
    print(squares);
}
```

```bash
{"ann": 31, "bob": 28, "cy": 45} 3 true 0
ann is 31
bob is 28
cy is 45
{"a": 3, "rose": 3} ["a", "rose"] 3
{0: [0, 4, 16], 1: [1, 9, 25]}
```

```c
use std::collections::HashMap;

fn main() {
    let mut stock = HashMap::new();
    stock.insert("apple", 3);
    print(stock.insert("apple", 5), " ", stock.insert("pear", 2), " ", stock.get(&"apple"), " ", stock.get("fig"));
    *stock.entry("fig").or_insert(0) += 7;
    if let Some(n) = stock.get_mut("pear") {
        *n -= 1;
    }
    for (fruit, n) in &stock {
        print(fruit, ": ", n);
    }
    print(stock.remove("apple"), " ", stock.contains_key("apple"), " ", stock.len());
}
```

```bash
Some(3) None Some(5) None
apple: 5
pear: 1
fig: 7
Some(5) false 2
```

```c
fn main() {
    stock := map[string]int{"apple": 3, "pear": 2};
    stock["fig"] += 7;
    n, ok := stock["kiwi"];
    print(stock["apple"], " ", stock["plum"], " ", n, " ", ok, " ", len(stock));
    if n, ok := stock["fig"]; ok {
        print("fig: ", n);
    }
    delete(stock, "pear");
    for fruit, n := range stock {
        print(fruit, " ", n);
    }
    var none map[string]int;
    print(len(none), " ", none["x"]);
}
```

```bash
3 0 0 false 3
fig: 7
apple 3
fig 7
0 0
```

```c
fn main() {
    std::map<std::string, std::vector<int>> seen;
    std::map<std::string, int> counts;
    std::vector<std::string> words = {"to", "be", "or", "not", "to", "be"};
    for (int i = 0; i < words.size(); i++) {
        seen[words[i]].push_back(i);
        counts[words[i]]++;
    }
    for (auto& [word, n] : counts) {
        n *= 10;
    }
    for (const auto& [word, at] : seen) {
        print(word, " ", at, " ", counts[word]);
    }
    auto it = counts.find("or");
    if (it != counts.end()) {
        print(it->first, " ", it->second, " ", counts.count("xyz"), " ", counts.size());
    }
}
```

```bash
to [0, 4] 20
be [1, 5] 20
or [2] 10
not [3] 10
or 10 0 4
```

```c
import java.util.*;

fn main() {
    // Java
    Map<String, Integer> counts = new TreeMap<>();
    for (String w : "to be or not to be".split(" ")) {
        counts.merge(w, 1, Integer::sum);
    }
    print(counts.get("be"), " ", counts.get("xyz"), " ", counts.getOrDefault("xyz", 0));
    // C#
    Dictionary<string, int> stock = new Dictionary<string, int>();
    stock.Add("apple", 3);
    if (stock.TryGetValue("apple", out var n)) {
        print("apple: ", n, " of ", stock.Count);
    }
    // JavaScript
    const seen = new Map();
    seen.set("x", 1).set("y", 2);
    for (const [k, v] of seen) {
        print(k, " ", v, " ", seen.has(k));
    }
}
```

```bash
Some(2) None 0
apple: 3 of 1
x 1 true
y 2 true
```

### Sets
Values, each held once: Python's sets (`set[int]`, or Surf's `Set<int>`), written `{1, 2, 3}`
(`set()` for none: `{}` is an empty map, as in Python), `set(xs)` of a list's values (or an
array's, another set's, a map's keys), or `{x * x for x in xs if x > 0}`. As lists and maps are,
a set is shared: giving it to a function or another variable gives the same set (`s.copy()`
makes another), and it's freed when nothing holds it.

- `x in s`, `x not in s`, `len(s)` (how many: its cardinality), `s.add(x)`, `s.remove(x)` (the
  program stops if `x` isn't there), `s.discard(x)`, `s.pop()` (the first value there is),
  `s.clear()`, `s.copy()`, `sorted(s)`, `min(s)`, `max(s)`, `sum(s)`, `list(s)`.
- The values stay in the order they were first added: `for x in s` goes through them in it, and
  `print` shows them so (`{1, 2}`, and `set()` where there are none). A loop can take values out
  as it goes. Taking one out leaves a hole the loops pass over, as a map's keys do (see
  [Maps](#maps)).
- Set theory: `a | b` (the union), `a & b` (the intersection), `a - b` (the difference) and
  `a ^ b` (the symmetric difference), also as methods (`a.union(b)`, ...), and `|=`, `&=`, `-=`,
  `^=` (and `update`, `intersection_update`, ...), which change the set itself; `a <= b`
  (`a.issubset(b)`), `a < b` (a subset that isn't all of `b`), `a >= b`, `a > b`, `a == b`,
  `a.isdisjoint(b)`; `s.power_set()`, the set of every set of its values (shown as Python
  shows a set of sets, `{frozenset(), frozenset({1})}`), and `a.product(b)` (and
  `itertools.product(a, b)`), the set of each value of `a` with each of `b`'s, as pairs (see
  [Tuples](#tuples)); `frozenset(xs)` is a set too.
- `x in {'a', 'e', 'i'}`, values written out, is `x == 'a' || x == 'e' || x == 'i'`: no set is
  made.
- Rust's way too: `HashSet<T>` and `BTreeSet<T>` (whose values also stay in the order they were
  first added), `HashSet::new()`, `HashSet::from([1, 2])`; `s.insert(x)` (whether it was new),
  `s.contains(&x)`, `s.remove(&x)`, `s.len()`, `s.is_empty()`, `for x in &s`, `a.union(&b)` (and
  `intersection`, `difference`, `symmetric_difference`: sets, where Rust's are iterators, so
  `.cloned().collect()` and `.count()` work on them), `&a | &b`, `&a & &b`, `&a - &b`, `&a ^ &b`,
  `is_subset`, `is_superset`, `is_disjoint`, `extend`; `print` shows an empty one as Rust does,
  `{}`.
- Java's way: `Set<T>` (and `HashSet`, `TreeSet`, `LinkedHashSet`), `new HashSet<>()`,
  `new HashSet<>(list)`, `Set.of(1, 2)`; `add`, `contains`, `remove` (whether each changed the
  set), `size()`, `isEmpty()`, `addAll`, `retainAll`, `removeAll`, `containsAll`,
  `for (int x : s)`; `print` shows one as Java does, `[1, 2]`.
- C#'s way: `HashSet<T>` (and `SortedSet<T>`), `new HashSet<int>()`, `new HashSet<int> { 1, 2 }`,
  `new HashSet<int>(other)`; `Add`, `Contains`, `Remove`, `Count`, `Clear`, `UnionWith`,
  `IntersectWith`, `ExceptWith`, `SymmetricExceptWith`, `IsSubsetOf`, `IsSupersetOf`,
  `IsProperSubsetOf`, `IsProperSupersetOf`, `Overlaps`, `SetEquals`, and `foreach`.
- JavaScript's way: `new Set()`, `new Set([1, 2])`; `add` (and `s.add(a).add(b)`), `has`,
  `delete`, `size`, `clear`, `forEach`, `for (const x of s)`, and ES2025's `union`,
  `intersection`, `difference`, `symmetricDifference`, `isSubsetOf`, `isSupersetOf`,
  `isDisjointFrom`; `print` shows one as `console.log` does, `Set(2) { 1, 2 }`.
- C++'s way: `std::set<T>` and `std::unordered_set<T>` (also in the order their values were first
  added), declared empty or given `{1, 2}`; `insert`, `count`, `contains`, `erase`, `size`,
  `empty`, `clear`, and `for (int x : s)`.
- Values may be of any type, as a map's keys may (a set of lists, of sets, of structs, ...).
  The work is a hash table, as a map's: see [Sets](examples/sets) in the tables below.
```c
fn main() {
    let primes = {2, 3, 5, 7, 11, 13};
    let odd = {x for x in range(14) if x % 2 == 1};
    print(primes & odd, " ", primes - odd, " ", odd - primes, " ", len(primes | odd));
    print(9 in odd, " ", {3, 5} <= primes, " ", primes.isdisjoint({4, 6}));
    let seen: set[str] = set();
    for word in "the cat saw the dog and the cat".split(" ") {
        seen.add(word);
    }
    seen.discard("and");
    print(seen, " ", len(seen), " ", sorted(seen));
    // the numbers below 12 reached from 1 by doubling or adding 3
    let todo = {1};
    let done: set[int] = set();
    while len(todo) > 0 {
        let x = todo.pop();
        done.add(x);
        for y in [x * 2, x + 3] {
            if y < 12 && y not in done {
                todo.add(y);
            }
        }
    }
    print(done);
    print({1, 2}.power_set(), " ", {"x", "y"}.product({"a"}));
}
```

```bash
{3, 5, 7, 11, 13} {2} {1, 9} 8
true true true
{"the", "cat", "saw", "dog"} 4 ["cat", "dog", "saw", "the"]
{1, 2, 4, 5, 8, 7, 10, 11}
{frozenset(), frozenset({1}), frozenset({2}), frozenset({1, 2})} {("x", "a"), ("y", "a")}
```

```c
use std::collections::HashSet;

fn main() {
    let mut seen = HashSet::new();
    print(seen.insert(3), " ", seen.insert(3), " ", seen.len());
    let a: HashSet<i32> = HashSet::from([1, 2, 3]);
    let b: HashSet<i32> = HashSet::from([2, 3, 4]);
    let both: HashSet<i32> = a.intersection(&b).cloned().collect();
    let none: HashSet<i32> = HashSet::new();
    print(both, " ", &a | &b, " ", a.difference(&b).count(), " ", none);
    const tags = new Set(["new", "sale"]);
    tags.add("new").add("hot");
    print(tags, " ", tags.size, " ", tags.has("hot"), " ", tags.isSubsetOf(new Set(["new", "sale", "hot", "old"])));
}
```

```bash
true false 1
{2, 3} {1, 2, 3, 4} 1 {}
Set(3) { 'new', 'sale', 'hot' } 3 true true
```

### Queues, stacks and heaps

A queue open at both ends is a ring of values in one block of memory: putting one in or taking one out at either end
takes the same time however many there are, and `q[i]` is as quick as a list's. As lists are, it's shared, and freed
when nothing holds it. A priority queue gives the least (or the greatest) value first.

- Python's `deque`: `deque()`, `deque(xs)`, `deque(xs, maxlen=3)` (which lets go of a value at the other end when it's
  full); `append`, `appendleft`, `pop`, `popleft`, `extend`, `extendleft`, `insert`, `remove`, `rotate`, `reverse`,
  `count`, `index`, `copy`, `clear`; `q[0]`, `q[-1]`, `len(q)`, `x in q`, `while q`, `for x in q`; its type is
  `deque[int]`.
- Rust's `VecDeque<T>`: `push_back`, `push_front`, `pop_front`, `pop_back`, `front`, `back`, `get` (Options, as in
  Rust: `while let Some(x) = q.pop_front()`), `extend`, `insert`, `remove`, `rotate_left`, `rotate_right`, `swap`,
  `truncate`, `contains`, `len`, `is_empty`, `iter`.
- Java's `Queue`, `Deque`, `ArrayDeque`, `LinkedList` and `Stack`; C#'s `Queue<T>` (`Enqueue`, `Dequeue`, `Peek`,
  `TryDequeue`) and `Stack<T>` (`Push`, `Pop`, `Peek`, `TryPop`), gone through from the top; C++'s `std::queue`,
  `std::stack` and `std::deque`.
- Heaps: Python's `heapq` on a list (the values end up in the same places as Python's), Rust's `BinaryHeap` (and
  `Reverse`), Java's `PriorityQueue`, C++'s `std::priority_queue`. Values may be numbers, strings, tuples (`(cost,
  place)`: by the first, then by the second) or structs with an order of their own.
- C#'s `PriorityQueue<E, P>`, whose values have a priority each: `Enqueue(x, 3)`, `Dequeue`, `Peek`,
  `TryDequeue(out var x, out var p)`, `EnqueueDequeue`, `Count`; equal priorities come out in the order .NET gives them.
- The work is compared with C's written by hand in [Queues](examples/queues), in the tables below.

```c
from collections import deque

fn main() {
    let turns = deque(["ann", "bob", "cid"]);
    turns.rotate(-1);
    turns.append("dan");
    print(turns);
    print(turns.popleft(), " ", turns[-1], " ", len(turns));

    let roads = new PriorityQueue<(int, string)>();
    roads.add((30, "to the coast"));
    roads.add((5, "home"));
    roads.add((12, "to town"));
    while !roads.isEmpty() {
        let (minutes, place) = roads.remove();
        print(minutes, " ", place);
    }
}
```

```bash
deque(["bob", "cid", "ann", "dan"])
bob dan 3
5 home
12 to town
30 to the coast
```

### C++'s algorithms

C++'s `<algorithm>` and `<numeric>` work as they do in C++, on a `std::vector` or an array, from one place to another
(`v.begin()`, `v.end() - 1`, `std::begin(a)`, `p + 10`), with `std::` or after `using namespace std;`:

- sorting: `sort`, `stable_sort`, `partial_sort`, `nth_element`, `is_sorted`, `next_permutation`, `prev_permutation`,
  each also by a rule of your own (a lambda, a function, `std::greater<int>()`), or from the end (`v.rbegin(), v.rend()`);
- searching: `find`, `find_if`, `search`, `adjacent_find`, `lower_bound`, `upper_bound`, `binary_search`, `min_element`,
  `max_element`, `count`, `count_if`, `all_of`, `any_of`, `none_of`, `equal`;
- changing: `transform`, `copy`, `copy_if`, `fill`, `iota`, `generate`, `replace`, `reverse`, `rotate`, `swap_ranges`,
  `for_each`, `partition`, and `remove`, `remove_if` and `unique` with `v.erase(...)`; into a vector that grows with
  `std::back_inserter(out)`;
- adding up and putting together: `accumulate`, `inner_product`, `partial_sum`, `merge`, `set_union`,
  `set_intersection`, `set_difference`.

A function that's given a lambda or a function is made once more for that one, which then goes in its place. A rule that
compares whole numbers, `a.price < b.price` or `a.x != b.x ? a.x < b.x : a.y > b.y`, isn't even called for each two
values: it's turned into one number for each value, and those are sorted.

```c
#include <algorithm>
#include <numeric>
#include <vector>

struct Order { int id; int price; };

int main() {
    std::vector<Order> orders = {{1, 30}, {2, 12}, {3, 30}, {4, 5}};
    std::stable_sort(orders.begin(), orders.end(), [](const Order& a, const Order& b) { return a.price > b.price; });
    for (const auto& o : orders) { printf("%d:%d ", o.id, o.price); }

    std::vector<int> v = {5, 3, 9, 1, 7, 3, 8, 2, 3, 6};
    std::sort(v.begin(), v.end());
    v.erase(std::unique(v.begin(), v.end()), v.end());
    printf("\n%d different, %d in all, 7 at %d\n", (int)v.size(), std::accumulate(v.begin(), v.end(), 0),
           (int)(std::lower_bound(v.begin(), v.end(), 7) - v.begin()));

    int p[3] = {1, 2, 3};
    do { printf("%d%d%d ", p[0], p[1], p[2]); } while (std::next_permutation(p, p + 3));
    printf("\n");
    return 0;
}
```

```bash
1:30 3:30 2:12 4:5 
8 different, 41 in all, 7 at 5
123 132 213 231 312 321 
```

### Sorting in your language's style

A list or an array is put in an order of your own as it's written in the language you know. All of these sort `people`
oldest first, those of one age by name:

| | |
|---|---|
| Rust | `people.sort_by(\|a, b\| b.age.cmp(&a.age).then_with(\|\| a.name.cmp(&b.name)))` |
| JavaScript | `people.sort((a, b) => b.age - a.age \|\| a.name.localeCompare(b.name))` |
| Java | `people.sort(Comparator.comparing(p -> p.age).reversed().thenComparing(p -> p.name))` |
| C# | `people.OrderByDescending(p => p.age).ThenBy(p => p.name).ToList()` |
| Go | `slices.SortFunc(people, func(a, b Person) int { return cmp.Or(cmp.Compare(b.age, a.age), strings.Compare(a.name, b.name)) })` |
| Python | `people.sort(key=lambda p: (-p.age, p.name))` |
| C++ | `std::sort(people.begin(), people.end(), [](auto& a, auto& b) { return a.age != b.age ? a.age > b.age : a.name < b.name; })` |

So do Rust's `sort_unstable_by`, `sort_by_key(|p| Reverse(p.age))`, `match a.x.cmp(&b.x) { Ordering::Equal => ..., o => o }`,
`dedup`, `dedup_by_key`, `retain`, `truncate`, `drain` and `select_nth_unstable`; JavaScript's `toSorted` and rules with
`if` and `return`; Java's `Collections.sort`, `Arrays.sort`, `reverseOrder()`; C#'s `v.Sort(...)`, `Array.Sort`,
`OrderBy`; Go's `sort.Slice`, `sort.SliceStable`, `sort.Ints`, `slices.SortFunc`; and Python's `cmp_to_key`. Equal ones
keep their order. `Ordering` is Rust's: `Less`, `Equal`, `Greater`, with `reverse`, `then`, `then_with` and `is_lt`.

Whatever the style, a rule on whole numbers becomes one number for each value, as with C++'s `std::sort` above: the
rule isn't called while sorting.

```c
struct Person { name: string, age: int }

fn show(people: List<Person>) {
    print(people.map(|p| p.name + " " + str(p.age)).join(", "));
}

fn main() {
    let people = vec![
        Person { name: "Ann", age: 31 }, Person { name: "Dan", age: 45 },
        Person { name: "Bob", age: 31 }, Person { name: "Cid", age: 19 },
    ];
    people.sort_by(|a, b| b.age.cmp(&a.age).then_with(|| a.name.cmp(&b.name)));
    show(people);
    people.sort((a, b) => a.name.localeCompare(b.name));
    show(people);
    sort.Slice(people, func(i, j int) bool { return people[i].age < people[j].age });
    show(people);
    show(people.OrderByDescending(p => p.name).ToList());

    let mut v = vec![3, 1, 3, 2, 2, 9];
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup();
    v.retain(|&x| x != 9);
    print(v, " ", 3.cmp(&5) == Ordering::Less);
}
```

```bash
Dan 45, Ann 31, Bob 31, Cid 19
Ann 31, Bob 31, Cid 19, Dan 45
Cid 19, Ann 31, Bob 31, Dan 45
Dan 45, Cid 19, Bob 31, Ann 31
[3, 2, 1] true
```

### Random numbers

Python's `random` gives the numbers CPython gives for the same seed, to the last digit: `random.seed(42)`, `random()`,
`randint`, `randrange`, `uniform`, `choice`, `choices` (with `weights` or `cum_weights`), `shuffle`, `sample`, `getrandbits`,
`gauss`, `normalvariate`, `lognormvariate`, `expovariate`, `triangular`, `gammavariate`, `betavariate`, `paretovariate`,
`weibullvariate` and `vonmisesvariate`, and generators of their own, `rng = random.Random(7)`. The generator is the Mersenne
Twister, 624 numbers made at a time in vector registers. (A seed is a whole number; `getrandbits` gives up to 63 bits.)

JavaScript's and Java's `Math.random()` gives other numbers each time, from a generator of 16 bytes.

```c
import random

fn main() {
    random.seed(42);
    print(random.randint(1, 6), " ", random.random(), " ", random.choice(["red", "green", "blue"]));
    let cards = list(range(1, 11));
    random.shuffle(cards);
    print(cards);
    print(random.sample(range(1000000), 3), " ", random.gauss(0, 1));
    print(Math.random() < 1.0);
}
```

```bash
6 0.11133106816568039 blue
[8, 7, 3, 10, 1, 6, 2, 9, 4, 5]
[33326, 31244, 98246] 0.23229773690672087
true
```

### Counting and turning bits

The bits of a whole number are counted and moved as in the language you know. Each is one instruction where the
processor has it (`tzcnt`, `lzcnt`, `popcnt`, `ror`), and so is a turn written by hand, `(x << 7) | (x >> 25)`:

| | zeros above | zeros below | ones | bits it takes | turned left |
|---|---|---|---|---|---|
| Rust | `x.leading_zeros()` | `x.trailing_zeros()` | `x.count_ones()` | `x.ilog2() + 1` | `x.rotate_left(7)` |
| C (gcc) | `__builtin_clz(x)` | `__builtin_ctz(x)` | `__builtin_popcount(x)` | | `_rotl(x, 7)` |
| C++ | `std::countl_zero(x)` | `std::countr_zero(x)` | `std::popcount(x)` | `std::bit_width(x)` | `std::rotl(x, 7)` |
| Java | `Integer.numberOfLeadingZeros(x)` | `Integer.numberOfTrailingZeros(x)` | `Integer.bitCount(x)` | | `Integer.rotateLeft(x, 7)` |
| C# | `BitOperations.LeadingZeroCount(x)` | `BitOperations.TrailingZeroCount(x)` | `BitOperations.PopCount(x)` | `BitOperations.Log2(x) + 1` | `BitOperations.RotateLeft(x, 7)` |
| Go | `bits.LeadingZeros32(x)` | `bits.TrailingZeros32(x)` | `bits.OnesCount32(x)` | `bits.Len32(x)` | `bits.RotateLeft32(x, 7)` |
| Python | | | `x.bit_count()` | `x.bit_length()` | |
| JavaScript | `Math.clz32(x)` | | | | |

Also `leading_ones`, `trailing_ones`, `count_zeros`, `is_power_of_two`, `next_power_of_two`, `swap_bytes` and
`reverse_bits` (Rust), `std::bit_ceil`, `std::bit_floor`, `std::has_single_bit`, `std::byteswap` (C++),
`Integer.highestOneBit`, `lowestOneBit`, `reverse`, `reverseBytes` and the same of `Long` (Java), `bits.Reverse32`,
`bits.ReverseBytes32` (Go). A 0 has as many zeros above and below as it has bits.

```c
fn main() {
    let x = 0x00f0_0100u32;
    print(x.leading_zeros(), " ", x.trailing_zeros(), " ", x.count_ones(), " ", bits.Len32(x));
    print(std::rotl(x, 12) == x.rotate_right(20), " ", Integer.bitCount(255), " ", Math.clz32(1));
    print(40u32.next_power_of_two(), " ", std::bit_floor(40u32), " ", (0x1234u16).swap_bytes() == 0x3412u16);
}
```

```bash
8 8 5 24
true 8 31
64 32 true
```

### Tuples
A few values of any types together, `(1, "a")`: Python's, Rust's and C#'s tuples, C++'s
`std::pair` and `std::tuple`. A tuple is a value, as a struct is: assigning one or giving it to a
function copies it.

- Written `(a, b)` (and `(a,)`, of one value); typed `(int, str)` (Rust, C#, whose names for the
  values may be written too: `(int x, int y)`), `tuple[int, str]` (Python),
  `std::pair<int, std::string>` and `std::tuple<...>` (C++, made by `std::make_pair(a, b)` and
  `std::make_tuple(...)`).
- Its values: `t.0` (Rust), `t[0]` and `t[-1]` (Python: a number written in the code), `t.Item1`
  (C#), `p.first`, `p.second` and `std::get<0>(t)` (C++).
- Returned, `return a, b` (Python, Go) or `return (a, b)`, and given out to names: `let (a, b) = t`
  (Rust), `a, b = t` and `a, b = b, a` (Python, Go: the values worked out first, so that swaps
  them), `var (a, b) = t` and `(a, b) = t` (C#), `auto [a, b] = t` and `std::tie(a, b) = t` (C++),
  `a, b := f()` (Go); `_` for a value that isn't kept.
- Gone through: `for a, b in pairs`, `for (a, b) in pairs.iter()`, `for i, (a, b) in
  enumerate(pairs)`, `for ((x, y), v) in &m` (a map's tuple keys), `for a, b, c in triples`.
- Compared with `==` and `!=`, value by value, and ordered with `<`, `<=`, `>` and `>=` as Python
  orders them (by their first values, then their second ones, ...), so `xs.sort()` sorts a list
  of them; `x in ("a", "e", "i")`; printed as Python prints them, `(1, "a")` and `(7,)`.
- A map's key or a set's value, by their values: `Map<(int, int), str>`, `HashMap<(i32, i32),
  i32>`, `Set<(int, int)>` (a tuple of numbers is hashed and compared where it is, without a
  call): see [Keys](examples/keys) in the tables below.
- Python's lists of them: `zip(a, b)`, `enumerate(xs)` and `m.items()` (of lists, or of arrays'
  values, as `sum([1, 2])` and `sorted(xs)` take them too).

```c
fn divmod(a: int, b: int) -> (int, int) {
    return a div b, a % b;
}

fn main() {
    let (q, r) = divmod(17, 5);
    let pairs = [(2, "b"), (1, "z")];
    pairs.append((2, "a"));
    pairs.sort();
    for i, (n, word) in enumerate(pairs) {
        print(i, " ", n, " ", word);
    }
    let seen: Set<(int, int)> = set();
    seen.add((q, r));
    print(q, " ", r, " ", (3, 2) in seen, " ", pairs[0], " ", (q, r) < (3, 5));
}
```

```bash
0 1 z
1 2 a
2 2 b
3 2 true (1, "z") true
```

### Threads
A thread runs a function (a lambda, usually) at the same time as the rest of the program:
Rust's `thread::spawn(f)` (or `std::thread::spawn(f)`) starts one, and `t.join()` waits for it
to end and gives what `f` gave: a number, a string, a struct, a list, anything. A function that
gives nothing gives 0 to `join`. Threads are the system's own (Windows' `CreateThread`, POSIX's
`pthread_create`), so they really run at once on a computer's cores.

- A lambda sees the variables around it as any lambda does, and the strings, lists and
  lambdas two threads hold are counted with atomic steps, so either can let go of them first.
  A program that starts no threads is made exactly as before: its counts aren't atomic.
- Each `print` comes out whole: what two threads print never mixes within one `print`
  (which of them prints first can change from run to run).
- An error in any thread (an index out of range, a null pointer) stops the whole program with
  the usual message, and the program ends when `main` does, with any threads still running.

Every language's way of starting one works, and they mix:

| Style | A thread running `work(5)` |
|---|---|
| Rust | `let t = thread::spawn(\|\| work(5)); t.join();` |
| Go | `go work(5)`, with `var wg sync.WaitGroup;` `wg.Add(1)`, `defer wg.Done()`, `wg.Wait()` |
| C++ | `std::thread t(work, 5); t.join();`, `std::thread(work, 5)`, `std::vector<std::thread>`, `t.detach()` |
| Python | `t = threading.Thread(target=work, args=(5,))`, `t.start()`, `t.join()` |
| C | `pthread_create(&t, NULL, work, &arg); pthread_join(t, &result);`, C11's `thrd_create`, `thrd_join` |

The values given to `go`, `std::thread` and `threading.Thread` are worked out when the thread
is made, as those languages do; a lambda sees what it captures as any lambda does. C's
`pthread_*` and `thrd_*` are Surf's own, so they work the same on Windows too.

Threads are written in Surf itself ([`threads.sf`](src/frontend/threads.sf)), added to a
program that starts one. Coming next: channels and parallel loops.

### Locks and atomics
Two threads that change the same thing take turns with a lock, or change it with an atomic:
one step that no other thread can come between.

| Style | A lock | An atomic count |
|---|---|---|
| C++ | `std::mutex m;`, `std::lock_guard<std::mutex> g(m);`, `std::unique_lock`, `m.lock()` | `std::atomic<int> n{0};`, `n++`, `n += 2`, `n.fetch_add(1)`, `n.load()`, `n.compare_exchange_strong(e, d)` |
| Rust | `Arc::new(Mutex::new(0))`, `*m.lock().unwrap() += 1` | `AtomicI64::new(0)`, `n.fetch_add(1, Ordering::SeqCst)`, `static N: AtomicUsize` |
| Go | `var mu sync.Mutex;`, `mu.Lock()`, `defer mu.Unlock()` | `var n atomic.Int64;`, `n.Add(1)`, `atomic.AddInt64(&x, 1)` |
| Python | `lock = threading.Lock()`, `with lock:` | |
| C | `pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;`, `pthread_mutex_lock(&m)`, C11's `mtx_lock` | `atomic_int n = 0;`, `atomic_fetch_add(&n, 1)`, `_Atomic(int)` |

- A lock is let go of where its guard goes: C++'s `lock_guard` and Rust's `MutexGuard` where
  their block ends (or the statement, for one that isn't kept), Python's `with` where its block
  does. A thread may take a lock it holds again, and lets go of it as many times.
- Rust's `Mutex<T>` keeps its value: `*guard` reads and changes it, and the value's own methods
  are called through the guard (`list.lock().unwrap().push(x)`), as Rust's `Deref` does. A
  struct with a `deref` method is read so with `*` anywhere.
- C's and C++'s atomics are ints: each use of one is a single atomic step, `n++` and `n += 2`
  too; every step is the strongest there is, whatever `Ordering` or `memory_order` says.
```c
let total = 0;
std::mutex m;

fn add(times: int) {
    for i in 0..times {
        std::lock_guard<std::mutex> held(m);    // let go of at the end of each round
        total += 1;
    }
}

fn main() {
    let hits = Arc::new(Mutex::new(0));
    std::atomic<int> count{0};
    let threads = [];
    for k in 0..4 {
        let hits = Arc::clone(&hits);
        threads.push(thread::spawn(move || {
            add(1000);
            for i in 0..1000 {
                *hits.lock().unwrap() += 2;
                count++;
            }
        }));
    }
    for t in threads {
        t.join();
    }
    print(total, " ", *hits.lock().unwrap(), " ", count);
}
```

```bash
4000 8000 4000
```
```c
fn steps(n: int) -> int {                   // Collatz: how many steps down to 1
    let count = 0;
    while n != 1 {
        n = n % 2 == 0 ? n div 2 : 3 * n + 1;
        count += 1;
    }
    return count;
}

fn main() {
    let threads = [];
    for k in 0..4 {                         // four threads at once, each with its own k
        threads.push(thread::spawn(|| steps(27 + k)));
    }
    for t in threads {
        print(t.join());                    // waits for each, in order
    }

    let name = "worker";
    let greeting = std::thread::spawn(|| name + " " + str(steps(97)));
    let talker = thread::spawn(|| { print("hello from a thread"); });
    talker.join();
    print(greeting.join());

    var wg sync.WaitGroup;                  // Go: a WaitGroup, `go` and `defer`
    let found = [0; 3];
    for k in 0..3 {
        wg.Add(1);
        go func() {
            defer wg.Done();
            found[k] = steps(27 + k * 10);
        }();
    }
    wg.Wait();
    std::thread last(steps, 7);             // C++
    last.join();
    print(found);
}
```

```bash
111
18
18
18
hello from a thread
worker 118
[111, 21, 104]
```

### Channels
A channel carries values from threads that send them to threads that receive them, in the order
they were sent:

| Style | Make one | Send | Receive |
|---|---|---|---|
| Go | `make(chan int)`, `make(chan int, 10)`, `chan int` as a type | `ch <- v` | `<-ch`, `v, ok := <-ch`, `for v := range ch`, `select` |
| Rust | `let (tx, rx) = mpsc::channel();`, `mpsc::sync_channel(10)` | `tx.send(v).unwrap()` | `rx.recv().unwrap()`, `for v in rx`, `while let Ok(v) = rx.recv()`, `rx.try_recv()`, `rx.iter().collect()` |
| Python | `q = queue.Queue()`, `queue.Queue(maxsize=10)` | `q.put(v)` | `q.get()`, with `q.task_done()` for each and `q.join()` to wait for all |

- `make(chan int)` has no room: a sender waits until a receiver has taken its value. One with
  room for some makes a sender wait only while it's full; Rust's `channel()` and Python's
  `Queue()` never do.
- Go's `close(ch)` closes a channel: receivers get what's left in it, then `ok` is false and
  `range` ends. Rust's closes when its last `Sender` goes: at `drop(tx)`, or when the thread
  whose `move` lambda took it ends. Sending on a closed channel stops the program.
- What Rust's and Python's channels carry needn't be written: it's what's sent on them
  (`mpsc::channel::<int>()` and `queue.Queue[int]()` say it).
- `select` waits until one of its cases can go on, unless it has a `default`. Each time it runs
  it starts from the next case, so that a channel that's always ready (a closed one) doesn't keep
  the others from their turn; a nil channel's case is never taken.
- A `move` lambda takes the lists, `Sender`s and other shared values it uses, as in Rust: using
  one after that is an error.
- Go's `x := value` declares `x`, as `let x = value` does.
```c
fn squares(out: chan<- int, n: int) {        // Go: a thread sends, then closes the channel
    for i in 1..=n {
        out <- i * i;
    }
    close(out);
}

fn main() {
    let ch = make(chan int);
    go squares(ch, 5);
    sum := 0;
    for v := range ch {                       // each value, until it's closed
        sum += v;
    }
    print(sum);

    let (tx, rx) = mpsc::channel();           // Rust: it carries what's sent on it
    for id in 1..=3 {
        let tx = tx.clone();
        thread::spawn(move || {               // the lambda takes this Sender
            tx.send(id * 10).unwrap();
        });
    }
    drop(tx);                                 // with every Sender gone, it's closed
    let total = 0;
    for v in rx {
        total += v;
    }
    print(total);

    let jobs = make(chan int, 2);             // room for two
    for i := 0; i < 3; i++ {
        select {
        case jobs <- i:
            print("queued ", i);
        default:
            print("full at ", i);
        }
    }

    let q = queue.Queue();                    // Python
    q.put("done");
    print(q.get(), " ", q.empty());
}
```

```bash
55
60
queued 0
queued 1
full at 2
done true
```

### Parallel loops
A loop whose rounds don't depend on each other can run on all of the machine's cores at once:

| Style | A parallel loop |
|---|---|
| Rust (rayon) | `xs.par_iter().map(f).collect()`, `.sum()`, `.filter(f).count()`, `.max()`, `.reduce(\|\| 0, f)`, `xs.par_iter_mut().for_each(\|x\| *x *= 2)`, `(0..n).into_par_iter().for_each(f)` |
| C, C++ (OpenMP) | `#pragma omp parallel for` before a `for` loop, with `reduction(+:sum)` (and `*`, `max`, `min`, `&`, `\|`, `^`, `&&`, `\|\|`); `#pragma omp critical` |
| C++17 | `std::for_each(std::execution::par, v.begin(), v.end(), f)`, `std::transform(...)`, `std::reduce(...)`, `std::transform_reduce(...)` |
| Python | `with ThreadPoolExecutor() as ex:` and `ex.map(f, xs)`, `ex.submit(f, x).result()`; `multiprocessing.Pool().map(f, xs)` |

- The rounds are split into pieces, at most 64 whatever the machine, which threads take in
  turn, as many threads as the machine has cores: more cores only make it faster.
- A sum (OpenMP's reduction, rayon's `sum`) adds each piece up, then the pieces in order, so it
  comes out the same on every machine, floats too; a float sum may differ in its last digits
  from the same sum done one by one.
- What comes out keeps its order: `map` gives each value's result where the value was.
- Each round has to stand on its own: two rounds changing the same variable (other than a
  reduction's) is a race, as it is in those languages.
```c
fn steps(n: int) -> int {                   // Collatz: how many steps down to 1
    let count = 0;
    while n != 1 {
        n = n % 2 == 0 ? n div 2 : 3 * n + 1;
        count += 1;
    }
    return count;
}

int main() {
    let numbers = vec![];
    for i in 1..=100000 {
        numbers.push(i);
    }
    // Rust's rayon: each number's steps, worked out on all the cores, in order
    let all: Vec<int> = numbers.par_iter().map(|&n| steps(n)).collect();
    print(all[26], " ", all.par_iter().max().unwrap());

    long total = 0;                         // OpenMP: a sum, each thread's pieces added up
    #pragma omp parallel for reduction(+:total)
    for (int i = 0; i < 100000; i++) total += all[i];
    print(total);

    std::vector<int> v = {1, 2, 3, 4};      // C++17
    std::for_each(std::execution::par, v.begin(), v.end(), [](int& x) { x *= x; });
    print(v);
    return 0;
}
```

```bash
111 350
10753840
[1, 4, 9, 16]
```

### Data races
A variable that a thread changes while something else uses it gives different results from run
to run. Surf finds what's surely one as it compiles: a lambda run on another thread (by any of
the ways above, or as a parallel loop's body) that gives a variable of the function around it a
new value, when the lambda runs on several threads at once (a parallel loop, threads started in
a loop) or the function uses the variable after starting it. What's left alone: globals, an
array's values and a struct's fields (threads may change different ones), a lambda that takes a
lock, atomics, OpenMP's reductions.
```rust
fn main() {
    let v = vec![1, 2, 3];
    let total = 0;
    v.par_iter().for_each(|x| {
        total += x;
    });
    print(total);
}
```

```text
error: `total` is changed by a parallel loop's pieces at the same time
 --> prog.sf:5:9
  |
3 |     let total = 0;
  |         ----- `total` is declared here
...
5 |         total += x;
  |         ^^^^^ changed here, on another thread
  |
  = help: for a sum, make it a reduction (OpenMP's `reduction(+:total)`, rayon's `.sum()`); else make it an atomic, or keep it behind a lock

error: could not compile `prog.sf` due to 1 previous error
```

## Classes
### Classes in every style
A class is a struct with its methods inside, written the way C++, Java, TypeScript or Python writes
one: C++'s `public:` and `private:` labels, Java's and TypeScript's `private`/`public` on each member
(Rust's `pub` too), Python's `def` (the same as `fn`) and `__init__`, where `self.name = name` makes
the field `name`, its type worked out from the values given. Inside a method, fields and methods can
be used by name alone (`balance` for `this.balance`, as in C++ and Java) unless a variable of that
name hides them. A `private` member is for the class's own methods, a `protected` one also for those
of the classes made from it; the compiler says where one is used anywhere else. C++'s
`Account(int start) : balance(start) {}` sets fields before the constructor's body, and
`Account a(10);` or `Account a{10};` makes one (`Account a;` runs a constructor taking nothing). A
function without a written result type returns what its `return`s give.
```c
class Account {                       // C++
public:
    Account(int start) : balance(start), moves(0) {}
    void deposit(int n) { balance += n; record(); }
    int get() const { return balance; }
private:
    int balance;
    int moves;
    void record() { moves++; }        // fields and methods by name alone
};

class Counter {                       // Java
    private int count;
    public Counter(int count) { this.count = count; }
    public int next() { count += 1; return count; }
}

class Greeter {                       // Python
    def __init__(self, name) {
        self.name = name;             // makes the field `name`
    }
    def greet(self) {                 // its result is worked out
        return self.name;
    }
}

fn main() {
    let a = Account(10);
    a.deposit(5);
    let c = new Counter(41);          // `new` gives a value where one is needed
    print("{} {} {}", a.get(), c.next(), Greeter("ada").greet());
    print(a);
}
```

```bash
15 42 ada
Account { balance: 15, moves: 1 }
```

### Inheritance
A class can be made from another (`class Dog extends Animal` in TypeScript and Java,
`class Square : public Shape` in C++, `class Puppy(Dog)` in Python): it has that class's fields and
methods, and can override them. A method called through a pointer to the base class, through a view
of it (a variable or parameter of the base class given a value of a class made from it: it sees that
value, without copying it) or through `self` runs the version of the class the value really is, as
in Java, TypeScript and Python (C++'s `virtual` and `override` are accepted). `super(...)`,
`super.speak()`, `super().describe()` and C++'s `Shape::area()` and `: Shape(...)` reach the base
class's versions. Copied into a place for the base class, a value is the base class's.
```c
class Animal {                        // TypeScript, Java
    name: string;
    constructor(name: string) { this.name = name; }
    speak(): string { return "..."; }
    describe() { print("{} says {}", this.name, this.speak()); }
}

class Dog extends Animal {
    speak(): string { return "woof"; }
}

class Puppy(Dog):                     # Python
    def describe(self):
        print("a puppy:")
        super().describe()

class Shape {                         // C++
public:
    virtual float area() const { return 0; }
};

class Square : public Shape {
public:
    float side;
    Square(float side) : side(side) {}
    float area() const override { return side * side; }
    float twice() { return Shape::area() + area() * 2; }
};

fn main() {
    let d = Dog("rex");
    d.describe();                     // Animal's describe, Dog's speak
    Puppy("bit").describe();
    let a: Animal = d;                // a view of d: no copy
    a.name = "max";
    print("{} {}", d.name, a.speak());
    Shape *s = new Square(3);         // through a pointer: Square's area
    print("{} {}", s->area(), Square(2).twice());
    delete s;
}
```

```bash
rex says woof
a puppy:
bit says woof
max woof
9.0 8.0
```

### Making and freeing objects
`new Point(...)` makes a value, as in TypeScript and Java; where a pointer is needed
(`Point *p = new Point(1, 2)`, a `*Point` parameter, C++'s `auto p = new ...`) it makes one on the
heap and gives a pointer to it, which `delete p` frees. A destructor (C++'s `~File()`, Python's
`__del__`, Rust's `impl Drop for File { fn drop(&mut self) ... }`) runs when `delete` frees the value,
then those of the classes it's made from. As in Rust, a value whose class has a destructor is
cleaned up where its block ends, or when `return`, `break` or `continue` leave it (newest first, with
the values in its fields and an array's values). Such a value is moved, not copied: `let b = a;`,
passing it or returning it gives it away, and using `a` afterwards is an error. Methods and pointers
(`&a`) don't move it.
```c
class File {
    name: string;
    constructor(name: string) { this.name = name; print("open {}", name); }
    ~File() { print("close {}", this.name); }       // C++; or Python's __del__, Rust's Drop
}

fn keep(f: File) {                    // moved in: closed when keep ends
    print("keeping {}", f.name);
}

fn main() {
    let a = File("a");
    if true {
        let b = File("b");
    }                                 // b is closed here
    let c = File("c");
    keep(c);                          // c moves into keep; using c now is an error
    File *p = new File("heap");       // on the heap: closed by `delete`
    delete p;
    print("end");
}                                     // a is closed here
```

```bash
open a
open b
close b
open c
keeping c
close c
open heap
close heap
end
close a
```

### Blocks: braces or indentation
A block can be written in braces, or as in Python: a `:` at the end of a line, and the lines
indented under it (a line's end ends a statement there; `elif` and `pass` work too). Both can be
mixed in one program. A `:` followed by more on its line makes a one-line block.
```c
def sign(n):                          # `:` and the lines indented under it
    if n < 0:
        return -1
    elif n == 0:
        return 0
    else:
        return 1

def main():
    for x in [-3, 0, 8]:
        print(sign(x))
    let n = 0
    while n < 3: n += 1               # a one-line block
    if n == 3 {                       # braces work here too
        print("n is {}", n);
    }
```

```bash
-1
0
1
n is 3
```

### C as it's written
C's own habits work too: a body of one statement needs no braces after `if (...)`, `else`,
`for (...)` or `while (...)`; a function can be `static` (every function already belongs to its
program); and `const T *p` is a pointer whose values can be read but not written through it.
```c
static int sum(const int *values, int n) {
    int total = 0;
    for (int i = 0; i < n; i++) total += values[i];
    return total;
}

static int sign(int x) {
    if (x > 0) return 1;
    else if (x < 0) return -1;
    else return 0;
}

int main(void) {
    int a[4] = {3, -1, 4, -1};
    int i = 0;
    while (a[i] > 0) i++;
    printf("%d %d %d\n", sum(a, 4), sign(a[i]), i);
    return 0;
}
```

```bash
5 -1 1
```
A condition that only starts with parentheses still works before a block:
`if (a + b) % 2 == 0 { ... }`.

### A program's arguments

What's written after the program's name when it's started, `greet Ada Bob`, read in any language's way:

```rust
import sys

def main():
    for name in sys.argv[1:]:
        print(f"Hello {name}")
```

| Language | Written | Gives |
|---|---|---|
| Python | `sys.argv` | the program's name, then its arguments |
| Rust | `std::env::args()`, `env::args().skip(1)`, `.collect()` | the same |
| Go | `os.Args` | the same |
| C, C++ | `int main(int argc, char** argv)` | how many, and the same as strings |
| C, in Surf's types | `fn main(argc: int, argv: **u8)` | how many, and C's own pointers, a `null` after the last |
| JavaScript | `process.argv`, `process.argv.slice(2)` | the program's name twice (Node's own, then the script's), then its arguments |
| Java, C# | `static void main(String[] args)`, `static void Main(string[] args)` in a class | the arguments alone |

They're a list of strings, in UTF-8 on every system. Windows gives a program its arguments as one line of text: Surf takes it apart
by the rules Microsoft's C library has for quotes and backslashes. `sys.exit(1)`, `std::process::exit(1)`, `os.Exit(1)` and
`process.exit(1)` end the program, as `exit(1)` does.

## Programs of several files
A program can be split into files, each used the way its language does: C's `#include` pastes a
file in where it's written (`#pragma once` keeps it to once, as do C's include guards), Python's
`import board` and `from board import draw`, Rust's `mod board;` and `use board::draw;`, and
JavaScript's `import { draw } from "./board"`. A file is looked for next to the file using it
(`import ui.menu` is `ui/menu.sf`) and read once. What a file declares is the program's: `draw()`
works, and so do `board.draw()` and `board::draw()` (unless a variable is called `board`). Two
files declaring the same name is an error that shows both. `#include <stdio.h>` and Rust's
`use std::...` are skipped: C's library is Surf's already.
```text
// main.sf                             // board.sf
#include "config.sf"                   #include "config.sf"
import board                           fn draw() {
mod score;                                 print("{} by {}", WIDTH, HEIGHT);
use score::Score;                      }
import { Item } from "./items";

fn main() {                            // config.sf
    draw();                            #pragma once
    board.draw();                      #define WIDTH 24
    board::draw();                     #define HEIGHT 12
}
```

## The preprocessor and macros
C's preprocessor runs before the rest: `#define NAME value` and function-like macros
(`#define SQ(x) ((x) * (x))`), replaced where they're used, `#undef`, and `#if`, `#ifdef`,
`#ifndef`, `#elif`, `#else` and `#endif` (with `defined(NAME)`). The target defines `_WIN32`,
`__linux__` or `__APPLE__`, and `__x86_64__` or `__i386__`; `-D NAME` or `-D NAME=value` on the
command line defines more. `#error "message"` stops the build with that message. Rust's
`macro_rules!` works too, with `$x:expr` (an expression stays whole), `$x:ident`, `$x:tt`, ... and
repetitions (`$( ... ),*`). A `#` starting a line with another word is a comment, as in Python.
```c
#define WIDTH 8
#define SQ(x) ((x) * (x))                // replaced where it's used, as in C

#ifdef _WIN32
#define SYSTEM "Windows"
#elif defined(__linux__)
#define SYSTEM "Linux"
#else
#define SYSTEM "macOS"
#endif

macro_rules! sum {                       // Rust
    ($first:expr $(, $rest:expr)*) => { $first $(+ $rest)* };
}

fn main() {
    print("{} {} {}", WIDTH, SQ(WIDTH + 1), sum!(1, 2, 3, 4));
#ifdef DEBUG
    print("built with -D DEBUG on {}", SYSTEM);
#endif
}
```

```bash
8 81 10
```

## Snake: a game in Surf
[`examples/snake`](examples/snake) is a game of Snake in Surf, in six files that use each other in
each language's way and are written in each one's style: classes in C++'s, TypeScript's and
Python's, an item made from another, a terminal put back when the game ends (Rust's `Drop`),
macros, and the keyboard and clock read with each system's own functions (`#ifdef _WIN32`).
Steer with the arrow keys or WASD; `q` quits.
```console
> surf examples/snake/main.sf -r          # play
> surf -D DEMO examples/snake/main.sf -r  # watch it play itself
```
```text
+------------------------+
|    $            *      |
|  oooooooooooooooooo    |
|  ooooooo          o    |
|    ooo@o          ooooo|
|    ooooo              o|
|                       o|
+------------------------+
Score 70  Length 50  Turn 574
```
[`snake.c`](examples/snake/snake.c) is the same game in C; the tests check that the demo plays
exactly the same in both, on every target, assembler and linker, optimized or not.
[`plain.sf`](examples/snake/plain.sf) is the game once more, written as `snake.c` is (one file of
structs, functions and pointers), so that what Surf and a C compiler make of the same program can
be compared; its demo is checked against `snake.c`'s too.

## Algorithms: searching, lists, graphs and trees
[`examples/algorithms`](examples/algorithms) has the classics, each a program of its own that
prints what it found and checks itself (a tree says whether its rules hold). They use what the
language has for the job: generics for containers of any type, lambdas to visit each value,
optionals for "not found", enums and `match`, strings.
```console
> surf examples/algorithms/graphs.sf -r
```

| Program | What it does | What it uses |
|---|---|---|
| [Searching](examples/algorithms/search.sf) | linear, binary, jump and interpolation search among 1,000 sorted numbers, with how many values each looks at; binary search and "where would it go" on words and floats | generic functions (`binary<T>`), `int?` for "not there", `match` |
| [Linked list](examples/algorithms/linked_list.sf) | a list of any type: add at either end, find, remove, reverse, visit each value | `struct Node<T>`, `impl<T> List<T>`, `new` and `delete`, `while let`, lambdas that change the variables around them |
| [Graphs](examples/algorithms/graphs.sf) | breadth-first and depth-first search, how many parts a map is in, the shortest way by distance (Dijkstra), an order that respects "this before that" (topological sort), and finding a circle | methods, lambdas as visitors, recursion, arrays of structs |
| [A*](examples/algorithms/astar.sf) | the shortest way through a map with walls, drawn on the map, and how many squares it tried with and without its guess | an enum for squares, `match` on characters, a binary heap, `let ... else` |
| [Red-black tree](examples/algorithms/red_black.sf) | a balanced search tree from any key to any value: 1,000 keys put in in order stay 17 deep; a count of words | `Tree<K, V>` with two types, rotations through pointers, `V?` |
| [B-tree](examples/algorithms/btree.sf) | a search tree with several keys in a node, as databases keep their indexes: 2,000 keys, six nodes read to find one | arrays inside structs, `new`, ranges counted backwards |

Each one's output is in a `.out` file beside it, and the tests run them all on every target,
backend and level against it.

## Sorts: twelve ways to sort
[`examples/sorts`](examples/sorts) sorts the same numbers twelve ways. Each sort is in a file of
its own, written in a style of its own, and `sorts.sf` uses the files each language's way. Run as
it is, it shows each sort at work on a row of bars, every move as it's made; its demo sorts 2,000
numbers each way and prints how many moves each took.
```console
> surf examples/sorts/sorts.sf -r          # watch
> surf -D DEMO examples/sorts/sorts.sf -r  # the demo
```
```text
quick          90 moves
                                             ###
                                          ######
                                       #########
                         #      #    # #########
                      #  # #   ##    # #########
                      # ## #   ####  # #########
                      ######  #####  # #########
                      ###### ####### ###########
                     ###########################
              #  #@  ###########################
              ####@ ############################
            #@####@#############################
         ####@####@#############################
      #######@####@#############################
   ##########@####@#############################
#############@####@#############################
```

| Sort | How it sorts | Its file is written in |
|---|---|---|
| [Bubble](examples/sorts/bubble.sf) | neighbours the wrong way round change places, pass after pass | Python: `def`, indented blocks, `range`, `not` |
| [Insertion](examples/sorts/insertion.sf) | each value goes back to its place among those before it | C |
| [Selection](examples/sorts/selection.sf) | the smallest value left goes to the front of what's left | Rust: `fn`, `let mut`, ranges |
| [Quick](examples/sorts/quick.sf) | the values are split around one of them, then each side is sorted the same way | Go: `var`, and `for` with a condition alone |
| [Merge](examples/sorts/merge.sf) | each half is sorted, then the two are merged | C's pointers (`*out = *left;`) |
| [Heap](examples/sorts/heap.sf) | the largest value of a heap goes to the end, and the heap is put right | Rust: a `struct` and its `impl` |
| [Counting](examples/sorts/counting.sf) | how many there are of each value is counted, then that many are written | TypeScript: `export function`, `: void` |
| [Radix](examples/sorts/radix.sf) | by the last hexadecimal digit, then by the one before it, and so on | C++: a class whose destructor gives its memory back |
| [Bucket](examples/sorts/bucket.sf) | the values are dealt into buckets by size, then each bucket is sorted | Python: a class with `__init__` and `__del__` |
| [Shell](examples/sorts/shell.sf) | insertion sort over values a gap apart, for smaller and smaller gaps | Java: a class with `private` members |
| [Comb](examples/sorts/comb.sf) | bubble sort over values a gap apart, the gap shrinking to 1 | Rust, with a `macro_rules!` |
| [Intro](examples/sorts/intro.sf) | quick sort that hands short parts to insertion sort and stubborn ones to heap sort | a mix of the three files' styles |

[`sorts.c`](examples/sorts/sorts.c) is the same twelve in one file of C. The tests check that both
demos print the same, on every target, assembler, linker and level, and the tables in the next
section compare what gcc and Surf make of them, each sort by itself too.

## Programs written twice: Surf and gcc compared
Seven more programs are written in C and then in Surf the way the C is written (the same text but
for what Surf spells differently: `u8` for `char`, `div` for an int's `/`, no headers), so what gcc
and Surf make of one program can be compared: its size, its speed, and what it prints.

| Program | What it is | |
|---|---|---|
| [Blocks](examples/blocks) | a falling-blocks game; its demo plays 500 pieces by itself, rating every place a piece can land | `surf examples/blocks/blocks.sf -r` |
| [Mines](examples/mines) | find the 40 mines in a 16 x 16 field (type `4 7` to show a square, `f 4 7` to flag it); its demo plays 40 games by rules and guesses | `surf examples/mines/mines.sf -r` |
| [Words](examples/words) | text tools on its input: counts as `wc` does, the words used most (a hash table), the lines sorted (quicksort), the lines with a word (as `grep` does), each line's words turned around | `surf examples/words/words.sf` then `words < file.txt` |
| [Crunch](examples/crunch) | number work: a Mandelbrot set drawn in text with whole numbers, the primes below two million, ten queens, Collatz chains, a product of matrices | `surf examples/crunch/crunch.sf -r` |
| [Threads](examples/threads) | the primes below two million counted by four threads at once: each takes the next block of numbers from a counter under a lock, and adds what it finds to atomic counts | `surf examples/threads/threads.sf -r` |
| [Bignum](examples/bignum) | whole numbers too big for any machine word: 3000!, the 30000th Fibonacci number, 7 to the 20000th and pi to 3000 digits; C's written by hand (digits in base 10^9), Surf's its own big integers | `surf examples/bignum/bignum.sf -r` |
| [Decimals](examples/decimals) | money and numbers kept in tens: the monthly payments of 1,500 loans and the interest each pays month by month to the cent, a harmonic sum of 150,000 terms, e and the square root of 2 to 28 digits; C's written by hand (32-bit digits, rounded half to even as Python's), Surf's its own decimals | `surf examples/decimals/decimals.sf -r` |
| [Fractions](examples/fractions) | exact rational numbers: the Bernoulli numbers to B(90) (Akiyama–Tanigawa), the harmonic number H(1500) and the 400th convergent of e's continued fraction, each shown by its numerator's and denominator's digits; C's written by hand (base 10^9 digits, Knuth's long division, Euclid's algorithm, kept reduced as Python's), Surf's its own fractions | `surf examples/fractions/fractions.sf -r` |
| [Maps](examples/maps) | keys and their values: the frequencies of a generated text's 300,000 words and the ten most frequent, the Collatz chains below 100,000 remembered in a map, and a breadth-first search of a 20,000-node graph kept as a map of lists; C's written by hand (an insertion-ordered open-addressing table), Surf's its own dictionaries | `surf examples/maps/maps.sf -r` |
| [Sets](examples/sets) | values each held once: the primes below 200,000 in a set (twin primes, Goldbach's sums), two generated texts' words (what both have, either has, only one has), a breadth-first search of a 30,000-node graph a level at a time, and the numbers below 300,000 reached from 1, taken from a set of those to do one at a time; C's written by hand (an insertion-ordered open-addressing table), Surf's its own (Python's) sets | `surf examples/sets/sets.sf -r` |
| [Queues](examples/queues) | values taken out in the order they went in, from both ends, or the least first: the distances in a 1,200 x 800 maze (a queue), the greatest and least of each 500 of a million numbers (two queues used at both ends), 200,000 people in a circle counted out, the cheapest ways through a hilly grid (a priority queue of costs and places), and the middle one of a million numbers so far (two priority queues); C's ring and four-children heap written by hand, Surf's its own: Python's `deque`, Java's `PriorityQueue` | `surf examples/queues/queues.sf -r` |
| [Keys](examples/keys) | maps and sets whose keys are tuples: Conway's game of life on a board without edges for 150 generations (the live cells a set of points, their neighbours counted in a map), a 320 x 320 maze searched breadth first (each open cell's distance in a map), the edit distance of two made-up sequences of 420 worked out by a function that remembers what it has worked out (in a map keyed by the two places), and every state three jugs of water can be brought to, for four sets of jugs (a set of triples); C's written by hand (each tuple packed into one 64-bit number, insertion-ordered open-addressing tables), Surf's its own (Python's) tuples, dictionaries and sets | `surf examples/keys/keys.sf -r` |
| [Arrays](examples/arrays) | arrays' own functions, on the arrays themselves: 40 shuffling machines that cut a deck of 52 cards (`rotate_left`), swap cards a gap apart (`swap`) and turn it over (`reverse`), until it's back in order (`==`), card 0 found each round (`index`); 500 made-up numbers sorted 600 times (`sort`) and looked for (`in`, `index`, `count`); and 400 players' records sorted by score and by age (`sort_by_key`) over 120 seasons; C's written by hand (its numbers sorted by the C library's `qsort`, its records by a merge sort that keeps equal keys in order), Surf's its own arrays' functions | `surf examples/arrays/arrays.sf -r` |
| [Matrix](examples/matrix) | linear algebra on doubles: sums, products, transposes, the determinant, LU, solving `A x = b`, the inverse, eigenvalues and eigenvectors (power iteration, Jacobi), QR, Cholesky, the rank and the singular values (SVD), each checked by putting it back together | `surf examples/matrix/matrix.sf -r` |

[Sorts](#sorts-twelve-ways-to-sort) is compared with them. Its Surf version isn't C's text (it's
twelve files in as many styles), but the sorts are the same, move for move.

`-D DEMO` builds each one's demo, which runs by itself and prints the same every time; the tests
check that the Surf version's prints exactly what the C version's does, on every target,
assembler, linker and level ([`tests/demos.rs`](tests/demos.rs)). The tables below come from
[`scripts/compare.py`](scripts/compare.py), which builds every program with both compilers and
measures it; run `python3 scripts/compare.py --readme` to measure on your own machine. The code's
bytes are those of the program's own instructions in its object file, on both sides: not the C
library's, nor the start-up code every executable carries, and not Surf's runtime's or its
libraries' (its lists, threads and big numbers), which Surf puts in an object of their own, as C's
library is outside a C program. The executable files are the programs as they're run, with all
the code Surf links in (each also uses the system's C library, which isn't in the file).

<!-- compare:start -->
✅ and in bold: where Surf's is smaller or faster than gcc's at every level that optimizes
(`-O2` and `-O3`; for sizes `-Os` too). The last column sets Surf's best against gcc's best:
✅ where Surf wins, ❌ where gcc does. `sse2` and `avx2`: Surf's `--cpu`, the vector
registers its `-O3` loops through arrays use (16 bytes at a time, the default, or 32).
Each gcc number is the better of two gccs': Cygwin's, which compiles the programs' POSIX
code, and MinGW-w64's, a native Windows gcc that compiles their `_WIN32` code as Surf does
(† where it's MinGW's).

Code bytes (Windows AMD64, gcc (GCC) 11.4.0 and MinGW-w64: gcc.exe (Rev5, Built by MSYS2 project) 16.1.0):

| Program | gcc `-O0` | gcc `-O2` | gcc `-O3` | gcc `-Os` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Snake | 4,160† | 2,208† | 2,400 | 1,648† | 3,092 | 3,092 | 3,156 | 2,834 | 2,834 | **1,597** ✅ | **1,420** ✅ | ✅ 14% smaller |
| Blocks | 3,984† | 1,952 | 5,264 | 1,472† | 9,898 | 9,898 | 9,898 | 9,060 | 9,060 | 1,474 | **1,384** ✅ | ✅ 6% smaller |
| Mines | 3,344 | 1,584 | 2,032 | 1,296 | 2,441 | 2,441 | 2,441 | 2,362 | 2,362 | **1,268** ✅ | **1,210** ✅ | ✅ 7% smaller |
| Words | 5,328† | 3,552 | 5,152 | 2,112† | 4,659 | 4,659 | 4,275 | 4,205 | 3,821 | 2,428 | **2,103** ✅ | ✅ 0% smaller |
| Crunch | 2,208† | 1,408 | 3,200 | 1,024 | 2,107 | 2,107 | 2,107 | 1,979 | 1,979 | 1,054 | **995** ✅ | ✅ 3% smaller |
| Sorts | 6,080 | 4,400 | 25,136† | 2,848 | 18,368 | 18,368 | 18,048 | 23,684 | 23,364 | **2,518** ✅ | **2,396** ✅ | ✅ 16% smaller |
| Matrix | 14,672† | 9,632 | 13,712 | 6,240† | 14,104 | 14,104 | 14,165 | 14,248 | 14,309 | 6,375 | **5,686** ✅ | ✅ 9% smaller |
| Threads | 688 | 432 | 528† | 368 | 930 | 930 | 930 | 930 | 930 | **300** ✅ | **295** ✅ | ✅ 20% smaller |
| Bignum | 3,696 | 3,072 | 4,080 | 1,936 | 32,247 | 32,247 | 32,247 | 30,583 | 30,583 | **1,348** ✅ | **1,336** ✅ | ✅ 31% smaller |
| Decimals | 13,568† | 10,800 | 19,488 | 7,936† | **4,642** ✅ | **4,642** ✅ | **4,642** ✅ | **4,642** ✅ | **4,642** ✅ | **2,638** ✅ | **2,623** ✅ | ✅ 67% smaller |
| Fractions | 10,992† | 10,016 | 11,760 | 6,176 | 31,730 | 31,730 | 31,730 | 30,963 | 30,963 | **1,992** ✅ | **1,958** ✅ | ✅ 68% smaller |
| Maps | 4,992 | 4,048 | 4,448 | 2,448† | 8,588 | 8,588 | 8,588 | 8,588 | 8,588 | **1,510** ✅ | **1,502** ✅ | ✅ 39% smaller |
| Sets | 6,352 | 5,616 | 7,200† | 3,472 | 21,535 | 21,535 | 21,535 | 21,568 | 21,568 | **1,795** ✅ | **1,769** ✅ | ✅ 49% smaller |
| Keys | 6,240 | 5,088† | 6,608 | 3,072 | 12,614 | 12,614 | 12,614 | 13,023 | 13,023 | **2,791** ✅ | **2,736** ✅ | ✅ 11% smaller |
| Arrays | 3,968† | 2,592 | 7,040† | 1,680 | 2,658 | 2,658 | 2,786 | 2,594 | 2,722 | **1,066** ✅ | **1,061** ✅ | ✅ 37% smaller |
| Numpy | 6,400† | 3,328 | 5,376 | 2,592† | 4,302 | 4,302 | 4,299 | 4,220 | 4,217 | **2,080** ✅ | **2,186** ✅ | ✅ 20% smaller |
| Math | 5,344† | 4,320† | 5,680† | 2,672 | 6,534 | 6,534 | 6,292 | 6,309 | 6,046 | 2,738 | **2,611** ✅ | ✅ 2% smaller |

Bytes of each executable file (gcc's without its symbols, `-s`):

| Program | gcc `-O2` | gcc `-O3` | gcc `-Os` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Snake | 11,776 | 11,776 | 11,264 | **7,168** ✅ | **7,168** ✅ | **7,680** ✅ | **4,608** ✅ | **5,120** ✅ | **5,120** ✅ | **3,072** ✅ | ✅ 73% smaller |
| Blocks | 11,264 | 14,336 | 10,752 | 16,896 | 16,896 | 17,920 | 10,752 | 11,264 | **5,120** ✅ | **3,072** ✅ | ✅ 71% smaller |
| Mines | 10,752 | 11,264 | 10,752 | **6,144** ✅ | **6,144** ✅ | **6,656** ✅ | **4,096** ✅ | **4,608** ✅ | **4,096** ✅ | **3,072** ✅ | ✅ 71% smaller |
| Words | 12,800 | 14,336 | 11,264 | **9,728** ✅ | **9,728** ✅ | **9,728** ✅ | **6,144** ✅ | **6,144** ✅ | **7,168** ✅ | **4,096** ✅ | ✅ 64% smaller |
| Crunch | 10,752 | 12,288 | 10,240 | **5,120** ✅ | **5,120** ✅ | **5,632** ✅ | **3,584** ✅ | **4,096** ✅ | **3,584** ✅ | **2,560** ✅ | ✅ 75% smaller |
| Sorts | 13,824 | 43,520† | 12,288 | 24,064 | 24,064 | 24,064 | 26,624 | 27,136 | **7,680** ✅ | **5,632** ✅ | ✅ 54% smaller |
| Matrix | 19,456 | 24,064 | 15,872 | 23,552 | 23,552 | 24,064 | 19,968 | 20,480 | **14,336** ✅ | **10,240** ✅ | ✅ 35% smaller |
| Threads | 9,728 | 9,728 | 9,728 | **6,656** ✅ | **6,656** ✅ | **7,168** ✅ | **6,144** ✅ | **6,144** ✅ | **5,120** ✅ | **4,608** ✅ | ✅ 53% smaller |
| Bignum | 12,288 | 13,312 | 11,264 | 54,784 | 54,784 | 55,296 | 47,616 | 48,128 | 11,264 | **8,704** ✅ | ✅ 23% smaller |
| Decimals | 19,968 | 29,184 | 17,408 | 34,304 | 34,304 | 34,816 | 30,208 | 30,208 | 17,408 | **13,312** ✅ | ✅ 24% smaller |
| Fractions | 19,456 | 20,992 | 15,360 | 120,832 | 120,832 | 120,832 | 112,128 | 112,640 | 16,896 | **13,824** ✅ | ✅ 10% smaller |
| Maps | 13,312 | 13,824 | 11,776 | 22,016 | 22,016 | 23,040 | 20,480 | 20,992 | 12,288 | **10,752** ✅ | ✅ 9% smaller |
| Sets | 15,360 | 17,408 | 13,312 | 30,720 | 30,720 | 31,232 | 28,672 | 29,184 | **11,264** ✅ | **10,240** ✅ | ✅ 23% smaller |
| Keys | 15,360 | 16,384 | 12,800 | 26,624 | 26,624 | 26,624 | 24,064 | 24,576 | 13,312 | **11,776** ✅ | ✅ 8% smaller |
| Arrays | 11,776 | 25,088† | 10,752 | 11,264 | 11,264 | 11,264 | **8,192** ✅ | **9,216** ✅ | **7,168** ✅ | **5,632** ✅ | ✅ 48% smaller |
| Numpy | 12,288 | 15,360 | 11,776 | 28,160 | 28,160 | 28,672 | 17,408 | 18,432 | 16,384 | **10,752** ✅ | ✅ 9% smaller |
| Math | 17,408 | 18,432 | 13,312 | **10,240** ✅ | **10,240** ✅ | **10,240** ✅ | **9,216** ✅ | **9,728** ✅ | **6,144** ✅ | **5,120** ✅ | ✅ 62% smaller |

Run time of each demo, many times over (millions of the processor's cycles a run takes, the least of 7, the
builds of a program run in turns):

| Program | gcc `-O0` | gcc `-O2` | gcc `-O3` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Blocks | 3,454† | 626† | 531† | 558 | 557 | 555 | **522** ✅ | **517** ✅ | 1,043 | 1,003 | ✅ 3% faster |
| Mines | 1,724† | 667 | 400† | **399** ✅ | **398** ✅ | **399** ✅ | **380** ✅ | **382** ✅ | 609 | 584 | ✅ 5% faster |
| Words | 1,521† | 528† | 512† | 557 | 557 | 553 | **510** ✅ | **500** ✅ | 738 | 616 | ✅ 2% faster |
| Crunch | 1,066† | 409† | 371† | **248** ✅ | **245** ✅ | **247** ✅ | **246** ✅ | **243** ✅ | 485 | 469 | ✅ 35% faster |
| Sorts | 1,311† | 532† | 323† | **270** ✅ | **268** ✅ | **247** ✅ | **265** ✅ | **250** ✅ | 627 | 452 | ✅ 24% faster |
| Matrix | 539† | 127† | 110† | **105** ✅ | **106** ✅ | **106** ✅ | **105** ✅ | **106** ✅ | 136 | 133 | ✅ 5% faster |
| Threads | 1,308† | 1,235† | 1,235† | **1,015** ✅ | **1,016** ✅ | **1,015** ✅ | **1,033** ✅ | **1,032** ✅ | 1,261 | 1,241 | ✅ 18% faster |
| Bignum | 3,352† | 638† | 635† | **418** ✅ | **419** ✅ | **419** ✅ | **467** ✅ | **419** ✅ | **448** ✅ | **487** ✅ | ✅ 34% faster |
| Decimals | 860† | 414† | 359† | **334** ✅ | **333** ✅ | **332** ✅ | **334** ✅ | **334** ✅ | 442 | 440 | ✅ 8% faster |
| Fractions | 304† | 215† | 201† | **68** ✅ | **68** ✅ | **68** ✅ | **67** ✅ | **67** ✅ | **75** ✅ | **77** ✅ | ✅ 67% faster |
| Maps | 353† | 188† | 186† | **143** ✅ | **143** ✅ | **142** ✅ | **143** ✅ | **142** ✅ | 235 | 237 | ✅ 24% faster |
| Sets | 670† | 354† | 350† | **270** ✅ | **267** ✅ | **267** ✅ | **265** ✅ | **264** ✅ | 417 | 401 | ✅ 25% faster |
| Keys | 748† | 332† | 342† | **258** ✅ | **257** ✅ | **258** ✅ | **258** ✅ | **258** ✅ | 406 | 404 | ✅ 23% faster |
| Arrays | 326† | 221† | 209† | **94** ✅ | **94** ✅ | **93** ✅ | **91** ✅ | **90** ✅ | **110** ✅ | **120** ✅ | ✅ 57% faster |
| Numpy | 82† | 26† | 26† | **25** ✅ | 26 | **25** ✅ | **25** ✅ | **24** ✅ | 38 | 37 | ✅ 8% faster |
| Math | 212† | 168† | 166† | **153** ✅ | **152** ✅ | **150** ✅ | **152** ✅ | **151** ✅ | 167 | 166 | ✅ 10% faster |

Math above is built with `--shared-runtime`: its math functions are in a library beside it,
as C's are in a DLL for gcc's (not counted for either). By default they're in the program:

|  | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` |
|---|---:|---:|---:|---:|---:|---:|---:|
| Math: bytes of the program with the functions in it | 147,968 | 147,968 | 134,656 | 146,432 | 133,632 | 40,448 | 39,424 |
| Math: bytes of the library beside it | 247,382 | 247,382 | 122,966 | 247,382 | 122,966 | 247,382 | 247,382 |
| Math: run time with the functions in it | 153 | 151 | 166 | 154 | 167 | 899 | 908 |

Each of Sorts' twelve sorts by itself: the moves it makes sorting 2,000 numbers, and the time
of sorting them that many times (millions of the processor's cycles a run takes, the least of 7, in turns; starting
the program is some of each):

| Sort | Moves | Times sorted | gcc `-O2` | gcc `-O3` | Surf `-O2` | Surf `-O3` sse2 | Surf `-O3` avx2 | Surf `-O3 --no-checks` sse2 | Surf `-O3 --no-checks` avx2 | Surf `-Os` | Surf `-Os --no-checks` | Surf's best vs gcc's best |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| bubble | 984,437 | 40 | 153† | 174† | **152** ✅ | **152** ✅ | **134** ✅ | 153 | **134** ✅ | 378 | 376 | ✅ 12% faster |
| insertion | 986,430 | 60 | 80† | 66† | **64** ✅ | **63** ✅ | **64** ✅ | **64** ✅ | **63** ✅ | 320 | 104 | ✅ 5% faster |
| selection | 1,994 | 60 | 603† | 204† | **119** ✅ | **119** ✅ | **120** ✅ | **121** ✅ | **121** ✅ | 204 | 205 | ✅ 42% faster |
| quick | 11,559 | 1,500 | 154† | 150† | **133** ✅ | **132** ✅ | **133** ✅ | **131** ✅ | **133** ✅ | 351 | 217 | ✅ 13% faster |
| merge | 21,952 | 1,500 | 189† | 200† | **183** ✅ | **183** ✅ | **179** ✅ | 194 | **177** ✅ | 615 | 410 | ✅ 6% faster |
| heap | 20,167 | 1,500 | 375† | 318† | **278** ✅ | **278** ✅ | **279** ✅ | **278** ✅ | **278** ✅ | 505 | 492 | ✅ 13% faster |
| counting | 2,000 | 6,000 | 177† | 179† | **158** ✅ | **158** ✅ | **155** ✅ | **156** ✅ | **155** ✅ | 230 | 183 | ✅ 12% faster |
| radix | 6,000 | 4,000 | 318† | 320† | 318 | **316** ✅ | **307** ✅ | **314** ✅ | **307** ✅ | 472 | 374 | ✅ 3% faster |
| bucket | 130,077 | 400 | 122† | 121† | **95** ✅ | **97** ✅ | **95** ✅ | **91** ✅ | **98** ✅ | 308 | **115** ✅ | ✅ 25% faster |
| shell | 29,874 | 1,500 | 359† | 359† | **286** ✅ | **290** ✅ | **285** ✅ | **280** ✅ | **274** ✅ | 568 | **354** ✅ | ✅ 24% faster |
| comb | 9,363 | 2,000 | 433† | 462† | **411** ✅ | **412** ✅ | **406** ✅ | **412** ✅ | **411** ✅ | 558 | 553 | ✅ 6% faster |
| intro | 13,072 | 1,500 | 165† | 151† | **133** ✅ | **132** ✅ | **134** ✅ | **133** ✅ | **134** ✅ | 347 | 220 | ✅ 13% faster |
<!-- compare:end -->

## Optimizing
Like a C compiler, Surf optimizes unless told not to, and every level gives the same results:
the tests build every program at `-O0`, at the default `-O2` and, for 64-bit targets, at `-O1`, `-O3`
(also with each `--cpu` the machine has) and `-Os`,
on every target, assembler and linker, and compare what each prints with C.

A big program built again after a change has only the functions that changed made again, at every
level: about 0.1 s for 10,000 functions (on 64-bit Windows; [`--clean`](docs/cli.md#building-again-after-a-change---clean)
builds it all).

| Level | What it does |
|---|---|
| `-O0` | the quickest to build: on 64-bit targets every value gets a register for as long as it's needed, and what's cheap to find is left out (numbers worked out, copies, what nothing reads), but no function is put where it's called and no loop is changed; on 32-bit targets each operation becomes the same few instructions every time and every variable lives in memory |
| `-O1` | on 64-bit targets, all of `-O2` but most of what does several rounds of a loop at once and what changes how data is kept (a list of structs in two parts, bytes compared eight at a time): but for loops through a list, whose length and place are read once and whose indexes are checked before the loop where they can be, loops mostly run a round at a time, as they're written; a struct read from a list and used only a field at a time (`for o in orders { total += o.price; }`) isn't copied: the fields used are read from where they are (at `-Os` too), and what an `if` on such a field adds to a sum is worked out in every round and added, or 0, without a jump; `orders.append(Order { ... })` makes the struct right in its place in the list; on 32-bit targets, numbers and variables go straight into instructions (`add eax, 5`, `cmp ebx, 10`), conditions jump without working out a 0 or 1 first, `x += 1` changes `x` where it is, arguments go straight into their registers (on 64-bit Windows a function's frame keeps the 32 bytes each call needs, rather than every call making room for them), and a pass over the assembly drops what isn't needed (a `push` and a `pop` in a row, a jump to the next line, code after a `jmp`, a `test` of what an `and`, `or` or `xor` has just made) |
| `-O2` (also `-O`), the default, and `-O3` | on 64-bit targets the two make the same code: makes each function the way optimizing C compilers do: every value, variables and what's worked out on the way alike, gets a register for as long as it's needed, chosen with the whole function in view; ints are 32-bit values (`add esi, edx`, with no sign extension after each step); there's no frame pointer (the frame is made once and addressed from `rsp`); a small function, or one called from a single place, is put where it's called (in a loop, a somewhat bigger one too, and an argument the function never uses isn't worked out); a loop of up to 16 rounds with a small body is written out once for each round (the 3 x 3 squares around a square, say), and a small function called in it is put in place there too, and what a loop works out the same in every round is worked out once before it, checks included (and arithmetic from anywhere in the loop, which can't fail); a value a loop reads and changes in memory lives in a register while the loop runs, read before it and, if the loop changes it, written back after (a global int whose address is never taken, in a loop that calls nothing; a variable or field in the frame no pointer can reach; and a variable kept in the frame only because registers run short elsewhere in the function); in a loop over `i`, a value worked out as `i * k + rest` (`a[y * WIDTH + x]` in a loop over `y`) is kept and moved by `k` each round instead of multiplied (strength reduction); `if (a[i] == 0) full = 0` and `if (a[i] == 0) holes++` are done without a jump; arrays are cleared and copied 16 bytes at a time; a loop that counts through arrays doing the same to each element (`a[i] = b[i] * 3 + k`), or adding them up, counting them or keeping the greatest or the least of them, is done as many elements at a time as a vector register holds (16 bytes, or 32 or 64 with `--cpu`, below), the loop itself doing what's left, so it stops at a wrong index or a null pointer just where it always would; a division by a number is a multiplication and shifts, as C compilers do (by a power of two, shifts alone), not `idiv`, and of what's known to be 0 to 2^25 - 1 (a hash kept below a prime, times 31, plus a byte) one multiplication by a number below 2^31 and one shift, nothing added or taken back after (`imul rax, rax, 1125896530` / `shr rax, 50` for 1000003), and of any int by a number whose 32-bit multiplier would need the dividend added back after it (1000003 or 7) one 64-bit multiplication by a number of up to 33 bits and one shift, the dividend's sign taken away to round toward 0 (`mov r11, 2251793059` / `imul rax, r11` / `sar rax, 51` for 1000003: two steps fewer to wait for than C compilers' `imul`, `shr`, `add`, `sar`, `sub`); `if (x >> n) & 1` is `bt x, n`, and `x % 8 == 0` or `x & 7 != 0` a `test` of those bits; `c >= 'a' && c <= 'z'` is one unsigned comparison (`c - 97` below 26), and `c == ' ' || c == '\n' || c == '\t'` (three numbers or more, less than 64 apart) a range test and a `bt` of their bits; `if (a[i] == x) found = 1`, where `found` only ever holds 0 or 1, is `found |= a[i] == x`, without a jump; a loop tested first is tested once before it and then after each round; `x * 31` is `(x << 5) - x`; a sum and a number, or a multiplication by 2, 3, 5 or 9 and a number, are one `lea` (`lea eax, [rcx+rcx*2+1]` for `3 * n + 1`, `lea eax, [rcx+rcx+1]` for `2 * n + 1`); the numbers in an index, in sums and in products by a number alike (`(y - 1) * 16 + (x + 1)`, a grid's neighbour), are part of the address (`[rbx+r10+241]` for `y * 16 + x` in r10), where no step of the index can go past an int, so the neighbours are read from one register; `a[i + gap]` in a loop over `i`, `gap` a variable the loop leaves alone and neither it, `i` nor their sum past an int, is `[r + i*4]`, `r` being `a + gap*4`, worked out once before the loop; what's worked out twice (an index, an address, a value read from memory that nothing can have changed since) is worked out once, also after an `if` where both ways knew it; an address on the stack is never checked for null; a value read from memory for one instruction is read by that instruction (`cmp dword [rbx+8], 5`, `inc dword [rbx+4]`); a division gives its quotient and its remainder at once; an index that a counting loop keeps in range isn't checked (`a[i]` in `for i in 0..10` on an array of 10); and a place in the frame whose address a function was given is used directly once that function's code is where the call was. What a loop's test says of its counter holds after the loop as well (`top` is 0 to 20 after `while top < 20 && ...: top += 1`), so an index made from it needs no sign extension, and a counter whose range may be negative gets a 64-bit copy for indexing; a counter used only in its own test is replaced by the index it's used to work out (`i * 10 + col < 200 + col`); `n / 2` where `n % 2 == 0` is one shift, and after `n = 3 * n + 1` of an odd `n` the tests its being even decides are skipped; `count += x == 0` is `cmp x, 1` / `adc`; `if (a[i] < b[j]) { *out = a[i]; i++ } else { *out = b[j]; j++ }` is `cmov`s, without a jump, unless the values compared are read through what the choice moves (a merge, `*r < *l`: each round's reads would wait on the last round's choice), where a jump the processor guesses right is faster, and the loop is laid out as gcc lays it out, one way, the test of whether a side is done, the comparison, the other way, so that either way round takes one jump; an array of the function's own that a loop then fills all through isn't cleared first (nor one each round of a loop fills all through before anything reads it, and only prints after: a line of text made and printed), and no pointer can reach it, so copies into it aren't checked for overlap; a loop done 16 bytes at a time does its last few bytes as one more round over the last 16, and one from a number to a limit a whole number of rounds on (`for i in 0..2000`, four ints at a time) has nothing left, so neither that round nor the loop itself is there; each loop starts at a multiple of 16 bytes, and one that fits in the 64 bytes the processor caches instructions by starts where all of it does (with NASM); a loop mostly cut short by `continue` is laid out from its step; a loop that runs once is its body (`for round in 0..ROUNDS` with `ROUNDS` 1); a variable a loop only sets to `e % m`, starting from 0 to m - 1, where `e` can't be negative, is known to stay there, so its remainders need no rounding toward 0; `a < b` of floats is `ucomisd` and a jump; a float number is read from the program's data; a string written in the code isn't counted when it's kept or let go (nothing holds it), nor is one in a variable or a global array that only ever holds such strings (a global array of strings written in the code is data the program starts with), and a global that holds one from the start, and only ever such strings, is never null, so its text is itself; a float printed with a C format has its text made by the runtime told what to do in one number; `x / 10 / 24` is one division, by 240, and `(i * 12288) / 64` is `i * 192` where the product can't overflow; `x < 16 && y < 16` as unsigned numbers (`x >= 0` among them) is `(x | y) < 16`, and `x == 0 && y == 0` is `(x | y) == 0`; a variable the body of a counting loop moves by a number once in a round (`n += 2`) is known to stay between where it starts and where the rounds take it, and one a loop keeps in a range (`h = (h * 31 + c) % m`) is known to stay there after the loop too, so an index made from it needs no sign extension and its remainder by a power of two is an `and`; what's known before a loop that the loop doesn't change is known in it, and after it (a length read before the loop isn't read again after); an int variable whose every value stays in one range is known to be in it everywhere (`gap` given 2000, then `max(gap * 10 div 13, 1)`, is 0 to 2000), and a loop's counter is below its limit's range too, so `a[i + gap]` with `i < n - gap` needs no sign extension; a loop whose body calls functions whose code goes in their place is done several elements at a time once that code is written out (`put(a, k, v)`: `a[k] = v` and `moves += 1`, the count, a global no pointer reaches, added up in the vector registers and written back after); a struct's fields read through `self` (a register that only holds the struct's address, or a copy of one) are the struct's own places, which a loop keeps in registers; `if`s that each return a number when an int is one of four or more numbers no more than 256 apart (`if (c == 'a' || c == 'h') return LEFT; ... return NONE;`) are a table's bytes, read after one unsigned comparison, as gcc makes them; a `printf` of text alone is `putchar` (one character) or `puts` (a line); the length of text written in the code, counted by `while (p[n] != 0) n++`, is a number; the less or the greater of two values read from memory, the very two compared (`a[i] < a[j] ? a[i] : a[j]`), is a `cmov`; an array written in order at a counter that then goes up by one, and read only below that counter (`order[chosen] = best; chosen++`), isn't cleared first, as nothing can see it cleared; a register a parameter or an argument arrives in is left to it where another value could take another; C's `sqrt` is one `sqrtsd`, the same correctly rounded root; a loop that calls C's math functions (`s += exp(x)`) does two rounds at once: each operation on floats is done for both by one instruction (`mulpd`), where the second round's doesn't wait for the first's, and sums are still added one after the other, so the result is the same to the last bit; a round that needs a function's slower way is left to the loop as it was, and so is the last of an odd number; a variable only ever given remainders by `m` of itself, from 0 (`h = (h * 31 + c) % 1000003`), is known to stay 0 to m - 1, so its remainders need no rounding toward 0; a loop that gives a variable a number if any element is something (`if (a[k] == e) taken = 1`) is done several elements at a time, the comparisons' masks put together; a loop whose rounds choose between two elements (`if child + 1 < end && a[child] < a[child + 1] { child += 1 }`, heap sort's child choice) has two versions, picked as it starts: where the bound (`end`) is above 256, the choice goes either way as by chance, and is made without a jump (`setl`, added); where it's not, it may be the same over and over (intro sort's small heaps, sorted from the same numbers), and a jump the processor learns is faster; with `--cpu avx2` or `avx512`, a pass of bubble sort's (`for i in 0..end: if a[i] > a[i + 1]: swap(a, i, i + 1); moves += 1; swapped = true`, over ints a pointer points to) is made with the vector registers' maxima and minima (`vpmaxsd`, `vpminsd`) and no jumps the processor would guess wrong: the greater of each two neighbours goes on to the next round in a register, the lesser is written where the first was, and the swaps are counted (`vpcmpgtd`), each variable a swap adds to or sets given that after the rounds (either way round, `<` sorting the other way, and the swap written out or the code of a call put in its place, as long as all it does is swap the two, add numbers to variables and set variables to numbers); a function's code put in place of a call reads a parameter given a variable, or a variable and a number, as that (`swap(a, i, i + 1)` reads `a[i + 1]`, an address the caller may have read already); a block that jumps to a small block laid out elsewhere takes a copy of it, and goes on as it would; two small loops, one in the other, that skip a round when another variable plus a counter is out of a range (a grid's 3 x 3 neighbours: `if (nx < 0 || nx >= SIZE || ny < 0 || ny >= SIZE) continue`) have a second version without that test, for where the other variables keep every round in range (`x` and `y` 1 to SIZE - 2, each one unsigned comparison), which reads `x + dx` for `nx` there, and knows the index is in range; a loop that halves an even number and steps an odd one by `a * n + b` (both odd numbers, which leaves it even), counting its rounds, until it's an odd number (Collatz's `while (n != 1) { if (n % 2 == 0) n = n div 2; else n = 3 * n + 1; steps++; }`) does each run of halvings at once, the number's 0 bits at its end counted (`tzcnt`) and shifted out and the counter given as many, so no branch the processor can't foresee is taken for each halving; a loop `while (j > 0 && ...) { ...; j--; }` tests `j != 0` after a round, where `j` can't be negative, which the flags of the `dec` say (no `test`), and `j > 0` on the way in, the rest of the test shared; a pointer in a struct of the function's own (`spare.at`) is read once for a loop that leaves the struct alone, checked not to be null before the rounds, and the loop done several elements at a time, when no pointer can reach the struct: one whose address only goes to functions that read and write through it without keeping it (its constructor and destructor; worked out for every function, those it hands a pointer on to included); a check of what's the same in every round goes before the loop even after stores in the round (a check that fails stops the program, and nothing sees what was stored), and is looked for again once places in memory are seen to be values in registers; a loop of doubles that adds, takes away and multiplies elements of arrays and values the same all through, and stores what it works out (a rotation of two columns of a matrix, `u[i * N + p] = c * up - s * uq`), is done two elements at a time in vector registers, from elements side by side or a row apart (`movsd` and `movhpd`), each element worked out as the loop works it out, so the doubles are the same, if the rounds' indexes are all in range (checked before the rounds, unless what's known of the counter and the rest of the index says so: `k * 60 + p` with `k` and `p` 0 to 59) and nothing written is within an element of another array's lanes; a loop that works out a sum in an inner loop for each of its rounds and stores it (`c[i][j] = sum of a[i][k] * b[k][j]`) does four rounds at once, a sum for each kept apart and added in its own order, so it's the same (four sums at a time, where one can only wait for the one before it), the rounds' elements read at one index, a number of bytes apart (`[rbx+rdx*4+12]`), when nothing it stores is anywhere it reads, checked once before; a struct a function builds and returns is built where its result goes; a value stored and read right back is the value; a store nothing reads goes (one written again before anything reads memory, or before a call, to a place in the frame no pointer can reach; one to a place in the frame nothing reads, by name or through its address: the struct a constructor made, copied to its variable); a store of 0 to bytes known to be 0 goes (a struct cleared, then given 0s field by field), and so does a loop that only stores 0s there; a sum with a multiplication by 2, 4 or 8 is one `lea` (`lea eax, [rdx+rcx*4]`); an int passed to a C function that takes a 32-bit int (`putchar`, `abs`, `memset`'s value) isn't made 64 bits first; an int that can't be negative (a byte read without its sign, a remainder of one by a number above 0, a comparison's 0 or 1, an index checked) is made 64 bits by writing its lower half (`mov eax, ecx`, or nothing where it's there already), not `movsxd`; two numbers stored side by side are one store; an address worked out only for the instruction after it is part of that instruction (`mov dword [rsp+60], 7`, not `lea rcx, [rax+4]` / `mov dword [rcx], 7`), and the address of a place in the frame that registers ran short for is the place itself in each instruction that uses it that way (`mov [rsp+296], rbx`); and a call the function returns right after is a jump to the function called (a tail call; not in `main`, nor where a pointer may point into the frame). A loop that goes through a list and can't change it reads once, before it, where the list's values are and how many it has; and where it counts up to a limit, one test before it tells whether every index it makes is in range: if so, it runs without a check of each (so in the vector registers where an array's would), else with them, and stops just where the program as written does. A loop that only adds up (or counts, or finds the greatest) in the vector registers keeps up to four sums, each adding a register's worth without waiting for the others, put together after it; 64-bit whole numbers are added so too (`paddq`). A list of structs whose loops read only a few of the fields (`for o in orders { total += o.price * o.quantity; }`, inside another loop) is kept as two lists, those fields in one and the rest in the other, so the processor reads only what the loops use: where the struct is a plain one of numbers, every use of the program's lists of it (in globals, in variables, passed to functions), or at least of one function's own, is a field, a struct appended or the length, and the fields read take at most half of the struct; the program is written, and does, the same. A loop through a list by steps (`while j <= n { prime[j] = false; j += i; }`) does four rounds to a test. `if a[i] > least { total += i }`, whose test reads data the processor can't foresee, adds `i` or 0, chosen by a `cmov`; so does `if o.status == wanted { total += o.price * o.quantity }`, the product worked out in every round. A place in a list that moves by a struct's size each round is one pointer moved. On 32-bit targets both do what `-O1` does there, and work out what it can while compiling: `24 * 12` is `288`, a variable that always holds the same number is that number, an `if` on a number is just the branch it takes, an index that's a number in range isn't checked; a struct a function returns is written straight into the variable it's for; an index held in a register addresses its element directly (`[rsi+rbx*4]`); a function that calls nothing keeps its variables in the registers its arguments arrive in and has no frame; and each other function's most used variables live in registers, saved with `push` and `pop` (rbx, rsi, rdi and r12 to r15 on 64-bit Windows, rbx and r12 to r15 on Linux and macOS, esi and edi on 32-bit targets) |
| `-Os` | as `-O3`, but the shorter code where `-O3` chooses the faster: a division by a number that isn't a power of two is an `idiv` (3 instructions where the multiplication takes 8 to 12), and so is one by a power of two of what may be negative (`cdq` and `idiv` take 3 bytes where rounding toward 0 with shifts takes 13 to 24); clearing or copying more than 32 bytes is `rep stos` or `rep movs`, and so is a loop that gives a run of elements one value whose bytes are all the same (`for i in 0..4096 { heads[i] = -1; }`); `c ? a : b` choosing between two values that can't fail is a `cmov`; a print with floats puts its values in a block for the runtime's printf, which makes the floats' texts (where that's shorter than making each text first, and the program's prints save more by it than it takes); a number that's only stored as a byte is moved as a byte (`mov al, 46`: 2 bytes where `mov eax, 46` takes 5), -1 is `or r, -1` and a 0 or -1 stored (or passed on the stack) is `and [m], 0` or `or [m], -1`, and a number already in a register is used from there, and a small one given a register is `push 5` / `pop rbx` (3 bytes where `mov ebx, 5` takes 5); the same store at the end of every way into a block (`line[col] = ' '` in one branch, `'#'` in the other) is made once, there, from a register each way sets, and so are the same instructions at the end of every way into a block (`c = getchar()` before a loop and at the end of its body); no loop is written out once for each round, or done several elements at a time but where that leaves nothing of the loop itself (its rounds, known and many, a whole number of the vector registers'), a value kept in the frame is kept in a register through a loop only where the loop reads it more than once and doesn't change it, there's no strength reduction, blocks that do the same and go on to the same place are one, and a function is put where it's called only if that's shorter: called from a single place, small enough that a copy at each call takes no more than the function and its calls, or small, calling nothing, and called by a function that then calls nothing (which then saves no registers for the calls) |

A loop that adds up squares, and its code on 64-bit Windows (at every level but `-Os`, which puts
the test after the round and jumps to it first, for a shorter one):
```text
fn sum(n: int) -> int {          sf_sum:
    let total = 0;                   xor eax, eax        ; total
    for i in 0..n {                  xor edx, edx        ; i
        total += i * i;              cmp edx, ecx
    }                                jge label_14
    return total;                label_15:
}                                    mov r8d, edx
                                     imul r8d, edx
                                     add eax, r8d        ; total += i * i
                                     inc edx
                                     cmp edx, ecx
                                     jl label_15
                                 label_14:
                                     ret
```
And a function that calls itself, at `-O2` and `-O3`:
```text
fn fact(n: int) -> int {         sf_fact:
    if n <= 1 {                      push rbx            ; kept for the caller
        return 1;                    sub rsp, 32
    }                                mov ebx, ecx        ; n
    return n * fact(n - 1);          cmp ebx, 1
}                                    jg label_13
                                     mov eax, 1
                                     add rsp, 32
                                     pop rbx
                                     ret
                                 label_13:
                                     lea ecx, [rbx-1]    ; n - 1, straight into the argument
                                     call sf_fact
                                     imul eax, ebx
                                     add rsp, 32
                                     pop rbx
                                     ret
```
```console
> surf prog.sf --emit asm -O0  # the quickest to build, to compare
> surf prog.sf -O3             # the fastest code (on 64-bit targets the default's)
> surf prog.sf -Os             # the smallest
> surf prog.sf --no-checks     # as C: indexes, divisors and null pointers aren't checked
```
`--cpu` says which of x86's vector instructions a program may use, as gcc's `-march` does:
`sse2`, the default, which every 64-bit processor has (16 bytes at a time); `avx2`, which Intel's
have had since 2013 and AMD's since 2015 (32); `avx512` (64); or `native`, what the machine that
compiles has. A program built for more than SSE2 checks the processor as it starts, and stops
with `error: this program needs a CPU with AVX2 (it was built with --cpu avx2)` if it hasn't
them. Every `--cpu` gives the same results, as every level does.
A program checks every index of an array against its length, every divisor against zero and
every pointer it uses against null while it runs, and stops with a message when one is wrong.
On 64-bit Windows and Linux, a check that fails is a trap: a `ud2` (2 bytes)
after the function's code, or right after the check at `-Os`, instead of code that hands the
runtime what to report; the program sets up what catches it as it starts (Windows' vectored
exception handler, Linux's `SIGILL`), and a table in its data says what each trap reports, so the
message is the same, and the code is 5% to 17% smaller (Words at `-Os`: 2,931 bytes, 2,428 with
traps). `--no-checks` leaves those checks out, as C does: the code is smaller and faster still,
and a mistake goes unnoticed.

Snake's executables at each level (bytes):

| Target | Backend | `-O0` | `-O2` | `-O2 --no-checks` | `-O3` | `-O3 --no-checks` | `-Os` | `-Os --no-checks` |
|---|---|---|---|---|---|---|---|---|
| `windows-x64` | `masm` | 7,680 | 7,680 | 5,120 | 7,680 | 5,120 | 5,632 | 4,096 |
| `windows-x64` | `nasm` | 8,192 | 8,192 | 5,632 | 8,192 | 5,632 | 5,632 | 4,096 |
| `windows-x64` | `fasm` | 7,680 | 7,168 | 5,632 | 7,168 | 5,632 | 5,632 | 4,608 |
| `windows-x86` | `masm` | 15,872 | 8,192 | 6,656 | 8,192 | 6,656 | 8,192 | 6,656 |
| `windows-x86` | `nasm` | 15,872 | 8,192 | 6,656 | 8,192 | 6,656 | 8,192 | 6,656 |
| `windows-x86` | `fasm` | 15,872 | 8,192 | 6,656 | 8,192 | 6,656 | 8,192 | 6,656 |

[`plain.sf`](examples/snake/plain.sf), the same game written as `snake.c` is, compares the two
compilers on one program (64-bit Windows): its executable is 6,656 bytes at `-Os` (3,072 with
`--no-checks`), where gcc's of `snake.c` is 11,776 (Cygwin, which needs its DLL) or 19,968
(MinGW), most of it C's start-up code. The code alone, for it and four more programs, is compared
in [Programs written twice](#programs-written-twice-surf-and-gcc-compared).
