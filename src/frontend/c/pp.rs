//! C's preprocessor: `#include`, `#define`, `#if`, and the macros a program uses, which are gone from what it gives.
//!
//! First only the lines that start with `#` are gone through: they say which stretches of text are read, and which macros there
//! are in each. Then what the macros in them stand for is put in, by several threads for a big program.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::lex::{self, w, Tok, Words, DONE, K, LINE, P, SPACE};
use super::{headers, Problem};
use crate::fast::HashMap;

/// What a macro stands for.
enum What {
    Tokens,
    /// `__LINE__`, `__FILE__`, ...: made where it's used
    Made(u32),
}

struct Macro {
    what: What,
    /// how many parameters it has; None for one without `(...)`
    params: Option<usize>,
    /// the last parameter takes all that's left
    variadic: bool,
    body: Arc<Vec<Tok>>,
    /// where it's written
    at: u32,
    /// when it begins to be one, and when it's none any more (see `Preprocessor::now`)
    from: u32,
    until: u32,
    /// the one of this name before it, one more than its place (0: none)
    before: u32,
}

/// Text between two lines that start with `#`, in which the same macros are known.
struct Stretch {
    file: usize,
    from: usize,
    end: usize,
    now: u32,
    /// `#pragma pack` stands before it
    pack: Option<Tok>,
}

pub struct File {
    pub name: String,
    path: Option<PathBuf>,
    /// where it starts, in all the files one after another
    pub base: u32,
    pub text: &'static [u8],
    pub toks: Arc<Vec<Tok>>,
    /// where a `#` starts a line among them
    hashes: Arc<Vec<u32>>,
    once: bool,
}

/// The files read, and the macros in them: what the threads that put those in look at.
#[derive(Default)]
pub struct Known {
    /// each word's last macro, one more than its place in `defs` (0: none)
    macros: Vec<u32>,
    defs: Vec<Macro>,
    pub files: Vec<File>,
    /// each `#line`: where it is, its file, how much is added to the number of a line after it, and the name it gives
    lines: Vec<(u32, usize, i64, Option<String>)>,
}

pub struct Preprocessor<'o> {
    pub words: Words,
    pub known: Known,
    /// how many times a macro has begun or ended so far
    now: u32,
    /// the text whose macros aren't put in yet
    stretches: Vec<Stretch>,
    by_path: HashMap<PathBuf, usize>,
    pub out: Vec<Tok>,
    pub problems: Vec<Problem>,
    /// folders to look for headers in
    folders: &'o [PathBuf],
    depth: usize,
    counter: u32,
    packs: Vec<u32>,
    pack: u32,
    /// how many bytes all files together have
    size: usize,
    pack_at: Option<Tok>,
}

/// What puts in what macros stand for: the preprocessor's own for the lines that start with `#`, each thread's for the rest.
struct Maker<'p> {
    known: &'p Known,
    words: &'p mut Words,
    /// the macros known are those there were then
    now: u32,
    /// those whose tokens are being read: their names in there stay
    off: Vec<usize>,
    problems: Vec<Problem>,
    /// what `__COUNTER__` is next, and whether it was asked for
    counter: u32,
    counted: bool,
    /// the last line asked for: its file, how far into it, its number
    line: (usize, usize, usize),
    /// `#pragma pack`s among a macro's arguments
    late: Vec<Tok>,
}

/// Tokens being read: what macros stand for (the last first), then what's in the file, up to `end`; then the `more` stretches
/// of it.
struct Reading<'a> {
    frames: Vec<Frame>,
    toks: &'a [Tok],
    at: usize,
    end: usize,
    more: &'a [Stretch],
    /// how many of those were begun
    begun: usize,
}

impl<'a> Reading<'a> {
    fn of(toks: &'a [Tok]) -> Self {
        Reading { frames: Vec::new(), toks, at: 0, end: toks.len(), more: &[], begun: 0 }
    }
}

struct Frame {
    toks: Arc<Vec<Tok>>,
    at: usize,
    /// the macro whose tokens these are, to be used again after them
    of: usize,
}

/// Whether `#if` parts are being read: whether this one is, whether one of its kind was, and whether what it's in is.
struct Condition {
    on: bool,
    done: bool,
    outer: bool,
    other: bool,
    at: u32,
}

/// How many lines end in `text`. (Counted in bytes, a few at a time as they can't count far: many bytes are looked at at once then.)
fn lines(text: &[u8]) -> usize {
    text.chunks(240).map(|some| usize::from(some.iter().map(|b| u8::from(*b == b'\n')).sum::<u8>())).sum()
}

/// Text of fewer tokens than this isn't worth another thread.
const PIECE: usize = 1 << 14;

impl<'o> Preprocessor<'o> {
    pub fn new(folders: &'o [PathBuf]) -> Self {
        let words = Words::new();
        let mut p = Preprocessor {
            words,
            known: Known::default(),
            now: 0,
            stretches: Vec::new(),
            by_path: HashMap::default(),
            out: Vec::new(),
            problems: Vec::new(),
            folders,
            depth: 0,
            counter: 0,
            packs: Vec::new(),
            pack: 0,
            size: 1,
            pack_at: None,
        };
        for word in [w::LINE_, w::FILE_, w::DATE_, w::TIME_, w::COUNTER_] {
            p.define(word, What::Made(word), None, false, Vec::new(), 0);
        }
        p
    }

    fn problem(&mut self, at: u32, message: impl Into<String>) {
        self.problems.push(Problem::new(at, message));
    }

    /// Reads a text as one of the program's files; what it has goes into `out`.
    pub fn text(&mut self, name: &str, path: Option<PathBuf>, text: &'static [u8]) {
        let file = self.add(name.to_string(), path, text);
        crate::fast::done("C: a file's words");
        self.read(file);
        crate::fast::done("C: lines that start with `#`");
        self.put_in();
        crate::fast::done("C: macros put in");
    }

