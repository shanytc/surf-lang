//! C's `printf` and its kin on Windows, whose own print some things in their own way: `1e-005`, `1.#INF`, no `%zu`, no
//! `snprintf` that ends its text. A format the system prints as C says goes to it as it is; one of `printf`'s with floats
//! is printed as Surf's `printf` prints them; and what neither does is done by functions of Surf's own, written in C
//! (`include/printf.c`), which are read with the programs that need them.

use super::types::*;
use super::value::{binary, bytes, cast, int, read_back, var, written, E, V};
use super::{Reader, R};
use crate::frontend::clib;
use crate::frontend::names::Name;
use crate::frontend::{format, Expr, IRNode, Literal, PrintArg, Token, Type};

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

/// The functions a call whose format is known is made of, as C.
pub const PIECES: &str = include_str!("include/pieces.c");

/// Which of those a program needs (`Reader::formatter`).
pub const WHOLE: u8 = 1;
pub const IN_PIECES: u8 = 2;

/// A conversion of a format: `%-8.3lf`.
struct Conversion {
    /// where it is in the text, with its `%`, and what's between that and its size
    whole: std::ops::Range<usize>,
    layout: std::ops::Range<usize>,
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
        found.push(Conversion {
            whole: start - 1..(i + 1).min(text.len()),
            layout: start..from,
            size: from..i,
            letter: text.get(i).copied().unwrap_or(0),
            star: layout.contains(&b'*'),
            space: layout.contains(&b' '),
        });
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
            // (for the shorter code only where it's the alternative to functions for any format)
            if (matches!(name, "sprintf") && !self.small || name == "snprintf")
                && let Some(e) = self.in_pieces(&text, name == "snprintf", args, rest, at)?
            {
                return Ok(Some(e));
            }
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
        self.formatter |= WHOLE;
        let call = Expr::Call { name: Name::from(format!("{own}{}", clib::OWN)), args: std::mem::take(args) };
        Ok(Some(self.e(V::Val(call), INT, at)))
    }

    /// `sprintf` or (`bounded`) `snprintf` with format `text`, the text written piece by piece (`include/pieces.c`), if it has
    /// nothing those don't do.
    fn in_pieces(&mut self, text: &str, bounded: bool, args: &[Expr], rest: &[E], at: u32) -> R<Option<E>> {
        let found = conversions(text);
        let mut given = rest.iter();
        for c in &found {
            if c.letter == b'%' {
                if c.whole.len() != 2 {
                    return Ok(None);
                }
                continue;
            }
            // (after the flags a width, a `.` and a precision, each a number, `*` or nothing)
            let sizes = text[c.layout.clone()].trim_start_matches(|c| "-+ #0".contains(c));
            let known = |size: &str| size == "*" || size.bytes().all(|b| b.is_ascii_digit());
            if !known(sizes.split('.').next().unwrap_or("")) || !sizes.split_once('.').is_none_or(|(_, p)| known(p)) {
                return Ok(None);
            }
            for _ in text[c.layout.clone()].bytes().filter(|b| *b == b'*') {
                if !given.next().is_some_and(|e| self.types.is_integer(e.ty)) {
                    return Ok(None);
                }
            }
            let Some(e) = given.next() else { return Ok(None) };
            let size = &text[c.size.clone()];
            let fits = match c.letter {
                b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => matches!(size, "" | "l") && self.types.is_float(e.ty),
                b's' => size.is_empty() && self.types.is_pointer(e.ty),
                b'p' => size.is_empty() && self.types.is_pointer(e.ty),
                b'c' => size.is_empty() && self.types.is_integer(e.ty),
                b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => size != "L" && self.types.is_integer(e.ty),
                _ => false,
            };
            if !fits {
                return Ok(None);
            }
        }
        if given.next().is_some() {
            return Ok(None);
        }
        self.formatter |= IN_PIECES;
        // (what's given is read before anything is written: it may be what's written over)
        let rest: Vec<E> = rest.iter().map(|e| self.kept(e.clone())).collect();
        let mut given = rest.into_iter();
        let variable = |of: &mut Self, value: Expr| {
            let name = of.temp(bytes());
            of.put(IRNode::Assign { name, value: cast(value, bytes()) });
            name
        };
        let start = variable(self, args[0].clone());
        let (room, end) = if bounded {
            let room = self.temp(Type::I64);
            self.put(IRNode::Assign { name: room, value: cast(args[1].clone(), Type::I64) });
            // (the place for the 0: the last there's room for)
            let some = binary(var(room), Token::BangEqual, cast(int(0), Type::I64));
            let end = binary(binary(var(start), Token::Plus, var(room)), Token::Minus, cast(some, Type::I64));
            (var(room), variable(self, end))
        } else {
            (cast(int(1), Type::I64), variable(self, binary(var(start), Token::Plus, int(0x7fff_ffff))))
        };
        let next = variable(self, var(start));
        let add = |of: &mut Self, name: &str, more: Vec<Expr>| {
            let mut args = vec![var(next), var(end)];
            args.extend(more);
            let value = Expr::Call { name: Name::from(format!("__surf_add{name}{}", clib::OWN)), args };
            of.put(IRNode::Assign { name: next, value });
        };
        // (text between them, `%%` in it as `%`)
        let mut plain: Vec<u8> = Vec::new();
        let mut done = 0;
        let put = |of: &mut Self, plain: &mut Vec<u8>| {
            let n = plain.len() as i64;
            if n == 1 {
                add(of, "_char", vec![int(i64::from(plain[0]))]);
            } else if n > 1 {
                plain.push(0);
                let text = written(plain).expect("a text with no 0 in it");
                add(of, "", vec![Expr::Literal(Literal::String(text)), cast(int(n), Type::I64)]);
            }
            plain.clear();
        };
        for c in found {
            plain.extend(read_back(&text[done..c.whole.start]));
            done = c.whole.end;
            if c.letter == b'%' {
                plain.push(b'%');
                continue;
            }
            put(self, &mut plain);
            let layout = &text[c.layout.clone()];
            let flags_end = layout.find(|c: char| !"-+ #0".contains(c)).unwrap_or(layout.len());
            let how = layout[..flags_end].bytes().fold(0, |how, c| how | [(b'-', 1), (b'+', 2), (b' ', 4), (b'#', 8), (b'0', 16)].iter().find(|f| f.0 == c).map_or(0, |f| f.1));
            let (width, precision) = layout[flags_end..].split_once('.').map_or((&layout[flags_end..], None), |(w, p)| (w, Some(p)));
            let mut number = |of: &mut Self, text: &str| match text {
                "" => int(0),
                "*" => {
                    let e = given.next().expect("a width");
                    let e = of.converted(e, INT);
                    of.value(&e)
                }
                _ => int(text.parse::<i64>().unwrap_or(0).min(0x7fff_ffff)),
            };
            let wide = !width.is_empty();
            let width = number(self, width);
            let exact = precision.map(|p| number(self, p));
            let e = given.next().expect("a value");
            let plainly = how == 0 && !wide && exact.is_none();
            let precision = exact.unwrap_or(int(-1));
            match c.letter {
                b's' => {
                    let value = cast(self.passed(&e), bytes());
                    if plainly { add(self, "_text", vec![value]) } else { add(self, "_part", vec![value, int(how), width, precision]) }
                }
                b'c' => {
                    let e = self.converted(e, INT);
                    let value = self.value(&e);
                    if plainly { add(self, "_char", vec![value]) } else { add(self, "_letter", vec![value, int(how), width]) }
                }
                b'p' => {
                    let value = cast(self.passed(&e), Type::I64);
                    add(self, "_whole", vec![value, int(i64::from(b'X')), int(how & !8), width, int(16)]);
                }
                b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                    let e = self.converted(e, DOUBLE);
                    let value = self.value(&e);
                    add(self, "_float", vec![value, int(i64::from(c.letter)), int(how), width, precision]);
                }
                letter => {
                    let signed = matches!(letter, b'd' | b'i');
                    let as_given = match (&text[c.size.clone()], signed) {
                        ("hh", true) => SCHAR,
                        ("hh", false) => UCHAR,
                        ("h", true) => SHORT,
                        ("h", false) => USHORT,
                        ("l", true) => LONG,
                        ("l", false) => ULONG,
                        ("" | "I32", true) => INT,
                        ("" | "I32", false) => UINT,
                        (_, true) => LLONG,
                        (_, false) => ULLONG,
                    };
                    let e = self.converted(e, as_given);
                    if plainly && (signed || letter == b'u') {
                        let (name, ty) = if !signed {
                            ("_unsigned", ULLONG)
                        } else if self.types.size(as_given) == Some(8) {
                            ("_long", LLONG)
                        } else {
                            ("_int", INT)
                        };
                        let e = self.converted(e, ty);
                        let value = self.value(&e);
                        add(self, name, vec![value]);
                    } else {
                        let e = self.converted(e, if signed { LLONG } else { ULLONG });
                        let value = self.value(&e);
                        let letter = if signed { b'd' } else { letter };
                        add(self, "_whole", vec![value, int(i64::from(letter)), int(how), width, precision]);
                    }
                }
            }
        }
        plain.extend(read_back(&text[done..]));
        put(self, &mut plain);
        let call = Expr::Call { name: Name::from(format!("__surf_add_end{}", clib::OWN)), args: vec![var(next), var(end), var(start), room] };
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
