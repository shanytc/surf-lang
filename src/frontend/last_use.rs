//! A list, a map or a set let go of right after the last statement that uses it, not at the end of the block it's
//! declared in, where what comes after makes another: the most memory a program holds at once is what it needs at once.
//! (In a function the letting go only moves up. `main` leaves its lists to the system as it ends: there it's a few
//! bytes more, for what may be most of the memory, so not for a list of a few values: see `Look::small`.)
//!
//! Nothing of it shows: only what does nothing but free memory as it goes is let go of early (see `only_frees`), and
//! only where nothing that sees into the list is left. A variable given what may point into it (`&v[0]`, `v.begin()`, a
//! loop's variable that sees a value where the list keeps it, a struct with a pointer in it) counts as the list
//! itself: the last use is the last of any of them. Where such a pointer goes somewhere that can't be followed (stored
//! through another, in a global, in a list of pointers, in a lambda), the list stays until its block's end.

use super::ast::{Expr, PrintArg};
use super::ir::IRNode;
use super::optimize::{children, visit};
use super::structs::{self, Defs};
use super::names::{Name, kept};
use super::types::{Ty, Types};
use super::{parser, preprocess, runtime};
use crate::fast::HashSet;

/// What's asked of the program around a block.
pub struct Look<'a> {
    pub types: &'a Types,
    pub defs: &'a Defs,
    /// whether a variable sees a value where a list keeps it, without holding it
    pub sees: &'a dyn Fn(&str) -> bool,
    /// whether a function of the program may keep a pointer it's given (see [`keeps`])
    pub keeps: bool,
    /// whether the block's lists are left to the system at its end (`main`'s)
    pub left: bool,
}

/// The methods that add to a list, a map or a set.
const ADDS: [&str; 10] = ["append", "push", "push_back", "emplace_back", "add", "Add", "extend", "insert", "resize", "reserve"];

/// The most values a list written out has to be left alone in `main`.
const FEW: usize = 64;

/// Whether any function of program `nodes` puts a pointer somewhere that outlives it: through another pointer, in a
/// global, in a list of them.
pub fn keeps(nodes: &[IRNode], types: &Types, defs: &Defs) -> bool {
    let look = Look { types, defs, sees: &|_| false, keeps: false, left: false };
    nodes.iter().any(|n| {
        let IRNode::Function { name, body, .. } = n else { return false };
        if library(name) {
            return false;
        }
        let (mut kept, mut given) = (false, false);
        visit(
            body,
            &mut |n| {
                kept |= match n {
                    IRNode::Store { value, .. } => look.points(&types.of(value)),
                    IRNode::Assign { name, .. } => name.starts_with(parser::GLOBAL_PREFIX) && look.points(&types.var(name)),
                    _ => false,
                }
            },
            // (into a list of pointers: one of numbers has nowhere for them. `v.erase(first, last)`)
            &mut |e| {
                if let Expr::Method { receiver, args, .. } = e {
                    let on = types.of(receiver);
                    given |= look.surfs(&on) && look.points(&on) && args.iter().any(|a| look.points(&types.of(a)));
                }
            },
        );
        kept || given
    })
}

/// Whether `name` is one of Surf's own functions, which keep no pointer they're given.
fn library(name: &str) -> bool {
    preprocess::library_code(name) || runtime::is_runtime(name) && structs::method_parts(name).is_none()
}

/// The variables of block `stmts` to let go of early, each with the place of the last statement that uses it. `freed`
/// says which variables may be: those that only free memory.
pub fn ends(stmts: &[IRNode], look: &Look, freed: &dyn Fn(&str, &Ty) -> bool) -> Vec<(usize, String)> {
    let mut made: Vec<(usize, &str)> = Vec::new();
    for (i, s) in stmts.iter().enumerate() {
        if let IRNode::VarDecl(locals) = s {
            made.extend(locals.iter().filter(|l| freed(&l.name, &look.types.var(&l.name))).map(|l| (i, l.name.as_str())));
        }
    }
    // (the last statement that makes a list: nothing is let go of early after it)
    let Some(needs) = (!made.is_empty()).then(|| stmts.iter().rposition(|s| look.makes(s, stmts))).flatten() else { return Vec::new() };
    made.retain(|(from, _)| *from < needs);
    made.into_iter()
        .filter_map(|(from, v)| {
            if look.left && look.small(&stmts[from..], v) {
                return None;
            }
            let last = look.last(&stmts[from..], v)? + from;
            (last > from && last < needs).then(|| (last, v.to_string()))
        })
        .collect()
}

