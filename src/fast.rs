//! What makes the compiler itself quick: a hash for its maps that takes a few steps instead of the standard
//! library's, made to withstand keys chosen by an attacker, and memory handed out from large blocks, as a
//! compiler asks for many small pieces and ends soon after.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hash::{BuildHasherDefault, Hasher};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::mem::MaybeUninit;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Fast>>;
pub type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<Fast>>;

/// Each eight bytes multiplied into what came before.
#[derive(Default, Clone, Copy)]
pub struct Fast(u64);

impl Fast {
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    /// What, given to a new one, comes to what `v` given to this one does.
    pub fn before(&self, v: u64) -> u64 {
        self.0.rotate_left(5) ^ v
    }
}

impl Hasher for Fast {
    fn write(&mut self, bytes: &[u8]) {
        let mut parts = bytes.chunks_exact(8);
        for part in &mut parts {
            self.add(u64::from_le_bytes(part.try_into().unwrap()));
        }
        let rest = parts.remainder();
        if !rest.is_empty() {
            let mut last = [0; 8];
            last[..rest.len()].copy_from_slice(rest);
            self.add(u64::from_le_bytes(last));
        }
    }
    fn write_u8(&mut self, v: u8) {
        self.add(v.into());
    }
    fn write_u32(&mut self, v: u32) {
        self.add(v.into());
    }
    fn write_u64(&mut self, v: u64) {
        self.add(v);
    }
    fn write_usize(&mut self, v: usize) {
        self.add(v as u64);
    }
    fn finish(&self) -> u64 {
        // (a map takes its place from the lowest bits and a mark from the highest)
        self.0 ^ (self.0 >> 32)
    }
}

/// Pieces up to `LARGEST` bytes, in sizes of 16 to 1,024 by 16 and then the powers of two, from blocks of a
/// thread's own; one given back goes to the front of its size's list. Larger ones are the system's, and kept
/// for any thread to use again: each page the system gives anew is one it stops the thread to clear. Not more than `KEPT`
/// of them at a time, though: a table that grows leaves one of each size it had.
pub struct Blocks;

const BLOCK: usize = 1 << 20;
/// How much was asked of the system so far.
static TAKEN: AtomicUsize = AtomicUsize::new(0);
const LARGEST: usize = 1 << 15;
const SIZES: usize = 64 + 5;

struct Own {
    free: [Cell<*mut u8>; SIZES],
    next: Cell<*mut u8>,
    left: Cell<usize>,
}

thread_local! {
    static OWN: Own = const { Own { free: [const { Cell::new(null_mut()) }; SIZES], next: Cell::new(null_mut()), left: Cell::new(0) } };
}

/// The number of a size's list, and the bytes of its pieces.
fn size_class(size: usize) -> (usize, usize) {
    if size <= 1024 {
        let n = size.max(1).div_ceil(16);
        (n - 1, n * 16)
    } else {
        let bytes = size.next_power_of_two();
        (64 + bytes.trailing_zeros() as usize - 11, bytes)
    }
}

/// The lists of the larger pieces given back: four sizes to each power of two.
static LARGE: [Mutex<usize>; LARGES] = [const { Mutex::new(0) }; LARGES];
const LARGES: usize = 4 * 16;
/// The most bytes on those lists, and how many there are.
const KEPT: usize = 128 << 20;
static ON_LISTS: AtomicUsize = AtomicUsize::new(0);

/// The number of a larger size's list, and the bytes of its pieces (none: too large to keep).
fn large_class(size: usize) -> Option<(usize, usize)> {
    let power = (size - 1).ilog2();
    let step = 1 << (power - 2);
    let steps = size.div_ceil(step);
    let class = (power - LARGEST.trailing_zeros()) as usize * 4 + steps - 5;
    (class < LARGES).then_some((class, steps * step))
}

unsafe fn alloc_large(size: usize) -> *mut u8 {
    let Some((class, bytes)) = large_class(size) else {
        return unsafe { System.alloc(Layout::from_size_align_unchecked(size, 16)) };
    };
    let mut first = LARGE[class].lock().unwrap();
    let at = *first as *mut u8;
    if at.is_null() {
        drop(first);
        TAKEN.fetch_add(bytes, Ordering::Relaxed);
        return unsafe { System.alloc(Layout::from_size_align_unchecked(bytes, 16)) };
    }
    *first = unsafe { *at.cast::<usize>() };
    ON_LISTS.fetch_sub(bytes, Ordering::Relaxed);
    at
}

