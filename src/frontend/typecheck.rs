//! The type checker: values must fit the types written for them, and operators their operands.
//!
//! The parser records what to check as it reads the program, with where each value is written.
//! The checks run once the whole program is read, when every function's types are known and the
//! types of variables without a written type have been inferred (see [`Types`]). A variable
//! declared with a plain `let` takes any value; only values going into something with a written
//! type (`int x`, `let x: int`, `auto x = ...`, `p: *int`, `-> int`) are compared with it.

use crate::frontend::names::Name;
use std::cell::RefCell;
use crate::fast::{HashMap, HashSet, Pieces};

use super::format::Hole;
use super::parser::closest;
use super::strings::Takes;
use super::structs::{self, Access, Defs, CONSTRUCTOR};
use super::types::{MethodTarget, Ty, Types};
use super::{Part, Expr, Heap, IRNode, Literal, Token, Type};
use crate::diagnostics::{Diagnostic, Span};

/// How a variable's type is given.
#[derive(Debug, Clone)]
pub(crate) enum Declared {
    /// `let x`, a parameter without a type: whatever is assigned to it
    No,
    /// `let x: int`, `int x`, `p: *int`, ...: `span` is where the type is written
    Type(Type, Span),
    /// `auto x = value`: the type of `value`, which is written at `span`
    Auto(Expr, Span),
}

#[derive(Debug, Clone)]
pub(crate) struct VarInfo {
    /// the name as written
    pub source: Name,
    pub declared: Declared,
    /// read-only (`const x`, ...): where that's written, and how
    pub readonly: Option<(Span, Name)>,
    /// where its name is declared
    pub span: Span,
}

/// What the checker needs to know about a function.
#[derive(Debug, Clone)]
pub(crate) struct FuncInfo {
    /// IR names of the parameters
    pub params: Vec<Name>,
    /// where the return type is written (`-> int`, or the `int` in `int add(...)`)
    pub returns_span: Option<Span>,
    /// the `}` a function that gives a value may run into without having given one: always (`true`), or if none of
    /// the functions it calls there ends the program
    pub runs_out: Option<(Span, bool)>,
}

#[derive(Debug, Clone)]
pub(crate) enum Check {
    /// `value` (written at `span`) goes into variable `var` (an IR name)
    IntoVar { var: String, value: Expr, span: Span },
    /// `value` goes where `place` (`*p`, `a[i]`) points
    IntoPlace { place: Expr, value: Part<Expr>, span: Span },
    /// argument `index` of a call to `func`
    Arg { func: String, index: usize, value: Expr, span: Span },
    /// `callee(...)` with `args` arguments, where `callee` (at `callee_span`) is a value: it
    /// must be a function that takes as many
    /// (`piped`: the value before a `|>` at that place is its one argument)
    Called { callee: Part<Expr>, callee_span: Span, args: usize, span: Span, piped: Option<Span> },
    /// argument `index` of a call of the value `callee`
    ValueArg { callee: Part<Expr>, index: usize, value: Expr, span: Span },
    /// `return value` in `func`
    Return { func: String, value: Expr, span: Span },
    /// `*pointer`, or `pointer[i]` if `index`; `span` is the pointer's
    Deref { pointer: Expr, span: Span, index: bool },
    /// `left op right`, each with where it's written
    Operator { op: Token, left: (Part<Expr>, Span), right: (Part<Expr>, Span) },
    /// a number's function (`max(a, b)`, `a.max(b)`) given these: lane by lane if the first is a
    /// vector, the others then of its type or numbers (see `vectors::lanewise_function`)
    Lanes { func: String, args: Vec<(Expr, Span)> },
    /// `value as ty` (and the other ways to write it); `span` is the value's
    Cast { value: Expr, ty: Type, span: Span },
    /// `base[index]`: the index must be an int, and in range for an array if it's a constant
    Index { index: Expr, span: Span, base: Part<Expr> },
    /// an array literal's values (and where each is), and their type if written (Go)
    ArrayLit { elems: Vec<(Expr, Span)>, elem: Option<Type>, span: Span },
    /// what `for x in ...` goes through: an array
    Iterate { value: Expr, span: Span },
    /// a loop's two names, each value of `items` given out to them (see `tuples::EACH_PART`)
    EachUnpacked { items: Expr, span: Span },
    /// `base.field` (or `base->field`): `span` is the field's name, `base_span` the base's
    Field { base: Part<Expr>, field: String, span: Span, base_span: Span },
    /// `receiver.method(args)`: `span` is the method's name, `call` the name and arguments
    Method { receiver: Part<Expr>, method: String, args: Vec<(Expr, Span)>, span: Span, call: Span, receiver_span: Span },
    /// a struct literal (see `Expr::StructLit`): each field's name (and where, if written) and
    /// value (and where); one without a name is checked where its value goes
    StructLit { name: Option<Name>, fields: Vec<(Option<(Name, Span)>, Expr, Span)>, call: bool, span: Span, from: String },
    /// `base.name` or `base.name(...)` (`name` written at `span`) in function `from`: a `private`
    /// or `protected` member must be used where it may be
    Member { base: Part<Expr>, name: String, span: Span, from: String },
    /// `delete value` (`value` written at `span`): a pointer
    Delete { value: Expr, span: Span },
    /// Rust's `[value; n]`: copies of `value`, which mustn't have a destructor
    Repeat { value: Expr, span: Span },
    /// a value `print` shows, and the placeholder it fills
    Printed { value: Expr, span: Span, hole: Option<Hole> },
    /// `value` (at `span`) is piped to more than one `_`, and so kept in a hidden variable
    Piped { value: Expr, span: Span },
    /// a condition, or the operand of `!`, `-` or `~` (`op`)
    Truth { value: Expr, span: Span, op: Option<Token> },
    /// comparisons chained like Python's (`a < b < c`)
    Chained { operands: Vec<(Expr, Span)> },
    /// a value in a string put together from pieces (`f"{value}"`, `format!("{}", value)`)
    InString { value: Expr, span: Span },
    /// a tuple's values given out to `names` names (`a, b = t`, see `parser::tuples`)
    Unpacked { value: Expr, names: usize, span: Span },
    /// Rust's `value?` (the `?` at `span`) in function `func`, which gives nothing back if
    /// `value` is nothing: so it must be a function that can
    Tried { func: String, span: Span },
    /// a `match` on `subject` (written at `span`): the enum values its cases take whole, and
    /// whether a case takes anything; between them they must take every value
    Covers { subject: Expr, span: Span, variants: Vec<Name>, all: bool },
    /// `[a, _, b]` as a pattern for `subject`: an array of that many values (or more, with `..`)
    ArrayPattern { subject: Expr, count: usize, rest: bool, span: Span },
    /// a value of enum `enum_name` as a pattern for `subject`
    VariantPattern { subject: Expr, enum_name: String, span: Span },
    /// the parts of an enum value's data a pattern names (in order: `0`, `1`; or by field), and
    /// whether it leaves the rest out (`..`)
    VariantParts { enum_name: String, variant: String, parts: Vec<(Name, Span)>, rest: bool, span: Span },
    /// `Point { x, y }` as a pattern for `subject`
    StructPattern { subject: Expr, strukt: String, span: Span },
    /// an enum's value (written at `span`) with the data given for it: each with its field's
    /// name (and where) if written, and where the value is
    Variant { enum_name: String, variant: String, args: Vec<(Option<(Name, Span)>, Expr, Span)>, span: Span },
}

/// What a function does with its variables, in the order it's written: the type checker finds
/// from these the values used after they've been moved (see `Checker::moves`).
#[derive(Debug, Clone)]
pub(crate) enum Flow {
    /// a function starts
    Function,
    /// a variable (IR name) is declared
    Declare(String),
    /// a variable is used (at `span`)
    Use { var: String, span: Span },
    /// `value` (written at `span`) goes into a place that holds it from now on: a variable, a
    /// parameter, a field, a returned value, ... A variable whose value has a destructor is moved
    /// (see `lower`); taking such a value out of a field or array is an error
    Move(Box<Moved>),
    /// a variable is given a new value
    Assign(String),
    /// an `if`'s branches: `If`, the first, `Else`, the other (maybe none), `EndIf`
    If,
    Else,
    EndIf,
    /// a loop's body
    Loop,
    EndLoop,
    /// `return` or `break` (what follows isn't run), or `continue` (`next_round`)
    Exit { next_round: bool },
}

#[derive(Debug, Clone)]
pub(crate) struct Moved {
    pub value: Expr,
    pub span: Span,
    pub into: Into,
}

/// Where a moved value goes (see `Flow::Move`).
#[derive(Debug, Clone)]
pub(crate) enum Into {
    /// a variable (IR name)
    Var(String),
    /// argument `index` of a call to `func`
    Arg(Name, usize),
    /// argument `index` of `receiver.method(...)`
    MethodArg { receiver: Expr, method: String, index: usize },
    /// `receiver` itself, in `receiver.method(...)`: taken if `method` is a function called as a
    /// method (its first argument), not by a method of its own
    Receiver { receiver: Expr, method: String },
    /// a field, an array's value, a returned value, a struct or array written out
    Other,
    /// a lambda written with Rust's `move`, which takes the shared values it uses (a list, a
    /// channel's `Sender`: see `Defs::moving`)
    Lambda,
}

/// The types of the program `nodes`' values. The fields `defs` says are made by assigning to them have theirs from here on
/// (an int if nothing says otherwise, as for variables).
pub(crate) fn types(nodes: &[IRNode], vars: &HashMap<Name, VarInfo>, defs: &mut Defs) -> Types {
    let autos = vars
        .iter()
        .filter_map(|(var, info)| match &info.declared {
            Declared::Auto(init, _) => Some((var.clone(), init.clone())),
            _ => None,
        })
        .collect();
    let mut types = Types::infer_with(nodes, autos, defs);
    *defs = types.defs().clone();
    types.share();
    types
}

/// Whether the program adds lists (`xs + ys`) or arrays: see `unreached::leave_unreached`.
pub(crate) fn adds_lists(types: &Types, checks: &Pieces<Check>) -> bool {
    checks.iter().any(|check| match check {
        Check::Operator { op: Token::Plus, left, right } => {
            [left, right].iter().any(|(side, _)| {
                let ty = types.by_value(side);
                super::lower::shared_name(&ty).is_some_and(|s| s.starts_with("List<")) || ty.array().is_some()
            })
        }
        _ => false,
    })
}

/// How many checks are few: one thread's.
const FEW: usize = 4000;

/// All that's looked at for errors in what a program's values are used for (see `errors`), to be done where it doesn't keep
/// the rest waiting: nothing else is found out.
pub(crate) struct Checks {
    pub types: Types,
    pub checks: Pieces<Check>,
    pub vars: HashMap<Name, VarInfo>,
    pub functions: HashMap<Name, (Vec<(Name, Type)>, Type)>,
    pub function_info: HashMap<Name, FuncInfo>,
    pub flows: Pieces<Flow>,
    pub source: std::sync::Arc<Vec<char>>,
}

impl Checks {
    /// Whether there aren't more than one thread does in no time.
    pub fn are_few(checks: &Pieces<Check>) -> bool {
        checks.len() < FEW
    }

    pub fn find_none(&self) -> bool {
        errors(&self.types, &self.checks, &self.vars, &self.functions, &self.function_info, &self.flows, &self.source).is_empty()
    }
}

/// Run `checks` on a program whose values are of `types`: one error for each that fails.
pub(crate) fn errors(
    types: &Types,
    checks: &Pieces<Check>,
    vars: &HashMap<Name, VarInfo>,
    functions: &HashMap<Name, (Vec<(Name, Type)>, Type)>,
    function_info: &HashMap<Name, FuncInfo>,
    flows: &Pieces<Flow>,
    source: &[char],
) -> Vec<Diagnostic> {
    let mut errors = Vec::new();
    let defs = types.defs();
    // struct literals in braces alone get their type from where they go
    let anonymous: HashMap<usize, (Vec<LitField>, Span)> = checks
        .iter()
        .filter_map(|c| match c {
            Check::StructLit { name: None, fields, span, .. } => Some((span.start, (fields.clone(), *span))),
            _ => None,
        })
        .collect();
    let literal_from: HashMap<usize, Name> = checks
        .iter()
        .filter_map(|c| match c {
            Check::StructLit { span, from, .. } => Some((span.start, Name::from(from))),
            _ => None,
        })
        .collect();
    let base = Checker {
        types,
        vars,
        functions,
        function_info,
        defs,
        source,
        anonymous: &anonymous,
        literal_from: &literal_from,
        resolved: RefCell::new(HashSet::default()),
        more: RefCell::new(Vec::new()),
    };
    // (a big program's on several threads: each function's moves are its own, each check is but for the
    // struct literals whose struct others say)
    let threads = if anonymous.is_empty() { crate::fast::threads(checks.len(), FEW) } else { 1 };
    let mut found: Vec<(Vec<Diagnostic>, Vec<Diagnostic>)> = Vec::new();
    let mut moves: Vec<Diagnostic> = Vec::new();
    if threads > 1 {
        let base_of = base.program();
        let own: Vec<std::sync::Mutex<Option<Types>>> = (0..threads).map(|_| std::sync::Mutex::new(Some(types.another()))).collect();
        let parts: Vec<&[Check]> = checks.pieces().flat_map(|piece| piece.chunks(checks.len().div_ceil(threads * 4))).collect();
        let mut runs: Vec<&[Flow]> = Vec::new();
        let each = flows.len().div_ceil(threads * 4).max(1);
        for mut rest in flows.pieces() {
            while !rest.is_empty() {
                let end = rest.iter().skip(each).position(|f| matches!(f, Flow::Function)).map_or(rest.len(), |at| at + each);
                let (run, more) = rest.split_at(end);
                runs.push(run);
                rest = more;
            }
        }
        let next = crate::fast::next();
        let made = crate::fast::abreast(threads, |i| {
            let types = own[i].lock().unwrap().take().expect("one each");
            let checker = base_of.on(&types);
            let mut made = Vec::new();
            loop {
                let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let found = match (parts.get(at), runs.get(at.wrapping_sub(parts.len()))) {
                    (Some(part), _) => part.iter().filter_map(|c| checker.check(c)).collect(),
                    (_, Some(run)) => checker.moves(run.iter()),
                    _ => return made,
                };
                made.push((at, found, checker.more.take()));
            }
        });
        let mut made: Vec<_> = made.into_iter().flatten().collect();
        made.sort_by_key(|(at, ..)| *at);
        for (at, errors, more) in made {
            if at < parts.len() {
                found.push((errors, more));
            } else {
                moves.extend(errors);
                found.push((Vec::new(), more));
            }
        }
    }
    let checker = base;
    if threads > 1 {
        for (first, more) in found {
            errors.extend(first);
            checker.more.borrow_mut().extend(more);
        }
        errors.append(&mut moves);
    } else {
        errors.extend(checks.iter().filter_map(|c| checker.check(c)));
        errors.extend(checker.moves(flows.iter()));
    }
    errors.extend(checker.implementations());
    errors.extend(checker.more.take());
    let resolved = checker.resolved.borrow();
    let mut unresolved: Vec<&(Vec<LitField>, Span)> = checker.anonymous.iter().filter(|(at, _)| !resolved.contains(*at)).map(|(_, l)| l).collect();
    unresolved.sort_by_key(|(_, span)| span.start);
    for (_, span) in unresolved {
        errors.push(
            Diagnostic::error("can't tell which struct this is")
                .label(*span, "a struct of a type given by where it goes")
                .help("write the struct's name before the braces (`Point { x: 1, y: 2 }`), or give the variable a type (`let p: Point = { ... }`)"),
        );
    }
    errors
}

/// A field of a struct literal, as `Check::StructLit` keeps it.
type LitField = (Option<(Name, Span)>, Expr, Span);

struct Checker<'a> {
    types: &'a Types,
    vars: &'a HashMap<Name, VarInfo>,
    functions: &'a HashMap<Name, (Vec<(Name, Type)>, Type)>,
    function_info: &'a HashMap<Name, FuncInfo>,
    defs: &'a Defs,
    source: &'a [char],
    /// struct literals in braces alone, by where they start
    anonymous: &'a HashMap<usize, (Vec<LitField>, Span)>,
    /// the function each struct literal is in, by where it starts
    literal_from: &'a HashMap<usize, Name>,
    /// those whose struct is known from where they go
    resolved: RefCell<HashSet<usize>>,
    /// errors found besides the one each check returns
    more: RefCell<Vec<Diagnostic>>,
}

/// What something must hold, where that's decided, and a label saying so.
struct Expected {
    ty: Ty,
    span: Span,
    label: Name,
}

/// What a checker is given, for those of other threads.
#[derive(Clone, Copy)]
struct Program<'a> {
    vars: &'a HashMap<Name, VarInfo>,
    functions: &'a HashMap<Name, (Vec<(Name, Type)>, Type)>,
    function_info: &'a HashMap<Name, FuncInfo>,
    defs: &'a Defs,
    source: &'a [char],
    anonymous: &'a HashMap<usize, (Vec<LitField>, Span)>,
    literal_from: &'a HashMap<usize, Name>,
}

impl Program<'_> {
    /// A checker of the program with `types` of its own.
    fn on<'t>(&'t self, types: &'t Types) -> Checker<'t> {
        let Program { vars, functions, function_info, defs, source, anonymous, literal_from } = *self;
        Checker { types, vars, functions, function_info, defs, source, anonymous, literal_from, resolved: RefCell::new(HashSet::default()), more: RefCell::new(Vec::new()) }
    }
}

impl<'a> Checker<'a> {
    fn program(&self) -> Program<'a> {
        let Checker { vars, functions, function_info, defs, source, anonymous, literal_from, .. } = *self;
        Program { vars, functions, function_info, defs, source, anonymous, literal_from }
    }
}

