//! Loops through lists made as quick as loops through arrays (`-O1` and up).
//!
//! Each `xs[i]` of a list (`__sf_list_at`, see `strings.sf`) reads where the list's values are and
//! how many it has from the list, then checks `i`. In a loop that can't change the list (nothing
//! in it gives it more values or fewer, or the variable another list), both are read once, before
//! the loop. And where the loop counts up to a limit, one test before it tells whether every index
//! made of the counter is in range: if so, a copy of the loop without the checks runs (which can be
//! done in vector registers, as an array's), else the loop with them, which stops where the program
//! as written does.

use crate::frontend::names::Name;
use crate::fast::{HashMap, HashSet};

mod near;

use super::cells::exprs_mut;
use super::operators::each_expr;
use super::optimize::children_mut;
use super::{Expr, IRNode, Literal, Local, Part, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;
use near::Near;

/// How big a loop (its expressions) is made twice at most: with the checks and without.
const TWICE: usize = 120;

/// The same for the shorter code, of a loop inside another.
const TWICE_SHORT: usize = 30;

const AT: &str = "__sf_list_at";

/// Which value an index says, checked (see `strings.sf`): never below 0.
pub const INDEX_OF: &str = "__sf_list_index";

/// Where a list's values are and how many it has: the variables that hold them during a loop.
type Held = HashMap<Name, (Name, Name)>;

struct Loops<'a> {
    /// the variables of the function whose address is taken: something else may change them
    taken: HashSet<Name>,
    /// the variables declared in the function, and its parameters
    own: HashSet<Name>,
    /// the program's functions that change nothing but their own variables (see `harmless`)
    quiet: &'a HashSet<Name>,
    function: Name,
    pointer: i64,
    small: bool,
    /// how many loops the one looked at is in
    depth: usize,
    made: usize,
    declared: Vec<Local>,
    /// the variables declared without a type of their own (or a 64-bit number's): what they're
    /// given has theirs
    declared_plain: HashSet<Name>,
    /// how many times each variable is named in the function (but to clear it)
    mentioned: HashMap<Name, usize>,
    /// the variables that are 1 all through the function
    ones: HashSet<Name>,
    /// those that are 1 less than 0 where a loop uses them (see `turned_round`)
    less_ones: HashSet<Name>,
    /// the parameters that are the places of 64-bit numbers handed over
    handed: HashSet<Name>,
    /// the variables whose place goes where it can be used to change them (see `near::shown`)
    shown: HashSet<Name>,
}

/// What the name of an int variable that's never below 0 has in it (the code generator needn't
/// extend its sign: see `Lower::wide`).
pub const NATURAL: &str = "__sf_natural";

/// What a variable is called that holds where a list's values start, read before a loop: two of them are the same, or
/// what they point to has nothing in common (`items` is private to `List`).
const WHOLE: &str = "values_whole";

/// Whether variable `name` is one of those.
pub fn whole_list(name: &str) -> bool {
    name.ends_with("_var") && name.contains("_.values_whole")
}

/// Lowered program `nodes`, for a target whose pointers take `pointer` bytes, with its loops
/// through lists made quick: for the shorter code (`small`), no loop is made twice, and nothing
/// outside loops is touched.
pub fn list_loops(mut nodes: Vec<IRNode>, pointer: i64, small: bool) -> Vec<IRNode> {
    let lists = |node: &IRNode| {
        let mut lists = false;
        each_expr(std::slice::from_ref(node), &mut |e| lists |= matches!(e, Expr::Call { name, .. } if name == AT));
        lists
    };
    let lists: Vec<bool> = crate::fast::parts(&nodes, |part| part.iter().map(lists).collect::<Vec<_>>()).concat();
    if !lists.contains(&true) {
        return nodes;
    }
    let quiet = quiet_functions(&nodes);
    // (one that reads no value of a list stays as it is)
    let mut those: Vec<&mut IRNode> = nodes.iter_mut().zip(lists).filter(|(_, lists)| *lists).map(|(node, _)| node).collect();
    crate::fast::parts_mut(&mut those, |part| {
        for node in part {
            if let IRNode::Function { name, params, body, .. } = &mut **node {
                let mut taken = HashSet::default();
                each_expr(body, &mut |e| {
                    if let Expr::Unary { op: Token::Ampersand, expr } = e
                        && let Expr::Variable(v) = &**expr
                    {
                        taken.insert(v.clone());
                    }
                });
                let mut own: HashSet<Name> = params.iter().map(|(p, _)| param(name, p)).map(Name::from).collect();
                declared(body, &mut own);
                let mut declared_plain = HashSet::default();
                plainly_declared(body, &mut declared_plain);
                let mentioned = all_mentions(body);
                let mut given = Vec::new();
                values_given(body, &mut given);
                let mut ones = HashSet::default();
                always_one(body, &mut ones);
                ones.retain(|v| !given.contains(v) && !taken.contains(v));
                let mut less_ones = HashSet::default();
                turned_round(body, &mut less_ones);
                less_ones.retain(|v| !taken.contains(v));
                let handed: HashSet<Name> = params.iter().filter(|(_, ty)| super::by_value::is_place(ty)).map(|(p, _)| param(name, p)).map(Name::from).collect();
                let shown = near::shown(body, &handed);
                let mut loops = Loops { ones, less_ones, handed, shown, declared_plain, mentioned, taken, own, quiet: &quiet, function: name.clone(), pointer, small, depth: 0, made: 0, declared: Vec::new() };
                *body = loops.nodes(std::mem::take(body), &Held::default());
                if !small && !name.starts_with("__sf_") {
                    exprs_mut(body, &mut |e| others(e, pointer));
                }
                if !loops.declared.is_empty() {
                    body.insert(0, IRNode::VarDecl(loops.declared));
                }
            }
        }
    });
    nodes
}

/// The IR name of parameter `param` of function `func`.
pub(super) fn param(func: &str, param: &str) -> String {
    format!("{func}_{param}{VAR_NAME_EXTENSION}")
}

pub(super) fn declared(nodes: &[IRNode], names: &mut HashSet<Name>) {
    for node in nodes {
        match node {
            IRNode::VarDecl(locals) => names.extend(locals.iter().map(|l| l.name.clone())),
            IRNode::If { then_branch, else_branch, .. } => {
                declared(then_branch, names);
                declared(else_branch.as_deref().unwrap_or_default(), names);
            }
            IRNode::Loop { body, step, .. } => {
                declared(body, names);
                declared(step, names);
            }
            _ => {}
        }
    }
}

/// The variables `nodes` declare as 1.
fn always_one(nodes: &[IRNode], names: &mut HashSet<Name>) {
    for node in nodes {
        match node {
            IRNode::VarDecl(locals) => names.extend(locals.iter().filter(|l| matches!(l.init, Some(Literal::Int(1)))).map(|l| l.name.clone())),
            IRNode::If { then_branch, else_branch, .. } => {
                always_one(then_branch, names);
                always_one(else_branch.as_deref().unwrap_or_default(), names);
            }
            IRNode::Loop { body, .. } => always_one(body, names),
            _ => {}
        }
    }
}

/// The variables `nodes` declare as 1 and then turn round, once: how far apart the values of a range gone through from its end
/// are (see the parser's `lower_iterable`).
fn turned_round(nodes: &[IRNode], names: &mut HashSet<Name>) {
    fn turns(nodes: &[IRNode], names: &mut HashSet<Name>) {
        for node in nodes {
            match node {
                IRNode::Assign { name, value: Expr::Binary { left, op: Token::Minus, right } } if name.contains("_.step") && same(left, &int(0)) && same(right, &var(name)) => {
                    names.insert(name.clone());
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    turns(then_branch, names);
                    turns(else_branch.as_deref().unwrap_or_default(), names);
                }
                IRNode::Loop { body, .. } => turns(body, names),
                _ => {}
            }
        }
    }
    turns(nodes, names);
    if names.is_empty() {
        return;
    }
    let (mut ones, mut given) = (HashSet::default(), Vec::new());
    always_one(nodes, &mut ones);
    values_given(nodes, &mut given);
    names.retain(|v| ones.contains(v) && given.iter().filter(|g| *g == v).count() == 1);
}

