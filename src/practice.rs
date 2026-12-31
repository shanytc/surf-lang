//! A small program compiled beside the one that's asked for, and thrown away: by the time that one comes to a step of the
//! compiler, the step's code and tables are in memory and in the processor's cache. (A program of a hundred lines comes to
//! each step once, for the first time: a sixth of its build is waiting for those.) It's done by a thread that has nothing
//! else to do yet, and only where there are processors to spare.
//!
//! What the compiler knows of the program at hand (`ready`, `incremental`) it knows of each apart: see `is_here`. The same
//! goes for a program with what never runs in it, which is looked through for errors on a thread of its own, whole, while
//! the rest of it is made (see `Checked`).

use crate::backend::{Backend, Cpu, Format, Opt, Target};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

/// What nearly every program has, and little of it: it's to be done with each step before the program itself comes to it.
const PROGRAM: &str = "fn main() {
    let a: [int; 64];
    let mut s = 0;
    for i in 0..64 { a[i] = i * 3; }
    for i in 0..64 { if a[i] % 5 == 0 { s += a[i]; } }
    printf(\"%d\\n\", s);
}
";

/// How many processors there are to be for it.
const PROCESSORS: usize = 4;

/// How many programs there are at once: the one asked for, the small one, and the one asked for again, to be checked.
pub const PROGRAMS: usize = 3;
const SMALL: usize = 1;
const CHECKED: usize = 2;

thread_local! {
    /// which of them this thread is at
    static HERE: Cell<usize> = const { Cell::new(0) };
}

/// Whether this thread is at another than the program asked for. (All of each is done on the one thread.)
pub fn is_here() -> bool {
    HERE.get() != 0
}

/// Of what's kept for each program, what's of the one this thread is at.
pub fn of<T>(each: &[T; PROGRAMS]) -> &T {
    &each[HERE.get()]
}

/// Whether there are processors to do something else on beside the program.
pub fn has_room() -> bool {
    crate::fast::threads(usize::MAX, 1) >= PROCESSORS
}

/// Whether a program has no errors, found out beside what else is done with it.
#[derive(Clone, Debug)]
pub struct Checked(Arc<OnceLock<bool>>);

impl Checked {
    /// `right` says whether it has none. (Where there are no processors to spare it does so first: what's made of a
    /// program doesn't depend on how many there are.)
    pub fn begin(right: impl FnOnce() -> bool + Send + 'static) -> Checked {
        let found = Arc::new(OnceLock::new());
        let to = found.clone();
        crate::ready::same_for(CHECKED);
        let work = move || {
            let was = HERE.replace(CHECKED);
            let right = std::panic::catch_unwind(std::panic::AssertUnwindSafe(right)).unwrap_or(false);
            HERE.set(was);
            let _ = to.set(right);
        };
        if has_room() { crate::fast::alone(work) } else { crate::fast::here(work) }
        Checked(found)
    }

    /// The same of what the values of the program at hand are used for, which is found out on another thread.
    pub fn of_values(right: impl FnOnce() -> bool + Send + 'static) -> Checked {
        let found = Arc::new(OnceLock::new());
        let to = found.clone();
        crate::fast::alone(move || {
            let _ = to.set(std::panic::catch_unwind(std::panic::AssertUnwindSafe(right)).unwrap_or(false));
        });
        Checked(found)
    }

    /// Whether it has none, once that's known.
    pub fn is_right(&self) -> bool {
        let right = *self.0.wait();
        crate::fast::done("what's looked through beside");
        right
    }
}

/// Compile the small program as the one asked for is to be, on another thread. Once in a process.
pub fn begin(backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) {
    static BEGUN: AtomicBool = AtomicBool::new(false);
    if !has_room() || BEGUN.swap(true, Ordering::Relaxed) {
        return;
    }
    crate::fast::alone(move || {
        HERE.set(SMALL);
        crate::toolchain::want_objects(format == Format::Object && target == Target::WINDOWS_X64);
        let _ = compiled(backend, target, format, opt, cpu);
        crate::toolchain::want_objects(false);
        HERE.set(0);
    });
}

fn compiled(backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) -> Option<(String, Vec<String>)> {
    crate::try_compile_with(PROGRAM, backend, target, format, opt, cpu).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It's made the same as it is by itself, for every processor and at every level: nothing in it is wrong, nor asks for
    /// what's another program's.
    #[test]
    fn the_small_program_is_made() {
        for target in Target::ALL {
            for opt in [Opt::O0, Opt::O1, Opt::O2, Opt::O3, Opt::Os] {
                let backend = Backend::default_for(target);
                let format = Format::Object;
                let alone = compiled(backend, target, format, opt, Cpu::default()).expect("the small program is made");
                HERE.set(SMALL);
                let beside = compiled(backend, target, format, opt, Cpu::default());
                HERE.set(0);
                assert!(beside == Some(alone), "{target} {opt:?}");
            }
        }
    }
}