/// A walk through the statements after one variable: what may point into it so far.
struct Seen<'a, 'b> {
    look: &'b Look<'a>,
    names: HashSet<String>,
    /// the variables declared in the statements looked at
    here: HashSet<&'b str>,
}

impl Look<'_> {
    /// Whether statement `s` of block `stmts` makes a list, a map or a set, or adds to one: where only what may be
    /// big counts (see `left`), one that isn't known to stay small.
    fn makes(&self, s: &IRNode, stmts: &[IRNode]) -> bool {
        let big = |v: &str| !self.left || !self.small(stmts, v);
        let (mut declares, mut adds) = (false, false);
        visit(
            std::slice::from_ref(s),
            &mut |n| {
                if let IRNode::VarDecl(locals) = n {
                    declares |= locals.iter().any(|l| self.own(&self.types.var(&l.name)) && big(&l.name));
                }
            },
            &mut |e| {
                if let Expr::Method { receiver, method, .. } = e {
                    adds |= ADDS.contains(&method.as_str()) && self.own(&self.types.of(receiver)) && !matches!(&**receiver, Expr::Variable(v) if !big(v));
                }
            },
        );
        declares || adds
    }

    /// Whether `v`, if it's declared in `stmts`, never has more than a few values: it's given them written out, and nothing
    /// adds to it in a loop, or many at once, or has it to do so.
    fn small(&self, stmts: &[IRNode], v: &str) -> bool {
        let is = |e: &Expr| matches!(e, Expr::Variable(name) if name == v);
        let mut given = false;
        let grown = std::cell::Cell::new(false);
        let grows = |more: bool| grown.set(grown.get() || more);
        visit(
            stmts,
            &mut |n| match n {
                IRNode::Assign { name, value } if name == v => {
                    given = true;
                    grows(match value {
                        Expr::ArrayLit { elems, repeat, .. } => *repeat || elems.len() > FEW,
                        Expr::Call { name, args } => !matches!(name.as_str(), "#set" | "#map") || args.len() > FEW,
                        _ => true,
                    })
                }
                // (another name for it, which may add to it)
                IRNode::Assign { value, .. } | IRNode::Store { value, .. } => grows(is(value)),
                IRNode::Loop { body, .. } => visit(body, &mut |_| {}, &mut |e| grows(matches!(e, Expr::Method { receiver, method, .. } if is(receiver) && ADDS.contains(&method.as_str())))),
                _ => {}
            },
            &mut |e| {
                grows(match e {
                    Expr::Method { receiver, method, args } => is(receiver) && matches!(method.as_str(), "extend" | "insert" | "resize" | "reserve") || args.iter().any(is),
                    Expr::Call { name, args } => name != "len" && args.iter().any(is),
                    _ => false,
                })
            },
        );
        given && !grown.get()
    }

    /// Whether `t` is a list, a map or a set that variables share.
    fn own(&self, t: &Ty) -> bool {
        matches!(t, Ty::Cell(inner) if matches!(&**inner, Ty::Struct(s) if ["List<", "Map<", "Set<"].iter().any(|own| s.starts_with(own))))
    }

    /// Whether `t` is a text or one of Surf's own structs, whose methods keep nothing but what's put in.
    fn surfs(&self, t: &Ty) -> bool {
        match t {
            Ty::Str => true,
            Ty::Cell(inner) | Ty::Ptr(inner) => self.surfs(inner),
            Ty::Struct(s) => preprocess::library_struct(s.split('<').next().unwrap_or(s)),
            _ => false,
        }
    }

    /// Whether a value of type `t` may have a pointer in it that nothing counts.
    fn points(&self, t: &Ty) -> bool {
        self.pointing(t, &mut Vec::new())
    }

    fn pointing(&self, t: &Ty, seen: &mut Vec<Name>) -> bool {
        match t {
            Ty::Unknown | Ty::Ptr(_) | Ty::View(_) | Ty::Fn(..) => true,
            Ty::Array(elem, _) | Ty::Cell(elem) => self.pointing(elem, seen),
            Ty::Struct(s) => {
                // (a list's own pointer to what it holds isn't one: what it holds might be. `List<*int>`)
                if self.own(&Ty::Cell(kept(t.clone()))) {
                    return s.contains(['*', '#']) || self.inner_structs(s).any(|inner| self.pointing(&Ty::Struct(inner.into()), seen));
                }
                if seen.contains(s) {
                    return false;
                }
                seen.push(*s);
                match self.defs.strukt(s) {
                    Some(_) => self.defs.lineage(s).iter().any(|class| self.defs.strukt(class).is_none_or(|def| def.fields.iter().any(|f| self.pointing(&Ty::from_declared(&f.ty), seen)))),
                    None => true,
                }
            }
            _ => false,
        }
    }

    /// The structs named in what list type `s` holds: `Point` of `List<Point>`.
    fn inner_structs<'s>(&'s self, s: &'s str) -> impl Iterator<Item = String> + 's {
        let inside = s.split_once('<').map_or("", |(_, rest)| rest);
        inside.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| self.defs.strukt(w).is_some()).map(str::to_string)
    }

    /// The last of `stmts` that uses `v`, or what may point into it; `None` if that can't be told.
    fn last(&self, stmts: &[IRNode], v: &str) -> Option<usize> {
        let mut here = HashSet::default();
        fn declared<'n>(nodes: &'n [IRNode], here: &mut HashSet<&'n str>) {
            for n in nodes {
                match n {
                    IRNode::VarDecl(locals) => here.extend(locals.iter().map(|l| l.name.as_str())),
                    IRNode::If { then_branch, else_branch, .. } => {
                        declared(then_branch, here);
                        declared(else_branch.as_deref().unwrap_or_default(), here);
                    }
                    IRNode::Loop { body, step, .. } => {
                        declared(body, here);
                        declared(step, here);
                    }
                    _ => {}
                }
            }
        }
        declared(stmts, &mut here);
        let mut seen = Seen { look: self, names: HashSet::from_iter([v.to_string()]), here };
        // (again for as long as more variables turn out to see into it)
        loop {
            let before = seen.names.len();
            seen.stmts(stmts)?;
            if seen.names.len() == before {
                break;
            }
        }
        // (one with a destructor of the program's own may use what it points to as it goes, at the block's end)
        if seen.names.iter().any(|name| name != v && self.types.has_destructor(&self.types.var(name))) {
            return None;
        }
        let last = stmts.iter().rposition(|s| seen.uses(s))?;
        // (nothing runs after a statement that leaves)
        (!matches!(stmts[last], IRNode::Return(_) | IRNode::Break(_) | IRNode::Continue(_))).then_some(last)
    }
}