/// Variable `from` named `to` all through `nodes`.
pub(super) fn rename(nodes: &mut [IRNode], from: &str, to: &str) {
    fn given(nodes: &mut [IRNode], from: &str, to: &str) {
        for node in nodes {
            match node {
                IRNode::Assign { name, .. } if name == from => *name = to.into(),
                IRNode::If { then_branch, else_branch, .. } => {
                    given(then_branch, from, to);
                    given(else_branch.as_deref_mut().unwrap_or_default(), from, to);
                }
                IRNode::Loop { body, step, .. } => {
                    given(body, from, to);
                    given(step, from, to);
                }
                _ => {}
            }
        }
    }
    let new = var(to);
    exprs_mut(nodes, &mut |e| put(e, from, &new, false));
    given(nodes, from, to);
}

/// The variables `nodes` declare without a type, or as a 64-bit number.
fn plainly_declared(nodes: &[IRNode], names: &mut HashSet<Name>) {
    for node in nodes {
        match node {
            IRNode::VarDecl(locals) => names.extend(locals.iter().filter(|l| matches!(l.ty, Type::Infer) || plain_size(&l.ty) == 8 && l.ty != Type::Float).map(|l| l.name.clone())),
            IRNode::If { then_branch, else_branch, .. } => {
                plainly_declared(then_branch, names);
                plainly_declared(else_branch.as_deref().unwrap_or_default(), names);
            }
            IRNode::Loop { body, .. } => plainly_declared(body, names),
            _ => {}
        }
    }
}

/// How many times each variable is named in `nodes`, read or written (a 64-bit number cleared where
/// it's declared aside).
fn all_mentions(nodes: &[IRNode]) -> HashMap<Name, usize> {
    let mut found: HashMap<Name, usize> = HashMap::default();
    each_expr(nodes, &mut |e| {
        if let Expr::Variable(v) = e {
            *found.entry(v.clone()).or_default() += 1;
        }
    });
    let mut changed = Vec::new();
    values_given(nodes, &mut changed);
    for v in changed {
        *found.entry(v).or_default() += 1;
    }
    fn cleared(nodes: &[IRNode], found: &mut HashMap<Name, usize>) {
        for node in nodes {
            match node {
                IRNode::Call { name, args } if name == super::lower::ZERO => {
                    if let Some(Expr::Unary { op: Token::Ampersand, expr }) = args.first()
                        && let Expr::Variable(v) = &**expr
                        && let Some(n) = found.get_mut(v)
                    {
                        *n -= 1;
                    }
                }
                IRNode::If { then_branch, else_branch, .. } => {
                    cleared(then_branch, found);
                    cleared(else_branch.as_deref().unwrap_or_default(), found);
                }
                IRNode::Loop { body, .. } => cleared(body, found),
                _ => {}
            }
        }
    }
    cleared(nodes, &mut found);
    found
}

/// The variables `nodes` assign (each as many times as it's written).
fn values_given(nodes: &[IRNode], names: &mut Vec<Name>) {
    for node in nodes {
        match node {
            IRNode::Assign { name, .. } => names.push(name.clone()),
            IRNode::If { then_branch, else_branch, .. } => {
                values_given(then_branch, names);
                values_given(else_branch.as_deref().unwrap_or_default(), names);
            }
            IRNode::Loop { body, step, .. } => {
                values_given(body, names);
                values_given(step, names);
            }
            _ => {}
        }
    }
}

/// The variables given values in `nodes`.
pub(super) fn assigned(nodes: &[IRNode], names: &mut Vec<Name>) {
    for node in nodes {
        match node {
            IRNode::Assign { name, .. } => names.push(name.clone()),
            IRNode::VarDecl(locals) => names.extend(locals.iter().map(|l| l.name.clone())),
            IRNode::If { then_branch, else_branch, .. } => {
                assigned(then_branch, names);
                assigned(else_branch.as_deref().unwrap_or_default(), names);
            }
            IRNode::Loop { body, step, .. } => {
                assigned(body, names);
                assigned(step, names);
            }
            _ => {}
        }
    }
}

/// Whether the runtime's (or C's) function `name` changes nothing but what its last argument (or
/// its first, `first`) is the address of.
pub(super) fn known(name: &str) -> bool {
    const MATH: [&str; 24] = [
        "sqrt", "fabs", "floor", "ceil", "round", "trunc", "sin", "cos", "tan", "asin", "acos", "atan", "atan2", "exp", "exp2", "log", "log2", "log10", "pow", "fmod", "hypot", "cbrt", "abs", "tanh",
    ];
    name == AT
        || matches!(name, super::lower::INDEX | super::lower::NONNULL | super::lower::COPY | super::lower::ZERO)
        || name.starts_with("__sf_wide_")
        || name.starts_with("__sf_u32_")
        || matches!(name, "__sf_near" | "__sf_near_unsigned")
        || matches!(name, "__sf_str_len" | "__sf_str_size" | "__sf_str_eq" | "__sf_str_cmp" | "__sf_str_starts" | "__sf_str_ends" | "__sf_str_empty" | "__sf_max_int" | "__sf_min_int" | "min" | "max")
        || MATH.contains(&name)
        || length_of(name)
}

/// Whether function `name` is a list's `len`.
fn length_of(name: &str) -> bool {
    name == "__sf_list_len" || super::structs::method_parts(name).is_some_and(|(owner, method)| owner.starts_with("List<") && matches!(method, "len" | "size"))
}

/// Whether what's written at address `e` is a variable of the function's own or a value of a list
/// or a checked array: never a list's own record of where its values are.
fn plain_place(e: &Expr) -> bool {
    match e {
        Expr::Cast { expr, .. } | Expr::At { expr, .. } => plain_place(expr),
        Expr::Unary { op: Token::Ampersand, expr } => matches!(&**expr, Expr::Variable(_)) || matches!(&**expr, Expr::Unary { op: Token::Star, expr } if plain_place(expr)),
        Expr::Binary { left, op: Token::Plus, right } => plain_place(left) && matches!(**right, Expr::Literal(_)) || plain_place(left) && matches!(&**right, Expr::Call { name, .. } if name == super::lower::INDEX),
        Expr::Call { name, args } => name == AT || (name.starts_with("__sf_wide_") && args.last().is_some_and(plain_place)),
        _ => false,
    }
}

/// Whether nothing in `nodes` can change a list, or what a variable it doesn't name holds: no
/// function is called but those known not to, and only plain places are written.
fn harmless(nodes: &[IRNode], quiet: &HashSet<Name>) -> bool {
    let mut fine = true;
    let mut call = |name: &str, args: &[Expr]| {
        fine &= quiet.contains(name) || known(name);
        if matches!(name, super::lower::COPY | super::lower::ZERO) {
            fine &= args.first().is_some_and(plain_place);
        } else if name.starts_with("__sf_wide_") && !matches!(name, "__sf_wide_cmp" | "__sf_wide_truth" | "__sf_wide_float") {
            // (those that make one of an int, or of two, write to the first)
            let to = if matches!(name, "__sf_wide_set" | "__sf_wide_from_int" | "__sf_wide_from_pointer" | "__sf_wide_from_u32") { args.first() } else { args.last() };
            fine &= to.is_some_and(plain_place) || matches!(name, "__sf_wide_text" | "__sf_wide_plain");
        }
    };
    each_expr(nodes, &mut |e| {
        if let Expr::Call { name, args } = e {
            call(name, args);
        }
    });
    fn statements(nodes: &[IRNode], call: &mut dyn FnMut(&str, &[Expr]), fine: &mut bool) {
        for node in nodes {
            match node {
                IRNode::Call { name, args } => call(name, args),
                IRNode::Store { dst, .. } => *fine &= matches!(dst, Expr::Unary { op: Token::Star, expr } if plain_place(expr)),
                IRNode::If { then_branch, else_branch, .. } => {
                    statements(then_branch, call, fine);
                    statements(else_branch.as_deref().unwrap_or_default(), call, fine);
                }
                IRNode::Loop { body, step, .. } => {
                    statements(body, call, fine);
                    statements(step, call, fine);
                }
                _ => {}
            }
        }
    }
    let mut stores = true;
    statements(nodes, &mut call, &mut stores);
    fine && stores
}

