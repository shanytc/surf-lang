# Surf Programming Language
> [!Warning]
> Work in Progress

<p align="center">
  <img alt="Sulfur" src="https://github.com/user-attachments/assets/4e7cfd9d-b0b7-4d3e-b99e-743672514e03" />
</p>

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

# Backends
Sulfur compiles to 32-bit x86 assembly for **MASM**, **NASM** or **FASM**. All three share one code generator (`src/backend/x86.rs`) and differ only in syntax (`src/backend/dialect.rs`), so every feature and fix reaches all of them at once. Each produces a 32-bit COFF object that links the same way:

```bash
ml /nologo /c /coff prog.asm                  # MASM  (Backend::MASM32)
nasm -f win32 -o prog.obj prog.asm            # NASM  (Backend::NASM)
fasm prog.asm prog.obj                        # FASM  (Backend::FASM)
link /nologo prog.obj C:\masm32\lib\msvcrt.lib /SUBSYSTEM:CONSOLE /ENTRY:main /NODEFAULTLIB /OUT:prog.exe
```

The CLI compiles `src/main.sf`, then assembles, links and runs it; pick the backend with `--backend` (MASM is the default):

```bash
cargo run                          # MASM
cargo run -- --backend nasm        # also: -b nasm, --backend=nasm
cargo run -- -b fasm
```

From Rust: `sulfur_lang::compile(source, Backend::NASM)` returns the assembly and the libraries to link, and `sulfur_lang::toolchain` assembles and links it. Tool locations can be overridden with `SULFUR_ML`, `SULFUR_NASM` and `SULFUR_FASM`.

# Tests
The test suite checks Sulfur against C: the same program is written in both languages, the C version is compiled and run once, the Sulfur version once per backend, and every output must match C's. It needs the [MASM32 SDK](https://www.masm32.com/) in `C:\masm32` (its linker is used for all backends), [NASM](https://www.nasm.us/) (the winget install location or `C:\Program Files\NASM`; or set `SULFUR_NASM`), [FASM](https://flatassembler.net/) in `C:\fasm` (or set `SULFUR_FASM`), and a C compiler on `PATH` (`gcc` by default; set `SULFUR_CC` to use another, e.g. `clang`).

```bash
cargo test                                  # everything
cargo test --test cases                     # hand-written programs in tests/cases vs their C twins
cargo test --test fuzz                      # 60 random programs vs C
cargo test --test readme                    # every example above prints its documented output
SULFUR_FUZZ_COUNT=2000 cargo test --test fuzz   # a longer random run
SULFUR_FUZZ_SEED=17 cargo test --test fuzz      # reproduce one random program
```

To add a test, put `name.sf` and its C equivalent `name.c` in `tests/cases/`. A known bug is recorded by adding a `// xfail: <reason>` line to the `.sf` file: the test then expects the outputs to differ, and fails as soon as they match so the marker can be removed.