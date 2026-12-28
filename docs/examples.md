# Example programs

Larger programs in Surf, to run and to read.

On this page: [Snake: a game in Surf](#snake-a-game-in-surf), [Algorithms: searching, lists, graphs and trees](#algorithms-searching-lists-graphs-and-trees), [Sorts: twelve ways to sort](#sorts-twelve-ways-to-sort).

## Snake: a game in Surf
[`examples/snake`](../examples/snake) is a game of Snake in Surf, in six files that use each other in
each language's way and are written in each one's style: classes in C++'s, TypeScript's and
Python's, an item made from another, a terminal put back when the game ends (Rust's `Drop`),
macros, and the keyboard and clock read with each system's own functions (`#ifdef _WIN32`).
Steer with the arrow keys or WASD; `q` quits.
```console
> surf examples/snake/main.sf -r          # play
> surf -D DEMO examples/snake/main.sf -r  # watch it play itself
```
```text
+------------------------+
|    $            *      |
|  oooooooooooooooooo    |
|  ooooooo          o    |
|    ooo@o          ooooo|
|    ooooo              o|
|                       o|
+------------------------+
Score 70  Length 50  Turn 574
```
[`snake.c`](../examples/snake/snake.c) is the same game in C; the tests check that the demo plays
exactly the same in both, on every target, assembler and linker, optimized or not.
[`plain.sf`](../examples/snake/plain.sf) is the game once more, written as `snake.c` is (one file of
structs, functions and pointers), so that what Surf and a C compiler make of the same program can
be compared; its demo is checked against `snake.c`'s too.

## Algorithms: searching, lists, graphs and trees
[`examples/algorithms`](../examples/algorithms) has the classics, each a program of its own that
prints what it found and checks itself (a tree says whether its rules hold). They use what the
language has for the job: generics for containers of any type, lambdas to visit each value,
optionals for "not found", enums and `match`, strings.
```console
> surf examples/algorithms/graphs.sf -r
```

| Program | What it does | What it uses |
|---|---|---|
| [Searching](../examples/algorithms/search.sf) | linear, binary, jump and interpolation search among 1,000 sorted numbers, with how many values each looks at; binary search and "where would it go" on words and floats | generic functions (`binary<T>`), `int?` for "not there", `match` |
| [Linked list](../examples/algorithms/linked_list.sf) | a list of any type: add at either end, find, remove, reverse, visit each value | `struct Node<T>`, `impl<T> List<T>`, `new` and `delete`, `while let`, lambdas that change the variables around them |
| [Graphs](../examples/algorithms/graphs.sf) | breadth-first and depth-first search, how many parts a map is in, the shortest way by distance (Dijkstra), an order that respects "this before that" (topological sort), and finding a circle | methods, lambdas as visitors, recursion, arrays of structs |
| [A*](../examples/algorithms/astar.sf) | the shortest way through a map with walls, drawn on the map, and how many squares it tried with and without its guess | an enum for squares, `match` on characters, a binary heap, `let ... else` |
| [Red-black tree](../examples/algorithms/red_black.sf) | a balanced search tree from any key to any value: 1,000 keys put in in order stay 17 deep; a count of words | `Tree<K, V>` with two types, rotations through pointers, `V?` |
| [B-tree](../examples/algorithms/btree.sf) | a search tree with several keys in a node, as databases keep their indexes: 2,000 keys, six nodes read to find one | arrays inside structs, `new`, ranges counted backwards |

Each one's output is in a `.out` file beside it, and the tests run them all on every target,
backend and level against it.

## Sorts: twelve ways to sort
[`examples/sorts`](../examples/sorts) sorts the same numbers twelve ways. Each sort is in a file of
its own, written in a style of its own, and `sorts.sf` uses the files each language's way. Run as
it is, it shows each sort at work on a row of bars, every move as it's made; its demo sorts 2,000
numbers each way and prints how many moves each took.
```console
> surf examples/sorts/sorts.sf -r          # watch
> surf -D DEMO examples/sorts/sorts.sf -r  # the demo
```
```text
quick          90 moves
                                             ###
                                          ######
                                       #########
                         #      #    # #########
                      #  # #   ##    # #########
                      # ## #   ####  # #########
                      ######  #####  # #########
                      ###### ####### ###########
                     ###########################
              #  #@  ###########################
              ####@ ############################
            #@####@#############################
         ####@####@#############################
      #######@####@#############################
   ##########@####@#############################
#############@####@#############################
```

| Sort | How it sorts | Its file is written in |
|---|---|---|
| [Bubble](../examples/sorts/bubble.sf) | neighbours the wrong way round change places, pass after pass | Python: `def`, indented blocks, `range`, `not` |
| [Insertion](../examples/sorts/insertion.sf) | each value goes back to its place among those before it | C |
| [Selection](../examples/sorts/selection.sf) | the smallest value left goes to the front of what's left | Rust: `fn`, `let mut`, ranges |
| [Quick](../examples/sorts/quick.sf) | the values are split around one of them, then each side is sorted the same way | Go: `var`, and `for` with a condition alone |
| [Merge](../examples/sorts/merge.sf) | each half is sorted, then the two are merged | C's pointers (`*out = *left;`) |
| [Heap](../examples/sorts/heap.sf) | the largest value of a heap goes to the end, and the heap is put right | Rust: a `struct` and its `impl` |
| [Counting](../examples/sorts/counting.sf) | how many there are of each value is counted, then that many are written | TypeScript: `export function`, `: void` |
| [Radix](../examples/sorts/radix.sf) | by the last hexadecimal digit, then by the one before it, and so on | C++: a class whose destructor gives its memory back |
| [Bucket](../examples/sorts/bucket.sf) | the values are dealt into buckets by size, then each bucket is sorted | Python: a class with `__init__` and `__del__` |
| [Shell](../examples/sorts/shell.sf) | insertion sort over values a gap apart, for smaller and smaller gaps | Java: a class with `private` members |
| [Comb](../examples/sorts/comb.sf) | bubble sort over values a gap apart, the gap shrinking to 1 | Rust, with a `macro_rules!` |
| [Intro](../examples/sorts/intro.sf) | quick sort that hands short parts to insertion sort and stubborn ones to heap sort | a mix of the three files' styles |

[`sorts.c`](../examples/sorts/sorts.c) is the same twelve in one file of C. The tests check that both
demos print the same, on every target, assembler, linker and level, and the [benchmarks](benchmarks.md#programs-written-twice-surf-and-gcc-compared) compare what gcc and Surf make of them, each sort by itself too.