/// The program's functions that change nothing but their own variables and lists' values.
fn quiet_functions(nodes: &[IRNode]) -> HashSet<Name> {
    let mut quiet = HashSet::default();
    loop {
        let before = quiet.len();
        for node in nodes {
            let IRNode::Function { name, params, body, .. } = node else { continue };
            if quiet.contains(name) || super::runtime::is_runtime(name) {
                continue;
            }
            let mut own: HashSet<Name> = params.iter().map(|(p, _)| param(name, p)).map(Name::from).collect();
            declared(body, &mut own);
            let mut changed = Vec::new();
            assigned(body, &mut changed);
            if changed.iter().all(|v| own.contains(v)) && harmless(body, &quiet) {
                quiet.insert(name.clone());
            }
        }
        if quiet.len() == before {
            return quiet;
        }
    }
}

/// Whether `a` and `b` are written the same.
pub(super) fn same(a: &Expr, b: &Expr) -> bool {
    a.is_same(b)
}

pub(super) fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

pub(super) fn var(name: &str) -> Expr {
    Expr::Variable(name.into())
}

pub(super) fn bin(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

fn load(at: Expr, ty: Type) -> Expr {
    Expr::Unary { op: Token::Star, expr: Part::new(Expr::Cast { expr: Part::new(at), ty: Type::Pointer(Box::new(ty)) }) }
}

/// The counter of a loop: the variable, what's added to it each round, and its limit (the last
/// value it can have in the body, or the first it can't).
struct Counter {
    name: Name,
    by: Expr,
    /// the least it is in any round
    low: Expr,
    limit: Expr,
    inclusive: bool,
}

/// An index of a loop's counter: the counter with something that stays the same added or taken.
enum Beside {
    Nothing,
    Added(Expr),
    Taken(Expr),
    /// the first added, the second taken (`row * w + x - 1`)
    Moved(Expr, Expr),
    /// something that stays the same, less the counter
    From(Expr),
}

impl Loops<'_> {
    fn fresh(&mut self, what: &str, ty: Type) -> String {
        self.made += 1;
        let name = format!("{}_.{what}{}_var", self.function, self.made);
        self.declared.push(Local { name: name.as_str().into(), ty, init: None, data: None });
        name
    }

    fn nodes(&mut self, nodes: Vec<IRNode>, held: &Held) -> Vec<IRNode> {
        let mut out = Vec::with_capacity(nodes.len());
        for node in nodes {
            match node {
                IRNode::Loop { .. } => self.one(node, held, &mut out),
                IRNode::If { mut cond, then_branch, else_branch } => {
                    replace(&mut cond, held, None);
                    let then_branch = self.nodes(then_branch, held);
                    let else_branch = else_branch.map(|b| self.nodes(b, held));
                    out.push(IRNode::If { cond, then_branch, else_branch });
                }
                mut other => {
                    if !held.is_empty() {
                        exprs_mut(std::slice::from_mut(&mut other), &mut |e| replace(e, held, None));
                    }
                    out.push(other);
                }
            }
        }
        out
    }

    /// Loop `node` with what's read from a list at the start of each round into a variable
    /// (`for x in xs`) read where the variable is, if that's in the loop only, no more than three
    /// times, and the loop writes nothing but variables of the function's own.
    fn read_in_place(&self, node: IRNode) -> IRNode {
        let IRNode::Loop { cond, body, step } = node else { unreachable!("a loop") };
        let back = |body| IRNode::Loop { cond: cond.clone(), body, step: step.clone() };
        let Some(first) = body.iter().position(|n| !matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)))) else { return back(body) };
        let is_at = |e: &Expr| matches!(e, Expr::Call { name, .. } if name == AT);
        // (the variable, what it's given, and whether that's an address: a 64-bit number's)
        let (x, value, address) = match &body[first] {
            IRNode::Assign { name, value } => match value {
                Expr::Unary { op: Token::Star, expr } if matches!(&**expr, Expr::Cast { expr, .. } if is_at(expr)) => (name.clone(), value.clone(), false),
                _ => return back(body),
            },
            IRNode::Call { name, args } if name == super::lower::COPY => match (&args[0], &args[1], &args[2]) {
                (Expr::Unary { op: Token::Ampersand, expr }, Expr::Cast { expr: from, ty: Type::Pointer(to) }, size) if **to == Type::Float && same(size, &int(8)) => match (&**expr, &**from) {
                    (Expr::Variable(v), Expr::Cast { expr, .. }) if is_at(expr) => (v.clone(), (**from).clone(), true),
                    _ => return back(body),
                },
                _ => return back(body),
            },
            _ => return back(body),
        };
        let rest = &body[first + 1..];
        let mut changed = Vec::new();
        assigned(rest, &mut changed);
        let mut fine = self.own.contains(&x) && self.declared_plain.contains(&x) && !changed.contains(&x) && !rest.iter().any(has_loop) && only_variables(rest);
        let mut read = |e: &Expr| {
            if let Expr::Variable(v) = e {
                fine &= !changed.contains(v) && v != &x;
            }
        };
        walk(&value, &mut read);
        let inside = mentions(&body, &x) + mentions(&step, &x) + cond.as_ref().map_or(0, |c| count(c, &x));
        let uses = mentions(rest, &x);
        if !fine || inside != uses + 1 || self.mentioned.get(&x) != Some(&inside) || uses > 3 {
            return back(body);
        }
        let mut body = body;
        exprs_mut(&mut body[first + 1..], &mut |e| put(e, &x, &value, address));
        body.remove(first);
        back(body)
    }

    /// A loop's body.
    fn inside(&mut self, body: Vec<IRNode>, held: &Held) -> Vec<IRNode> {
        self.depth += 1;
        let body = self.nodes(body, held);
        self.depth -= 1;
        body
    }

    /// Loop `node` made quick, after what's to be done before it.
    fn one(&mut self, node: IRNode, held: &Held, out: &mut Vec<IRNode>) {
        let node = self.read_in_place(node);
        // (the rounds between the edges of a loop, and the last ones: see `edges`)
        let between = matches!(&node, IRNode::Loop { cond: Some(Expr::Binary { right, .. }), .. } if super::edges::is_between(right));
        let few = super::edges::are_last(out);
        let one = std::slice::from_ref(&node);
        let mut changed = Vec::new();
        assigned(one, &mut changed);
        let mut held = held.clone();
        // the lists the loop can't change: where their values are and how many, read before it
        let mut lists: Vec<Name> = Vec::new();
        each_expr(one, &mut |e| {
            if let Expr::Call { name, args } = e
                && (name == AT || length_of(name))
                && let Some(Expr::Variable(v)) = args.first()
                && !lists.contains(v)
                && (name == AT || lists_at(one, v))
            {
                lists.push(v.clone());
            }
        });
        lists.retain(|v| self.own.contains(v) && !self.taken.contains(v) && !changed.contains(v) && !held.contains_key(v));
        if !lists.is_empty() && harmless(one, self.quiet) {
            for v in lists {
                let items = self.fresh(WHOLE, Type::Pointer(Box::new(Type::U8)));
                let count = self.fresh("count", Type::Int);
                // (a variable not given a list yet: a loop that doesn't run reads nothing of it)
                let bytes = Type::Pointer(Box::new(Type::U8));
                out.push(IRNode::Assign { name: items.as_str().into(), value: Expr::Cast { expr: Part::new(int(0)), ty: bytes.clone() } });
                out.push(IRNode::Assign { name: count.as_str().into(), value: int(0) });
                let there = vec![
                    IRNode::Assign { name: items.as_str().into(), value: load(var(&v), bytes) },
                    IRNode::Assign { name: count.as_str().into(), value: load(bin(var(&v), Token::Plus, int(self.pointer)), Type::Int) },
                ];
                out.push(IRNode::If { cond: bin(var(&v), Token::BangEqual, int(0)), then_branch: there, else_branch: None });
                held.insert(v, (items.into(), count.into()));
            }
        }
        if held.is_empty() {
            let IRNode::Loop { cond, body, step } = node else { unreachable!("a loop") };
            out.push(IRNode::Loop { cond, body: self.inside(body, &held), step: self.nodes(step, &held) });
            return;
        }
        // (an index made with a variable something else may change is left with its check)
        let changed = self.unsteady(&node, changed, &held);
        // (`for i in a..=b`, whose rounds are counted down beside `i`: up to the last `i`, where
        // that's an index, so not the greatest int)
        // (for the shorter code: only the loop without checks where no test is needed, `for x in xs`)
        if self.small
            && let Some((sure, counter)) = self.sure(&node, &changed, &held)
            && same(&sure, &bin(var(&counter), Token::GreaterEqual, int(0)))
            && starts_natural(out, &counter)
        {
            let mut quick = vec![node];
            exprs_mut(&mut quick, &mut |e| replace(e, &held, Some((&counter, &changed))));
            let own = self.fresh(NATURAL, Type::Int);
            let inside = mentions(&quick, &counter);
            rename(&mut quick, &counter, &own);
            out.push(IRNode::Assign { name: own.as_str().into(), value: var(&counter) });
            out.append(&mut quick);
            if inside + 1 < self.mentioned.get(&counter).copied().unwrap_or(usize::MAX) {
                out.push(IRNode::Assign { name: counter, value: var(&own) });
            }
            return;
        }
        let twice = !few && (!self.small || (self.depth > 0 && expressions(&node) <= TWICE_SHORT));
        // (what's looked at, and made without checks: the loop with its indexes written out)
        let spelled = if twice { self.spelled_out(&node, &changed) } else { None };
        let looked = spelled.as_ref().unwrap_or(&node);
        let mut shaped = if twice { self.up_to_last(looked) } else { None };
        let mut sure = match &shaped {
            Some((last, _, shaped)) => {
                let steady_last = last.clone();
                self.own.insert(steady_last);
                self.sure(shaped, &changed, &held)
            }
            None => None,
        };
        // (a range's with a step: up to the range's end)
        let stepped = if twice && shaped.is_none() { up_to_end(looked, out) } else { None };
        if let Some((some, shaped)) = &stepped {
            sure = self.sure(shaped, &changed, &held).map(|(sure, counter)| (bin(some.clone(), Token::AndAnd, sure), counter));
        }
        let stepped = stepped.filter(|_| sure.is_some()).map(|(_, shaped)| shaped);
        if sure.is_none() {
            shaped = None;
        }
        let sure = sure.or_else(|| if twice { self.sure(looked, &changed, &held) } else { None });
        // (one that counts with 64-bit numbers: with ints where they hold them)
        if sure.is_none() && !few && (!self.small || self.depth > 0) {
            let made = self.declared.len();
            if let Some(near) = self.near(&node)
                && (!self.small || expressions(&near.node) <= TWICE_SHORT)
            {
                let mut changed = Vec::new();
                assigned(std::slice::from_ref(&near.node), &mut changed);
                let changed = self.unsteady(&near.node, changed, &held);
                if let Some((sure, counter)) = self.sure(&near.node, &changed, &held) {
                    let Near { before, fits, node: quick, mut after } = near;
                    let mut quick = vec![quick];
                    let mut slow = vec![node];
                    exprs_mut(&mut quick, &mut |e| replace(e, &held, Some((&counter, &changed))));
                    exprs_mut(&mut slow, &mut |e| replace(e, &held, None));
                    let own = self.fresh(NATURAL, Type::Int);
                    rename(&mut quick, &counter, &own);
                    if !self.small
                        && let Some(fours) = self.by_fours(&quick[0], &own, &held)
                    {
                        quick.insert(0, fours);
                    }
                    quick.insert(0, IRNode::Assign { name: own.as_str().into(), value: var(&counter) });
                    if after.is_empty() {
                        if mentions(&slow, &counter) < self.mentioned.get(&counter).copied().unwrap_or(usize::MAX) {
                            quick.push(IRNode::Assign { name: counter, value: var(&own) });
                        }
                    } else {
                        rename(&mut after, &counter, &own);
                        quick.append(&mut after);
                    }
                    out.extend(before);
                    let cond = fits.into_iter().chain([sure]).reduce(|a, b| bin(a, Token::AndAnd, b)).expect("one at least");
                    out.push(IRNode::If { cond, then_branch: quick, else_branch: Some(slow) });
                    return;
                }
            }
            self.declared.truncate(made);
        }
        if let Some((sure, counter)) = sure {
            // the loop without checks where they can't fail, and with them
            let mut quick = vec![match shaped {
                Some((last, value, shaped)) => {
                    out.push(IRNode::Assign { name: last, value });
                    shaped
                }
                None => stepped.unwrap_or_else(|| looked.clone()),
            }];
            let mut slow = vec![node];
            exprs_mut(&mut quick, &mut |e| replace(e, &held, Some((&counter, &changed))));
            exprs_mut(&mut slow, &mut |e| replace(e, &held, None));
            // (its counter a variable of its own, known not to be below 0)
            let own = self.fresh(NATURAL, Type::Int);
            rename(&mut quick, &counter, &own);
            if !self.small
                && let Some(fours) = self.by_fours(&quick[0], &own, &held)
            {
                quick.insert(0, fours);
            }
            quick.insert(0, IRNode::Assign { name: own.as_str().into(), value: var(&counter) });
            if mentions(&slow, &counter) < self.mentioned.get(&counter).copied().unwrap_or(usize::MAX) {
                quick.push(IRNode::Assign { name: counter, value: var(&own) });
            }
            out.push(IRNode::If { cond: sure, then_branch: quick, else_branch: if between { None } else { Some(slow) } });
            return;
        }
        let IRNode::Loop { mut cond, body, step } = node else { unreachable!("a loop") };
        if let Some(cond) = &mut cond {
            replace(cond, &held, None);
        }
        out.push(IRNode::Loop { cond, body: self.inside(body, &held), step: self.nodes(step, &held) });
    }

    /// The rounds of quick loop `node`, whose counter `counter` goes up by more than 1 at a time
    /// and is only an index in its short body, four to a test, as long as four are left: each of
    /// the four has the values' address moved on by its rounds, so `counter` moves once.
    fn by_fours(&mut self, node: &IRNode, counter: &str, held: &Held) -> Option<IRNode> {
        let IRNode::Loop { cond: Some(Expr::Binary { left, op, right: limit }), body, step } = node else { return None };
        let marker = |n: &IRNode| matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_)));
        let mut body: Vec<IRNode> = body.iter().filter(|n| !marker(n)).cloned().collect();
        let last = match &step[..] {
            [only] => only.clone(),
            [] => body.pop()?,
            _ => return None,
        };
        let IRNode::Assign { name, value: Expr::Binary { left: from, op: Token::Plus, right: by } } = &last else { return None };
        let plain = |n: &IRNode| matches!(n, IRNode::Store { .. } | IRNode::Assign { .. }) || matches!(n, IRNode::Call { name, .. } if name == super::lower::COPY || name.starts_with("__sf_wide_"));
        if name != counter || !same(left, &var(counter)) || !same(from, &var(counter)) || same(by, &int(1)) || body.is_empty() || !body.iter().all(plain) {
            return None;
        }
        let mut size = 0;
        each_expr(&body, &mut |_| size += 1);
        if size > 24 {
            return None;
        }
        // (every use of the counter: `(values as *T) + counter`, the counter with what's beside it)
        let mut kinds: Vec<(Name, Type)> = Vec::new();
        let mut uses = 0;
        let mut fine = true;
        each_expr(&body, &mut |e| {
            if let Expr::Binary { left, op: Token::Plus, right } = e
                && let Expr::Cast { expr, ty: Type::Pointer(to) } = &**left
                && let Expr::Variable(items) = &**expr
                && held.values().any(|(i, _)| i == items)
                && let Some(beside) = beside(right, counter, &[])
            {
                uses += 1;
                fine &= !matches!(beside, Beside::From(_));
                match kinds.iter().find(|(i, _)| i == items) {
                    Some((_, ty)) => fine &= *ty == **to,
                    None => kinds.push((items.clone(), (**to).clone())),
                }
            }
        });
        if !fine || uses == 0 || uses != mentions(&body, counter) || kinds.len() > 2 {
            return None;
        }
        let bytes = Type::Pointer(Box::new(Type::U8));
        let cast = |e: Expr, ty: &Type| Expr::Cast { expr: Part::new(e), ty: ty.clone() };
        let mut then = Vec::new();
        let mut rounds = body.clone();
        for k in 1..4 {
            let mut round = body.clone();
            for (items, ty) in &kinds {
                let moved = self.fresh("values", bytes.clone());
                let place = bin(cast(var(items), &Type::Pointer(Box::new(ty.clone()))), Token::Plus, bin((**by).clone(), Token::Star, int(k)));
                then.push(IRNode::Assign { name: moved.as_str().into(), value: cast(place, &bytes) });
                exprs_mut(&mut round, &mut |e| put_at(e, items, &moved, counter));
            }
            rounds.extend(round);
        }
        let (four, most) = (self.fresh("four", Type::Int), self.fresh("most", Type::Int));
        then.push(IRNode::Assign { name: four.as_str().into(), value: bin((**by).clone(), Token::Star, int(4)) });
        then.push(IRNode::Assign { name: most.as_str().into(), value: bin((**limit).clone(), Token::Minus, bin((**by).clone(), Token::Star, int(3))) });
        let step = vec![IRNode::Assign { name: counter.into(), value: bin(var(counter), Token::Plus, var(&four)) }];
        then.push(IRNode::Loop { cond: Some(bin(var(counter), op.clone(), var(&most))), body: rounds, step });
        // (four times the step, an int)
        Some(IRNode::If { cond: bin((**by).clone(), Token::Less, int(1 << 28)), then_branch: then, else_branch: None })
    }

    /// Loop `node` that goes on while a count of its rounds, one fewer after each, is above 0, and
    /// whose counter goes up by 1, as one that goes on up to the counter's last value: that value's
    /// variable, what it's given before the loop, and the loop.
    fn up_to_last(&mut self, node: &IRNode) -> Option<(Name, Expr, IRNode)> {
        let IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::Greater, right }), body, step } = node else { return None };
        let Expr::Variable(rounds) = &**left else { return None };
        let [IRNode::Assign { name: fewer, value: Expr::Binary { left: from, op: Token::Minus, right: one } }, IRNode::Assign { name: counter, value: Expr::Binary { left: at, op: Token::Plus, right: by } }] = &step[..] else { return None };
        let by_one = same(by, &int(1)) || matches!(&**by, Expr::Variable(v) if self.ones.contains(v));
        let down = matches!(&**by, Expr::Variable(v) if self.less_ones.contains(v));
        // (a range's count, which goes no further than the greatest int: one of the program's own may)
        if !counts_range(rounds) || !same(right, &int(0)) || fewer != rounds || !same(from, &var(rounds)) || !same(one, &int(1)) || !same(at, &var(counter)) || !(by_one || down) || mentions(body, rounds) != 0 {
            return None;
        }
        let last = self.fresh("last", Type::Int);
        if down {
            let value = bin(var(counter), Token::Minus, bin(var(rounds), Token::Minus, int(1)));
            let step = vec![IRNode::Assign { name: counter.clone(), value: bin(var(counter), Token::Minus, int(1)) }];
            return Some((last.as_str().into(), value, IRNode::Loop { cond: Some(bin(var(counter), Token::GreaterEqual, var(&last))), body: body.clone(), step }));
        }
        let value = bin(var(counter), Token::Plus, bin(var(rounds), Token::Minus, int(1)));
        let step = vec![IRNode::Assign { name: counter.clone(), value: bin(var(counter), Token::Plus, int(1)) }];
        Some((last.as_str().into(), value, IRNode::Loop { cond: Some(bin(var(counter), Token::LessEqual, var(&last))), body: body.clone(), step }))
    }

    /// Loop `node` with the ints that a round only works out from the loop's counter and what stays the same, to use as an index
    /// or two, written out where they're read: `let j = n - 1 - i; s += a[j];`. If it has any. `changed` is what the loop changes.
    fn spelled_out(&self, node: &IRNode, changed: &[Name]) -> Option<IRNode> {
        let IRNode::Loop { cond, body, step } = node else { return None };
        let mut given = Vec::new();
        values_given(std::slice::from_ref(node), &mut given);
        let once = |name: &Name| given.iter().filter(|g| *g == name).count() == 1;
        // (what goes on in each round by the same number: the counter, among others)
        let mut counters = Vec::new();
        for n in step.iter().chain(body.last()) {
            if let IRNode::Assign { name, value: Expr::Binary { left, op: Token::Plus | Token::Minus, right } } = n
                && matches!(&**left, Expr::Variable(v) if v == name)
                && self.steady(right, changed)
                && once(name)
            {
                counters.push(name.clone());
            }
        }
        for (at, n) in body.iter().enumerate() {
            let IRNode::Assign { name, value } = n else { continue };
            if !self.own.contains(name) || self.taken.contains(name) || counters.contains(name) || !once(name) {
                continue;
            }
            let from_counter = |c: &Name| !matches!(beside(value, c, changed), None | Some(Beside::Nothing));
            if !counters.iter().any(from_counter) || mentions(&body[..at], name) != 0 || mentions(step, name) != 0 || cond.iter().any(|c| count(c, name) != 0) {
                continue;
            }
            // (read nowhere but after it)
            if mentions(&body[at..], name) != self.mentioned.get(name).copied().unwrap_or(usize::MAX) {
                continue;
            }
            let (name, value) = (name.clone(), value.clone());
            let mut nodes = body.clone();
            nodes.remove(at);
            exprs_mut(&mut nodes[at..], &mut |e| put(e, &name, &value, false));
            for n in &mut nodes {
                if let IRNode::VarDecl(locals) = n {
                    locals.retain(|l| l.name != name);
                }
            }
            nodes.retain(|n| !matches!(n, IRNode::VarDecl(locals) if locals.is_empty()));
            let node = IRNode::Loop { cond: cond.clone(), body: nodes, step: step.clone() };
            // (another, maybe made of this one)
            return Some(self.spelled_out(&node, changed).unwrap_or(node));
        }
        None
    }

    /// Whether `e` is worked out from numbers and the function's own variables that the loop, which
    /// changes `changed`, doesn't change.
    fn steady(&self, e: &Expr, changed: &[Name]) -> bool {
        steady(e, changed) && {
            let mut fine = true;
            let mut names = |v: &str| fine &= self.own.contains(v) && !self.taken.contains(v);
            fn each(e: &Expr, f: &mut dyn FnMut(&str)) {
                if let Expr::Variable(v) = e {
                    f(v);
                }
                for c in super::optimize::children(e) {
                    each(c, f);
                }
            }
            each(e, &mut names);
            fine
        }
    }

    /// `changed`, the variables loop `node` changes, with those in it that may change unseen: globals, and those whose address
    /// is taken.
    fn unsteady(&self, node: &IRNode, mut changed: Vec<Name>, held: &Held) -> Vec<Name> {
        each_expr(std::slice::from_ref(node), &mut |e| {
            if let Expr::Variable(v) = e
                && (!self.own.contains(v) || self.taken.contains(v))
                && !held.values().any(|(_, count)| count == v)
                && !changed.contains(v)
            {
                changed.push(v.clone());
            }
        });
        changed
    }

    /// If the loop counts up to a limit, and lists it has the places of are indexed with the
    /// counter: the test before it that every such index is in range in every round, and the
    /// counter's name.
    fn sure(&self, node: &IRNode, changed: &[Name], held: &Held) -> Option<(Expr, Name)> {
        let IRNode::Loop { cond: Some(Expr::Binary { left, op, right }), body, step } = node else { return None };
        let Expr::Variable(name) = &**left else { return None };
        // (or down to one)
        let down = matches!(op, Token::Greater | Token::GreaterEqual);
        if !(down || matches!(op, Token::Less | Token::LessEqual)) || !self.own.contains(name) || self.taken.contains(name) || changed.iter().filter(|c| *c == name).count() != 1 {
            return None;
        }
        // (added to once, at the end of each round)
        let last = match &step[..] {
            [only] => only,
            [] => body.iter().rev().find(|n| !matches!(n, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(_))))?,
            _ => return None,
        };
        let IRNode::Assign { name: stepped, value: Expr::Binary { left: from, op: way @ (Token::Plus | Token::Minus), right: by } } = last else { return None };
        if stepped != name || !matches!(&**from, Expr::Variable(v) if v == name) || !self.steady(by, changed) {
            return None;
        }
        if down != (*way == Token::Minus) || down && (self.small || !same(by, &int(1)) || calls_others(body)) {
            return None;
        }
        let mut limit = (**right).clone();
        replace(&mut limit, held, None);
        if !self.steady_or_held(&limit, changed, held) {
            return None;
        }
        // (where it starts is the greatest it is then, and the limit the least)
        let counter = if down {
            let low = if *op == Token::Greater { bin(limit, Token::Plus, int(1)) } else { limit };
            Counter { name: name.clone(), by: int(1), low, limit: var(name), inclusive: true }
        } else {
            Counter { name: name.clone(), by: (**by).clone(), low: var(name), limit, inclusive: *op == Token::LessEqual }
        };
        // (one with a loop inside is left with its checks, and a big one: made twice, it would
        // take more room than it's worth)
        if expressions(node) > TWICE && !super::edges::is_between(right) || body.iter().any(|n| has_loop(n)) {
            return None;
        }
        // each index made of the counter
        let mut tests: Vec<Expr> = Vec::new();
        let test = |t: Expr, tests: &mut Vec<Expr>| {
            let holds = match &t {
                Expr::Binary { left, op: Token::GreaterEqual | Token::LessEqual, right } => same(left, right),
                _ => false,
            };
            if !holds && !tests.iter().any(|u| same(u, &t)) {
                tests.push(t);
            }
        };
        let mut found = false;
        let mut all: Vec<(Name, Beside)> = Vec::new();
        each_expr(std::slice::from_ref(node), &mut |e| {
            if let Expr::Call { name, args } = e
                && name == AT
                && let Expr::Variable(v) = &args[0]
                && let Some((_, count)) = held.get(v)
            {
                // (just those `replace` takes the check from: it sees an index with the lists' lengths known)
                let mut index = args[1].clone();
                replace(&mut index, held, None);
                if let Some(beside) = beside(&index, &counter.name, changed) {
                    all.push((count.clone(), beside));
                }
            }
        });
        for (count, beside) in all {
            found = true;
            let below = |room: Expr| bin(counter.limit.clone(), if counter.inclusive { Token::Less } else { Token::LessEqual }, room);
            match beside {
                Beside::Nothing => {
                    test(bin(counter.low.clone(), Token::GreaterEqual, int(0)), &mut tests);
                    if counter.inclusive || !same(&counter.limit, &var(&count)) {
                        test(below(var(&count)), &mut tests);
                    }
                }
                Beside::Added(e) => {
                    test(bin(counter.low.clone(), Token::GreaterEqual, int(0)), &mut tests);
                    test(bin(e.clone(), Token::GreaterEqual, int(0)), &mut tests);
                    test(bin(e.clone(), Token::LessEqual, var(&count)), &mut tests);
                    test(below(bin(var(&count), Token::Minus, e)), &mut tests);
                }
                Beside::Moved(more, less) => {
                    test(bin(less.clone(), Token::GreaterEqual, int(0)), &mut tests);
                    test(bin(counter.low.clone(), Token::GreaterEqual, less.clone()), &mut tests);
                    test(bin(more.clone(), Token::GreaterEqual, int(0)), &mut tests);
                    test(bin(more.clone(), Token::LessEqual, var(&count)), &mut tests);
                    // (a limit so low that taking from it goes round has no rounds: the loop with its checks then)
                    test(bin(bin(counter.limit.clone(), Token::Minus, less), if counter.inclusive { Token::Less } else { Token::LessEqual }, bin(var(&count), Token::Minus, more)), &mut tests);
                }
                Beside::From(e) => {
                    test(bin(counter.low.clone(), Token::GreaterEqual, int(0)), &mut tests);
                    // (the first round's is the greatest)
                    test(bin(bin(e.clone(), Token::Minus, counter.low.clone()), Token::Less, var(&count)), &mut tests);
                    // (the last one is 0 at least)
                    let past = match e {
                        e if counter.inclusive => e,
                        Expr::Binary { left, op: Token::Minus, right } if same(&right, &int(1)) => (*left).clone(),
                        e => bin(e, Token::Plus, int(1)),
                    };
                    if !same(&past, &counter.limit) {
                        test(bin(counter.limit.clone(), Token::LessEqual, past), &mut tests);
                    }
                }
                Beside::Taken(e) => {
                    test(bin(e.clone(), Token::GreaterEqual, int(0)), &mut tests);
                    test(bin(counter.low.clone(), Token::GreaterEqual, e), &mut tests);
                    if counter.inclusive || !same(&counter.limit, &var(&count)) {
                        test(below(var(&count)), &mut tests);
                    }
                }
            }
        }
        if !found {
            return None;
        }
        // (a step of more than 1: the counter goes up, and never past the greatest int)
        if !same(&counter.by, &int(1)) {
            test(bin(counter.by.clone(), Token::Greater, int(0)), &mut tests);
            test(bin(counter.limit.clone(), Token::LessEqual, bin(int(i64::from(i32::MAX)), Token::Minus, counter.by.clone())), &mut tests);
        } else if counter.inclusive && !down {
            test(bin(counter.limit.clone(), Token::Less, int(i64::from(i32::MAX))), &mut tests);
        }
        let sure = tests.into_iter().reduce(|a, b| bin(a, Token::AndAnd, b))?;
        Some((sure, counter.name))
    }

    /// The same as `steady`, with what a list's length was found to be before the loop.
    fn steady_or_held(&self, e: &Expr, changed: &[Name], held: &Held) -> bool {
        match e {
            Expr::Variable(v) if held.values().any(|(_, count)| count == v) => true,
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } => self.steady_or_held(left, changed, held) && self.steady_or_held(right, changed, held),
            _ => self.steady(e, changed),
        }
    }
}

