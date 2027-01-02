//! Compile errors, reported the way Rust's compiler reports them: what went wrong, where
//! (`file:line:column`), the source line with the spot underlined, and a hint when there is one.
//!
//! ```text
//! error: cannot find variable `totl` in this scope
//!  --> sum.sf:4:11
//!   |
//! 4 |     print(totl);
//!   |           ^^^^ not found in this scope
//!   |
//!   = help: a variable with a similar name exists: `total`
//! ```

use std::fmt;
use std::sync::Arc;

/// A piece of the source: character offsets, `end` exclusive. An empty span is a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Span {
        Span { start, end: end.max(start) }
    }

    /// A single position (reported as one character).
    pub fn at(pos: usize) -> Span {
        Span { start: pos, end: pos }
    }
}

#[derive(Debug, Clone)]
struct Label {
    span: Span,
    message: String,
    /// the spot the error is about (`^^^`); other labels add context (`---`)
    primary: bool,
}

/// One error: a message, the places in the source it's about, and help.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    message: String,
    labels: Vec<Label>,
    notes: Vec<String>,
    /// already reported in another form (e.g. a bad character the lexer flagged): not shown
    silent: bool,
}

/// `message` with functions' names as the program writes them (see `clib::OWN`).
fn shown(message: impl Into<String>) -> String {
    let message = message.into();
    if message.contains(crate::frontend::clib::OWN) { message.replace(crate::frontend::clib::OWN, "") } else { message }
}

impl Diagnostic {
    pub fn error(message: impl Into<String>) -> Diagnostic {
        Diagnostic { message: shown(message), labels: Vec::new(), notes: Vec::new(), silent: false }
    }

    /// An error that was already reported some other way; parsing still has to stop and recover.
    pub fn silent() -> Diagnostic {
        Diagnostic { silent: true, ..Diagnostic::error("") }
    }

    /// Underline `span` with `^^^` and `message`: the place the error is about.
    pub fn label(mut self, span: Span, message: impl Into<String>) -> Diagnostic {
        self.labels.push(Label { span, message: shown(message), primary: true });
        self
    }

    /// Underline `span` with `---` and `message`: a related place, for context.
    pub fn secondary(mut self, span: Span, message: impl Into<String>) -> Diagnostic {
        self.labels.push(Label { span, message: shown(message), primary: false });
        self
    }

    pub fn help(mut self, message: impl Into<String>) -> Diagnostic {
        self.notes.push(format!("help: {}", shown(message)));
        self
    }

