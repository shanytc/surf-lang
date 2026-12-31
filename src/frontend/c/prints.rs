//! C's `printf` and its kin on Windows, whose own print some things in their own way: `1e-005`, `1.#INF`, no `%zu`, no
//! `snprintf` that ends its text. A format the system prints as C says goes to it as it is; one of `printf`'s with floats
//! is printed as Surf's `printf` prints them; and what neither does is done by functions of Surf's own, written in C
//! (`include/printf.c`), which are read with the programs that need them.

use super::types::{Ty, INT};
use super::value::{bytes, cast, int, E, V};
use super::{Reader, R};
use crate::frontend::clib;
use crate::frontend::names::Name;
use crate::frontend::{format, Expr, IRNode, Literal, PrintArg, Type};

/// The functions for what the system's don't do, as C.
pub const FORMATTER: &str = include_str!("include/printf.c");

/// The function there that does what `name` of C's does; None: the system's is the one.
pub fn own_kin(name: &str) -> Option<&'static str> {
    Some(match name {
        "printf" | "vprintf" => "__surf_printf",
        "fprintf" | "vfprintf" => "__surf_fprintf",
        "sprintf" | "vsprintf" => "__surf_sprintf",
        "snprintf" | "vsnprintf" => "__surf_snprintf",
        _ => return None,
    })
}

/// A conversion of a format: `%-8.3lf`.
struct Conversion {
    /// where its size (`ll`) is in the text
    size: std::ops::Range<usize>,
    letter: u8,
    /// `*`, or C's flag that's a space
    star: bool,
    space: bool,
}

fn conversions(text: &str) -> Vec<Conversion> {
    let text = text.as_bytes();
    let (mut found, mut i) = (Vec::new(), 0);
    while i < text.len() {
        i += 1;
        if text[i - 1] != b'%' {
            continue;
        }
        let start = i;
        while text.get(i).is_some_and(|c| b"-+ #0123456789.*".contains(c)) {
            i += 1;
        }
        let layout = &text[start..i];
        let from = i;
        while text.get(i).is_some_and(|c| b"hlzjtL".contains(c)) {
            i += 1;
        }
        if text[i..].starts_with(b"I64") || text[i..].starts_with(b"I32") {
            i += 3;
        }
        found.push(Conversion { size: from..i, letter: text.get(i).copied().unwrap_or(0), star: layout.contains(&b'*'), space: layout.contains(&b' ') });
        i += 1;
    }
    found
}

/// `text` as Windows' functions print it as C says, if they do.
fn for_windows(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    for c in conversions(text) {
        if !b"diouxXcsp%".contains(&c.letter) {
            return None;
        }
        out.push_str(&text[done..c.size.start]);
        out.push_str(match &text[c.size.clone()] {
            size @ ("" | "h" | "l" | "ll" | "I64" | "I32") => size,
            // (64 bits, all of them)
            "z" | "j" | "t" => "ll",
            _ => return None,
        });
        done = c.size.end;
    }
    out.push_str(&text[done..]);
    Some(out)
}

impl Reader<'_> {
    /// The call of `name`, one of `printf`'s kin, with the arguments it names and the rest; or them back, if it's just a call
    /// like others.
    pub fn print_call(&mut self, name: &str, args: &mut Vec<Expr>, rest: &mut Vec<E>, at: u32) -> R<Option<E>> {
        if !self.windows {
            return Ok(None);
        }
        let Some(own) = own_kin(name) else { return Ok(None) };
        let listed = name.starts_with('v');
        if !listed && let Some(Expr::Literal(Literal::String(text))) = args.last() {
            let text = *text;
            if name != "snprintf"
                && let Some(format) = for_windows(&text)
            {
                *args.last_mut().expect("a format") = Expr::Literal(Literal::String(format.into()));
                return Ok(None);
            }
            if name == "printf"
                && self.ends_here()
                && let Some(values) = self.shown(&text, rest)
            {
                let mut all = vec![PrintArg::Literal(Literal::String(text))];
                all.extend(values.into_iter().map(PrintArg::Expr));
                self.put(IRNode::Print { args: all, newline: false });
                return Ok(Some(self.e(V::Int(0), INT, at)));
            }
        }
        if !listed {
            let rest = std::mem::take(rest);
            let slots = if rest.is_empty() { cast(int(0), bytes()) } else { self.slots(rest) };
            args.push(slots);
        }
        self.formatter = true;
        let call = Expr::Call { name: Name::from(format!("{own}{}", clib::OWN)), args: std::mem::take(args) };
        Ok(Some(self.e(V::Val(call), INT, at)))
    }

    /// The values `rest` as Surf's `printf` takes them for format `text`, if it prints that as C does.
    fn shown(&mut self, text: &str, rest: &[E]) -> Option<Vec<Expr>> {
        let found: Vec<Conversion> = conversions(text).into_iter().filter(|c| c.letter != b'%').collect();
        // (`{}` is a place for a value in Surf's)
        if found.len() != rest.len() || text.contains("{}") || text.contains("{:") || !format::all_known(text) {
            return None;
        }
        let fits = |c: &Conversion, ty: Ty| {
            !c.star
                && !c.space
                && match c.letter {
                    b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => self.types.is_float(ty),
                    b's' => c.size.is_empty() && self.types.is_pointer(ty),
                    b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => self.types.is_integer(ty),
                    _ => false,
                }
        };
        if !found.iter().zip(rest).all(|(c, e)| fits(c, e.ty)) {
            return None;
        }
        let long = found.iter().map(|c| !matches!(&text[c.size.clone()], "" | "l")).collect::<Vec<_>>();
        Some(
            rest.iter()
                .zip(found)
                .zip(long)
                .map(|((e, c), long)| {
                    if let V::Ptr(super::value::Addr { base: super::value::Base::Text(_), off: 0 }) = &e.v {
                        return self.passed(e);
                    }
                    let value = self.value(e);
                    match c.letter {
                        b's' => cast(value, bytes()),
                        b'd' | b'i' => cast(value, if long { Type::I64 } else { Type::Int }),
                        b'u' | b'x' | b'X' | b'o' => cast(value, if long { Type::U64 } else { Type::U32 }),
                        _ => value,
                    }
                })
                .collect(),
        )
    }
}