unsafe fn dealloc_large(at: *mut u8, size: usize) {
    let Some((class, bytes)) = large_class(size) else {
        return unsafe { System.dealloc(at, Layout::from_size_align_unchecked(size, 16)) };
    };
    if ON_LISTS.fetch_add(bytes, Ordering::Relaxed) + bytes > KEPT {
        ON_LISTS.fetch_sub(bytes, Ordering::Relaxed);
        TAKEN.fetch_sub(bytes, Ordering::Relaxed);
        return unsafe { System.dealloc(at, Layout::from_size_align_unchecked(bytes, 16)) };
    }
    let mut first = LARGE[class].lock().unwrap();
    unsafe { *at.cast::<usize>() = *first };
    *first = at as usize;
}

// SAFETY: a piece is part of a block no other piece overlaps, at a multiple of 16 bytes, at least as large as
// asked, and is on its list only between `dealloc` and the next `alloc` of its size.
unsafe impl GlobalAlloc for Blocks {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > 16 {
            return unsafe { System.alloc(layout) };
        }
        if layout.size() > LARGEST {
            return unsafe { alloc_large(layout.size()) };
        }
        let (class, bytes) = size_class(layout.size());
        OWN.with(|own| {
            let first = own.free[class].get();
            if !first.is_null() {
                own.free[class].set(unsafe { *first.cast::<*mut u8>() });
                return first;
            }
            if own.left.get() < bytes {
                let block = unsafe { System.alloc(Layout::from_size_align_unchecked(BLOCK, 16)) };
                if block.is_null() {
                    return block;
                }
                TAKEN.fetch_add(BLOCK, Ordering::Relaxed);
                own.next.set(block);
                own.left.set(BLOCK);
            }
            let at = own.next.get();
            own.next.set(unsafe { at.add(bytes) });
            own.left.set(own.left.get() - bytes);
            at
        })
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        if layout.align() > 16 {
            return unsafe { System.dealloc(at, layout) };
        }
        if layout.size() > LARGEST {
            return unsafe { dealloc_large(at, layout.size()) };
        }
        let (class, _) = size_class(layout.size());
        OWN.with(|own| {
            unsafe { *at.cast::<*mut u8>() = own.free[class].get() };
            own.free[class].set(at);
        });
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        if layout.align() > 16 {
            return unsafe { System.realloc(at, layout, size) };
        }
        // (which list it's of; none: the system's)
        let list = |n: usize| if n <= LARGEST { Some(size_class(n).0) } else { large_class(n).map(|(class, _)| SIZES + class) };
        match (list(layout.size()), list(size)) {
            (Some(was), Some(is)) if was == is => return at,
            (None, None) => return unsafe { System.realloc(at, Layout::from_size_align_unchecked(layout.size(), 16), size) },
            _ => {}
        }
        let new = unsafe { self.alloc(Layout::from_size_align_unchecked(size, layout.align())) };
        if !new.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(at, new, layout.size().min(size));
                self.dealloc(at, layout);
            }
        }
        new
    }
}

/// Where the compiler's time goes: with `SURF_TIMES` set, each part of its work done is told with the
/// milliseconds since the last one, and the memory taken so far.
pub fn done(what: &str) {
    static LAST: OnceLock<Option<Mutex<std::time::Instant>>> = OnceLock::new();
    if let Some(last) = LAST.get_or_init(|| std::env::var_os("SURF_TIMES").map(|_| Mutex::new(std::time::Instant::now())))
        && !crate::practice::is_here()
    {
        let mut last = last.lock().unwrap();
        let now = std::time::Instant::now();
        eprintln!("{:9.2} ms {what} ({} MB)", (now - *last).as_secs_f64() * 1000.0, TAKEN.load(Ordering::Relaxed) >> 20);
        *last = now;
    }
}

thread_local! {
    /// How many threads what's done here may be given: any number (0), one on a thread of `abreast`, or its
    /// share of them for one of several things done at once (see `together`).
    static SHARE: Cell<usize> = const { Cell::new(0) };
}

/// The most threads used at once.
const MOST: usize = if cfg!(target_pointer_width = "32") { 8 } else { 32 };

/// The most there are in all, whatever is done at once: a 32-bit compiler has 2 GB for their stacks and all else.
const MOST_KEPT: usize = if cfg!(target_pointer_width = "32") { 32 } else { 512 };

/// How many threads are worth starting for `items` things to do, `least` of them worth one.
pub fn threads(items: usize, least: usize) -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    // (what's done on a thread of `abreast` is one of enough things done at once)
    let share = match SHARE.get() {
        0 => MOST,
        share => share,
    };
    if share == 1 {
        return 1;
    }
    let cores = *CORES.get_or_init(|| {
        // (`SURF_THREADS=1`: on this many, to see what its work comes to)
        let wanted = std::env::var("SURF_THREADS").ok().and_then(|n| n.parse().ok()).filter(|n| *n > 0);
        wanted.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
    });
    // (up to eight are worth it for much less: a small program's few milliseconds are its whole build)
    let (many, few) = (items / least.max(1), items.saturating_mul(16) / least.max(1));
    many.max(few.min(8)).clamp(1, cores.min(share))
}

