//! A small program's machine code, put together of its functions': each is made by the thread that made the function's assembly
//! (`Coded`), and no assembly of the whole program is written, only to be read again. What `fold` does to a program's assembly is
//! done to these the same way: a function nothing names any more goes, those with the same code are kept once, and one that
//! ends going on in another has that right after it. The objects are those the assembly would be (`tests/pieces.rs`).

use super::{Code, TRAP};
use crate::assembler::{Other, Piece, Placed, Rows, assemble_pieces, kind, piece};
use crate::backend::fold::{aligned, is_end, words};
use crate::fast::{HashMap, HashSet};
use std::borrow::Cow;

/// A function's machine code, and what `fold` asks of its assembly.
pub struct Coded {
    piece: Piece,
    /// the same for those with the same code (see `Piece::number`); and whether it's one line between its name and its end
    number: u64,
    single: bool,
    /// whether nothing after it is gone on into
    ends: bool,
}

impl Coded {
    /// That of the function whose assembly `text` is, if all in it is known here.
    pub fn of(text: &str) -> Option<Coded> {
        let (_, rest) = aligned(text.trim_end()).1.split_once('\n')?;
        let (body, last) = rest.rsplit_once('\n').unwrap_or(("", rest));
        let ends = last.ends_with(" endp").then(|| body.lines().next_back().is_some_and(is_end))?;
        let piece = piece(text)?;
        Some(Coded { number: piece.number(), piece, single: body.lines().count() == 1, ends })
    }

    /// That of the function whose code `code` is, if all in it is known here; and the names in it (see `Piece::names`).
    pub fn made(code: &Rows) -> Option<(Coded, String)> {
        let (piece, names) = code.piece()?;
        let start = code.rows.iter().position(|row| row.op == Other::Start as u16 && !row.is(kind::INS))?;
        let (last, body) = code.rows[start + 1..].split_last()?;
        if last.is(kind::INS) || last.op != Other::End as u16 {
            return None;
        }
        Some((Coded { number: piece.number(), piece, single: body.len() == 1, ends: body.last().is_some_and(|row| code.is_end(row)) }, names))
    }
}

/// A function of the program.
struct Function<'c> {
    coded: Held<'c>,
    /// what the names in its code are called in the program: None for a label nothing else may name. (The first is its own.)
    names: Vec<Option<Cow<'c, str>>>,
    /// whether it's in the runtime's object
    runtime: bool,
}

/// The code made ahead, or made now.
enum Held<'c> {
    Ahead(&'c Coded),
    Now(Box<Coded>),
}

impl std::ops::Deref for Held<'_> {
    type Target = Coded;
    fn deref(&self) -> &Coded {
        match self {
            Held::Ahead(coded) => coded,
            Held::Now(coded) => coded,
        }
    }
}

/// What `Pieces::objects` says of a name in a function's code: which function's it is, or (with this) which literal's; or that it's
/// another's.
const LITERAL: u32 = 1 << 31;
const OTHER: u32 = u32::MAX;

/// What a program's objects have beside its functions.
pub struct Rest<'r> {
    /// what its object starts with, and its runtime's
    pub header: String,
    pub runtime_header: String,
    /// the data, but for the literals nothing names any more: those that aren't kept
    pub data: &'r (dyn Fn(&[bool]) -> String + Sync),
    /// how many literals there are
    pub literals: usize,
    /// the functions whose addresses are in the data
    pub addresses: Vec<String>,
    /// the table of the places that stop the program
    pub traps: &'r str,
    /// what `main` starts with that isn't in its code
    pub first: Option<&'r str>,
    /// what each object ends with
    pub footer: String,
}

impl Function<'_> {
    fn name(&self) -> &str {
        self.names[0].as_deref().expect("a function's name")
    }

    fn named(&self) -> impl Iterator<Item = &str> {
        self.names.iter().filter_map(|name| name.as_deref())
    }
}