impl Checker<'_> {
    fn check(&self, check: &Check) -> Option<Diagnostic> {
        match check {
            // a map written out (`{"a": 1}`): of the type of the variable it's given to
            Check::IntoVar { var, value, span } if matches!(value, Expr::Call { name, .. } if name == super::maps::LITERAL) => {
                let expected = self.var_type(var);
                // (or of what's put in it first: see `Types::new_map`)
                if expected.as_ref().is_some_and(|e| self.types.map_types(&e.ty).is_some()) || self.types.map_types(&self.types.var(var)).is_some() {
                    return None;
                }
                let error = Diagnostic::error("a map written out needs its type").label(*span, "a map of what?");
                Some(match expected {
                    Some(expected) => error.secondary(expected.span, expected.label),
                    None => error.help("write the type of the variable it's given to: `let ages: dict[str, int] = {\"ann\": 31}`"),
                })
            }
            // a set written out (`{1, 2}`, `set()`, `set(xs)`): given to a set of the type of its
            // values (the type the variable is given, or what's added to it first)
            Check::IntoVar { var, value, span } if matches!(value, Expr::Call { name, .. } if super::maps::set_literal(name).is_some() || super::maps::set_from(name).is_some()) => {
                let expected = self.var_type(var);
                let wanted = expected.as_ref().map(|e| e.ty.clone()).unwrap_or_else(|| self.types.var(var));
                if wanted == Ty::Unknown || self.types.set_element(&wanted).is_some() {
                    return None;
                }
                let error = Diagnostic::error("mismatched types").label(*span, format!("expected `{}`, found a set", wanted.name()));
                Some(match expected {
                    Some(expected) => error.secondary(expected.span, expected.label),
                    None => error,
                })
            }
            // a generic struct's value made without its types (`BinaryHeap::new()`): given to one of that struct
            Check::IntoVar { var, value: Expr::Call { name, .. }, span } if super::structs::new_generic(name).is_some() => {
                let (template, _) = super::structs::new_generic(name).expect("checked");
                let expected = self.var_type(var);
                let wanted = expected.as_ref().map(|e| e.ty.clone()).unwrap_or_else(|| self.types.var(var));
                if matches!(wanted.record(), Some(super::types::Ty::Struct(s)) if s.strip_prefix(template).is_some_and(|rest| rest.starts_with('<'))) {
                    return None;
                }
                if wanted == Ty::Unknown {
                    return Some(
                        Diagnostic::error(format!("can't tell what this `{template}` holds"))
                            .label(*span, "of what?")
                            .help(format!("write its type where it's declared, such as `let x: {template}<int> = {template}::new();`, or put something in it")),
                    );
                }
                let error = Diagnostic::error("mismatched types").label(*span, format!("expected `{}`, found a `{template}`", wanted.name()));
                Some(match expected {
                    Some(expected) => error.secondary(expected.span, expected.label),
                    None => error,
                })
            }
            Check::IntoVar { var, value, span } => {
                let expected = self.var_type(var)?;
                self.mismatch(&expected.ty, value, *span).map(|e| e.secondary(expected.span, expected.label))
            }
            Check::IntoPlace { place: Expr::Field { base, field }, value, span } => self.into_field(base, field, value, *span),
            // (a matrix's or a vector's values, written through numpy's brackets: a number, or as
            // many values as it takes, see `matrices`)
            Check::IntoPlace { place: Expr::Method { receiver, method, .. }, .. }
                if (method == super::matrices::INDEX || method == "slice") && super::matrices::kind(&self.types.of(receiver)).is_some() =>
            {
                None
            }
            Check::IntoPlace { place: Expr::Unary { op: Token::Star, expr }, .. }
                if matches!(&**expr, Expr::Binary { left, op: Token::Plus, .. } if super::matrices::kind(&self.types.of(left)).is_some()) =>
            {
                None
            }
            Check::IntoPlace { place: Expr::Method { method, .. }, span, .. } if method == super::matrices::INDEX || method == "slice" => Some(
                Diagnostic::error("can't assign to a part of this")
                    .label(*span, "assigned here")
                    .help("only a matrix's or a vector's part can be assigned (`v[1:3] = 0`); change a list's values one by one"),
            ),
            // `*pp = { ... }` through a pointer without a written type: what it's known to point to
            Check::IntoPlace { place, value, span }
                if matches!(&**value, Expr::StructLit { name: None, .. })
                    && !matches!(place, Expr::Unary { op: Token::Star, expr } if self.written_pointer(expr).is_some()) =>
            {
                let Expr::StructLit { at, .. } = &**value else { return None };
                self.anonymous(&self.types.of(place), *at as usize, *span)
            }
            // `s[i] = c`: a string never changes
            Check::IntoPlace { place: Expr::Unary { op: Token::Star, expr }, span, .. }
                if matches!(&**expr, Expr::Binary { left, op: Token::Plus, .. } if self.types.of(left) == Ty::Str) =>
            {
                Some(
                    Diagnostic::error("a string's characters can't be changed")
                        .label(*span, "goes into a string")
                        .note("a string never changes: its methods and operators make new ones")
                        .help("make a new string, such as `s[:i] + c + s[i + 1:]` or `s.replace(old, new)`; for bytes that change, use an array of `u8`"),
                )
            }
            // `m[k] = v`: a value of the map's values' type
            Check::IntoPlace { place: Expr::Unary { op: Token::Star, expr }, value, span }
                if matches!(&**expr, Expr::Binary { left, op: Token::Plus, right } if matches!(**right, Expr::Bounds { .. }) && self.types.map_types(&self.types.of(left)).is_some()) =>
            {
                let Expr::Binary { left, .. } = &**expr else { return None };
                let (_, values) = self.types.map_types(&self.types.of(left))?;
                self.mismatch(&values, value, *span)
            }
            Check::IntoPlace { place, value, span } => {
                let Expr::Unary { op: Token::Star, expr: pointer } = place else { return None };
                let expected = self.written_pointer(pointer)?;
                if !matches!(expected.ty, Ty::Ptr(_)) {
                    return None;
                }
                self.mismatch(&expected.ty.pointee(), value, *span).map(|e| e.secondary(expected.span, expected.label))
            }
            Check::Arg { value, span, func, .. } if func == "len" && !self.functions.contains_key(func.as_str()) => {
                let ty = self.types.of(value);
                (ty.array().is_none() && ty != Ty::Unknown && ty != Ty::Str && self.types.list_element(&ty).is_none() && self.types.map_types(&ty).is_none() && self.types.set_element(&ty).is_none() && self.types.queue_element(&ty).is_none() && self.types.channel_element(&ty).is_none() && super::matrices::kind(&ty).is_none()).then(|| {
                    let error = Diagnostic::error("`len` gives the length of an array or a string").label(*span, format!("this is `{}`", ty.name()));
                    if ty.is_text() { error.help("for the length of C's text, write `strlen(p)`; `str(p)` makes a string of it") } else { error }
                })
            }
            // a function given to a C function: one C can call as it is
            // (Rust's `drop(f)` lets go of it: see `lower`)
            Check::Arg { value, span, func, .. } if !self.functions.contains_key(func.as_str()) && func != "drop" && func != super::maps::KEPT && matches!(self.types.of(value), Ty::Fn(..)) => {
                let mut written = value;
                while let Expr::At { expr, .. } = written {
                    written = expr;
                }
                let error = |label: &str| {
                    Diagnostic::error(format!("this function can't be given to `{func}`"))
                        .label(*span, label.to_string())
                        .note(format!("`{func}` isn't a Surf function: it calls what it's given as C does, with nothing but its arguments"))
                        .help("give it a function written in the program, by name, or a lambda that uses no variable from around it")
                };
                match written {
                    Expr::Call { name, .. } if name == structs::FUNCTION => None,
                    Expr::Call { name, args } if name == structs::CLOSURE => (args.len() > 1).then(|| error("this lambda uses variables of the function around it")),
                    _ => Some(error("a function kept in a value may carry variables with it")),
                }
            }
            // `abs(z)`: the struct's own method for it (see `operators::function_method`)
            Check::Arg { value, func, .. } if matches!(self.types.of(value), Ty::Struct(s) if super::operators::function_method(self.defs, &s, func).is_some()) => None,
            // (what a map keeps of a key, of any type: see `maps::KEPT`)
            Check::Arg { func, .. } if func == super::maps::KEPT => None,
            Check::Arg { value, span, func, .. }
                if !self.functions.contains_key(func.as_str()) && self.types.of(value).is_record() && self.types.of(value).array().is_none() =>
            {
                let ty = self.types.of(value);
                let error = Diagnostic::error(format!("a `{}` can't be passed to `{func}`", ty.name())).label(*span, format!("this is `{}`", ty.name()));
                Some(match self.types.newtype_base(&ty) {
                    Some(base) => error.help(format!("for its value, write `{}({})`", base.name(), self.text(*span))),
                    None => error.note(format!("`{func}` isn't a Surf function; give it the fields it needs")),
                })
            }
            Check::Arg { func, index, value, span } => {
                let param = self.function_info.get(func.as_str())?.params.get(*index)?;
                let expected = self.var_type(param)?;
                self.mismatch(&expected.ty, value, *span).map(|e| e.secondary(expected.span, expected.label))
            }
            Check::Called { callee, callee_span, args, span, piped } => match self.types.of(callee) {
                Ty::Unknown => None,
                Ty::Fn(params, _) => (params.len() != *args).then(|| {
                    let takes = |n: usize| format!("{n} argument{}", if n == 1 { "" } else { "s" });
                    Diagnostic::error(format!("this function takes {}, but {} given", takes(params.len()), if *args == 1 { "1 was".to_string() } else { format!("{args} were") }))
                        .label(*span, format!("{} here", takes(*args)))
                        .secondary(*callee_span, format!("this is `{}`", self.types.of(callee).name()))
                }),
                // `x |> y`, where `y` holds no function
                other if piped.is_some() => Some(
                    Diagnostic::error("the piped value isn't used")
                        .label(*callee_span, format!("this is `{}`, not a function: nothing here takes it", other.name()))
                        .secondary(piped.unwrap_or(*span), "the value piped")
                        .help("pipe into a function (`x |> f` or `x |> f(...)`), or write `_` where the value goes (`x |> _ + 1`)"),
                ),
                other => Some(
                    Diagnostic::error(format!("{} can't be called", a(&other)))
                        .label(*callee_span, format!("this is `{}`, not a function", other.name()))
                        .help("only a function, or a value that holds one (`fn(int) -> int`), is called with `(...)`"),
                ),
            },
            Check::ValueArg { callee, index, value, span } => match self.types.of(callee) {
                Ty::Fn(params, _) => self.mismatch(params.get(*index)?, value, *span),
                _ => None,
            },
            // (a lambda's value, where what it gives was said by where the lambda goes)
            Check::Return { func, value, span } if func.starts_with("__sf_lambda") && self.function_info.get(func.as_str()).is_some_and(|f| f.returns_span.is_none()) => {
                let expected = self.types.returns(func);
                let error = self.mismatch(&expected, value, *span)?;
                Some(error.note(format!("a `{}` is wanted of this lambda, where it's used", expected.name())))
            }
            Check::Return { func, value, span } => {
                let (_, returns) = self.functions.get(func.as_str())?;
                let at = self.function_info.get(func.as_str())?.returns_span?;
                let expected = Ty::from_declared(returns);
                let error = self.mismatch(&expected, value, *span)?;
                let error = error.secondary(at, format!("`{}` is declared to return `{}`", structs::display_name(func), returns.name()));
                let found = self.types.of(value);
                Some(if found.is_ptr() && !expected.is_ptr() {
                    error.help(format!("if `{func}` returns a pointer, declare it: `-> {}`", found.resolved().name()))
                } else {
                    error
                })
            }
            Check::Deref { pointer, span, index } => self.deref(pointer, *span, *index),
            Check::Operator { op, left, right } => self.operator(op, left, right),
            Check::Lanes { func, args } => super::vectors::check_lanes(func, args, &|e| self.types.of(e)),
            Check::Cast { value, ty, span } => self.cast(value, ty, *span),
            // (a tuple's index is a number written in the code, one of its values: `t[0]`, `t[-1]`)
            Check::Index { index, span, base } if super::tuples::size_of(&self.types.of(base)).is_some() => {
                let n = super::tuples::size_of(&self.types.of(base)).unwrap_or(0);
                super::maps::tuple_index(index, n).is_none().then(|| {
                    Diagnostic::error(format!("a tuple of {n} values is indexed by a number from 0 to {}, written in the code", n - 1))
                        .label(*span, "not one")
                        .help("each value may be of its own type, so which one must be known: `t[0]`, `t[1]`, `t[-1]`")
                })
            }
            // (a set's values have no numbers)
            Check::Index { span, base, .. } if self.types.set_element(&self.types.of(base)).is_some() => Some(
                Diagnostic::error("a set's values aren't numbered")
                    .label(*span, "an index")
                    .help("go through them (`for x in s`), or number them in order: `sorted(s)[i]`"),
            ),
            // (a map's index is a key: of the type of its keys)
            Check::Index { index, span, base } => match self.types.map_types(&self.types.of(base)) {
                Some((key, _)) => self.mismatch(&key, index, *span),
                None => self.index(index, *span).or_else(|| self.bound(base, index, *span)),
            },
            Check::ArrayLit { elems, elem, span } => self.array_literal(elems, elem.as_ref(), *span),
            Check::Iterate { value, span } => self.iterate(value, *span),
            Check::Field { base, field, span, base_span } => self.field(base, field, *span, *base_span),
            Check::Method { receiver, method, args, span, call, receiver_span } => self.method(receiver, method, args, *span, *call, *receiver_span),
            Check::StructLit { name: Some(name), fields, call, span, .. } => self.literal(name, fields, *call, *span),
            Check::StructLit { name: None, .. } => None,
            Check::Member { base, name, span, from } => self.member(base, name, *span, from),
            Check::Repeat { value, span } => {
                let ty = self.types.of(value);
                self.types.has_destructor(&ty).then(|| {
                    Diagnostic::error(format!("an array can't be filled with copies of a `{}`", ty.name()))
                        .label(*span, "copied into each place")
                        .note(format!("`{}` has a destructor: each copy would clean up the same things", ty.name()))
                        .help("write each value: `[File(\"a\"), File(\"b\")]`")
                })
            }
            Check::Delete { value, span } => {
                let ty = self.types.of(value);
                (!ty.is_ptr() && ty != Ty::Unknown).then(|| {
                    Diagnostic::error("`delete` frees what `new` made, through a pointer")
                        .label(*span, format!("this is `{}`, not a pointer", ty.name()))
                        .help("keep the pointer `new` gives: `Point *p = new Point(1, 2); ... delete p;`")
                })
            }
            Check::Printed { value, span, hole } => self.printed(value, *span, hole.as_ref()),
            Check::Piped { value, span } => self.types.has_destructor(&self.types.of(value)).then(|| {
                Diagnostic::error("this piped value can go to one place only")
                    .label(*span, format!("a `{}`, which is cleaned up by whatever takes it", self.types.of(value).name()))
                    .help("write one `_`, or keep the value in a variable and pass pointers to it (`&value`)")
            }),
            Check::Truth { value, span, op } => self.truth(value, *span, op.as_ref()),
            Check::Variant { enum_name, variant, args, span } => self.variant(enum_name, variant, args, *span),
            Check::Covers { subject, span, variants, all } => self.covers(subject, *span, variants, *all),
            Check::ArrayPattern { subject, count: wanted, rest, span } => {
                let ty = self.types.of(subject);
                match ty.array() {
                    Some((_, len)) if len == *wanted || (*rest && len > *wanted) => None,
                    Some((_, len)) => Some(
                        Diagnostic::error(format!("this pattern has {} but the array has {len}", count(*wanted, "value")))
                            .label(*span, format!("{} here", count(*wanted, "value")))
                            .help("write a pattern for each value; `_` takes any"),
                    ),
                    None if ty == Ty::Unknown => None,
                    None => Some(Diagnostic::error(format!("a `{}` isn't an array", ty.name())).label(*span, "an array's pattern")),
                }
            }
            Check::VariantPattern { subject, enum_name, span } => {
                let ty = self.types.of(subject);
                (ty != Ty::Unknown && ty != self.types.enum_type(enum_name)).then(|| {
                    Diagnostic::error(format!("a `{}` is never a value of `{enum_name}`", ty.name()))
                        .label(*span, format!("a value of `{enum_name}`"))
                        .help(format!("the value matched here is `{}`", ty.name()))
                })
            }
            Check::VariantParts { enum_name, variant, parts, rest, span } => self.variant_parts(enum_name, variant, parts, *rest, *span),
            Check::StructPattern { subject, strukt, span } => {
                let ty = self.types.of(subject);
                // (a generic struct's, by its name alone: any copy of it)
                let is_one = |found: &str| found == strukt || found.strip_prefix(strukt.as_str()).is_some_and(|types| types.starts_with('<'));
                (ty != Ty::Unknown && !matches!(ty.record(), Some(Ty::Struct(found)) if is_one(&found))).then(|| {
                    Diagnostic::error(format!("a `{}` is never a `{strukt}`", ty.name())).label(*span, format!("a `{strukt}`'s pattern"))
                })
            }
            Check::Tried { func, span } => {
                let (_, returns) = self.functions.get(func.as_str())?;
                let ty = Ty::from_declared(returns);
                let shown = structs::display_name(func);
                (!ty.is_ptr() && self.types.optional_inner(&ty).is_none() && !matches!(returns, Type::Infer)).then(|| {
                    let error = Diagnostic::error(format!("`?` gives nothing back from `{shown}`, which {}", if *returns == Type::Void { "returns no value".to_string() } else { format!("returns {}", a(&ty)) }))
                        .label(*span, "leaves the function if this is nothing");
                    let error = match self.function_info.get(func.as_str()).and_then(|f| f.returns_span) {
                        Some(at) => error.secondary(at, format!("`{shown}` is declared to return `{}`", returns.name())),
                        None => error,
                    };
                    if *returns == Type::Void {
                        error.help("say what to do here instead: `?? default`, or `if let Some(x) = ... { }`")
                    } else {
                        error.help(format!("declare that it may give nothing (`-> {0}?`, or `-> Option<{0}>`), or say what to do here: `?? default`", returns.name()))
                    }
                })
            }
            // a loop's two names: a map's keys and values, or the two values of each tuple
            Check::EachUnpacked { items, span } => {
                let ty = self.types.of(items);
                if ty == Ty::Unknown || self.types.map_types(&ty).is_some() {
                    return None;
                }
                let element = self.types.list_element(&ty).or_else(|| self.types.set_element(&ty)).or_else(|| ty.array().map(|(e, _)| e));
                match element.as_ref().and_then(super::tuples::size_of) {
                    Some(2) => None,
                    _ if element == Some(Ty::Unknown) => None,
                    _ => Some(
                        Diagnostic::error("two loop variables need `enumerate(...)`, a map, or pairs")
                            .label(*span, format!("this is `{}`", ty.name()))
                            .help("`for i, x in enumerate(xs)` goes through each index and value; `for a, b in pairs`, each pair's two values"),
                    ),
                }
            }
            // a tuple's values given out to as many names (`a, b = t`)
            Check::Unpacked { value, names, span } => {
                let ty = self.types.of(value);
                match super::tuples::size_of(&ty) {
                    Some(n) if n == *names => None,
                    Some(n) => Some(
                        Diagnostic::error(format!("{names} names for a tuple of {n} values"))
                            .label(*span, format!("this is `{}`", super::tuples::shown(&ty.name())))
                            .help("give each value a name (`_` for one that isn't kept)"),
                    ),
                    None if ty == Ty::Unknown => None,
                    None => Some(
                        Diagnostic::error("only a tuple's values are given out to names")
                            .label(*span, format!("this is `{}`", ty.name()))
                            .help("for a tuple, write its values in parentheses: `(a, b)`"),
                    ),
                }
            }
            Check::InString { value, span } if matches!(self.types.of(value), Ty::Fn(..)) => Some(self.function_shown(&self.types.of(value), *span)),
            Check::InString { value, span } if self.types.list_element(&self.types.of(value)).is_some() => Some(
                Diagnostic::error("a list can't be shown in a string yet")
                    .label(*span, format!("this is `{}`", self.types.of(value).name()))
                    .help("`print` shows one whole; in a string, show its values one by one"),
            ),
            Check::InString { value, span } if self.types.map_types(&self.types.of(value)).is_some() => Some(
                Diagnostic::error("a map can't be shown in a string yet")
                    .label(*span, format!("this is `{}`", self.types.of(value).name()))
                    .help("`print` shows one whole; in a string, show its keys and values one by one"),
            ),
            Check::InString { value, span } => {
                let ty = self.types.of(value);
                let shown = matches!(&ty, Ty::Struct(s) if super::operators::display(self.defs, s).is_some());
                (ty.is_record() && self.types.newtype_base(&ty).is_none() && !shown).then(|| {
                    Diagnostic::error(format!("a `{}` can't be shown in a string yet", ty.name()))
                        .label(*span, if ty.array().is_some() { "an array" } else { "a struct" })
                        .help("`print` shows one whole; in a string, show its parts: `f\"{p.x}, {p.y}\"`")
                })
            }
            Check::Chained { operands } => operands
                .iter()
                .find(|(e, _)| self.types.of(e).is_record() && self.types.newtype_base(&self.types.of(e)).is_none())
                .map(|(_, span)| Diagnostic::error("structs can't be compared in a chain").label(*span, "a struct").help("compare two at a time: `a == b and b == c`"))
                .or_else(|| {
                    // with a `u32` or a 64-bit number the runtime compares, a pair at a time: a
                    // value in the middle would be worked out for each pair
                    let strings = operands.iter().any(|(e, _)| self.types.of(e) == Ty::Str);
                    let wider = strings || operands.iter().any(|(e, _)| self.types.of(e).beyond_int());
                    let middle = operands.get(1..operands.len().saturating_sub(1)).unwrap_or_default();
                    middle.iter().find(|(e, _)| wider && calls(e)).map(|(_, span)| {
                        Diagnostic::error(if strings { "a call in the middle of a chain of string comparisons" } else { "a call in the middle of a chain of `u32` or 64-bit comparisons" })
                            .label(*span, "would be called for each comparison")
                            .help("keep its value in a variable first, and compare that")
                    })
                }),
        }
    }

    /// The type of variable `var`, if it's written (or `auto`).
    /// Whether a value of type `found` (written at `span`) becomes a struct `s` by its
    /// `__coerce__` (see `operators::coerce`): `None` if it isn't a number or the struct makes
    /// none its own; else whether it fits what `__coerce__` takes: a float doesn't fit a whole
    /// number (a big integer's), which would lose its fraction.
    fn coerces(&self, s: &str, found: &Ty, span: Span) -> Option<Result<(), Diagnostic>> {
        if !found.is_number() {
            return None;
        }
        let function = super::operators::coerce(self.defs, s)?;
        let takes = self.function_info.get(&function).and_then(|f| f.params.first().cloned()).map(|p| self.types.var(&p));
        if takes.as_ref().is_some_and(|t| t.is_integer()) && found.is_float() {
            if s == "Decimal" {
                return Some(Err(Diagnostic::error("a float can't become a decimal by itself")
                    .label(span, format!("this is `{}`", found.name()))
                    .note("a float's binary fraction mixed in would lose the decimal's exactness")
                    .help("say which you mean: `float(d)` for a float, or `Decimal(x)` for the decimal of the digits `x` prints")));
            }
            if s == "Fraction" {
                return Some(Err(Diagnostic::error("a float can't become a fraction by itself")
                    .label(span, format!("this is `{}`", found.name()))
                    .note("a float's binary fraction mixed in would lose the fraction's exactness")
                    .help("say which you mean: `float(f)` for a float, or `Fraction(x)` for the fraction of the digits `x` prints")));
            }
            let shown = if s == "BigInt" { "a big integer".to_string() } else { format!("a `{s}`") };
            return Some(Err(Diagnostic::error(format!("a float can't become {shown}"))
                .label(span, format!("this is `{}`", found.name()))
                .note("it would lose what's after its point, and a float mixed in would lose the big number's exactness")
                .help("say which you mean: `float(n)` for a float, or `bigint(x as i64)` to drop the fraction")));
        }
        Some(Ok(()))
    }

    fn var_type(&self, var: &str) -> Option<Expected> {
        let info = self.vars.get(var)?;
        match &info.declared {
            // a variable without a type that holds a struct (or view) holds only that
            Declared::No => {
                let ty = self.types.var(var);
                ty.is_record().then(|| Expected { label: format!("`{}` holds a `{}`", info.source, ty.name()).into(), ty, span: info.span })
            }
            Declared::Type(ty, span) => {
                Some(Expected { ty: Ty::from_declared(ty), span: *span, label: format!("`{}` is declared as `{}` here", info.source, ty.name()).into() })
            }
            Declared::Auto(_, span) => {
                let ty = self.types.var(var);
                (ty != Ty::Unknown).then(|| Expected {
                    label: format!("`{}` gets its type, `{}`, from this value", info.source, ty.name()).into(),
                    ty,
                    span: *span,
                })
            }
        }
    }

    /// The written type of a pointer expression (`p`, `p + i`, `*pp`), if it comes from one.
    fn written_pointer(&self, e: &Expr) -> Option<Expected> {
        match e {
            Expr::Variable(v) => self.var_type(v),
            Expr::Binary { left, op: Token::Plus | Token::Minus, right } => {
                self.written_pointer(left).filter(|t| t.ty.is_ptr()).or_else(|| self.written_pointer(right).filter(|t| t.ty.is_ptr()))
            }
            Expr::Unary { op: Token::Star, expr } => {
                let outer = self.written_pointer(expr)?;
                matches!(outer.ty, Ty::Ptr(_)).then(|| Expected { ty: outer.ty.pointee(), ..outer })
            }
            _ => None,
        }
    }

    /// The error for `value` (at `span`) going where `expected` is needed, if it doesn't fit.
    fn mismatch(&self, expected: &Ty, value: &Expr, span: Span) -> Option<Diagnostic> {
        if let Expr::StructLit { name: None, at, .. } = value {
            return self.anonymous(expected, *at as usize, span);
        }
        // a tuple written out where one of as many values goes: each value where its own goes
        // (`(1, 2)` where a `(float, int)` does: see `maps::given`)
        if let Expr::Call { name, args } = value
            && name == super::tuples::LITERAL
            && let Ty::Struct(tuple) = expected
            && super::tuples::size(tuple) == Some(args.len())
            && let Some(def) = self.defs.strukt(tuple)
        {
            return def.fields.iter().zip(args).find_map(|(f, value)| self.mismatch(&Ty::from_declared(&f.ty), value, span));
        }
        // a set's or a queue's values where a list of them goes (C#'s `new HashSet<int>(other)`: a list of them, see `maps`)
        if let Some(element) = self.types.list_element(expected)
            && (self.types.set_element(&self.types.of(value)).is_some_and(|e| e == element) || self.types.queue_element(&self.types.of(value)).is_some_and(|e| e == element))
        {
            return None;
        }
        // a list's or an array's values where a set of them goes (Java's `s.addAll(xs)`,
        // Python's `s.update([1, 2])`: made a set, see `maps`)
        if let Some(element) = self.types.set_element(expected)
            && self.types.list_element(&self.types.of(value)).or_else(|| self.types.of(value).array().map(|(e, _)| e)).is_some_and(|e| e == element || e == Ty::Unknown)
        {
            return None;
        }
        // Rust's `a.modpow(&e, &m)`: a number passed by its reference is the number itself
        if matches!(expected, Ty::Struct(_) | Ty::Cell(_)) && self.types.by_value(value) == *expected || self.types.text_lent(value, expected) {
            return None;
        }
        // a float written in the code where a decimal is wanted: the decimal its digits write; a
        // narrower number struct where a wider one is (a big integer where a decimal is)
        if let Ty::Struct(s) = expected {
            if super::operators::float_as_decimal(self.defs, value, s).is_some() {
                return None;
            }
            if let Ty::Struct(from) = self.types.of(value)
                && super::operators::widen(self.defs, &from, s).is_some()
            {
                return None;
            }
        }
        // a number where a struct that makes numbers its own is wanted (`let n: bigint = 5`)
        if let Ty::Struct(s) = expected {
            match self.coerces(s, &self.types.of(value), span) {
                Some(Ok(())) => return None,
                Some(Err(error)) => return Some(error),
                None => {}
            }
        }
        // `[]` where no list is wanted: an array holds at least one value
        if matches!(value, Expr::ArrayLit { len: 0, .. }) && self.types.list_element(expected).is_none() {
            return Some(
                Diagnostic::error("can't tell what this empty list holds")
                    .label(span, "no values, and nothing says their type")
                    .help("say what it's a list of: `let xs: List<int> = [];` (an array has a fixed size, of at least one value: `[0; 10]`)"),
            );
        }
        // a list takes an array of its values' type: a list is made of them
        if let Some(element) = self.types.list_element(expected)
            && let Some((found, _)) = self.types.of(value).array()
            && (found == element || found == Ty::Unknown)
        {
            return None;
        }
        // (and one filled with a number, `vec![0; n]`, is of the numbers wanted, if they hold it)
        if let Some(element) = self.types.list_element(expected)
            && let Some(value) = super::structs::filled_with(value)
            && element.is_number()
            && is_constant(value)
            && fits(&element, &self.types.of(value), value)
        {
            return self.mismatch(&element, value, span);
        }
        // Java's `int x = queue.poll()`: what's there, which there must be
        if self.types.unboxed(value, expected).is_some() {
            return None;
        }
        // an optional takes nothing, itself, or what it holds (which is wrapped)
        if let Some(holds) = self.types.optional_inner(expected) {
            let found = self.types.of(value);
            if is_nothing(value) || found == *expected || found == Ty::Unknown {
                return None;
            }
            return self.mismatch(&holds, value, span).map(|e| e.note(format!("{} holds nothing, or {}", a(expected), a(&holds))));
        }
        // one of several values going into an enum (`cond ? "up" : "down"`, a `match`): each of them
        if let Ty::Enum(_) = expected {
            match value {
                Expr::Ternary { then, otherwise, .. } => return self.mismatch(expected, then, span).or_else(|| self.mismatch(expected, otherwise, span)),
                Expr::Bind { body, .. } => return self.mismatch(expected, body, span),
                _ => {}
            }
        }
        // `new Point(...)` going where a pointer to a `Point` is needed: it's made on the heap
        if let (Expr::StructLit { name: Some(name), heap: Heap::IfPointer, .. }, Ty::Ptr(pointee)) = (value, expected)
            && let Ty::Struct(class) = &**pointee
            && (name == class || self.defs.is_made_from(name, class))
        {
            return None;
        }
        // a class made from the one expected: a view of it (in a variable or parameter), or the
        // part of it the expected class has; a pointer to one is a pointer to the expected class
        let is_class_of = |found: &Ty, class: &str| match found {
            Ty::Struct(c) | Ty::View(c) => c != class && self.defs.is_made_from(c, class),
            _ => false,
        };
        match (expected, &self.types.of(value)) {
            (Ty::Struct(class), found) if is_class_of(found, class) => return None,
            (Ty::Ptr(e), Ty::Ptr(f)) if matches!(&**e, Ty::Struct(class) if is_class_of(f, class)) => return None,
            _ => {}
        }
        // `[1, 2, 3]` going into an array type: its size, and each value
        if let (Expr::ArrayLit { elems, len, elem: None, .. }, Ty::Array(want, want_len)) = (value, expected)
            && self.types.of(value) != *expected
        {
            if len != want_len {
                return Some(
                    Diagnostic::error("mismatched types")
                        .label(span, format!("expected {want_len} values, found {len}"))
                        .note(format!("`{}` holds exactly {want_len}", expected.name())),
                );
            }
            for e in elems {
                if let Some(error) = self.mismatch(want, e, span) {
                    return Some(error);
                }
            }
            return None;
        }
        let found = self.types.of(value);
        if let Ty::View(interface) = expected
            && let Some(error) = self.into_view(interface, &found, span)
        {
            return error;
        }
        let text = self.text(span);
        // a new type (Go's `type Meters float`) mixes only with itself, and numbers written in the code
        if let Some(base) = self.types.newtype_base(expected)
            && found != *expected
            && found != Ty::Unknown
        {
            if is_constant(value) && base.is_number() && fits(&base, &found, value) {
                return None;
            }
            let error = Diagnostic::error("mismatched types").label(span, format!("expected `{}`, found `{}`", expected.name(), found.name()));
            return Some(if fits(&base, &found, value) {
                error.note(format!("`{}` is a type of its own, made from `{}`", expected.name(), base.name())).help(format!("to make one, write `{}({text})`", expected.name()))
            } else {
                error
            });
        }
        if let Some(base) = self.types.newtype_base(&found)
            && found != *expected
            && *expected != Ty::Unknown
            && !matches!(expected, Ty::View(_))
        {
            let error = Diagnostic::error("mismatched types").label(span, format!("expected `{}`, found `{}`", expected.name(), found.name()));
            return Some(if fits(expected, &base, value) {
                error.note(format!("`{}` is a type of its own, made from `{}`", found.name(), base.name())).help(format!("for its value, write `{}({text})`", expected.name()))
            } else {
                error
            });
        }
        if (expected.is_byte() || expected.is_word())
            && let Some(n) = int_constant(value)
            && !byte_holds(expected, n)
        {
            let (a, range, kept) = match expected {
                Ty::U8 => ("a", "a `u8` holds 0 to 255", "lowest byte"),
                Ty::I8 => ("an", "an `i8` holds -128 to 127", "lowest byte"),
                Ty::U16 => ("a", "a `u16` holds 0 to 65535", "lowest 16 bits"),
                _ => ("an", "an `i16` holds -32768 to 32767", "lowest 16 bits"),
            };
            return Some(
                Diagnostic::error(format!("`{n}` doesn't fit in {a} `{}`", expected.name()))
                    .label(span, "out of range")
                    .note(range)
                    .help(format!("to keep only its {kept}, write `{} as {}`", parenthesized(&text), expected.name())),
            );
        }
        // a whole number written in the code that its place doesn't hold
        if matches!(expected, Ty::Int | Ty::U32 | Ty::U64 | Ty::U128)
            && let Some(n) = super::types::int_literal(value)
            && !expected.holds(n)
            && super::types::bits_literal(value).is_none()
        {
            let (a, range) = match expected {
                Ty::U32 => ("a", "a `u32` holds 0 to 4294967295"),
                Ty::U64 => ("a", "a `u64` holds 0 to 18446744073709551615"),
                Ty::U128 => ("a", "a `u128` holds 0 to 340282366920938463463374607431768211455"),
                _ => ("an", "an `int` holds -2147483648 to 2147483647"),
            };
            let error = Diagnostic::error(format!("`{n}` doesn't fit in {a} `{}`", expected.name())).label(span, "out of range").note(range);
            return Some(match expected {
                Ty::Int => error.help("a bigger whole number is an `i64` (or `long`)"),
                _ => error.help(format!("for the number its bits make, write `{} as {}`", parenthesized(&text), expected.name())),
            });
        }
        if fits(expected, &found, value) {
            return None;
        }
        // a string written in the code is a value of an enum of strings, if it's one of them
        if let (Ty::Enum(name), Expr::Literal(Literal::String(text))) = (expected, value) {
            return self.not_a_value_of(name, text, span);
        }
        // nothing where a value that's never nothing goes
        if is_nothing(value) && !expected.is_ptr() && *expected != Ty::Unknown && self.types.channel_element(expected).is_none() {
            return Some(
                Diagnostic::error("mismatched types")
                    .label(span, format!("expected `{}`, found nothing", expected.name()))
                    .note(format!("{} is never nothing", a(expected)))
                    .help(format!("for a value that may be nothing, make it an optional: `{0}?` (or `Option<{0}>`)", expected.name())),
            );
        }
        // a decimal and a fraction: neither is made the other by itself (as in Python)
        if let (Ty::Struct(want), Ty::Struct(got)) = (expected, &found)
            && matches!((want.as_str(), got.as_str()), ("Fraction", "Decimal") | ("Decimal", "Fraction"))
        {
            let made = if want == "Fraction" { "`Fraction(str(d))` for the decimal's fraction" } else { "`Decimal(str(f))` won't do: a fraction's text isn't a decimal's; work it out as a decimal, `Decimal(f.numerator) / Decimal(f.denominator)`" };
            return Some(Diagnostic::error("a decimal and a fraction don't mix")
                .label(span, format!("this is a `{got}`"))
                .note("each keeps numbers exactly its own way, and neither is made the other by itself")
                .help(format!("say which you mean: {made}")));
        }
        let error = Diagnostic::error("mismatched types").label(span, format!("expected `{}`, found `{}`", expected.name(), found.name()));
        // an optional where what it holds is needed: nothing has to be handled first
        if let Some(holds) = self.types.optional_inner(&found)
            && fits(expected, &holds, value)
        {
            return Some(
                error
                    .note(format!("{} may be nothing", a(&found)))
                    .help(format!("say what to do then: `{0} ?? default`, `if let Some(x) = {0} {{ ... }}`, or `{0}!` to stop the program if it is", parenthesized(&text))),
            );
        }
        // an enum's value isn't a number, nor a number one
        if let Ty::Enum(name) = &found
            && (expected.is_number() || *expected == Ty::Str)
        {
            let how = if *expected == Ty::Str { format!("`{text}.name` (or `str({text})`)") } else { format!("`{} as {}`", parenthesized(&text), expected.name()) };
            return Some(error.note(format!("`{name}` is an enum: its values are names, not numbers")).help(format!("for its {}, write {how}", if *expected == Ty::Str { "name" } else { "number" })));
        }
        if let Ty::Enum(name) = expected
            && found.is_integer()
        {
            return Some(error.note(format!("`{name}` is an enum: its values are names, not numbers")).help(format!("for the value with that number, write `{name}({text})`")));
        }
        Some(match (expected, &found, value) {
            // "a" where a character is needed
            (Ty::Char, Ty::Str, Expr::Literal(Literal::String(s))) if s.chars().count() == 1 => {
                error.help(format!("a character is written in single quotes: `'{s}'`"))
            }
            (Ty::Str, Ty::Char, Expr::Literal(Literal::Char(c))) => error.help(format!(
                "a string is written in double quotes: `\"{}\"`",
                char::from_u32(*c).map(String::from).unwrap_or_default()
            )),
            // C's text, a number, a character or a bool where a string is needed
            (Ty::Str, f, _) if f.is_text() => error.help(format!("to make a string of C's text, write `str({text})`")),
            (Ty::Str, f, _) if f.is_number() || matches!(f, Ty::Char | Ty::Bool) => error.help(format!("to make a string of it, write `str({text})`")),
            (Ty::Str, Ty::Int, Expr::Literal(Literal::Int(0))) => error.help("an empty string is `\"\"`"),
            // a string where a number is needed
            (e, Ty::Str, _) if e.is_integer() && *e != Ty::Char => error.help(format!("for the whole number it spells, write `int({text})`")),
            (e, Ty::Str, _) if e.is_float() => error.help(format!("for the number it spells, write `float({text})`")),
            (Ty::Char, Ty::Str, _) => error.help(format!("a string's first character is `{}[0]`", parenthesized(&text))),
            (Ty::Char, f, _) if f.is_integer() => {
                error.help(format!("to turn a number into a character, write `{} as char` (or `chr({text})`)", parenthesized(&text)))
            }
            (Ty::I8 | Ty::U8, Ty::Char, Expr::Literal(Literal::Char(c))) => {
                error.note(format!("a byte holds an ASCII character; this one is number {c}, which needs more than one byte"))
            }
            // `int half = n / 2`: `/` divides exactly
            (e, f, _) if e.is_integer() && f.is_float() && text.matches('/').count() == 1 && !text.contains("//") => error
                .note("`/` divides exactly, so this is a float")
                .help(format!("for an int, write `{}` (or `{}`)", text.replacen('/', "div", 1), text.replacen('/', "~/", 1))),
            (e, f, _) if e.is_integer() && f.is_float() => {
                // (the type to turn it into: the place's own, if it's wider than an int)
                let to = if e.beyond_int() { e.name() } else { "int".to_string() };
                error.help(format!("to drop the fraction, write `{to}({text})` (or `{} as {to}`)", parenthesized(&text)))
            }
            (Ty::I8 | Ty::U8, Ty::Char, _) => error.help(format!(
                "to keep the lowest byte of its number, write `{} as {}`",
                parenthesized(&text),
                expected.name()
            )),
            // `let x: int = &y`: the value itself was meant
            (_, Ty::Ptr(inner), Expr::Unary { op: Token::Ampersand, .. }) if fits(expected, inner, value) => {
                error.help("remove the `&` to use the value itself")
            }
            (_, Ty::Ptr(inner), _) if fits(expected, inner, value) && **inner != Ty::Unknown => {
                error.help(format!("to use the value it points to, write `*{}`", parenthesized(&text)))
            }
            (Ty::Ptr(inner), _, Expr::Variable(_) | Expr::Unary { op: Token::Star, .. }) if **inner == found => {
                error.help(format!("to point to it, write `&{text}`"))
            }
            (Ty::Ptr(_), Ty::Int, _) => error.help("a pointer is `0` (null) or an address, such as `&x` or what `malloc` returns"),
            _ => error,
        })
    }

    /// `*pointer` / `pointer[i]`: the pointer must be one.
    fn deref(&self, pointer: &Expr, span: Span, index: bool) -> Option<Diagnostic> {
        // (Rust's `|x| *x > 1`: a lambda's value, the value itself, see `Types::lent_value`)
        if !index && self.types.lent_value(pointer) {
            return None;
        }
        let ty = self.types.of(pointer);
        let what = if index { "index" } else { "dereference" };
        let error = match &ty {
            // (`s[i]` is a string's character number `i`)
            Ty::Str if index => return None,
            // (a struct with a `deref` method: what it gives the address of)
            Ty::Struct(s) if !index && self.defs.method(s, "deref").is_some() => return None,
            // (a tuple's value `t[k]`: see `maps::tuple_index`, whose `k` the types check)
            Ty::Struct(s) if index && super::tuples::size(s).is_some() => return None,
            // (a matrix's row, a vector's value: see `matrices`)
            Ty::Struct(_) if index && super::matrices::kind(&ty).is_some() => return None,
            // (a queue's value: see `maps::brackets`)
            Ty::Struct(_) if index && self.types.queue_element(&ty).is_some() => return None,
            Ty::Str => Diagnostic::error("can't dereference a string")
                .label(span, "a string, not a pointer")
                .help(format!("`{0}[0]` is its first character, and `{0}.bytes` its bytes as C reads them", self.text(span))),
            Ty::Int | Ty::Float | Ty::F32 | Ty::Char | Ty::I8 | Ty::U8 | Ty::Struct(_) | Ty::View(_) => {
                Diagnostic::error(format!("can't {what} a value of type `{}`", ty.name())).label(span, "not a pointer")
            }
            Ty::Ptr(inner) if **inner == Ty::Void => Diagnostic::error(format!("can't {what} a `*void`"))
                .label(span, "points to something of unknown type")
                .help("give the pointer the type of what it points to, such as `*int`"),
            _ => return None,
        };
        // point at the declaration that gave the type
        Some(match pointer {
            Expr::Variable(v) => match self.var_type(v) {
                Some(expected) => error.secondary(expected.span, expected.label),
                None => error,
            },
            Expr::Call { name, .. } => match self.function_info.get(name).and_then(|f| f.returns_span) {
                Some(at) => error.secondary(at, format!("`{name}` is declared to return `{}`", ty.name())),
                None => error,
            },
            _ => error,
        })
    }

    /// Pointers can be added to and subtracted from (`p + 1`, `q - p`), not multiplied, ...
    fn operator(&self, op: &Token, (left, left_span): &(Part<Expr>, Span), (right, right_span): &(Part<Expr>, Span)) -> Option<Diagnostic> {
        // (Rust's `&a + &b`: the numbers themselves, see `Types::by_value`)
        let (lt, rt) = (self.types.by_value(left), self.types.by_value(right));
        let named = |span: Span, ty: &Ty| (span, format!("`{}`", ty.name()));
        // a function: called, kept and passed on, and nothing else
        if let Some((span, ty)) = [(left_span, &lt), (right_span, &rt)].into_iter().find(|(_, ty)| matches!(ty, Ty::Fn(..))) {
            if !(matches!(op, Token::EqualEqual | Token::BangEqual) && (is_nothing(left) || is_nothing(right))) {
                return Some(
                    Diagnostic::error(format!("`{}` doesn't work on a function", op.symbol()))
                        .label(*span, format!("this is `{}`", ty.name()))
                        .help("a function is called (`f(x)`), kept in a variable or given to another function; for what it gives, call it"),
                );
            }
            return None;
        }
        // an optional compared with nothing (`opt == null`, `opt != None`)
        if matches!(op, Token::EqualEqual | Token::BangEqual) && (is_nothing(left) || is_nothing(right)) {
            let other = if is_nothing(left) { &rt } else { &lt };
            // (and Go's nil channel, which a `select` never takes)
            if self.types.optional_inner(other).is_some() || other.is_ptr() || *other == Ty::Unknown || self.types.channel_element(other).is_some() {
                return None;
            }
            let span = if is_nothing(left) { *right_span } else { *left_span };
            return Some(
                Diagnostic::error(format!("{} is never nothing", a(other)))
                    .label(span, format!("this is `{}`", other.name()))
                    .help(format!("only a pointer or an optional (`{}?`, `Option<{0}>`) can be nothing", other.name())),
            );
        }
        // arithmetic and the like on an optional: on what it holds, once nothing is handled
        for (ty, span) in [(&lt, left_span), (&rt, right_span)] {
            if self.types.optional_inner(ty).is_some() && !matches!(op, Token::EqualEqual | Token::BangEqual) {
                let text = self.text(*span);
                return Some(
                    Diagnostic::error(format!("`{}` doesn't work on {}", op.symbol(), a(ty)))
                        .label(*span, "this may be nothing")
                        .help(format!("say what to do then: `{0} ?? default`, `if let Some(x) = {0} {{ ... }}`, or `{0}!` to stop the program if it is", parenthesized(&text))),
                );
            }
        }
        // sets' operators (see `sets.sf`): `|`, `&`, `-`, `^` and comparisons, with a set of the
        // same values
        if self.types.set_element(&lt).is_some() || self.types.set_element(&rt).is_some() {
            if lt == Ty::Unknown || rt == Ty::Unknown {
                return None;
            }
            let span = Span::new(left_span.start.min(right_span.start), left_span.end.max(right_span.end));
            if !matches!(op, Token::Pipe | Token::Ampersand | Token::Minus | Token::Caret | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual) {
                return Some(
                    Diagnostic::error(format!("`{}` doesn't work on sets", op.symbol()))
                        .label(span, "sets have `|`, `&`, `-`, `^` and comparisons")
                        .help("for their sizes, write `len(s)`"),
                );
            }
            if lt != rt {
                return Some(Diagnostic::error("mismatched types").label(span, format!("`{}` and `{}`: sets of different values", lt.name(), rt.name())));
            }
            return None;
        }
        if matches!(lt, Ty::Vector(..)) || matches!(rt, Ty::Vector(..)) {
            return super::vectors::check_operator(op, (&lt, *left_span), (&rt, *right_span));
        }
        if lt.is_record() || rt.is_record() {
            return self.record_operator(op, (&lt, left, *left_span), (&rt, right, *right_span));
        }
        if matches!(lt, Ty::Enum(_)) || matches!(rt, Ty::Enum(_)) {
            return self.enum_operator(op, (&lt, left, *left_span), (&rt, right, *right_span));
        }
        // `@`, the matrix product: only a struct's (`__matmul__`), dealt with above
        if *op == Token::AtSign {
            let span = Span::new(left_span.start.min(right_span.start), left_span.end.max(right_span.end));
            return Some(
                Diagnostic::error(format!("`@` doesn't work on `{}`", if lt.is_record() { rt.name() } else { lt.name() }))
                    .label(span, "`@` multiplies matrices")
                    .help("to multiply numbers, write `*`; to give a struct `@`, write its method `__matmul__`"),
            );
        }
        if lt == Ty::Str || rt == Ty::Str {
            return self.string_operator(op, (&lt, *left_span), (&rt, *right_span));
        }
        // a signed number and a `u128` in arithmetic: no type holds every value of both
        let (ls, rs) = self.types.sides(left, right);
        let signed = |t: &Ty| matches!(t, Ty::I8 | Ty::I16 | Ty::Int | Ty::I64 | Ty::I128);
        let arithmetic = matches!(op, Token::Plus | Token::Minus | Token::Star | Token::Power | Token::IntDiv | Token::Percent | Token::Ampersand | Token::Pipe | Token::Caret);
        if arithmetic && ((ls == Ty::U128 && signed(&rs)) || (rs == Ty::U128 && signed(&ls))) {
            let (l, r) = (named(*left_span, &lt), named(*right_span, &rt));
            return Some(
                Diagnostic::error(format!("`{}` on a signed number and a `u128`", op.symbol()))
                    .label(l.0, l.1)
                    .label(r.0, r.1)
                    .note("no type holds every value of both: an `i128` stops below 2^127, and a `u128` has no negative numbers")
                    .help("say which it is: `x as u128` (for a number that isn't negative) or `y as i128` (for one that fits)"),
            );
        }
        match op {
            Token::Plus if lt.is_ptr() && rt.is_ptr() => {
                let (l, r) = (named(*left_span, &lt), named(*right_span, &rt));
                Some(
                    Diagnostic::error("can't add two pointers")
                        .label(l.0, l.1)
                        .label(r.0, r.1)
                        .help("subtracting one from the other (`q - p`) counts the elements between them"),
                )
            }
            Token::Plus | Token::Minus if (lt.is_ptr() && rt == Ty::Char) || (rt.is_ptr() && lt == Ty::Char) => {
                let span = if lt == Ty::Char { *left_span } else { *right_span };
                Some(
                    Diagnostic::error("can't move a pointer by a character")
                        .label(span, "this is `char`")
                        .help("to move it by the character's number, write `c as int`"),
                )
            }
            Token::Plus | Token::Minus if (lt.is_ptr() && rt.is_float()) || (rt.is_ptr() && lt.is_float()) => {
                let span = if lt.is_float() { *left_span } else { *right_span };
                let error = Diagnostic::error("a pointer moves by an int, not a float").label(span, "this is a float");
                Some(if is_division(if lt.is_float() { left } else { right }) {
                    error.help("`/` divides exactly; for an int index, divide with `div` (or `~/`): `a[n div 2]`")
                } else {
                    error.help("to drop the fraction, write `int(x)`")
                })
            }
            Token::Plus | Token::Minus if (lt == Ty::Char && rt.is_float()) || (rt == Ty::Char && lt.is_float()) => {
                let span = if lt == Ty::Char { *left_span } else { *right_span };
                Some(
                    Diagnostic::error("can't move a character by a float")
                        .label(span, "this is `char`")
                        .help("characters move by whole numbers (`c + 1`); for a character's number as a float, write `float(c as int)`"),
                )
            }
            Token::Plus if lt == Ty::Char && rt == Ty::Char => {
                let (l, r) = (named(*left_span, &lt), named(*right_span, &rt));
                Some(
                    Diagnostic::error("can't add two characters")
                        .label(l.0, l.1)
                        .label(r.0, r.1)
                        .help("subtracting one from the other (`c - 'a'`) gives the distance between them; `c as int` gives a character's number"),
                )
            }
            Token::Minus if rt == Ty::Char && lt.is_integer() => Some(
                Diagnostic::error("can't subtract a character from a number")
                    .label(*right_span, "this is `char`")
                    .help("a number can be subtracted from a character (`c - 1`); for the character's number, write `c as int`"),
            ),
            Token::Star | Token::Power | Token::Slash | Token::Percent | Token::IntDiv | Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret
                if lt == Ty::Char || rt == Ty::Char =>
            {
                let span = if lt == Ty::Char { *left_span } else { *right_span };
                Some(
                    Diagnostic::error(format!("`{}` doesn't work on characters", op.symbol()))
                        .label(span, "this is `char`")
                        .note("characters can be compared, moved by adding or subtracting a number (`c + 1`), and subtracted from each other (`c - 'a'`)")
                        .help("for a character's number, write `c as int`"),
                )
            }
            Token::Minus if rt.is_ptr() && lt.is_number() => Some(
                Diagnostic::error("can't subtract a pointer from a number")
                    .label(*right_span, format!("`{}`", rt.name()))
                    .help("a number can be subtracted from a pointer (`p - 1`), not the other way around"),
            ),
            Token::Minus if lt.is_ptr() && rt.is_ptr() && !fits(&lt, &rt, right) => {
                let (l, r) = (named(*left_span, &lt), named(*right_span, &rt));
                Some(Diagnostic::error("can't subtract pointers to different types").label(l.0, l.1).label(r.0, r.1))
            }
            Token::Star | Token::Slash | Token::Percent | Token::IntDiv | Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret
                if lt.is_ptr() || rt.is_ptr() =>
            {
                let (span, ty) = if lt.is_ptr() { (*left_span, &lt) } else { (*right_span, &rt) };
                Some(
                    Diagnostic::error(format!("`{}` doesn't work on pointers", op.symbol()))
                        .label(span, format!("this is `{}`", ty.name()))
                        .note("pointers can be compared, and moved by adding or subtracting a number"),
                )
            }
            // whole numbers only: `div`, and the operators on bits
            Token::IntDiv | Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret if lt.is_float() || rt.is_float() => {
                let (span, side) = if lt.is_float() { (*left_span, left) } else { (*right_span, right) };
                let error = Diagnostic::error(format!("`{}` works on ints, not floats", op.symbol())).label(span, "this is a float");
                Some(match op {
                    Token::IntDiv => error.help("for a float, divide with `/`; to drop the fraction first, write `int(x)`"),
                    _ if is_division(side) => error.help("`/` divides exactly, so this is a float; for an int, divide with `div` (or `~/`)"),
                    _ => error.help("to drop the fraction, write `int(x)`"),
                })
            }
            _ => None,
        }
    }

    /// A `match` on `subject` must take every value: each of an enum's, or anything (`_`).
    fn covers(&self, subject: &Expr, span: Span, variants: &[Name], all: bool) -> Option<Diagnostic> {
        if all {
            return None;
        }
        let ty = self.types.of(subject);
        let name = match &ty {
            Ty::Enum(name) | Ty::Struct(name) if self.defs.enum_def(name).is_some() => name,
            Ty::Unknown => return None,
            Ty::Bool if ["true", "false"].iter().all(|b| variants.iter().any(|v| v == b)) => return None,
            // (a pointer is something or nothing)
            Ty::Ptr(_) if [structs::SOME, structs::NONE].iter().all(|b| variants.iter().any(|v| v == b)) => return None,
            _ => {
                return Some(
                    Diagnostic::error("this `match` doesn't take every value")
                        .label(span, format!("{} can be something no case takes", a(&ty)))
                        .help("add a case for anything else: `_ => ...` (Rust), `case _:` (Python)"),
                );
            }
        };
        let missing: Vec<Name> = self.defs.enum_def(name)?.variants.iter().filter(|v| !variants.contains(&v.name)).map(|v| v.name.clone()).collect();
        (!missing.is_empty()).then(|| {
            Diagnostic::error(format!("this `match` leaves out {}", list(&missing)))
                .label(span, format!("{} can be {}", a(&ty), if missing.len() == 1 { "that" } else { "any of those" }))
                .help(format!("add a case for {}, or one for anything else: `_ => ...`", if missing.len() == 1 { "it" } else { "each" }))
        })
    }

    /// The parts of an enum value's data that a pattern names: all of them (or `..`), each one
    /// the variant has.
    fn variant_parts(&self, enum_name: &str, variant: &str, parts: &[(Name, Span)], rest: bool, span: Span) -> Option<Diagnostic> {
        let v = self.defs.enum_def(enum_name)?.variant(variant)?;
        for (name, at) in parts {
            if !v.fields.iter().any(|f| f.name == *name) {
                let error = Diagnostic::error(if v.fields.is_empty() {
                    format!("`{variant}` carries nothing")
                } else if v.named {
                    format!("`{variant}` has no field `{name}`")
                } else {
                    format!("`{variant}` carries {}", count(v.fields.len(), "value"))
                });
                return Some(error.label(*at, "nothing here to match").secondary(v.span, format!("`{variant}` is declared here")));
            }
        }
        (!rest && parts.len() < v.fields.len()).then(|| {
            let left: Vec<Name> = v.fields.iter().filter(|f| !parts.iter().any(|(p, _)| *p == f.name)).map(|f| if v.named { f.name.clone() } else { f.ty.name().into() }).collect();
            Diagnostic::error(format!("this pattern leaves out {} of `{variant}`", list(&left)))
                .label(span, "not all of its data")
                .help("name each part (`_` for one that doesn't matter), or end with `..` for the rest")
        })
    }

    /// An enum's value with its data: as many values as the variant carries (by name, if it
    /// names them), each of its field's type.
    fn variant(&self, enum_name: &str, variant: &str, args: &[(Option<(Name, Span)>, Expr, Span)], span: Span) -> Option<Diagnostic> {
        let def = self.defs.enum_def(enum_name)?;
        let v = def.variant(variant)?;
        let shown = |f: &structs::Field| if v.named { format!("{}: {}", f.name, f.ty.name()) } else { f.ty.name() };
        let written = if v.fields.is_empty() {
            format!("{enum_name}::{variant}")
        } else if v.named {
            format!("{enum_name}::{variant} {{ {} }}", v.fields.iter().map(shown).collect::<Vec<_>>().join(", "))
        } else {
            format!("{enum_name}::{variant}({})", v.fields.iter().map(shown).collect::<Vec<_>>().join(", "))
        };
        if args.len() != v.fields.len() {
            return Some(
                Diagnostic::error(format!("`{variant}` carries {} but {}", count(v.fields.len(), "value"), given(args.len())))
                    .label(span, format!("{} given", args.len()))
                    .secondary(v.span, format!("`{variant}` is declared here"))
                    .help(format!("write `{written}`")),
            );
        }
        for (i, (name, value, at)) in args.iter().enumerate() {
            let field = match name {
                Some((name, name_span)) => match v.fields.iter().find(|f| f.name == *name) {
                    Some(field) => field,
                    None => {
                        let names: Vec<Name> = v.fields.iter().map(|f| f.name.clone()).collect();
                        let error = Diagnostic::error(format!("`{variant}` has no field `{name}`")).label(*name_span, "unknown field");
                        return Some(match closest(name, &names) {
                            Some(similar) => error.help(format!("a field with a similar name exists: `{similar}`")),
                            None => error.help(format!("write `{written}`")),
                        });
                    }
                },
                None => &v.fields[i],
            };
            if let Some(error) = self.mismatch(&Ty::from_declared(&field.ty), value, *at) {
                self.more.borrow_mut().push(error.secondary(field.span, format!("`{variant}` carries a `{}` here", field.ty.name())));
            }
        }
        None
    }

    /// The error if `text` isn't written as one of the values of enum `name` (an enum of strings).
    fn not_a_value_of(&self, name: &str, text: &str, span: Span) -> Option<Diagnostic> {
        let def = self.defs.enum_def(name)?;
        if def.of_strings() && def.variant(text).is_some() {
            return None;
        }
        let error = Diagnostic::error(format!("\"{text}\" isn't a value of `{name}`")).label(span, "not one of its values");
        Some(if def.of_strings() && def.variants.iter().all(|v| v.text.as_deref() == Some(v.name.as_str())) {
            error.note(format!("a `{name}` is {}", def.variants.iter().map(|v| format!("\"{}\"", v.name)).collect::<Vec<_>>().join(" or ")))
        } else {
            let names: Vec<Name> = def.variants.iter().map(|v| v.name.clone()).collect();
            error.help(format!("name one of its values: {}", names.iter().map(|v| format!("`{name}::{v}`")).collect::<Vec<_>>().join(", ")))
        })
    }

    /// `left op right` where a side is an enum's value: two values of one enum are compared
    /// (`==`, `<`: by their numbers); an enum's value isn't a number, so there's no arithmetic
    /// on it.
    fn enum_operator(&self, op: &Token, (lt, left, left_span): (&Ty, &Expr, Span), (rt, right, right_span): (&Ty, &Expr, Span)) -> Option<Diagnostic> {
        let comparison = matches!(op, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual);
        let (name, span, other, other_value, other_span) = match (lt, rt) {
            (Ty::Enum(name), _) => (name, left_span, rt, right, right_span),
            (_, Ty::Enum(name)) => (name, right_span, lt, left, left_span),
            _ => return None,
        };
        if comparison {
            return match (other, other_value) {
                (Ty::Enum(o), _) if o == name => None,
                (Ty::Unknown, _) => None,
                // one of an enum of strings' strings
                (Ty::Str, Expr::Literal(Literal::String(text))) if matches!(op, Token::EqualEqual | Token::BangEqual) => self.not_a_value_of(name, text, other_span),
                _ => Some(
                    Diagnostic::error(format!("can't compare a `{name}` with a `{}`", other.name()))
                        .label(other_span, format!("this is `{}`", other.name()))
                        .secondary(span, format!("this is `{name}`"))
                        .help(if other.is_number() { format!("compare with one of its values (`{name}::...`), or compare numbers: `{} as int`", self.text(span)) } else { format!("compare with one of `{name}`'s values") }),
                ),
            };
        }
        if matches!(op, Token::AndAnd | Token::OrOr) {
            return None; // (reported as a condition)
        }
        Some(
            Diagnostic::error(format!("`{}` doesn't work on an enum's value", op.symbol()))
                .label(span, format!("this is `{name}`"))
                .note(format!("`{name}`'s values are names, not numbers: they can be compared and matched"))
                .help(format!("for its number, write `{} as int`; `{name}(n)` gives the value with number `n`", parenthesized(&self.text(span)))),
        )
    }

    /// `left op right` where a side is a string: strings are joined (`+`, with a string or a
    /// character), repeated (`*`, by a whole number) and compared (with a string or a character).
    fn string_operator(&self, op: &Token, (lt, left_span): (&Ty, Span), (rt, right_span): (&Ty, Span)) -> Option<Diagnostic> {
        // the side that isn't the string (the right one if both are)
        let (other, span) = if *lt == Ty::Str { (rt, right_span) } else { (lt, left_span) };
        let text = |t: &Ty| matches!(t, Ty::Str | Ty::Char | Ty::Unknown);
        let comparison = matches!(op, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual);
        let as_string = format!("to make a string of it, write `str({})`", self.text(span));
        match op {
            Token::AndAnd | Token::OrOr => None,
            Token::Plus if text(other) => None,
            Token::Star if other.is_integer() || *other == Ty::Unknown => None,
            _ if comparison && text(other) => None,
            Token::Plus => Some(
                Diagnostic::error(format!("can't add {} and a string", a(other)))
                    .label(span, format!("this is `{}`", other.name()))
                    .note("`+` joins a string with a string or a character")
                    .help(if other.is_text() { format!("to make a string of C's text, write `str({})`", self.text(span)) } else { as_string }),
            ),
            Token::Star => Some(
                Diagnostic::error("a string is repeated a whole number of times")
                    .label(span, format!("this is `{}`", other.name()))
                    .help("for example `\"-\" * 20`"),
            ),
            _ if comparison => Some(
                Diagnostic::error(format!("can't compare a string with {}", a(other)))
                    .label(span, format!("this is `{}`", other.name()))
                    .help(if other.is_number() {
                        format!("to compare numbers, turn the string into one (`int(s)`); to compare text, write `str({})`", self.text(span))
                    } else {
                        as_string
                    }),
            ),
            _ => {
                let span = if *lt == Ty::Str { left_span } else { right_span };
                Some(
                    Diagnostic::error(format!("`{}` doesn't work on strings", op.symbol()))
                        .label(span, "this is `string`")
                        .note("strings can be joined (`a + b`), repeated (`s * 3`) and compared")
                        .help("for the number a string spells, write `int(s)` or `float(s)`"),
                )
            }
        }
    }

    /// `a[index]`: an int (or a byte or character), not a float or a pointer.
    fn index(&self, index: &Expr, span: Span) -> Option<Diagnostic> {
        let ty = self.types.of(index);
        if ty.is_integer() || ty == Ty::Char {
            return None;
        }
        let error = Diagnostic::error("an index must be an int").label(span, format!("this is `{}`", ty.name()));
        let text = self.text(span);
        Some(if ty.is_float() && text.matches('/').count() == 1 {
            error
                .note("`/` divides exactly, so this is a float")
                .help(format!("for an int, write `{}` (or `{}`)", text.replacen('/', "div", 1), text.replacen('/', "~/", 1)))
        } else if ty.is_float() {
            error.help(format!("to drop the fraction, write `int({text})`"))
        } else {
            error
        })
    }

    /// `value as ty`: numbers become other numbers, pointers other pointers (or ints).
    fn cast(&self, value: &Expr, ty: &Type, span: Span) -> Option<Diagnostic> {
        let (found, to) = (self.types.of(value), Ty::from_declared(ty));
        // a vector into another with as many lanes, each converted as a number is
        match (&found, &to) {
            (Ty::Vector(_, n), Ty::Vector(_, m)) if n == m => return None,
            (Ty::Vector(..) | Ty::Unknown, Ty::Vector(..)) | (Ty::Vector(..), _) => {
                return Some(Diagnostic::error(format!("a `{}` can't become a `{}`", found.name(), to.name()))
                    .label(span, format!("this is `{}`", found.name()))
                    .help("a vector turns into another with as many lanes, each lane converted (`v as f32x4`); its bits into another's with `.to_bits()` and `from_bits`"));
            }
            _ => {}
        }
        // a struct that says what number it is as one (`float(n)` for a big integer: its `__float__`)
        if let Ty::Struct(s) = &found
            && to.is_number()
            && self.defs.method(s, if to.is_float() { "__float__" } else { "__int__" }).is_some()
        {
            return None;
        }
        // a struct as itself; a number (or bool) as a struct that makes numbers its own (`1 as complex`)
        if let Ty::Struct(s) = &to {
            if found == to || found == Ty::Unknown {
                return None;
            }
            if (found.is_number() || found == Ty::Bool) && super::operators::coerce(self.defs, s).is_some() {
                return None;
            }
            // a string, a float or a narrower struct, by the struct's function for it (`Decimal(s)`)
            if super::operators::maker(self.defs, s, &found).is_some() {
                return None;
            }
        }
        let number = |t: &Ty| t.is_integer() || *t == Ty::Char;
        let error = |message: String| Diagnostic::error(message).label(span, format!("this is `{}`", found.name()));
        // a new type and what it's made from turn into each other (numbers into any numbers)
        let convertible = |base: &Ty, other: &Ty| base == other || (base.is_number() && other.is_number());
        match (self.types.newtype_base(&found), self.types.newtype_base(&to)) {
            (Some(base), None) if convertible(&base, &to) => return None,
            (None, Some(base)) if convertible(&base, &found) || found == Ty::Unknown => return None,
            (Some(_), Some(_)) if found == to => return None,
            _ => {}
        }
        // an enum's value: its number (`c as int`), its name (`str(c)`); a number becomes the
        // value that has it (`Color(2)`, checked as the program runs)
        if let Ty::Enum(name) = &found {
            return match &to {
                t if t.is_integer() || *t == Ty::Str || *t == Ty::Unknown || t == &found => None,
                _ => Some(error(format!("can't turn a `{name}` into a `{}`", to.name())).help(format!("an enum's value has a number (`{0} as int`) and a name (`{0}.name`)", parenthesized(&self.text(span))))),
            };
        }
        if let Ty::Enum(name) = &to {
            let def = self.defs.enum_def(name)?;
            return match (&found, value) {
                (f, _) if f.is_integer() => match super::types::int_literal(value) {
                    Some(n) if !def.variants.iter().any(|v| i128::from(v.value) == i128::from(n)) => {
                        Some(error(format!("no value of `{name}` has the number {n}")).note(format!("its values' numbers are {}", def.variants.iter().map(|v| format!("{} ({})", v.value, v.name)).collect::<Vec<_>>().join(", "))))
                    }
                    _ => None,
                },
                (Ty::Unknown, _) => None,
                (Ty::Str, Expr::Literal(Literal::String(text))) => self.not_a_value_of(name, text, span),
                _ => Some(error(format!("can't turn a `{}` into a `{name}`", found.name())).help(format!("`{name}(n)` gives the value with number `n`"))),
            };
        }
        // a string: anything shown as `print` shows it becomes one (`str(n)`), and one becomes the
        // number it spells (`int(s)`, `float(s)`), whether it has text (`bool(s)`), or its bytes for C
        if found == Ty::Str || to == Ty::Str {
            let c_text = |t: &Ty| matches!(t, Ty::Ptr(p) if matches!(**p, Ty::U8 | Ty::I8 | Ty::Void | Ty::Unknown));
            return match (&found, &to) {
                (Ty::Str, Ty::Int | Ty::Float | Ty::F32 | Ty::Bool | Ty::Str | Ty::Unknown) => None,
                (Ty::Str, t) if c_text(t) => None,
                (Ty::Str, Ty::Char) => Some(error("can't turn a string into a `char`".to_string()).help(format!("`{}[0]` is its first character", parenthesized(&self.text(span))))),
                (Ty::Str, t) if t.is_integer() => Some(
                    error(format!("can't turn a string into a `{}`", to.name()))
                        .help(format!("`int(s)` gives the whole number a string spells; that turns into a `{0}`: `int({1}) as {0}`", to.name(), self.text(span))),
                ),
                (Ty::Str, _) => Some(error(format!("can't turn a string into a `{}`", to.name()))),
                // (a struct with `__str__`: see `operators::display`)
                (Ty::Struct(s), Ty::Str) if super::operators::display(self.defs, s).is_some() => None,
                (f, _) if f.is_record() && self.types.newtype_base(f).is_none() => Some(
                    error(format!("can't make a string of a `{}` yet", found.name())).help("make one of its fields, such as `f\"{p.x}, {p.y}\"`"),
                ),
                (Ty::Ptr(_), _) if !c_text(&found) => Some(error(format!("can't make a string of a `{}`", found.name())).note("a string is made of C's text (a `*u8`), a number, a character or a bool")),
                _ => None,
            };
        }
        if found.is_record() || to.is_record() {
            return Some(error(format!("`{}` can't be turned into `{}`", found.name(), to.name())));
        }
        match (&found, &to) {
            (f, t) if f.is_ptr() && t.is_float() => Some(error(format!("can't turn a pointer into a `{}`", to.name()))),
            (f, t) if f.is_float() && t.is_ptr() => Some(error("can't turn a float into a pointer".to_string())),
            (f, t) if f.is_ptr() && (*t == Ty::Char || t.is_byte()) => Some(error(format!("can't turn a pointer into a `{}`", to.name()))),
            (f, t) if (*f == Ty::Char || f.is_byte()) && t.is_ptr() => Some(error(format!("can't turn a `{}` into a pointer", found.name()))),
            (f, t) if (number(f) || f.is_float()) && (number(t) || t.is_float()) => None,
            _ => None,
        }
    }

    fn text(&self, span: Span) -> String {
        self.source.get(span.start..span.end).map(|chars| chars.iter().collect()).unwrap_or_default()
    }
}