/// Something for a thread to do: a part of what `abreast` does, or something of its own.
enum Task {
    /// `run(job, i)`: the job is the caller's, who waits until all its parts are done
    Part { run: unsafe fn(*const (), usize), job: *const (), i: usize },
    /// (`id`: which it is, for who waits for it)
    Own { id: usize, work: Box<dyn FnOnce() + Send> },
}

// SAFETY: a part's job is shared by the threads that do its parts: its work is `Sync`, its results `Send`
// (see `abreast`), and it's there until the last part is done.
unsafe impl Send for Task {}

impl Task {
    fn work(self) {
        match self {
            // SAFETY: `run` is the one made for this job's type, and the job waits for its parts
            Task::Part { run, job, i } => unsafe { run(job, i) },
            Task::Own { work, .. } => work(),
        }
    }
}

/// The threads that wait for something to do: starting one for each thing takes longer than many of the things.
struct Pool {
    tasks: VecDeque<Task>,
    /// how many threads wait asleep
    waiting: usize,
    /// how many wait awake (see `soon`)
    awake: usize,
    /// how many are being made
    coming: usize,
    /// how many there are
    made: usize,
}
static POOL: Mutex<Pool> = Mutex::new(Pool { tasks: VecDeque::new(), waiting: 0, awake: 0, coming: 0, made: 0 });
static MORE: Condvar = Condvar::new();
/// How many tasks there are to begin, for those that wait awake.
static THERE: AtomicUsize = AtomicUsize::new(0);

/// How long a thread waits awake: a build's steps are a few tens of microseconds each, one right after the other, and to
/// wake a thread that sleeps takes as long as many of them.
const AWAKE: std::time::Duration = std::time::Duration::from_micros(200);

/// How many threads of the pool wait awake at once: as many as a small program's steps are done by, and no more than half of
/// the machine's processors (the others are for what's being done).
fn most_awake() -> usize {
    static MOST: OnceLock<usize> = OnceLock::new();
    *MOST.get_or_init(|| std::thread::available_parallelism().map_or(0, |n| n.get() / 2).min(7))
}

/// Whether `so` comes to hold soon: looked at again and again, awake.
fn soon(so: impl Fn() -> bool) -> bool {
    if so() {
        return true;
    }
    if most_awake() == 0 {
        return false;
    }
    let start = std::time::Instant::now();
    loop {
        for _ in 0..32 {
            std::hint::spin_loop();
            if so() {
                return true;
            }
        }
        if start.elapsed() > AWAKE {
            return so();
        }
    }
}

/// Give `tasks` to threads, one each: those that wait, and new ones if they're too few. (There may be no more of
/// them: what waits for a task no thread has begun does it itself.)
fn give(tasks: impl Iterator<Item = Task>) {
    let mut pool = POOL.lock().unwrap();
    pool.tasks.extend(tasks);
    THERE.store(pool.tasks.len(), Ordering::Release);
    // (those awake see them by themselves)
    let left = pool.tasks.len().saturating_sub(pool.awake + pool.coming);
    let woken = left.min(pool.waiting);
    let new = (left - woken).min(MOST_KEPT - pool.made);
    pool.made += new;
    pool.coming += new;
    drop(pool);
    (0..woken).for_each(|_| MORE.notify_one());
    make(new);
}

/// Make `n` threads more: the first here, which makes half of the others itself, and so on (making one takes longer than most of
/// what they're made for).
fn make(n: usize) {
    if n == 0 {
        return;
    }
    // (with room for code nested deeply)
    let made = std::thread::Builder::new().stack_size(if cfg!(target_pointer_width = "64") { 256 << 20 } else { 16 << 20 }).spawn(move || {
        make((n - 1) / 2);
        make(n - 1 - (n - 1) / 2);
        let mut pool = POOL.lock().unwrap();
        pool.coming -= 1;
        loop {
            if let Some(task) = pool.tasks.pop_front() {
                THERE.store(pool.tasks.len(), Ordering::Release);
                drop(pool);
                task.work();
                pool = POOL.lock().unwrap();
                continue;
            }
            if pool.awake < most_awake() {
                pool.awake += 1;
                drop(pool);
                let there = soon(|| THERE.load(Ordering::Acquire) > 0);
                pool = POOL.lock().unwrap();
                pool.awake -= 1;
                if there || !pool.tasks.is_empty() {
                    continue;
                }
            }
            pool.waiting += 1;
            pool = MORE.wait(pool).unwrap();
            pool.waiting -= 1;
        }
    });
    if made.is_err() {
        let mut pool = POOL.lock().unwrap();
        pool.made -= n;
        pool.coming -= n;
    }
}

