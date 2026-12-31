//! A small program's machine code, put together of its functions': each is made by the thread that made the function's assembly
//! (`Coded`), and no assembly of the whole program is written, only to be read again. What `fold` does to a program's assembly is
//! done to these the same way: a function nothing names any more goes, those with the same code are kept once, and one that
//! ends going on in another has that right after it. The objects are those the assembly would be (`tests/pieces.rs`).

use super::{Code, TRAP};
use crate::assembler::{Piece, Placed, assemble_pieces, piece};
use crate::backend::fold::{aligned, instructions, is_end, without_unnamed, words};
use crate::fast::{HashMap, HashSet};
use std::borrow::Cow;

/// A function's machine code, and what `fold` asks of its assembly.
pub struct Coded {
    piece: Piece,
    /// how many lines it has between its name and its end, and what `instructions` says of them
    lines: usize,
    instructions: u64,
    /// whether nothing after it is gone on into
    ends: bool,
}

impl Coded {
    /// That of the function whose assembly `text` is, if all in it is known here.
    pub fn of(text: &str) -> Option<Coded> {
        let (_, rest) = aligned(text.trim_end()).1.split_once('\n')?;
        let (body, last) = rest.rsplit_once('\n').unwrap_or(("", rest));
        let ends = last.ends_with(" endp").then(|| body.lines().next_back().is_some_and(is_end))?;
        Some(Coded { piece: piece(text)?, lines: body.lines().count(), instructions: instructions(body.lines()), ends })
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

    /// The objects of the program and its runtime (if it has one), of this code and the assembly of the rest, `asm`, in
    /// which there's no function. `first`: what `main` starts with; `fold`: whether what's in `fold.rs` is done.
    pub fn objects(&self, mut asm: String, first: Option<&str>, fold: bool) -> Option<Vec<Vec<u8>>> {
        let mut kept = vec![true; self.0.len()];
        if fold {
            let functions: Vec<(&str, Vec<&str>)> = self.0.iter().map(|f| (f.name(), f.named().filter(|name| name.starts_with("sf_") || name.starts_with("lit")).collect())).collect();
            if let Some((less, functions)) = without_unnamed(&asm, true, &crate::ready::named(), &functions) {
                (asm, kept) = (less, functions);
            }
        }
        let functions: Vec<usize> = (0..self.0.len()).filter(|i| kept[*i]).collect();
        let places = if fold { self.one_of_each(&asm, functions) } else { functions.into_iter().map(|function| Place { function, others: Vec::new(), goes_on: false }).collect() };
        let first = match first {
            Some(text) => Some((text, piece(text)?)),
            None => None,
        };
        let first = first.as_ref();
        let (own, runtime): (Vec<Place>, Vec<Place>) = places.into_iter().partition(|p| !self.0[p.function].runtime);
        let (text, runtime_text) = crate::toolchain::split_runtime(&asm);
        let parts: Vec<(&str, Vec<Place>)> = [(text, own)].into_iter().chain(runtime_text.map(|text| (text, runtime))).collect();
        crate::fast::done("code: one of each");
        crate::fast::abreast(parts.len(), |i| {
            let (text, places) = &parts[i];
            let (start, after) = text.split_at(text.find(CODE_START)? + CODE_START.len());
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
            assemble_pieces(start, &placed, after).map_err(|what| crate::fast::done(&what)).ok()
        })
        .into_iter()
        .collect()
    }

    /// Where each of `functions` goes. (See `fold::one_of_each`, which does this to a program's assembly.)
    fn one_of_each(&self, asm: &str, functions: Vec<usize>) -> Vec<Place<'_>> {
        let in_place = |function: usize| Place { function, others: Vec::new(), goes_on: false };
        let of = |i: usize| &self.0[i];
        let known: HashMap<&str, usize> = functions.iter().filter(|i| of(**i).coded.ends).map(|i| (of(*i).name(), *i)).collect();
        // (none that may be the same as another, or go on in one: they're where they are)
        let mut alike: HashMap<(bool, usize, u64), usize> = HashMap::default();
        functions.iter().filter(|i| of(**i).coded.ends).for_each(|i| *alike.entry(of(*i).kind()).or_default() += 1);
        let mut maybe = vec![false; self.0.len()];
        functions.iter().filter(|i| of(**i).coded.ends).for_each(|i| maybe[*i] = of(*i).coded.lines == 1 || alike[&of(*i).kind()] > 1);
        let mut same: Vec<usize> = (0..self.0.len()).collect();
        if maybe.contains(&true) {
            self.find_same(asm, &functions, &known, &maybe, &mut same);
        }

        // what goes right after each: the function it ends going on in, if that's after no other
        let next = |i: usize| of(i).coded.piece.goes_on_in().and_then(|n| of(i).names[n].as_deref()).and_then(|name| known.get(name)).map(|n| same[*n]);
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
    fn find_same(&self, asm: &str, functions: &[usize], known: &HashMap<&str, usize>, maybe: &[bool], same: &mut [usize]) {
        let of = |i: usize| &self.0[i];
        // those that are told from others by their address, and the labels something else names
        let mut taken: HashSet<&str> = HashSet::default();
        for i in functions {
            let read = of(*i).coded.piece.read().filter_map(|n| of(*i).names[n].as_deref());
            taken.extend(read.filter(|name| !name.starts_with("sf___sf_")));
        }
        let mut labels: HashSet<&str> = HashSet::default();
        for line in asm.lines() {
            for (_, word) in words(line) {
                if word.starts_with(TRAP) {
                    labels.insert(word);
                } else if line.starts_with("    ") && !word.starts_with("sf___sf_") {
                    taken.insert(word);
                }
            }
        }
        let alone = |i: usize| taken.contains(of(i).name()) || of(i).name() == "main" || of(i).named().any(|name| name.starts_with(TRAP) && labels.contains(name));
        let maybe: Vec<usize> = functions.iter().copied().filter(|i| maybe[*i] && !alone(*i)).collect();
        let tell = |i: usize, function: &mut dyn FnMut(usize, &mut Vec<u8>)| {
            let mut out = vec![u8::from(of(i).runtime)];
            of(i).coded.piece.tell(&mut out, |n, out| {
                let name = of(i).names[n].as_deref().unwrap_or_default();
                match known.get(name) {
                    Some(f) => function(*f, out),
                    None => {
                        out.push(0);
                        out.extend(name.as_bytes());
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
                let on = Some(i).filter(|i| of(*i).coded.piece.is_a_jump()).and_then(|i| of(i).coded.piece.goes_on_in()).and_then(|n| of(i).names[n].as_deref());
                let on = on.and_then(|name| known.get(name)).map(|n| same[*n]).filter(|n| *n != i && of(*n).runtime == of(i).runtime);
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

    fn kind(&self) -> (bool, usize, u64) {
        (self.runtime, self.coded.lines, self.coded.instructions)
    }
}