/// A type with its article: "an `int`", "a `float`", "an `Option<int>`".
fn a(ty: &Ty) -> String {
    let name = ty.name();
    let an = name.chars().next().is_some_and(|c| "aeio".contains(c.to_ascii_lowercase()));
    format!("{} `{name}`", if an { "an" } else { "a" })
}

/// Whether `value` is nothing written in the code: `null`, `None`, `nullptr`, `nil`.
fn is_nothing(value: &Expr) -> bool {
    match value {
        Expr::Variant { enum_name, variant, .. } => enum_name == structs::OPTION && variant == structs::NONE,
        Expr::At { expr, .. } => is_nothing(expr),
        _ => false,
    }
}

/// Whether `value` is a `/` division (whose result is a float).
fn is_division(value: &Expr) -> bool {
    match value {
        Expr::At { expr, .. } => is_division(expr),
        Expr::Binary { op: Token::Slash, .. } => true,
        _ => false,
    }
}

/// Whether `value` is a number written in the code (`2`, `-2.5`), which goes into new types made
/// from numbers, as Go's untyped constants do.
fn is_constant(value: &Expr) -> bool {
    match value {
        Expr::Literal(Literal::Int(_) | Literal::Float(_)) => true,
        Expr::Unary { op: Token::Minus, expr } => is_constant(expr),
        _ => false,
    }
}

