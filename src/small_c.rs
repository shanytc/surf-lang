//! The part of C's library that Surf's own programs use, written for them (`small_c.asm`): 64-bit programs for
//! Windows that use no other function of it get this, and don't load `msvcrt.dll`, which takes 0.4 MB of memory and
//! 0.4 ms in every program, before it does anything. Functions that go over bytes come from `ntdll.dll` then, which
//! every process has. (See `linker::link`, which puts it in.) Programs for 64-bit Linux have one of their own
//! (`small_c_linux.asm`), which asks the system itself: nothing is loaded beside them.

/// The functions written in `small_c.asm`.
const OWN: [&str; 11] = ["malloc", "calloc", "realloc", "free", "_msize", "atexit", "exit", "fflush", "puts", "printf", "time"];

/// The functions that `ntdll.dll` has as `msvcrt.dll` does. (Its `sprintf` knows no floats: see `WHOLE`.)
const SYSTEM: [&str; 16] = [
    "memcpy", "memmove", "memset", "memcmp", "strlen", "sprintf", "strcmp", "strncmp", "strcpy", "strcat", "strncpy", "strchr", "strrchr", "strstr", "abs", "labs",
];

/// Windows' functions that `small_c.asm` calls (`_vsnprintf` is `ntdll.dll`'s, as `SYSTEM`'s are).
const CALLED: [&str; 13] = [
    "GetProcessHeap", "HeapAlloc", "HeapReAlloc", "HeapFree", "HeapSize", "GetStdHandle", "GetConsoleMode", "WriteFile", "ExitProcess", "AcquireSRWLockExclusive", "ReleaseSRWLockExclusive",
    "GetSystemTimeAsFileTime", "_vsnprintf",
];

/// The functions written in `small_c_linux.asm`. (It's for programs with one thread.)
const LINUX: [&str; 35] = [
    "malloc", "calloc", "realloc", "free", "atexit", "exit", "fflush", "puts", "putchar", "printf", "sprintf", "time", "memcpy", "memmove", "memset", "memcmp", "strlen", "strcmp", "strcpy", "abs",
    "labs", "atoi", "getenv", "floor", "ceil", "clock_gettime", "write", "read", "madvise", "usleep", "signal", "sigaction", "strchr", "strncmp", "strcat",
];

/// Among a program's libraries: it has to have C's library whole. (It gives `printf` a float.)
pub const WHOLE: &str = "whole-c";

/// Among a program's libraries: its `printf` has to know more than `%d`, `%s` and `%%`.
pub const EVERY_FORM: &str = "whole-printf";

/// Among a program's libraries: its `printf` has to know more than that, but no form Windows' own `_vsnprintf` doesn't, and
/// its code is to be short.
pub const SYSTEM_FORMS: &str = "system-printf";

/// The mark of a program for Linux whose `printf` has to know `%lld` besides the plain ones.
pub const LONG_FORMS: &str = "long-printf";

/// What a program's `printf` has to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Forms {
    /// `%d`, `%s` and `%%`
    Plain,
    /// `%lld` as well
    Long,
    /// others, all of which Windows' own `_vsnprintf` makes as C does
    System,
    /// any
    Every,
}

/// What text `literals`, as the assembly has them, may have in them if they're formats. (Windows' own takes no notice of
/// the second `h` of `%hhd`.)
pub fn forms(literals: &[String]) -> Forms {
    let form = |text: &String| {
        let (mut most, mut left) = (Forms::Plain, text.as_str());
        while let Some(at) = left.find('%') {
            left = &left[at + 1..];
            if let Some(next) = left.strip_prefix(['d', 's', '%']) {
                left = next;
                continue;
            }
            if let Some(next) = left.strip_prefix("lld") {
                (most, left) = (most.max(Forms::Long), next);
                continue;
            }
            // (a sign that's no form is printed as it is: `%@`. But the text may end there, or go on in numbers)
            let form = left.trim_start_matches(|c: char| " +-#0123456789.*".contains(c));
            let sign = form.len() == left.len() && !form.starts_with(|c: char| c.is_ascii_alphabetic() || c == '"');
            most = most.max(if sign && !form.is_empty() { Forms::Plain } else if form.starts_with("hh") { Forms::Every } else { Forms::System });
        }
        most
    };
    literals.iter().map(form).max().unwrap_or(Forms::Plain)
}

/// Among the functions `lower` gives: the program gives C's `printf` a format that isn't written there. (No function
/// has such a name.)
pub const UNKNOWN_FORMAT: &str = "printf of an unknown format";

/// Among the functions `lower` gives: the program gives C's `printf` or `sprintf` a float.
pub const FLOATS: &str = "printf of a float";

/// What `lower` finds of those as it goes, on all its threads. (One program's: another may be compiled at the same time.)
#[derive(Default)]
pub struct Printed {
    pub unknown_format: std::sync::atomic::AtomicBool,
    pub floats: std::sync::atomic::AtomicBool,
}