impl Seen<'_, '_> {
    fn uses(&self, s: &IRNode) -> bool {
        let (mut given, mut named) = (false, false);
        visit(
            std::slice::from_ref(s),
            &mut |n| match n {
                IRNode::Assign { name, .. } => given |= self.names.contains(name),
                IRNode::Print { args, .. } => given |= args.iter().any(|a| matches!(a, PrintArg::Variable(v) if self.names.contains(v))),
                _ => {}
            },
            &mut |e| named |= matches!(e, Expr::Variable(v) if self.names.contains(v)),
        );
        given || named
    }

    fn mentions(&self, e: &Expr) -> bool {
        matches!(e, Expr::Variable(v) if self.names.contains(v)) || children(e).into_iter().any(|c| self.mentions(c))
    }

    /// Whether the value of `e` may have a pointer in it to what's followed.
    fn carries(&self, e: &Expr) -> bool {
        self.mentions(e) && self.look.points(&self.look.types.of(e))
    }

    fn stmts(&mut self, nodes: &[IRNode]) -> Option<()> {
        for n in nodes {
            match n {
                IRNode::Assign { name, value } => {
                    self.expr(value)?;
                    if self.carries(value) || self.mentions(value) && (self.look.sees)(name) {
                        if !self.here.contains(name.as_str()) {
                            return None;
                        }
                        self.names.insert(name.clone());
                    }
                }
                IRNode::Store { dst, value } => {
                    self.expr(dst)?;
                    self.expr(value)?;
                    if self.carries(value) {
                        return None;
                    }
                }
                IRNode::Eval(e) => self.expr(e)?,
                IRNode::Return(Some(e)) => {
                    self.expr(e)?;
                    if self.carries(e) {
                        return None;
                    }
                }
                IRNode::Print { args, .. } => {
                    for a in args {
                        if let PrintArg::Expr(e) = a {
                            self.expr(e)?;
                        }
                    }
                }
                IRNode::Call { name, args } => self.call(name, args)?,
                IRNode::If { cond, then_branch, else_branch } => {
                    // (what a `defer` puts off runs at the block's end)
                    if matches!(cond, Expr::Call { name, .. } if name == structs::DEFER) && then_branch.iter().any(|s| self.uses(s)) {
                        return None;
                    }
                    self.expr(cond)?;
                    self.stmts(then_branch)?;
                    self.stmts(else_branch.as_deref().unwrap_or_default())?;
                }
                IRNode::Loop { cond, body, step } => {
                    if let Some(cond) = cond {
                        self.expr(cond)?;
                    }
                    self.stmts(body)?;
                    self.stmts(step)?;
                }
                _ => {}
            }
        }
        Some(())
    }

