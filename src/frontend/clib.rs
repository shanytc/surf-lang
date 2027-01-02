//! The C library's functions a program may call without declaring them: C99's and C11's standard
//! library, and the POSIX and Windows functions Surf's programs and runtime call. A function a
//! program calls must be its own, Surf's, or one of these, or the program doesn't compile
//! (`cannot find function`), on every target alike: it isn't left for the linker, or the
//! system loading the program, to find missing.

use crate::frontend::names::Name;
use super::lower::{CALL, CALL_CODE, FN_ADDRESS};
use super::{Expr, IRNode, PrintArg};
use crate::fast::{HashMap, HashSet};
use std::cell::RefCell;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

/// C99's and C11's standard library (`<stdio.h>`, `<stdlib.h>`, `<string.h>`, `<ctype.h>`,
/// `<math.h>`, `<time.h>`, `<signal.h>`, `<setjmp.h>`, `<locale.h>`, `<wchar.h>`, `<wctype.h>`,
/// `<threads.h>`), with `<math.h>`'s `float` and `long double` versions.
const STANDARD: &[&str] = &[
    // <stdio.h>
    "printf", "fprintf", "sprintf", "snprintf", "vprintf", "vfprintf", "vsprintf", "vsnprintf", "scanf", "fscanf", "sscanf", "vscanf", "vfscanf",
    "vsscanf", "fopen", "freopen", "fclose", "fflush", "fread", "fwrite", "fgetc", "getc", "getchar", "fgets", "gets", "fputc", "putc", "putchar",
    "fputs", "puts", "ungetc", "fseek", "ftell", "rewind", "fgetpos", "fsetpos", "clearerr", "feof", "ferror", "perror", "remove", "rename", "tmpfile",
    "tmpnam", "setbuf", "setvbuf",
    // <stdlib.h>
    "malloc", "calloc", "realloc", "free", "aligned_alloc", "abort", "exit", "atexit", "at_quick_exit", "quick_exit", "_Exit", "getenv", "system",
    "atoi", "atol", "atoll", "atof", "strtol", "strtoll", "strtoul", "strtoull", "strtod", "strtof", "strtold", "rand", "srand", "qsort", "bsearch",
    "abs", "labs", "llabs", "div", "ldiv", "lldiv", "mblen", "mbtowc", "wctomb", "mbstowcs", "wcstombs",
    // <string.h>
    "memcpy", "memmove", "memset", "memcmp", "memchr", "strcpy", "strncpy", "strcat", "strncat", "strcmp", "strncmp", "strcoll", "strxfrm", "strchr",
    "strrchr", "strspn", "strcspn", "strpbrk", "strstr", "strtok", "strlen", "strerror", "strdup", "strndup",
    // <ctype.h>
    "isalnum", "isalpha", "isblank", "iscntrl", "isdigit", "isgraph", "islower", "isprint", "ispunct", "isspace", "isupper", "isxdigit", "tolower",
    "toupper",
    // <time.h>
    "time", "clock", "difftime", "mktime", "gmtime", "localtime", "strftime", "asctime", "ctime", "timespec_get",
    // <signal.h>, <setjmp.h>, <locale.h>
    "signal", "raise", "setjmp", "longjmp", "setlocale", "localeconv",
    // <wchar.h>, <wctype.h>
    "wprintf", "fwprintf", "swprintf", "wscanf", "fwscanf", "swscanf", "fgetwc", "getwc", "getwchar", "fgetws", "fputwc", "putwc", "putwchar", "fputws",
    "ungetwc", "fwide", "wcslen", "wcscpy", "wcsncpy", "wcscat", "wcsncat", "wcscmp", "wcsncmp", "wcschr", "wcsrchr", "wcsstr", "wcstok", "wcstol",
    "wcstoul", "wcstod", "wmemcpy", "wmemmove", "wmemset", "wmemcmp", "wmemchr", "btowc", "wctob", "mbrtowc", "wcrtomb", "mbsrtowcs", "wcsrtombs",
    "iswalnum", "iswalpha", "iswblank", "iswcntrl", "iswdigit", "iswgraph", "iswlower", "iswprint", "iswpunct", "iswspace", "iswupper", "iswxdigit",
    "towlower", "towupper",
    // <threads.h>
    "thrd_create", "thrd_join", "thrd_detach", "thrd_exit", "thrd_sleep", "thrd_yield", "thrd_current", "thrd_equal", "mtx_init", "mtx_lock",
    "mtx_timedlock", "mtx_trylock", "mtx_unlock", "mtx_destroy", "cnd_init", "cnd_wait", "cnd_timedwait", "cnd_signal", "cnd_broadcast",
    "cnd_destroy", "call_once", "tss_create", "tss_get", "tss_set", "tss_delete",
];