impl Printed {
    /// The names for what was found.
    pub fn names(&self) -> impl Iterator<Item = String> {
        let found = |of: &std::sync::atomic::AtomicBool, name: &str| of.load(std::sync::atomic::Ordering::Relaxed).then(|| name.to_string());
        [found(&self.unknown_format, UNKNOWN_FORMAT), found(&self.floats, FLOATS)].into_iter().flatten()
    }
}

/// The DLL that has C function `name` in a program with this library.
pub fn dll_of(name: &str) -> Option<&'static str> {
    match name {
        _ if SYSTEM.contains(&name) || name == "_vsnprintf" => Some("ntdll.dll"),
        _ if CALLED.contains(&name) => Some("kernel32.dll"),
        _ => None,
    }
}

/// A piece of the library: its name, those it needs, its text.
type Piece = (&'static str, Vec<&'static str>, &'static str);

/// The pieces of `small_c.asm`, or `small_c_linux.asm`.
fn pieces(text: &'static str) -> Vec<Piece> {
    let piece = |piece: &'static str| {
        let (head, text) = piece.split_once('\n').expect("a line");
        let (name, needs) = head.split_once(':').expect("a name");
        (name, needs.split_whitespace().collect(), text)
    };
    text.split(";; ").skip(1).map(piece).collect()
}

/// The pieces of `all` that `wanted` are, and need.
fn with_needs<'a>(all: &'a [Piece], mut wanted: Vec<&'a str>) -> impl Iterator<Item = &'a Piece> {
    let mut at = 0;
    while at < wanted.len() {
        if let Some((_, needs, _)) = all.iter().find(|(name, ..)| *name == wanted[at]) {
            for need in needs {
                if !wanted.contains(need) {
                    wanted.push(need);
                }
            }
        }
        at += 1;
    }
    all.iter().filter(move |(name, ..)| wanted.contains(name))
}

/// Those of `functions` that aren't in `small_c_linux.asm`.
pub fn not_on_linux<'f>(functions: &[&'f str]) -> Vec<&'f str> {
    functions.iter().filter(|f| !LINUX.contains(f)).copied().collect()
}

/// The assembly of what a program for Linux that calls `functions` of C's library needs, as `text` for Windows.
fn linux_text(functions: &[&str], forms: Forms) -> Option<String> {
    if !functions.iter().all(|f| LINUX.contains(f)) {
        return None;
    }
    let all = pieces(include_str!("small_c_linux.asm"));
    let has = |f: &str| functions.contains(&f);
    let mut wanted: Vec<&str> = ["start", "code", "entry", "end"].into_iter().chain(functions.iter().copied()).collect();
    if has("atexit") {
        wanted.push("exit_ends");
    }
    if ["printf", "puts", "putchar"].iter().any(|f| has(f)) {
        wanted.push("exit_flush");
    }
    if has("printf") || has("sprintf") {
        wanted.push(match forms {
            Forms::Plain => "format_plain_spec",
            Forms::Long => "format_long_spec",
            Forms::System | Forms::Every => "format_whole_spec",
        });
    }
    Some(with_needs(&all, wanted).map(|(.., text)| *text).collect())
}

/// The object file of what a program for Linux that calls `functions` of C's library needs (see `linux_text`).
pub fn linux_object(functions: &[&str], forms: Forms) -> Option<Vec<u8>> {
    crate::assembler::assemble(&linux_text(functions, forms)?).ok()
}

/// The assembly of what a program that calls `functions` of C's library needs; None if that's another too.
/// (`putchar` is here as well.) `forms` is what `printf` has to know, `threads` whether the program starts any: one of
/// them at a time prints.
fn text(functions: &[&str], forms: Forms, threads: bool) -> Option<String> {
    let own = |f: &&str| OWN.contains(f) || *f == "putchar";
    if !functions.iter().all(|f| own(f) || SYSTEM.contains(f)) {
        return None;
    }
    let all = pieces(include_str!("small_c.asm"));
    let mut wanted: Vec<&str> = ["start", "code", "end"].into_iter().chain(functions.iter().copied().filter(|f| own(f))).collect();
    let has = |wanted: &[&str], name: &str| wanted.contains(&name);
    if has(&wanted, "exit") {
        wanted.push("exit_done");
        if has(&wanted, "atexit") {
            wanted.push("exit_ends");
        }
        if ["printf", "puts", "putchar", "fflush"].iter().any(|f| has(&wanted, f)) {
            wanted.extend(["exit_flush", "fflush"]);
        }
    }
    let prints = ["printf", "puts", "putchar"].iter().any(|f| has(&wanted, f));
    if threads && (prints || has(&wanted, "fflush")) {
        wanted.push("lock");
        if has(&wanted, "fflush") {
            wanted.extend(["fflush_lock", "fflush_unlock"]);
        }
        if prints {
            wanted.extend(["open_lock", "close_unlock"]);
        }
    }
    if has(&wanted, "printf") || has(&wanted, "puts") {
        wanted.extend(match forms {
            Forms::Plain => ["printf_text", "printf_plain_after", "printf_plain_spec"].as_slice(),
            // (only a program for Linux is said to have the first)
            Forms::Long | Forms::System => &["printf_text", "printf_plain_after", "printf_system_spec"],
            Forms::Every => &["printf_text", "printf_whole_limit", "printf_whole_after", "printf_whole_spec", "printf_whole_fill"],
        });
    }
    let mut s = String::new();
    for (name, _, text) in with_needs(&all, wanted) {
        for line in text.lines() {
            // (Windows' functions by their addresses: no jump to each from the program's own code)
            match line.trim_start().split_once(' ') {
                Some((how @ ("call" | "jmp"), f)) if CALLED.contains(&f) => s.push_str(&format!("    {how} qword ptr [__imp_{f}]")),
                _ => s.push_str(line),
            }
            s.push('\n');
        }
        if *name == "start" {
            s.extend(CALLED.iter().map(|f| format!("extrn __imp_{f}:qword\n")));
        }
    }
    Some(s)
}

