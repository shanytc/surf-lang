//! The part of C's library that Surf's own programs use, written for them (`small_c.asm`): 64-bit programs for
//! Windows that use no other function of it get this, and don't load `msvcrt.dll`, which takes 0.4 MB of memory and
//! 0.4 ms in every program, before it does anything. Functions that go over bytes come from `ntdll.dll` then, which
//! every process has. (See `linker::link`, which puts it in.)

/// The functions written in `small_c.asm`.
const OWN: [&str; 9] = ["malloc", "calloc", "realloc", "free", "atexit", "exit", "fflush", "puts", "printf"];

/// The functions that `ntdll.dll` has as `msvcrt.dll` does. (Its `sprintf` knows no floats: see `WHOLE`.)
const SYSTEM: [&str; 16] = [
    "memcpy", "memmove", "memset", "memcmp", "strlen", "sprintf", "strcmp", "strncmp", "strcpy", "strcat", "strncpy", "strchr", "strrchr", "strstr", "abs", "labs",
];

/// Windows' functions that `small_c.asm` calls.
const CALLED: [&str; 8] = ["GetProcessHeap", "HeapAlloc", "HeapReAlloc", "HeapFree", "GetStdHandle", "GetConsoleMode", "WriteFile", "ExitProcess"];

/// Among a program's libraries: it has to have C's library whole. (It gives `printf` a float, or it's made to be
/// small: the functions here take some bytes.)
pub const WHOLE: &str = "whole-c";

/// Among a program's libraries: its `printf` has to know more than `%d`, `%s` and `%%`.
pub const EVERY_FORM: &str = "whole-printf";

/// Whether text `literals`, as the assembly has them, may be formats with more than `%d`, `%s` and `%%`.
pub fn other_forms(literals: &[String]) -> bool {
    literals.iter().any(|text| {
        let mut bytes = text.bytes();
        while let Some(b) = bytes.next() {
            if b == b'%' && !matches!(bytes.next(), Some(b'd' | b's' | b'%')) {
                return true;
            }
        }
        false
    })
}

/// Whether the program gives C's `printf` a format that isn't written there (set by `lower`).
pub static UNKNOWN_FORMAT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the program gives C's `printf` or `sprintf` a float (set by `lower`).
pub static FLOATS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The DLL that has C function `name` in a program with this library.
pub fn dll_of(name: &str) -> Option<&'static str> {
    match name {
        _ if SYSTEM.contains(&name) => Some("ntdll.dll"),
        _ if CALLED.contains(&name) => Some("kernel32.dll"),
        _ => None,
    }
}

/// The assembly of what a program that calls `functions` of C's library needs; None if that's another too.
/// (`putchar` is here as well.) `every_form` is whether `printf` has to know every one.
fn text(functions: &[&str], every_form: bool) -> Option<String> {
    let own = |f: &&str| OWN.contains(f) || *f == "putchar";
    if !functions.iter().all(|f| own(f) || SYSTEM.contains(f)) {
        return None;
    }
    // (the pieces of `small_c.asm`: a name, those it needs, its text)
    let all: Vec<(&str, Vec<&str>, &str)> = include_str!("small_c.asm")
        .split(";; ")
        .skip(1)
        .map(|piece| {
            let (head, text) = piece.split_once('\n').expect("a line");
            let (name, needs) = head.split_once(':').expect("a name");
            (name, needs.split_whitespace().collect(), text)
        })
        .collect();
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
    if has(&wanted, "printf") {
        wanted.push("printf_text");
        wanted.extend(if every_form { ["printf_whole_limit", "printf_whole_after", "printf_whole_spec", "printf_whole_fill"].as_slice() } else { &["printf_plain_after", "printf_plain_spec"] });
    }
    let mut s = String::new();
    for (name, _, text) in all.iter().filter(|(name, ..)| wanted.contains(name)) {
        s.push_str(text);
        if *name == "start" {
            s.extend(CALLED.iter().map(|f| format!("extrn {f}:proc\n")));
        }
    }
    Some(s)
}

/// The object file of what a program that calls `functions` of C's library needs (see `text`).
pub fn object(functions: &[&str], every_form: bool) -> Option<Vec<u8>> {
    crate::assembler::assemble(&text(functions, every_form)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part of it can be assembled, with what it needs and no more.
    #[test]
    fn each_function_is_whole() {
        for f in OWN.iter().chain(&["putchar"]) {
            for every_form in [false, true] {
                let text = text(&[f, "exit"], every_form).expect("it has it");
                crate::assembler::assemble(&text).unwrap_or_else(|e| panic!("{f}: {e:?}"));
            }
        }
        assert!(!text(&["malloc", "exit"], true).unwrap().contains("printf"));
        assert!(text(&["malloc", "qsort"], true).is_none());
        assert!(object(&["memcpy", "exit", "printf", "atexit"], false).is_some());
    }

    #[test]
    fn forms_are_told() {
        let forms = |text: &str| other_forms(&[text.to_string()]);
        assert!(!forms("\"%d of %s: 100%%\",10"));
        for text in ["\"%5d\"", "\"%\",10", "\"%s%c\"", "\"%%%x\"", "\"%"] {
            assert!(forms(text), "{text}");
        }
    }
}