    fn add(&mut self, name: String, path: Option<PathBuf>, text: &'static [u8]) -> usize {
        let base = self.size as u32;
        self.size += text.len() + 1;
        if text.len() > 1 << 20 {
            crate::fast::done("C: up to a big file's words");
        }
        let toks = lex::lex(text, base, &mut self.words);
        let hashes = crate::fast::runs(toks.len(), |some| {
            let first = some.start;
            toks[some].iter().enumerate().filter(|(_, t)| t.flags & LINE != 0 && t.is(P::Hash)).map(|(i, _)| (first + i) as u32).collect::<Vec<u32>>()
        });
        if text.len() > 1 << 20 {
            crate::fast::done("C: a big file's words");
        }
        self.known.files.push(File { name, path, base, text, toks: Arc::new(toks), hashes: Arc::new(hashes.concat()), once: false });
        self.known.files.len() - 1
    }

    /// Reads what's Surf's own after the program, whose macros mean nothing there; gives where it starts.
    pub fn after(&mut self, name: &str, text: &'static str) -> u32 {
        self.now += 1;
        for i in 0..self.known.macros.len() {
            let own = |m: &Macro| !self.known.files[self.known.file_at(m.at)].name.starts_with('<');
            if let Some(m) = (self.known.macros[i] as usize).checked_sub(1)
                && own(&self.known.defs[m])
            {
                let m = &mut self.known.defs[m];
                m.until = m.until.min(self.now);
            }
        }
        let start = self.size as u32;
        self.text(name, None, text.as_bytes());
        start
    }

    fn define(&mut self, name: u32, what: What, params: Option<usize>, variadic: bool, body: Vec<Tok>, at: u32) {
        let i = name as usize;
        if self.known.macros.len() <= i {
            self.known.macros.resize((i + 1).max(self.words.len()), 0);
        }
        self.undefine(name);
        let before = self.known.macros[i];
        self.known.defs.push(Macro { what, params, variadic, body: Arc::new(body), at, from: self.now, until: u32::MAX, before });
        self.known.macros[i] = self.known.defs.len() as u32;
    }

    /// There's no macro `name` from here on.
    fn undefine(&mut self, name: u32) {
        self.now += 1;
        if let Some(m) = self.known.macros.get(name as usize).and_then(|m| self.known.defs.get_mut((*m as usize).wrapping_sub(1))) {
            m.until = m.until.min(self.now);
        }
    }

    fn macro_of(&self, t: &Tok) -> Option<usize> {
        self.known.macro_of(t, self.now)
    }

    /// What `work` gives, which puts in what macros stand for in a line that starts with `#`.
    fn made<R>(&mut self, work: impl Fn(&mut Maker) -> R) -> R {
        let mut maker = Maker::new(&self.known, &mut self.words, self.now, self.counter);
        let made = work(&mut maker);
        // (`__COUNTER__` counts in the text before it first)
        if maker.counted && !self.stretches.is_empty() {
            self.put_in();
            let mut maker = Maker::new(&self.known, &mut self.words, self.now, self.counter);
            let made = work(&mut maker);
            self.counter = maker.counter;
            self.problems.append(&mut maker.problems);
            return made;
        }
        self.counter = maker.counter;
        self.problems.append(&mut maker.problems);
        made
    }

    /// All of `toks` with the macros in it as what they stand for.
    fn expand_all(&mut self, toks: &[Tok]) -> Vec<Tok> {
        self.made(|maker| maker.expand_all(toks))
    }

    /// Goes through the lines of `file` that start with `#`.
    fn read(&mut self, file: usize) {
        if self.depth > 190 {
            let at = self.known.files[file].base;
            return self.problem(at, "files include one another without end");
        }
        self.depth += 1;
        let (toks, hashes) = (self.known.files[file].toks.clone(), self.known.files[file].hashes.clone());
        let last = toks.len() - 1;
        let mut conditions: Vec<Condition> = Vec::new();
        let mut i = 0;
        for hash in hashes.iter().map(|at| *at as usize).chain([last]) {
            if conditions.last().is_none_or(|c| c.on) && (i < hash || self.pack_at.is_some()) {
                self.stretches.push(Stretch { file, from: i, end: hash, now: self.now, pack: self.pack_at.take() });
            }
            if hash < last {
                i = self.directive(&toks, hash + 1, file, &mut conditions);
            }
        }
        if let Some(c) = conditions.last() {
            let at = c.at;
            self.problem(at, "this `#if` has no `#endif`");
        }
        self.depth -= 1;
    }

