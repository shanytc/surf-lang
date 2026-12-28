# Arrays, vectors and pointers

Memory as C has it, SIMD vectors, and matrices.

On this page: [Arrays](#arrays), [Vectors](#vectors), [Pointers](#pointers), [sizeof](#sizeof), [Matrices](#matrices).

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
([`arrays.sf`](../../src/frontend/arrays.sf)), and those that make a list of its values give a new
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
vector registers (see [Optimizing](../optimizing.md#optimizing) and `--cpu`).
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

## sizeof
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

## Matrices
`Matrix<T>` is numpy's 2-D array, for any type of number: bools, whole numbers, floats and
`complex`. It's written in Surf ([`matrix.sf`](../../src/frontend/matrix.sf)) and added to a program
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

### numpy's way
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