    pub fn note(mut self, message: impl Into<String>) -> Diagnostic {
        self.notes.push(format!("note: {}", shown(message)));
        self
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn is_silent(&self) -> bool {
        self.silent
    }

    /// Where the error is (its first `^^^` label), if it has a place in the source.
    pub fn span(&self) -> Option<Span> {
        self.labels.iter().find(|l| l.primary).or(self.labels.first()).map(|l| l.span)
    }

    /// The error as text, with source lines from `source`, which `file` names.
    pub fn render(&self, file: &str, source: &str) -> String {
        self.render_in(&Sources::single(file, source))
    }

    /// The error as text, with source lines from the program's files `sources`: those of the file
    /// the error is in first (`-->`), then those of each other file a label is in (`:::`).
    pub fn render_in(&self, sources: &Sources) -> String {
        let mut labels: Vec<&Label> = self.labels.iter().collect();
        labels.sort_by_key(|l| (l.span.start, !l.primary));
        // each file's labels, with spans from the start of its text; the error's file first
        let first = self.span().map(|at| sources.file_at(at.start));
        let mut groups: Vec<(usize, Vec<Label>)> = Vec::new();
        for label in labels {
            let f = sources.file_at(label.span.start);
            let start = sources.files.get(f).map_or(0, |file| file.start);
            let shifted = Label { span: Span::new(label.span.start - start, label.span.end.saturating_sub(start)), ..label.clone() };
            match groups.iter_mut().find(|(g, _)| *g == f) {
                Some((_, group)) => group.push(shifted),
                None => groups.push((f, vec![shifted])),
            }
        }
        groups.sort_by_key(|(f, _)| Some(*f) != first);
        let texts: Vec<(usize, Source)> = groups.iter().map(|(f, _)| (*f, Source::of(sources, *f))).collect();
        let source = |f: usize| &texts.iter().find(|(g, _)| *g == f).unwrap().1;
        let width = groups
            .iter()
            .flat_map(|(f, group)| group.iter().map(move |l| (*f, l.span.start)))
            .map(|(f, at)| source(f).line_of(at).to_string().len())
            .max()
            .unwrap_or(1);
        let pad = " ".repeat(width);

        let mut out = format!("error: {}\n", self.message);
        if let Some(at) = self.span() {
            for (k, (f, group)) in groups.iter().enumerate() {
                let src = source(*f);
                let name = sources.files.get(*f).map_or("", |file| file.name.as_str());
                let shown_at = if k == 0 { at.start - sources.files.get(*f).map_or(0, |file| file.start) } else { group[0].span.start };
                let line = src.line_of(shown_at);
                let column = shown_at - src.line_start(line) + 1;
                if k == 0 {
                    out.push_str(&format!("{pad}--> {name}:{line}:{column}\n"));
                } else {
                    out.push_str(&format!("{pad} |\n{pad}::: {name}:{line}:{column}\n"));
                }
                out.push_str(&format!("{pad} |\n"));
                let labels: Vec<&Label> = group.iter().collect();
                let mut previous: Option<usize> = None;
                let mut i = 0;
                while i < labels.len() {
                    let line = src.line_of(labels[i].span.start);
                    if previous.is_some_and(|p| line > p + 1) {
                        out.push_str("...\n");
                    }
                    let first = i;
                    while i < labels.len() && src.line_of(labels[i].span.start) == line {
                        i += 1;
                    }
                    let (text, start) = around(src.line_text(line), src.line_start(line), &labels[first..i]);
                    push_line(&mut out, format!("{line:>width$} | {}", expand_tabs(&text)));
                    for row in underlines(&labels[first..i], &text, start) {
                        push_line(&mut out, format!("{pad} | {row}"));
                    }
                    previous = Some(line);
                }
            }
        }
        if !self.notes.is_empty() {
            out.push_str(&format!("{pad} |\n"));
            for note in &self.notes {
                out.push_str(&format!("{pad} = {note}\n"));
            }
        }
        out
    }
}

/// What's shown of a line (`text`, from `start` on): all of it, or of a long one (a whole program on one line) what's around `labels`,
/// with `...` for the rest; and where a line of just that would start.
fn around<'t>(text: &'t [char], start: usize, labels: &[&Label]) -> (std::borrow::Cow<'t, [char]>, usize) {
    const LONG: usize = 240;
    const BESIDE: usize = 80;
    if text.len() <= LONG {
        return (text.into(), start);
    }
    let main = labels.iter().find(|l| l.primary).unwrap_or(&labels[0]);
    let at = |pos: usize| pos.saturating_sub(start).min(text.len());
    let near = |l: &&&Label| at(l.span.start).abs_diff(at(main.span.start)) <= BESIDE;
    let from = labels.iter().filter(near).map(|l| at(l.span.start)).min().unwrap_or(0).saturating_sub(BESIDE);
    let to = labels.iter().filter(near).map(|l| at(l.span.end)).max().unwrap_or(0).min(from + LONG - BESIDE) + BESIDE;
    let (from, to) = (if from <= 3 { 0 } else { from }, if to + 3 >= text.len() { text.len() } else { to });
    let dots = |some: bool| if some { &['.', '.', '.'][..] } else { &[] };
    let shown = [dots(from > 0), &text[from..to], dots(to < text.len())].concat();
    (shown.into(), start + from - if from > 0 { 3 } else { 0 })
}