/// Take back a task no thread has begun, if there's one `is` holds for.
fn take_back(is: impl Fn(&Task) -> bool) -> Option<Task> {
    let mut pool = POOL.lock().unwrap();
    let at = pool.tasks.iter().position(is)?;
    let task = pool.tasks.remove(at);
    THERE.store(pool.tasks.len(), Ordering::Release);
    task
}

/// What `abreast` has its threads do.
struct Job<'w, R, W> {
    work: &'w W,
    results: Vec<Mutex<Option<std::thread::Result<R>>>>,
    left: AtomicUsize,
    caller: std::thread::Thread,
}

impl<R: Send, W: Fn(usize) -> R + Sync> Job<'_, R, W> {
    fn part(&self, i: usize) {
        let was = SHARE.replace(1);
        let result = catch_unwind(AssertUnwindSafe(|| (self.work)(i)));
        SHARE.set(was);
        *self.results[i].lock().unwrap() = Some(result);
        // (the job is gone once the caller sees the last part done)
        let caller = self.caller.clone();
        if self.left.fetch_sub(1, Ordering::Release) == 1 {
            caller.unpark();
        }
    }

    /// `part` of the job at `job`.
    ///
    /// # Safety
    /// `job` is a job of this type, there until its parts are done.
    unsafe fn run(job: *const (), i: usize) {
        unsafe { &*job.cast::<Self>() }.part(i);
    }
}

/// `work(0)` to `work(n - 1)`, each on a thread of its own (the first here), their results in order. One
/// no thread has begun by the time the first is done is done here too.
pub fn abreast<R: Send>(n: usize, work: impl Fn(usize) -> R + Sync) -> Vec<R> {
    if n < 2 {
        let was = SHARE.replace(1);
        let result = catch_unwind(AssertUnwindSafe(|| (0..n).map(&work).collect()));
        SHARE.set(was);
        return result.unwrap_or_else(|e| resume_unwind(e));
    }
    let job = Job { work: &work, results: (0..n).map(|_| Mutex::new(None)).collect(), left: AtomicUsize::new(n), caller: std::thread::current() };
    fn runner<R: Send, W: Fn(usize) -> R + Sync>(_: &Job<R, W>) -> unsafe fn(*const (), usize) {
        Job::<R, W>::run
    }
    let (run, at) = (runner(&job), (&raw const job).cast::<()>());
    give((1..n).map(|i| Task::Part { run, job: at, i }));
    job.part(0);
    while let Some(task) = take_back(|task| matches!(task, Task::Part { job, .. } if *job == at)) {
        task.work();
    }
    if !soon(|| job.left.load(Ordering::Acquire) == 0) {
        while job.left.load(Ordering::Acquire) > 0 {
            std::thread::park();
        }
    }
    job.results.into_iter().map(|r| r.into_inner().unwrap().expect("every part is done").unwrap_or_else(|e| resume_unwind(e))).collect()
}

/// Let go of `value`, which has about `items` parts, while other things are done.
pub fn aside<T: Send + 'static>(value: T, items: usize) {
    if threads(items, FEW) > 1 {
        give(std::iter::once(Task::Own { id: 0, work: Box::new(move || drop(value)) }));
    }
}

/// `work` done beside all else, which nothing waits for: on another thread, and that one only.
pub fn alone(work: impl FnOnce() + Send + 'static) {
    give(std::iter::once(Task::Own { id: 0, work: Box::new(move || here(work)) }));
}

/// `work` done on this thread only.
pub fn here(work: impl FnOnce()) {
    let was = SHARE.replace(1);
    let _ = catch_unwind(AssertUnwindSafe(work));
    SHARE.set(was);
}

/// Where what's done on another thread puts what it gives.
struct Given<R> {
    result: Mutex<Option<std::thread::Result<R>>>,
    done: Condvar,
    /// whether it's there
    is: std::sync::atomic::AtomicBool,
}

/// Something done while other things are: on a thread of its own, or already (see `begin`, `Together::start`).
pub struct Later<'s, R> {
    given: Arc<Given<R>>,
    scope: PhantomData<Cell<&'s ()>>,
}

impl<R> Later<'_, R> {
    /// Which task's it is.
    fn id(&self) -> usize {
        Arc::as_ptr(&self.given) as usize
    }

    /// What it gives, once it's done.
    pub fn get(self) -> R {
        if let Some(task) = take_back(|task| matches!(task, Task::Own { id, .. } if *id == self.id())) {
            task.work();
        }
        soon(|| self.given.is.load(Ordering::Acquire));
        let mut result = self.given.result.lock().unwrap();
        loop {
            match result.take() {
                Some(result) => return result.unwrap_or_else(|e| resume_unwind(e)),
                None => result = self.given.done.wait(result).unwrap(),
            }
        }
    }
}

