//! A big program's functions read on several threads, ahead of their turn. The program's items are read in
//! order (`parse_items`); where many functions follow each other they're read in parts, a parser for each
//! thread, and what each part has is added to the program's in its turn. What a function means doesn't
//! depend on those before it but for a few things (a lambda's number, a name used twice): a part with
//! one of those is left to be read in order, as is one with an error.

use crate::frontend::names::Name;
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many tokens are worth a thread.
const TOKENS: usize = 8000;

/// Functions one after another, nothing between them: the token each starts at, and the one after the last.
pub(super) struct Run {
    starts: Vec<usize>,
    names: Vec<Name>,
}

/// What's read of a part of a run: tokens `from..to`.
pub(super) struct Part {
    from: usize,
    to: usize,
    functions: usize,
    read: Option<Box<Read>>,
}

/// What reading functions adds to a parser.
struct Read {
    nodes: Vec<IRNode>,
    functions: HashMap<Name, (Vec<(Name, Type)>, Type)>,
    function_spans: HashMap<Name, Span>,
    written: Vec<(Name, usize, usize, usize)>,
    function_info: HashMap<Name, FuncInfo>,
    vars: HashMap<Name, VarInfo>,
    checks: Pieces<Check>,
    func_decls: HashMap<Name, Vec<Decl>>,
    loop_vars: HashMap<Name, (Name, Span)>,
    const_pointees: HashMap<Name, Span>,
    undeclared: Vec<(Name, String, Span)>,
    calls: Vec<CallSite>,
    probed_copies: Vec<Name>,
    method_sites: Vec<(Name, usize)>,
    global_uses: Vec<(Name, String, Span)>,
    constants: HashMap<Name, i64>,
    flows: Pieces<Flow>,
    optionals: Vec<&'static super::super::structs::EnumDef>,
    float_texts: HashMap<u64, Option<Name>>,
    /// what the generic structs made without their types say (see `Defs::says`)
    says: HashMap<Name, (usize, super::super::generics::Says)>,
    c_heap: bool,
    raw_bytes: bool,
}

/// How much of what only items other than functions add a parser has.
type Items = [usize; 9];