/// Whether variable `v` holds how many rounds a `for` through a range has left (see the parser's `lower_iterable`).
fn counts_range(v: &str) -> bool {
    v.contains("_.rounds")
}

/// Loop `node` through a range whose step is a variable (`for j in range(i * i, n + 1, i)`), its rounds counted, as one that
/// goes on up to the range's end, and the test that it has any: the same rounds if the step is above 0. `before` are the
/// statements before it, those that worked out the range among them (see the parser's `lower_iterable`).
fn up_to_end(node: &IRNode, before: &[IRNode]) -> Option<(Expr, IRNode)> {
    let IRNode::Loop { cond: Some(Expr::Binary { left, op: Token::Greater, right }), body, step } = node else { return None };
    let Expr::Variable(rounds) = &**left else { return None };
    let [IRNode::Assign { name: fewer, value: Expr::Binary { left: from, op: Token::Minus, right: one } }, IRNode::Assign { name: counter, value: Expr::Binary { left: at, op: Token::Plus, right: by } }] = &step[..] else { return None };
    let Expr::Variable(moves) = &**by else { return None };
    if !counts_range(rounds) || !same(right, &int(0)) || fewer != rounds || !same(from, &var(rounds)) || !same(one, &int(1)) || !same(at, &var(counter)) || mentions(body, rounds) != 0 {
        return None;
    }
    // (the range's variables are numbered one after the other: where it starts, its end, its step, its rounds)
    let (start_of, rest) = rounds.split_once("_.rounds")?;
    let digits = rest.find(|c: char| !c.is_ascii_digit())?;
    let number: usize = rest[..digits].parse().ok()?;
    let name = |what: &str, back: usize| Some(format!("{start_of}_.{what}{}{}", number.checked_sub(back)?, &rest[digits..]));
    let (start, step_of) = (name("start", 3)?, name("step", 1)?);
    if *moves != step_of {
        return None;
    }
    let declared = before.iter().rposition(|n| matches!(n, IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == *rounds)))?;
    let made = &before[declared..];
    // (not one turned around, which starts elsewhere)
    let mut given = Vec::new();
    values_given(made, &mut given);
    let times = |v: &str| given.iter().filter(|g| *g == v).count();
    if times(&start) != 1 || !made.iter().any(|n| matches!(n, IRNode::Assign { name, value: Expr::Variable(v) } if name == counter && *v == start)) || times(counter) != 1 {
        return None;
    }
    // (a range's end is in it if its rounds are one more than the end less the start)
    let (end, stop) = (name("end", 2)?, name("stop", 2)?);
    let (end, op) = if times(&stop) == 1 {
        (stop, Token::Less)
    } else if times(&end) == 1 {
        let many = bin(var(&end), Token::Minus, var(&start));
        let first = made.iter().find_map(|n| match n {
            IRNode::If { then_branch, else_branch: None, .. } => match &then_branch[..] {
                [IRNode::Assign { name, value }] if name == rounds => Some(value),
                _ => None,
            },
            _ => None,
        })?;
        if same(first, &many) {
            (end, Token::Less)
        } else if same(first, &bin(many, Token::Plus, int(1))) {
            (end, Token::LessEqual)
        } else {
            return None;
        }
    } else {
        return None;
    };
    let some = bin(var(rounds), Token::Greater, int(0));
    let step = vec![step[1].clone()];
    Some((some, IRNode::Loop { cond: Some(bin(var(counter), op, var(&end))), body: body.clone(), step }))
}

