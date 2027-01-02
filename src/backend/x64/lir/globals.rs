//! What a call of each function may do to the program's variables: which of them only code that names them can reach, and
//! which of those a call may read or change (see `promote`). Each function is looked through once, and what's found of it
//! is kept as bits: one for each variable, one for each function.

use super::*;

/// Those of the program's variables whose address is never taken that a call of each function may touch,
/// and a call of anything else.
#[derive(Default)]
pub(in super::super) struct Touched {
    /// (their symbols, one for each bit)
    globals: Vec<Name>,
    /// how many words the bits take
    words: usize,
    /// which of `sets` a function's is, by its symbol
    functions: HashMap<String, usize>,
    /// the functions' bits, one function's after the other's, and those of anything else
    sets: Vec<u64>,
    elsewhere: Vec<u64>,
}

impl Touched {
    /// Those a call of the function with symbol `symbol` may touch, if that's one of the program's.
    pub(in super::super) fn by(&self, symbol: &str) -> Option<impl Iterator<Item = &Name>> {
        self.functions.get(symbol).map(|at| self.named(&self.sets[at * self.words..][..self.words]))
    }

    /// Those a call of anything else may.
    pub(in super::super) fn elsewhere(&self) -> impl Iterator<Item = &Name> {
        self.named(&self.elsewhere)
    }

    /// Those a call of `symbol` may touch, whatever that is.
    pub(super) fn of(&self, symbol: &str) -> impl Iterator<Item = &Name> {
        self.named(self.functions.get(symbol).map_or(&self.elsewhere, |at| &self.sets[at * self.words..][..self.words]))
    }

    fn named<'s>(&'s self, set: &'s [u64]) -> impl Iterator<Item = &'s Name> {
        ones(set).map(|i| &self.globals[i])
    }
}

/// What a name is in the program: which of its variables, and which of its functions.
#[derive(Clone, Copy)]
struct Is {
    global: Option<u32>,
    function: Option<u32>,
}

/// The names of the program's variables and functions.
pub(in super::super) struct Names {
    all: HashMap<Name, Is>,
    /// how many functions there are
    functions: usize,
    /// the variables that are 64-bit numbers
    eight: HashSet<Name>,
}

impl Names {
    pub(in super::super) fn of(cg: &CodeGen, nodes: &[IRNode]) -> Names {
        let mut all: HashMap<Name, Is> = HashMap::default();
        all.reserve(cg.globals.len() + nodes.len());
        for (i, g) in cg.globals.iter().enumerate() {
            all.insert(g.name, Is { global: Some(i as u32), function: None });
        }
        let mut functions = 0;
        for node in nodes {
            if let IRNode::Function { name, .. } = node {
                all.entry(*name).or_insert(Is { global: None, function: None }).function = Some(functions as u32);
                functions += 1;
            }
        }
        let eight = cg.globals.iter().filter(|g| matches!(cg.types.var(&g.name).resolved(), Ty::Array(of, 8) if of.is_byte())).map(|g| g.name).collect();
        Names { all, functions, eight }
    }

    /// Whether `name` is one of the variables.
    pub(super) fn is_variable(&self, name: &str) -> bool {
        self.all.get(name).is_some_and(|is| is.global.is_some())
    }

    /// Which of the functions `name` is.
    pub(super) fn function(&self, name: &Name) -> Option<u32> {
        self.all.get(name)?.function
    }
}

/// What one function's code names.
struct Own {
    name: Name,
    /// the variables, the functions named other than to call them (their addresses are kept), and those it calls
    globals: Vec<u32>,
    taken: Vec<u32>,
    calls: Vec<u32>,
    /// whether it calls anything else
    others: bool,
}