/// `text`, in parentheses unless it's a single name or number.
fn parenthesized(text: &str) -> String {
    if text.chars().all(|c| c.is_alphanumeric() || c == '_') { text.to_string() } else { format!("({text})") }
}

/// Whether a value of type `found` can go where `expected` is needed. Unknown types fit
/// anything; `0` is a null pointer; `*void` (and a pointer to something unknown) fits any pointer.
///
/// Ints and bytes go into each other (as in C; constants must fit, see `byte_holds`), and a
/// character into an int, but only a character goes into a `char` (as in Rust): a number becomes
/// one with `as char`. An ASCII character written in the code goes into a byte. A string goes
/// where C's text is needed (a `*u8`, or `*i8`, C's `char*`) as its bytes; C's text becomes a
/// string with `str(p)`.
fn fits(expected: &Ty, found: &Ty, value: &Expr) -> bool {
    match (expected, found) {
        // a function without a value is reported where it's called
        (Ty::Unknown, _) | (_, Ty::Unknown) | (_, Ty::Void) => true,
        (Ty::Ptr(_), Ty::Int) => matches!(value, Expr::Literal(Literal::Int(0))),
        (Ty::Ptr(a), Ty::Ptr(b)) => pointees_fit(a, b),
        // an array where a pointer is needed: its first value's address (C)
        (Ty::Ptr(p), Ty::Array(e, _)) => pointees_fit(p, e),
        (Ty::Ptr(p), Ty::Str) => matches!(**p, Ty::Unknown | Ty::Void | Ty::I8 | Ty::U8),
        // a vector's lanes written as an array: `let v: i32x4 = [1, 2, 3, 4]`
        (Ty::Vector(lane, n), Ty::Array(e, m)) => n == m && ((lane.is_float() && e.is_number()) || (lane.is_integer() && e.is_integer()) || **e == Ty::Unknown),
        (e, f) if e.is_integer() && f.is_integer() => true,
        // an int becomes a float; floats of either size go into each other
        (e, f) if e.is_float() && f.is_number() => true,
        (Ty::Int | Ty::U32 | Ty::I64 | Ty::U64 | Ty::I128 | Ty::U128, Ty::Char) => true,
        (Ty::I8 | Ty::U8, Ty::Char) => matches!(value, Expr::Literal(Literal::Char(c)) if *c < 0x80),
        (e, f) => e == f,
    }
}