/// The object file of what a program that calls `functions` of C's library needs (see `text`).
pub fn object(functions: &[&str], forms: Forms, threads: bool) -> Option<Vec<u8>> {
    crate::assembler::assemble(&text(functions, forms, threads)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part of it can be assembled, with what it needs and no more.
    #[test]
    fn each_function_is_whole() {
        for f in OWN.iter().chain(&["putchar"]) {
            for (forms, threads) in [Forms::Plain, Forms::System, Forms::Every].into_iter().flat_map(|f| [(f, false), (f, true)]) {
                let text = text(&[f, "exit"], forms, threads).expect("it has it");
                crate::assembler::assemble(&text).unwrap_or_else(|e| panic!("{f}, {forms:?}: {e:?}"));
            }
        }
        assert!(!text(&["malloc", "exit"], Forms::Every, true).unwrap().contains("printf proc"));
        assert!(text(&["malloc", "qsort"], Forms::Every, false).is_none());
        assert!(object(&["memcpy", "exit", "printf", "atexit"], Forms::Plain, false).is_some());
        // (a program with one thread has nothing for more)
        let calls = |threads| text(&["printf", "exit"], Forms::Plain, threads).unwrap().matches("call qword ptr [__imp_AcquireSRWLockExclusive]").count();
        assert_eq!((calls(false), calls(true)), (0, 2));
    }

    /// The same for Linux.
    #[test]
    fn each_function_is_whole_on_linux() {
        for f in LINUX {
            for forms in [Forms::Plain, Forms::Long, Forms::Every] {
                let text = linux_text(&[f], forms).expect("it has it");
                let object = crate::assembler::assemble(&text).unwrap_or_else(|e| panic!("{f}, {forms:?}: {e:?}"));
                crate::linker::link_linux(&[object, crate::assembler::assemble(".code\npublic main\nmain proc\n    ret\nmain endp\nend\n").unwrap()], None).unwrap_or_else(|e| panic!("{f}, {forms:?}: {e}"));
            }
        }
        assert!(linux_text(&["malloc", "qsort"], Forms::Every).is_none());
    }

    /// Programs compiled at the same time each get the library they need: one's floats aren't another's.
    #[test]
    fn programs_at_once_get_their_own() {
        use crate::backend::{Backend, Format, Target};
        let libraries = |source: &str| crate::compile_for(source, Backend::MASM32, Target::WINDOWS_X64, Format::Object).1;
        let programs = [
            // (a width among the values: C's own `printf` gets the format whole, and the float)
            ("fn main() { let x = 1.5; printf(\"%*d|%.1f\\n\", 6, 5, x); }", Some(WHOLE)),
            ("fn main() { let x = 5; printf(\"%5d\\n\", x); }", Some(EVERY_FORM)),
            ("fn main() { let x = 5; printf(\"%d\\n\", x); }", None),
        ];
        std::thread::scope(|threads| {
            for (source, wanted) in programs {
                for _ in 0..2 {
                    threads.spawn(move || {
                        for _ in 0..60 {
                            let had = libraries(source);
                            for library in [WHOLE, EVERY_FORM] {
                                assert_eq!(had.iter().any(|l| l == library), wanted == Some(library), "{source}: {had:?}");
                            }
                        }
                    });
                }
            }
        });
    }

    #[test]
    fn forms_are_told() {
        let of = |text: &str| forms(&["\"%d\"".to_string(), text.to_string()]);
        for (wanted, texts) in [
            (Forms::Plain, ["\"%d of %s: 100%%\",10", "\"\"", "\" .:-=+*#%@\"", "\"%%hhd\"", "\"%%%d\""]),
            (Forms::Long, ["\"%lld\"", "\"%d %lld%%\",10", "\"%lldd\"", "\"%@ %lld\"", "\"%s%lld%s\""]),
            (Forms::System, ["\"%5d\"", "\"%s%c\"", "\"%%%x\"", "\"%-*.3lld|\"", "\"%hd %zu\""]),
            (Forms::System, ["\"%\",10", "\"%\"", "\"%5@\"", "\"%5.\",10", "\"%@ %u\""]),
            (Forms::Every, ["\"%hhd\"", "\"%5d %02hhx\"", "\"%.*hhu\"", "\"%s%hhd\"", "\"%@%-3hhi\""]),
        ] {
            for text in texts {
                assert_eq!(of(text), wanted, "{text}");
            }
        }
    }
}
