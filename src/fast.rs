//! What makes the compiler itself quick: a hash for its maps that takes a few steps instead of the standard
//! library's, made to withstand keys chosen by an attacker, and memory handed out from large blocks, as a
//! compiler asks for many small pieces and ends soon after.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::hash::{BuildHasherDefault, Hasher};
use std::ptr::null_mut;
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
/// thread's own; one given back goes to the front of its size's list. Larger ones are the system's.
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

// SAFETY: a piece is part of a block no other piece overlaps, at a multiple of 16 bytes, at least as large as
// asked, and is on its list only between `dealloc` and the next `alloc` of its size.
unsafe impl GlobalAlloc for Blocks {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() > LARGEST || layout.align() > 16 {
            return unsafe { System.alloc(layout) };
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
        if layout.size() > LARGEST || layout.align() > 16 {
            return unsafe { System.dealloc(at, layout) };
        }
        let (class, _) = size_class(layout.size());
        OWN.with(|own| {
            unsafe { *at.cast::<*mut u8>() = own.free[class].get() };
            own.free[class].set(at);
        });
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let small = |n: usize| n <= LARGEST && layout.align() <= 16;
        if !small(layout.size()) && !small(size) {
            return unsafe { System.realloc(at, layout, size) };
        }
        if small(layout.size()) && small(size) && size_class(layout.size()).0 == size_class(size).0 {
            return at;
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
    static ABREAST: Cell<bool> = const { Cell::new(false) };
}

/// How many threads are worth starting for `items` things to do, `least` of them worth one.
pub fn threads(items: usize, least: usize) -> usize {
    static CORES: OnceLock<usize> = OnceLock::new();
    // (what's done on a thread of `abreast` is one of enough things done at once)
    if ABREAST.get() {
        return 1;
    }
    let cores = *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    (items / least.max(1)).clamp(1, cores.min(12))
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
                ABREAST.set(true);
                let result = work(i);
                leave();
                result
            });
            made.ok()
        };
        let started: Vec<_> = (1..n).map(start).collect();
        let was = ABREAST.replace(true);
        let first = work(0);
        ABREAST.set(was);
        let rest = started.into_iter().enumerate().map(|(i, t)| match t {
            Some(t) => t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
            None => work(i + 1),
        });
        std::iter::once(first).chain(rest).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abreast_keeps_the_order() {
        for _ in 0..4 {
            assert_eq!(abreast(9, |i| vec![i.to_string(); 100].concat()), (0..9).map(|i| vec![i.to_string(); 100].concat()).collect::<Vec<_>>());
        }
    }

    #[test]
    fn pieces_keep_their_bytes() {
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