/// How big `node` is: its expressions.
fn expressions(node: &IRNode) -> usize {
    let mut size = 0;
    each_expr(std::slice::from_ref(node), &mut |_| size += 1);
    size
}

/// Whether the last of `before` to give variable `v` a value gives it a number that isn't below 0.
fn starts_natural(before: &[IRNode], v: &str) -> bool {
    for node in before.iter().rev() {
        match node {
            IRNode::Assign { name, value } if name == v => return matches!(value, Expr::Literal(Literal::Int(n)) if *n >= 0),
            IRNode::VarDecl(locals) if locals.iter().any(|l| l.name == v) => return locals.iter().any(|l| l.name == v && matches!(l.init, Some(Literal::Int(n)) if n >= 0)),
            other => {
                let mut names = Vec::new();
                assigned(std::slice::from_ref(other), &mut names);
                if names.iter().any(|n| n == v) {
                    return false;
                }
            }
        }
    }
    false
}

/// Calls `f` with `e` and everything in it.
fn walk(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    for c in super::optimize::children(e) {
        walk(c, f);
    }
}

/// How many times `e` names variable `x`.
fn count(e: &Expr, x: &str) -> usize {
    let mut n = 0;
    walk(e, &mut |e| n += usize::from(matches!(e, Expr::Variable(v) if v == x)));
    n
}

