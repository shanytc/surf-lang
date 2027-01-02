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

/// What one function's code names.
struct Own<'n> {
    name: Name,
    body: &'n [IRNode],
    /// the variables, then the functions named other than to call them (their addresses are kept), then those it calls
    bits: Vec<u64>,
    /// whether it calls anything else
    others: bool,
}

/// What some of the program's functions name.
struct Look<'n> {
    names: &'n HashMap<Name, Is>,
    /// how many words there are for the variables, and for the functions
    words: (usize, usize),
    cg: (&'n common::Functions, crate::backend::Target),
    /// the variables whose address is taken
    addressed: Vec<u64>,
    /// what each name called comes to: which function, or none of the program's; and whether it reads or writes as one step
    called: HashMap<Name, (Option<u32>, bool)>,
    /// whether one starts threads
    shared: bool,
    /// whether one that isn't Surf's own reads or writes as one step
    awaits: bool,
}

impl<'n> Look<'n> {
    fn name(&self, name: &Name, own: &mut Own<'n>) {
        if let Some(is) = self.names.get(name) {
            is.global.iter().for_each(|g| put(&mut own.bits, *g as usize));
            is.function.iter().for_each(|f| put(&mut own.bits[self.words.0..], *f as usize));
        }
    }

    fn call(&mut self, name: &Name, own: &mut Own<'n>) {
        let (to, one_step) = match self.called.get(name) {
            Some(to) => *to,
            None => {
                let to = callee_of(self.cg.0, self.cg.1, name);
                self.shared |= to == "__sf_blocks_shared";
                let one_step = common::is_atomic(to);
                let to = self.names.get(to).and_then(|is| is.function);
                self.called.insert(*name, (to, one_step));
                (to, one_step)
            }
        };
        // (whoever calls it: one of Surf's may be the first)
        self.awaits |= one_step && !runtime::is_runtime(&own.name);
        match to {
            Some(f) => put(&mut own.bits[self.words.0 + self.words.1..], f as usize),
            None => own.others = true,
        }
    }

    /// (a function value: `__sf_fn_address("f")`)
    fn value(&self, name: &Name, args: &[Expr], own: &mut Own<'n>) {
        if name == crate::frontend::lower::FN_ADDRESS
            && let [Expr::Literal(Literal::String(function))] = args
        {
            self.name(function, own);
        }
    }

    fn expr(&mut self, e: &Expr, own: &mut Own<'n>) {
        match e {
            Expr::Variable(v) => self.name(v, own),
            Expr::Unary { op: Token::Ampersand, expr } => {
                if let Expr::Variable(v) = &**expr
                    && let Some(Is { global: Some(g), .. }) = self.names.get(v)
                {
                    put(&mut self.addressed, *g as usize);
                }
            }
            Expr::Call { name, args } => {
                self.call(name, own);
                self.value(name, args, own);
            }
            _ => {}
        }
        for c in children(e) {
            self.expr(c, own);
        }
    }

    fn nodes(&mut self, nodes: &'n [IRNode], own: &mut Own<'n>) {
        for node in nodes {
            match node {
                IRNode::Assign { name, value } => {
                    self.name(name, own);
                    self.expr(value, own);
                }
                IRNode::Loop { cond, body, step } => {
                    cond.iter().for_each(|cond| self.expr(cond, own));
                    self.nodes(body, own);
                    self.nodes(step, own);
                }
                IRNode::If { cond, then_branch, else_branch } => {
                    self.expr(cond, own);
                    self.nodes(then_branch, own);
                    self.nodes(else_branch.as_deref().unwrap_or_default(), own);
                }
                // (a statement's: its own value isn't used. A program of C's says so in `main` which functions' addresses are in
                // its data)
                IRNode::Call { name, args } | IRNode::Eval(Expr::Call { name, args }) => {
                    self.call(name, own);
                    self.value(name, args, own);
                    args.iter().for_each(|arg| self.expr(arg, own));
                }
                node => for_exprs(std::slice::from_ref(node), &mut |e| self.expr(e, own)),
            }
        }
    }
}

