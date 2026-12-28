# Functions

Lambdas, closures and generics.

On this page: [Functions as values, and lambdas](#functions-as-values-and-lambdas), [Generics](#generics).

## Functions as values, and lambdas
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

## Generics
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