/// The rows under one source line: `^^^`/`---` under each label, with its message. Labels that
/// don't overlap share the first row, and the earlier ones hang their messages below it:
///
/// ```text
/// fn add(a, a) -> int {
///        -  ^ used again here
///        |
///        first used here
/// ```
fn underlines(labels: &[&Label], text: &[char], line_start: usize) -> Vec<String> {
    // (column, width) of each label on the displayed line
    let marks: Vec<(usize, usize)> = labels
        .iter()
        .map(|label| {
            let start = label.span.start.saturating_sub(line_start).min(text.len());
            let end = (label.span.end.saturating_sub(line_start)).min(text.len()).max(start);
            (display_width(&text[..start]), display_width(&text[start..end]).max(1))
        })
        .collect();
    let mark = |label: &Label| if label.primary { "^" } else { "-" };
    let pad_to = |row: &mut String, column: usize| {
        while row.chars().count() < column {
            row.push(' ');
        }
    };

    let apart = marks.windows(2).all(|w| w[0].0 + w[0].1 < w[1].0);
    if labels.len() == 1 || !apart {
        return labels
            .iter()
            .zip(&marks)
            .map(|(label, &(column, width))| format!("{}{} {}", " ".repeat(column), mark(label).repeat(width), label.message))
            .collect();
    }

    let mut rows = Vec::new();
    let mut row = String::new();
    for (label, &(column, width)) in labels.iter().zip(&marks) {
        pad_to(&mut row, column);
        row.push_str(&mark(label).repeat(width));
    }
    row.push(' ');
    row.push_str(&labels[labels.len() - 1].message);
    rows.push(row);

    let hanging = labels.len() - 1;
    let pipes = |count: usize| {
        let mut row = String::new();
        for &(column, _) in &marks[..count] {
            pad_to(&mut row, column);
            row.push('|');
        }
        row
    };
    rows.push(pipes(hanging));
    for k in (0..hanging).rev() {
        let mut row = pipes(k);
        pad_to(&mut row, marks[k].0);
        row.push_str(&labels[k].message);
        rows.push(row);
    }
    rows
}

fn push_line(out: &mut String, line: String) {
    out.push_str(line.trim_end());
    out.push('\n');
}

/// Tabs are shown as 4 spaces, so underlines line up.
fn expand_tabs(text: &[char]) -> String {
    text.iter().map(|&c| if c == '\t' { "    ".to_string() } else { c.to_string() }).collect()
}

fn display_width(text: &[char]) -> usize {
    text.iter().map(|&c| if c == '\t' { 4 } else { 1 }).sum()
}

/// One file of a program: its name, and where its text is in [`Sources::text`].
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub start: usize,
    pub end: usize,
    /// one of Surf's libraries (a program's own file may be named as one is: `lists.sf`)
    pub library: bool,
    /// whether what's read of it may use math, if that's known without looking through its text
    pub math: Option<bool>,
    /// where its lines end, once that's asked
    lines: std::sync::OnceLock<Vec<usize>>,
}

/// The text of every file of a program (and of the names defined on the command line), one after
/// another: spans are offsets into it.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    pub text: Arc<Vec<char>>,
    pub files: Vec<SourceFile>,
    /// the file the program starts from
    pub main: usize,
}

/// Where the line endings are in `text`.
pub fn line_ends(text: &[char]) -> Vec<usize> {
    text.iter().enumerate().filter(|(_, c)| **c == '\n').map(|(i, _)| i).collect()
}

/// How many characters there's room for after a file's, when there's none.
const ROOM: usize = 1 << 17;

impl Sources {
    /// A program of one file.
    pub fn single(name: &str, text: &str) -> Sources {
        let mut sources = Sources::default();
        sources.add(name, text);
        sources
    }

    /// Make room for `more` characters.
    pub fn reserve(&mut self, more: usize) {
        Arc::make_mut(&mut self.text).reserve(more);
    }

    /// Whether what's at `offset` is in one of Surf's libraries.
    pub fn in_library(&self, offset: usize) -> bool {
        self.files.get(self.file_at(offset)).is_some_and(|f| f.library)
    }

    /// Add file `name` with `text` (and a line ending after it); returns its number.
    pub fn add(&mut self, name: &str, text: &str) -> usize {
        let mut chars: Vec<char> = Vec::with_capacity(text.len() + 1);
        chars.extend(text.chars());
        chars.push('\n');
        self.put(name, chars.len(), |all| all.extend_from_slice(&chars))
    }