/// `work` as a task with `share` of the threads, and where what it gives will be.
fn later<'s, R: Send + 's>(share: usize, work: impl FnOnce() -> R + Send + 's) -> (Box<dyn FnOnce() + Send + 's>, Later<'s, R>) {
    let given = Arc::new(Given { result: Mutex::new(None), done: Condvar::new(), is: false.into() });
    let to = given.clone();
    let task = Box::new(move || {
        let was = SHARE.replace(share);
        let result = catch_unwind(AssertUnwindSafe(work));
        SHARE.set(was);
        *to.result.lock().unwrap() = Some(result);
        to.is.store(true, Ordering::Release);
        to.done.notify_all();
    });
    (task, Later { given, scope: PhantomData })
}

/// `work` begun now, on a thread of its own if there are any for it, for what needs it later.
pub fn begin<R: Send + 'static>(work: impl FnOnce() -> R + Send + 'static) -> Later<'static, R> {
    // (begun by what has one thread, it has that)
    let (task, later) = later(if SHARE.get() == 1 { 1 } else { 0 }, work);
    if threads(usize::MAX, 1) > 1 { give(std::iter::once(Task::Own { id: later.id(), work: task })) } else { task() }
    later
}

/// Things done at once, none of which waits for another (see `together`).
pub struct Together<'s, 'e> {
    share: usize,
    /// how many of them aren't done
    left: Arc<(AtomicUsize, Mutex<()>, Condvar)>,
    /// which tasks they are
    ids: Mutex<Vec<usize>>,
    scope: PhantomData<Cell<&'s &'e ()>>,
}

impl<'s> Together<'s, '_> {
    /// Start `work`, which may itself be done in parts, on its share of the threads.
    pub fn start<R: Send + 's>(&self, work: impl FnOnce() -> R + Send + 's) -> Later<'s, R> {
        let (task, later) = later(self.share, work);
        if self.share == 0 {
            task();
            return later;
        }
        // SAFETY: `together` waits for every task started before what they borrow is gone
        let task = unsafe { std::mem::transmute::<Box<dyn FnOnce() + Send + 's>, Box<dyn FnOnce() + Send + 'static>>(task) };
        self.left.0.fetch_add(1, Ordering::Relaxed);
        self.ids.lock().unwrap().push(later.id());
        let left = self.left.clone();
        let work = Box::new(move || {
            task();
            if left.0.fetch_sub(1, Ordering::Release) == 1 {
                // (with the lock: who waits has looked before, or looks after)
                drop(left.1.lock().unwrap());
                left.2.notify_all();
            }
        });
        give(std::iter::once(Task::Own { id: later.id(), work }));
        later
    }
}

/// `work`, which starts about `count` things that may be done at once if there are `items` enough to look at
/// for threads to be worth it (else each is done as it's started).
pub fn together<'e, R>(items: usize, count: usize, work: impl for<'s> FnOnce(&Together<'s, 'e>) -> R) -> R {
    let threads = threads(items, FEW);
    let share = if threads < 2 { 0 } else { (2 * threads).div_ceil(count.max(1)).max(1) };
    let at_once = Together { share, left: Arc::new((AtomicUsize::new(0), Mutex::new(()), Condvar::new())), ids: Mutex::new(Vec::new()), scope: PhantomData };
    let result = catch_unwind(AssertUnwindSafe(|| work(&at_once)));
    let ids = std::mem::take(&mut *at_once.ids.lock().unwrap());
    while let Some(task) = take_back(|task| matches!(task, Task::Own { id, .. } if ids.contains(id))) {
        task.work();
    }
    let (left, lock, none) = &*at_once.left;
    if !soon(|| left.load(Ordering::Acquire) == 0) {
        let mut waits = lock.lock().unwrap();
        while left.load(Ordering::Acquire) > 0 {
            waits = none.wait(waits).unwrap();
        }
    }
    result.unwrap_or_else(|e| resume_unwind(e))
}

