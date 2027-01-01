//! Surf's own `malloc` and its kin for programs of C on Windows (`include/heap.c`).

/// Them, as C.
pub const HEAP: &str = include_str!("include/heap.c");

/// What's there of them in a program that asks for no memory.
pub const NONE: &str = "void __surf_heap_share(void) {}";

/// Whether a program uses them, and whether it may start threads (`Reader::formatter`).
pub const USED: u8 = 4;
pub const SHARED: u8 = 8;

/// The function that's called before anything that may start a thread.
pub const SHARE: &str = "__surf_heap_share";

/// The function of Surf's that does what C's `name` does.
pub fn own_kin(name: &str) -> Option<&'static str> {
    Some(match name {
        "malloc" => "__surf_malloc",
        "calloc" => "__surf_calloc",
        "realloc" => "__surf_realloc",
        "free" => "__surf_free",
        "_msize" => "__surf__msize",
        "_expand" => "__surf__expand",
        _ => return None,
    })
}

/// Whether the system's function `name` may start a thread of the program's, or have another thread call a function of the
/// program's (`SetConsoleCtrlHandler`), or isn't known (`GetProcAddress` gives any).
pub fn may_start_threads(name: &str) -> bool {
    const THEY_DO: &[&str] =
        &["CreateThread", "_beginthread", "_beginthreadex", "SetConsoleCtrlHandler", "signal", "GetProcAddress", "LoadLibraryA", "LoadLibraryW", "LoadLibraryExA", "LoadLibraryExW"];
    THEY_DO.contains(&name) || !(name.starts_with('_') || super::headers::declares(name))
}
