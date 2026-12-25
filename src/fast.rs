//! What makes the compiler itself quick: a hash for its maps that takes a few steps instead of the standard
//! library's, made to withstand keys chosen by an attacker, and memory handed out from large blocks, as a
//! compiler asks for many small pieces and ends soon after.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hash::{BuildHasherDefault, Hasher};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<Fast>>;
pub type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<Fast>>;

/// Each eight bytes multiplied into what came before.
#[derive(Default, Clone, Copy)]
pub struct Fast(u64);

impl Fast {
    fn add(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517c_c1b7_2722_0a95);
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
/// for any thread to use again: each page the system gives anew is one it stops the thread to clear.
pub struct Blocks;

const BLOCK: usize = 1 << 20;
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
        return unsafe { System.alloc(Layout::from_size_align_unchecked(bytes, 16)) };
    }
    *first = unsafe { *at.cast::<usize>() };
    at
}

unsafe fn dealloc_large(at: *mut u8, size: usize) {
    let Some((class, _)) = large_class(size) else {
        return unsafe { System.dealloc(at, Layout::from_size_align_unchecked(size, 16)) };
    };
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

/// The lists and blocks of threads that have ended, for the ones started next.
struct Left([usize; SIZES], usize, usize);
static LEFT: Mutex<Vec<Left>> = Mutex::new(Vec::new());

fn take_left() {
    let Some(left) = LEFT.lock().unwrap().pop() else { return };
    OWN.with(|own| {
        if own.left.get() == 0 && own.free.iter().all(|f| f.get().is_null()) {
            own.free.iter().zip(left.0).for_each(|(f, at)| f.set(at as *mut u8));
            own.next.set(left.1 as *mut u8);
            own.left.set(left.2);
        }
    });
}

fn leave() {
    let left = OWN.with(|own| Left(std::array::from_fn(|i| own.free[i].replace(null_mut()) as usize), own.next.get() as usize, own.left.replace(0)));
    LEFT.lock().unwrap().push(left);
}

/// Where the compiler's time goes: with `SURF_TIMES` set, each part of its work done is told with the
/// milliseconds since the last one.
pub fn done(what: &str) {
    static LAST: OnceLock<Option<Mutex<std::time::Instant>>> = OnceLock::new();
    if let Some(last) = LAST.get_or_init(|| std::env::var_os("SURF_TIMES").map(|_| Mutex::new(std::time::Instant::now()))) {
        let mut last = last.lock().unwrap();
        let now = std::time::Instant::now();
        eprintln!("{:8.1} ms {what}", (now - *last).as_secs_f64() * 1000.0);
        *last = now;
    }
}

thread_local! {
    /// How many threads what's done here may be given: any number (0), one on a thread of `abreast`, or its
    /// share of them for one of several things done at once (see `together`).
    static SHARE: Cell<usize> = const { Cell::new(0) };
}

/// The most threads used at once.
const MOST: usize = 32;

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
    let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    (items / least.max(1)).clamp(1, cores.min(share))
}

/// `work(0)` to `work(n - 1)`, each on a thread of its own (the first here), their results in order. One
/// the system has no room for is done here too.
pub fn abreast<R: Send>(n: usize, work: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let work = &work;
    std::thread::scope(|s| {
        let start = |i| {
            // (with room for code nested deeply)
            let thread = std::thread::Builder::new().stack_size(16 << 20);
            let made = thread.spawn_scoped(s, move || {
                take_left();
                SHARE.set(1);
                let result = work(i);
                leave();
                result
            });
            made.ok()
        };
        let started: Vec<_> = (1..n).map(start).collect();
        let was = SHARE.replace(1);
        let first = work(0);
        SHARE.set(was);
        let rest = started.into_iter().enumerate().map(|(i, t)| match t {
            Some(t) => t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
            None => work(i + 1),
        });
        std::iter::once(first).chain(rest).collect()
    })
}

/// Let go of `value`, which has about `items` parts, while other things are done.
pub fn aside<T: Send + 'static>(value: T, items: usize) {
    if threads(items, FEW) > 1 {
        // (it goes with the thread that isn't started, if there's no room for one)
        let _ = std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
            take_left();
            drop(value);
            leave();
        });
    }
}

/// Something begun ahead of its need (see `begin`): done already, or being done on a thread of its own.
pub enum Begun<R> {
    Done(R),
    Thread(std::thread::JoinHandle<R>),
}