/// `pieces` one after another in one list with room for `more`, copied on several threads if they're many.
/// Each piece is given to `ready` first, with its number.
pub fn joined<T: Send>(pieces: Vec<Vec<T>>, more: usize, ready: impl Fn(usize, &mut Vec<T>) + Sync) -> Vec<T> {
    let total = pieces.iter().map(Vec::len).sum::<usize>();
    let mut all: Vec<T> = Vec::with_capacity(total + more);
    // (each piece with the places its values go to, which are no other's)
    let mut room = &mut all.spare_capacity_mut()[..total];
    let places: Vec<Mutex<(Vec<T>, &mut [MaybeUninit<T>])>> = pieces
        .into_iter()
        .map(|piece| {
            let (here, rest) = std::mem::take(&mut room).split_at_mut(piece.len());
            room = rest;
            Mutex::new((piece, here))
        })
        .collect();
    let next = AtomicUsize::new(0);
    abreast(threads(total, 50_000).min(places.len().max(1)), |_| {
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(place) = places.get(i) else { return };
            let (piece, here) = &mut *place.lock().unwrap();
            let mut piece = std::mem::take(piece);
            ready(i, &mut piece);
            assert_eq!(piece.len(), here.len(), "a piece stays as long as it was");
            for (to, value) in here.iter_mut().zip(piece) {
                to.write(value);
            }
        }
    });
    drop(places);
    // SAFETY: every place up to `total` was filled above (a thread that panics ends this function before it gets here).
    unsafe { all.set_len(total) };
    all
}

/// A long list in pieces: one made on another thread becomes a piece of it as it is, not copied.
#[derive(Debug, Clone)]
pub struct Pieces<T> {
    /// the pieces before the last, each with how many values come before it
    done: Vec<(usize, Vec<T>)>,
    /// the piece that's added to
    last: Vec<T>,
    /// how many come before that
    before: usize,
    /// what's added isn't kept
    off: bool,
}

impl<T> Default for Pieces<T> {
    fn default() -> Self {
        Pieces { done: Vec::new(), last: Vec::new(), before: 0, off: false }
    }
}

impl<T> Pieces<T> {
    pub fn push(&mut self, value: T) {
        if !self.off {
            self.last.push(value);
        }
    }

    /// One that keeps nothing.
    pub fn none() -> Self {
        Pieces { off: true, ..Pieces::default() }
    }

    pub fn len(&self) -> usize {
        self.before + self.last.len()
    }

    /// The values added since the last piece was put in.
    pub fn latest(&mut self) -> &mut Vec<T> {
        &mut self.last
    }

    /// `more` at the end, in its pieces.
    pub fn append(&mut self, more: Pieces<T>) {
        for piece in more.done.into_iter().map(|(_, piece)| piece).chain(std::iter::once(more.last)).filter(|piece| !piece.is_empty()) {
            if !self.last.is_empty() {
                let full = std::mem::take(&mut self.last);
                let before = self.before;
                self.before += full.len();
                self.done.push((before, full));
            }
            self.done.push((self.before, piece));
            self.before += self.done.last().expect("just put there").1.len();
        }
    }

    pub fn pieces(&self) -> impl DoubleEndedIterator<Item = &[T]> {
        self.done.iter().map(|(_, piece)| &piece[..]).chain(std::iter::once(&self.last[..]))
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &T> {
        self.pieces().flatten()
    }

    pub fn get(&self, at: usize) -> Option<&T> {
        if at >= self.before {
            return self.last.get(at - self.before);
        }
        let (before, piece) = &self.done[self.done.partition_point(|(before, _)| *before <= at) - 1];
        piece.get(at - before)
    }

    /// The first `n`, the last of them first.
    pub fn back_from(&self, n: usize) -> impl Iterator<Item = &T> {
        let last = &self.last[..n.saturating_sub(self.before).min(self.last.len())];
        let done = &self.done[..self.done.partition_point(|(before, _)| *before < n)];
        last.iter().rev().chain(done.iter().rev().flat_map(move |(before, piece)| piece[..(n - before).min(piece.len())].iter().rev()))
    }

    /// Only those that `keep` says (a value's place isn't what it was, then).
    pub fn retain(&mut self, keep: impl Fn(&T) -> bool) {
        let whole = std::mem::take(self);
        for mut piece in whole.done.into_iter().map(|(_, piece)| piece).chain(std::iter::once(whole.last)) {
            piece.retain(&keep);
            self.append(Pieces { last: piece, ..Pieces::default() });
        }
    }

    /// Let go of them, on several threads if they're many.
    pub fn free(self)
    where
        T: Send,
    {
        let pieces: Vec<Mutex<Vec<T>>> = self.done.into_iter().map(|(_, piece)| piece).chain(std::iter::once(self.last)).map(Mutex::new).collect();
        let next = AtomicUsize::new(0);
        abreast(threads(self.before, 20_000), |_| {
            while let Some(piece) = pieces.get(next.fetch_add(1, Ordering::Relaxed)) {
                drop(std::mem::take(&mut *piece.lock().unwrap()));
            }
        });
    }
}

/// Fewer functions (or what else a program has many of) than twice this are gone through on one thread:
/// starting another takes as long.
const FEW: usize = 500;

/// What `work` gives for `items`, looked at in parts on as many threads as they're worth: each
/// part's, in order. (One part for a few.)
pub fn parts<'t, T: Sync, R: Send>(items: &'t [T], work: impl Fn(&'t [T]) -> R + Sync) -> Vec<R> {
    parts_of(items, FEW, work)
}

/// `parts` for items `least` of which are worth a thread.
pub fn parts_of<'t, T: Sync, R: Send>(items: &'t [T], least: usize, work: impl Fn(&'t [T]) -> R + Sync) -> Vec<R> {
    let threads = threads(items.len(), least);
    if threads < 2 {
        return vec![work(items)];
    }
    // (more parts than threads: some take longer than others)
    let parts: Vec<&[T]> = items.chunks(items.len().div_ceil(threads * 4)).collect();
    let next = AtomicUsize::new(0);
    let mut made: Vec<(usize, R)> = abreast(threads, |_| {
        let mut made = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(part) = parts.get(i) else { return made };
            made.push((i, work(part)));
        }
    })
    .into_iter()
    .flatten()
    .collect();
    made.sort_by_key(|(i, _)| *i);
    made.into_iter().map(|(_, r)| r).collect()
}