/// How many times `nodes` name variable `x`, to read or to write.
pub(super) fn mentions(nodes: &[IRNode], x: &str) -> usize {
    let mut n = 0;
    each_expr(nodes, &mut |e| n += usize::from(matches!(e, Expr::Variable(v) if v == x)));
    let mut changed = Vec::new();
    values_given(nodes, &mut changed);
    n + changed.iter().filter(|v| *v == x).count()
}

/// `e` with variable `x` read as `value` (or, `address`, its address as `value`).
fn put(e: &mut Expr, x: &str, value: &Expr, address: bool) {
    let here = match e {
        Expr::Unary { op: Token::Ampersand, expr } if address => matches!(&**expr, Expr::Variable(v) if v == x),
        Expr::Variable(v) if !address => v == x,
        _ => false,
    };
    if here {
        *e = value.clone();
        return;
    }
    for c in children_mut(e) {
        put(c, x, value, address);
    }
}

/// `e` with each value of list values `items` at an index made of `counter` read from `moved`.
fn put_at(e: &mut Expr, items: &str, moved: &str, counter: &str) {
    if let Expr::Binary { left, op: Token::Plus, right } = e
        && let Expr::Cast { expr, .. } = &mut **left
        && matches!(&**expr, Expr::Variable(v) if v == items)
        && beside(right, counter, &[]).is_some()
    {
        **expr = var(moved);
        return;
    }
    for c in children_mut(e) {
        put_at(c, items, moved, counter);
    }
}

