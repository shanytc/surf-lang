//! The C library's functions a program may call without declaring them: C99's and C11's standard
//! library, and the POSIX and Windows functions Surf's programs and runtime call. A function a
//! program calls must be its own, Surf's, or one of these, or the program doesn't compile
//! (`cannot find function`), on every target alike: it isn't left for the linker, or the
//! system loading the program, to find missing.

use super::lower::{CALL, FN_ADDRESS};
use super::{Expr, IRNode, PrintArg};
use crate::fast::HashMap;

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

/// POSIX's and Windows' functions that Surf's programs (keys read without Enter, the time, threads)
/// and its runtime call.
const SYSTEM: &[&str] = &[
    // POSIX
    "read", "write", "open", "close", "lseek", "usleep", "sleep", "nanosleep", "getpid", "sysconf", "isatty", "fileno", "tcgetattr", "tcsetattr",
    "fcntl", "select", "poll", "ioctl", "gettimeofday", "clock_gettime", "sigaction", "sigemptyset", "sched_yield", "pthread_create",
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

/// Whether `name` is a function of the C library a program may call without declaring it.
pub fn known(name: &str) -> bool {
    STANDARD.contains(&name)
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
        "sigaction", "sigemptyset", "sched_yield",
    ];
    C.contains(&name) || POSIX.contains(&name) || ["thrd_", "mtx_", "cnd_", "tss_", "pthread_"].iter().any(|p| name.starts_with(p))
}

/// The functions program `nodes` (lowered) calls that Windows' C library lacks (see `missing_on_windows`).
pub fn missing(nodes: &[IRNode], functions: &HashMap<String, (Vec<(String, super::Type)>, super::Type)>) -> Vec<String> {
    called(nodes, &|name| !name.starts_with("__sf_") && !functions.contains_key(name) && missing_on_windows(name))
}

/// The functions lowered program `nodes` calls that are neither among `functions` (its own and
/// Surf's) nor the C library's (see `known`), each once, in the order they're first called.
pub fn unknown(nodes: &[IRNode], functions: &HashMap<String, (Vec<(String, super::Type)>, super::Type)>) -> Vec<String> {
    called(nodes, &|name| {
        name != CALL && name != FN_ADDRESS && !name.starts_with("__sf_") && !functions.contains_key(name) && !super::runtime::typed_builtin(name) && !known(name)
    })
}

/// The functions program `nodes` calls whose name `wanted` holds of, each once, in the order they're first called.
fn called(nodes: &[IRNode], wanted: &(dyn Fn(&str) -> bool + Sync)) -> Vec<String> {
    fn expr(e: &Expr, functions: &dyn Fn(&str) -> bool, found: &mut Vec<String>) {
        if let Expr::Call { name, .. } = e
            && functions(name)
            && !found.contains(name)
        {
            found.push(name.clone());
        }
        for c in super::optimize::children(e) {
            expr(c, functions, found);
        }
    }
    fn stmt(n: &IRNode, functions: &dyn Fn(&str) -> bool, found: &mut Vec<String>) {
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
            IRNode::Call { name, args } => expr(&Expr::Call { name: name.clone(), args: args.clone() }, functions, found),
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
    let mut found: Vec<String> = Vec::new();
    for name in parts.into_iter().flatten() {
        if !found.contains(&name) {
            found.push(name);
        }
    }
    found
}
