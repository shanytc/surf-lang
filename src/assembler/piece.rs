//! One function's machine code by itself, made by the thread that made its assembly, and an object put together of many: only
//! where each goes, how long its jumps are and what it names of the others' is left to be done once all of them are there.

use super::{Assembler, Done, Fixup, Point, Section, Symbol, What, Where, unknown};

/// A name in a function's code.
pub(super) struct Named {
    /// where it's written first in the assembly (a label of the function's own may be nowhere)
    pub(super) at: (u32, u32),
    /// the point it's the label of, if it is one here
    pub(super) label: Option<u32>,
    /// whether it's the function's
    pub(super) function: bool,
}

/// The code of a function (or of lines that go in one), with nothing said yet of where it is.
pub struct Piece {
    pub(super) code: Vec<u8>,
    pub(super) points: Vec<Point>,
    pub(super) fixups: Vec<Fixup>,
    pub(super) names: Vec<Named>,
}

/// A piece as it goes in an object.
pub struct Placed<'t> {
    pub piece: &'t Piece,
    /// what each of its names (see `Piece::names`) is called in the program: None for a label nothing else names
    pub names: Vec<Option<&'t str>>,
    /// the function's other names
    pub others: Vec<&'t str>,
    /// whether what it ends going on in is right after it: it needs no jump
    pub goes_on: bool,
    /// what the function starts with that isn't in its piece
    pub first: Option<Box<Placed<'t>>>,
}

/// The piece of `text`, a function's assembly or lines of one, if there's nothing in it that isn't known here.
pub fn piece(text: &str) -> Option<Piece> {
    let start = Assembler { section: Some(Section::Code), lines: true, ..Assembler::default() };
    let a = start.read(text).ok().filter(|a| a.section == Some(Section::Code) && a.data.is_empty() && a.fixed.is_empty() && a.zeros == 0)?;
    let named = |s: &Symbol| {
        let from = s.name.as_ptr() as usize - text.as_ptr() as usize;
        let label = match s.at {
            Where::Nowhere => None,
            Where::Point(p) => Some(p),
            _ => return None,
        };
        // (a function's other name, or one said to be for others to see: not in a function's own lines)
        (s.public == s.function).then_some(Named { at: (from as u32, (from + s.name.len()) as u32), label, function: s.function })
    };
    let names = a.symbols.iter().map(named).collect::<Option<Vec<Named>>>()?;
    Some(Piece { code: a.code, points: a.points, fixups: a.code_fixups, names })
}

impl Piece {
    /// The names in its code as `text`, what it was made of, has them; and whether each is a label of its own (not the
    /// function's name).
    pub fn names<'t>(&self, text: &'t str) -> impl Iterator<Item = (&'t str, bool)> {
        self.names.iter().map(|n| (&text[n.at.0 as usize..n.at.1 as usize], n.label.is_some() && !n.function))
    }

    /// The name its code ends with a jump to, if it does.
    pub fn goes_on_in(&self) -> Option<usize> {
        match self.points.last()? {
            Point { at, what: What::Jump(None, name, _) } if *at as usize == self.code.len() => Some(*name as usize),
            _ => None,
        }
    }

    /// How many bytes it takes, but for its jumps and what aligns it.
    pub fn size(&self) -> usize {
        self.code.len()
    }

    /// Whether there's nothing in it but one jump.
    pub fn is_a_jump(&self) -> bool {
        let points = match &self.points[..] {
            [Point { what: What::Align(_), .. }, rest @ ..] => rest,
            all => all,
        };
        self.code.is_empty() && matches!(points, [Point { what: What::Label, .. }, Point { what: What::Jump(None, ..), .. }])
    }

    /// The names whose address its code takes, or what's there: all but those it calls and jumps to.
    pub fn read(&self) -> impl Iterator<Item = usize> {
        self.fixups.iter().filter(|f| !f.call).map(|f| f.symbol as usize)
    }

    /// A number that's the same for all with the same code, whatever they name.
    pub fn number(&self) -> u64 {
        use std::hash::Hasher;
        let mut all = crate::fast::Fast::default();
        all.write(&self.code);
        for point in &self.points {
            let what = match point.what {
                What::Label => 0,
                What::Align(n) => 1 + u64::from(n),
                What::Room(..) => unreachable!("only once all of it is there"),
                What::Jump(cond, ..) => 1 << 8 | cond.map_or(0xff, u64::from),
            };
            all.write_u64(u64::from(point.at) << 16 | what);
        }
        for fixup in &self.fixups {
            all.write_u64(u64::from(fixup.at) << 8 | u64::from(fixup.after) << 2 | u64::from(fixup.call) << 1 | u64::from(fixup.from.is_some()));
        }
        all.finish()
    }

    /// Write to `out` what tells its code from another's: `name` writes what does of a name that isn't a label of its own.
    pub fn tell(&self, out: &mut Vec<u8>, mut name: impl FnMut(usize, &mut Vec<u8>)) {
        let mut named = |n: u32, out: &mut Vec<u8>| match &self.names[n as usize] {
            Named { label: Some(label), function: false, .. } => {
                out.push(0);
                out.extend(label.to_le_bytes());
            }
            _ => {
                out.push(1);
                name(n as usize, out);
            }
        };
        out.extend((self.code.len() as u32).to_le_bytes());
        out.extend(&self.code);
        for point in &self.points {
            out.extend(point.at.to_le_bytes());
            match point.what {
                What::Label => out.push(0),
                What::Align(n) => out.extend([1, n as u8]),
                What::Room(..) => unreachable!("only once all of it is there"),
                What::Jump(cond, to, _) => {
                    out.extend([2, cond.map_or(0xff, |c| c)]);
                    named(to, out);
                }
            }
        }
        for fixup in &self.fixups {
            out.extend(fixup.at.to_le_bytes());
            out.extend([fixup.after, u8::from(fixup.call) + 2 * u8::from(fixup.from.is_some())]);
            named(fixup.symbol, out);
            if let Some(from) = fixup.from {
                named(from, out);
            }
        }
    }
}