/// Whether `nodes` write nothing but variables of the function's own, and call only what's known
/// to change nothing else.
fn only_variables(nodes: &[IRNode]) -> bool {
    fn local(e: &Expr) -> bool {
        match e {
            Expr::Cast { expr, .. } => local(expr),
            Expr::Unary { op: Token::Ampersand, expr } => matches!(&**expr, Expr::Variable(_)),
            _ => false,
        }
    }
    let mut fine = true;
    let mut call = |name: &str, args: &[Expr]| {
        fine &= known(name)
            && match name {
                super::lower::COPY | super::lower::ZERO => args.first().is_some_and(local),
                "__sf_wide_cmp" | "__sf_wide_truth" | "__sf_wide_float" => true,
                _ if name.starts_with("__sf_wide_") => ["set", "from_int", "from_pointer", "from_u32"].contains(&&name[10..]) || args.last().is_some_and(local),
                _ => true,
            };
    };
    fn statements(nodes: &[IRNode], call: &mut dyn FnMut(&str, &[Expr])) -> bool {
        nodes.iter().all(|node| match node {
            IRNode::Call { name, args } => {
                call(name, args);
                true
            }
            IRNode::Store { .. } | IRNode::Print { .. } => false,
            IRNode::If { then_branch, else_branch, .. } => statements(then_branch, call) && statements(else_branch.as_deref().unwrap_or_default(), call),
            _ => true,
        })
    }
    let plain = statements(nodes, &mut call);
    each_expr(nodes, &mut |e| {
        if let Expr::Call { name, args } = e {
            call(name, args);
        }
    });
    fine && plain
}

fn has_loop(node: &IRNode) -> bool {
    match node {
        IRNode::Loop { .. } => true,
        IRNode::If { then_branch, else_branch, .. } => then_branch.iter().chain(else_branch.iter().flatten()).any(has_loop),
        _ => false,
    }
}

/// Whether list variable `v` is indexed in `nodes`.
fn lists_at(nodes: &[IRNode], v: &str) -> bool {
    let mut found = false;
    each_expr(nodes, &mut |e| found |= matches!(e, Expr::Call { name, args } if name == AT && matches!(args.first(), Some(Expr::Variable(w)) if w == v)));
    found
}

/// Whether `e` is worked out from numbers and variables not in `changed`, with `+`, `-` and `*`.
pub(super) fn steady(e: &Expr, changed: &[Name]) -> bool {
    match e {
        Expr::Literal(Literal::Int(n)) => i32::try_from(*n).is_ok(),
        Expr::Variable(v) => !changed.contains(v),
        Expr::Binary { left, op: Token::Plus | Token::Minus | Token::Star, right } => steady(left, changed) && steady(right, changed),
        _ => false,
    }
}