/// What some of the program's functions name.
pub(in super::super) struct Look<'n> {
    names: &'n Names,
    cg: (&'n common::Functions, crate::backend::Target),
    all: Vec<Own>,
    /// the variables whose address is taken
    addressed: HashSet<u32>,
    /// of the 64-bit numbers, how often each is named, and how often for the whole number
    whole: HashMap<Name, (usize, usize)>,
    /// what each name called comes to: which function, or none of the program's; and whether it reads or writes as one step
    called: HashMap<Name, (Option<u32>, bool)>,
    /// whether one starts threads
    shared: bool,
    /// whether one that isn't Surf's own reads or writes as one step
    awaits: bool,
}

impl<'n> Look<'n> {
    pub(in super::super) fn new(cg: &CodeGen<'n>, names: &'n Names) -> Look<'n> {
        Look {
            names,
            cg: (cg.functions, cg.d.target),
            all: Vec::new(),
            addressed: HashSet::default(),
            whole: HashMap::default(),
            called: HashMap::default(),
            shared: false,
            awaits: false,
        }
    }

    /// `node`, which has `within` in it.
    pub(in super::super) fn at(&mut self, node: &IRNode, within: &In) {
        let name = if let IRNode::Function { name, .. } = node { *name } else { Name::default() };
        let mut own = Own { name, globals: Vec::new(), taken: Vec::new(), calls: Vec::with_capacity(within.called.len()), others: false };
        for is in within.others.iter().chain(&within.functions).filter_map(|name| self.names.all.get(name)) {
            own.globals.extend(is.global);
            own.taken.extend(is.function);
        }
        self.addressed.extend(within.addressed.iter().filter_map(|v| self.names.all.get(v)?.global));
        for name in &within.called {
            let (to, one_step) = match self.called.get(name) {
                Some(to) => *to,
                None => {
                    let to = callee_of(self.cg.0, self.cg.1, name);
                    self.shared |= to == "__sf_blocks_shared";
                    let one_step = common::is_atomic(to);
                    let to = self.names.all.get(to).and_then(|is| is.function);
                    self.called.insert(*name, (to, one_step));
                    (to, one_step)
                }
            };
            // (whoever calls it: one of Surf's may be the first)
            self.awaits |= one_step && !runtime::is_runtime(&own.name);
            own.calls.extend(to);
            own.others |= to.is_none();
        }
        // (only those that name one are gone through)
        let eight: Vec<Name> = if self.names.eight.is_empty() { Vec::new() } else { within.others.iter().copied().filter(|v| self.names.eight.contains(v)).collect() };
        if !eight.is_empty() {
            let code = if let IRNode::Function { body, .. } = node { &body[..] } else { std::slice::from_ref(node) };
            for (name, (all, whole)) in wide_uses(code, true, Some(eight.into_iter())) {
                let of = self.whole.entry(name).or_default();
                *of = (of.0 + all, of.1 + whole);
            }
        }
        if matches!(node, IRNode::Function { .. }) {
            self.all.push(own);
        }
    }

    /// What's found, for another thread.
    pub(in super::super) fn found(self) -> Found {
        Found { all: self.all, addressed: self.addressed, whole: self.whole, shared: self.shared, awaits: self.awaits }
    }
}

/// What a `Look` found.
pub(in super::super) struct Found {
    all: Vec<Own>,
    addressed: HashSet<u32>,
    whole: HashMap<Name, (usize, usize)>,
    shared: bool,
    awaits: bool,
}