/// What `work` gives for the places `0..len`, looked at in runs of them on several threads: each run's, in order.
pub fn runs<R: Send>(len: usize, work: impl Fn(std::ops::Range<usize>) -> R + Sync) -> Vec<R> {
    const LEAST: usize = 50_000;
    let threads = threads(len, LEAST);
    if threads < 2 {
        return vec![work(0..len)];
    }
    let each = len.div_ceil(threads);
    abreast(threads, |i| work((i * each).min(len)..((i + 1) * each).min(len)))
}

/// Whether `is` holds for any of the places `0..len` (of a big program's tokens).
pub fn any_at(len: usize, is: impl Fn(usize) -> bool + Sync) -> bool {
    let found = AtomicBool::new(false);
    runs(len, |mut run| {
        // (looked at now and then: another may have found it)
        while !run.is_empty() && !found.load(Ordering::Relaxed) {
            if run.by_ref().take(4096).any(&is) {
                found.store(true, Ordering::Relaxed);
            }
        }
    });
    found.into_inner()
}

/// `parts` for a `work` that changes the items.
pub fn parts_mut<T: Send, R: Send>(items: &mut [T], work: impl Fn(&mut [T]) -> R + Sync) -> Vec<R> {
    if threads(items.len(), FEW) < 2 {
        return vec![work(items)];
    }
    let each = items.len().div_ceil(threads(items.len(), FEW) * 4);
    let parts: Vec<Mutex<&mut [T]>> = items.chunks_mut(each).map(Mutex::new).collect();
    let count = parts.len();
    let next = AtomicUsize::new(0);
    let mut made: Vec<(usize, R)> = abreast(threads(count, 4), |_| {
        let mut made = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(part) = parts.get(i) else { return made };
            made.push((i, work(&mut part.lock().unwrap())));
        }
    })
    .into_iter()
    .flatten()
    .collect();
    made.sort_by_key(|(i, _)| *i);
    made.into_iter().map(|(_, r)| r).collect()
}

/// Whether `is` holds for any of `items`.
pub fn any<T: Sync>(items: &[T], is: impl Fn(&T) -> bool + Sync) -> bool {
    let found = AtomicBool::new(false);
    parts(items, |part| {
        for item in part {
            if found.load(Ordering::Relaxed) {
                return;
            }
            if is(item) {
                found.store(true, Ordering::Relaxed);
            }
        }
    });
    found.into_inner()
}

#[cfg(test)]
mod tests {
    /// Things done at once that themselves have things done at once, more of them than there are threads, and
    /// one that fails.
    #[test]
    fn threads_are_never_waited_for_by_each_other() {
        let sums: Vec<usize> = super::abreast(40, |i| {
            super::SHARE.set(4);
            super::together(100_000, 3, |at_once| {
                let started: Vec<_> = (0..3).map(|k| at_once.start(move || super::abreast(5, |j| i * 100 + k * 10 + j).into_iter().sum::<usize>())).collect();
                started.into_iter().map(|s| s.get()).sum()
            })
        });
        assert_eq!(sums, (0..40).map(|i| 15 * i * 100 + 5 * 30 + 3 * 10).collect::<Vec<_>>());
        let failed = std::panic::catch_unwind(|| super::abreast(8, |i| assert!(i != 5, "the sixth")));
        assert!(failed.is_err());
        assert_eq!(super::begin(|| 7).get(), 7);
    }

    #[test]
    fn parts_in_order() {
        let mut items: Vec<usize> = (0..100_000).collect();
        super::parts_mut(&mut items, |part| part.iter_mut().for_each(|n| *n *= 2));
        let all: Vec<usize> = super::parts(&items, |part| part.to_vec()).into_iter().flatten().collect();
        assert_eq!(all, (0..100_000).map(|n| n * 2).collect::<Vec<_>>());
        assert!(super::any(&items, |n| *n == 199_998) && !super::any(&items, |n| *n == 7));
    }

