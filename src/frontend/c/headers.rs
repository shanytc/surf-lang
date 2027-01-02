//! C's standard headers, and what programs use most of Windows': Surf's own, in the compiler.

macro_rules! headers {
    ($($name:literal)*) => {
        const HEADERS: &[(&str, &str)] = &[$(($name, include_str!(concat!("include/", $name)))),*];
    };
}

headers! {
    "assert.h" "conio.h" "ctype.h" "errno.h" "float.h" "inttypes.h" "io.h" "limits.h" "locale.h" "malloc.h" "math.h" "process.h" "pthread.h" "signal.h"
    "stdarg.h" "stdatomic.h" "stdbool.h" "stddef.h" "stdint.h" "stdio.h" "stdlib.h" "string.h" "time.h" "windows.h" "sys/types.h" "sys/stat.h"
}

/// Functions of C's library, as C, for where the system's hasn't them.
pub const LIBRARY: &str = include_str!("include/library.c");

/// The functions gcc and Visual C++ have in the compiler itself, as C.
pub const BUILT_IN: &str = include_str!("include/builtins.c");

/// The library of Windows' that function `name` is in, if it's not C's: what `windows.h` declares is `kernel32`'s.
pub fn library(name: &str) -> Option<&'static str> {
    static WINDOWS: std::sync::OnceLock<crate::fast::HashSet<&str>> = std::sync::OnceLock::new();
    let declared = WINDOWS.get_or_init(|| {
        // (a declaration of its own, on a line that starts with what it gives: ` name(`)
        let declares = |line: &&str| line.ends_with(");") && line.starts_with(|c: char| c.is_ascii_alphabetic()) && !line.starts_with("static");
        let names = |line: &'static str| line.match_indices('(').filter_map(|(at, _)| line[..at].rsplit_once(' ').map(|(_, name)| name));
        text("windows.h").into_iter().flat_map(str::lines).filter(declares).flat_map(names).collect()
    });
    declared.contains(name).then_some("kernel32.lib")
}

/// Whether one of these headers declares function `name`.
pub fn declares(name: &str) -> bool {
    let (of, pointer) = (format!(" {name}("), format!("*{name}("));
    HEADERS.iter().any(|(_, text)| text.contains(&of) || text.contains(&pointer))
}

/// Header `name` (`stdio.h`), if it's one of these.
pub fn text(name: &str) -> Option<&'static str> {
    let name = match name {
        "Windows.h" | "windef.h" | "winbase.h" | "WinBase.h" | "winnt.h" => "windows.h",
        "memory.h" => "string.h",
        "stdalign.h" | "stdnoreturn.h" => return Some("#define alignas _Alignas\n#define alignof _Alignof\n#define noreturn _Noreturn\n"),
        name => name,
    };
    HEADERS.iter().find(|(n, _)| *n == name).map(|(_, text)| *text)
}