    /// `add`, for a text of plain letters (ASCII).
    pub fn add_plain(&mut self, name: &str, text: &str) -> usize {
        self.put(name, text.len() + 1, |all| {
            all.extend(text.bytes().map(char::from));
            all.push('\n');
        })
    }

    /// `add`, with the text as characters, the line ending after it among them, and where its line endings are.
    pub fn add_read(&mut self, name: &str, chars: &[char], ends: Vec<usize>) -> usize {
        let file = self.put(name, chars.len(), |all| all.extend_from_slice(chars));
        self.files[file].lines = ends.into();
        file
    }

    /// Add file `name`, `len` characters that `write` puts after the text of the others.
    fn put(&mut self, name: &str, len: usize, write: impl FnOnce(&mut Vec<char>)) -> usize {
        let start = self.text.len();
        let text = Arc::make_mut(&mut self.text);
        // (room for the files after it at once, what isn't used of it no memory: a text that grows is copied each time)
        if text.capacity() - start < len {
            text.reserve(len + ROOM);
        }
        write(text);
        self.files.push(SourceFile { name: name.to_string(), start, end: self.text.len(), library: false, math: None, lines: Default::default() });
        self.files.len() - 1
    }

    /// Whether the program may use math, by its text and that of its libraries (see `runtime::text_wants_math`).
    pub fn want_math(&self) -> bool {
        self.files.iter().any(|f| f.math.unwrap_or_else(|| crate::frontend::runtime::text_wants_math(&self.text[f.start..f.end])))
    }

    /// The number of the file holding offset `pos`.
    pub fn file_at(&self, pos: usize) -> usize {
        // (each file starts after the one before it)
        self.files.partition_point(|f| f.start <= pos).saturating_sub(1)
    }

    /// The text of file `f`.
    pub fn file_text(&self, f: usize) -> String {
        self.files.get(f).map_or_else(|| self.text.iter().collect(), |file| self.text[file.start..file.end.min(self.text.len())].iter().collect())
    }

    /// `file:line:column` of offset `pos`.
    pub fn location(&self, pos: usize) -> String {
        let f = self.file_at(pos);
        let Some(file) = self.files.get(f) else { return ":1:1".to_string() };
        let (name, start) = (&file.name, file.start);
        let before = &self.text[start..pos.min(self.text.len()).max(start)];
        let ends = file.lines.get_or_init(|| line_ends(&self.text[start..file.end]));
        let line = ends.partition_point(|&at| at < pos.saturating_sub(start)) + 1;
        let column = before.iter().rev().take_while(|&&c| c != '\n').count() + 1;
        format!("{name}:{line}:{column}")
    }
}

/// A file split into lines (1-based), by character offset.
struct Source<'s> {
    chars: &'s [char],
    /// where each line ends
    ends: std::borrow::Cow<'s, [usize]>,
}

impl<'s> Source<'s> {
    /// File `f` of `sources` (its line endings are looked for once, however many errors there are).
    fn of(sources: &'s Sources, f: usize) -> Source<'s> {
        match sources.files.get(f) {
            Some(file) => {
                let chars = &sources.text[file.start..file.end.min(sources.text.len())];
                Source { chars, ends: file.lines.get_or_init(|| line_ends(chars)).as_slice().into() }
            }
            None => Source { chars: &sources.text, ends: line_ends(&sources.text).into() },
        }
    }

    fn line_of(&self, pos: usize) -> usize {
        self.ends.partition_point(|&end| end < pos) + 1
    }

    fn line_start(&self, line: usize) -> usize {
        line.checked_sub(2).map_or(0, |before| self.ends[before] + 1)
    }

    /// The line's characters, without its line ending.
    fn line_text(&self, line: usize) -> &'s [char] {
        let start = self.line_start(line);
        let mut end = self.ends.get(line - 1).copied().unwrap_or(self.chars.len());
        if end > start && self.chars.get(end - 1) == Some(&'\r') {
            end -= 1;
        }
        &self.chars[start..end.max(start)]
    }
}