    /// Puts what the macros in the `stretches` stand for in them, and all of it into `out`.
    fn put_in(&mut self) {
        let stretches = std::mem::take(&mut self.stretches);
        let all: usize = stretches.iter().map(|s| s.end - s.from).sum();
        let pieces = crate::fast::threads(all, PIECE);
        let (known, counter) = (&self.known, self.counter);
        if pieces < 2 {
            let mut maker = Maker::new(known, &mut self.words, self.now, counter);
            self.out.reserve(all + all / 8);
            maker.text(&stretches, (0, 0), (stretches.len(), 0), &mut self.out);
            self.counter = maker.counter;
            self.problems.append(&mut maker.problems);
            return;
        }
        // (where each piece starts: a stretch, and how far into it. It's after a statement's or a function's last line: hardly
        // ever in the middle of a macro's arguments)
        let mut cuts = vec![(0, 0)];
        let mut before = 0;
        for (i, s) in stretches.iter().enumerate() {
            let long = s.end - s.from;
            while cuts.len() < pieces && all * cuts.len() / pieces < before + long {
                let wanted = s.from + all * cuts.len() / pieces - before;
                let toks = &known.files[s.file].toks[..s.end];
                let at = (wanted.max(s.from + 1)..s.end).find(|at| toks[*at].flags & LINE != 0 && (toks[at - 1].is(P::Semi) || toks[at - 1].is(P::RBrace)));
                cuts.push(at.map_or((i + 1, 0), |at| (i, at - s.from)));
            }
            before += long;
        }
        cuts.resize(pieces + 1, (stretches.len(), 0));
        let words = Arc::new(std::mem::take(&mut self.words));
        let make = |k: usize, from: (usize, usize), counter: u32| {
            let mut own = Words::over(words.clone());
            let mut maker = Maker::new(known, &mut own, 0, counter);
            let mut out = Vec::with_capacity(all / pieces + all / pieces / 4);
            let end = maker.text(&stretches, from, cuts[k + 1], &mut out);
            let (counted, problems) = (maker.counted, std::mem::take(&mut maker.problems));
            (out, own, end, problems, counted)
        };
        let mut made = crate::fast::abreast(pieces, |k| make(k, cuts[k], counter));
        if made.iter().any(|piece| piece.4) {
            // (what counts is counted from the first to the last)
            drop(made);
            self.words = Arc::into_inner(words).expect("no thread has it any more");
            let mut maker = Maker::new(known, &mut self.words, self.now, counter);
            maker.text(&stretches, (0, 0), (stretches.len(), 0), &mut self.out);
            self.counter = maker.counter;
            self.problems.append(&mut maker.problems);
            return;
        }
        for k in 1..pieces {
            // (one that started in the middle of a macro's arguments)
            let before = made[k - 1].2;
            if before != cuts[k] && made[k - 1].2 > cuts[k] {
                made[k] = make(k, before, counter);
            }
        }
        let mut owns = Vec::with_capacity(pieces);
        // (after what there is already)
        let mut outs = vec![std::mem::take(&mut self.out)];
        for (out, own, _, mut problems, _) in made {
            self.problems.append(&mut problems);
            owns.push(own.own());
            outs.push(out);
        }
        self.words = Arc::into_inner(words).expect("no thread has it any more");
        let first = self.words.len() as u32;
        // (the words made are numbered as if one thread had made them)
        let numbers: Vec<Vec<u32>> = owns.into_iter().map(|own| own.into_iter().map(|(text, hash)| self.words.hashed(text, hash)).collect()).collect();
        // (with room for Surf's own, which comes after it)
        self.out = crate::fast::joined(outs, 1 << 16, |k, out| {
            let Some(numbers) = k.checked_sub(1).map(|k| &numbers[k]).filter(|numbers| !numbers.is_empty()) else { return };
            for t in out.iter_mut().filter(|t| t.v >= first && !matches!(t.k, K::Punct | K::End | K::Pack)) {
                t.v = numbers[(t.v - first) as usize];
            }
        });
    }
}

impl Known {
    /// The macro that `t` names, of those there were `now`.
    fn macro_of(&self, t: &Tok, now: u32) -> Option<usize> {
        let mut m = match self.macros.get(t.v as usize) {
            Some(m) if t.k == K::Ident => *m as usize,
            _ => return None,
        };
        while m > 0 {
            let def = &self.defs[m - 1];
            if def.from <= now {
                return (now < def.until).then_some(m - 1);
            }
            m = def.before as usize;
        }
        None
    }

    pub fn file_at(&self, at: u32) -> usize {
        self.files.partition_point(|f| f.base <= at).saturating_sub(1)
    }

    pub fn line_of(&self, at: u32) -> usize {
        let file = &self.files[self.file_at(at)];
        let end = (at.saturating_sub(file.base) as usize).min(file.text.len());
        lines(&file.text[..end]) + 1
    }
}

impl<'p> Maker<'p> {
    fn new(known: &'p Known, words: &'p mut Words, now: u32, counter: u32) -> Self {
        Maker { known, words, now, off: Vec::new(), problems: Vec::new(), counter, counted: false, line: (usize::MAX, 0, 1), late: Vec::new() }
    }

    fn problem(&mut self, at: u32, message: impl Into<String>) {
        self.problems.push(Problem::new(at, message));
    }

    fn macro_of(&self, t: &Tok) -> Option<usize> {
        self.known.macro_of(t, self.now)
    }