/// The program's ints that are globals whose address is never taken (`&g` nowhere), by their symbols: only code
/// that names one reads or changes it, so a loop that calls nothing can keep it in a register
/// (see `promote`). And those of them a call of each of the program's functions may read or change: those its code names,
/// and those of what it calls; and those a call of anything else may (a C function's, a lambda's, a function called where its
/// address is kept): those of every function whose address is taken, as a lambda's, a cell's
/// drop. In a program that starts threads, every call may: another thread may change a global
/// while this one waits for a lock, or once it has taken it.
///
/// `found` is what the parts of the program name, in order.
pub(in super::super) fn globals(cg: &CodeGen, nodes: &[IRNode], names: &Names, found: Vec<Found>) -> (HashSet<Name>, Touched) {
    let (mut all, mut addressed, mut whole, mut shared, mut awaits) = (Vec::with_capacity(names.functions), HashSet::default(), HashMap::<Name, (usize, usize)>::default(), false, false);
    for part in found {
        all.extend(part.all);
        addressed.extend(part.addressed);
        for (name, (all, for_all)) in part.whole {
            let of = whole.entry(name).or_default();
            *of = (of.0 + all, of.1 + for_all);
        }
        shared |= part.shared;
        awaits |= part.awaits;
    }
    // (such a read or write is how a program of C waits for another thread, or tells it that it's done: what other threads
    // run has its address kept, so each is like a call of anything else)
    if awaits {
        all.iter_mut().filter(|own: &&mut Own| common::is_atomic(&own.name)).for_each(|own| own.others = true);
    }

    // the private ones
    let mut private: HashSet<Name> = HashSet::default();
    for (i, g) in cg.globals.iter().enumerate() {
        if g.kind == VarKind::Int && matches!(cg.types.var(&g.name).resolved(), Ty::Int | Ty::U32 | Ty::Char | Ty::I64 | Ty::U64) && !addressed.contains(&(i as u32)) {
            private.insert(Name::from(&g.symbol));
        }
    }
    // (and the 64-bit numbers named only for the whole number (see `wide_uses`), nowhere for their address)
    private.extend(whole.iter().filter(|(_, (all, for_all))| *for_all > 0 && all == for_all).filter_map(|(name, _)| Some(Name::from(&cg.globals[names.all.get(name)?.global? as usize].symbol))));
    let private = crate::incremental::settle_global_names("private", private);
    let mut touched = Touched::default();
    let mut bit: HashMap<Name, usize> = HashMap::default();
    let mut which: Vec<Option<usize>> = Vec::with_capacity(cg.globals.len());
    for g in cg.globals.iter() {
        which.push(private.get(g.symbol.as_str()).map(|symbol| {
            *bit.entry(*symbol).or_insert_with(|| {
                touched.globals.push(*symbol);
                touched.globals.len() - 1
            })
        }));
    }
    // (a function whose own body isn't here: what's known of it)
    let mut known: Vec<(usize, usize)> = Vec::new();
    for (i, own) in all.iter().enumerate() {
        for symbol in crate::incremental::of_stub("touched", &own.name).iter().flat_map(|all| all.split_whitespace()).map(Name::from) {
            known.push((i, *bit.entry(symbol).or_insert_with(|| {
                touched.globals.push(symbol);
                touched.globals.len() - 1
            })));
        }
    }
    let width = touched.globals.len().div_ceil(64);
    touched.words = width;
    touched.functions = all.iter().enumerate().map(|(i, own)| (cg.d.function_symbol(&own.name), i)).collect();
    if shared {
        let mut every = vec![0; width];
        (0..touched.globals.len()).for_each(|g| put(&mut every, g));
        touched.sets = every.repeat(all.len());
        touched.elsewhere = every;
        return (private, touched);
    }

    // each function's own, then those of what it calls
    let (mut sets, mut elsewhere) = (vec![0; all.len() * width], vec![0; width]);
    let mut taken: Vec<u32> = all.iter().flat_map(|own| &own.taken).copied().collect();
    taken.sort_unstable();
    taken.dedup();
    for (i, g) in known {
        put(&mut sets[i * width..], g);
    }
    let bodies = nodes.iter().filter_map(|n| if let IRNode::Function { body, .. } = n { Some(&body[..]) } else { None });
    for (i, (own, body)) in all.iter().zip(bodies).enumerate() {
        own.globals.iter().filter_map(|g| which[*g as usize]).for_each(|g| put(&mut sets[i * width..], g));
        // (one made ahead that only others made ahead name: it's not in the program, what it touches is)
        if crate::ready::stands_in(body) {
            let mut absent: HashSet<Name> = HashSet::default();
            named(body, &mut absent);
            absent.retain(|n| names.function(n).is_none());
            for ready in absent.iter().filter_map(|n| crate::ready::library(n)) {
                ready.touches().filter_map(|v| which[names.all.get(v)?.global? as usize]).for_each(|g| put(&mut elsewhere, g));
            }
        }
    }
    if width > 0 {
        let mut more = vec![0; width];
        loop {
            let mut changed = false;
            for (i, own) in all.iter().enumerate() {
                more.copy_from_slice(&sets[i * width..][..width]);
                for f in &own.calls {
                    more.iter_mut().zip(&sets[*f as usize * width..]).for_each(|(all, g)| *all |= g);
                }
                if own.others {
                    more.iter_mut().zip(&elsewhere).for_each(|(all, g)| *all |= g);
                }
                let mine = &mut sets[i * width..][..width];
                if *mine != more[..] {
                    mine.copy_from_slice(&more);
                    changed = true;
                }
            }
            for f in &taken {
                for (all, g) in elsewhere.iter_mut().zip(&sets[*f as usize * width..]) {
                    changed |= *g & !*all != 0;
                    *all |= g;
                }
            }
            if !changed {
                break;
            }
        }
    }
    (touched.sets, touched.elsewhere) = (sets, elsewhere);
    if crate::incremental::is_off() {
        return (private, touched);
    }
    let settled = crate::incremental::settle_touched(all.iter().map(|own| (own.name, touched.of(&cg.d.function_symbol(&own.name)).copied().collect())).collect());
    let elsewhere = crate::incremental::settle_touched_elsewhere(touched.elsewhere().copied().collect());
    (private, Touched::from(settled.into_iter().map(|(name, globals)| (cg.d.function_symbol(&name), globals)).collect(), elsewhere))
}