    fn call(&mut self, name: &str, args: &[Expr]) -> Option<()> {
        for a in args {
            self.expr(a)?;
        }
        if !args.iter().any(|a| self.mentions(a)) {
            return Some(());
        }
        // (a lambda that uses it, and a function of the program's that may keep a pointer to it)
        if name.starts_with('#') || self.look.keeps && !library(name) {
            return None;
        }
        // (a pointer to it given with something that holds pointers, which it may be put in)
        let holds = |a: &Expr| match self.look.types.of(a) {
            Ty::Ptr(to) => self.look.points(&to),
            t => self.look.points(&t),
        };
        let carried = args.iter().position(|a| self.carries(a));
        if carried.is_some_and(|at| args.iter().enumerate().any(|(i, a)| i != at && !self.carries(a) && holds(a))) {
            return None;
        }
        Some(())
    }

    fn expr(&mut self, e: &Expr) -> Option<()> {
        if !self.mentions(e) {
            return Some(());
        }
        match e {
            Expr::Call { name, args } => self.call(name, args),
            Expr::Method { receiver, args, .. } => {
                self.expr(receiver)?;
                for a in args {
                    self.expr(a)?;
                }
                let on = self.look.types.of(receiver);
                let put_in = args.iter().any(|a| self.carries(a));
                // (a pointer put in a list of pointers, or given to a method of the program's)
                let fine = if self.look.surfs(&on) { !put_in || !self.look.points(&on) } else { !put_in && !self.look.keeps };
                fine.then_some(())
            }
            Expr::Bind { name, value, body } => {
                self.expr(value)?;
                if self.mentions(value) {
                    self.names.insert(name.clone());
                }
                self.expr(body)
            }
            Expr::StructLit { fields, call, .. } => {
                for (_, f) in fields {
                    self.expr(f)?;
                }
                if *call && self.look.keeps { None } else { Some(()) }
            }
            _ => children(e).into_iter().try_for_each(|c| self.expr(c)),
        }
    }
}