/// `<math.h>`'s functions, each also with `f` (float) and `l` (long double) after its name.
const MATH: &[&str] = &[
    "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh", "exp", "exp2", "expm1", "log", "log10", "log2",
    "log1p", "logb", "ilogb", "pow", "sqrt", "cbrt", "hypot", "fabs", "ceil", "floor", "trunc", "round", "lround", "llround", "rint", "lrint", "llrint",
    "nearbyint", "fmod", "remainder", "remquo", "fmin", "fmax", "fdim", "fma", "frexp", "ldexp", "modf", "scalbn", "scalbln", "copysign", "nan",
    "nextafter", "nexttoward", "erf", "erfc", "tgamma", "lgamma",
];

/// The function of doubles that does what C's `name`, of floats (`sinf`) or long doubles (`sinl`, doubles here), does.
pub fn of_doubles(name: &str) -> Option<&'static str> {
    if name == "strtof" || name == "strtold" {
        return Some("strtod");
    }
    let plain = name.strip_suffix(['f', 'l'])?;
    MATH.iter().find(|n| **n == plain).copied()
}

/// Whether C's function `name` gives a pointer, to anything: memory, or what only C looks into (a file).
pub fn gives_pointer(name: &str) -> bool {
    matches!(
        name,
        "malloc" | "calloc" | "realloc" | "aligned_alloc" | "memcpy" | "memmove" | "memset" | "memchr" | "bsearch" | "fopen" | "freopen" | "tmpfile" | "gmtime" | "localtime" | "localeconv" | "signal" | "tss_get"
    )
}

/// Whether C's function `name` gives text, a pointer to its bytes.
pub fn gives_text(name: &str) -> bool {
    matches!(
        name,
        "getenv" | "fgets" | "gets" | "tmpnam" | "strcpy" | "strncpy" | "strcat" | "strncat" | "strchr" | "strrchr" | "strpbrk" | "strstr" | "strtok" | "strerror" | "strdup" | "strndup" | "setlocale" | "asctime" | "ctime"
    )
}

/// Whether C's function `name` writes where a pointer it's given points, or gives one to somewhere in there.
pub fn may_change(name: &str) -> bool {
    match name.as_bytes() {
        [b's', b't', b'r', ..] | [b'm', b'e', b'm', ..] | [b'w', b'c' | b'm', ..] => !matches!(name, "strlen" | "strcmp" | "strncmp" | "strcoll" | "strspn" | "strcspn" | "strerror" | "strtol" | "strtoll" | "strtoul" | "strtoull" | "strtod" | "strtof" | "memcmp"),
        [b'_', ..] => name.starts_with("_str") || name.starts_with("_mbs") || name.starts_with("_swab") || name.ends_with("toa") || name.starts_with("_sn") || name.starts_with("_vsn"),
        _ => matches!(
            name,
            "sprintf" | "snprintf" | "vsprintf" | "vsnprintf" | "swprintf" | "scanf" | "fscanf" | "sscanf" | "vscanf" | "vfscanf" | "vsscanf" | "fread" | "fgets" | "gets" | "setbuf" | "setvbuf" | "tmpnam" | "mbtowc" | "wctomb" | "mbstowcs" | "mbsrtowcs" | "mbrtowc" | "qsort" | "bsearch" | "read" | "itoa" | "ltoa" | "ultoa" | "swab"
        ),
    }
}

