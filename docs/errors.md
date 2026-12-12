# Error messages

When a program has mistakes, `surf` reports them the way Rust's compiler does: what's
wrong, where, the line with the spot underlined, and how to fix it. Nothing is written and the exit
code is `1`.

```console
> surf sum.sf
error: cannot find variable `totl` in this scope
 --> sum.sf:8:24
  |
8 |     print("sum: {}\n", totl);
  |                        ^^^^ not found in this scope
  |
  = help: a variable with a similar name exists: `total`

error: could not compile `sum.sf` due to 1 previous error
```

## Reading an error

| Part | Meaning |
|---|---|
| `error: ...` | what's wrong |
| `--> sum.sf:8:24` | where: file, line, column |
| `^^^^` | the spot the error is about, with a short label |
| `----` | related places, e.g. where a function is defined, or the `{` that isn't closed |
| `= help: ...` | how to fix it |
| `= note: ...` | a fact that explains the error |

## Every mistake at once

After an error the compiler skips to the next statement and keeps checking, so one run reports
everything it can find:

```console
> surf count.sf
error: `add` takes 2 arguments but 1 was given
 --> count.sf:9:18
  |
1 | fn add(a, b) -> int {
  |    --- `add` is defined here
...
9 |         total += add(i);
  |                  ^^^^^^ expected 2 arguments

error: `print` has 2 `{}` placeholders but 1 value
  --> count.sf:12:11
   |
12 |     print("{} {}\n", total);
   |           ^^^^^^^^^ 2 placeholders
   |
   = help: give a value for each `{}`

error: expected `{` after the `if` condition, found `=`
  --> count.sf:13:14
   |
13 |     if total = 5 {
   |              ^ expected `{`
   |
   = help: to compare two values, use `==`

error: cannot find variable `totl` in this scope
  --> count.sf:16:11
   |
16 |     print(totl);
   |           ^^^^ not found in this scope
   |
   = help: a variable with a similar name exists: `total`

error: could not compile `count.sf` due to 4 previous errors
```

## What is checked

| Area | Mistakes reported |
|---|---|
| Structure | code outside a function; `fn` without a name or `(`; a missing `{` after `if`, `while` or `else` (with "use `==`" when it's `if x = 5`); `else` without `if`; an unclosed `{`, `(` or `[` |
| Semicolons | a missing `;` after `let` or `return` (other statements may leave it out) |
| Names | variables that aren't declared, with the closest name when it looks like a typo; a variable used before its `let`, in its own initial value, or after the block (or `for` loop) it belongs to; a variable declared twice in one block; a function defined twice; two parameters with one name; keywords used as names |
| Loops | `break`/`continue` outside a loop; a label no loop has, or a label on something that isn't a loop; assigning to a `for ... in` variable; `for x in` something that isn't a range; `range()` with no values or more than 3, or a step of 0; `.step_by(0)`; range methods other than `.rev()` and `.step_by()`; `do { }` without `while` |
| Calls | calling a Surf function with the wrong number of arguments, and C's math functions (`sqrt`, `pow`, ...), Python's `abs`, `min`, `max`, `round` and `math.*`, or Rust's methods (`x.powf(y)`) with the wrong number of values (other C library functions such as `malloc` aren't checked); `math.*` names Python's math doesn't have; using the result of a function that returns nothing; names starting with `__sf_`, which the runtime uses |
| Read-only | assigning to a read-only variable or parameter (`const`, `imut`, `enum`, `as const`, `: const`), including `x++` and `x += 1`; taking its address; a read-only variable without a value; `mut` together with read-only; C's `const int *p`, whose `const` would apply to what `p` points to (not supported yet); a keyword written twice (`let let x`) |
| Types | a value that doesn't fit the type written for where it goes: a variable (`int x`, `let x: int`, `x: int`), an `auto` variable (the type of its initial value), a parameter, a `return`, or `*p` for a typed `p`, with hints such as "remove the `&`" or "write `*p`"; `*` or `[i]` on something that isn't a pointer (or is a `*void`); adding two pointers, subtracting a pointer from a number or pointers to different types, and `*`, `/`, `%`, `<<`, `>>`, `&`, `|`, `^` on pointers; unknown type names (with the closest one); `auto` without an initial value or behind a `*`; `void` variables; `auto` or `void` parameters; a type written twice (`int x: int`); `sizeof(_)` |
| Characters and bytes | a number where a `char` is needed (with "write `65 as char`"), `"x"` for a `char` or `'x'` for a `string`; a constant that doesn't fit a `u8` or `i8` (`let b: u8 = 300`); a character beyond ASCII in a byte; adding two characters, subtracting one from a number, and `*`, `/`, `%`, `<<`, `>>`, `&`, `|`, `^` on characters; moving a pointer by a character; conversions between pointers and characters or bytes, and between pointers and floats; `chr`, `ord` or a type name used as a function name; `ord(a, b)` |
| Strings | changing a string's character (`s[0] = 'H'`: a string never changes); operators other than `+`, `*` and comparisons on one; a number joined or compared without `str(n)` or `int(s)` (the help shows which); a string where a number is needed and the other way round, and C's text (a `*u8`) where a string is (with `str(p)`); `*s`; a string turned into a `char` or a byte; a method strings don't have (with the closest name; `split`, `lines` and `join` wait for lists), the wrong number or kind of values for one, and fields other than `length` and `bytes`; in a string with values in it (`f"..."`, `` `...` ``, `format!`, `.format()`): an empty `{}`, a `{` never closed, an unknown format, more or fewer values than placeholders, and a struct or an array; a call in the middle of a chain of string comparisons. While running: `s[i]` out of range and `int(s)`/`float(s)` of text that spells no number stop the program with where they're written and exit code 1 |
| Enums | a value an enum doesn't have (with the closest name, or the list); a name that two enums have used alone (`Red`: say `Color::Red`); arithmetic on a value, a value where a number is needed and a number where a value is (with `c as int` and `Color(n)`); values of two enums compared; `Color(7)` when no value has that number (a number worked out as the program runs stops it, saying where); a value as a condition; the wrong data for a value that carries some (how many, which fields, their types); a string that isn't one of an enum of strings'; fields other than `name`, `value` and `ordinal`; a value's number that isn't written in the code; a value named twice; an enum named like another type |
| `match` and `switch` | a `match` that doesn't take every value (the enum's values left out are listed; for numbers and strings, a case for anything is asked for); a pattern for another enum's value, for data a value doesn't carry, or leaving part of it out (without `..`); an array's pattern with the wrong number of values; a name in one of several patterns (`1 \| x`); a case without its `=>` (or `->`, `:`); something in a `switch` that isn't a case; `continue` in a `switch` that's in no loop; a block used as a value that ends without one; a `match` whose cases are blocks in a loop's header. A case with a mistake is reported and the ones after it are still checked |
| Nothing and optionals | an optional where what it holds is needed (as a number, in arithmetic, as an argument: the help lists `??`, `if let` and `!`); nothing where a value that's never nothing goes (with how to make it an optional), and something that's never nothing compared with nothing; the wrong thing put in an optional; a `match` on an optional that leaves `Some` or `None` out; `?` in a function that can't give nothing back; `let ... else` whose `else` doesn't leave, or without one; `a if cond` without its `else`. While running: a null pointer used (`*p`, `p.x`, `p[i]`) and an optional that's nothing forced (`opt!`, `opt.unwrap()`, `opt.expect("why")`) stop the program with where they're written and exit code 1 |
| Nothing and optionals | an optional where what it holds is needed (as a number, in arithmetic, as an argument: the help lists `??`, `if let` and `!`); nothing where a value that's never nothing goes (with how to make it an optional), and something that's never nothing compared with nothing; the wrong thing put in an optional; a `match` on an optional that leaves `Some` or `None` out; `?` in a function that can't give nothing back; `let ... else` whose `else` doesn't leave, or without one; `a if cond` without its `else`. While running: a null pointer used (`*p`, `p.x`, `p[i]`) and an optional that's nothing forced (`opt!`, `opt.unwrap()`, `opt.expect("why")`) stop the program with where they're written and exit code 1 |
| Functions as values, lambdas | a value that isn't a function called (`n(1)`), and a value that isn't one piped into; a function called with the wrong number of values or the wrong kind; a function kept or passed where another kind is wanted (`fn(int) -> int` given a `fn(int, int) -> int`); a lambda whose value isn't what's wanted of it where it goes; a function printed, shown in a string, compared or used in arithmetic; a lambda that uses a variable from around it, or a function kept in a variable, given to a C function; a function variable given nothing (`null`) |
| Generics | more types than a generic takes (`Pair<int, float>`); a call of a generic function whose values don't say its types (`zero()`: write `zero<int>()`); values that say different types (`max(1, "two")`); a type the generic's body can't work with (the error is where the body goes wrong, with a note saying which copies of the generic there are) |
| Lists | a value of the wrong type added or given (`xs.push("four")` to a list of ints, a `List<string>` where a `List<int>` is wanted); an empty `[]` whose values' type nothing says; a method lists don't have; a list shown in a string; a function given to `filter` that doesn't give a `bool`; a list of structs sorted (structs have no `<`). While running: an index out of range stops the program, saying where |
| Whole numbers | a number written in the code that its place doesn't hold (`u32 x = -1`, `int x = 5000000000`, `i16 x = 40000`, with the type's range); a number too big for 128 bits, or for its suffix (`300u8`); a signed number and a `u128` in arithmetic (no type holds both: the hint shows the two conversions), and `-` on a `u128`; a 64- or 128-bit number in one of C's `%` placeholders of `print`; a call in the middle of a chain of `u32`, 64- or 128-bit comparisons; `i256` and bigger (not supported yet) |
| Floats | a float where an int is needed: an int variable or parameter (`int half = n / 2`, with "write `n div 2`", since `/` divides exactly), an index (`a[n / 2]`), `div`, `~/`, `<<`, `>>`, `&`, `|`, `^`; moving a pointer or a character by a float |
| `print` | a format string whose `{}` (or `%d`/`%.2f`/`%s`/`%c`/...) placeholders don't match the values; `print()` with nothing to print |
| `return` | a value returned from a function without `-> type`; `return;` in a function with one |
| Operators | `&`, `|` or `^` next to a comparison without parentheses (C and Rust/Python group them differently; the hint shows both); `?` without `:`; Python's `not` inside arithmetic; Python's `a if cond else b` (use `cond ? a : b`) |
| Pipes | a pipe into something that doesn't take the value (a variable, a number: write `_` where it goes); `_` where nothing is piped (what a pipe goes into ends at a comparison); `print` in a pipe whose result is used, or with more piped after it; a pipe into a struct's name without `_` (`x |> Point(2)`); a piped value that's cleaned up going to two `_`s; a piped value that calls a function printed twice by one `print`; `x.name()` when no method or function `name` takes `x` |
| Structs and traits | two fields of one name, `void` fields, a struct holding itself (not through a pointer), a struct or trait named like a type, declared twice; fields in `impl`; a trait's method without `self`; `impl` of something that isn't a struct, `impl Trait for` or `implements` naming something that isn't a trait (with the closest one); a method in `impl Trait for S` that the trait doesn't have; a method defined twice; a struct that says it implements a trait but lacks one of its methods or fields, or has one of another type (each listed); a struct (or view) going where a trait is needed that doesn't fit it; unknown fields and methods (with the closest name, or "`len` is a method: call it"), a field of something that isn't a struct, a trait's field or method the trait doesn't list; a method called on the struct's name or a function of it called on a value; a method's arguments (count and types); a struct literal's unknown, repeated or extra fields and their types; braces alone (`{1, 2}`) where no struct type is given; a constructor's arguments; structs in arithmetic, `<`, `-`, `!`, conditions, casts, chained comparisons and `%d` or `{:8}` placeholders; `==` between different types; a field of a read-only struct assigned; a variable without a type holding a struct given something else; type aliases (not supported yet) |
| Classes | a `private` field or method used outside its class's methods, or a `protected` one outside those of its class and the classes made from it (each with where it's declared); a struct literal setting such a field; a `private` constructor called outside its class; a destructor taking values or returning one; `delete` of something that isn't a pointer; a class made from two classes or from itself, or declaring a field the class it's made from has; `super` in a class not made from another; `impl Class for ...` (a class says what it's made from where it's declared); a value with a destructor used after it's moved, moved in a loop, or moved out of a field, an array, `self`, a global or a `for` loop's variable; an array filled with copies of one (`[File("a"); 3]`); a function without a written result type with a `return` that has no value next to one that has |
| Big integers | a float where a big integer is wanted, or next to one in an operator (`n + 0.5`, `let n: bigint = 2.5`, an argument): it would lose its fraction, and the big number its exactness, so the help asks for `float(n)` or `bigint(x as i64)` |
| Threads | a variable a thread changes while something else uses it: a parallel loop's body changing a variable of the function around it, threads started in a loop changing one, or a thread changing one its starter uses after (globals, an array's values, a struct's fields, a lambda that takes a lock, atomics and OpenMP's reductions are left alone); a shared value (a list, a channel's `Sender`) used after a `move` lambda took it, or taken in a loop; a channel nothing is sent on, which doesn't say what it carries; a `select` with two `default`s |
| Files and the preprocessor | a file `#include`d or imported that isn't there (`import`, `from ... import`, `mod`, `use`, `import ... from`), or that includes itself; the same name declared in two files (both shown); `#define` without a name, or with parameters that aren't names; a function-like macro given the wrong number of values; `#undef` without a name; `#if`'s condition (C's operators on ints, `defined(NAME)`); `#elif`, `#else` or `#endif` without `#if`, `#else` twice, `#if` without `#endif`; `#error "message"`; Rust's `macro_rules!` without `=>` or braces, no rule matching a use, a variable that matched many times used outside `$( ... )*`, a macro using itself forever; `$` outside `macro_rules!` |
| Globals and arrays | a global declared twice, or assigned while read-only (`const`, `static` without `mut`); `static` inside a function; Python's `count = 0` outside functions (with how to declare a global); an array of no values (`[]`, `int a[0]`), a size that isn't a constant, `int a[]` without values to count; more values than an array holds, or a different number than its type says; values of different types in one array; a constant index out of range (`a[3]` on an array of 3; while running, any index out of range stops the program with its location and exit code 1); arithmetic other than `a + n`, and `<`, on arrays; fields of an array other than `length`, or assigning it; `len` of something that isn't an array; `for x in` something that isn't an array or a range (with "go through the indexes" for a pointer); two loop variables without `enumerate`, or `enumerate` with one |
| Aliases and new types | an alias defined through itself, of `_` or `auto`, or declared twice; a new type made from a struct, a trait or `void`; a new type mixed with its base type or another new type (with "write `Celsius(x)`" or "write `float(c)`"), given where its base type is needed or the other way round, shown by a `%` placeholder, passed to a C function, made from more than one value or from a value that doesn't turn into it, used as a condition, or with an operator its base type doesn't have (`&` on a float); fields of a new type |
| Assignments | assigning to something that isn't a variable, `*pointer`, `a[i]` or a field; `&` of a value; an expression whose value isn't used (`x + 1;`); `++`/`--` inside an expression; `*p++`, which C reads as moving `p` (write `(*p)++` or `p++`) |
| Numbers | ints too big for 32 bits; `0x1F`, `1.2.3`, `12px` |
| Text | characters Surf doesn't use (`@`, `$`, ...); a string without its closing `"`; a comment block (`/*` or `"""`) that's never closed; character literals that are empty (`''`), hold more than one character (`'ab'`) or aren't closed; unknown escapes (`'\q'`), `\x` above `7F` and `\u{...}` that isn't a character; `b'é'` (a byte literal holds ASCII) |
| Constants | `let x = 10 div 0;`, `let y = 1.0 / 0.0;` (division by zero while the program runs stops it with `error: division by zero at prog.sf:12:9` and exit code 1) |
| Not supported yet | Python's `round(x, digits)`; types from other languages Surf doesn't have (`i256`, `f16`, `wchar_t`, ...), each with what to use instead |
| Programs | no `fn main` when building a program (`--emit asm` and `--emit obj` don't need one) |

A missing `}` is reported at the `{` that's left open. If a `}` earlier in the function is
indented differently from its `{`, that block is pointed out as the likely culprit:

```text
error: unclosed `{` in `main`
 --> loop.sf:1:11
  |
1 | fn main() {
  |           ^ this `{` is never closed
...
3 |     while (i < 3) {
  |                   - this `{` might be the one missing its `}`...
...
6 | }
  | - ...since this `}` is indented differently
  |
  = help: add a `}` where the block should end
```

## Every message is tested

`tests/errors/` has a program for each kind of mistake next to the exact output it must produce
(`<name>.sf` and `<name>.stderr`); see [Testing](testing.md#error-messages). The examples on this
page come from there.
