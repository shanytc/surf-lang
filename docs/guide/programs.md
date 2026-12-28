# Programs

How a program is written, split into files and given its arguments.

On this page: [Blocks: braces or indentation](#blocks-braces-or-indentation), [C as it's written](#c-as-its-written), [A program's arguments](#a-programs-arguments), [Programs of several files](#programs-of-several-files), [The preprocessor and macros](#the-preprocessor-and-macros).

## Blocks: braces or indentation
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

## C as it's written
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

## A program's arguments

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