/// POSIX's and Windows' functions that Surf's programs (keys read without Enter, the time, threads)
/// and its runtime call.
const SYSTEM: &[&str] = &[
    // POSIX
    "read", "write", "open", "close", "lseek", "usleep", "sleep", "nanosleep", "getpid", "sysconf", "isatty", "fileno", "tcgetattr", "tcsetattr",
    "fcntl", "select", "poll", "ioctl", "gettimeofday", "clock_gettime", "sigaction", "sigemptyset", "sched_yield", "madvise", "pthread_create",
    "pthread_join", "pthread_detach", "pthread_exit", "pthread_self", "pthread_equal", "pthread_mutex_init", "pthread_mutex_lock",
    "pthread_mutex_trylock", "pthread_mutex_unlock", "pthread_mutex_destroy", "pthread_cond_init", "pthread_cond_wait", "pthread_cond_timedwait",
    "pthread_cond_signal", "pthread_cond_broadcast", "pthread_cond_destroy", "pthread_once", "pthread_key_create", "pthread_getspecific",
    "pthread_setspecific",
    // Windows' C library (`<conio.h>`, ...)
    "_vsnprintf", "_vscprintf", "_getch", "_kbhit", "getch", "kbhit", "_write", "_read", "_fileno", "_setmode", "_isatty",
    // Windows (kernel32)
    "GetStdHandle", "WriteFile", "ReadFile", "CreateFileA", "CloseHandle", "GetConsoleOutputCP", "SetConsoleOutputCP", "GetConsoleMode",
    "SetConsoleMode", "AddVectoredExceptionHandler", "Sleep", "GetTickCount", "GetTickCount64", "QueryPerformanceCounter",
    "QueryPerformanceFrequency", "CreateThread", "WaitForSingleObject", "ExitThread", "GetCurrentThreadId", "TryAcquireSRWLockExclusive",
    "AcquireSRWLockExclusive", "ReleaseSRWLockExclusive", "InitializeSRWLock", "SleepConditionVariableSRW", "WakeConditionVariable",
    "WakeAllConditionVariable", "InitializeConditionVariable", "GetActiveProcessorCount", "GetLastError", "ExitProcess", "GetCommandLineW",
    "WideCharToMultiByte",
];

/// Python's built-in functions, which Surf has for the values it says (`sorted` of a list, ...):
/// one given others is told so (`sorted(5)`), not that there's no such function.
pub const BUILT_INS: &[&str] = &[
    "abs", "all", "any", "bool", "chr", "dict", "divmod", "enumerate", "filter", "float", "frozenset", "hash", "input", "int", "iter",
    "len", "list", "map", "max", "min", "next", "ord", "pow", "print", "range", "reversed", "round", "set", "sorted", "str", "sum",
    "tuple", "zip",
];

/// C's functions that Surf's runtime and libraries call by name (see the test `whats_called_of_c_is_known`).
const CALLED: &[&str] = &[
    "AcquireSRWLockExclusive", "CloseHandle", "CreateThread", "ExitThread", "GetActiveProcessorCount", "GetCommandLineW", "GetCurrentThreadId",
    "GetStdHandle", "QueryPerformanceCounter", "ReleaseSRWLockExclusive", "Sleep", "SleepConditionVariableSRW", "TryAcquireSRWLockExclusive",
    "WaitForSingleObject", "WakeAllConditionVariable", "WakeConditionVariable", "WideCharToMultiByte", "WriteFile", "_vscprintf", "_vsnprintf", "abs",
    "acos", "atan2", "atexit", "calloc", "ceil", "clock_gettime", "cos", "exit", "exp", "fabs", "fflush", "floor", "fmod", "free", "getchar", "hypot",
    "log", "madvise", "malloc", "memcmp", "memcpy", "memmove", "memset", "modf", "pow", "printf", "pthread_cond_broadcast", "pthread_cond_destroy",
    "pthread_cond_init", "pthread_cond_signal", "pthread_cond_wait", "pthread_create", "pthread_detach", "pthread_join", "pthread_mutex_destroy",
    "pthread_mutex_init", "pthread_mutex_lock", "pthread_mutex_trylock", "pthread_mutex_unlock", "pthread_self", "realloc", "sched_yield", "sin",
    "sprintf", "sqrt", "strlen", "strtod", "sysconf", "time", "write",
];

/// What's after the name of a program's own function that has the name of one of those: the runtime's `write(2, text, n)` is
/// C's, whatever the program calls `write`. (No name has it in a program; what's shown is without it.)
pub const OWN: char = '\u{E000}';

