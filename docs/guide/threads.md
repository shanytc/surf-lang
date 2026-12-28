# Threads

Threads, locks, channels and parallel loops.

On this page: [Threads](#threads), [Locks and atomics](#locks-and-atomics), [Channels](#channels), [Parallel loops](#parallel-loops), [Data races](#data-races).

## Threads
A thread runs a function (a lambda, usually) at the same time as the rest of the program:
Rust's `thread::spawn(f)` (or `std::thread::spawn(f)`) starts one, and `t.join()` waits for it
to end and gives what `f` gave: a number, a string, a struct, a list, anything. A function that
gives nothing gives 0 to `join`. Threads are the system's own (Windows' `CreateThread`, POSIX's
`pthread_create`), so they really run at once on a computer's cores.

- A lambda sees the variables around it as any lambda does, and the strings, lists and
  lambdas two threads hold are counted with atomic steps, so either can let go of them first.
  A program that starts no threads is made exactly as before: its counts aren't atomic.
- Each `print` comes out whole: what two threads print never mixes within one `print`
  (which of them prints first can change from run to run).
- An error in any thread (an index out of range, a null pointer) stops the whole program with
  the usual message, and the program ends when `main` does, with any threads still running.

Every language's way of starting one works, and they mix:

| Style | A thread running `work(5)` |
|---|---|
| Rust | `let t = thread::spawn(\|\| work(5)); t.join();` |
| Go | `go work(5)`, with `var wg sync.WaitGroup;` `wg.Add(1)`, `defer wg.Done()`, `wg.Wait()` |
| C++ | `std::thread t(work, 5); t.join();`, `std::thread(work, 5)`, `std::vector<std::thread>`, `t.detach()` |
| Python | `t = threading.Thread(target=work, args=(5,))`, `t.start()`, `t.join()` |
| C | `pthread_create(&t, NULL, work, &arg); pthread_join(t, &result);`, C11's `thrd_create`, `thrd_join` |

The values given to `go`, `std::thread` and `threading.Thread` are worked out when the thread
is made, as those languages do; a lambda sees what it captures as any lambda does. C's
`pthread_*` and `thrd_*` are Surf's own, so they work the same on Windows too.

Threads are written in Surf itself ([`threads.sf`](../../src/frontend/threads.sf)), added to a
program that starts one. Coming next: channels and parallel loops.

## Locks and atomics
Two threads that change the same thing take turns with a lock, or change it with an atomic:
one step that no other thread can come between.

| Style | A lock | An atomic count |
|---|---|---|
| C++ | `std::mutex m;`, `std::lock_guard<std::mutex> g(m);`, `std::unique_lock`, `m.lock()` | `std::atomic<int> n{0};`, `n++`, `n += 2`, `n.fetch_add(1)`, `n.load()`, `n.compare_exchange_strong(e, d)` |
| Rust | `Arc::new(Mutex::new(0))`, `*m.lock().unwrap() += 1` | `AtomicI64::new(0)`, `n.fetch_add(1, Ordering::SeqCst)`, `static N: AtomicUsize` |
| Go | `var mu sync.Mutex;`, `mu.Lock()`, `defer mu.Unlock()` | `var n atomic.Int64;`, `n.Add(1)`, `atomic.AddInt64(&x, 1)` |
| Python | `lock = threading.Lock()`, `with lock:` | |
| C | `pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;`, `pthread_mutex_lock(&m)`, C11's `mtx_lock` | `atomic_int n = 0;`, `atomic_fetch_add(&n, 1)`, `_Atomic(int)` |