fn pointees_fit(a: &Ty, b: &Ty) -> bool {
    match (a, b) {
        (Ty::Unknown | Ty::Void, _) | (_, Ty::Unknown | Ty::Void) => true,
        (Ty::Ptr(x), Ty::Ptr(y)) => pointees_fit(x, y),
        // a pointer to an array, as a pointer to its first value
        (x, Ty::Array(e, _)) if !matches!(x, Ty::Array(..)) => pointees_fit(x, e),
        (Ty::Ptr(p), Ty::Str) => matches!(**p, Ty::Unknown | Ty::Void | Ty::I8 | Ty::U8),
        (x, y) => x == y,
    }
}

/// Whether working `e` out calls something.
fn calls(e: &Expr) -> bool {
    matches!(e, Expr::Call { .. } | Expr::Method { .. } | Expr::StructLit { .. }) || super::optimize::children(e).into_iter().any(calls)
}

/// The value of an int written in the code (`5`, `-5`).
fn int_constant(value: &Expr) -> Option<i64> {
    match value {
        Expr::Literal(Literal::Int(n)) => Some(*n),
        Expr::Unary { op: Token::Minus, expr } => int_constant(expr).map(|n| -n),
        _ => None,
    }
}

/// Whether `ty`, a byte or a 16-bit int, holds `n`.
fn byte_holds(ty: &Ty, n: i64) -> bool {
    match ty {
        Ty::U8 => (0..=255).contains(&n),
        Ty::I8 => (-128..=127).contains(&n),
        Ty::U16 => (0..=65535).contains(&n),
        _ => (-32768..=32767).contains(&n),
    }
}