/// The name a program's own function `name` has here, if it's another (see `OWN`).
pub fn own(name: &str) -> Option<Name> {
    CALLED.contains(&name).then(|| format!("{name}{OWN}")).map(Name::from)
}

/// The functions of the system's that a C program declares and calls, and what each gives (a 64-bit number as an address:
/// both come back whole). There's one program at a time.
static DECLARED: RwLock<Option<Arc<HashMap<Name, super::Type>>>> = RwLock::new(None);
/// Which of the programs so far that's of (0: of one that declares none).
static DECLARED_BY: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// They, as this thread has them, and which program's: they're asked for wherever a function is called, and a lock that all
    /// threads take is handed from one to the next each time, if only to read.
    static HERE: RefCell<(usize, Arc<HashMap<Name, super::Type>>)> = RefCell::default();
}
/// The functions of a C program's own that it wants called, never put in place of their calls.
static APART: RwLock<Option<HashSet<Name>>> = RwLock::new(None);

/// The program declares these functions of the system's (none, for one that isn't C's), and keeps these of its own `apart`.
pub fn declare(functions: Vec<(Name, super::Type)>, apart: HashSet<Name>) {
    *APART.write().unwrap() = Some(apart).filter(|apart| !apart.is_empty());
    static PROGRAMS: AtomicUsize = AtomicUsize::new(1);
    let by = if functions.is_empty() { 0 } else { PROGRAMS.fetch_add(1, Ordering::Relaxed) };
    *DECLARED.write().unwrap() = Some(Arc::new(functions.into_iter().collect()));
    DECLARED_BY.store(by, Ordering::Release);
}

/// The program's functions that stay functions, whatever their size: it says so (`__attribute__((noinline))`).
pub fn apart() -> HashSet<Name> {
    APART.read().unwrap().clone().unwrap_or_default()
}

/// `what` of what the function of the system's `name` gives, if the program declares it.
pub fn declared<R>(name: &str, what: impl FnOnce(&super::Type) -> R) -> Option<R> {
    let by = DECLARED_BY.load(Ordering::Acquire);
    if by == 0 {
        return None;
    }
    HERE.with_borrow_mut(|(whose, declared)| {
        if *whose != by {
            (*whose, *declared) = (by, DECLARED.read().unwrap().clone().unwrap_or_default());
        }
        declared.get(name).map(what)
    })
}

/// Whether `name` is a function of the C library a program may call without declaring it.
pub fn known(name: &str) -> bool {
    STANDARD.contains(&name)
        || declared(name, |_| ()).is_some()
        || SYSTEM.contains(&name)
        || MATH.contains(&name)
        || [name.strip_suffix('f'), name.strip_suffix('l')].into_iter().flatten().any(|n| MATH.contains(&n))
}

/// Whether Windows' C library (`msvcrt.dll`) lacks C's or POSIX's function `name`, by that name and by any other (see
/// `common::c_function`), and Surf has none of its own: what only the systems with a C99 library, or with POSIX, have.
pub fn missing_on_windows(name: &str) -> bool {
    const C: &[&str] = &[
        "vscanf", "vfscanf", "vsscanf", "aligned_alloc", "at_quick_exit", "quick_exit", "strtof", "strtold", "lldiv", "strndup", "isblank", "timespec_get",
        "fwide", "wmemcpy", "wmemmove", "wmemset", "wmemcmp", "wmemchr", "iswblank", "call_once", "ilogb", "lround", "llround", "lrint", "llrint", "remquo",
        "scalbn", "scalbln", "nan", "nexttoward", "erf", "erfc", "tgamma", "lgamma",
    ];
    const POSIX: &[&str] = &[
        "usleep", "sleep", "nanosleep", "sysconf", "tcgetattr", "tcsetattr", "fcntl", "select", "poll", "ioctl", "gettimeofday", "clock_gettime",
        "sigaction", "sigemptyset", "sched_yield", "madvise",
    ];
    C.contains(&name) || POSIX.contains(&name) || ["thrd_", "mtx_", "cnd_", "tss_", "pthread_"].iter().any(|p| name.starts_with(p))
}

