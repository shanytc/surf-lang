//! `print`'s format strings, in Rust and Python's style or C's.
//!
//! - `{}` placeholders: `{}`, `{:8}` (8 wide), `{:.2}` (2 decimals), `{:8.2}`, Python's
//!   `{:.2f}`, and Rust's `{:?}` (strings and characters in quotes); `{{` and `}}` are braces.
//! - `%` conversions, as printf takes them: `%d`, `%5d`, `%-8s`, `%.2f`, `%e`, `%g`, `%x`, `%c`,
//!   ...; `%%` is a percent sign.
//!
//! A format with any `{}`-style placeholder is read the first way, else one with `%` the second;
//! any other text is printed as it is, followed by the values.

/// A piece of a format: text, or a place for the next value.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Text(String),
    Hole(Hole),
}

/// A place for a value, with how it's laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    /// `%` (C) rather than `{}` (Rust, Python)
    pub percent: bool,
    /// C's flags: `-` (left-aligned), `+`, `0`, `#`
    pub flags: String,
    pub width: Option<usize>,
    /// digits after the point (`{:.2}`, `%.2f`)
    pub precision: Option<usize>,
    /// C's conversion letter (`d`, `s`, `f`, ...); for `{}`, `f` if written (`{:.2f}`), or `?`
    /// for Rust's `{:?}`
    pub conversion: Option<char>,
}

/// The pieces of `template` (the text of a string literal, escapes still as written).
pub fn parse(template: &str) -> Vec<Piece> {
    parse_as(template, template.contains("{}") || template.contains("{:"))
}

/// The pieces of a template that's known to be written with `{}` placeholders (a string put
/// together from pieces: `f"..."`, `format!`), even if it has none (`{{` is still a brace).
pub fn parse_braces(template: &str) -> Vec<Piece> {
    parse_as(template, true)
}

fn parse_as(template: &str, braces: bool) -> Vec<Piece> {
    let chars: Vec<char> = template.chars().collect();
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let hole = if braces { brace_hole(&chars, i) } else if c == '%' { percent_hole(&chars, i) } else { None };
        match hole {
            Some((hole, next)) => {
                if !text.is_empty() {
                    pieces.push(Piece::Text(std::mem::take(&mut text)));
                }
                pieces.push(Piece::Hole(hole));
                i = next;
            }
            None => {
                // `{{`, `}}` and `%%` are the characters themselves
                let doubled = (braces && (c == '{' || c == '}')) || (!braces && c == '%');
                if doubled && chars.get(i + 1) == Some(&c) {
                    i += 1;
                }
                text.push(c);
                i += 1;
            }
        }
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    pieces
}

/// How many values `template` has places for.
pub fn holes(template: &str) -> usize {
    parse(template).iter().filter(|p| matches!(p, Piece::Hole(_))).count()
}

/// Whether `template` has placeholders (else values are printed after its text).
pub fn has_placeholders(template: &str) -> bool {
    holes(template) > 0
}

/// `{}`, `{:8}`, `{:.2}`, `{:8.2}`, `{:.2f}` at `chars[at]`: the hole and where it ends.
fn brace_hole(chars: &[char], at: usize) -> Option<(Hole, usize)> {
    if chars[at] != '{' || chars.get(at + 1) == Some(&'{') {
        return None;
    }
    let close = (at + 1..chars.len()).find(|&i| chars[i] == '}')?;
    let inside: String = chars[at + 1..close].iter().collect();
    let mut hole = Hole { percent: false, flags: String::new(), width: None, precision: None, conversion: None };
    if inside == ":?" {
        hole.conversion = Some('?');
    } else if !inside.is_empty() {
        let spec = inside.strip_prefix(':')?;
        // (`{:.2f}`; Python's `{:.3e}`, `{:E}`: as C's `%e`)
        let (spec, f) = match spec.chars().last() {
            Some(c @ ('f' | 'e' | 'E')) => (&spec[..spec.len() - 1], Some(c)),
            _ => (spec, None),
        };
        let (width, precision) = match spec.split_once('.') {
            Some((w, p)) => (w, Some(p)),
            None => (spec, None),
        };
        hole.width = number(width)?;
        if let Some(p) = precision {
            hole.precision = Some(number(p)??);
        }
        hole.conversion = f;
    }
    Some((hole, close + 1))
}

/// `%d`, `%-8s`, `%.2f`, ... at `chars[at]`: the hole and where it ends.
fn percent_hole(chars: &[char], at: usize) -> Option<(Hole, usize)> {
    let mut i = at + 1;
    let mut flags = String::new();
    // (not C's space flag: `100% sure` is text)
    while let Some(&c) = chars.get(i).filter(|c| "-+0#".contains(**c)) {
        flags.push(c);
        i += 1;
    }
    let digits = |i: &mut usize| {
        let start = *i;
        while chars.get(*i).is_some_and(|c| c.is_ascii_digit()) {
            *i += 1;
        }
        (*i > start).then(|| chars[start..*i].iter().collect::<String>().parse::<usize>().ok()).flatten()
    };
    let width = digits(&mut i);
    let mut precision = None;
    if chars.get(i) == Some(&'.') {
        i += 1;
        precision = Some(digits(&mut i).unwrap_or(0));
    }
    let conversion = *chars.get(i).filter(|c| "diuxXocsfFeEgG".contains(**c))?;
    Some((Hole { percent: true, flags, width, precision, conversion: Some(conversion) }, i + 1))
}

/// A width or precision: empty (none) or digits.
fn number(text: &str) -> Option<Option<usize>> {
    if text.is_empty() {
        Some(None)
    } else {
        text.parse().ok().map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hole(percent: bool, width: Option<usize>, precision: Option<usize>, conversion: Option<char>) -> Piece {
        Piece::Hole(Hole { percent, flags: String::new(), width, precision, conversion })
    }

    #[test]
    fn braces() {
        assert_eq!(
            parse("x={} {:8} {:.2} {:6.1f}!"),
            vec![
                Piece::Text("x=".into()),
                hole(false, None, None, None),
                Piece::Text(" ".into()),
                hole(false, Some(8), None, None),
                Piece::Text(" ".into()),
                hole(false, None, Some(2), None),
                Piece::Text(" ".into()),
                hole(false, Some(6), Some(1), Some('f')),
                Piece::Text("!".into()),
            ]
        );
        assert_eq!(parse("{{}} {}"), vec![Piece::Text("{} ".into()), hole(false, None, None, None)]);
        assert_eq!(holes("{name} {}"), 1);
    }

    #[test]
    fn percents() {
        assert_eq!(parse("%d%%"), vec![hole(true, None, None, Some('d')), Piece::Text("%".into())]);
        let Piece::Hole(h) = &parse("%-08.3f")[0] else { panic!() };
        assert_eq!((h.flags.as_str(), h.width, h.precision, h.conversion), ("-0", Some(8), Some(3), Some('f')));
        assert_eq!(holes("100% sure"), 0);
        assert_eq!(holes("%s is %5.1f%%"), 2);
    }
}