/// Whether `nodes` call functions of the program's own, whose code may go in their place, there twice then: next to
/// them a check of the loop's own is nothing.
fn calls_others(nodes: &[IRNode]) -> bool {
    let other = |name: &str| !name.starts_with("__sf_") && !known(name) && !name.contains('<');
    let mut any = false;
    each_expr(nodes, &mut |e| any |= matches!(e, Expr::Call { name, .. } if other(name)));
    fn statements(nodes: &[IRNode], other: &dyn Fn(&str) -> bool) -> bool {
        nodes.iter().any(|node| match node {
            IRNode::Call { name, .. } => other(name),
            IRNode::If { then_branch, else_branch, .. } => statements(then_branch, other) || statements(else_branch.as_deref().unwrap_or_default(), other),
            IRNode::Loop { body, step, .. } => statements(body, other) || statements(step, other),
            _ => false,
        })
    }
    any || statements(nodes, &other)
}

/// Index `e` as the counter and what's beside it, if it's that.
fn beside(e: &Expr, counter: &str, changed: &[Name]) -> Option<Beside> {
    let is_it = |e: &Expr| matches!(e, Expr::Variable(v) if v == counter);
    match e {
        e if is_it(e) => Some(Beside::Nothing),
        Expr::Binary { left, op: Token::Plus, right } if is_it(left) && steady(right, changed) => Some(Beside::Added((**right).clone())),
        Expr::Binary { left, op: Token::Plus, right } if is_it(right) && steady(left, changed) => Some(Beside::Added((**left).clone())),
        Expr::Binary { left, op: Token::Minus, right } if is_it(left) && steady(right, changed) => Some(Beside::Taken((**right).clone())),
        // (from the end: `n - 1 - i`, `n - i - 1`)
        Expr::Binary { left, op: Token::Minus, right } if is_it(right) && steady(left, changed) => Some(Beside::From((**left).clone())),
        Expr::Binary { left, op: Token::Minus, right } if steady(right, changed) => {
            let less = (**right).clone();
            match beside(left, counter, changed)? {
                Beside::From(e) => Some(Beside::From(bin(e, Token::Minus, less))),
                Beside::Added(e) => Some(Beside::Moved(e, less)),
                _ => None,
            }
        }
        // (`row * w + x + 1`, `row * w + (x - 1)`)
        Expr::Binary { left, op: Token::Plus, right } => {
            let (of, more) = if steady(right, changed) { (left, right) } else if steady(left, changed) { (right, left) } else { return None };
            let more = (**more).clone();
            match beside(of, counter, changed)? {
                Beside::Added(e) => Some(Beside::Added(bin(e, Token::Plus, more))),
                Beside::Taken(e) => Some(Beside::Moved(more, e)),
                Beside::Moved(e, less) => Some(Beside::Moved(bin(e, Token::Plus, more), less)),
                Beside::From(e) => Some(Beside::From(bin(e, Token::Plus, more))),
                Beside::Nothing => None,
            }
        }
        _ => None,
    }
}

/// The place of the value of type `to` that `args` (`__sf_list_at`'s) say, in a list whose `count`
/// values are at `items`.
fn checked(items: Expr, count: Expr, to: &Type, args: &[Expr]) -> Expr {
    let values = Expr::Cast { expr: Part::new(items), ty: Type::Pointer(Box::new(to.clone())) };
    bin(values, Token::Plus, Expr::Call { name: INDEX_OF.into(), args: vec![args[1].clone(), count, args[3].clone()] })
}

/// `e` with each value of a list that isn't looked at in a quick loop read as an array's element is,
/// its index checked first, if the index calls nothing that could change the list.
fn others(e: &mut Expr, pointer: i64) {
    for c in children_mut(e) {
        others(c, pointer);
    }
    if let Expr::Cast { expr, ty: Type::Pointer(to) } = e
        && let Expr::Call { name, args } = &**expr
        && name == AT
        && let Expr::Variable(v) = &args[0]
        && same(&args[2], &int(plain_size(to)))
    {
        let mut calls = false;
        walk(&args[1], &mut |e| calls |= matches!(e, Expr::Call { name, .. } if name != INDEX_OF) || matches!(e, Expr::Method { .. } | Expr::Bind { .. }));
        if !calls {
            let items = load(var(v), Type::Pointer(Box::new(Type::U8)));
            let count = load(bin(var(v), Token::Plus, int(pointer)), Type::Int);
            *e = checked(items, count, to, args);
        }
    }
}

/// `e` with each index of a list in `held` made from where its values are and how many it has,
/// known before the loop, and its length that number; with `sure`, unchecked where the index is
/// made of that counter (and variables not in the names given with it).
fn replace(e: &mut Expr, held: &Held, sure: Option<(&Name, &Vec<Name>)>) {
    // (`*(p as *int)` of a value: as an array's element is written, `*((values as *int) + i)`)
    if let Expr::Cast { expr, ty: Type::Pointer(to) } = e
        && let Expr::Call { name, args } = &**expr
        && name == AT
        && let Expr::Variable(v) = &args[0]
        && let Some((items, _)) = held.get(v)
        && let Some((counter, changed)) = sure
        && beside(&args[1], counter, changed).is_some()
        && same(&args[2], &int(plain_size(to)))
    {
        let values = Expr::Cast { expr: Part::new(var(items)), ty: Type::Pointer(to.clone()) };
        *e = bin(values, Token::Plus, args[1].clone());
        return;
    }
    for c in children_mut(e) {
        replace(c, held, sure);
    }
    // (a number's place: as an array's element too, at an index checked first)
    if let Expr::Cast { expr, ty: Type::Pointer(to) } = e
        && let Expr::Call { name, args } = &**expr
        && name == AT
        && let Expr::Variable(v) = &args[0]
        && let Some((items, count)) = held.get(v)
        && !matches!(args[1], Expr::Literal(_))
        && same(&args[2], &int(plain_size(to)))
    {
        *e = checked(var(items), var(count), to, args);
        return;
    }
    let Expr::Call { name, args } = e else { return };
    let Some(Expr::Variable(v)) = args.first() else { return };
    let Some((items, count)) = held.get(v) else { return };
    if length_of(name) {
        *e = var(count);
        return;
    }
    if name != AT || matches!(args[1], Expr::Literal(_)) {
        return;
    }
    let (index, size) = (args[1].clone(), args[2].clone());
    // (a value of 1, 2, 4 or 8 bytes: as an array's element is)
    if let Some(ty) = sized(&size) {
        let bytes = |e| Expr::Cast { expr: Part::new(e), ty: Type::Pointer(Box::new(Type::U8)) };
        *e = bytes(match sure {
            Some((counter, changed)) if beside(&index, counter, changed).is_some() => bin(Expr::Cast { expr: Part::new(var(items)), ty: Type::Pointer(Box::new(ty)) }, Token::Plus, index),
            _ => checked(var(items), var(count), &ty, args),
        });
        return;
    }
    if let Some((counter, changed)) = sure
        && beside(&index, counter, changed).is_some()
    {
        *e = bin(var(items), Token::Plus, bin(index, Token::Star, size));
        return;
    }
    *e = Expr::Call { name: ("__sf_list_in").into(), args: vec![var(items), var(count), index, size, args[3].clone()] };
}

/// A type whose values take `size` bytes, if that's what a register takes.
fn sized(size: &Expr) -> Option<Type> {
    match size {
        Expr::Literal(Literal::Int(n @ (2 | 4 | 8))) => Some(Type::Array(Box::new(Type::U8), *n as usize)),
        Expr::Literal(Literal::Int(1)) => Some(Type::U8),
        _ => None,
    }
}

/// The bytes a value of type `ty` takes, if it's a number of 1, 2, 4 or 8 bytes (else 0).
pub(super) fn plain_size(ty: &Type) -> i64 {
    match ty {
        Type::U8 | Type::I8 | Type::Bool => 1,
        Type::I16 | Type::U16 => 2,
        Type::Int | Type::U32 | Type::F32 | Type::Char => 4,
        Type::Float => 8,
        Type::Array(of, n) if **of == Type::U8 && *n == 8 => 8,
        _ => 0,
    }
}
