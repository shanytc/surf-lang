# Structs, enums and classes

Types of your own, what they can do, and patterns that take them apart.

On this page: [Structs](#structs), [Methods](#methods), [Traits and interfaces](#traits-and-interfaces), [Operators](#operators), [Enums](#enums), [match and switch](#match-and-switch), [Nothing: null and optionals](#nothing-null-and-optionals), [Classes](#classes), [Inheritance](#inheritance), [Making and freeing objects](#making-and-freeing-objects).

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

## Methods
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

## Traits and interfaces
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

## Operators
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

## match and switch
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

## Nothing: null and optionals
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

## Inheritance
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

## Making and freeing objects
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