    /// What's in the `stretches` up to `stop`, with what macros stand for, into `out`. A place in them is which one, and how far
    /// into it; gives the one it came to, which is after `stop` if a macro's arguments go on there.
    fn text(&mut self, stretches: &[Stretch], (mut s, mut i): (usize, usize), stop: (usize, usize), out: &mut Vec<Tok>) -> (usize, usize) {
        'stretches: while (s, i) < stop {
            let Stretch { file, from, end, now, pack } = &stretches[s];
            self.now = *now;
            if i == 0 {
                out.extend(pack);
            }
            let toks = &self.known.files[*file].toks[..*end];
            let end = if s == stop.0 { from + stop.1 } else { *end };
            let mut at = from + i;
            while at < end {
                let t = toks[at];
                if let Some(m) = self.macro_of(&t) {
                    // (most stand for nothing, or for one thing that's no macro: that's all there is to it)
                    let Macro { what, params, body, .. } = &self.known.defs[m];
                    if matches!(what, What::Tokens) && params.is_none() && t.flags & DONE == 0 {
                        match body[..] {
                            [] => {
                                at += 1;
                                continue;
                            }
                            [only] if !only.is(P::Paste) && self.macro_of(&only).is_none() => {
                                out.push(Tok { at: t.at, flags: only.flags & DONE | t.flags & (LINE | SPACE), ..only });
                                at += 1;
                                continue;
                            }
                            _ => {}
                        }
                    }
                    let mut reading = Reading { frames: Vec::new(), toks, at: at + 1, end: toks.len(), more: &stretches[s + 1..], begun: 0 };
                    self.expand(t, &mut reading, out);
                    out.append(&mut self.late);
                    at = reading.at;
                    if reading.begun > 0 {
                        // (its arguments went on after a line that starts with `#`)
                        s += reading.begun;
                        i = at - stretches[s].from;
                        continue 'stretches;
                    }
                    continue;
                }
                // (all up to the next macro's name, at once)
                let first = at;
                at += 1;
                while at < end && self.macro_of(&toks[at]).is_none() {
                    at += 1;
                }
                out.extend_from_slice(&toks[first..at]);
            }
            (s, i) = if at >= toks.len() { (s + 1, 0) } else { (s, at - from) };
        }
        (s, i)
    }

    // ---- macros ----

    /// Token `t`, a macro's name, as what it stands for, into `out`: all that `reading` has of macros is read then.
    fn expand<'a>(&mut self, t: Tok, reading: &mut Reading<'a>, out: &mut Vec<Tok>)
    where
        'p: 'a,
    {
        let mut t = t;
        let flags = t.flags;
        let first = out.len();
        loop {
            match self.macro_of(&t) {
                Some(m) if t.flags & DONE == 0 => {
                    if self.off.contains(&m) {
                        t.flags |= DONE;
                        out.push(t);
                    } else if !self.start(m, t, reading) {
                        out.push(t);
                    }
                }
                _ => out.push(t),
            }
            match self.next_made(reading) {
                Some(next) => t = next,
                None => break,
            }
        }
        if let Some(made) = out.get_mut(first) {
            made.flags = made.flags & DONE | flags & (LINE | SPACE);
        }
    }

    /// The next token of what macros stand for.
    fn next_made(&mut self, reading: &mut Reading) -> Option<Tok> {
        while let Some(frame) = reading.frames.last_mut() {
            if let Some(t) = frame.toks.get(frame.at) {
                frame.at += 1;
                return Some(*t);
            }
            let of = frame.of;
            reading.frames.pop();
            self.off.retain(|m| *m != of);
        }
        None
    }

    /// The next token, of the file too.
    fn next<'a>(&mut self, reading: &mut Reading<'a>) -> Option<Tok>
    where
        'p: 'a,
    {
        if let Some(t) = self.next_made(reading) {
            return Some(t);
        }
        while reading.at == reading.end {
            // (on after a line that starts with `#`, in the same file)
            let Stretch { file, from, end, now, pack } = reading.more.get(reading.begun).filter(|s| self.same_file(reading, s))?;
            reading.toks = &self.known.files[*file].toks;
            (reading.at, reading.end) = (*from, *end);
            reading.begun += 1;
            self.now = *now;
            self.late.extend(pack);
        }
        let t = reading.toks[reading.at];
        reading.at += 1;
        Some(t)
    }

    fn same_file(&self, reading: &Reading, s: &Stretch) -> bool {
        reading.toks.first().is_some_and(|first| self.known.files[s.file].toks[0].at == first.at)
    }

    /// Whether the next token is a `(`.
    fn opens(&mut self, reading: &mut Reading) -> bool {
        for frame in reading.frames.iter().rev() {
            if let Some(t) = frame.toks.get(frame.at) {
                return t.is(P::LParen);
            }
        }
        if reading.at < reading.end {
            return reading.toks[reading.at].is(P::LParen);
        }
        let next = reading.more[reading.begun.min(reading.more.len())..].iter().find(|s| s.from < s.end);
        next.is_some_and(|s| self.same_file(reading, s) && self.known.files[s.file].toks[s.from].is(P::LParen))
    }

    /// Puts what macro `m`, named by `t`, stands for before what's read next; false if it's a name without its `(...)`.
    fn start<'a>(&mut self, m: usize, t: Tok, reading: &mut Reading<'a>) -> bool
    where
        'p: 'a,
    {
        let made = match self.known.defs[m].what {
            What::Made(which) => Arc::new(vec![self.made(which, t)]),
            What::Tokens => match self.known.defs[m].params {
                None => {
                    let body = self.known.defs[m].body.clone();
                    if body.is_empty() {
                        return true;
                    }
                    if body.iter().any(|b| b.is(P::Paste)) {
                        self.substitute(m, t, &[])
                    } else {
                        Arc::new(body.iter().enumerate().map(|(i, b)| Tok { at: t.at, flags: if i == 0 { b.flags & DONE | t.flags & SPACE } else { b.flags }, ..*b }).collect())
                    }
                }
                Some(params) => {
                    if !self.opens(reading) {
                        return false;
                    }
                    let Some(args) = self.arguments(m, params, t, reading) else { return true };
                    self.substitute(m, t, &args)
                }
            },
        };
        self.off.push(m);
        reading.frames.push(Frame { toks: made, at: 0, of: m });
        true
    }

    fn arguments<'a>(&mut self, m: usize, params: usize, t: Tok, reading: &mut Reading<'a>) -> Option<Vec<Vec<Tok>>>
    where
        'p: 'a,
    {
        let variadic = self.known.defs[m].variadic;
        self.next(reading);
        let mut args = vec![Vec::new()];
        let mut depth = 0;
        loop {
            let Some(mut next) = self.next(reading) else {
                let name = self.words.text(t.v);
                self.problem(t.at, format!("`{name}(` has no `)`"));
                return None;
            };
            if next.flags & LINE != 0 {
                next.flags = next.flags & !LINE | SPACE;
            }
            if next.k == K::Punct {
                if next.is(P::LParen) {
                    depth += 1;
                } else if next.is(P::RParen) {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                } else if next.is(P::Comma) && depth == 0 && !(variadic && args.len() == params) {
                    args.push(Vec::new());
                    continue;
                }
            }
            args.last_mut().expect("one was made").push(next);
        }
        if params == 0 && args.len() == 1 && args[0].is_empty() {
            args.clear();
        }
        if variadic && args.len() + 1 == params {
            args.push(Vec::new());
        }
        if args.len() != params {
            let name = self.words.text(t.v);
            let s = if params == 1 { "" } else { "s" };
            self.problem(t.at, format!("the macro `{name}` takes {params} argument{s}, {} given", args.len()));
            return None;
        }
        Some(args)
    }

    /// All of `toks` with the macros in it as what they stand for.
    fn expand_all(&mut self, toks: &[Tok]) -> Vec<Tok> {
        if !toks.iter().any(|t| self.macro_of(t).is_some()) {
            return toks.to_vec();
        }
        let mut out = Vec::with_capacity(toks.len() * 2);
        let mut reading = Reading::of(toks);
        while let Some(t) = self.next(&mut reading) {
            if self.macro_of(&t).is_some() {
                self.expand(t, &mut reading, &mut out);
            } else {
                out.push(t);
            }
        }
        out
    }

    /// Macro `m`'s body with `args` for its parameters.
    fn substitute(&mut self, m: usize, t: Tok, args: &[Vec<Tok>]) -> Arc<Vec<Tok>> {
        let body = self.known.defs[m].body.clone();
        let (variadic, with_args) = (self.known.defs[m].variadic, self.known.defs[m].params.is_some());
        let mut expanded: Vec<Option<Vec<Tok>>> = vec![None; args.len()];
        let mut out: Vec<Tok> = Vec::with_capacity(body.len() + args.iter().map(Vec::len).sum::<usize>());
        // (`##` before what's next; and whether what's before it was nothing)
        let (mut paste, mut nothing) = (false, false);
        let mut j = 0;
        while j < body.len() {
            let mut b = body[j];
            b.at = t.at;
            if b.is(P::Paste) && j > 0 {
                paste = true;
                j += 1;
                continue;
            }
            let one;
            let mut last = j;
            let pasted = |j: usize| body.get(j + 1).is_some_and(|n| n.is(P::Paste));
            let piece: &[Tok] = if b.is(P::Hash) && with_args && body.get(j + 1).is_some_and(|n| n.k == K::Param) {
                last = j + 1;
                one = [Tok { flags: b.flags, ..self.text_of(&args[body[last].v as usize], t.at) }];
                &one
            } else if b.k == K::Param {
                let which = b.v as usize;
                if paste || pasted(j) {
                    &args[which]
                } else {
                    if expanded[which].is_none() {
                        expanded[which] = Some(self.expand_all(&args[which]));
                    }
                    expanded[which].as_deref().expect("just made")
                }
            } else {
                // (GNU's `, ## __VA_ARGS__`: no comma where there's nothing after it)
                if b.is(P::Comma) && variadic && pasted(j) && body.get(j + 2).is_some_and(|n| n.k == K::Param && n.v as usize + 1 == args.len()) {
                    let rest = &args[args.len() - 1];
                    if !rest.is_empty() {
                        out.push(b);
                        if expanded[args.len() - 1].is_none() {
                            expanded[args.len() - 1] = Some(self.expand_all(rest));
                        }
                        out.extend_from_slice(expanded[args.len() - 1].as_deref().expect("just made"));
                    }
                    (paste, nothing) = (false, false);
                    j += 3;
                    continue;
                }
                one = [b];
                &one
            };
            if piece.is_empty() {
                nothing = if paste { nothing } else { true };
                nothing &= pasted(last);
            } else {
                let from = out.len();
                if paste && !nothing && !out.is_empty() {
                    let left = out.pop().expect("there's one");
                    let made = self.pasted(left, piece[0]);
                    out.extend(made);
                    out.extend_from_slice(&piece[1..]);
                } else {
                    out.extend_from_slice(piece);
                    out[from].flags = out[from].flags & DONE | b.flags & SPACE;
                }
                nothing = false;
            }
            paste = false;
            j = last + 1;
        }
        // (there's a space before it where there's one before the macro's name)
        if let Some(first) = out.first_mut() {
            first.flags = first.flags & DONE | t.flags & SPACE;
        }
        Arc::new(out)
    }

    /// `left ## right`: one token (or the two, told as a problem, if they don't make one).
    fn pasted(&mut self, left: Tok, right: Tok) -> Vec<Tok> {
        let text = [self.words.spelling(&left), self.words.spelling(&right)].concat();
        let shown = String::from_utf8_lossy(&text).into_owned();
        let kept: &'static [u8] = Box::leak(text.into_boxed_slice());
        let made = lex::lex(kept, 0, &mut self.words);
        if made.len() != 2 || made[0].k == K::Bad {
            self.problem(left.at, format!("`##` makes `{shown}`, which isn't one token"));
            return vec![left, right];
        }
        vec![Tok { at: left.at, flags: left.flags & SPACE, ..made[0] }]
    }

    /// `#x`: the tokens as a text.
    fn text_of(&mut self, toks: &[Tok], at: u32) -> Tok {
        let mut text = vec![b'"'];
        for (i, t) in toks.iter().enumerate() {
            if i > 0 && t.flags & SPACE != 0 {
                text.push(b' ');
            }
            let quoted = matches!(t.k, K::Text | K::Char);
            for c in self.words.spelling(t) {
                if quoted && matches!(c, b'"' | b'\\') {
                    text.push(b'\\');
                }
                text.push(*c);
            }
        }
        text.push(b'"');
        Tok { at, v: self.words.made(text), k: K::Text, flags: 0 }
    }

    /// The file and line `at` is said to be in.
    fn said(&mut self, at: u32) -> (String, usize) {
        let file = self.known.file_at(at);
        // (counted on from the last one asked for: a big file asks thousands of times)
        let offset = (at.saturating_sub(self.known.files[file].base) as usize).min(self.known.files[file].text.len());
        let (from, mut line) = if self.line.0 == file && self.line.1 <= offset { (self.line.1, self.line.2) } else { (0, 1) };
        line += lines(&self.known.files[file].text[from..offset]);
        self.line = (file, offset, line);
        let mut name = None;
        let mut by = 0;
        for (_, _, more, called) in self.known.lines.iter().filter(|(from, of, ..)| *of == file && *from < at) {
            by = *more;
            if called.is_some() {
                name = called.clone();
            }
        }
        (name.unwrap_or_else(|| self.known.files[file].name.clone()), (line as i64 + by).max(0) as usize)
    }

    /// `__LINE__` and the others.
    fn made(&mut self, which: u32, t: Tok) -> Tok {
        let (k, text) = match which {
            w::LINE_ => (K::Number, self.said(t.at).1.to_string()),
            w::FILE_ => {
                let name = self.said(t.at).0;
                (K::Text, format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")))
            }
            // (the same program built twice is the same)
            w::DATE_ => (K::Text, "\"Jan  1 2026\"".to_string()),
            w::TIME_ => (K::Text, "\"00:00:00\"".to_string()),
            _ => {
                (self.counter, self.counted) = (self.counter + 1, true);
                (K::Number, (self.counter - 1).to_string())
            }
        };
        Tok { at: t.at, v: self.words.made(text.into_bytes()), k, flags: t.flags & SPACE }
    }
}