    use super::*;

    #[test]
    fn abreast_keeps_the_order() {
        for _ in 0..4 {
            assert_eq!(abreast(9, |i| vec![i.to_string(); 100].concat()), (0..9).map(|i| vec![i.to_string(); 100].concat()).collect::<Vec<_>>());
        }
    }

    /// No piece is anyone else's while it's held: eight threads take pieces of all sizes and give back each other's, and
    /// each piece still holds what was written all over it.
    #[test]
    fn no_piece_is_given_twice() {
        struct Held(*mut u8, Layout, u64);
        // SAFETY: whoever has it is the only one who does
        unsafe impl Send for Held {}
        let mark = |held: &Held| {
            let words = held.1.size() / 8;
            (0..words).for_each(|k| unsafe { held.0.cast::<u64>().add(k).write(held.2 ^ k as u64) });
        };
        let let_go = |held: Held| {
            let words = held.1.size() / 8;
            assert!((0..words).all(|k| unsafe { held.0.cast::<u64>().add(k).read() } == held.2 ^ k as u64), "a piece of {} bytes was written by another", held.1.size());
            unsafe { Blocks.dealloc(held.0, held.1) };
        };
        let passed: Mutex<Vec<Held>> = Mutex::new(Vec::new());
        std::thread::scope(|threads| {
            for t in 0..8u64 {
                let passed = &passed;
                threads.spawn(move || {
                    let mut mine: Vec<Held> = Vec::new();
                    for i in 0..5000u64 {
                        let random = Fast(t * 5000 + i + 1).0.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 20;
                        // (small ones mostly, and some of the larger ones any thread may be given)
                        let size = 8 + if random.is_multiple_of(16) { random % 100_000 } else { random % 600 } as usize;
                        let layout = Layout::from_size_align(size, 8).unwrap();
                        let held = Held(unsafe { Blocks.alloc(layout) }, layout, random << 20 | t);
                        mark(&held);
                        match random >> 8 & 3 {
                            0 => passed.lock().unwrap().push(held),
                            1 => {
                                let other = passed.lock().unwrap().pop();
                                other.into_iter().for_each(let_go);
                                mine.push(held);
                            }
                            _ => mine.push(held),
                        }
                        if mine.len() > 60 {
                            let_go(mine.swap_remove(random as usize % 60));
                        }
                    }
                    mine.into_iter().for_each(let_go);
                });
            }
        });
        passed.into_inner().unwrap().into_iter().for_each(let_go);
    }

    #[test]
    fn joined_in_order() {
        let pieces: Vec<Vec<String>> = (0..50).map(|p| (0..p * 7).map(|k| format!("{p}.{k}")).collect()).collect();
        let whole: Vec<String> = pieces.iter().flatten().map(|v| format!("{v}!")).collect();
        let all = joined(pieces, 10, |_, piece| piece.iter_mut().for_each(|v| v.push('!')));
        assert_eq!(all, whole);
        assert!(all.capacity() >= all.len() + 10);
    }

    #[test]
    fn pieces_keep_their_bytes() {
        for size in (LARGEST + 1..LARGEST * 9).step_by(777).chain((16..32).flat_map(|p| [(1 << p) - 1, 1 << p, (1 << p) + 1])).filter(|n| *n > LARGEST) {
            let class = large_class(size);
            assert!(class.is_none_or(|(class, bytes)| bytes >= size && bytes <= size + size / 4 && large_class(bytes) == Some((class, bytes))), "{size}");
        }
        assert_eq!(large_class(LARGEST + 1).unwrap().0, 0);
        let mut held: Vec<(*mut u8, Layout, u8)> = Vec::new();
        for i in 0..4000usize {
            let layout = Layout::from_size_align(1 + i * 37 % 40000, 1 << (i % 5)).unwrap();
            let at = unsafe { Blocks.alloc(layout) };
            assert_eq!(at as usize % layout.align(), 0);
            unsafe { at.write_bytes(i as u8, layout.size()) };
            held.push((at, layout, i as u8));
            if i % 3 == 0 {
                let (at, layout, mark) = held.swap_remove(i * 7 % held.len());
                let size = 1 + i * 53 % 50000;
                let new = unsafe { Blocks.realloc(at, layout, size) };
                assert!((0..size.min(layout.size())).all(|k| unsafe { *new.add(k) } == mark));
                unsafe { Blocks.dealloc(new, Layout::from_size_align(size, layout.align()).unwrap()) };
            }
        }
        for (at, layout, mark) in held {
            assert!((0..layout.size()).all(|k| unsafe { *at.add(k) } == mark));
            unsafe { Blocks.dealloc(at, layout) };
        }
    }
}