/// The functions of a program, in the order they're written in: its own, then its runtime's.
pub struct Pieces<'c>(Vec<Function<'c>>);

/// Where a function goes: which it is, its other names, whether the next is what it ends going on in.
struct Place<'p> {
    function: usize,
    others: Vec<&'p str>,
    goes_on: bool,
}

impl<'c> Pieces<'c> {
    /// Those with this `code`, the program's own and the runtime's; None if there's something in one that isn't known here.
    pub fn of(own: &'c [Code], runtime: &'c [Code]) -> Option<Pieces<'c>> {
        let all: Vec<(&Code, bool)> = own.iter().map(|code| (code, false)).chain(runtime.iter().map(|code| (code, true))).collect();
        let made = crate::fast::parts(&all, |part| part.iter().map(|(code, runtime)| Function::of(code, *runtime)).collect::<Option<Vec<Function>>>());
        let all = made.into_iter().collect::<Option<Vec<Vec<Function>>>>()?;
        Some(Pieces(all.into_iter().flatten().collect()))
    }

    /// The names in the code.
    pub fn named(&self) -> impl Iterator<Item = &str> {
        self.0.iter().flat_map(|f| f.named())
    }

    /// Those of the names `asked` the code has in it.
    pub fn names_of(&self, asked: &HashSet<&str>) -> HashSet<String> {
        let found = crate::fast::parts(&self.0, |part| part.iter().flat_map(|f| f.named()).filter_map(|name| asked.get(name).copied()).collect::<HashSet<&str>>());
        found.into_iter().flatten().map(str::to_string).collect()
    }

    /// The objects of the program and its runtime (if it has one), of this code and the `rest`. `fold`: whether what's in
    /// `fold.rs` is done; `big`: whether its own code goes in several objects, each put together by a thread. (How many depends
    /// on the program alone.)
    pub fn objects(&self, rest: &Rest, fold: bool, big: bool) -> Option<Vec<Vec<u8>>> {
        let (mut kept, mut literals) = (vec![true; self.0.len()], vec![true; rest.literals]);
        let places = if fold {
            let known: HashMap<&str, u32> = self.0.iter().enumerate().map(|(i, f)| (f.name(), i as u32)).collect();
            if known.len() != self.0.len() {
                return None;
            }
            let which = |name: &str| {
                let literal = name.strip_prefix("lit").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.parse::<u32>().ok());
                literal.filter(|n| (*n as usize) < rest.literals).map(|n| n | LITERAL).or_else(|| known.get(name).copied()).unwrap_or(OTHER)
            };
            let each = |f: &Function| f.names.iter().map(|name| name.as_deref().map_or(OTHER, which)).collect::<Vec<u32>>();
            let named: Vec<Vec<u32>> = crate::fast::parts(&self.0, |part| part.iter().map(each).collect::<Vec<_>>()).into_iter().flatten().collect();
            crate::fast::done("code: names found");
            let addresses: Vec<u32> = rest.addresses.iter().map(|name| which(name)).collect();
            let traps: Vec<&str> = rest.traps.lines().flat_map(words).map(|(_, word)| word).collect();
            let others = crate::ready::named();
            let outside = addresses.iter().copied().chain(traps.iter().copied().chain(others.iter().map(String::as_str)).map(which));
            self.leave_unnamed(&named, outside, &mut kept, &mut literals);
            self.one_of_each(&named, &addresses, &traps, &kept)
        } else {
            (0..self.0.len()).map(|function| Place { function, others: Vec::new(), goes_on: false }).collect()
        };
        let first = match rest.first {
            Some(text) => Some((text, piece(text)?)),
            None => None,
        };
        let first = first.as_ref();
        let (own, runtime): (Vec<Place>, Vec<Place>) = places.into_iter().partition(|p| !self.0[p.function].runtime);
        let mut parts: Vec<(Vec<Place>, bool)> = if big { self.cut(own) } else { vec![own] }.into_iter().map(|places| (places, false)).collect();
        parts.push((runtime, true));
        crate::fast::done("code: one of each");
        crate::fast::abreast(parts.len(), |i| {
            let (places, runtime) = &parts[i];
            // (the first has the data; the others only name what's in it)
            let start = match i {
                0 => format!("{}{}{CODE_START}", rest.header, (rest.data)(&literals)),
                _ if *runtime => format!("{}{CODE_START}", rest.runtime_header),
                _ => format!("option casemap:none\n{CODE_START}"),
            };
            let placed: Vec<Placed> = places
                .iter()
                .map(|p| {
                    let f = &self.0[p.function];
                    let first = first.filter(|_| f.name() == "main").map(|(text, piece)| {
                        let names = piece.names(text).map(|(name, own)| (!own).then_some(name)).collect();
                        Box::new(Placed { piece, names, others: Vec::new(), goes_on: false, first: None })
                    });
                    Placed { piece: &f.coded.piece, names: f.names.iter().map(|name| name.as_deref()).collect(), others: p.others.clone(), goes_on: p.goes_on, first }
                })
                .collect();
            assemble_pieces(&start, &placed, &rest.footer).map_err(|what| crate::fast::done(&what)).ok()
        })
        .into_iter()
        .collect()
    }

    /// Say in `kept` and `literals` which functions and texts nothing else names, nor anything `outside` the code, and which only such
    /// ones name, and so on: they aren't kept. (`named`: what each function's names are of. See `fold::without_unnamed`, which
    /// does this to a program's assembly.)
    fn leave_unnamed(&self, named: &[Vec<u32>], outside: impl Iterator<Item = u32>, kept: &mut [bool], literals: &mut [bool]) {
        let place = |id: u32| if id & LITERAL == 0 { id as usize } else { self.0.len() + (id & !LITERAL) as usize };
        // (how often each is named)
        let mut count = vec![0u32; self.0.len() + literals.len()];
        for id in named.iter().enumerate().flat_map(|(i, ids)| ids.iter().copied().filter(move |id| *id != i as u32)).chain(outside).filter(|id| *id != OTHER) {
            count[place(id)] += 1;
        }
        let stays = |i: usize| self.0.get(i).is_some_and(|f| !f.name().starts_with("sf_"));
        let mut todo: Vec<usize> = (0..count.len()).filter(|i| count[*i] == 0 && !stays(*i)).collect();
        while let Some(i) = todo.pop() {
            let Some(ids) = named.get(i) else {
                literals[i - self.0.len()] = false;
                continue;
            };
            kept[i] = false;
            for id in ids.iter().copied().filter(|id| *id != OTHER && *id != i as u32) {
                let to = place(id);
                count[to] -= 1;
                if count[to] == 0 && !stays(to) {
                    todo.push(to);
                }
            }
        }
    }

    /// `places` in parts of some `PART` bytes of code, none cut off from what it ends going on in.
    fn cut<'p>(&self, places: Vec<Place<'p>>) -> Vec<Vec<Place<'p>>> {
        let mut parts = vec![Vec::new()];
        let (mut size, mut ended) = (0, true);
        for place in places {
            if size >= PART && ended {
                parts.push(Vec::new());
                size = 0;
            }
            size += self.0[place.function].coded.piece.size();
            ended = !place.goes_on;
            parts.last_mut().expect("there's one").push(place);
        }
        parts
    }

    /// Where each of the functions `kept` goes. (`named`: what each one's names are of; `addresses`: those whose addresses are in
    /// the data; `traps`: the names in the table of the places that stop the program. See `fold::one_of_each`, which does this to
    /// a program's assembly.)
    fn one_of_each(&self, named: &[Vec<u32>], addresses: &[u32], traps: &[&str], kept: &[bool]) -> Vec<Place<'_>> {
        let functions: Vec<usize> = (0..self.0.len()).filter(|i| kept[*i]).collect();
        let in_place = |function: usize| Place { function, others: Vec::new(), goes_on: false };
        let of = |i: usize| &self.0[i];
        // (the function a name is of, if that's one that goes on in nothing after it)
        let known = |id: u32| (id & LITERAL == 0).then_some(id as usize).filter(|i| kept[*i] && of(*i).coded.ends);
        // (none that may be the same as another, or go on in one: they're where they are)
        let mut alike: HashMap<(bool, u64), usize> = HashMap::default();
        functions.iter().filter(|i| of(**i).coded.ends).for_each(|i| *alike.entry(of(*i).kind()).or_default() += 1);
        let mut maybe = vec![false; self.0.len()];
        functions.iter().filter(|i| of(**i).coded.ends).for_each(|i| maybe[*i] = of(*i).coded.single || alike[&of(*i).kind()] > 1);
        let mut same: Vec<usize> = (0..self.0.len()).collect();
        if maybe.contains(&true) {
            self.find_same(named, addresses, traps, &functions, &known, &maybe, &mut same);
        }

        // what goes right after each: the function it ends going on in, if that's after no other
        let next = |i: usize| of(i).coded.piece.goes_on_in().and_then(|n| known(named[i][n])).map(|n| same[n]);
        let mut after: Vec<Option<usize>> = vec![None; self.0.len()];
        let mut first: Vec<usize> = (0..self.0.len()).collect();
        let mut placed = vec![false; self.0.len()];
        for i in functions.iter().copied().filter(|i| same[*i] == *i && of(*i).coded.ends) {
            if let Some(next) = next(i).filter(|n| !placed[*n] && of(*n).runtime == of(i).runtime && first[i] != *n) {
                after[i] = Some(next);
                placed[next] = true;
                // (all that follow it are behind the same one)
                let (mut one, start) = (Some(next), first[i]);
                while let Some(k) = one {
                    first[k] = start;
                    one = after[k];
                }
            }
        }
        let mut others: HashMap<usize, Vec<&str>> = HashMap::default();
        for i in functions.iter().filter(|i| same[**i] != **i) {
            others.entry(same[*i]).or_default().push(of(*i).name());
        }
        let mut places = Vec::with_capacity(functions.len());
        for i in functions {
            let mut one = Some(i).filter(|i| same[*i] == *i && !placed[*i]);
            while let Some(k) = one {
                places.push(Place { others: others.remove(&k).unwrap_or_default(), goes_on: after[k].is_some(), ..in_place(k) });
                one = after[k];
            }
        }
        places
    }

    /// Say in `same` which function each is another name of: one with the same code, or the one it does nothing but go on in.
    /// (See `fold::alike_and_free`. Only those of `maybe` are looked at.)
    #[allow(clippy::too_many_arguments)]
    fn find_same(&self, named: &[Vec<u32>], addresses: &[u32], traps: &[&str], functions: &[usize], known: &impl Fn(u32) -> Option<usize>, maybe: &[bool], same: &mut [usize]) {
        let of = |i: usize| &self.0[i];
        // those that are told from others by their address, and the labels something else names
        let mut taken = vec![false; self.0.len()];
        let read = functions.iter().flat_map(|i| of(*i).coded.piece.read().map(|n| named[*i][n]));
        for id in read.chain(addresses.iter().copied()).filter(|id| id & LITERAL == 0) {
            taken[id as usize] |= !of(id as usize).name().starts_with("sf___sf_");
        }
        let labels: HashSet<&str> = traps.iter().copied().filter(|word| word.starts_with(TRAP)).collect();
        let alone = |i: usize| taken[i] || of(i).name() == "main" || !labels.is_empty() && of(i).named().any(|name| name.starts_with(TRAP) && labels.contains(name));
        let maybe: Vec<usize> = functions.iter().copied().filter(|i| maybe[*i] && !alone(*i)).collect();
        let tell = |i: usize, function: &mut dyn FnMut(usize, &mut Vec<u8>)| {
            let mut out = vec![u8::from(of(i).runtime)];
            of(i).coded.piece.tell(&mut out, |n, out| {
                match known(named[i][n]) {
                    Some(f) => function(f, out),
                    None => {
                        out.push(0);
                        out.extend(of(i).names[n].as_deref().unwrap_or_default().as_bytes());
                        out.push(0);
                    }
                }
            });
            out
        };
        // all with the same code are the same at first, whatever they call; then those that call what isn't the same are told
        // apart, until none is
        let mut kinds: HashMap<Vec<u8>, usize> = HashMap::default();
        let mut kind: Vec<usize> = (0..self.0.len()).collect();
        let mut calls: Vec<Vec<usize>> = Vec::with_capacity(maybe.len());
        for i in &maybe {
            let mut called = Vec::new();
            let code = tell(*i, &mut |f, out| {
                called.push(f);
                out.push(1);
            });
            kind[*i] = *kinds.entry(code).or_insert(*i);
            calls.push(called);
        }
        let mut count = kinds.len();
        loop {
            let mut seen: HashMap<(usize, Vec<usize>), usize> = HashMap::default();
            let finer: Vec<usize> = maybe.iter().zip(&calls).map(|(i, called)| *seen.entry((kind[*i], called.iter().map(|f| kind[*f]).collect())).or_insert(*i)).collect();
            maybe.iter().zip(finer).for_each(|(i, finer)| kind[*i] = finer);
            if seen.len() == count {
                break;
            }
            count = seen.len();
        }
        maybe.iter().for_each(|i| same[*i] = kind[*i]);
        loop {
            let mut changed = false;
            let mut seen: HashMap<Vec<u8>, usize> = HashMap::default();
            for i in maybe.iter().copied() {
                if same[i] != i {
                    continue;
                }
                // (nothing but a jump to another)
                let on = Some(i).filter(|i| of(*i).coded.piece.is_a_jump()).and_then(|i| of(i).coded.piece.goes_on_in());
                let on = on.and_then(|n| known(named[i][n])).map(|n| same[n]).filter(|n| *n != i && of(*n).runtime == of(i).runtime);
                let first = on.or_else(|| {
                    let code = tell(i, &mut |f, out| {
                        out.push(if same[f] == i { 2 } else { 1 });
                        out.extend(if same[f] == i { 0 } else { same[f] as u32 }.to_le_bytes());
                    });
                    Some(*seen.entry(code).or_insert(i)).filter(|n| *n != i)
                });
                if let Some(first) = first {
                    // (it, and those that were another name of it)
                    same.iter_mut().filter(|s| **s == i).for_each(|s| *s = first);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }
}

/// How many bytes of a big program's code are worth an object of their own.
const PART: usize = 1 << 15;

/// The line the code comes after.
const CODE_START: &str = crate::backend::dialect::MASM_CODE[0];

impl<'c> Function<'c> {
    fn of(code: &'c Code, runtime: bool) -> Option<Function<'c>> {
        let (text, coded) = match code {
            Code::Now(text) => (&text[..], Held::Now(Box::new(Coded::of(text)?))),
            Code::Ahead(code) => (&code.made.out[..], Held::Ahead(code.made.coded.as_ref()?)),
        };
        let named = |(name, own): (&'c str, bool)| match code {
            _ if own && !name.starts_with(TRAP) => None,
            Code::Now(_) => Some(Cow::Borrowed(name)),
            Code::Ahead(code) => Some(code.called(name)),
        };
        let names: Vec<_> = coded.piece.names(text).map(named).collect();
        names.first().is_some_and(|name| name.is_some()).then_some(Function { coded, names, runtime })
    }

    fn kind(&self) -> (bool, u64) {
        (self.runtime, self.coded.number)
    }
}