impl Preprocessor<'_> {
    /// `#line 10 "file"`: what the next line is said to be.
    fn line(&mut self, rest: &[Tok], at: u32) {
        let rest = self.expand_all(rest);
        let number = rest.first().and_then(|t| std::str::from_utf8(self.words.spelling(t)).ok()?.parse::<usize>().ok());
        let Some(number) = number else { return self.problem(at, "`#line` needs a number") };
        let name = rest.get(1).filter(|t| t.k == K::Text).map(|t| String::from_utf8_lossy(self.words.bytes(t.v)).trim_matches('"').to_string());
        let (here, file) = (self.known.line_of(at), self.known.file_at(at));
        self.known.lines.push((at, file, number as i64 - here as i64 - 1, name));
    }

    // ---- directives ----

    /// The line that starts with `#`, after it: `i`. Returns where the next line starts.
    fn directive(&mut self, toks: &Arc<Vec<Tok>>, i: usize, file: usize, conditions: &mut Vec<Condition>) -> usize {
        let mut end = i;
        while toks[end].flags & LINE == 0 {
            end += 1;
        }
        if i == end {
            return end;
        }
        let (name, rest) = (toks[i], &toks[i + 1..end]);
        let on = conditions.last().is_none_or(|c| c.on);
        if name.k != K::Ident {
            if on && name.k != K::Number {
                self.problem(name.at, "a `#` that starts no directive");
            }
            return end;
        }
        match name.v {
            w::IF | w::IFDEF | w::IFNDEF => {
                let holds = on && match name.v {
                    w::IF => self.holds(rest, name.at),
                    _ => match rest.first() {
                        Some(t) if t.k == K::Ident => self.macro_of(t).is_some() == (name.v == w::IFDEF),
                        _ => {
                            self.problem(name.at, "a macro's name is missing here");
                            false
                        }
                    },
                };
                conditions.push(Condition { on: holds, done: holds, outer: on, other: false, at: name.at });
            }
            w::ELIF | w::ELSE | w::ELIFDEF | w::ELIFNDEF => {
                let Some(c) = conditions.last() else {
                    let word = self.words.text(name.v);
                    self.problem(name.at, format!("`#{word}` without `#if`"));
                    return end;
                };
                let open = c.outer && !c.done && !c.other;
                let holds = open && match name.v {
                    w::ELSE => true,
                    w::ELIF => self.holds(rest, name.at),
                    _ => rest.first().is_some_and(|t| self.macro_of(t).is_some() == (name.v == w::ELIFDEF)),
                };
                let c = conditions.last_mut().expect("there's one");
                (c.on, c.done, c.other) = (holds, c.done || holds, c.other || name.v == w::ELSE);
            }
            w::ENDIF => {
                if conditions.pop().is_none() {
                    self.problem(name.at, "`#endif` without `#if`");
                }
            }
            _ if !on => {}
            w::DEFINE => self.define_line(rest, name.at),
            w::UNDEF => {
                if let Some(t) = rest.first().filter(|t| t.k == K::Ident) {
                    self.undefine(t.v);
                }
            }
            w::INCLUDE | w::INCLUDE_NEXT => self.include(rest, name.at, file),
            w::ERROR | w::WARNING => {
                let text = self.made(|maker| maker.text_of(rest, name.at));
                let text = String::from_utf8_lossy(self.words.bytes(text.v)).trim_matches('"').to_string();
                if name.v == w::ERROR {
                    self.problem(name.at, format!("#error {text}"));
                }
            }
            w::PRAGMA => self.pragma(rest, name.at, file),
            w::LINE => self.line(rest, name.at),
            _ => {
                let word = self.words.text(name.v);
                self.problem(name.at, format!("`#{word}` isn't a directive of C"));
            }
        }
        end
    }

    fn define_line(&mut self, rest: &[Tok], at: u32) {
        let Some(name) = rest.first().filter(|t| t.k == K::Ident) else { return self.problem(at, "a macro's name is missing here") };
        if name.v == w::DEFINED {
            return self.problem(name.at, "`defined` can't be a macro");
        }
        let mut params: Option<Vec<u32>> = None;
        let mut variadic = false;
        let mut i = 1;
        if rest.get(1).is_some_and(|t| t.is(P::LParen) && t.flags & SPACE == 0) {
            let mut names = Vec::new();
            i = 2;
            loop {
                match rest.get(i) {
                    Some(t) if t.is(P::RParen) => break,
                    Some(t) if t.is(P::Comma) => {}
                    Some(t) if t.is(P::Dots) => {
                        // (GNU's `args...` names what `...` calls `__VA_ARGS__`)
                        if !rest.get(i - 1).is_some_and(|before| before.k == K::Ident) {
                            names.push(w::VA_ARGS);
                        }
                        variadic = true;
                    }
                    Some(t) if t.k == K::Ident => names.push(t.v),
                    _ => return self.problem(name.at, "the parameters of this macro have no `)`"),
                }
                i += 1;
            }
            i += 1;
            params = Some(names);
        }
        let mut body: Vec<Tok> = rest[i.min(rest.len())..].to_vec();
        if let Some(names) = &params {
            for t in &mut body {
                if t.k == K::Ident
                    && let Some(which) = names.iter().position(|n| *n == t.v)
                {
                    *t = Tok { k: K::Param, v: which as u32, ..*t };
                }
            }
        }
        if let Some(first) = body.first_mut() {
            first.flags &= !SPACE;
        }
        self.define(name.v, What::Tokens, params.map(|p| p.len()), variadic, body, at);
    }

    fn include(&mut self, rest: &[Tok], at: u32, file: usize) {
        let made;
        let mut rest = rest;
        if !rest.first().is_some_and(|t| t.k == K::Text || t.is(P::Lt)) {
            made = self.expand_all(rest);
            rest = &made;
        }
        let (name, quoted) = match rest.first() {
            Some(t) if t.k == K::Text => (String::from_utf8_lossy(self.words.bytes(t.v)).trim_matches('"').to_string(), true),
            Some(t) if t.is(P::Lt) => {
                let mut name = String::new();
                for (i, t) in rest[1..].iter().enumerate() {
                    if t.is(P::Gt) {
                        break;
                    }
                    if i > 0 && t.flags & SPACE != 0 {
                        name.push(' ');
                    }
                    name.push_str(&String::from_utf8_lossy(self.words.spelling(t)));
                }
                (name, false)
            }
            _ => return self.problem(at, "`#include` needs a file: `#include \"name.h\"` or `#include <name.h>`"),
        };
        match self.find(&name, quoted, file) {
            Some(found) => {
                if !self.known.files[found].once {
                    self.read(found);
                }
            }
            None => {
                let mut problem = Problem::new(at, format!("cannot find the file `{name}`"));
                if quoted {
                    problem.help = Some("a file in quotes is looked for next to the file that includes it".into());
                } else {
                    problem.help = Some("a file in `<...>` is one of C's or Windows' own headers; Surf doesn't have this one".into());
                }
                self.problems.push(problem);
            }
        }
    }

    /// The file `name` that an `#include` in `file` asks for, read already or not.
    fn find(&mut self, name: &str, quoted: bool, file: usize) -> Option<usize> {
        let mut tried: Vec<PathBuf> = Vec::new();
        if quoted {
            let folder = self.known.files[file].path.as_deref().and_then(Path::parent).map(Path::to_path_buf).unwrap_or_default();
            tried.push(folder.join(name));
        }
        tried.extend(self.folders.iter().map(|f| f.join(name)));
        for path in tried {
            if let Some(found) = self.by_path.get(&path) {
                return Some(*found);
            }
            if let Ok(text) = crate::fast::read(&path) {
                let shown = path.display().to_string().replace('\\', "/");
                let found = self.add(shown, Some(path.clone()), Box::leak(text.into_boxed_slice()));
                self.by_path.insert(path, found);
                return Some(found);
            }
        }
        let own = PathBuf::from(format!("<{name}>"));
        if let Some(found) = self.by_path.get(&own) {
            return Some(*found);
        }
        let text = headers::text(name)?;
        let found = self.add(format!("<{name}>"), None, text.as_bytes());
        self.by_path.insert(own, found);
        Some(found)
    }

    fn pragma(&mut self, rest: &[Tok], at: u32, file: usize) {
        match rest.first() {
            Some(t) if t.is_word(w::ONCE) => self.known.files[file].once = true,
            Some(t) if t.is_word(w::PACK) => {
                let number = rest.iter().find(|t| t.k == K::Number).and_then(|t| self.words.text(t.v).parse::<u32>().ok());
                if rest.iter().any(|t| t.is_word(w::PUSH)) {
                    self.packs.push(self.pack);
                    self.pack = number.unwrap_or(self.pack);
                } else if rest.iter().any(|t| t.is_word(w::POP)) {
                    self.pack = self.packs.pop().unwrap_or(0);
                } else {
                    self.pack = number.unwrap_or(0);
                }
                self.pack_at = Some(Tok { at, v: self.pack, k: K::Pack, flags: 0 });
            }
            _ => {}
        }
    }

    // ---- `#if` ----

    fn holds(&mut self, line: &[Tok], at: u32) -> bool {
        // (`defined X` and `__has_include(<x>)` first: what they name isn't what it stands for)
        let number = |yes: bool, t: &Tok| Tok { v: if yes { w::ONE } else { w::ZERO }, k: K::Number, ..*t };
        let mut toks = Vec::with_capacity(line.len());
        let mut i = 0;
        while i < line.len() {
            let t = line[i];
            let paren = usize::from(line.get(i + 1).is_some_and(|t| t.is(P::LParen)));
            if t.is_word(w::DEFINED) {
                let Some(name) = line.get(i + 1 + paren).filter(|t| t.k == K::Ident) else {
                    self.problem(t.at, "`defined` needs a macro's name");
                    return false;
                };
                toks.push(number(self.macro_of(name).is_some() || name.v == w::HAS_INCLUDE, &t));
                i += 2 + 2 * paren;
            } else if t.is_word(w::HAS_INCLUDE) && paren == 1 {
                let end = i + line[i..].iter().position(|t| t.is(P::RParen)).unwrap_or(line.len() - i - 1);
                let inside = &line[i + 2..end.max(i + 2)];
                let quoted = inside.first().is_some_and(|t| t.k == K::Text);
                let name: String = inside.iter().map(|t| String::from_utf8_lossy(self.words.spelling(t)).into_owned()).collect();
                let name = name.trim_matches(['"', '<', '>']).to_string();
                let file = self.known.file_at(at);
                toks.push(number(self.find(&name, quoted, file).is_some(), &t));
                i = end + 1;
            } else {
                toks.push(t);
                i += 1;
            }
        }
        let mut toks = self.expand_all(&toks);
        toks.push(Tok { at, v: 0, k: K::End, flags: 0 });
        let mut sum = Sum { toks: &toks, i: 0, words: &self.words, wrong: None };
        let (value, _) = sum.choice(true);
        let wrong = match sum.wrong {
            None if sum.toks[sum.i].k != K::End => Some((sum.toks[sum.i].at, "this isn't part of a condition".to_string())),
            wrong => wrong,
        };
        if let Some((at, why)) = wrong {
            self.problem(at, why);
            return false;
        }
        value != 0
    }
}