/// The functions program `nodes` (lowered) calls that Windows' C library lacks (see `missing_on_windows`).
pub fn missing(nodes: &[IRNode], functions: &HashMap<Name, (Vec<(Name, super::Type)>, super::Type)>) -> Vec<Name> {
    called(nodes, &|name| !name.starts_with("__sf_") && !functions.contains_key(name) && missing_on_windows(name))
}

/// Whether function `name`, which a lowered program calls, is neither among `functions` (its own and Surf's) nor the C
/// library's (see `known`).
pub fn unknown(name: &str, functions: &HashMap<Name, (Vec<(Name, super::Type)>, super::Type)>) -> bool {
    name != CALL && name != CALL_CODE && name != FN_ADDRESS && !name.starts_with("__sf_") && !functions.contains_key(name) && !super::runtime::typed_builtin(name) && !known(name)
}

/// The functions program `nodes` calls whose name `wanted` holds of, each once, in the order they're first called.
fn called(nodes: &[IRNode], wanted: &(dyn Fn(&str) -> bool + Sync)) -> Vec<Name> {
    fn expr(e: &Expr, functions: &dyn Fn(&str) -> bool, found: &mut Vec<Name>) {
        if let Expr::Call { name, .. } = e {
            call(name, functions, found);
        }
        for c in super::optimize::children(e) {
            expr(c, functions, found);
        }
    }
    fn call(name: &Name, functions: &dyn Fn(&str) -> bool, found: &mut Vec<Name>) {
        if functions(name) && !found.contains(name) {
            found.push(name.clone());
        }
    }
    fn stmt(n: &IRNode, functions: &dyn Fn(&str) -> bool, found: &mut Vec<Name>) {
        match n {
            IRNode::Assign { value, .. } | IRNode::Return(Some(value)) | IRNode::Eval(value) => expr(value, functions, found),
            IRNode::Print { args, .. } => {
                for a in args {
                    if let PrintArg::Expr(e) = a {
                        expr(e, functions, found);
                    }
                }
            }
            IRNode::Store { dst, value } => {
                expr(dst, functions, found);
                expr(value, functions, found);
            }
            IRNode::Call { name, args } => {
                call(name, functions, found);
                args.iter().for_each(|a| expr(a, functions, found));
            }
            IRNode::If { cond, then_branch, else_branch } => {
                expr(cond, functions, found);
                for n in then_branch.iter().chain(else_branch.iter().flatten()) {
                    stmt(n, functions, found);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    expr(cond, functions, found);
                }
                for n in body.iter().chain(step) {
                    stmt(n, functions, found);
                }
            }
            IRNode::Function { body, .. } => {
                for n in body {
                    stmt(n, functions, found);
                }
            }
            IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => {}
        }
    }
    let parts = crate::fast::parts(nodes, |part| {
        let mut found = Vec::new();
        part.iter().for_each(|n| stmt(n, wanted, &mut found));
        found
    });
    let mut found: Vec<Name> = Vec::new();
    for name in parts.into_iter().flatten() {
        if !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The functions of C's that the runtime and the libraries call are those in `CALLED`, and none of the libraries' own
    /// has the name of one.
    #[test]
    fn whats_called_of_c_is_known() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("frontend");
        let mut found = std::collections::BTreeSet::new();
        for file in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).filter(|f| f.extension().is_some_and(|e| e == "sf")) {
            let text = std::fs::read_to_string(&file).unwrap();
            for line in text.lines() {
                // (not what's in a text)
                let line: String = line.split("//").next().unwrap().split('"').step_by(2).collect::<Vec<_>>().join("\"\"");
                if let Some(rest) = line.strip_prefix("fn ") {
                    let name = rest.split(['(', '<']).next().unwrap();
                    assert!(!CALLED.contains(&name), "{name} in {}", file.display());
                }
                for (at, _) in line.match_indices('(') {
                    let before = &line[..at];
                    let start = before.rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |i| i + 1);
                    if known(&before[start..]) && !before[..start].ends_with('.') && !before[..start].ends_with("fn ") {
                        found.insert(before[start..].to_string());
                    }
                }
            }
        }
        let missing: Vec<&String> = found.iter().filter(|name| !CALLED.contains(&name.as_str())).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