- A lock is let go of where its guard goes: C++'s `lock_guard` and Rust's `MutexGuard` where
  their block ends (or the statement, for one that isn't kept), Python's `with` where its block
  does. A thread may take a lock it holds again, and lets go of it as many times.
- Rust's `Mutex<T>` keeps its value: `*guard` reads and changes it, and the value's own methods
  are called through the guard (`list.lock().unwrap().push(x)`), as Rust's `Deref` does. A
  struct with a `deref` method is read so with `*` anywhere.
- C's and C++'s atomics are ints: each use of one is a single atomic step, `n++` and `n += 2`
  too; every step is the strongest there is, whatever `Ordering` or `memory_order` says.
```c
let total = 0;
std::mutex m;

fn add(times: int) {
    for i in 0..times {
        std::lock_guard<std::mutex> held(m);    // let go of at the end of each round
        total += 1;
    }
}

fn main() {
    let hits = Arc::new(Mutex::new(0));
    std::atomic<int> count{0};
    let threads = [];
    for k in 0..4 {
        let hits = Arc::clone(&hits);
        threads.push(thread::spawn(move || {
            add(1000);
            for i in 0..1000 {
                *hits.lock().unwrap() += 2;
                count++;
            }
        }));
    }
    for t in threads {
        t.join();
    }
    print(total, " ", *hits.lock().unwrap(), " ", count);
}
```

```bash
4000 8000 4000
```
```c
fn steps(n: int) -> int {                   // Collatz: how many steps down to 1
    let count = 0;
    while n != 1 {
        n = n % 2 == 0 ? n div 2 : 3 * n + 1;
        count += 1;
    }
    return count;
}

fn main() {
    let threads = [];
    for k in 0..4 {                         // four threads at once, each with its own k
        threads.push(thread::spawn(|| steps(27 + k)));
    }
    for t in threads {
        print(t.join());                    // waits for each, in order
    }

    let name = "worker";
    let greeting = std::thread::spawn(|| name + " " + str(steps(97)));
    let talker = thread::spawn(|| { print("hello from a thread"); });
    talker.join();
    print(greeting.join());

    var wg sync.WaitGroup;                  // Go: a WaitGroup, `go` and `defer`
    let found = [0; 3];
    for k in 0..3 {
        wg.Add(1);
        go func() {
            defer wg.Done();
            found[k] = steps(27 + k * 10);
        }();
    }
    wg.Wait();
    std::thread last(steps, 7);             // C++
    last.join();
    print(found);
}
```

```bash
111
18
18
18
hello from a thread
worker 118
[111, 21, 104]
```

## Channels
A channel carries values from threads that send them to threads that receive them, in the order
they were sent:

| Style | Make one | Send | Receive |
|---|---|---|---|
| Go | `make(chan int)`, `make(chan int, 10)`, `chan int` as a type | `ch <- v` | `<-ch`, `v, ok := <-ch`, `for v := range ch`, `select` |
| Rust | `let (tx, rx) = mpsc::channel();`, `mpsc::sync_channel(10)` | `tx.send(v).unwrap()` | `rx.recv().unwrap()`, `for v in rx`, `while let Ok(v) = rx.recv()`, `rx.try_recv()`, `rx.iter().collect()` |
| Python | `q = queue.Queue()`, `queue.Queue(maxsize=10)` | `q.put(v)` | `q.get()`, with `q.task_done()` for each and `q.join()` to wait for all |

- `make(chan int)` has no room: a sender waits until a receiver has taken its value. One with
  room for some makes a sender wait only while it's full; Rust's `channel()` and Python's
  `Queue()` never do.
- Go's `close(ch)` closes a channel: receivers get what's left in it, then `ok` is false and
  `range` ends. Rust's closes when its last `Sender` goes: at `drop(tx)`, or when the thread
  whose `move` lambda took it ends. Sending on a closed channel stops the program.
- What Rust's and Python's channels carry needn't be written: it's what's sent on them
  (`mpsc::channel::<int>()` and `queue.Queue[int]()` say it).
- `select` waits until one of its cases can go on, unless it has a `default`. Each time it runs
  it starts from the next case, so that a channel that's always ready (a closed one) doesn't keep
  the others from their turn; a nil channel's case is never taken.
- A `move` lambda takes the lists, `Sender`s and other shared values it uses, as in Rust: using
  one after that is an error.
- Go's `x := value` declares `x`, as `let x = value` does.
```c
fn squares(out: chan<- int, n: int) {        // Go: a thread sends, then closes the channel
    for i in 1..=n {
        out <- i * i;
    }
    close(out);
}

fn main() {
    let ch = make(chan int);
    go squares(ch, 5);
    sum := 0;
    for v := range ch {                       // each value, until it's closed
        sum += v;
    }
    print(sum);

    let (tx, rx) = mpsc::channel();           // Rust: it carries what's sent on it
    for id in 1..=3 {
        let tx = tx.clone();
        thread::spawn(move || {               // the lambda takes this Sender
            tx.send(id * 10).unwrap();
        });
    }
    drop(tx);                                 // with every Sender gone, it's closed
    let total = 0;
    for v in rx {
        total += v;
    }
    print(total);

    let jobs = make(chan int, 2);             // room for two
    for i := 0; i < 3; i++ {
        select {
        case jobs <- i:
            print("queued ", i);
        default:
            print("full at ", i);
        }
    }

    let q = queue.Queue();                    // Python
    q.put("done");
    print(q.get(), " ", q.empty());
}
```

```bash
55
60
queued 0
queued 1
full at 2
done true
```

## Parallel loops
A loop whose rounds don't depend on each other can run on all of the machine's cores at once:

| Style | A parallel loop |
|---|---|
| Rust (rayon) | `xs.par_iter().map(f).collect()`, `.sum()`, `.filter(f).count()`, `.max()`, `.reduce(\|\| 0, f)`, `xs.par_iter_mut().for_each(\|x\| *x *= 2)`, `(0..n).into_par_iter().for_each(f)` |
| C, C++ (OpenMP) | `#pragma omp parallel for` before a `for` loop, with `reduction(+:sum)` (and `*`, `max`, `min`, `&`, `\|`, `^`, `&&`, `\|\|`); `#pragma omp critical` |
| C++17 | `std::for_each(std::execution::par, v.begin(), v.end(), f)`, `std::transform(...)`, `std::reduce(...)`, `std::transform_reduce(...)` |
| Python | `with ThreadPoolExecutor() as ex:` and `ex.map(f, xs)`, `ex.submit(f, x).result()`; `multiprocessing.Pool().map(f, xs)` |

- The rounds are split into pieces, at most 64 whatever the machine, which threads take in
  turn, as many threads as the machine has cores: more cores only make it faster.
- A sum (OpenMP's reduction, rayon's `sum`) adds each piece up, then the pieces in order, so it
  comes out the same on every machine, floats too; a float sum may differ in its last digits
  from the same sum done one by one.
- What comes out keeps its order: `map` gives each value's result where the value was.
- Each round has to stand on its own: two rounds changing the same variable (other than a
  reduction's) is a race, as it is in those languages.
```c
fn steps(n: int) -> int {                   // Collatz: how many steps down to 1
    let count = 0;
    while n != 1 {
        n = n % 2 == 0 ? n div 2 : 3 * n + 1;
        count += 1;
    }
    return count;
}

int main() {
    let numbers = vec![];
    for i in 1..=100000 {
        numbers.push(i);
    }
    // Rust's rayon: each number's steps, worked out on all the cores, in order
    let all: Vec<int> = numbers.par_iter().map(|&n| steps(n)).collect();
    print(all[26], " ", all.par_iter().max().unwrap());

    long total = 0;                         // OpenMP: a sum, each thread's pieces added up
    #pragma omp parallel for reduction(+:total)
    for (int i = 0; i < 100000; i++) total += all[i];
    print(total);

    std::vector<int> v = {1, 2, 3, 4};      // C++17
    std::for_each(std::execution::par, v.begin(), v.end(), [](int& x) { x *= x; });
    print(v);
    return 0;
}
```

```bash
111 350
10753840
[1, 4, 9, 16]
```

## Data races
A variable that a thread changes while something else uses it gives different results from run
to run. Surf finds what's surely one as it compiles: a lambda run on another thread (by any of
the ways above, or as a parallel loop's body) that gives a variable of the function around it a
new value, when the lambda runs on several threads at once (a parallel loop, threads started in
a loop) or the function uses the variable after starting it. What's left alone: globals, an
array's values and a struct's fields (threads may change different ones), a lambda that takes a
lock, atomics, OpenMP's reductions.
```rust
fn main() {
    let v = vec![1, 2, 3];
    let total = 0;
    v.par_iter().for_each(|x| {
        total += x;
    });
    print(total);
}
```

```text
error: `total` is changed by a parallel loop's pieces at the same time
 --> prog.sf:5:9
  |
3 |     let total = 0;
  |         ----- `total` is declared here
...
5 |         total += x;
  |         ^^^^^ changed here, on another thread
  |
  = help: for a sum, make it a reduction (OpenMP's `reduction(+:total)`, rayon's `.sum()`); else make it an atomic, or keep it behind a lock

error: could not compile `prog.sf` due to 1 previous error
```