/// The condition of an `#if`, worked out: 64-bit numbers, each with a sign or not (`true`: without).
struct Sum<'a> {
    toks: &'a [Tok],
    i: usize,
    words: &'a Words,
    wrong: Option<(u32, String)>,
}

impl Sum<'_> {
    fn eat(&mut self, p: P) -> bool {
        let yes = self.toks[self.i].is(p);
        self.i += usize::from(yes);
        yes
    }

    fn choice(&mut self, used: bool) -> (i64, bool) {
        let (c, u) = self.binary(1, used);
        if !self.eat(P::Question) {
            return (c, u);
        }
        let (a, au) = self.choice(used && c != 0);
        if !self.eat(P::Colon) {
            self.wrong.get_or_insert((self.toks[self.i].at, "`:` is missing here".into()));
        }
        let (b, bu) = self.choice(used && c == 0);
        (if c != 0 { a } else { b }, au || bu)
    }

    fn binary(&mut self, least: u8, used: bool) -> (i64, bool) {
        let (mut a, mut au) = self.unary(used);
        loop {
            let t = self.toks[self.i];
            let Some((level, sign)) = super::expr::level(&t).filter(|(level, _)| *level >= least) else { return (a, au) };
            self.i += 1;
            let used_right = used && !(sign == P::AndAnd && a == 0 || sign == P::OrOr && a != 0);
            let (b, bu) = self.binary(level + 1, used_right);
            let u = au || bu;
            let truth = |yes: bool| (i64::from(yes), false);
            let less = if u { (a as u64) < (b as u64) } else { a < b };
            (a, au) = match sign {
                P::Mul => (a.wrapping_mul(b), u),
                P::Div | P::Rem => {
                    if b == 0 {
                        if used {
                            self.wrong.get_or_insert((t.at, "a division by zero".into()));
                        }
                        (0, u)
                    } else {
                        (match (sign == P::Div, u) {
                            (true, true) => (a as u64 / b as u64) as i64,
                            (false, true) => (a as u64 % b as u64) as i64,
                            (true, false) => a.wrapping_div(b),
                            (false, false) => a.wrapping_rem(b),
                        }, u)
                    }
                }
                P::Add => (a.wrapping_add(b), u),
                P::Sub => (a.wrapping_sub(b), u),
                P::Shl => (a.wrapping_shl(b as u32), au),
                P::Shr => (if au { (a as u64).wrapping_shr(b as u32) as i64 } else { a.wrapping_shr(b as u32) }, au),
                P::Lt => truth(less),
                P::Ge => truth(!less),
                P::Gt => truth(!less && a != b),
                P::Le => truth(less || a == b),
                P::Eq => truth(a == b),
                P::Ne => truth(a != b),
                P::And => (a & b, u),
                P::Xor => (a ^ b, u),
                P::Or => (a | b, u),
                P::AndAnd => truth(a != 0 && b != 0),
                _ => truth(a != 0 || b != 0),
            };
        }
    }

    fn unary(&mut self, used: bool) -> (i64, bool) {
        let t = self.toks[self.i];
        self.i += 1;
        match t.k {
            K::Punct if t.is(P::Not) => (i64::from(self.unary(used).0 == 0), false),
            K::Punct if t.is(P::Sub) => {
                let (a, u) = self.unary(used);
                (a.wrapping_neg(), u)
            }
            K::Punct if t.is(P::Add) => self.unary(used),
            K::Punct if t.is(P::Tilde) => {
                let (a, u) = self.unary(used);
                (!a, u)
            }
            K::Punct if t.is(P::LParen) => {
                let v = self.choice(used);
                if !self.eat(P::RParen) {
                    self.wrong.get_or_insert((self.toks[self.i].at, "`)` is missing here".into()));
                }
                v
            }
            K::Number => match super::expr::whole_number(self.words.text(t.v)) {
                Some((n, unsigned, _)) => (n as i64, unsigned || n > i64::MAX as u64),
                None => {
                    self.wrong.get_or_insert((t.at, "a whole number is needed in a condition".into()));
                    (0, false)
                }
            },
            K::Char => (super::expr::char_value(self.words.bytes(t.v)).unwrap_or(0), false),
            // (a word that's no macro is 0)
            K::Ident => {
                if self.toks[self.i].is(P::LParen) {
                    let name = self.words.text(t.v);
                    self.wrong.get_or_insert((t.at, format!("there's no macro `{name}` here")));
                }
                (i64::from(t.v == w::TRUE), false)
            }
            _ => {
                self.i -= 1;
                self.wrong.get_or_insert((t.at, "a condition is missing here".into()));
                (0, false)
            }
        }
    }
}
