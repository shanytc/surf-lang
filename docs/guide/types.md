# Types and numbers

Whole numbers and floats of every size, strings, and exact numbers.

On this page: [Types](#types), [Floats](#floats), [Characters and bytes](#characters-and-bytes), [Strings](#strings), [Bools and whole numbers of every size](#bools-and-whole-numbers-of-every-size), [Big integers](#big-integers), [Decimals](#decimals), [Fractions](#fractions), [Complex numbers](#complex-numbers), [Type aliases and new types](#type-aliases-and-new-types).

## Types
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

## Floats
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

## Characters and bytes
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
they show in any console without `chcp 65001` ([more](../targets.md#text-on-a-windows-console)).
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

## Strings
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

## Bools and whole numbers of every size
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

## Big integers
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
  for each target as libraries such as GMP do theirs: see [Bignum](../../examples/bignum) in the tables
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

## Decimals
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
- The work is done as for big integers, 32 bits at a time: see [Decimals](../../examples/decimals) in the [benchmarks](../benchmarks.md).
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

## Fractions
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
  multiplied, as Python's are: see [Fractions](../../examples/fractions) in the [benchmarks](../benchmarks.md).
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

## Complex numbers
`complex` is Python's: `3 + 4j`, `2.5j`, `complex(1, -2)`, `complex(2)`. Its parts are `.real`
and `.imag`. It works with:
- `+ - * /`, with a number on either side;
- `==`, `abs(z)`, `sqrt(z)` (the root with a real part that isn't negative) and
  `z.conjugate()` (or `z.conj()`);
- C99's `creal`, `cimag`, `cabs`, `carg` and `csqrt`.

It prints as Python prints it, `(3+4j)` or `4j`. A product rounds its parts as `a*c - b*d` and
`a*d + b*c`, and a quotient is worked out by Smith's method, as C does, so results are the same
on every system. `complex` is written in Surf ([`complex.sf`](../../src/frontend/complex.sf)), using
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

## Type aliases and new types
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
