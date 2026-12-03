# Surf Programming Language
> [!Warning]
> Work in Progress

<p align="center">
  <img alt="Sulfur" src="https://github.com/user-attachments/assets/4e7cfd9d-b0b7-4d3e-b99e-743672514e03" />
</p>

# Using the compiler
`sulfur-lang` compiles a `.sf` file to a native program for **Windows, Linux or macOS** (64-bit x86 by default, 32-bit on request) with your choice of assembler backend (MASM, NASM or FASM) and linker:

```console
> cargo install --path .                  # put sulfur-lang on PATH
> sulfur-lang --setup                     # install the assemblers this system supports
> sulfur-lang hello.sf --run              # build a 64-bit program for this machine and run it
> sulfur-lang hello.sf -t windows-x86     # 32-bit Windows (also windows-x64, linux-x64, linux-x86, macos-x64)
> sulfur-lang hello.sf -b nasm -l lld     # NASM, linked with LLVM's lld-link
> sulfur-lang hello.sf -b fasm            # FASM writes the .exe itself, no linker
> sulfur-lang hello.sf --emit asm         # just the generated assembly
```

Full documentation is in [docs/](docs/README.md):

- [Getting started](docs/getting-started.md): install, first program
- [Command line](docs/cli.md): every option, output files, exit codes
- [Error messages](docs/errors.md): mistakes reported Rust-style, with the line, the spot and a hint
- [Targets](docs/targets.md): Windows, Linux and macOS, 32- and 64-bit
- [Backends and linkers](docs/backends-and-linkers.md): MASM/NASM/FASM, the `masm`/`msvc`/`lld`/`golink`/`direct`/`cc` linkers, defaults
- [Installing tools](docs/setup.md): what `--setup` downloads and how it's verified
- [Testing](docs/testing.md): the test suite that compares Sulfur against C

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
```c
fn main() {
    // This is a single-line comment
    print("Comment added above!\n");
}
```

```bash
Comment added above!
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

### Bit operators
`&`, `|`, `^`, `<<`, `>>` (keeps the sign) and `~`, with C's precedence, plus `&=`, `|=`, `^=`, `<<=`, `>>=`. C reads `flags & 4 != 0` as `flags & (4 != 0)` while Rust and Python read `(flags & 4) != 0`, so Sulfur asks for parentheses there.
```c
fn main() {
    let flags = 5;
    print("{} {} {}\n", flags & 4, flags | 2, flags ^ 1);
    print("{} {}\n", 1 << 4, -32 >> 2);
    print("{} {}\n", ~flags, !flags);
    if (flags & 4) != 0 {
        print("bit 2 is set\n");
    }
}
```

```bash
4 7 4
16 -8
-6 0
bit 2 is set
```

### Loops
Sulfur has the loops of C, Rust, Python and Go. Use whichever reads best, and mix them freely:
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

### Ranges
`a..b` stops before `b`, `a..=b` includes it; `.rev()` and `.step_by(n)` chain in any order. Python's `range()` and `reversed()` work too.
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

### Pointers (and arrays)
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
## Pointers
### 1. Basic “pointer out, dereference in 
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
fn make_array(n) -> int {     // returns a raw int (pointer value)
    let p;
    p = malloc(n * 4);        // n × i32
    return p;                 // implicit & not needed
}

fn main() {
    let nums;
    nums = make_array(3);     // pointer comes back in EAX
    nums[0] = 5;
    nums[1] = 8;
    nums[2] = 13;
    print("Value is: {}", nums[1]);     // → 8
}
```

```bash
Value is: 8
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
        ptr = ptr + 1;       // advance by 1 (scaled later by backend)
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

## Sizeof()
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