/// Everything wrong with one source file.
#[derive(Debug, Clone)]
pub struct CompileError {
    sources: Sources,
    diagnostics: Vec<Diagnostic>,
}

impl CompileError {
    pub fn new(source: &str, diagnostics: Vec<Diagnostic>) -> CompileError {
        CompileError { sources: Sources::single("", source), diagnostics }
    }

    /// The errors of a program made of `sources`.
    pub fn in_sources(sources: Sources, diagnostics: Vec<Diagnostic>) -> CompileError {
        CompileError { sources, diagnostics }
    }

    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Every error, then a summary line, naming the program's first file `file` (also the name of
    /// a file without one).
    pub fn render(&self, file: &str) -> String {
        let mut sources = self.sources.clone();
        for f in &mut sources.files {
            if f.name.is_empty() {
                f.name = file.to_string();
            }
        }
        if let Some(main) = sources.files.get_mut(sources.main) {
            main.name = file.to_string();
        }
        let mut out = String::new();
        for d in &self.diagnostics {
            out.push_str(&d.render_in(&sources));
            out.push('\n');
        }
        let n = self.diagnostics.len();
        out.push_str(&format!("error: could not compile `{file}` due to {n} previous error{}\n", if n == 1 { "" } else { "s" }));
        out
    }
}

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.render("input.sf"))
    }
}

impl std::error::Error for CompileError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_like_rustc() {
        let src = "fn main() {\n    let total = 1;\n    print(totl);\n}\n";
        let at = src.find("totl").unwrap();
        let d = Diagnostic::error("cannot find variable `totl` in this scope")
            .label(Span::new(at, at + 4), "not found in this scope")
            .help("a variable with a similar name exists: `total`");
        assert_eq!(
            d.render("sum.sf", src),
            "error: cannot find variable `totl` in this scope\n \
             --> sum.sf:3:11\n  \
              |\n\
             3 |     print(totl);\n  \
              |           ^^^^ not found in this scope\n  \
              |\n  \
              = help: a variable with a similar name exists: `total`\n"
        );
    }

    #[test]
    fn secondary_labels_tabs_and_crlf() {
        let src = "fn f() {}\r\n\r\n\r\nfn f() {}\r\n\tx\r\n";
        let second = src.rfind("f()").unwrap();
        let d = Diagnostic::error("the function `f` is defined twice")
            .label(Span::new(second, second + 1), "defined again here")
            .secondary(Span::new(3, 4), "first defined here");
        assert_eq!(
            d.render("t.sf", src),
            "error: the function `f` is defined twice\n \
             --> t.sf:4:4\n  \
              |\n\
             1 | fn f() {}\n  \
              |    - first defined here\n\
             ...\n\
             4 | fn f() {}\n  \
              |    ^ defined again here\n"
        );
        let x = src.find('x').unwrap();
        let d = Diagnostic::error("e").label(Span::at(x), "");
        assert!(d.render("t.sf", src).contains("5 |     x\n  |     ^\n"));
    }

    #[test]
    fn labels_on_one_line_share_a_row() {
        let src = "f(aa, bb, cc)\n";
        let d = Diagnostic::error("e")
            .secondary(Span::new(2, 4), "one")
            .secondary(Span::new(6, 8), "two")
            .label(Span::new(10, 12), "three");
        assert_eq!(
            d.render("t.sf", src),
            "error: e\n \
             --> t.sf:1:11\n  \
              |\n\
             1 | f(aa, bb, cc)\n  \
              |   --  --  ^^ three\n  \
              |   |   |\n  \
              |   |   two\n  \
              |   one\n"
        );
    }

    #[test]
    fn end_of_file_and_no_location() {
        let src = "fn main() {";
        let d = Diagnostic::error("eof").label(Span::at(src.len()), "here");
        assert!(d.render("t.sf", src).contains("1 | fn main() {\n  |            ^ here\n"));
        let d = Diagnostic::error("`main` function not found").help("add one");
        assert_eq!(d.render("t.sf", src), "error: `main` function not found\n  |\n  = help: add one\n");
    }
}