impl Touched {
    /// What's in these sets.
    fn from(functions: Vec<(String, HashSet<Name>)>, elsewhere: HashSet<Name>) -> Touched {
        let globals: Vec<Name> = functions.iter().flat_map(|(_, all)| all).chain(&elsewhere).copied().collect::<HashSet<Name>>().into_iter().collect();
        let bit: HashMap<Name, usize> = globals.iter().enumerate().map(|(i, g)| (*g, i)).collect();
        let words = globals.len().div_ceil(64);
        let bits = |all: &HashSet<Name>| {
            let mut bits = vec![0; words];
            all.iter().for_each(|g| put(&mut bits, bit[g]));
            bits
        };
        let sets = functions.iter().flat_map(|(_, all)| bits(all)).collect();
        let elsewhere = bits(&elsewhere);
        Touched { words, sets, elsewhere, functions: functions.into_iter().enumerate().map(|(i, (symbol, _))| (symbol, i)).collect(), globals }
    }
}

/// The names in `nodes`: variables read and given values, and functions whose address is taken.
fn named(nodes: &[IRNode], out: &mut HashSet<Name>) {
    fn expr(e: &Expr, out: &mut HashSet<Name>) {
        match e {
            Expr::Variable(v) => _ = out.insert(*v),
            Expr::Call { name, args } if name == crate::frontend::lower::FN_ADDRESS => {
                if let [Expr::Literal(Literal::String(function))] = &args[..] {
                    out.insert(*function);
                }
            }
            _ => {}
        }
        children(e).into_iter().for_each(|c| expr(c, out));
    }
    fn given(nodes: &[IRNode], out: &mut HashSet<Name>) {
        for node in nodes {
            match node {
                IRNode::Assign { name, .. } => _ = out.insert(*name),
                IRNode::Loop { body, step, .. } => {
                    given(body, out);
                    given(step, out);
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    given(then_branch, out);
                    given(else_branch.as_deref().unwrap_or_default(), out);
                }
                _ => {}
            }
        }
    }
    given(nodes, out);
    top_exprs(nodes, &mut |e| expr(e, out));
}