/// Structs and traits.
impl Checker<'_> {
    /// `base.field = value`: the field's type, and not in a read-only struct.
    fn into_field(&self, base: &Expr, field: &str, value: &Expr, span: Span) -> Option<Diagnostic> {
        if self.types.of(base).array().is_some() {
            return Some(Diagnostic::error(format!("can't change an array's `{field}`")).label(span, "assigned here").note("an array's size is fixed"));
        }
        if let Some((source, at, word)) = self.readonly_root(base) {
            return Some(
                Diagnostic::error(format!("can't assign to a field of `{source}`: it's read-only"))
                    .label(span, "assigned here")
                    .secondary(at, format!("`{source}` is read-only because of this `{word}`"))
                    .help(format!("to change it, declare it as a variable: `let {source} = ...;`")),
            );
        }
        let owner = match self.types.of(base).record()? {
            Ty::Struct(name) | Ty::View(name) => name,
            _ => return None,
        };
        let expected = self.types.field_type(base, field)?;
        let error = self.mismatch(&expected, value, span)?;
        let declared = self.defs.strukt(&owner).map(|s| &s.fields).or_else(|| self.defs.trait_def(&owner).map(|t| &t.fields));
        Some(match declared.and_then(|fields| fields.iter().find(|f| f.name == field)) {
            Some(f) => error.secondary(f.span, format!("`{owner}.{field}` is `{}`", expected.name())),
            None => error,
        })
    }

    /// Whether values of type `ty` are in an order `<` tells: numbers, characters, bools,
    /// strings, enums, and tuples of those (by their first values, then their second, ...: see
    /// `Lowering::tuple_order`).
    fn orderable(&self, ty: &Ty) -> bool {
        match ty {
            Ty::Struct(tuple) if super::tuples::size(tuple).is_some() => {
                self.defs.strukt(tuple).is_some_and(|d| d.fields.iter().all(|f| self.orderable(&Ty::from_declared(&f.ty))))
            }
            Ty::Str | Ty::Char | Ty::Bool | Ty::Enum(_) => true,
            t => t.is_number() && !t.is_wide(),
        }
    }

    /// The read-only variable whose struct `base` is part of (not through a pointer): its name,
    /// and where and how it's made read-only.
    fn readonly_root(&self, base: &Expr) -> Option<(Name, Span, Name)> {
        if !self.types.of(base).is_record() {
            return None; // through a pointer
        }
        match base {
            Expr::Variable(v) => {
                let info = self.vars.get(v)?;
                let (at, word) = info.readonly.clone()?;
                Some((info.source.clone(), at, word))
            }
            Expr::Field { base, .. } => self.readonly_root(base),
            _ => None,
        }
    }

    /// `base.field`: `base` is a struct (or a trait view, or a pointer to either) with that field.
    fn field(&self, base: &Expr, field: &str, span: Span, base_span: Span) -> Option<Diagnostic> {
        let ty = self.types.of(base);
        let text = self.text(base_span);
        // (a map's `m.size`, `d.Count`, an entry's `kv.Key`: see `Types::map_property`)
        if self.types.map_property(&ty, field).is_some() {
            return None;
        }
        // what an enum's value knows of itself
        if let Ty::Enum(name) = &ty {
            return self.types.enum_field(&ty, field).is_none().then(|| {
                let error = Diagnostic::error(format!("a `{name}` has no field `{field}`")).label(span, "unknown field");
                if self.defs.method(name, field).is_some() {
                    error.help(format!("`{field}` is a method: `{text}.{field}()`"))
                } else {
                    error.note("an enum's value has `name` (as written), `value` (its number, or the text it stands for) and `ordinal` (its place among the enum's values)")
                }
            });
        }
        if ty == Ty::Str {
            return (!matches!(field, "length" | "bytes")).then(|| {
                let error = Diagnostic::error(format!("a string has no field `{field}`")).label(span, "unknown field");
                if super::strings::string_method(field).is_some() {
                    error.help(format!("`{field}` is a method: `{text}.{field}()`"))
                } else {
                    error.note("a string has `length` (how many characters) and `bytes` (its bytes, as C reads them)")
                }
            });
        }
        let (owner, fields) = match ty.record() {
            Some(Ty::Array(..)) if field == "length" => return None,
            Some(Ty::Array(..)) => {
                return Some(
                    Diagnostic::error(format!("`{}` has no field `{field}`", ty.name()))
                        .label(span, "an array's only field is `length`")
                        .help(format!("`{text}.length`, `{text}.len()` and `len({text})` give how many values it holds")),
                );
            }
            Some(Ty::Struct(name)) => (name.clone(), &self.defs.strukt(&name)?.fields),
            Some(Ty::View(name)) => (name.clone(), &self.defs.trait_def(&name)?.fields),
            _ => return Some(self.not_a_struct(&ty, &text, base_span, &format!("`.{field}`"))),
        };
        if let Some(base) = self.types.newtype_base(&Ty::Struct(owner.clone())) {
            return Some(
                Diagnostic::error(format!("`{owner}` has no fields"))
                    .label(span, "unknown field")
                    .note(format!("`{owner}` is a new type made from `{}`", base.name()))
                    .help(format!("for its value, write `{}({text})`", base.name())),
            );
        }
        if fields.iter().any(|f| f.name == field) {
            return None;
        }
        // (a tuple's value, by any language's name for it: `t.0`, `t.Item1`, `p.first`)
        if super::tuples::numbered(&owner).is_some_and(|n| super::tuples::field(field, n).is_some()) {
            return None;
        }
        // (a method's name alone: the method, as a value that keeps the struct)
        if matches!(ty.record(), Some(Ty::Struct(_))) && self.types.bound_method(&owner, field).is_some() {
            return None;
        }
        let error = Diagnostic::error(format!("no field `{field}` on `{owner}`")).label(span, "unknown field");
        let names: Vec<Name> = fields.iter().map(|f| f.name.clone()).collect();
        Some(if self.types.method_target(&ty, field).is_found() {
            error.help(format!("`{field}` is a method: call it, `{text}.{field}()`"))
        } else if let Some(similar) = closest(field, &names) {
            error.help(format!("a field with a similar name exists: `{similar}`"))
        } else if matches!(ty.record(), Some(Ty::View(_))) {
            error.note(format!("`{text}` is a `{owner}`, which can be any struct that fits it; only the fields `{owner}` lists can be used"))
        } else if names.is_empty() {
            error.note(format!("`{owner}` has no fields"))
        } else {
            error.note(format!("`{owner}` has {}", list(&names)))
        })
    }

    /// The error for `.field` or `.method()` (`what`) on a value of type `ty` (`text`, at `span`),
    /// which isn't a struct.
    fn not_a_struct(&self, ty: &Ty, text: &str, span: Span, what: &str) -> Diagnostic {
        if *ty == Ty::Unknown {
            return Diagnostic::error(format!("can't tell what `{text}` is"))
                .label(span, "its type isn't known")
                .help(format!("write its type where it's declared, such as `{text}: Point`"));
        }
        let error = Diagnostic::error(format!("`{}` has no fields or methods", ty.name())).label(span, format!("this is `{}`, not a struct", ty.name()));
        match ty {
            Ty::Ptr(inner) if matches!(**inner, Ty::Ptr(_)) => error.help(format!("to reach the struct, dereference it first: `(*{text}){what}`")),
            _ => error,
        }
    }

    /// `receiver.method(args)`.
    fn method(&self, receiver: &Expr, method: &str, args: &[(Expr, Span)], span: Span, call: Span, receiver_span: Span) -> Option<Diagnostic> {
        let ty = self.types.of(receiver);
        // (Rust's `m.entry(k).or_insert(v)`, made one call: see `maps::rust_ways`)
        if (method == "entry" && args.len() == 1 && self.types.map_types(&ty).is_some()) || self.types.entry_value(receiver, method).is_some() {
            return None;
        }
        let method = &self.types.method_named(&ty, method, args.len(), args.first().map(|(e, _)| e));
        if let Some(found) = super::vectors::check_method(&ty, method, args, span, call, &|e| self.types.of(e)) {
            return found.err();
        }
        let text = self.text(receiver_span);
        // the parameters after `self`: (type, where it's written)
        let params: Vec<(Ty, Option<Span>)> = match self.types.method_target(&ty, method) {
            MethodTarget::Struct { strukt, method: m } => {
                if !m.receiver {
                    return Some(
                        Diagnostic::error(format!("`{method}` is a function of `{strukt}`, not called on one"))
                            .label(span, "called on a value")
                            .secondary(m.span, format!("`{method}` doesn't take `self`"))
                            .help(format!("call it on the struct's name: `{strukt}::{method}(...)`")),
                    );
                }
                let info = self.function_info.get(&m.function)?;
                info.params.iter().skip(1).map(|p| match self.var_type(p) {
                    Some(e) => (e.ty, Some(e.span)),
                    None => (Ty::Unknown, None),
                }).collect()
            }
            MethodTarget::Inherited { sig, .. } | MethodTarget::Dynamic { sig, .. } => {
                sig.params.iter().map(|(_, t)| (Ty::from_declared(t), Some(sig.span))).collect()
            }
            MethodTarget::Float => {
                let (_, extra) = super::runtime::rust_method(method)?;
                vec![(Ty::Unknown, None); extra]
            }
            MethodTarget::Len | MethodTarget::Enum(_) => Vec::new(),
            // a string's or a character's method: how many values it takes, and what each is
            MethodTarget::Text(m) => {
                let (least, most) = (m.takes.len() - m.optional, m.takes.len());
                if args.len() < least || args.len() > most {
                    let takes = if least == most { count(most, "value") } else { format!("{least} or {most} values") };
                    return Some(Diagnostic::error(format!("`.{method}()` takes {takes} but {}", given(args.len()))).label(call, format!("{} given", args.len())));
                }
                for ((value, at), takes) in args.iter().zip(m.takes) {
                    let found = self.types.of(value);
                    let (fits, wanted) = match takes {
                        Takes::Text | Takes::Fill => (matches!(found, Ty::Str | Ty::Char | Ty::Unknown), "a string or a character"),
                        Takes::Number => (found.is_integer() || found == Ty::Unknown, "a whole number"),
                    };
                    if !fits {
                        let error = Diagnostic::error(format!("`.{method}()` takes {wanted} here")).label(*at, format!("this is `{}`", found.name()));
                        self.more.borrow_mut().push(if *takes == Takes::Number { error } else { error.help(format!("to make a string of it, write `str({})`", self.text(*at))) });
                    }
                }
                return None;
            }
            // a function called as a method: the value is its first argument
            MethodTarget::Function(function) => {
                let info = self.function_info.get(function.as_str())?;
                let mut params = info.params.iter().map(|p| match self.var_type(p) {
                    Some(e) => (e.ty, Some(e.span)),
                    None => (Ty::Unknown, None),
                });
                if let Some((expected, declared)) = params.next()
                    && let Some(error) = self.mismatch(&expected, receiver, receiver_span)
                {
                    self.more.borrow_mut().push(match declared {
                        Some(d) => error.secondary(d, format!("`{function}`'s first parameter is `{}`", expected.name())),
                        None => error,
                    });
                }
                params.collect()
            }
            // an array's function: the array and its length come first (see `arrays.sf`)
            MethodTarget::Array(function) => {
                let info = self.function_info.get(function.as_str())?;
                info.params
                    .iter()
                    .skip(2)
                    .map(|p| match self.var_type(p) {
                        Some(e) => (e.ty, Some(e.span)),
                        None => (Ty::Unknown, None),
                    })
                    .collect()
            }
            // a field that holds a function, called: what the function takes
            MethodTarget::Field(params, _) => params.into_iter().map(|p| (p, None)).collect(),
            // `super()` in a class made from one without a constructor: nothing to run
            MethodTarget::Missing if method == CONSTRUCTOR && args.is_empty() => return None,
            MethodTarget::Missing => return Some(self.no_method(&ty, method, &text, span, receiver_span)),
        };
        if params.len() != args.len() {
            return Some(
                Diagnostic::error(format!("`.{method}()` takes {} but {}", count(params.len(), "value"), given(args.len())))
                    .label(call, format!("{} given", args.len())),
            );
        }
        // (Rust's `s.contains(&x)`, `a.union(&b)`: the `&` before a set's value goes, see `maps::rust_ways`)
        let lent = |i: usize, value: &Expr, expected: &Ty| {
            i == 0 && self.types.set_element(&ty).is_some() && matches!(value, Expr::Unary { op: Token::Ampersand, expr } if self.types.of(expr) == *expected)
        };
        for (i, ((value, at), (expected, declared))) in args.iter().zip(&params).enumerate() {
            if lent(i, value, expected) {
                continue;
            }
            if let Some(error) = self.mismatch(expected, value, *at) {
                let error = match declared {
                    Some(d) => error.secondary(*d, format!("the method's parameter is `{}`", expected.name())),
                    None => error,
                };
                self.more.borrow_mut().push(error);
            }
        }
        None
    }

    /// The error for a function (of type `ty`) where a value to show is wanted.
    fn function_shown(&self, ty: &Ty, span: Span) -> Diagnostic {
        Diagnostic::error("a function can't be printed")
            .label(span, format!("this is `{}`", ty.name()))
            .help(format!("to print what it gives, call it: `{}({})`", self.text(span), if matches!(ty, Ty::Fn(params, _) if params.is_empty()) { "" } else { "..." }))
    }

    /// The error for calling `.method()` on `ty`, which has no such method.
    fn no_method(&self, ty: &Ty, method: &str, text: &str, span: Span, receiver_span: Span) -> Diagnostic {
        let (owner, methods, fields) = match ty.record() {
            Some(Ty::Struct(name)) => {
                let fields: Vec<Name> = self.defs.strukt(&name).map(|s| s.fields.iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
                let mut methods = self.defs.method_names(&name);
                for (s, t, _) in &self.defs.impls {
                    if *s == name && let Some(t) = self.defs.trait_def(t) {
                        methods.extend(t.methods.iter().filter(|m| m.default.is_some()).map(|m| m.name.clone()));
                    }
                }
                (name, methods, fields)
            }
            Some(Ty::View(name)) => {
                let t = self.defs.trait_def(&name);
                let methods: Vec<Name> = t.map(|t| t.methods.iter().map(|m| m.name.clone()).collect()).unwrap_or_default();
                let fields: Vec<Name> = t.map(|t| t.fields.iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
                (name, methods, fields)
            }
            // a string's methods (a function by that name would have been called)
            _ if *ty == Ty::Str => {
                let error = Diagnostic::error(format!("no method `{method}` on a string")).label(span, "unknown method");
                let names: Vec<Name> = super::strings::STRING_METHODS.iter().map(|m| m.to_string()).map(Name::from).collect();
                return if super::strings::waits_for_lists(method) {
                    error.note("splitting and joining strings give and take lists, which Surf doesn't have yet").help("`s.find(sep)` and `s[a:b]` take a string apart by hand")
                } else if let Some(similar) = closest(method, &names) {
                    error.help(format!("a method with a similar name exists: `{similar}`"))
                } else {
                    error.help(format!("a function `{method}` taking a string would be called this way: `fn {method}(s: string) ...`"))
                };
            }
            _ if super::runtime::rust_method(method).is_some() && !ty.is_number() && *ty != Ty::Unknown => {
                return Diagnostic::error(format!("`.{method}()` works on numbers"))
                    .label(receiver_span, format!("this is `{}`", ty.name()));
            }
            // Python's `round(x, digits)` of a number (see `Parser::parse_call`)
            _ if method == "__round_places__" && ty.is_number() => {
                return Diagnostic::error("`round` takes 1 value but 2 were given")
                    .label(receiver_span, format!("this is `{}`", ty.name()))
                    .note("Python's round(x, digits) of a float isn't supported yet (a decimal's and a fraction's are)")
                    .help("to show a number with 2 decimals, write `{:.2}` (or `%.2f`)");
            }
            // a number, a string, a pointer to one: no methods of its own, so a function was meant
            _ if *ty != Ty::Unknown && !matches!(ty, Ty::Ptr(inner) if inner.is_record() || matches!(**inner, Ty::Ptr(_))) => {
                return Diagnostic::error(format!("no function `{method}` to call on `{}`", ty.name()))
                    .label(span, "nothing by this name")
                    .secondary(receiver_span, format!("this is `{}`", ty.name()))
                    .help(format!("`{text}.{method}()` calls the function `{method}` with `{text}` as its first argument: write one, such as `fn {method}(x: {}) ...`", ty.name()));
            }
            _ => return self.not_a_struct(ty, text, receiver_span, &format!("`.{method}()`")),
        };
        let error = Diagnostic::error(format!("no method `{method}` on `{owner}`")).label(span, "unknown method");
        if fields.iter().any(|f| f == method) {
            error.help(format!("`{method}` is a field: `{text}.{method}`, without `()`"))
        } else if let Some(similar) = closest(method, &methods) {
            error.help(format!("a method with a similar name exists: `{similar}`"))
        } else if matches!(ty.record(), Some(Ty::View(_))) {
            error.note(format!("`{text}` is a `{owner}`, which can be any struct that fits it; only the methods `{owner}` lists can be called"))
        } else {
            error.help(format!("write it in `impl {owner} {{ ... }}`"))
        }
    }

    /// A struct literal of struct `strukt`: its fields are the struct's, each once, with values of
    /// their types; `Point(...)` (`call`) gives its constructor's arguments if it has one.
    fn literal(&self, strukt: &str, fields: &[LitField], call: bool, span: Span) -> Option<Diagnostic> {
        let def = self.defs.strukt(strukt)?;
        let from = self.literal_from.get(&span.start).map_or("", Name::as_str);
        if call && let Some(m) = self.defs.method(strukt, CONSTRUCTOR) {
            if !self.may_use(strukt, m.access, from) {
                return Some(
                    Diagnostic::error(format!("`{strukt}`'s constructor is {}", m.access.word()))
                        .label(span, format!("made outside `{strukt}`"))
                        .secondary(m.span, format!("the constructor is declared `{}`", m.access.word())),
                );
            }
            return self.constructor_call(strukt, m, fields, span);
        }
        // fields that may not be used here can't be set here
        let mut hidden_set = false;
        if let Some(base) = &def.newtype {
            // `Meters(2.5)`: one value, of what it's made from (or one that turns into it)
            let [(None, value, at)] = fields else {
                return Some(Diagnostic::error(format!("`{strukt}(...)` takes one value")).label(span, format!("`{strukt}` is made from `{}`", base.name())));
            };
            let base = Ty::from_declared(base);
            let found = self.types.of(value);
            // (another new type turns into it as its value does: `Steps(c)` for a `Celsius` c)
            let value_ty = self.types.newtype_base(&found).unwrap_or_else(|| found.clone());
            if found == Ty::Struct(strukt.into()) || (base.is_number() && value_ty.is_number()) || fits(&base, &value_ty, value) {
                return None;
            }
            return Some(
                Diagnostic::error(format!("can't make a `{strukt}` from `{}`", found.name()))
                    .label(*at, format!("this is `{}`", found.name()))
                    .note(format!("`{strukt}` is made from `{}`", base.name())),
            );
        }
        let mut set: Vec<Option<Span>> = vec![None; def.fields.len()];
        let mut next = 0;
        for (name, value, at) in fields {
            let index = match name {
                Some((name, name_span)) => match def.fields.iter().position(|f| f.name == *name) {
                    Some(i) => i,
                    None => {
                        let names: Vec<Name> = def.fields.iter().map(|f| f.name.clone()).collect();
                        let error = Diagnostic::error(format!("`{strukt}` has no field `{name}`")).label(*name_span, "unknown field");
                        self.more.borrow_mut().push(match closest(name, &names) {
                            Some(similar) => error.help(format!("a field with a similar name exists: `{similar}`")),
                            None => error.note(format!("`{strukt}` has {}", list(&names))),
                        });
                        continue;
                    }
                },
                None if next < def.fields.len() => next,
                None => {
                    self.more.borrow_mut().push(
                        Diagnostic::error(format!("`{strukt}` has {} but more values are given", count(def.fields.len(), "field")))
                            .label(*at, "one too many")
                            .secondary(def.span, format!("`{strukt}` is declared here")),
                    );
                    break;
                }
            };
            if let Some(first) = set[index] {
                self.more.borrow_mut().push(
                    Diagnostic::error(format!("field `{}` is given twice", def.fields[index].name))
                        .label(*at, "given again here")
                        .secondary(first, "first given here"),
                );
                continue;
            }
            set[index] = Some(*at);
            next = index + 1;
            let field = &def.fields[index];
            let owner = self.defs.field_owner(strukt, &field.name).unwrap_or_else(|| strukt.into());
            if !hidden_set && !self.may_use(&owner, field.access, from) {
                hidden_set = true;
                if self.of_library(&owner) {
                    self.more.borrow_mut().push(
                        Diagnostic::error(format!("`{}` is a {} field of `{owner}`, so it can't be set here", field.name, field.access.word()))
                            .label(*at, "a list keeps its values in memory of its own")
                            .help("make one from its values, `[1, 2, 3]`, or from a value and how many, `vec![0; n]`"),
                    );
                    continue;
                }
                let has_constructor = self.defs.method(strukt, CONSTRUCTOR).is_some();
                self.more.borrow_mut().push(
                    Diagnostic::error(format!("`{}` is a {} field of `{owner}`, so it can't be set here", field.name, field.access.word()))
                        .label(*at, format!("sets `{}`", field.name))
                        .secondary(field.span, format!("`{}` is declared `{}` here", field.name, field.access.word()))
                        .help(if has_constructor {
                            format!("call `{strukt}`'s constructor: `{strukt}(...)`")
                        } else {
                            format!("give `{strukt}` a constructor that sets `{}`, and call it: `{strukt}(...)`", field.name)
                        }),
                );
                continue;
            }
            if let Some(error) = self.mismatch(&Ty::from_declared(&field.ty), value, *at) {
                self.more.borrow_mut().push(error.secondary(field.span, format!("`{strukt}.{}` is `{}`", field.name, field.ty.name())));
            }
        }
        let _ = span;
        None
    }

    /// Values with destructors used after they've been moved (into another variable, a function,
    /// ...), moved in a loop (the next round would have nothing to move), or moved out of where
    /// they can't be (a field, an array, `self`, a global, a `for` loop's variable).
    fn moves<'f>(&self, flows: impl Iterator<Item = &'f Flow>) -> Vec<Diagnostic> {
        let mut errors = Vec::new();
        // where each variable moved out of was moved
        let mut moved: HashMap<Name, Span> = HashMap::default();
        // the rest of this branch isn't run (after `return`, `break`, `continue`)
        let mut gone = false;
        // the `if`s around: what was moved before it, and how each branch ended
        let mut ifs: Vec<(HashMap<Name, Span>, Vec<(HashMap<Name, Span>, bool)>)> = Vec::new();
        // the loops around: what was moved before each, and the variables declared in it
        let mut loops: Vec<(HashMap<Name, Span>, HashSet<Name>, bool)> = Vec::new();
        let mut reported: HashSet<Name> = HashSet::default();
        let drops = |var: &str| self.types.has_destructor(&self.types.var(var));
        let source = |var: &str| self.vars.get(var).map_or_else(|| var.to_string(), |v| v.source.to_string());
        // moved in a loop: the next round has nothing to move
        let in_round = |moved: &HashMap<Name, Span>, loops: &[(HashMap<Name, Span>, HashSet<Name>, bool)], errors: &mut Vec<Diagnostic>, reported: &mut HashSet<Name>| {
            let Some((before, declared, _)) = loops.last() else { return };
            for (var, at) in moved {
                if !before.contains_key(var) && !declared.contains(var) && reported.insert(var.clone()) {
                    errors.push(
                        Diagnostic::error(format!("`{}` is moved in a loop", source(var)))
                            .label(*at, "moved here, in one round")
                            .note("the next round would have nothing to move")
                            .help(format!("give `{}` a new value before the round ends, or move it once, outside the loop", source(var))),
                    );
                }
            }
        };
        for flow in flows {
            match flow {
                Flow::Function => {
                    moved.clear();
                    gone = false;
                    ifs.clear();
                    loops.clear();
                    reported.clear();
                }
                Flow::Declare(var) => {
                    moved.remove(var.as_str());
                    if let Some((_, declared, _)) = loops.last_mut() {
                        declared.insert(var.as_str().into());
                    }
                }
                Flow::Use { var, span } if !gone => {
                    if let Some(at) = moved.get(var.as_str())
                        && reported.insert(var.as_str().into())
                    {
                        let name = source(var);
                        // (into a `move` lambda: it has the value now)
                        let help = if self.text(*at).starts_with("move") {
                            format!("to keep using `{name}`, give the lambda a clone: `let {name}2 = {name}.clone();` before it, used in it")
                        } else {
                            format!("to keep using `{name}`, pass a pointer to it (`&{name}`) instead of moving it")
                        };
                        errors.push(
                            Diagnostic::error(format!("`{name}` was moved, so it can't be used here"))
                                .label(*span, "used after the move")
                                .secondary(*at, format!("`{name}` is moved here"))
                                .note(format!("`{name}` holds a `{}`, which is cleaned up by whoever holds it last", self.types.var(var).name()))
                                .help(help),
                        );
                    }
                }
                Flow::Use { .. } => {}
                Flow::Move(moving) if !gone => {
                    let Moved { value, span, into } = &**moving;
                    // (what a `move` lambda takes: a shared value, nothing else, from a variable of
                    // the function's own)
                    if matches!(into, Into::Lambda) {
                        if let Expr::Variable(var) = value
                            && matches!(self.types.var(var), Ty::Cell(_))
                            && !var.starts_with(super::parser::GLOBAL_PREFIX)
                        {
                            moved.insert(var.clone(), *span);
                        }
                        continue;
                    }
                    if !self.takes_over(into) || !self.types.has_destructor(&self.types.of(value)) {
                        continue;
                    }
                    let error = match value {
                        Expr::Variable(var) if var.starts_with(super::parser::GLOBAL_PREFIX) => {
                            Some(Diagnostic::error(format!("`{}` is a global, so it can't be moved", source(var))).label(*span, "moved here"))
                        }
                        Expr::Variable(var) if source(var) == "self" => Some(
                            Diagnostic::error("`self` can't be moved")
                                .label(*span, "moved here")
                                .note("a method sees the value it's called on; it doesn't hold it")
                                .help(format!("make a new one instead: `{}(...)`", self.types.var(var).name())),
                        ),
                        Expr::Variable(var) if self.defs.borrowed.contains(var) => Some(
                            Diagnostic::error(format!("`{}` can't be moved", source(var)))
                                .label(*span, "moved here")
                                .note("it's one of the values `for` goes through, which still hold it")
                                .help(format!("pass a pointer to it (`&{}`) to a function taking one", source(var))),
                        ),
                        Expr::Variable(var) if drops(var) => {
                            moved.insert(var.clone(), *span);
                            None
                        }
                        Expr::Variable(_) => None,
                        _ => Some(
                            Diagnostic::error(format!("a `{}` can't be moved out of where it is", self.types.of(value).name()))
                                .label(*span, "moved out of here")
                                .note("it would be cleaned up twice: here, and with what holds it")
                                .help(format!("take a pointer to it instead: `&{}`", self.text(*span))),
                        ),
                    };
                    errors.extend(error);
                }
                Flow::Move(_) => {}
                Flow::Assign(var) => {
                    if !gone {
                        moved.remove(var.as_str());
                    }
                }
                Flow::If => ifs.push((moved.clone(), Vec::new())),
                Flow::Else => {
                    if let Some((before, ends)) = ifs.last_mut() {
                        ends.push((std::mem::replace(&mut moved, before.clone()), gone));
                        gone = false;
                    }
                }
                Flow::EndIf => {
                    let Some((before, mut ends)) = ifs.pop() else { continue };
                    ends.push((std::mem::take(&mut moved), gone));
                    if ends.len() == 1 {
                        ends.push((before, false)); // no `else`
                    }
                    // after the `if`: moved in any branch that goes on
                    gone = ends.iter().all(|(_, g)| *g);
                    for (m, g) in ends {
                        if !g || gone {
                            moved.extend(m);
                        }
                    }
                }
                Flow::Loop => loops.push((moved.clone(), HashSet::default(), gone)),
                Flow::EndLoop => {
                    if !gone {
                        in_round(&moved, &loops, &mut errors, &mut reported);
                    }
                    if let Some((_, _, was_gone)) = loops.pop() {
                        gone = was_gone;
                    }
                }
                Flow::Exit { next_round } => {
                    if *next_round && !gone {
                        in_round(&moved, &loops, &mut errors, &mut reported);
                    }
                    gone = true;
                }
            }
        }
        errors
    }

    /// Whether a value going `into` there is held by it from now on (not seen through a view,
    /// and not passed to a C function).
    fn takes_over(&self, into: &Into) -> bool {
        let param = match into {
            Into::Var(var) => return !matches!(self.types.var(var), Ty::View(_)),
            Into::Other | Into::Lambda => return true,
            Into::Arg(func, index) => {
                let Some(info) = self.function_info.get(func) else { return false };
                info.params.get(*index).cloned()
            }
            Into::MethodArg { receiver, method, index } => match self.types.method_target(&self.types.of(receiver), method) {
                MethodTarget::Struct { method: m, .. } => self.function_info.get(&m.function).and_then(|f| f.params.get(index + 1).cloned()),
                MethodTarget::Function(function) => self.function_info.get(function.as_str()).and_then(|f| f.params.get(index + 1).cloned()),
                MethodTarget::Array(function) => self.function_info.get(function.as_str()).and_then(|f| f.params.get(index + 2).cloned()),
                _ => None,
            },
            Into::Receiver { receiver, method } => match self.types.method_target(&self.types.of(receiver), method) {
                MethodTarget::Function(function) => self.function_info.get(function.as_str()).and_then(|f| f.params.first().cloned()),
                _ => return false,
            },
        };
        param.is_none_or(|p| !matches!(self.types.var(&p), Ty::View(_)))
    }

    /// Whether struct `owner` is one of the library's (`List<int>`).
    fn of_library(&self, owner: &str) -> bool {
        super::preprocess::library_struct(owner.split('<').next().unwrap_or(owner))
    }

    /// Whether a member of `owner` with `access` may be used in function `from`: a public one
    /// anywhere, a private one in `owner`'s methods, a protected one also in those of structs
    /// made from it. (What's private in the library's own structs is for all of the library.)
    fn may_use(&self, owner: &str, access: Access, from: &str) -> bool {
        if access != Access::Public && self.of_library(owner) && (super::runtime::is_runtime(from) || super::preprocess::library_code(from) || super::libraries::beside(from)) {
            return true;
        }
        let from_owner = structs::method_parts(from).map(|(o, _)| o);
        match access {
            Access::Public => true,
            Access::Private => from_owner == Some(owner),
            Access::Protected => from_owner.is_some_and(|o| o == owner || self.defs.is_made_from(o, owner)),
        }
    }

    /// `base.name` (a field) or `base.name(...)` (a method), used in function `from`.
    fn member(&self, base: &Expr, name: &str, span: Span, from: &str) -> Option<Diagnostic> {
        let (Ty::Struct(class) | Ty::View(class)) = self.types.of(base).record()? else { return None };
        // the class that declares it (a class has the members of the one it's made from)
        let (access, declared, what, owner) = match (self.defs.field(&class, name), self.defs.method(&class, name)) {
            (Some(f), _) => (f.access, f.span, "field", self.defs.field_owner(&class, name)?),
            (None, Some(m)) => (m.access, m.span, "method", self.defs.method_owner(&class, name)?),
            (None, None) => return None,
        };
        if self.may_use(&owner, access, from) {
            return None;
        }
        // (where it's declared is no file of the program's)
        if self.of_library(&owner) {
            return Some(
                Diagnostic::error(format!("the {what} `{name}` of `{owner}` is {}", access.word()))
                    .label(span, "where the list keeps its values is its own matter: it moves them as it grows, and frees them")
                    .help("for a pointer to its values, good until the list changes, write `&xs[0]`"),
            );
        }
        let who = match access {
            Access::Protected => format!("`{owner}`'s methods and those of the classes made from it"),
            _ => format!("`{owner}`'s methods"),
        };
        Some(
            Diagnostic::error(format!("the {what} `{name}` of `{owner}` is {}", access.word()))
                .label(span, format!("{} to `{owner}`", access.word()))
                .secondary(declared, format!("declared `{}` here", access.word()))
                .help(format!("only {who} can use it; to use it anywhere, make it `public`")),
        )
    }

    /// `Point(args)` for a struct with a constructor: the constructor's arguments, by position or
    /// by name (`Point(x=1)`).
    fn constructor_call(&self, strukt: &str, m: &structs::Method, args: &[LitField], span: Span) -> Option<Diagnostic> {
        let info = self.function_info.get(&m.function)?;
        let (params, _) = self.functions.get(&m.function)?;
        let names: Vec<&str> = params.iter().skip(1).map(|(p, _)| p.as_str()).collect();
        let vars: Vec<&Name> = info.params.iter().skip(1).collect();
        let mut given: Vec<bool> = vec![false; names.len()];
        let mut next = 0;
        for (name, value, at) in args {
            let index = match name {
                Some((name, name_span)) => match names.iter().position(|p| p == name) {
                    Some(i) => i,
                    None => {
                        return Some(
                            Diagnostic::error(format!("`{strukt}`'s constructor has no parameter `{name}`"))
                                .label(*name_span, "unknown parameter")
                                .secondary(m.span, "the constructor"),
                        );
                    }
                },
                None => next,
            };
            if index >= names.len() {
                return Some(
                    Diagnostic::error(format!("`{strukt}`'s constructor takes {} but more are given", count(names.len(), "value")))
                        .label(*at, "one too many")
                        .secondary(m.span, "the constructor"),
                );
            }
            given[index] = true;
            next = index + 1;
            if let Some(expected) = self.var_type(vars[index])
                && let Some(error) = self.mismatch(&expected.ty, value, *at)
            {
                self.more.borrow_mut().push(error.secondary(expected.span, expected.label));
            }
        }
        if let Some(missing) = given.iter().position(|g| !g) {
            return Some(
                Diagnostic::error(format!("`{strukt}`'s constructor needs `{}`", names[missing]))
                    .label(span, format!("`{}` isn't given", names[missing]))
                    .secondary(m.span, "the constructor"),
            );
        }
        None
    }

    /// A struct literal in braces alone (at `at`, written at `span`) going where `expected` is
    /// needed: that's its struct.
    fn anonymous(&self, expected: &Ty, at: usize, span: Span) -> Option<Diagnostic> {
        self.resolved.borrow_mut().insert(at);
        let (fields, _) = self.anonymous.get(&at)?;
        match expected {
            Ty::Struct(name) => self.literal(name, fields, false, span),
            // C's `int a[3] = {1, 2, 3};`: the values in order; those left out are 0 (and a
            // vector's lanes the same way: `v4si v = {1, 2, 3, 4};`)
            Ty::Array(elem, len) | Ty::Vector(elem, len) => {
                if let Some((Some((_, at)), _, _)) = fields.iter().find(|(name, _, _)| name.is_some()) {
                    return Some(Diagnostic::error("an array's values have no names").label(*at, "a name").help("write the values in order: `{1, 2, 3}`"));
                }
                if fields.len() > *len {
                    return Some(Diagnostic::error(format!("`{}` holds {len} values, but {} are given", expected.name(), fields.len())).label(span, "too many values"));
                }
                for (_, value, at) in fields {
                    if let Some(error) = self.mismatch(elem, value, *at) {
                        self.more.borrow_mut().push(error);
                    }
                }
                None
            }
            Ty::Unknown => {
                self.resolved.borrow_mut().remove(&at);
                None
            }
            // a set's values (`s.update({1, 2})`, see `maps`)
            ty if self.types.set_element(ty).is_some() => {
                let element = self.types.set_element(ty).unwrap_or(Ty::Unknown);
                for (name, value, at) in fields {
                    if let Some((_, named)) = name {
                        return Some(Diagnostic::error("a set's values have no names").label(*named, "a name").help("write the values: `{1, 2, 3}`"));
                    }
                    if let Some(error) = self.mismatch(&element, value, *at) {
                        self.more.borrow_mut().push(error);
                    }
                }
                None
            }
            Ty::View(name) => Some(
                Diagnostic::error(format!("can't tell which struct this `{name}` is"))
                    .label(span, format!("`{name}` is a trait: any struct that fits it"))
                    .help("write the struct's name before the braces: `Circle { ... }`"),
            ),
            other => Some(Diagnostic::error("mismatched types").label(span, format!("expected `{}`, found a struct", other.name()))),
        }
    }

    /// A value of type `found` (written at `span`) going where a view of `interface` is needed:
    /// a struct that fits it (or a pointer to one), or a view of a trait with all it asks for.
    /// `None` if it's not one of those (`mismatch` reports that).
    fn into_view(&self, interface: &str, found: &Ty, span: Span) -> Option<Option<Diagnostic>> {
        let problems = match found {
            Ty::Struct(s) => self.fits_trait(s, interface),
            Ty::Ptr(inner) => match &**inner {
                Ty::Struct(s) => self.fits_trait(s, interface),
                _ => return None,
            },
            Ty::View(other) if other == interface => Vec::new(),
            Ty::View(other) => self.includes(other, interface),
            _ => return None,
        };
        if problems.is_empty() {
            return Some(None);
        }
        let t = self.defs.trait_def(interface)?;
        let mut error = Diagnostic::error(format!("`{}` doesn't fit `{interface}`", found.name()))
            .label(span, format!("expected something that fits `{interface}`"))
            .secondary(t.span, format!("`{interface}` is declared here"));
        for problem in problems {
            error = error.note(problem);
        }
        Some(Some(error))
    }

    /// What struct `strukt` lacks to fit trait `interface` (nothing if it fits).
    fn fits_trait(&self, strukt: &str, interface: &str) -> Vec<Name> {
        fit_problems(self.defs, self.types, strukt, interface)
    }

    /// What trait `have` lacks of trait `want`'s, for a view of `have` to be one of `want`.
    fn includes(&self, have: &str, want: &str) -> Vec<Name> {
        let (Some(h), Some(w)) = (self.defs.trait_def(have), self.defs.trait_def(want)) else { return Vec::new() };
        let mut problems = Vec::new();
        for f in &w.fields {
            if !h.fields.iter().any(|g| g.name == f.name && g.ty == f.ty) {
                problems.push(format!("`{have}` doesn't list the field `{}: {}`", f.name, f.ty.name()));
            }
        }
        for m in &w.methods {
            if !h.methods.iter().any(|n| n.name == m.name && n.params.iter().map(|p| &p.1).eq(m.params.iter().map(|p| &p.1)) && n.returns == m.returns) {
                problems.push(format!("`{have}` doesn't list the method `{}` as `{want}` does", m.name));
            }
        }
        problems.into_iter().map(Name::from).collect()
    }

    /// Each struct that says it implements a trait fits it.
    fn implementations(&self) -> Vec<Diagnostic> {
        let mut errors = Vec::new();
        for (strukt, interface, at) in &self.defs.impls {
            let problems = self.fits_trait(strukt, interface);
            if problems.is_empty() {
                continue;
            }
            let mut error = Diagnostic::error(format!("`{strukt}` doesn't implement `{interface}`")).label(*at, "said here");
            if let Some(t) = self.defs.trait_def(interface) {
                error = error.secondary(t.span, format!("`{interface}` is declared here"));
            }
            for problem in problems {
                error = error.note(problem);
            }
            errors.push(error);
        }
        errors
    }

    /// A value `print` shows: a struct goes in `{}` (or `{:?}`), without a width or decimals.
    fn printed(&self, value: &Expr, span: Span, hole: Option<&Hole>) -> Option<Diagnostic> {
        let ty = self.types.of(value);
        if matches!(ty, Ty::Fn(..)) {
            return Some(self.function_shown(&ty, span));
        }
        let hole = hole?;
        if ty.is_wide() && hole.percent && !(hole.long && hole.conversion.is_some_and(|c| "diuxXo".contains(c))) {
            return Some(
                Diagnostic::error(format!("C's `%` placeholders show ints: this is `{}`", ty.name()))
                    .label(span, "a bigger number")
                    .help("show it with `{}`, or call C's `printf` with `%lld`"),
            );
        }
        if let Some(base) = self.types.newtype_base(&ty) {
            // its value, in any `{}` placeholder
            return hole.percent.then(|| {
                Diagnostic::error(format!("a `{}` is shown by `{{}}`", ty.name()))
                    .label(span, format!("a `{}`, made from `{}`", ty.name(), base.name()))
                    .help(format!("write `{{}}` or `{{:.2}}`, or give `%` its value: `{}({})`", base.name(), self.text(span)))
            });
        }
        if !ty.is_record() || (!hole.percent && hole.width.is_none() && hole.precision.is_none()) {
            return None;
        }
        // `{:.2}` on an array of numbers shows each one so
        if !hole.percent && ty.array().is_some_and(|(e, _)| e.is_number()) {
            return None;
        }
        Some(
            Diagnostic::error(format!("a `{}` is shown by `{{}}`", ty.name()))
                .label(span, "a struct")
                .help("show it with `{}` (or `{:?}`); for one field, `{:.2}` works on that field: `p.x`"),
        )
    }

    /// A condition, or the operand of `!`, `-` or `~` (`op`): not a struct.
    fn truth(&self, value: &Expr, span: Span, op: Option<&Token>) -> Option<Diagnostic> {
        let ty = self.types.of(value);
        // a vector: `-v` and `~v` work lane by lane; it isn't true or false itself
        if matches!(ty, Ty::Vector(..)) {
            return match op {
                Some(Token::Minus | Token::Tilde) => None,
                _ => Some(Diagnostic::error(format!("a `{}` isn't true or false", ty.name()))
                    .label(span, "a vector")
                    .help(format!("a comparison of vectors gives a mask: `{0}.any()` says whether any lane is set, `{0}.all()` whether every one is", parenthesized(&self.text(span))))),
            };
        }
        if ty.is_float() && op == Some(&Token::Tilde) {
            return Some(Diagnostic::error("`~` works on ints, not floats").label(span, "this is a float").help("to drop the fraction, write `int(x)`"));
        }
        if ty == Ty::U128 && op == Some(&Token::Minus) {
            return Some(
                Diagnostic::error("`-` doesn't work on a `u128`")
                    .label(span, "a `u128` has no negative numbers, and no type holds its numbers and their negatives")
                    .help(format!("for a negative number, make it an `i128` first: `-({} as i128)`", self.text(span))),
            );
        }
        if let Ty::Enum(name) = &ty {
            return Some(match op {
                Some(op @ (Token::Minus | Token::Tilde)) => Diagnostic::error(format!("`{}` doesn't work on an enum's value", op.symbol()))
                    .label(span, format!("this is `{name}`"))
                    .help(format!("for its number, write `{} as int`", parenthesized(&self.text(span)))),
                _ => Diagnostic::error(format!("a `{name}` isn't true or false"))
                    .label(span, "an enum's value")
                    .help(format!("compare it with one of its values: `{} == {name}::...`", self.text(span))),
            });
        }
        // (a queue: whether it has any values)
        if !ty.is_record() || matches!(op, None | Some(Token::Bang)) && self.types.queue_element(&ty).is_some() {
            return None;
        }
        // `-a` on a struct with that operator (see `operators`)
        if let Ty::Struct(s) = &ty
            && op == Some(&Token::Minus)
            && super::operators::method(&self.defs, s, &Token::Minus, true).is_some()
        {
            return None;
        }
        // `-m` and `~n` on new types made from numbers (and ints)
        if let Some(base) = self.types.newtype_base(&ty) {
            let made = format!("`{}` is made from `{}`", ty.name(), base.name());
            return match op {
                Some(Token::Minus) if base.is_number() => None,
                Some(Token::Tilde) if base.is_integer() => None,
                Some(op @ (Token::Minus | Token::Tilde)) => {
                    Some(Diagnostic::error(format!("`{}` doesn't work on `{}`", op.symbol(), ty.name())).label(span, made))
                }
                _ => Some(
                    Diagnostic::error(format!("a `{}` isn't true or false", ty.name()))
                        .label(span, made)
                        .help(format!("compare it (`{} > 0`), or test its value", self.text(span))),
                ),
            };
        }
        Some(match op {
            Some(Token::Minus) if self.types.free_negation(&ty).is_some() => return None,
            Some(Token::Minus) if matches!(ty, Ty::Struct(_)) => Diagnostic::error("`-` doesn't work on structs")
                .label(span, format!("this is `{}`", ty.name()))
                .help("to give a struct `-` alone, write its method: Python's `__neg__`, C++'s `operator-()`, or Rust's `impl Neg`"),
            Some(op @ (Token::Minus | Token::Tilde)) => {
                Diagnostic::error(format!("`{}` doesn't work on structs", op.symbol())).label(span, format!("this is `{}`", ty.name()))
            }
            _ => Diagnostic::error(format!("a `{}` isn't true or false", ty.name()))
                .label(span, "a struct")
                .help("compare it (`p == q`) or test a field (`p.x > 0`)"),
        })
    }

    /// `left op right` where a side is a new type (Go's `type Meters float`): both sides that type,
    /// or one a number written in the code, and an operator its base type has (`+` on numbers,
    /// `&` on ints, comparisons on anything).
    fn newtype_operator(&self, op: &Token, l: (&Ty, &Expr, Span, Option<Ty>), r: (&Ty, &Expr, Span, Option<Ty>)) -> Option<Diagnostic> {
        let ((lt, left, left_span, lbase), (rt, right, right_span, rbase)) = (l, r);
        let base = lbase.clone().or(rbase.clone()).unwrap();
        let newtype = if lbase.is_some() { lt } else { rt };
        let other_fits = |t: &Ty, e: &Expr| t == newtype || (is_constant(e) && base.is_number() && fits(&base, t, e));
        if !(other_fits(lt, left) && other_fits(rt, right)) {
            let (other, other_span) = if lt == newtype { (rt, right_span) } else { (lt, left_span) };
            return Some(
                Diagnostic::error(format!("can't mix `{}` and `{}`", newtype.name(), other.name()))
                    .label(other_span, format!("this is `{}`", other.name()))
                    .note(format!("`{}` is a type of its own, made from `{}`", newtype.name(), base.name()))
                    .help(format!("convert one of them: `{}(x)`, or `{}(x)` for a new type's value", newtype.name(), base.name())),
            );
        }
        let comparison = matches!(op, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual);
        let bits = matches!(op, Token::Shl | Token::Shr | Token::Ampersand | Token::Pipe | Token::Caret | Token::IntDiv);
        let works = comparison || (base.is_number() && (!bits || base.is_integer()));
        if works {
            return None;
        }
        let span = Span::new(left_span.start.min(right_span.start), left_span.end.max(right_span.end));
        Some(
            Diagnostic::error(format!("`{}` doesn't work on `{}`", op.symbol(), newtype.name()))
                .label(span, format!("`{}` is made from `{}`", newtype.name(), base.name())),
        )
    }

    /// `left op right` where a side is a struct or trait view: only `==` and `!=`, on two of the
    /// same type.
    fn record_operator(&self, op: &Token, (lt, left, left_span): (&Ty, &Expr, Span), (rt, right, right_span): (&Ty, &Expr, Span)) -> Option<Diagnostic> {
        let span = Span::new(left_span.start.min(right_span.start), left_span.end.max(right_span.end));
        // C's `a + 1`: an array is a pointer to its first value
        if matches!(op, Token::Plus | Token::Minus) && matches!(lt, Ty::Array(..)) && rt.is_integer() {
            return None;
        }
        // (and `p - a`: how far into the array `p` is)
        if *op == Token::Minus && (lt.is_ptr() || rt.is_ptr()) && lt.pointee() == rt.pointee() {
            return None;
        }
        let (lbase, rbase) = (self.types.newtype_base(lt), self.types.newtype_base(rt));
        if lbase.is_some() || rbase.is_some() {
            return self.newtype_operator(op, (lt, left, left_span, lbase), (rt, right, right_span, rbase));
        }
        // a free function of the operator (`fn __add__<A, B>(a: Matrix<A>, b: Matrix<B>)`)
        if self.types.operator_method(lt, rt, op).is_none() && self.types.free_operator(lt, rt, op).is_some() {
            return None;
        }
        // a struct's operator (see `operators`): the other side as its method takes it
        if let Some((method, function)) = self.types.operator_method(lt, rt, op) {
            let reflected = method.starts_with("__r") && !matches!(lt, Ty::Struct(_));
            let (other, other_span) = if reflected { (left, left_span) } else { (right, right_span) };
            let param = self.function_info.get(&function)?.params.get(1)?;
            let expected = self.var_type(param)?;
            // (Rust's `fn eq(&self, other: &V)`: the value's address is passed)
            if let Ty::Ptr(pointee) = &expected.ty
                && **pointee == self.types.of(other)
            {
                return None;
            }
            // a number, made the struct by its `__coerce__` (`z + 1`)
            let wanted = match &expected.ty {
                Ty::Ptr(t) => (**t).clone(),
                t => t.clone(),
            };
            if let Ty::Struct(s) = &wanted
                && super::operators::float_as_decimal(self.defs, other, s).is_some()
            {
                return None;
            }
            if let Ty::Struct(s) = &wanted
                && let Some(made) = self.coerces(s, &self.types.of(other), other_span)
            {
                return made.err();
            }
            // Java's and C#'s `n + " "`: as with a number, a string is made of it first
            if self.types.of(other) == Ty::Str && wanted != Ty::Str {
                return self.string_operator(op, (lt, left_span), (rt, right_span));
            }
            return self.mismatch(&expected.ty, other, other_span).map(|e| e.secondary(expected.span, format!("`{}` takes this", super::operators::shown(&method))));
        }
        match op {
            Token::EqualEqual | Token::BangEqual if lt == rt || *lt == Ty::Unknown || *rt == Ty::Unknown => None,
            // two tuples of the same types: in order, value by value (see `Lowering::tuple_order`)
            Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual if lt == rt && self.orderable(lt) => None,
            Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual if lt == rt && super::tuples::size_of(lt).is_some() => Some(
                Diagnostic::error(format!("`{}` doesn't order `{}`", op.symbol(), super::tuples::shown(&lt.name())))
                    .label(span, "a tuple with a value that has no order")
                    .note("tuples are ordered by their first values, then their second, ...: of numbers, characters, bools, strings and tuples of those"),
            ),
            // (a list and an array of the same values, compared value by value: see `maps::brackets`)
            Token::EqualEqual | Token::BangEqual
                if [(&lt, &rt), (&rt, &lt)].iter().any(|(l, a)| self.types.list_element(l).is_some_and(|e| a.array().is_some_and(|(element, _)| element == e))) =>
            {
                None
            }
            Token::EqualEqual | Token::BangEqual => Some(
                Diagnostic::error(format!("can't compare `{}` with `{}`", lt.name(), rt.name()))
                    .label(left_span, format!("`{}`", lt.name()))
                    .label(right_span, format!("`{}`", rt.name())),
            ),
            // two arrays of one type of value put together (Python's `a + b`): a list of both's
            // values (see `arrays.sf`)
            Token::Plus if lt.array().zip(rt.array()).is_some_and(|((a, _), (b, _))| a == b && a != Ty::Unknown) => None,
            _ if lt.array().is_some() || rt.array().is_some() => Some(
                Diagnostic::error(format!("`{}` doesn't work on arrays", op.symbol()))
                    .label(span, "on an array")
                    .note("arrays can be compared with `==` and `!=`, which compare each value"),
            ),
            _ => {
                let error = Diagnostic::error(format!("`{}` doesn't work on structs", op.symbol())).label(span, "on a struct");
                let python = super::operators::python_name(op);
                let rust_trait = super::operators::trait_name(op);
                let rust_method = rust_trait.map(|t| t.to_lowercase());
                // a number on the left: the struct on the right needs Python's reflected method
                if let (false, Ty::Struct(s), Some(python)) = (matches!(lt, Ty::Struct(_)), rt, python.filter(|_| rust_trait != Some("PartialOrd"))) {
                    return Some(error.help(format!("with `{}` on the left, `{}` calls `{s}`'s `__r{}`: write that method", lt.name(), op.symbol(), &python[2..])));
                }
                // Rust's method, written outside an `impl` of the operator's trait
                if let (Ty::Struct(s), Some(t), Some(m)) = (lt, rust_trait, &rust_method)
                    && self.defs.methods.has(s, &m)
                {
                    return Some(
                        error
                            .note(format!("`{s}` has a method `{m}`, but it is `{}` only in an `impl {t} for {s}`", op.symbol()))
                            .help(format!("write `impl {t} for {s} {{ type Output = {s}; fn {m}(self, other: {s}) -> {s} {{ ... }} }}`")),
                    );
                }
                let error = error.note("structs can be compared with `==` and `!=`, which compare each field");
                Some(match (python, rust_trait) {
                    (Some(python), Some(t)) => error.help(format!("to give a struct `{0}`, write its method: Python's `{python}`, C++'s `operator{0}`, or Rust's `impl {t}`", op.symbol())),
                    (Some(python), None) => error.help(format!("to give a struct `{}`, write its method: Python's `{python}`", op.symbol())),
                    _ => error,
                })
            }
        }
    }
}

