# The basics

Printing, conditions, loops, ranges, recursion and variables.

On this page: [Hello World](#hello-world), [Comments](#comments), [Printing](#printing), [Fib sequence](#fib-sequence), [FizzBuzz](#fizzbuzz), [Conditions](#conditions), [What a block gives](#what-a-block-gives), [Bit operators](#bit-operators), [Powers](#powers), [Loops](#loops), [Ranges](#ranges), [break, continue, loop and do-while](#break-continue-loop-and-do-while), [defer](#defer), [Recursion](#recursion), [The order things happen in](#the-order-things-happen-in), [Pipes and chaining](#pipes-and-chaining), [Local variables](#local-variables), [Read-only variables, `mut` and `dim`](#read-only-variables-mut-and-dim), [Global variables](#global-variables).

## Hello World
```c
fn main() {
    print("Hello, World!\n");
}
```

```bash
Hello, World!
```

## Comments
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

## Printing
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

## Fib sequence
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

## FizzBuzz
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

## Conditions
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

## What a block gives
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

## Bit operators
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

## Powers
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

## Loops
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

## Ranges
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

## break, continue, loop and do-while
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

## defer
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

## Recursion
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

## The order things happen in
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

## Pipes and chaining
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

## Local variables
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

## Read-only variables, `mut` and `dim`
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

## Global variables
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