/// The object of the assembly `before`, the code of `pieces` and the assembly `after`: one of a program's, which name what's in
/// each other.
pub fn assemble_pieces<'t>(before: &'t str, pieces: &'t [Placed<'t>], after: &'t str) -> Done<Vec<u8>> {
    let mut a = Assembler::default().read(before)?;
    if a.section != Some(Section::Code) || !a.lines {
        return unknown();
    }
    a.code.reserve(pieces.iter().map(|p| p.piece.code.len()).sum());
    for placed in pieces {
        a.append(placed)?;
    }
    a = a.read(after)?;
    for symbol in a.symbols.iter_mut().filter(|s| s.name != OWN) {
        match symbol.at {
            Where::Nowhere => symbol.at = Where::Outside,
            Where::Outside => {}
            _ => symbol.public = true,
        }
    }
    a.object()
}

/// What a label nothing else names is called.
const OWN: &str = "label";

impl<'t> Assembler<'t> {
    /// Have the code of `placed` next.
    fn append(&mut self, placed: &Placed<'t>) -> Done {
        let piece = placed.piece;
        for other in &placed.others {
            let point = self.point(What::Label);
            self.define(other, Where::Point(point))?;
        }
        let (code, point) = (self.code.len() as u32, self.points.len() as u32);
        // (its first name is the function's, at its first point: what it starts with goes after that)
        let mut moved = (0, 0);
        let mut names: Vec<u32> = Vec::with_capacity(piece.names.len());
        if let Some(first) = &placed.first {
            let Some(Named { label: Some(0), function: true, .. }) = piece.names.first() else { return unknown() };
            names.push(self.symbol(placed.names[0].ok_or("no name")?));
            self.points.push(Point { at: code, what: What::Label });
            self.append(first)?;
            moved = (self.code.len() as u32 - code, self.points.len() as u32 - point - 1);
        }
        for i in names.len()..piece.names.len() {
            names.push(match placed.names[i] {
                Some(name) => self.symbol(name),
                None => {
                    self.symbols.push(Symbol { name: OWN, at: Where::Nowhere, public: false, function: false });
                    self.symbols.len() as u32 - 1
                }
            });
        }
        for (named, id) in piece.names.iter().zip(&names) {
            let Some(label) = named.label else { continue };
            let symbol = &mut self.symbols[*id as usize];
            if !matches!(symbol.at, Where::Nowhere) {
                return Err("defined twice".to_string());
            }
            symbol.at = Where::Point(point + label + if label > 0 { moved.1 } else { 0 });
            symbol.public |= named.function;
            symbol.function |= named.function;
        }
        let start = code + moved.0;
        let last = piece.points.len() - usize::from(placed.goes_on);
        self.points.extend(piece.points[usize::from(placed.first.is_some())..last].iter().map(|p| Point {
            at: start + p.at,
            what: match p.what {
                What::Jump(cond, to, long) => What::Jump(cond, names[to as usize], long),
                what => what,
            },
        }));
        self.code_fixups.extend(piece.fixups.iter().map(|f| Fixup { at: start + f.at, symbol: names[f.symbol as usize], from: f.from.map(|n| names[n as usize]), ..*f }));
        self.code.extend(&piece.code);
        Ok(())
    }
}