/// What struct `strukt` lacks to fit trait `interface` (nothing if it fits): each field the trait
/// lists, of the same type, and each method (unless the trait has a default one), taking and
/// returning the same types.
pub(crate) fn fit_problems(defs: &Defs, types: &Types, strukt: &str, interface: &str) -> Vec<Name> {
    let (Some(s), Some(t)) = (defs.strukt(strukt), defs.trait_def(interface)) else { return Vec::new() };
    let mut problems = Vec::new();
    for f in &t.fields {
        match s.fields.iter().find(|g| g.name == f.name) {
            None => problems.push(format!("`{strukt}` has no field `{}`", f.name)),
            Some(g) if g.ty != f.ty => {
                problems.push(format!("`{strukt}.{}` is `{}`, but `{interface}` needs `{}`", f.name, g.ty.name(), f.ty.name()))
            }
            _ => {}
        }
    }
    for sig in &t.methods {
        let Some(m) = defs.method(strukt, &sig.name) else {
            if sig.default.is_none() {
                problems.push(format!("`{strukt}` has no method `{}`", sig.name));
            }
            continue;
        };
        if !m.receiver {
            problems.push(format!("`{strukt}::{}` doesn't take `self`", sig.name));
            continue;
        }
        let params = types.param_types(&m.function).unwrap_or_default();
        let params = params.get(1..).unwrap_or_default();
        let wanted: Vec<Ty> = sig.params.iter().map(|(_, t)| Ty::from_declared(t)).collect();
        let returns = types.returns(&m.function);
        if params.len() != wanted.len() {
            problems.push(format!(
                "`{strukt}.{}` takes {}, but `{interface}` needs {}",
                sig.name,
                count(params.len(), "value"),
                count(wanted.len(), "value")
            ));
        } else if let Some((have, want)) = params.iter().zip(&wanted).find(|(h, w)| !same_type(&h.resolved(), &w.resolved())) {
            problems.push(format!("`{strukt}.{}` takes a `{}` where `{interface}` has a `{}`", sig.name, have.name(), want.name()));
        } else if !same_type(&returns.resolved(), &Ty::from_declared(&sig.returns).resolved()) {
            problems.push(format!(
                "`{strukt}.{}` returns `{}`, but `{interface}` needs `{}`",
                sig.name,
                returns.name(),
                sig.returns.name()
            ));
        }
    }
    problems.into_iter().map(Name::from).collect()
}