/// The program's ints that are globals whose address is never taken (`&g` nowhere), by their symbols: only code
/// that names one reads or changes it, so a loop that calls nothing can keep it in a register
/// (see `promote`). And those of them a call of each of the program's functions may read or change: those its code names,
/// and those of what it calls; and those a call of anything else may (a C function's, a lambda's, a function called where its
/// address is kept): those of every function whose address is taken, as a lambda's, a cell's
/// drop. In a program that starts threads, every call may: another thread may change a global
/// while this one waits for a lock, or once it has taken it.
pub(in super::super) fn globals(cg: &CodeGen, nodes: &[IRNode]) -> (HashSet<Name>, Touched) {
    let mut names: HashMap<Name, Is> = HashMap::default();
    names.reserve(cg.globals.len() + nodes.len());
    for (i, g) in cg.globals.iter().enumerate() {
        names.insert(g.name, Is { global: Some(i as u32), function: None });
    }
    let mut count = 0;
    for node in nodes {
        if let IRNode::Function { name, .. } = node {
            names.entry(*name).or_insert(Is { global: None, function: None }).function = Some(count);
            count += 1;
        }
    }
    let words = (cg.globals.len().div_ceil(64), (count as usize).div_ceil(64));
    let called = (cg.functions, cg.d.target);
    let found = crate::fast::parts(nodes, |part| {
        let mut look = Look { names: &names, words, cg: called, addressed: vec![0; words.0], called: HashMap::default(), shared: false, awaits: false };
        let mut all = Vec::with_capacity(part.len());
        for node in part {
            if let IRNode::Function { name, body, .. } = node {
                let mut own = Own { name: *name, body, bits: vec![0; words.0 + 2 * words.1], others: false };
                look.nodes(body, &mut own);
                all.push(own);
            } else if !matches!(node, IRNode::VarDecl(_)) {
                look.nodes(std::slice::from_ref(node), &mut Own { name: Name::default(), body: &[], bits: vec![0; words.0 + 2 * words.1], others: false });
            }
        }
        (all, look.addressed, look.shared, look.awaits)
    });
    let (mut all, mut addressed, mut shared, mut awaits) = (Vec::with_capacity(count as usize), vec![0; words.0], false, false);
    for (own, taken, starts, waits) in found {
        all.extend(own);
        addressed.iter_mut().zip(taken).for_each(|(all, more)| *all |= more);
        shared |= starts;
        awaits |= waits;
    }
    // (such a read or write is how a program of C waits for another thread, or tells it that it's done: what other threads
    // run has its address kept, so each is like a call of anything else)
    if awaits {
        all.iter_mut().filter(|own: &&mut Own| common::is_atomic(&own.name)).for_each(|own| own.others = true);
    }

    // the private ones
    let mut private: HashSet<Name> = HashSet::default();
    let mut eight: Vec<u64> = vec![0; words.0];
    for (i, g) in cg.globals.iter().enumerate() {
        match cg.types.var(&g.name).resolved() {
            Ty::Int | Ty::U32 | Ty::Char | Ty::I64 | Ty::U64 if g.kind == VarKind::Int && !has(&addressed, i) => _ = private.insert(Name::from(&g.symbol)),
            Ty::Array(of, 8) if of.is_byte() => put(&mut eight, i),
            _ => {}
        }
    }
    private.extend(whole(cg, nodes, &all, &eight));
    let private = crate::incremental::settle_global_names("private", private);
    let mut touched = Touched::default();
    let mut bit: HashMap<Name, usize> = HashMap::default();
    let mut which: Vec<Option<usize>> = Vec::with_capacity(cg.globals.len());
    for g in &cg.globals {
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
    let (mut sets, mut elsewhere, mut taken) = (vec![0; all.len() * width], vec![0; width], vec![0; words.1]);
    for (i, g) in known {
        put(&mut sets[i * width..], g);
    }
    for (i, own) in all.iter().enumerate() {
        ones(&own.bits[..words.0]).filter_map(|g| which[g]).for_each(|g| put(&mut sets[i * width..], g));
        taken.iter_mut().zip(&own.bits[words.0..]).for_each(|(all, more)| *all |= more);
        // (one made ahead that only others made ahead name: it's not in the program, what it touches is)
        if crate::ready::stands_in(own.body) {
            let mut absent: HashSet<Name> = HashSet::default();
            named(own.body, &mut absent);
            absent.retain(|n| names.get(n).is_none_or(|is| is.function.is_none()));
            for ready in absent.iter().filter_map(|n| crate::ready::library(n)) {
                ready.touches().filter_map(|v| which[names.get(v)?.global? as usize]).for_each(|g| put(&mut elsewhere, g));
            }
        }
    }
    if width > 0 {
        let mut more = vec![0; width];
        loop {
            let mut changed = false;
            for (i, own) in all.iter().enumerate() {
                more.copy_from_slice(&sets[i * width..][..width]);
                for f in ones(&own.bits[words.0 + words.1..]) {
                    more.iter_mut().zip(&sets[f * width..]).for_each(|(all, g)| *all |= g);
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
            for f in ones(&taken) {
                for (all, g) in elsewhere.iter_mut().zip(&sets[f * width..]) {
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

fn has(bits: &[u64], i: usize) -> bool {
    bits[i / 64] >> (i % 64) & 1 != 0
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

/// Those of the program's 64-bit numbers that are globals (`eight`) named only for the whole number (see
/// `wide_uses`), nowhere for their address: their symbols.
fn whole(cg: &CodeGen, nodes: &[IRNode], all: &[Own], eight: &[u64]) -> Vec<Name> {
    if eight.iter().all(|word| *word == 0) {
        return Vec::new();
    }
    let asked: HashMap<Name, usize> = ones(eight).map(|i| (cg.globals[i].name, i)).collect();
    let mut found: HashMap<usize, (usize, usize)> = HashMap::default();
    let mut look = |body: &[IRNode]| {
        let (all, whole) = wide_uses(body, true);
        all.iter().filter_map(|(name, n)| Some((asked.get(name)?, n))).for_each(|(g, n)| found.entry(*g).or_default().0 += n);
        whole.iter().filter_map(|(name, n)| Some((asked.get(name)?, n))).for_each(|(g, n)| found.entry(*g).or_default().1 += n);
    };
    // (only those that name one)
    all.iter().filter(|own| own.bits.iter().zip(eight).any(|(a, b)| a & b != 0)).for_each(|own| look(own.body));
    nodes.iter().filter(|n| !matches!(n, IRNode::Function { .. } | IRNode::VarDecl(_))).for_each(|n| look(std::slice::from_ref(n)));
    found.into_iter().filter(|(_, (all, whole))| *whole > 0 && all == whole).map(|(g, _)| Name::from(&cg.globals[g].symbol)).collect()
}