impl Parser {
    /// The runs of functions big enough to be read on several threads.
    pub(super) fn runs(&self) -> VecDeque<Run> {
        let mut runs = VecDeque::new();
        let tokens = self.lexer.tokens();
        if crate::fast::threads(tokens.len(), TOKENS) < 2 {
            return runs;
        }
        let input = &self.lexer.input;
        let word = |i: usize| match tokens.get(i) {
            Some((Token::Identifier(w), _)) => Some(w.as_str()),
            _ => None,
        };
        let line_start = |i: usize| tokens.get(i).is_some_and(|(_, at)| at.start == 0 || input.get(at.start - 1) == Some(&'\n'));
        // the name of the function that starts at token `i`, at the start of a line: `fn add`, `pub fn add`, `int add(`
        let starts = |i: usize| {
            let first = word(i).filter(|_| line_start(i))?;
            let i = if matches!(first, "pub" | "export") { i + 1 } else { i };
            if word(i)? == "fn" {
                return word(i + 1);
            }
            let known = type_named(first).is_some() || self.struct_names.contains(first) || self.aliases.contains_key(first);
            let mut name = i + 1;
            while matches!(tokens.get(name), Some((Token::Star, _))) {
                name += 1;
            }
            (known && matches!(tokens.get(name + 1), Some((Token::LParen, _)))).then(|| word(name)).flatten()
        };
        let mut i = 0;
        let mut depth = 0usize;
        while i < tokens.len() {
            let mut run = Run { starts: Vec::new(), names: Vec::new() };
            while depth == 0
                && let Some(name) = starts(i)
            {
                run.starts.push(i);
                run.names.push(name.into());
                // (it goes on to what starts a line outside brackets, whether its body is in braces or
                // indented, Python's way; a body's `{` can start one too)
                let mut open = 0usize;
                while let Some((token, _)) = tokens.get(i) {
                    match token {
                        Token::LBrace | Token::LParen | Token::LBracket => open += 1,
                        Token::RBrace | Token::RParen | Token::RBracket => open = open.saturating_sub(1),
                        Token::EOF => break,
                        _ => {}
                    }
                    i += 1;
                    if open == 0 && line_start(i) && tokens[i].0 != Token::LBrace {
                        break;
                    }
                }
            }
            if let Some(first) = run.starts.first().copied() {
                if crate::fast::threads(i - first, TOKENS) > 1 && run.starts.len() > 1 && i < tokens.len() {
                    run.starts.push(i);
                    runs.push_back(run);
                }
                continue;
            }
            match tokens[i].0 {
                Token::LBrace => depth += 1,
                Token::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            i += 1;
        }
        runs
    }

    /// Where the current token is among the program's.
    fn token_index(&self) -> usize {
        self.lexer.next.saturating_sub(1 + self.peeked.len())
    }

    /// The parts of the next of `runs`, if it starts at the current token.
    pub(super) fn read_ahead(&self, runs: &mut VecDeque<Run>) -> VecDeque<Part> {
        let at = self.token_index();
        while runs.front().is_some_and(|run| run.starts[0] < at) {
            runs.pop_front();
        }
        if runs.front().is_none_or(|run| run.starts[0] != at) || self.lexer.tokens()[at].1 != self.cur_span {
            return VecDeque::new();
        }
        let Run { starts, names } = runs.pop_front().expect("one is there");
        let end = *starts.last().expect("it has functions");
        // the functions of the run by where they start, for those that ask what came before (see `defined`)
        let mut before: HashMap<Name, usize> = self.functions.keys().map(|name| (name.clone(), 0)).collect();
        for (name, start) in names.into_iter().zip(&starts) {
            before.entry(name).or_insert(*start + 1);
        }
        let before = Arc::new(before);
        let threads = crate::fast::threads(end - at, TOKENS);
        let each = (end - at).div_ceil(threads * 4);
        let mut parts: Vec<(usize, usize, usize)> = Vec::new();
        let (mut from, mut functions) = (at, 0);
        for start in &starts[1..] {
            functions += 1;
            if start - from >= each || *start == end {
                parts.push((from, *start, functions));
                (from, functions) = (*start, 0);
            }
        }
        let next = AtomicUsize::new(0);
        let read = crate::fast::abreast(threads, |_| {
            let mut reader = self.reader(&before);
            let mut read = Vec::new();
            while let Some((from, to, functions)) = parts.get(next.fetch_add(1, Ordering::Relaxed)) {
                read.push(Part { from: *from, to: *to, functions: *functions, read: reader.part(self, *from, *to, *functions).map(Box::new) });
            }
            read
        });
        let mut parts: Vec<Part> = read.into_iter().flatten().collect();
        parts.sort_by_key(|part| part.from);
        parts.into()
    }

    /// Whether the program has a function `name` of its own, above what's being read.
    pub(super) fn defined(&self, name: &str) -> bool {
        let own = super::super::clib::own(name);
        let name = own.as_deref().unwrap_or(name);
        self.functions.contains_key(name) || self.before.as_ref().is_some_and(|(before, from)| before.get(name).is_some_and(|at| at <= from))
    }

    /// What's added only by items that aren't functions, and by what must be read in order.
    pub(super) fn items_read(&self) -> Items {
        let defs = &self.defs;
        [
            self.globals.len() + self.global_inits.len(),
            defs.structs.len() + defs.traits.len() + defs.enums.len(),
            defs.methods.len(),
            defs.impls.len() + defs.bases.len(),
            self.enum_constants.len(),
            self.impl_methods.len() + self.assigned_fields.len(),
            self.atomic_vars.len(),
            self.struct_names.len() + self.aliases.len(),
            defs.moving.len(),
        ]
    }

    /// A parser that reads functions of this one's program.
    fn reader(&self, before: &Arc<HashMap<Name, usize>>) -> Parser {
        let mut lexer = self.lexer.clone();
        lexer.errors.clear();
        let mut defs = self.defs.clone();
        defs.optionals = Arc::new(std::sync::RwLock::new(self.defs.optionals.read().unwrap().clone()));
        defs.float_texts = HashMap::default();
        (defs.c_heap, defs.raw_bytes) = (false, false);
        Parser {
            file: self.file.clone(),
            is_runtime: self.is_runtime,
            defs,
            struct_names: self.struct_names.clone(),
            trait_names: self.trait_names.clone(),
            struct_aliases: self.struct_aliases.clone(),
            aliases: self.aliases.clone(),
            alias_cycles: self.alias_cycles.clone(),
            alias_spans: self.alias_spans.clone(),
            newtype_names: self.newtype_names.clone(),
            enum_infos: self.enum_infos.clone(),
            variant_owners: self.variant_owners.clone(),
            enum_constants: self.enum_constants.clone(),
            method_names: self.method_names.clone(),
            globals: self.globals.clone(),
            global_names: self.global_names.clone(),
            function_names: self.function_names.clone(),
            probing: self.probing,
            class_members: self.class_members.clone(),
            first_pass: self.first_pass,
            first_whole: self.first_whole,
            own_structs: self.own_structs,
            before: Some((before.clone(), 0)),
            ..Parser::from_stream(lexer)
        }
    }

    /// What tokens `from..to` have, `functions` functions of `program`, if they can be read ahead.
    fn part(&mut self, program: &Parser, from: usize, to: usize, functions: usize) -> Option<Read> {
        // (what's known of the globals above)
        for var in program.globals.values() {
            let ir = &var.ir;
            if let Some(info) = program.vars.get(ir) {
                self.vars.insert(ir.clone(), info.clone());
            }
            if let Some(at) = program.const_pointees.get(ir) {
                self.const_pointees.insert(ir.clone(), *at);
            }
            if let Some(n) = program.constants.get(ir) {
                self.constants.insert(ir.clone(), *n);
            }
        }
        self.lexer.next = from;
        self.lexer.end = to;
        self.peeked.clear();
        (self.cur_token, self.cur_span) = self.lexer.next_token();
        self.prev_end = if from > 0 { self.lexer.tokens()[from - 1].1.end } else { 0 };
        self.before.as_mut().expect("a reader's").1 = from;
        let mut nodes = Vec::new();
        while self.cur_token != Token::EOF && self.errors.is_empty() {
            self.parse_item(&mut nodes);
        }
        let known = self.defs.optionals.read().unwrap().clone();
        let read = Read {
            nodes,
            functions: std::mem::take(&mut self.functions),
            function_spans: std::mem::take(&mut self.function_spans),
            written: std::mem::take(&mut self.written),
            function_info: std::mem::take(&mut self.function_info),
            vars: std::mem::take(&mut self.vars),
            checks: std::mem::take(&mut self.checks),
            func_decls: std::mem::take(&mut self.func_decls),
            loop_vars: std::mem::take(&mut self.loop_vars),
            const_pointees: std::mem::take(&mut self.const_pointees),
            undeclared: std::mem::take(&mut self.undeclared),
            calls: std::mem::take(&mut self.calls),
            probed_copies: std::mem::take(&mut self.probed_copies),
            method_sites: std::mem::take(&mut self.method_sites),
            global_uses: std::mem::take(&mut self.global_uses),
            constants: std::mem::take(&mut self.constants),
            flows: std::mem::take(&mut self.flows),
            optionals: known,
            float_texts: std::mem::take(&mut self.defs.float_texts),
            says: std::mem::take(&mut self.defs.says),
            c_heap: std::mem::take(&mut self.defs.c_heap),
            raw_bytes: std::mem::take(&mut self.defs.raw_bytes),
        };
        let ordered = self.lambda_count > 0 || !self.lifted.is_empty() || !self.lambda_values.is_empty() || !self.lambda_writes.is_empty();
        let whole = self.errors.is_empty()
            && !ordered
            && read.function_spans.len() == functions
            && read.nodes.len() == functions
            && read.nodes.iter().all(|n| matches!(n, IRNode::Function { .. }))
            && self.items_read() == program.items_read_for_functions();
        if !whole {
            // (what a reader has now isn't a function's alone: the next part starts afresh)
            let before = self.before.take().expect("a reader's").0;
            *self = program.reader(&before);
        }
        whole.then_some(read)
    }

    /// `items_read` as a reader starts with it: without what's only ever added to.
    fn items_read_for_functions(&self) -> Items {
        let mut items = self.items_read();
        items[0] -= self.global_inits.len();
        items[5] = 0;
        items[6] = 0;
        items
    }

    /// Add what all of `parts` have to what's read, each table on a thread of its own, if all were read ahead and
    /// no function in them has a name used before; go on after the last.
    pub(super) fn take_parts(&mut self, parts: &mut VecDeque<Part>, nodes: &mut Vec<IRNode>) -> bool {
        let mut names: HashSet<&Name> = HashSet::default();
        let own = |part: &Part| part.read.as_ref().is_some_and(|read| read.optionals.is_empty() && read.probed_copies.is_empty());
        if !parts.front().is_some_and(|part| self.at_part(part)) || !parts.iter().all(own) {
            return false;
        }
        let mut spans = parts.iter().filter_map(|part| part.read.as_ref()).flat_map(|read| read.function_spans.keys());
        if spans.any(|name| self.function_spans.contains_key(name) || !names.insert(name)) {
            return false;
        }
        let functions = names.len();
        let to = parts.back().expect("one at least").to;
        let reads: Vec<Read> = parts.drain(..).filter_map(|part| part.read.map(|read| *read)).collect();
        let mut checks = self.checks.len();
        let (mut signatures, mut infos, mut vars, mut decls) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for read in reads {
            let first = checks;
            checks += read.checks.len();
            nodes.extend(read.nodes);
            signatures.push(read.functions);
            infos.push(read.function_info);
            vars.push(read.vars);
            decls.push(read.func_decls);
            self.function_spans.extend(read.function_spans);
            self.written.extend(read.written);
            self.checks.append(read.checks);
            self.loop_vars.extend(read.loop_vars);
            self.const_pointees.extend(read.const_pointees);
            self.undeclared.extend(read.undeclared);
            self.calls.extend(read.calls.into_iter().map(|call| CallSite { checks: call.checks + first, ..call }));
            self.method_sites.extend(read.method_sites.into_iter().map(|(func, at)| (func, at + first)));
            self.global_uses.extend(read.global_uses);
            self.constants.extend(read.constants);
            self.flows.append(read.flows);
            self.defs.says.extend(read.says);
            for (bits, text) in read.float_texts {
                self.defs.float_texts.entry(bits).and_modify(|t| if *t != text { *t = None }).or_insert(text);
            }
            self.defs.c_heap |= read.c_heap;
            self.defs.raw_bytes |= read.raw_bytes;
        }
        crate::fast::together(functions, 4, |at_once| {
            let all = &mut self.vars;
            at_once.start(move || {
                all.reserve(vars.iter().map(|v| v.len()).sum());
                vars.into_iter().for_each(|v| all.extend(v));
            });
            let all = &mut self.function_info;
            at_once.start(move || {
                all.reserve(functions);
                infos.into_iter().for_each(|i| all.extend(i));
            });
            let all = &mut self.func_decls;
            at_once.start(move || decls.into_iter().flatten().for_each(|(func, d)| all.entry(func).or_default().extend(d)));
            self.functions.reserve(functions);
            signatures.into_iter().for_each(|s| self.functions.extend(s));
        });
        self.go_on_after(to);
        true
    }

    /// Go on after token `to - 1`.
    fn go_on_after(&mut self, to: usize) {
        self.lexer.next = to;
        self.peeked.clear();
        self.prev_end = self.lexer.tokens()[to - 1].1.end;
        (self.cur_token, self.cur_span) = self.lexer.next_token();
    }

    /// Add what `part` has to what's read, if it was read ahead and nothing in it was read before; go on after it.
    pub(super) fn take_part(&mut self, part: &mut Part, nodes: &mut Vec<IRNode>) -> bool {
        let to = part.to;
        let Some(read) = part.read.take() else { return false };
        if read.function_spans.keys().any(|name| self.function_spans.contains_key(name)) {
            return false;
        }
        let read = *read;
        let checks = self.checks.len();
        nodes.extend(read.nodes);
        self.functions.extend(read.functions);
        self.function_spans.extend(read.function_spans);
        self.written.extend(read.written);
        self.function_info.extend(read.function_info);
        self.vars.extend(read.vars);
        self.checks.append(read.checks);
        for (func, decls) in read.func_decls {
            self.func_decls.entry(func).or_default().extend(decls);
        }
        self.loop_vars.extend(read.loop_vars);
        self.const_pointees.extend(read.const_pointees);
        self.undeclared.extend(read.undeclared);
        self.calls.extend(read.calls.into_iter().map(|call| CallSite { checks: call.checks + checks, ..call }));
        for copy in read.probed_copies {
            if !self.probed_copies.contains(&copy) {
                self.probed_copies.push(copy);
            }
        }
        self.method_sites.extend(read.method_sites.into_iter().map(|(func, at)| (func, at + checks)));
        self.global_uses.extend(read.global_uses);
        self.constants.extend(read.constants);
        self.flows.append(read.flows);
        for optional in read.optionals {
            let mut known = self.defs.optionals.write().unwrap();
            if !known.iter().any(|e| e.name == optional.name) {
                known.push(optional);
            }
        }
        self.defs.says.extend(read.says);
        for (bits, text) in read.float_texts {
            self.defs.float_texts.entry(bits).and_modify(|t| if *t != text { *t = None }).or_insert(text);
        }
        self.defs.c_heap |= read.c_heap;
        self.defs.raw_bytes |= read.raw_bytes;
        self.go_on_after(to);
        true
    }

    /// Read in order what `part` was to be; whether it has the functions it was said to.
    pub(super) fn read_part(&mut self, part: &Part, nodes: &mut Vec<IRNode>) -> bool {
        let known = self.function_spans.len();
        while self.cur_token != Token::EOF && self.token_index() < part.to {
            self.parse_item(nodes);
        }
        self.function_spans.len() == known + part.functions
    }

    /// Whether the current token is where `part` starts.
    pub(super) fn at_part(&self, part: &Part) -> bool {
        self.token_index() == part.from
    }
}