impl<R> Begun<R> {
    /// What it gives, once it's done.
    pub fn get(self) -> R {
        match self {
            Begun::Done(r) => r,
            Begun::Thread(t) => t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
        }
    }
}

/// `work` begun now, on a thread of its own if there are any for it, for what needs it later.
pub fn begin<R: Send + 'static>(work: impl Fn() -> R + Clone + Send + 'static) -> Begun<R> {
    if threads(usize::MAX, 1) > 1 {
        let begun = work.clone();
        let made = std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
            take_left();
            let result = begun();
            leave();
            result
        });
        if let Ok(thread) = made {
            return Begun::Thread(thread);
        }
    }
    Begun::Done(work())
}

/// Something done while other things are: on a thread of its own, or already (see `Together::start`).
pub enum Later<'s, R> {
    Done(R),
    Thread(std::thread::ScopedJoinHandle<'s, R>),
}

impl<R> Later<'_, R> {
    /// What it gives, once it's done.
    pub fn get(self) -> R {
        match self {
            Later::Done(r) => r,
            Later::Thread(t) => t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
        }
    }
}

/// Things done at once, none of which waits for another (see `together`).
pub struct Together<'s, 'e> {
    scope: &'s std::thread::Scope<'s, 'e>,
    share: usize,
}

impl<'s> Together<'s, '_> {
    /// Start `work`, which may itself be done in parts, on its share of the threads.
    pub fn start<R: Send + 's>(&self, work: impl FnOnce() -> R + Send + 's) -> Later<'s, R> {
        if self.share == 0 {
            return Later::Done(work());
        }
        let share = self.share;
        let made = std::thread::Builder::new().stack_size(16 << 20).spawn_scoped(self.scope, move || {
            take_left();
            SHARE.set(share);
            let result = work();
            leave();
            result
        });
        Later::Thread(made.expect("the system has room for a thread"))
    }
}

/// `work`, which starts about `count` things that may be done at once if there are `items` enough to look at
/// for threads to be worth it (else each is done as it's started).
pub fn together<'e, R>(items: usize, count: usize, work: impl for<'s> FnOnce(&Together<'s, 'e>) -> R) -> R {
    let threads = threads(items, FEW);
    let share = if threads < 2 { 0 } else { (2 * threads).div_ceil(count.max(1)).max(1) };
    std::thread::scope(|scope| work(&Together { scope, share }))
}

/// `pieces` one after another in one list with room for `more`, copied on several threads if they're many.
/// Each piece is given to `ready` first, with its number.
pub fn joined<T: Send>(pieces: Vec<Vec<T>>, more: usize, ready: impl Fn(usize, &mut Vec<T>) + Sync) -> Vec<T> {
    let mut total = 0;
    let places: Vec<(usize, usize, Mutex<Vec<T>>)> = pieces
        .into_iter()
        .map(|piece| {
            let (at, len) = (total, piece.len());
            total += len;
            (at, len, Mutex::new(piece))
        })
        .collect();
    let mut all: Vec<T> = Vec::with_capacity(total + more);
    let start = AtomicUsize::new(all.as_mut_ptr() as usize);
    let next = AtomicUsize::new(0);
    abreast(threads(total, 50_000).min(places.len().max(1)), |_| {
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some((at, len, piece)) = places.get(i) else { return };
            let mut piece = std::mem::take(&mut *piece.lock().unwrap());
            ready(i, &mut piece);
            assert_eq!(piece.len(), *len, "a piece stays as long as it was");
            // SAFETY: `all` has room for `total`, each piece's place is its own, and its values are the
            // list's from here on: the piece lets go of its memory without them.
            unsafe {
                std::ptr::copy_nonoverlapping(piece.as_ptr(), (start.load(Ordering::Relaxed) as *mut T).add(*at), *len);
                piece.set_len(0);
            }
        }
    });
    // SAFETY: every place up to `total` was filled above.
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
}

impl<T> Default for Pieces<T> {
    fn default() -> Self {
        Pieces { done: Vec::new(), last: Vec::new(), before: 0 }
    }
}

impl<T> Pieces<T> {
    pub fn push(&mut self, value: T) {
        self.last.push(value);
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
            self.append(Pieces { done: Vec::new(), last: piece, before: 0 });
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
