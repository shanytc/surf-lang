//! A small program compiled beside the one that's asked for, and thrown away: by the time that one comes to a step of the
//! compiler, the step's code and tables are in memory and in the processor's cache. (A program of a hundred lines comes to
//! each step once, for the first time: a sixth of its build is waiting for those.) It's done by a thread that has nothing
//! else to do yet, and only where there are processors to spare.
//!
//! What the compiler knows of the program at hand (`ready`, `incremental`) it knows of each apart: see `is_here`.

use crate::backend::{Backend, Cpu, Format, Opt, Target};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};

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

thread_local! {
    static HERE: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread is compiling the small program. (All of it is done on the one thread.)
pub fn is_here() -> bool {
    HERE.get()
}

/// Of two things kept, the program's and the small program's, the one that this thread is to have.
pub fn of<T>(both: &[T; 2]) -> &T {
    &both[usize::from(is_here())]
}

/// Compile the small program as the one asked for is to be, on another thread. Once in a process.
pub fn begin(backend: Backend, target: Target, format: Format, opt: Opt, cpu: Cpu) {
    static BEGUN: AtomicBool = AtomicBool::new(false);
    if crate::fast::threads(usize::MAX, 1) < PROCESSORS || BEGUN.swap(true, Ordering::Relaxed) {
        return;
    }
    crate::fast::alone(move || {
        HERE.set(true);
        let _ = compiled(backend, target, format, opt, cpu);
        HERE.set(false);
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
                HERE.set(true);
                let beside = compiled(backend, target, format, opt, Cpu::default());
                HERE.set(false);
                assert!(beside == Some(alone), "{target} {opt:?}");
            }
        }
    }
}
