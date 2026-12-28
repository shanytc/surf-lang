# Collections and algorithms

Lists, maps, sets, queues and tuples, and what's done with them.

On this page: [Lists](#lists), [Maps](#maps), [Sets](#sets), [Queues, stacks and heaps](#queues-stacks-and-heaps), [Tuples](#tuples), [C++'s algorithms](#cs-algorithms), [Sorting in your language's style](#sorting-in-your-languages-style), [Random numbers](#random-numbers), [Counting and turning bits](#counting-and-turning-bits).

## Lists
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

Lists are written in Surf itself ([`lists.sf`](../../src/frontend/lists.sf), a generic struct), and a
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

## Maps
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
  look first): see [Maps](../../examples/maps) in the [benchmarks](../benchmarks.md).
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

## Sets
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
  The work is a hash table, as a map's: see [Sets](../../examples/sets) in the [benchmarks](../benchmarks.md).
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

## Queues, stacks and heaps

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
- The work is compared with C's written by hand in [Queues](../../examples/queues), in the [benchmarks](../benchmarks.md).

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

## Tuples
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
  call): see [Keys](../../examples/keys) in the [benchmarks](../benchmarks.md).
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

## C++'s algorithms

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

## Sorting in your language's style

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

## Random numbers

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

## Counting and turning bits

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