/// Arrays.
impl Checker<'_> {
    /// `base[index]` with a constant index: in range if `base` is an array.
    fn bound(&self, base: &Expr, index: &Expr, span: Span) -> Option<Diagnostic> {
        let Ty::Array(_, len) = self.types.of(base) else { return None };
        let k = int_constant(index)?;
        (k < 0 || k >= len as i64).then(|| {
            Diagnostic::error(format!("index {k} is out of range for an array of {len}"))
                .label(span, "out of range")
                .note(format!("its indexes are 0 to {}", len - 1))
        })
    }

    /// An array literal: its values have one type (the one written, in Go's `[3]int{...}`).
    fn array_literal(&self, elems: &[(Expr, Span)], elem: Option<&Type>, span: Span) -> Option<Diagnostic> {
        if let Some(elem) = elem {
            let want = Ty::from_declared(elem);
            for (value, at) in elems {
                if let Some(error) = self.mismatch(&want, value, *at) {
                    self.more.borrow_mut().push(error);
                }
            }
            return None;
        }
        let all = elems.iter().fold(Ty::Unknown, |all, (e, _)| self.types.common(&all, &self.types.of(e)));
        let (first, first_span) = elems.first()?;
        // (values of classes made from the one they all are fit too)
        let fits_all = |ty: &Ty, value: &Expr| fits(&all, ty, value) || matches!((&all, ty), (Ty::Struct(c), Ty::Struct(d)) if self.defs.is_made_from(d, c));
        for (value, at) in &elems[1..] {
            let ty = self.types.of(value);
            if !fits_all(&ty, value) || !fits_all(&self.types.of(first), first) {
                let _ = span;
                return Some(
                    Diagnostic::error("an array's values have one type")
                        .label(*at, format!("this is `{}`", ty.name()))
                        .secondary(*first_span, format!("the first is `{}`", self.types.of(first).name())),
                );
            }
        }
        None
    }

    /// `for x in value`: an array.
    fn iterate(&self, value: &Expr, span: Span) -> Option<Diagnostic> {
        let ty = self.types.of(value);
        // (a string: each of its characters)
        // (a channel: each value received, until it's closed and empty)
        // (a map: each of its keys, in the order they were added)
        // (a matrix: each of its rows; a vector: each of its values)
        if ty.array().is_some() || ty == Ty::Unknown || ty == Ty::Str || self.types.list_element(&ty).is_some() || self.types.map_types(&ty).is_some() || self.types.set_element(&ty).is_some() || self.types.queue_element(&ty).is_some() || self.types.channel_element(&ty).is_some() || super::matrices::kind(&ty).is_some() {
            return None;
        }
        let error = Diagnostic::error(format!("can't loop through a `{}`", ty.name())).label(span, "not an array, a list, a map, a string, a channel or a range");
        Some(if ty.is_ptr() {
            error
                .note("a pointer doesn't know how many values it points to")
                .help("go through the indexes: `for i in 0..n { ... p[i] ... }`")
        } else {
            error.help(format!("for a range, write `for i in 0..{}`", self.text(span)))
        })
    }
}

impl MethodTarget<'_> {
    fn is_found(&self) -> bool {
        !matches!(self, MethodTarget::Missing)
    }
}

/// Whether types `a` and `b` are the same, as far as they're known.
fn same_type(a: &Ty, b: &Ty) -> bool {
    match (a, b) {
        (Ty::Unknown, _) | (_, Ty::Unknown) => true,
        (Ty::Ptr(x), Ty::Ptr(y)) => same_type(x, y),
        _ => a == b,
    }
}

/// `n` things: "1 value", "2 values".
fn count(n: usize, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}

/// "1 was given", "2 were given".
fn given(n: usize) -> String {
    if n == 1 { "1 was given".to_string() } else { format!("{n} were given") }
}

/// Names as a list: "`x`", "`x` and `y`", "`x`, `y` and `z`".
fn list(names: &[Name]) -> String {
    let quoted: Vec<Name> = names.iter().map(|n| format!("`{n}`")).map(Name::from).collect();
    match quoted.split_last() {
        None => String::new(),
        Some((last, [])) => last.to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    }
}
