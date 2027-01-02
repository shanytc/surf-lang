//! Structs and traits turned into what the code generators already know: stack bytes, pointers,
//! calls and generated functions.
//!
//! - A struct (or trait view) is kept in memory, and a value of that type is its address: a local
//!   is an area of the stack (`Type::Array` of bytes), zeroed where it's declared; a field is a
//!   load or store at the field's offset; copying one (`q = p`) calls `__sf_copy`.
//! - A function taking a struct gets the address of a copy the caller makes (a method gets the
//!   struct itself as `self`); one returning a struct gets the address to write it to as an extra,
//!   last parameter, and returns it.
//! - `Point { x: 1 }` (and the other ways of writing one) calls a generated function that zeroes
//!   a temporary area and sets the fields given; `Point(...)` calls the constructor if there is one.
//! - A trait view is two values: where the struct is, and which struct it is (its number, see
//!   `Defs::struct_id`). Calling a trait's method calls a generated function that compares the
//!   number with each struct fitting the trait and calls that struct's method (or the trait's
//!   default one); a trait's field is found the same way.
//! - `p == q` calls a generated function comparing each field; `print(p)` shows each field, as
//!   Rust's `{:?}` does: `Point { x: 1, y: 2 }`.
//! - A new type (Go's `type Meters float`) is a struct with one field holding its value:
//!   arithmetic, comparisons and conversions work on that value (the result of arithmetic is a
//!   new one), a number written in the code becomes one, and `print` shows the value.
//!
//! Layouts are C's: each field at the next offset that's a multiple of its alignment (its size;
//! a `float` is 8-byte aligned on every target), the struct's size a multiple of its largest
//! alignment. A trait view is a pointer, then the struct's number (an int).

mod narrow;

use crate::fast::{HashMap, HashSet};

use super::known::Copies;
use super::format::{self, Hole, Piece};
use super::strings::{self, Gives, Takes, TextMethod};
use super::structs::{self, Defs, EnumDef, CONSTRUCTOR, DESTRUCTOR, ENUM_TAG};
use super::parser::GLOBALS_FUNCTION;
use super::typecheck::fit_problems;
use super::names::{Name, kept};
use super::types::{big_literal, bits_literal, c_double_function, int_literal, MethodTarget, Ty, Types};
use super::{Data, Expr, Heap, IRNode, Literal, Local, Part, PrintArg, Token, Type};
use crate::shared::VAR_NAME_EXTENSION;

/// Function name -> (parameters, return type).
pub type Functions = HashMap<Name, (Vec<(Name, Type)>, Type)>;

/// The runtime's functions this uses (see `runtime.sf`).
pub const COPY: &str = "__sf_copy";
/// The runtime's functions that keep a piped value in a variable (see `Lower::bind`).
const KEEP_INT: &str = "__sf_keep_int";
const KEEP_BYTE: &str = "__sf_keep_byte";
const KEEP_FLOAT: &str = "__sf_keep_float";
const KEEP_F32: &str = "__sf_keep_f32";
const KEEP_ADDRESS: &str = "__sf_keep_address";
pub const ZERO: &str = "__sf_zero";
const VIEW: &str = "__sf_view";
const VIEW_EQUAL: &str = "__sf_view_eq";
/// Checks an index is in range for an array, while the program runs.
pub const INDEX: &str = "__sf_index";
/// `__sf_nonnull(p, at)`: pointer `p`, checked not to be null while the program runs (the code
/// generators make the check in place when optimizing, as they do an index's).
pub const NONNULL: &str = "__sf_nonnull";
/// `__sf_call(sizeof(result), f, args...)`: a call through a function value `f`, the address of
/// an object that starts with the address of its code. The code is called with `f` itself as
/// its first argument, then `args`; what it gives is a `result`. Made by the code generators.
pub const CALL: &str = "__sf_call";
/// `__sf_call_code(sizeof(result), code, args...)`: a call of the function whose code is at address `code`, as C's
/// function pointers are: it's given `args` alone. Made by the code generators.
pub const CALL_CODE: &str = "__sf_call_code";
/// `__sf_fn_address("name")`: the address of function `name`'s code. Made by the code generators.
pub const FN_ADDRESS: &str = "__sf_fn_address";
/// What a program with pointers to bytes has a function named (see `Defs::raw_bytes`).
pub const RAW_BYTES: &str = "__sf_raw_bytes";
/// What a program has a function named, and then a global's name, for each that starts with constants and never changes.
pub const FIXED: &str = "__sf_fixed ";
/// `__sf_new(size)`: room for a struct on the heap (`new`)
const NEW: &str = "__sf_new";
/// `delete p` as the parser writes it: a call of this
pub const DELETE: &str = "__sf_delete";
/// `__sf_stamp(at, id)`: write which class the value at `at` is (see `Defs::is_polymorphic`)
const STAMP: &str = "__sf_stamp";
/// `__sf_class_view(dst, data)`: a view of the class value at `data`, of the class it says it is
const CLASS_VIEW: &str = "__sf_class_view";
/// The bytes a class value's number (which class it is) takes, at its start
const CLASS_HEADER: i64 = 4;
/// The runtime's functions for strings (see `strings.sf`): one more place holds a string, one
/// fewer, the same for one kept in memory, a new value put in a place, a string made along the
/// way kept in one of the function's hidden places, and those let go of when the function ends.
const STR_RETAIN: &str = strings::RETAIN;
const STR_RELEASE: &str = "__sf_str_release";
const STR_KEEP: &str = "__sf_str_keep";
const STR_DROP: &str = "__sf_str_drop";
const STR_SET: &str = "__sf_str_set";
const STR_HOLD: &str = "__sf_str_hold";
const STR_RELEASE_ALL: &str = "__sf_str_release_all";
/// A string's bytes for C to read (the empty string's are a 0, though it may have no address)
const STR_TEXT: &str = "__sf_str_c";
/// How many bytes a short string holds, on a 64-bit target (see `strings.sf`).
const SHORT: usize = 7;
/// The bytes before a string's own: who holds it, its sizes (see `strings.sf`)
const STR_HEADER: usize = 12;
/// The same before a list, a lambda's object or a shared variable (see `__sf_fn_new` in `strings.sf`).
const OBJECT_HEADER: usize = 24;

/// Whether the program's `new` can have its memory from the small blocks strings and lists are kept
/// in (see `__sf_block` in `strings.sf`): all of it given back with `delete`, through a pointer to
/// the struct made. (C's `free` of a `new`, or a `delete` of a `malloc`, works too: a program that
/// names any of these itself gets each `new` from the system's heap, and so does one that sees a
/// struct as another through a pointer.)
fn new_in_blocks(nodes: &[IRNode], types: &Types, defs: &Defs) -> bool {
    if defs.c_heap {
        return false;
    }
    // (few functions free anything or cast to a pointer: the others have nothing to work types out for)
    let asks = |node: &&IRNode| {
        // (the runtime's own functions; a method's name starts as theirs do)
        if matches!(node, IRNode::Function { name, .. } if super::runtime::is_runtime(name) && super::structs::method_parts(name).is_none()) {
            return false;
        }
        let asked = std::cell::Cell::new(false);
        super::optimize::visit(
            std::slice::from_ref(*node),
            &mut |n| asked.set(asked.get() || matches!(n, IRNode::Call { name, .. } if name == DELETE)),
            &mut |e| asked.set(asked.get() || matches!(e, Expr::Cast { ty: Type::Pointer(_), .. })),
        );
        asked.get()
    };
    let pointed = |ty: &Ty| match ty {
        Ty::Ptr(inner) => match &**inner {
            Ty::Struct(s) => Some(s.clone()),
            _ => None,
        },
        _ => None,
    };
    let mut fine = true;
    for node in crate::fast::parts(nodes, |part| part.iter().filter(asks).collect::<Vec<_>>()).into_iter().flatten() {
        let one = std::slice::from_ref(node);
        super::operators::each_expr(one, &mut |e| {
            if let Expr::Cast { ty, expr } = e
                && let (Some(to), Some(from)) = (pointed(&Ty::from_declared(ty)), pointed(&types.of(expr)))
            {
                fine &= to == from || defs.is_polymorphic(&to) || defs.is_polymorphic(&from);
            }
        });
        each_statement(one, &mut |n| {
            if let IRNode::Call { name, args } = n {
                fine &= name != DELETE || args.first().is_some_and(|p| pointed(&types.of(p)).is_some());
            }
        });
    }
    fine
}

/// `f` of each statement in `nodes`, those inside others too.
fn each_statement(nodes: &[IRNode], f: &mut impl FnMut(&IRNode)) {
    for node in nodes {
        f(node);
        match node {
            IRNode::Function { body, .. } => each_statement(body, f),
            IRNode::If { then_branch, else_branch, .. } => {
                each_statement(then_branch, f);
                if let Some(other) = else_branch {
                    each_statement(other, f);
                }
            }
            IRNode::Loop { body, step, .. } => {
                each_statement(body, f);
                each_statement(step, f);
            }
            _ => {}
        }
    }
}

/// The bodies of the runtime's functions in `nodes` (those written in its source) taken out, and these by their
/// functions' names: see `runtime_back`.
fn runtime_aside(mut nodes: Vec<IRNode>) -> (Vec<IRNode>, HashMap<Name, Vec<IRNode>>) {
    let mut aside = HashMap::default();
    for node in &mut nodes {
        if let IRNode::Function { name, body, .. } = node
            && super::runtime::written(name)
        {
            aside.insert(name.clone(), std::mem::take(body));
        }
    }
    (nodes, aside)
}

/// `nodes` with the bodies `runtime_aside` took out where they were.
fn runtime_back(mut nodes: Vec<IRNode>, mut aside: HashMap<Name, Vec<IRNode>>) -> Vec<IRNode> {
    for node in &mut nodes {
        if let IRNode::Function { name, body, .. } = node
            && let Some(own) = aside.remove(name)
        {
            *body = own;
        }
    }
    nodes
}

/// How many statements of its own a program has that's too big for the runtime's functions made ahead (see `ready`): about
/// as many come to the assembly that `toolchain::is_big` is asked of. (Not how many functions: a library's small ones are
/// many, and most of them go in place of their calls.)
const BIG: usize = 8000;

/// A function's name, what it takes and what it gives.
type Signature = (Name, (Vec<(Name, Type)>, Type));

/// The functions of the libraries' made ahead that lowered program `out` comes to call, put where they were left out, or
/// added: with their own bodies, or with what stands for them (see `ready::Function::node`). The others, which nothing calls,
/// stay as they are. What's said of the numbers those added take is added to `wide` (see `by_value::written`).
fn put_ahead(out: &mut Vec<IRNode>, wide: &mut Vec<Signature>) {
    let mut places: HashMap<Name, usize> = HashMap::default();
    let mut todo: Vec<Name> = Vec::new();
    for (i, node) in out.iter().enumerate() {
        let IRNode::Function { name, body, .. } = node else { continue };
        if super::optimize::called_without(body).is_none() {
            super::optimize::names(body, &mut |name| {
                if name.starts_with("__sf_") || super::libraries::function(name) {
                    todo.push(name.into());
                }
            });
        }
        if super::optimize::called_without(body).is_some() && !super::runtime::is_stub(body) {
            places.insert(name.clone(), i);
        }
    }
    let known: HashSet<Name> = out.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.clone()) } else { None }).collect();
    let mut done: HashSet<Name> = HashSet::default();
    while let Some(name) = todo.pop() {
        if !done.insert(name.clone()) || (known.contains(&name) || super::runtime::written(&name)) && !places.contains_key(&name) {
            continue;
        }
        let Some(ready) = crate::ready::library(&name) else { continue };
        match places.get(&name) {
            Some(place) => out[*place] = ready.node(),
            None => {
                out.push(ready.node());
                wide.extend(ready.wide());
            }
        }
        if ready.is_own() {
            todo.extend(ready.needs().map(str::to_string).map(Name::from));
        }
    }
}

/// Which of the numbers function `name` takes (`params`) and gives are 64 bits, said of it if one is (see `by_value`).
fn wide_signature(name: &str, params: impl Iterator<Item = (Name, Ty)>, returns: Ty) -> Option<Signature> {
    let kind = |ty: Ty| if matches!(ty, Ty::I64 | Ty::U64) { ty.declared() } else { Type::Void };
    let given: Vec<(Name, Type)> = params.map(|(p, ty)| (p, kind(ty))).collect();
    let gives = kind(returns);
    (gives != Type::Void || given.iter().any(|(_, ty)| *ty != Type::Void)).then(|| (super::by_value::written(name).into(), (given, gives)))
}

/// Function `head` of the runtime's, without its body, as `Lowering::function` makes it: a number of 64 bits or more is
/// where it's written, and one it gives is written where its last parameter says.
fn lowered_head(head: &mut IRNode) {
    let IRNode::Function { params, return_type, .. } = head else { return };
    let lowered = |ty: &Type| if Ty::from_declared(ty).in_memory() { pointer_to(stored(ty)) } else { stored(ty) };
    params.iter_mut().for_each(|(_, ty)| *ty = lowered(ty));
    let gives = lowered(return_type);
    if Ty::from_declared(return_type).in_memory() {
        params.push(("__sf_ret".into(), gives.clone()));
    }
    *return_type = gives;
}

/// Whether program `out` is too big for the runtime's functions made ahead (see `BIG`).
pub fn is_big(out: &[IRNode]) -> bool {
    let statements = crate::fast::parts(out, |part| {
        let mut statements = 0;
        for node in part.iter().filter(|n| matches!(n, IRNode::Function { name, .. } if !super::runtime::written(name))) {
            each_statement(std::slice::from_ref(node), &mut |_| statements += 1);
        }
        statements
    });
    statements.into_iter().sum::<usize>() > BIG
}

/// The runtime's functions that lowered program `out` comes to call, where they're without their bodies (see
/// `runtime::heads`), read and lowered on their own: their types are all written, so what the program does changes
/// nothing in them. Gives what's said of what they print (see `small_c::Printed`).
fn write_runtime(out: &mut Vec<IRNode>, wide: &mut Vec<Signature>, defs: &Defs, pointer: i64, small: bool, copies: Copies) -> Vec<Name> {
    use super::runtime;
    // (another thread may have what's the first one's to free: every function of it is made for the program. And a big
    // program is built again from what's left of it, which has all its functions)
    // (those of the libraries' left out for the ones made ahead; a program with a function of its own by such a name keeps to that)
    let ahead = |n: &IRNode| match n {
        IRNode::Function { body, .. } => super::optimize::called_without(body) == Some(super::generics::AHEAD),
        _ => false,
    };
    let any = crate::ready::is_used() && out.iter().any(ahead);
    let own = |n: &IRNode| match n {
        IRNode::Function { name, body, .. } if super::optimize::called_without(body).is_none() && crate::ready::library(name).is_some() => Some(name.clone()),
        _ => None,
    };
    let own = if any { out.iter().find_map(own) } else { None };
    if crate::ready::is_used() && (own.is_some() || super::threads::starts_threads(out) || is_big(out)) {
        crate::fast::done(&format!("made without the functions made ahead {}", own.unwrap_or_default()));
        crate::ready::stop();
        if any {
            crate::ready::miss();
            return Vec::new();
        }
    }
    if any {
        put_ahead(out, wide);
    }
    // (C has no checks: what's known of its loops is known only once they're gone)
    if defs.c {
        super::optimize::remove_checks(out);
        crate::fast::done("lowering: checks left out");
    }
    let mut wanted = super::optimize::wanted_of_runtime(out, pointer);
    crate::fast::done("lowering: what's called of the runtime");
    // (those not in it yet put where they belong)
    if let Some((at, math)) = out.iter().enumerate().find_map(|(i, n)| Some((i, runtime::is_place(n)?))) {
        let mut heads: Vec<IRNode> = runtime::functions(math).filter(|(name, _)| wanted.contains(name)).map(|(name, fact)| fact.head(name)).collect();
        if pointer == 8 {
            wide.extend(heads.iter().filter_map(|n| if let IRNode::Function { name, params, return_type, .. } = n { wide_signature(name, params.iter().map(|(p, ty)| (*p, Ty::from_declared(ty))), Ty::from_declared(return_type)) } else { None }));
        }
        heads.iter_mut().for_each(lowered_head);
        out.splice(at..at, heads);
    }
    // (a program built again has the code of some already)
    if !crate::incremental::roots().is_empty() {
        wanted.retain(|name| !crate::incremental::is_saved(name));
    }
    if crate::ready::is_used() {
        for node in out.iter_mut() {
            let IRNode::Function { name, params, body, .. } = node else { continue };
            if !runtime::is_stub(body) || !wanted.contains(name.as_str()) {
                continue;
            }
            // (its code's made ahead; or it's lowered)
            if let Some(ready) = crate::ready::get(name).filter(|ready| !ready.placed) {
                wanted.remove(name.as_str());
                *body = ready.stand_in(params);
            } else if let Some(lowered) = crate::ready::body(name) {
                wanted.remove(name.as_str());
                *node = lowered;
            }
        }
    }
    if wanted.is_empty() {
        return Vec::new();
    }
    let math = wanted.iter().any(|name| runtime::fact(name).is_some_and(|f| f.math));
    crate::fast::done("lowering: the runtime's functions called");
    let (mut nodes, mut signatures, _) = super::parser::Parser::runtime(&runtime::text_of(math, |name| wanted.contains(name)), true);
    // (those it has the code of already, that these call: see `incremental::is_saved`)
    let called: HashSet<&str> = wanted.iter().filter_map(|name| runtime::fact(name)).flat_map(|f| f.calls(pointer)).filter(|name| !wanted.contains(name)).collect();
    for name in called {
        if let Some(head @ IRNode::Function { params, return_type, .. }) = &runtime::fact(name).map(|f| f.head(name)) {
            signatures.insert(name.into(), (params.clone(), return_type.clone()));
            nodes.push(head.clone());
        }
    }
    crate::fast::done("lowering: those read");
    let own = Defs { windows: defs.windows, vectors: Some(runtime::VECTORS), ..Defs::default() };
    let (mut written, functions) = crate::incremental::aside(|| lower_nodes(nodes, &signatures, &own, pointer, small, false, copies, false));
    if super::threads::starts_threads(out) {
        super::threads::counting_atomic(&mut written);
    }
    let mut bodies: HashMap<Name, IRNode> = HashMap::default();
    for node in written {
        if let IRNode::Function { name, .. } = &node
            && wanted.contains(name.as_str())
        {
            bodies.insert(name.clone(), node);
        }
    }
    for node in out.iter_mut() {
        if let IRNode::Function { name, body, .. } = node
            && runtime::is_stub(body)
            && let Some(written) = bodies.remove(name)
        {
            *node = written;
        }
    }
    if crate::ready::making() {
        crate::ready::runtime_lowered(out.iter().filter(|n| matches!(n, IRNode::Function { name, .. } if wanted.contains(name.as_str()))));
    }
    crate::fast::done("lowering: those lowered");
    [crate::small_c::UNKNOWN_FORMAT, crate::small_c::FLOATS].iter().filter(|name| functions.contains_key(**name)).map(|name| name.to_string()).map(Name::from).collect()
}

/// Lower the structs and traits of program `nodes` (with structs and traits `defs`) for a target
/// whose pointers take `pointer` bytes; returns the program and its functions' signatures.
pub fn lower(nodes: Vec<IRNode>, functions: &Functions, defs: &Defs, pointer: i64, small: bool, leave: bool, copies: Copies) -> (Vec<IRNode>, Functions) {
    lower_nodes(nodes, functions, defs, pointer, small, leave, copies, true)
}

/// `lower`; the runtime's functions `nodes` calls are given their bodies if it's a `program`.
#[allow(clippy::too_many_arguments)]
fn lower_nodes(nodes: Vec<IRNode>, functions: &Functions, defs: &Defs, pointer: i64, small: bool, leave: bool, copies: Copies, program: bool) -> (Vec<IRNode>, Functions) {
    let printed = crate::small_c::Printed::default();
    // (vectors are arrays from here on, see `vectors`)
    // (and a struct's operators calls of their methods, see `operators`)
    // (a loop through a channel receives its values, see `threads`)
    // (the runtime's own functions have none of what the steps up to the vectors look for, whose types say what
    // they take and give: put aside, as working out what's in them again for each step takes longer than the
    // program's own)
    let (nodes, aside) = runtime_aside(nodes);
    let mut known = super::types::Known::default();
    // (a program in C has none of these either: no channels, maps, lists, texts that are Surf's, structs with operators or
    // lambdas, and its arrays of numbers written in the code are data as they're read)
    let of_c = defs.c;
    let nodes = if of_c { nodes } else { super::threads::channel_loops(nodes, defs, &mut known) };
    crate::fast::done("lowering: channels");
    // (a matrix's `m[i, j]` and a vector's `v[i]` calls of their methods, see `matrices`)
    let (nodes, matrices) = if of_c { (nodes, Default::default()) } else { super::matrices::brackets(nodes, defs, &mut known) };
    // (a map's `m[k]` a call of its method, see `maps`)
    let nodes = if of_c { nodes } else { super::maps::brackets(nodes, defs, &mut known) };
    // (a loop through a variable nothing changes goes through it, not a copy)
    let nodes = if of_c { nodes } else { loop_views(nodes, &matrices.shared) };
    // (an array of numbers or tuples written in the code that's only read: the program's data)
    let nodes = if of_c { nodes } else { constant_arrays(nodes) };
    crate::fast::done("lowering: brackets, views, constant arrays");
    // (a string variable a loop's rounds each start empty kept from round to round, see `strings`)
    let nodes = if of_c { nodes } else { super::strings::reused(nodes, defs, &mut known) };
    // (a loop through a text's words, lines or parts makes each as it's come to, see `strings`)
    let nodes = if of_c { nodes } else { super::strings::part_loops(nodes) };
    crate::fast::done("lowering: strings");
    let nodes = runtime_back(super::operators::expand(nodes, defs, &mut known), aside);
    let (nodes, mut functions, mut defs) = super::vectors::expand(nodes, functions, defs, &mut known);
    crate::fast::done("lowering: operators, vectors");
    // (a loop's rows of a matrix are new vectors, its own: see `matrices::Brackets::rows`)
    if !matrices.rows.is_empty() {
        defs.to_mut().borrowed.retain(|v| !matrices.rows.contains(v));
    }
    // (a variable shared by a function and its lambdas lives in a cell from here on)
    let nodes = if of_c { nodes } else { super::cells::share(nodes, &defs, &mut known) };
    crate::fast::done("lowering: cells");
    // (a function given a lambda calls that itself, in a copy of its own)
    let mut nodes = super::known::copies(nodes, &mut functions, &mut defs, copies);
    crate::fast::done("lowering: copies for functions");
    let (functions, defs) = (&*functions, &*defs);
    let types = known.last(&nodes, defs);
    crate::fast::done("lowering: types found");
    crate::incremental::settle_types(&nodes, &types);
    crate::fast::done("lowering: types kept");
    // (how the program's sets are made, see `sets.sf`'s `made`)
    let mut set_ways = [true, false, false, false];
    let mut made_collection = false;
    // (and each function made of a lambda, with the variables the lambda captured: what `#closure(...)` lists
    // after the function's name)
    let mut closures: HashMap<Name, Vec<Name>> = HashMap::default();
    let ways = crate::fast::parts(if of_c { &[] } else { &nodes }, |part| {
        let mut set_ways = [false; 4];
        let mut made_collection = false;
        let mut closures = Vec::new();
        super::operators::each_expr(part, &mut |e| {
            if let Expr::Call { name, args } = e
                && name == structs::CLOSURE
                && let Some(Expr::Literal(Literal::String(function))) = args.first()
            {
                let captured = args[1..].iter().filter_map(|a| if let Expr::Variable(v) = a { Some(v.clone()) } else { None }).collect();
                closures.push((function.clone(), captured));
            }
            let how = match e {
                Expr::Method { method, args, .. } if method == "__made__" => args.first(),
                // (Java's `new HashSet<Integer>()`: `Set<int>::made_new(2)`)
                Expr::Call { name, args } if name.ends_with("made_new") || name.ends_with("made_from") => args.first(),
                _ => None,
            };
            if let Some(Expr::Literal(Literal::Int(how))) = how
                && (1..4).contains(how)
            {
                set_ways[*how as usize] = true;
            }
            if matches!(e, Expr::Method { method, .. } if method == "__made__") && matches!(how, Some(Expr::Literal(Literal::Int(5 | 6)))) {
                made_collection = true;
            }
        });
        (set_ways, made_collection, closures)
    });
    for (ways, collection, found) in ways {
        closures.extend(found);
        (0..4).for_each(|way| set_ways[way] |= ways[way]);
        made_collection |= collection;
    }
    // (whether the program makes Python's `collections`, which print as Python's: see `maps.sf`)
    // (or a `defaultdict` or an `OrderedDict`, made by `#map(#made, n)`: see `maps::MADE`)
    let collections = makes_collections(&nodes) || made_collection;
    let small_blocks = new_in_blocks(&nodes, &types, defs);
    // (a program built again: what's so in all of it, see `incremental`)
    let bits = set_ways.iter().chain([&collections, &!small_blocks]).enumerate().map(|(i, on)| u64::from(*on) << i).sum();
    let bits = crate::incremental::settle_bits("made", bits);
    let set_ways: [bool; 4] = std::array::from_fn(|i| bits >> i & 1 != 0);
    let (collections, small_blocks) = (bits >> 4 & 1 != 0, bits >> 5 & 1 == 0);
    crate::fast::done("lowering: types");
    let mut l = Lowering {
        defs,
        printed: &printed,
        set_ways,
        collections,
        small_blocks,
        leave,
        small,
        types: &types,
        pointer,
        layouts: HashMap::default(),
        generated: Vec::new(),
        made: HashSet::default(),
        literals: HashMap::default(),
        fitting: HashMap::default(),
        array_functions: HashMap::default(),
        by_value: HashSet::default(),
        func: String::new().into(),
        temps: Vec::new(),
        pointer_params: HashSet::default(),
        sret: None,
        in_place: None,
        returns: Ty::Void,
        drop_scopes: Vec::new(),
        flags: HashMap::default(),
        before: Vec::new(),
        after: Vec::new(),
        consuming: false,
        last_temp: None,
        holds: 0,
        hold_count: 0,
        texts: HashMap::default(),
        shorts: HashMap::default(),
        text_data: Vec::new(),
        function_values: Vec::new(),
        c_lambdas: Vec::new(),
        list_wanted: None,
        closures,
        deferred: HashMap::default(),
        unset: HashSet::default(),
        ahead: false,
        filled: HashSet::default(),
        globals: nodes.iter().filter_map(|n| match n { IRNode::VarDecl(locals) => Some(locals.iter().map(|l| l.name.clone())), _ => None }).flatten().collect(),
        global_order: nodes.iter().filter_map(|n| match n { IRNode::VarDecl(locals) => Some(locals.iter().map(|l| l.name.clone())), _ => None }).flatten().collect(),
        borrowing: false,
        empty_first: Vec::new(),
        here: String::new().into(),
        nonnull: HashSet::default(),
        addressed: HashSet::default(),
        lone_return: false,
        lends: HashMap::default(),
        self_readers: HashSet::default(),
        still: HashSet::default(),
        fresh: HashSet::default(),
        // (C's loops see nothing in lists, and its functions may keep what they're given)
        loans: std::sync::Arc::new(if of_c { Default::default() } else { super::loop_loans::loans(&nodes, &types, defs) }),
        keeps: crate::incremental::settle_flag("pointers kept", of_c || super::last_use::keeps(&nodes, &types, defs)),
    };
    crate::fast::done("lowering: loans");
    (l.lends, l.self_readers) = super::lending::lent(&nodes, &types, defs, &l.closures);
    crate::fast::done("lowering: what's lent");
    l.lends = crate::incremental::settle_flags("lent", std::mem::take(&mut l.lends));
    l.self_readers = crate::incremental::settle_functions("self readers", std::mem::take(&mut l.self_readers));
    if !l.lends.is_empty() {
        l.still = super::lending::still(&nodes, &types, defs);
    }
    l.still = crate::incremental::settle_functions("still", std::mem::take(&mut l.still));
    if program && crate::ready::making() {
        let all = nodes.iter().filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name.clone()) } else { None }).collect();
        let quiet = super::loop_loans::quiet(all, &nodes, &types, defs);
        crate::ready::found(crate::ready::Facts { readers: l.self_readers.clone(), still: super::lending::still(&nodes, &types, defs), quiet, lent: l.lends.clone() });
    }
    // globals that start with constants are data (see `constant_globals`): what sets them is left
    // out of `GLOBALS_FUNCTION`
    let constants = constant_globals(&mut l, &nodes, &types);
    crate::fast::done("lowering: constants");
    let written = if program && !constants.is_empty() { crate::incremental::settle_names("written globals", written_globals(&nodes, &constants, &types)) } else { HashSet::default() };
    let kept: Vec<Name> = constants.keys().filter(|name| !written.contains((*name).as_str())).map(|name| format!("{FIXED}{name}")).map(Name::from).collect();
    // a global declared without a value that's a new one of its type when it has none (a list,
    // a `Lock`: `std::mutex m;`): made where the program starts
    crate::fast::done("lowering: constants written to");
    let given: HashSet<&Name> = nodes
        .iter()
        .filter_map(|n| match n {
            IRNode::Function { name, body, .. } if name == GLOBALS_FUNCTION => Some(body.iter().filter_map(|s| match s {
                IRNode::Assign { name, .. } => Some(name),
                _ => None,
            })),
            _ => None,
        })
        .flatten()
        .collect();
    let mut made_new = Vec::new();
    for n in &nodes {
        if let IRNode::VarDecl(locals) = n {
            for local in locals {
                let new = shared_name(&types.var(&local.name)).and_then(|shared| defs.method(&shared, "new")).filter(|m| types.param_types(&m.function).is_some_and(|p| p.is_empty()));
                if let Some(new) = new
                    && local.init.is_none()
                    && local.data.is_none()
                    && !given.contains(&local.name)
                {
                    made_new.push(IRNode::Assign { name: local.name.clone(), value: call(&new.function, Vec::new()) });
                }
            }
        }
    }
    crate::fast::done("lowering: globals made new");
    // (`main` in its turn: nearly every one has a text in it, which is numbered in order, so that what a thread made of it
    // ahead would be thrown away, after all the others were done)
    let mut ahead = l.ahead(&mut nodes, |name| name == GLOBALS_FUNCTION || name == "main");
    crate::fast::done("lowering: functions ahead");
    let mut out = Vec::with_capacity(nodes.len());
    // (the functions that take or give back 64-bit numbers: see `by_value`)
    let mut wide = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        match n {
            IRNode::Function { name, params, return_type, body } => {
                let made = ahead.get_mut(i).and_then(Option::take);
                if pointer == 8 {
                    wide.extend(made.as_ref().map_or_else(|| l.wide_signature(name, params), |(_, wide)| wide.clone()));
                }
                let kept: Vec<IRNode>;
                let body = if name == GLOBALS_FUNCTION {
                    kept = body.iter().filter(|s| !matches!(s, IRNode::Assign { name, .. } if constants.contains_key(name))).cloned().collect();
                    &kept
                } else if name == "main" && !made_new.is_empty() {
                    kept = made_new.iter().cloned().chain(body.iter().cloned()).collect();
                    &kept
                } else {
                    body
                };
                let mut function = made.map_or_else(|| l.function(name, params, return_type, body), |(function, _)| function);
                // the globals are set where the program starts
                if name == "main"
                    && functions.contains_key(GLOBALS_FUNCTION)
                    && let IRNode::Function { body, .. } = &mut function
                {
                    body.insert(0, IRNode::Call { name: GLOBALS_FUNCTION.into(), args: Vec::new() });
                }
                // (and before that, as a global may read them, the program's arguments are kept)
                if name == "main"
                    && functions.contains_key(KEEP_ARGUMENTS)
                    && let IRNode::Function { params, body, .. } = &mut function
                    && params.is_empty()
                {
                    let given = [("__sf_count", Type::Int), ("__sf_texts", Type::Pointer(Box::new(bytes())))];
                    let args = given.iter().map(|(param, _)| Expr::Variable(param_var("main", param).into())).collect();
                    params.extend(given.map(|(param, ty)| (param.into(), ty)));
                    body.insert(0, IRNode::Call { name: KEEP_ARGUMENTS.into(), args });
                }
                out.push(function);
            }
            // global variables: their storage (`GLOBALS_FUNCTION` sets them)
            IRNode::VarDecl(locals) => {
                let lowered = locals
                    .iter()
                    .map(|local| {
                        let ty = types.var(&local.name);
                        let ty = if ty.in_memory() {
                            l.area(&ty)
                        } else if mentions_record(&ty) {
                            l.lower_type(&ty.declared())
                        } else if ty.counted() {
                            bytes()
                        } else {
                            local.ty.clone()
                        };
                        // (a constant's type is written out: nothing in the code says it any more)
                        let data = constants.get(&local.name).or(local.data.as_ref()).cloned();
                        let ty = if data.is_some() && ty == Type::Infer { types.var(&local.name).declared() } else { ty };
                        // (one of zeros is where those that start with nothing are, which start as
                        // zeros, and take no room in the program's file: `let checksum = 0;`,
                        // `let counts = [0; 400];`)
                        let data = data.filter(|d| !matches!(d, Data::Bytes(bytes) if bytes.iter().all(|b| *b == 0)));
                        Local { name: local.name.clone(), ty, init: None, data }
                    })
                    .collect();
                out.push(IRNode::VarDecl(lowered));
            }
            _ => {}
        }
    }
    crate::fast::done("lowering: functions");
    // a function used as a value: the function that's called through the value. It takes the
    // value itself first (which a function written in the program has no use for), then what
    // the function takes, and gives what it gives.
    for function in std::mem::take(&mut l.function_values) {
        let Some((params, return_type)) = out.iter().find_map(|n| match n {
            IRNode::Function { name, params, return_type, .. } if *name == function => Some((params.clone(), return_type.clone())),
            _ => None,
        }) else {
            continue;
        };
        let name = function_wrapper(&function);
        let args = params.iter().map(|(p, _)| Expr::Variable(param_var(&name, p).into())).collect();
        let called = call(&function, args);
        let body = if return_type == Type::Void { vec![statement(called)] } else { vec![IRNode::Return(Some(called))] };
        let mut all = vec![("__sf_env".into(), bytes())];
        all.extend(params);
        l.generated.push(IRNode::Function { name: name.into(), params: all, return_type, body });
    }
    // a lambda given to C: the function C calls, which takes what the lambda does and calls
    // the lambda's function with no value of its own
    for function in std::mem::take(&mut l.c_lambdas) {
        let Some((params, return_type)) = out.iter().find_map(|n| match n {
            IRNode::Function { name, params, return_type, .. } if *name == function => Some((params.clone(), return_type.clone())),
            _ => None,
        }) else {
            continue;
        };
        let name = format!("__sf_c{function}");
        let own: Vec<(Name, Type)> = params.into_iter().skip(1).collect();
        let mut args = vec![cast(int(0), bytes())];
        args.extend(own.iter().map(|(p, _)| Expr::Variable(param_var(&name, p).into())));
        let called = call(&function, args);
        let body = if return_type == Type::Void { vec![statement(called)] } else { vec![IRNode::Return(Some(called))] };
        l.generated.push(IRNode::Function { name: name.into(), params: own, return_type, body });
    }
    // (a `defaultdict` or `OrderedDict` made: said for what's done after lowering, see `makes_collections`)
    if made_collection {
        l.generated.push(IRNode::Function { name: COLLECTIONS_MADE.into(), params: Vec::new(), return_type: Type::Void, body: Vec::new() });
    }
    out.append(&mut l.generated);
    // text written in the code that's used as a string: data, with a string's header before it
    out.extend(std::mem::take(&mut l.text_data).into_iter().map(|local| IRNode::VarDecl(vec![local])));
    crate::fast::done("lowering: put together");
    crate::fast::parts_mut(&mut out, stored_types);
    crate::fast::done("lowering: types as they're stored");
    // (a loop that only adds to a text keeps where the next piece goes: strings of 64-bit programs)
    if pointer == 8 && !of_c {
        super::builders::builders(&mut out, small);
    }
    crate::fast::done("lowering: builders");
    // (a program that starts threads counts atomically and prints each `print` whole)
    super::threads::prepare(&mut out);
    // (one without a `main` is a library's, all of it)
    let has_main = out.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name == "main"));
    let never_run = if program && has_main { super::unreached::leave_never_run(&mut out) } else { Vec::new() };
    crate::fast::done("lowering: what's never run");
    let mut said = if program { write_runtime(&mut out, &mut wide, defs, pointer, small, copies) } else { Vec::new() };
    if program && crate::ready::making() {
        crate::ready::lowered(&out, &wide);
    }
    said.extend(printed.names().into_iter().map(Name::from));
    said.extend(if program { kept } else { Vec::new() });
    if program && crate::incremental::settle_flag("raw bytes", defs.raw_bytes) {
        said.push(RAW_BYTES.into());
    }
    let signatures = crate::fast::parts(&out, |part| {
        let signature = |n: &IRNode| match n {
            IRNode::Function { name, params, return_type, .. } => Some((*name, (params.clone(), return_type.clone()))),
            _ => None,
        };
        part.iter().filter_map(signature).collect::<Vec<Signature>>()
    });
    let mut functions = Functions::default();
    functions.reserve(out.len() + wide.len() + said.len());
    signatures.into_iter().for_each(|part| functions.extend(part));
    let others = wide
        .into_iter()
        .chain(said.into_iter().map(|name| (name, (Vec::new(), Type::Void))));
    functions.extend(others);
    // (what it calls has to be there: see `clib::unknown`. Of the functions made ahead all are made)
    if !never_run.is_empty() && !crate::ready::making() {
        out.push(IRNode::Function { name: NEVER_RUN.into(), params: Vec::new(), return_type: Type::Void, body: never_run });
    }
    // (what it was made from isn't waited for)
    drop(l);
    drop(ahead);
    drop(types);
    let count = nodes.len();
    crate::fast::aside(nodes, count);
    (out, functions)
}

/// Where each field of a struct is, and its size and alignment.
#[derive(Debug, Clone)]
struct Layout {
    size: i64,
    align: i64,
    offsets: HashMap<Name, i64>,
}

/// What a struct literal's function is made from: the struct, and the field set by each argument.
type LiteralKey = (Name, Vec<usize>, Vec<usize>);

/// A piece of a `print` being put together (see `Lowering::print`).
#[derive(Debug, Clone)]
enum Seg {
    Text(String),
    /// a placeholder (as written, `{}` or `{:.2}`) and its value
    Hole(Name, Expr),
    /// the struct a trait view (at this address) sees, which is known only while running
    View(Expr, Name),
    /// a value (at this address) of an enum with data: its variant is known only while running
    Enum(Expr, Name),
    /// the values of an array (at this address), each shown in `hole` if it has decimals or a
    /// width: printed one at a time, in a loop
    Array { at: Expr, elem: Ty, len: usize, hole: Option<Hole> },
    /// the values of a list (its address), of type `elem`: how many is known only while running
    List { list: Expr, elem: Ty },
    /// the keys and values of a map (its address, of struct `owner`), of types `key` and `value`
    Map { map: Expr, owner: String, key: Ty, value: Ty },
    /// the values of a set (its address, of struct `owner`), of type `elem`; `frozen` if it's
    /// another set's value or a map's key (Python shows such a set as a `frozenset`)
    Set { set: Expr, owner: String, elem: Ty, frozen: bool },
    /// the values of a queue (at this address, a struct `owner` of `deque.sf`), of type `elem`
    Queue { queue: Expr, owner: String, elem: Ty },
}

#[derive(Clone)]
struct Lowering<'a> {
    defs: &'a Defs,
    /// what the program gives C's `printf`
    printed: &'a crate::small_c::Printed,
    /// which ways of making sets the program has, for `print` (see `set_shown`): Python's, Rust's,
    /// Java's, JavaScript's
    set_ways: [bool; 4],
    /// whether the program makes Python's `Counter`, `defaultdict` or `OrderedDict` (see `maps.sf`)
    collections: bool,
    /// whether `new` has its memory from the small blocks (see `new_in_blocks`)
    small_blocks: bool,
    /// whether `main` leaves to the system, as it ends, what the program would only free (see `leaves`)
    leave: bool,
    /// whether the shortest code is wanted (`-Os`)
    small: bool,
    types: &'a Types,
    pointer: i64,
    layouts: HashMap<Name, Layout>,
    /// functions made along the way
    generated: Vec<IRNode>,
    made: HashSet<Name>,
    literals: HashMap<LiteralKey, Name>,
    /// the structs that fit each trait
    fitting: HashMap<Name, Vec<Name>>,
    /// generated functions for arrays, by what they're for
    array_functions: HashMap<Name, Name>,
    /// The functions making a struct or an array from values that are all numbers (see
    /// `copy_into`)
    by_value: HashSet<Name>,
    // the function being lowered:
    func: Name,
    /// hidden variables: areas for temporary structs, and values `print` keeps
    temps: Vec<Local>,
    /// parameters that hold a struct's address (structs passed by value, and `self`)
    pointer_params: HashSet<Name>,
    /// the parameter holding where a returned struct goes
    sret: Option<Name>,
    /// the struct the function returns, made where the caller wants it (see `returned_in_place`)
    in_place: Option<Name>,
    /// what the function returns
    returns: Ty,
    /// the variables to clean up (whose values have destructors) of each scope (a function's
    /// body, a branch, a loop's body) around the statement being lowered, innermost last
    drop_scopes: Vec<DropScope>,
    /// each variable to clean up: the hidden variable saying it still holds its value (it's
    /// cleared when the value is moved out, and set when one is assigned)
    flags: HashMap<Name, Name>,
    /// statements to run before and after the statement being lowered: clearing the flags of
    /// variables moved out of, and cleaning up temporary values
    before: Vec<IRNode>,
    after: Vec<IRNode>,
    /// set while lowering a value that goes into a place that takes it over (see `value_into`)
    consuming: bool,
    /// the address of the last temporary struct or array made (see `expr`)
    last_temp: Option<Expr>,
    /// how many hidden places for strings made along the way the function has used so far (see
    /// `held`), and how many it uses in all: known once it's been lowered, so it's lowered again
    /// with that (each way out of it lets go of them all)
    holds: usize,
    hold_count: usize,
    /// text written in the code that's used as a string: the global holding each (see `string_literal`)
    texts: HashMap<Name, Name>,
    /// text written in the code that's a short string: the data that holds its value
    shorts: HashMap<Name, Name>,
    text_data: Vec<Local>,
    /// the program's functions used as values: each gets an object (data) and a function that
    /// takes the object first, as every function called through a value does
    function_values: Vec<Name>,
    /// lambdas given to C functions: each gets a function that C can call (see `c_function`)
    c_lambdas: Vec<Name>,
    /// the list an array about to be lowered is wanted as (`List<int>`), where that's known: an
    /// empty `[]` doesn't say what it holds
    list_wanted: Option<Name>,
    /// each function made of a lambda: the variables of the function around it that it uses
    closures: HashMap<Name, Vec<Name>>,
    /// what each `defer` runs, lowered where it's written, by the name it has among the
    /// variables its scope cleans up (see `clean_up`)
    deferred: HashMap<Name, Vec<IRNode>>,
    /// string variables declared by the statement just before the one that gives them their first
    /// value (`let s = ...`): nothing to let go of there
    unset: HashSet<Name>,
    /// in what's read before something that calls the program's functions is worked out (see `before`)
    ahead: bool,
    /// arrays declared by the statement just before the one that gives them values written out
    /// that fill them whole (`let a = [0; 12]`, see `fills_whole`): not cleared first
    filled: HashSet<Name>,
    /// the program's global variables
    globals: HashSet<Name>,
    /// the same, in the order they're declared
    global_order: Vec<Name>,
    /// set while a `for` loop's variable is given each value: a look at it, not a copy that holds
    /// its strings once more
    borrowing: bool,
    /// what empties the temporary places of the function being lowered that hold strings (see
    /// `expr`), run before its first statement
    empty_first: Vec<IRNode>,
    /// where the statement being lowered is written (the parser says, before each): what a
    /// null pointer used in it reports
    here: Name,
    /// the function's pointer variables known not to be null where the statement being lowered
    /// is: they've been used (and so checked), or a condition around says so
    nonnull: HashSet<Name>,
    /// the function's variables whose address is taken somewhere in it (`&p`): what's known of
    /// one lasts no longer than the statement, since it can change through that address
    addressed: HashSet<Name>,
    /// whether the function being lowered is one `return` and no more: its value is left whole,
    /// so that it can be put where the function is called (see `optimize`)
    lone_return: bool,
    /// the functions lent some of their struct parameters, and which (see `lending`)
    lends: HashMap<Name, Vec<bool>>,
    /// the methods that only read `self` (see `lending`)
    self_readers: HashSet<Name>,
    /// functions that only work out a value (see `lending::still`)
    still: HashSet<Name>,
    /// struct variables that only hold strings, declared just before the statement that gives
    /// them their first value: there's nothing in them to clean up first
    fresh: HashSet<Name>,
    /// what loops' variables see in their lists, or hold (see `loop_loans`)
    loans: std::sync::Arc<super::loop_loans::Loans>,
    /// whether a function of the program's may keep a pointer it's given (see `last_use`)
    keeps: bool,
}

/// What lowers a part of the program's functions for another thread.
mod lent {
    use super::{Lowering, Types};

    pub(super) struct Lent<'t>(Lowering<'t>);

    // SAFETY: all that keeps it on one thread is its types, which keep what they find as they go: `new` has them as
    // `&mut`, so nothing else can use them for as long as this may. That it's all is for the compiler to say, see
    // `all_else_is_sent`.
    unsafe impl Send for Lent<'_> {}

    impl<'t> Lent<'t> {
        /// `made`, with `types` for its own.
        pub(super) fn new(made: Lowering<'t>, types: &'t mut Types) -> Lent<'t> {
            Lent(Lowering { types, ..made })
        }

        /// It, on the thread that has it now.
        pub(super) fn take(self) -> Lowering<'t> {
            self.0
        }
    }

    /// Never called: it's no program if something but the types has to stay on one thread. (Each field is named, so a
    /// new one has to be put here.)
    #[allow(dead_code)]
    fn all_else_is_sent(made: Lowering, own: Types) {
        fn sent<T: Send>(_: T) {}
        #[rustfmt::skip]
        let Lowering {
            types: _,
            defs, printed, set_ways, collections, small_blocks, leave, small, pointer, layouts, generated, made,
            literals, fitting, array_functions, by_value, func, temps, pointer_params, sret, in_place, returns,
            drop_scopes, flags, before, after, consuming, last_temp, holds, hold_count, texts, shorts, text_data,
            function_values, c_lambdas, list_wanted, closures, deferred, unset, ahead, filled, globals, global_order,
            borrowing, empty_first, here, nonnull, addressed, lone_return, lends, self_readers, still, fresh, loans,
            keeps,
        } = made;
        sent(own);
        sent(defs);
        sent(printed);
        sent(set_ways);
        sent(collections);
        sent(small_blocks);
        sent(leave);
        sent(small);
        sent(pointer);
        sent(layouts);
        sent(generated);
        sent(made);
        sent(literals);
        sent(fitting);
        sent(array_functions);
        sent(by_value);
        sent(func);
        sent(temps);
        sent(pointer_params);
        sent(sret);
        sent(in_place);
        sent(returns);
        sent(drop_scopes);
        sent(flags);
        sent(before);
        sent(after);
        sent(consuming);
        sent(last_temp);
        sent(holds);
        sent(hold_count);
        sent(texts);
        sent(shorts);
        sent(text_data);
        sent(function_values);
        sent(c_lambdas);
        sent(list_wanted);
        sent(closures);
        sent(deferred);
        sent(unset);
        sent(ahead);
        sent(filled);
        sent(globals);
        sent(global_order);
        sent(borrowing);
        sent(empty_first);
        sent(here);
        sent(nonnull);
        sent(addressed);
        sent(lone_return);
        sent(lends);
        sent(self_readers);
        sent(still);
        sent(fresh);
        sent(loans);
        sent(keeps);
    }
}
use lent::Lent;

/// A scope's variables to clean up, newest last.
#[derive(Clone)]
struct DropScope {
    owned: Vec<(Name, Ty)>,
    /// a loop's body (where `break` and `continue` leave)
    is_loop: bool,
}

/// `true` or `false`, for the bool `value` (1 or 0): how `print` shows one.
fn bool_text(value: Expr) -> Expr {
    let text = |word: &str| Part::new(Expr::Literal(Literal::String(word.into())));
    Expr::Ternary { cond: Part::new(value), then: text("true"), otherwise: text("false") }
}

/// `from`, where a value of type `t` is copied from: a 64-bit number's address says 8 bytes that
/// belong together are there (as a double's does: the type itself is an area of bytes by now), for
/// the generator that copies one whole (another 8 bytes may be two ints just written, and a read of
/// both at once would wait for them).
fn wide_from(from: Expr, t: &Ty) -> Expr {
    if matches!(t, Ty::I64 | Ty::U64) { cast(from, pointer_to(Type::Float)) } else { from }
}

/// Type `ty` as the code generators know it: a `bool` is a byte (holding 1 or 0), a `u32` an int
/// (the same 32 bits), and a 64-bit number 8 bytes in memory.
fn stored(ty: &Type) -> Type {
    match ty {
        // (a string is the address of its bytes; a function as a value, of a counted object)
        Type::String | Type::Function(..) | Type::Cell(_) => Type::Pointer(Box::new(Type::U8)),
        // (an enum without data is its value's number)
        Type::Enum(_) => Type::Int,
        Type::Bool => Type::U8,
        Type::U32 => Type::Int,
        Type::I64 | Type::U64 => Type::Array(Box::new(Type::U8), 8),
        Type::I128 | Type::U128 => Type::Array(Box::new(Type::U8), 16),
        Type::Pointer(inner) => Type::Pointer(Box::new(stored(inner))),
        Type::Array(inner, n) => Type::Array(Box::new(stored(inner)), *n),
        other => other.clone(),
    }
}

/// Every type written in the lowered program (variables, parameters, results, casts, `sizeof`)
/// as the code generators know it (see `stored`).
fn stored_types(nodes: &mut [IRNode]) {
    fn in_expr(e: &mut Expr) {
        match e {
            Expr::Cast { ty, .. } => *ty = stored(ty),
            Expr::Sizeof(ty) => *ty = stored(ty),
            Expr::ArrayLit { elem: Some(ty), .. } => *ty = Box::new(stored(ty)),
            _ => {}
        }
        for child in super::optimize::children_mut(e) {
            in_expr(child);
        }
    }
    for node in nodes {
        match node {
            IRNode::Function { params, return_type, body, .. } => {
                for (_, ty) in params.iter_mut() {
                    *ty = stored(ty);
                }
                *return_type = stored(return_type);
                stored_types(body);
            }
            IRNode::VarDecl(locals) => {
                for local in locals {
                    local.ty = stored(&local.ty);
                }
            }
            IRNode::Break(_) | IRNode::Continue(_) => {}
            IRNode::Assign { value, .. } | IRNode::Eval(value) => in_expr(value),
            IRNode::Print { args, .. } => {
                for arg in args {
                    if let PrintArg::Expr(e) = arg {
                        in_expr(e);
                    }
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    in_expr(cond);
                }
                stored_types(body);
                stored_types(step);
            }
            IRNode::If { cond, then_branch, else_branch } => {
                in_expr(cond);
                stored_types(then_branch);
                if let Some(else_branch) = else_branch {
                    stored_types(else_branch);
                }
            }
            IRNode::Call { args, .. } => args.iter_mut().for_each(in_expr),
            IRNode::Return(value) => {
                if let Some(value) = value {
                    in_expr(value);
                }
            }
            IRNode::Store { dst, value } => {
                in_expr(dst);
                in_expr(value);
            }
        }
    }
}

/// How many times `e` reads variable `name`.
fn reads(e: &Expr, name: &str) -> usize {
    match e {
        Expr::Variable(v) => usize::from(v == name),
        _ => super::optimize::children(e).into_iter().map(|c| reads(c, name)).sum(),
    }
}

/// `e` with `value` wherever it reads variable `name`.
fn replace_variable(e: &mut Expr, name: &str, value: &Expr) {
    if matches!(e, Expr::Variable(v) if v == name) {
        *e = value.clone();
        return;
    }
    for child in super::optimize::children_mut(e) {
        replace_variable(child, name, value);
    }
}

fn int(n: i64) -> Expr {
    Expr::Literal(Literal::Int(n))
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call { name: name.into(), args }
}

fn bin(left: Expr, op: Token, right: Expr) -> Expr {
    Expr::Binary { left: Part::new(left), op, right: Part::new(right) }
}

fn deref(e: Expr) -> Expr {
    Expr::Unary { op: Token::Star, expr: Part::new(e) }
}

fn address_of(e: Expr) -> Expr {
    Expr::Unary { op: Token::Ampersand, expr: Part::new(e) }
}

fn cast(e: Expr, ty: Type) -> Expr {
    Expr::Cast { expr: Part::new(e), ty }
}

fn pointer_to(ty: Type) -> Type {
    Type::Pointer(Box::new(ty))
}

fn bytes() -> Type {
    pointer_to(Type::U8)
}

/// `e` as a statement: a call, or an expression whose value isn't used.
fn statement(e: Expr) -> IRNode {
    match e {
        Expr::Call { name, args } => IRNode::Call { name, args },
        other => IRNode::Eval(other),
    }
}

/// The struct of a list of type `ty` (`List<int>`), if it's one (see `lists.sf`).
fn list_name(ty: &Ty) -> Option<Name> {
    match ty {
        Ty::Cell(inner) => match &**inner {
            Ty::Struct(name) if name.starts_with("List<") => Some(name.as_str().into()),
            _ => None,
        },
        _ => None,
    }
}

/// Segments `segs` of a set's value or a map's key: a set among them is shown as it is there
/// (Python's as a `frozenset`, see `Seg::Set`).
fn frozen(segs: &mut [Seg]) {
    for seg in segs {
        if let Seg::Set { frozen, .. } = seg {
            *frozen = true;
        }
    }
}

/// The struct a counted place of type `ty` holds (a list's, a `WaitGroup`'s), if it's one.
pub(super) fn shared_name(ty: &Ty) -> Option<Name> {
    match ty {
        Ty::Cell(inner) => match &**inner {
            Ty::Struct(name) => Some(name.as_str().into()),
            _ => None,
        },
        _ => None,
    }
}

/// The function called through function `name` as a value (see `function_object`).
fn function_wrapper(name: &str) -> String {
    format!("__sf_w{}{name}", name.len())
}

/// The start of the names of the functions that let an array's values go (see `drop_function`).
pub const DROP_PREFIX: &str = "__sf_drop_";

/// The name of the function that does what `key` says: the same in every program, as one made ahead calls it by that
/// (see `ready`).
fn named_for(prefix: &str, key: &str) -> String {
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, b| (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    format!("{prefix}{hash:016x}")
}

/// How many times statements `nodes` (and those in them) give variable `var` a value.
fn assigned_times(nodes: &[IRNode], var: &str) -> usize {
    nodes
        .iter()
        .map(|n| match n {
            IRNode::Assign { name, .. } => usize::from(name == var),
            IRNode::Loop { body, step, .. } => 2 * (assigned_times(body, var) + assigned_times(step, var)),
            IRNode::If { then_branch, else_branch, .. } => assigned_times(then_branch, var) + else_branch.as_deref().map_or(0, |b| assigned_times(b, var)),
            _ => 0,
        })
        .sum()
}

/// Stand-ins for `Lowerer::returned_in_place`: a `return` with no value, and a call.
static ZERO_LITERAL: Expr = Expr::Literal(Literal::Int(0));
static CALL_MARK: Expr = Expr::Literal(Literal::Int(1));

/// Where the lowered 64-bit (or 128-bit) number `value` is once it's worked out: the place a call of the runtime puts it, or
/// its own if it's a variable's.
fn wide_place(value: &mut Expr) -> Option<&mut Expr> {
    match value {
        Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(_)) => Some(value),
        Expr::Variable(_) => Some(value),
        Expr::Cast { expr, .. } => wide_place(expr),
        Expr::Call { name, args } => match name.strip_prefix("__sf_wide_") {
            Some("set" | "from_int" | "from_pointer" | "from_u32") => wide_place(args.first_mut()?),
            Some("add" | "sub" | "mul" | "and" | "or" | "xor" | "neg" | "not") => wide_place(args.last_mut()?),
            Some("shl" | "shr" | "div") => wide_place(args.get_mut(2)?),
            _ => None,
        },
        _ => None,
    }
}

/// What keeps the arguments the system gives `main` (all but Windows: see `args.sf`), in a program that reads them.
const KEEP_ARGUMENTS: &str = "__sf_keep_arguments";

fn param_var(func: &str, param: &str) -> String {
    format!("{func}_{param}{VAR_NAME_EXTENSION}")
}

/// `e` with each string written in the code that it may give (itself, the sides of a `? :`, what
/// a kept value's expression gives) as the value of enum `name` called that; `None` if it gives
/// no such string.
fn enum_strings(e: &Expr, name: &str) -> Option<Expr> {
    match e {
        Expr::Literal(Literal::String(text)) => Some(Expr::Variant { enum_name: name.into(), variant: text.clone(), args: Vec::new().into() }),
        Expr::At { expr, .. } => enum_strings(expr, name),
        Expr::Ternary { cond, then, otherwise } => {
            let (a, b) = (enum_strings(then, name), enum_strings(otherwise, name));
            if a.is_none() && b.is_none() {
                return None;
            }
            Some(Expr::Ternary { cond: cond.clone(), then: Part::new(a.unwrap_or((**then).clone())), otherwise: Part::new(b.unwrap_or((**otherwise).clone())) })
        }
        Expr::Bind { name: kept, value, body } => {
            enum_strings(body, name).map(|body| Expr::Bind { name: kept.clone(), value: value.clone(), body: Part::new(body) })
        }
        _ => None,
    }
}

/// The text of a string written in the code, if `e` is one.
fn written_text(e: &Expr) -> Option<&Name> {
    match e {
        Expr::Literal(Literal::String(text)) => Some(text),
        Expr::At { expr, .. } => written_text(expr),
        _ => None,
    }
}

/// Whether `stmts` give variable `var` a new value, or take its address (through which it might be).
fn assigns(stmts: &[IRNode], var: &str) -> bool {
    fn takes_address(e: &Expr, var: &str) -> bool {
        let address = |e: &Expr| matches!(e, Expr::Unary { op: Token::Ampersand, expr } if matches!(&**expr, Expr::Variable(v) if v == var));
        // (`__sf_hash(&k)` and `__sf_same(&a, &b)` only read what's there: see `maps.sf`)
        if let Expr::Call { name, args } = e
            && matches!(name.as_str(), "__sf_hash" | "__sf_same")
        {
            return args.iter().any(|a| !address(a) && takes_address(a, var));
        }
        // (nor does `*(&s as **u8)`, what a string variable holds, or `__sf_str_bytes(&s)`, where its
        // bytes are)
        fn uncast(e: &Expr) -> &Expr {
            match e {
                Expr::Cast { expr, .. } => uncast(expr),
                _ => e,
            }
        }
        match e {
            Expr::Unary { op: Token::Star, expr } if address(uncast(expr)) => return false,
            Expr::Call { name, args } if name == "__sf_str_bytes" && matches!(&args[..], [at] if address(uncast(at))) => return false,
            _ => {}
        }
        address(e) || super::optimize::children(e).into_iter().any(|c| takes_address(c, var))
    }
    stmts.iter().any(|s| match s {
        IRNode::Assign { name, value } => name == var || takes_address(value, var),
        IRNode::Eval(e) | IRNode::Return(Some(e)) => takes_address(e, var),
        IRNode::Store { dst, value } => takes_address(dst, var) || takes_address(value, var),
        IRNode::Call { args, .. } => args.iter().any(|a| takes_address(a, var)),
        IRNode::Print { args, .. } => args.iter().any(|a| matches!(a, PrintArg::Expr(e) if takes_address(e, var))),
        IRNode::If { cond, then_branch, else_branch } => {
            takes_address(cond, var) || assigns(then_branch, var) || else_branch.as_ref().is_some_and(|b| assigns(b, var))
        }
        IRNode::Loop { cond, body, step } => cond.as_ref().is_some_and(|c| takes_address(c, var)) || assigns(body, var) || assigns(step, var),
        _ => false,
    })
}

/// The temporary `s` empties (`__sf_zero(&t, n)`, see `Lowering::expr`), if it's that.
fn emptied(s: &IRNode) -> Option<&str> {
    let IRNode::Call { name, args } = s else { return None };
    if name != ZERO {
        return None;
    }
    let mut at = args.first()?;
    while let Expr::Cast { expr, .. } = at {
        at = expr;
    }
    match at {
        Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
            Expr::Variable(v) => Some(v.as_str()),
            _ => None,
        },
        _ => None,
    }
}

/// Whether variable `t` is named in `nodes`, and only where each run of them gets to: not in a
/// branch of an `if`, a loop's body, or a part of an expression that may not be worked out (a
/// side of `? :`, the right of `&&` and `||`, a chain's later comparisons).
fn surely_reached(nodes: &[IRNode], t: &str) -> bool {
    fn named(nodes: &[IRNode], t: &str) -> bool {
        let (mut assigned, mut read) = (false, false);
        super::optimize::visit(nodes, &mut |n| assigned |= matches!(n, IRNode::Assign { name, .. } if name == t), &mut |e| read |= matches!(e, Expr::Variable(v) if v == t));
        assigned || read
    }
    fn names(e: &Expr, t: &str) -> bool {
        matches!(e, Expr::Variable(v) if v == t) || super::optimize::children(e).into_iter().any(|c| names(c, t))
    }
    // whether `e` names `t` only where it's surely worked out
    fn sure(e: &Expr, t: &str) -> bool {
        match e {
            Expr::Ternary { cond, then, otherwise } => sure(cond, t) && !names(then, t) && !names(otherwise, t),
            Expr::Binary { left, op: Token::AndAnd | Token::OrOr, right } => sure(left, t) && !names(right, t),
            Expr::Chain { operands, .. } => operands.first().is_none_or(|o| sure(o, t)) && !operands.iter().skip(1).any(|o| names(o, t)),
            _ => super::optimize::children(e).into_iter().all(|c| sure(c, t)),
        }
    }
    let all_sure = nodes.iter().all(|n| match n {
        IRNode::If { cond, then_branch, else_branch } => sure(cond, t) && !named(then_branch, t) && !else_branch.as_ref().is_some_and(|b| named(b, t)),
        IRNode::Loop { cond, body, step } => cond.as_ref().is_none_or(|c| sure(c, t)) && !named(body, t) && !named(step, t),
        IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => sure(value, t),
        IRNode::Store { dst, value } => sure(dst, t) && sure(value, t),
        IRNode::Call { args, .. } => args.iter().all(|a| sure(a, t)),
        IRNode::Print { args, .. } => args.iter().all(|a| !matches!(a, PrintArg::Expr(e) if !sure(e, t))),
        IRNode::Function { .. } => false,
        IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => true,
    });
    all_sure && named(nodes, t)
}

/// Whether function `name`, which takes `params`, can't change a string or list a struct field
/// holds while it runs: one of Surf's libraries' functions (which never change a program's
/// globals) given only numbers, strings and lists, or tuples of those (no pointer, other struct
/// or function), so it can't reach the field. Such a field is passed to it as it is, not held for the call.
fn fixed(name: &str, params: &[Ty], defs: &Defs) -> bool {
    let tuple = |p: &Ty| match p {
        Ty::Struct(s) if super::tuples::size(s).is_some() => defs.strukt(s).is_some_and(|def| {
            def.fields.iter().all(|f| matches!(f.ty, Type::Int | Type::Char | Type::Bool | Type::Float | Type::F32 | Type::I8 | Type::U8 | Type::I16 | Type::U16 | Type::U32 | Type::I64 | Type::U64 | Type::String))
        }),
        _ => false,
    };
    super::preprocess::library_function(name)
        && params.iter().all(|p| matches!(p, Ty::Str | Ty::Cell(_)) || tuple(p) || (!p.is_ptr() && !p.in_memory() && !p.counted() && !matches!(p, Ty::View(_) | Ty::Struct(_) | Ty::Array(..))))
}

/// What `e` adds to what's in `place`, one after the other, if that's what it is: `t` and `u` of
/// `place + t + u`.
fn added_to<'e>(e: &'e Expr, place: &Expr) -> Option<Vec<&'e Expr>> {
    let Expr::Binary { left, op: Token::Plus, right } = unmarked(e) else { return None };
    let first = match (unmarked(left), place) {
        (Expr::Variable(v), Expr::Variable(name)) => v == name,
        (Expr::Binary { .. } | Expr::Variable(_), _) | (_, Expr::Variable(_)) => false,
        (left, place) => left.is_same(place),
    };
    let mut parts = if first { Vec::new() } else { added_to(left, place)? };
    parts.push(&**right);
    Some(parts)
}

/// `e` without the marks of where it's written around it (`At`: a division's place).
fn unmarked(e: &Expr) -> &Expr {
    match e {
        Expr::At { expr, .. } => unmarked(expr),
        _ => e,
    }
}

/// Whether `e` is nothing written in the code: `null`, `None`, `nullptr`, `nil`.
fn is_nothing(e: &Expr) -> bool {
    match e {
        Expr::Variant { enum_name, variant, .. } => enum_name == structs::OPTION && variant == structs::NONE,
        Expr::At { expr, .. } => is_nothing(expr),
        _ => false,
    }
}

/// The variables whose address `stmts` take (`&p`), added to `found`: not where it's only to read what's in the
/// variable there and then, as the libraries do with a string's value (`*(&s as **u8)`, `__sf_str_bytes(&s as **u8)`).
fn addressed(stmts: &[IRNode], found: &mut HashSet<Name>) {
    fn any(e: &Expr, found: &mut HashSet<Name>) {
        if let Expr::Unary { op: Token::Ampersand, expr } = e
            && let Expr::Variable(v) = &**expr
        {
            found.insert(v.clone());
        }
        for inner in super::optimize::children(e) {
            any(inner, found);
        }
    }
    fn of_variable(e: &Expr) -> bool {
        match e {
            Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_)),
            Expr::At { expr, .. } | Expr::Cast { expr, .. } => of_variable(expr),
            _ => false,
        }
    }
    fn expr(e: &Expr, found: &mut HashSet<Name>) {
        match e {
            Expr::Unary { op: Token::Star, expr } if of_variable(expr) => {}
            Expr::Call { name, args } if name == "__sf_str_bytes" && args.iter().all(of_variable) => {}
            // (what a method or a write is given may change, however it's reached)
            Expr::Unary { op: Token::Ampersand, .. } | Expr::Method { .. } | Expr::Binary { op: Token::Assign, .. } => any(e, found),
            _ => super::optimize::children(e).into_iter().for_each(|inner| expr(inner, found)),
        }
    }
    for s in stmts {
        match s {
            IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => expr(value, found),
            IRNode::Store { dst, value } => {
                any(dst, found);
                expr(value, found);
            }
            IRNode::Call { args, .. } => args.iter().for_each(|a| expr(a, found)),
            IRNode::Print { args, .. } => args.iter().for_each(|a| {
                if let PrintArg::Expr(e) = a {
                    expr(e, found);
                }
            }),
            IRNode::If { cond, then_branch, else_branch } => {
                expr(cond, found);
                addressed(then_branch, found);
                if let Some(else_branch) = else_branch {
                    addressed(else_branch, found);
                }
            }
            IRNode::Loop { cond, body, step } => {
                if let Some(cond) = cond {
                    expr(cond, found);
                }
                addressed(body, found);
                addressed(step, found);
            }
            IRNode::Function { body, .. } => addressed(body, found),
            IRNode::VarDecl(_) | IRNode::Return(None) | IRNode::Break(_) | IRNode::Continue(_) => {}
        }
    }
}

/// Pointer `pointer` (lowered), which is variable `v` or counted from it (`v + 1`, `v as *u8`),
/// with the variable checked not to be null where it's read (`at` is where that's written).
/// False, and nothing changed, if the variable isn't where it's looked for.
fn check_root(pointer: &mut Expr, v: &str, at: &Expr) -> bool {
    match pointer {
        Expr::Variable(name) if name == v => {
            *pointer = call(NONNULL, vec![Expr::Variable(v.into()), at.clone()]);
            true
        }
        // (checked already, where the pointer inside was lowered: `p[i]` is `*(p + i)`)
        Expr::Call { name, args } if name == NONNULL && matches!(&args[..], [Expr::Variable(name), _] if name == v) => true,
        Expr::At { expr, .. } | Expr::Cast { expr, .. } => check_root(expr, v, at),
        Expr::Binary { left, op: Token::Plus | Token::Minus, .. } => check_root(left, v, at),
        _ => far_root(pointer).is_some_and(|from| check_root(from, v, at)),
    }
}

/// The pointer that `pointer` (lowered) is a 64-bit number away from, if it's made so (see `Lowerer::moved_far`).
fn far_root(pointer: &mut Expr) -> Option<&mut Expr> {
    let Expr::Unary { op: Token::Star, expr } = pointer else { return None };
    let Expr::Cast { expr, .. } = &mut **expr else { return None };
    let Expr::Call { name, args } = &mut **expr else { return None };
    match args.first_mut()? {
        Expr::Call { name: from, args } if from == "__sf_wide_from_pointer" && matches!(name.as_str(), "__sf_wide_add" | "__sf_wide_sub") => args.get_mut(1),
        _ => None,
    }
}

/// Whether pointer `pointer` (lowered) is one checked not to be null, or counted from one.
fn root_checked(pointer: &Expr) -> bool {
    match pointer {
        Expr::Call { name, .. } => name == NONNULL,
        Expr::At { expr, .. } | Expr::Cast { expr, .. } => root_checked(expr),
        Expr::Binary { left, op: Token::Plus | Token::Minus, .. } => root_checked(left),
        Expr::Unary { .. } => far_root(&mut pointer.clone()).is_some_and(|from| root_checked(from)),
        _ => false,
    }
}

/// Whether `e` (lowered) gives variable `var` a value inside it (`Expr::Bind`).
fn binds_in(e: &Expr, var: &str) -> bool {
    matches!(e, Expr::Bind { name, .. } if name == var) || super::optimize::children(e).into_iter().any(|c| binds_in(c, var))
}

/// The null checks of variables that working `e` (lowered) out surely makes, added to `found`
/// with where each is written: not those in what may be skipped (the right of `&&` and `||`, the
/// sides of `? :`).
fn sure_checks(e: &Expr, found: &mut Vec<(Name, Expr)>) {
    match e {
        Expr::Call { name, args } if name == NONNULL && args.len() == 2 => match &args[0] {
            Expr::Variable(v) => {
                if !found.iter().any(|(known, _)| known == v) {
                    found.push((v.clone(), args[1].clone()));
                }
            }
            inner => sure_checks(inner, found),
        },
        Expr::Binary { left, op: Token::AndAnd | Token::OrOr, .. } => sure_checks(left, found),
        Expr::Ternary { cond, .. } => sure_checks(cond, found),
        Expr::Bind { value, .. } => sure_checks(value, found),
        Expr::Binary { .. } | Expr::Unary { .. } | Expr::Cast { .. } | Expr::At { .. } | Expr::Call { .. } => {
            for inner in super::optimize::children(e) {
                sure_checks(inner, found);
            }
        }
        _ => {}
    }
}

/// `e` (lowered) without its null checks of the variables `checked`: those were made before.
fn unchecked(e: &mut Expr, checked: &[Name]) {
    if let Expr::Call { name, args } = e
        && name == NONNULL
        && let [Expr::Variable(v), _] = &args[..]
        && checked.contains(v)
    {
        *e = Expr::Variable(v.clone());
        return;
    }
    for inner in super::optimize::children_mut(e) {
        unchecked(inner, checked);
    }
}

/// Whether statement `node` (lowered) gives variable `var` a value inside a value (`Expr::Bind`).
fn binds(node: &IRNode, var: &str) -> bool {
    match node {
        IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) | IRNode::If { cond: value, .. } => binds_in(value, var),
        IRNode::Store { dst, value } => binds_in(dst, var) || binds_in(value, var),
        IRNode::Call { args, .. } => args.iter().any(|a| binds_in(a, var)),
        IRNode::Print { args, .. } => args.iter().any(|a| matches!(a, PrintArg::Expr(e) if binds_in(e, var))),
        _ => false,
    }
}

/// Whether `body` ends by leaving: `return`, `break` or `continue`.
fn leaves(body: &[IRNode]) -> bool {
    matches!(body.last(), Some(IRNode::Return(_) | IRNode::Break(_) | IRNode::Continue(_)))
}

/// Whether a value of type `t` is or points to a struct or view.
fn mentions_record(t: &Ty) -> bool {
    match t {
        Ty::Ptr(inner) => mentions_record(inner),
        t => t.in_memory(),
    }
}

/// `{` and `}` written as themselves in a `{}` format.
fn escape_braces(text: &str) -> String {
    text.replace('{', "{{").replace('}', "}}")
}

/// The comparison `b op a` that says what `a op b` does.
fn turned(op: &Token) -> Token {
    match op {
        Token::Less => Token::Greater,
        Token::LessEqual => Token::GreaterEqual,
        Token::Greater => Token::Less,
        Token::GreaterEqual => Token::LessEqual,
        other => other.clone(),
    }
}

impl Lowering<'_> {
    // ---------------------------------------------------------------- layouts and types

    fn layout(&mut self, strukt: &str) -> Layout {
        if let Some(layout) = self.layouts.get(strukt) {
            return layout.clone();
        }
        if let Some(def) = self.defs.enum_def(strukt).cloned() {
            let layout = self.enum_layout(&def);
            self.layouts.insert(strukt.into(), layout.clone());
            return layout;
        }
        let def = self.defs.strukt(strukt).unwrap_or_else(|| panic!("no struct `{strukt}`")).clone();
        // a class made from another, or that others are made from, starts with which class it is
        let (mut offset, mut align) = if self.defs.is_polymorphic(strukt) { (CLASS_HEADER, CLASS_HEADER) } else { (0, 1) };
        let mut offsets = HashMap::default();
        for f in &def.fields {
            let (size, a) = self.size_align(&f.ty);
            offset = (offset + a - 1) / a * a;
            offsets.insert(f.name.clone(), offset);
            offset += size;
            align = align.max(a);
        }
        // (an empty struct takes a byte, as in C++, so pointers to them step)
        let size = ((offset + align - 1) / align * align).max(1);
        let layout = Layout { size, align, offsets };
        self.layouts.insert(strukt.into(), layout.clone());
        layout
    }

    /// Where things are in a value of an enum with data: which variant it is (an int) first,
    /// then room for the biggest variant's fields, each variant's laid out from the same place
    /// as a struct's are (found by the names `structs::variant_field` gives them).
    fn enum_layout(&mut self, def: &EnumDef) -> Layout {
        let mut align = 4;
        for v in &def.variants {
            for f in &v.fields {
                align = align.max(self.size_align(&f.ty).1);
            }
        }
        let data = (4 + align - 1) / align * align;
        let mut offsets = HashMap::from_iter([(Name::from(ENUM_TAG), 0)]);
        let mut size = data;
        for v in &def.variants {
            let mut offset = data;
            for f in &v.fields {
                let (bytes, a) = self.size_align(&f.ty);
                offset = (offset + a - 1) / a * a;
                offsets.insert(structs::variant_field(&v.name, &f.name).into(), offset);
                offset += bytes;
            }
            size = size.max(offset);
        }
        Layout { size: (size + align - 1) / align * align, align, offsets }
    }

    fn size_align(&mut self, ty: &Type) -> (i64, i64) {
        match ty {
            Type::Int | Type::Char | Type::F32 | Type::U32 | Type::Enum(_) => (4, 4),
            Type::I8 | Type::U8 | Type::Bool => (1, 1),
            Type::I16 | Type::U16 => (2, 2),
            Type::Float | Type::I64 | Type::U64 => (8, 8),
            Type::I128 | Type::U128 => (16, 8),
            Type::String | Type::Pointer(_) | Type::Function(..) | Type::Cell(_) => (self.pointer, self.pointer),
            Type::Struct(s) => {
                let layout = self.layout(s);
                (layout.size, layout.align)
            }
            Type::Trait(_) => (2 * self.pointer, self.pointer),
            Type::Array(inner, n) | Type::Vector(inner, n) => {
                let (size, align) = self.size_align(inner);
                (size * *n as i64, align)
            }
            Type::Void | Type::Infer | Type::Auto => (4, 4),
        }
    }

    /// The bytes of a struct or view of type `t`.
    fn size(&mut self, t: &Ty) -> i64 {
        self.size_align(&t.declared()).0
    }

    /// The area (bytes) a struct or view of type `t` takes.
    fn area(&mut self, t: &Ty) -> Type {
        Type::Array(Box::new(Type::U8), self.size(t) as usize)
    }

    /// Type `ty` as code generation sees it: structs and views are areas.
    fn lower_type(&mut self, ty: &Type) -> Type {
        match ty {
            Type::Struct(_) | Type::Trait(_) => {
                let t = Ty::from_declared(ty);
                self.area(&t)
            }
            Type::Pointer(inner) => pointer_to(self.lower_type(inner)),
            Type::Array(inner, n) => Type::Array(Box::new(self.lower_type(inner)), *n),
            other => stored(other),
        }
    }

    // ---------------------------------------------------------------- u32, i64 and u64
    //
    // The code generators know 32-bit signed ints. A `u32` is an int to them (the same bits), and
    // what differs for it (comparing, dividing, shifting right, floats, text) is a call of the
    // runtime, or a few ints' operations. An `i64` or `u64` is 8 bytes in memory, handled by its
    // address as a struct is, and every operation on one is a call of the runtime, which writes
    // the result to a new place and gives its address.

    /// The address of a new place for a 64- or 128-bit number (big enough for either).
    fn wide_temp(&mut self) -> Expr {
        self.temp_record(&Ty::I128)
    }

    /// The same for one that's read more than once.
    fn wide_kept(&mut self, ty: &Ty) -> Expr {
        let name = format!("{}_.n{}{VAR_NAME_EXTENSION}", self.func, self.temps.len() + 1);
        let area = self.area(ty);
        self.temps.push(Local { name: name.as_str().into(), ty: area, init: None, data: None });
        address_of(Expr::Variable(name.into()))
    }

    /// `a op b` of a signed number of 64 bits at most and a `u64`, for 64-bit targets: a number below 0 is less than any `u64`,
    /// and another is a `u64` itself. (Two tests of registers, the first often one whose answer is known: `i` of a loop from 0.)
    fn mixed(&mut self, a: &Expr, op: &Token, b: &Expr) -> Expr {
        let low = self.types.of(a).promoted() != Ty::I64;
        // (true for a number below 0: less than, at most, other than)
        let below = matches!(op, Token::Less | Token::LessEqual | Token::BangEqual);
        let sign = if below { Token::Less } else { Token::GreaterEqual };
        let first = if low {
            bin(self.convert(a, &Ty::Int), sign, int(0))
        } else {
            let (a, zero) = (self.convert(a, &Ty::I64), self.wide_constant(0, &Ty::I64));
            bin(self.wide("cmp", &Ty::I64, vec![a, zero, int(1)]), sign, int(0))
        };
        let (a, b) = (self.convert(a, &Ty::I64), self.convert(b, &Ty::U64));
        let same = bin(self.wide("cmp", &Ty::U64, vec![a, b, int(0)]), op.clone(), int(0));
        bin(first, if below { Token::OrOr } else { Token::AndAnd }, same)
    }

    /// A call of the runtime's function `op` for numbers of type `ty`: the 64-bit one
    /// (`__sf_wide_add`), or for a 128-bit number the one for numbers of several ints
    /// (`__sf_big_add`), which takes how many last.
    fn wide(&mut self, op: &str, ty: &Ty, mut args: Vec<Expr>) -> Expr {
        if ty.parts() == 2 {
            call(&format!("__sf_wide_{op}"), args)
        } else {
            args.push(int(ty.parts()));
            call(&format!("__sf_big_{op}"), args)
        }
    }

    /// The number of bits `n` as a value of 64- or 128-bit type `ty`, made where it's used.
    fn wide_constant(&mut self, n: i128, ty: &Ty) -> Expr {
        let part = |i: u32| int(i64::from((n >> (32 * i)) as i32));
        if ty.parts() == 2 {
            self.wide_set(part(0), part(1), None)
        } else {
            let out = self.wide_temp();
            call("__sf_big_set4", vec![out, part(0), part(1), part(2), part(3)])
        }
    }

    /// A 64-bit number from its two halves, at `out` (or a new place).
    fn wide_set(&mut self, low: Expr, high: Expr, out: Option<Expr>) -> Expr {
        let out = match out {
            Some(out) => out,
            None => self.wide_temp(),
        };
        call("__sf_wide_set", vec![out, low, high])
    }

    /// The 128 bits of a whole number written in the code: `5`, `-5` (its sign filling them),
    /// `10u64` (zeros above its 64), a number of 128 bits.
    fn written(e: &Expr) -> Option<i128> {
        match e {
            Expr::Cast { expr, ty: Type::I64 } => match &**expr {
                Expr::Literal(Literal::Int(n)) => Some(i128::from(*n)),
                _ => None,
            },
            Expr::Cast { expr, ty: Type::U64 } => match &**expr {
                Expr::Literal(Literal::Int(n)) => Some(i128::from(*n as u64)),
                _ => None,
            },
            _ => big_literal(e).map(|n| n as i128).or_else(|| int_literal(e).map(i128::from)),
        }
    }

    /// `e` as a value of number type `to`: lowered, and converted if it's kept another way.
    fn convert(&mut self, e: &Expr, to: &Ty) -> Expr {
        // a whole number written in the code: the constant itself
        if let Some(n) = Self::written(e) {
            let int_sized = i64::try_from(n).is_ok_and(|n| Ty::Int.holds(n));
            if to.is_wide() {
                return self.wide_constant(n, to);
            }
            if *to == Ty::U32 || (to.is_integer() && !int_sized) {
                return int(i64::from(n as i32));
            }
            if to.is_float() && !int_sized {
                // (a `u128` above an `i128`'s numbers is the number its bits spell)
                let float = if self.types.of(e) == Ty::U128 { n as u128 as f64 } else { n as f64 };
                return Expr::Literal(Literal::Float(float));
            }
        }
        if to.is_wide()
            && self.pointer == 8
            && let Some(apart) = self.far_apart(e)
        {
            return self.convert(&apart, to);
        }
        let from = self.types.of(e);
        if from == Ty::I128
            && *to != Ty::I128
            && let Some(value) = self.converted_from_64(e, to)
        {
            return value;
        }
        let value = self.expr(e);
        self.converted(value, &from, to)
    }

    /// `p - q` of two pointers as a 64-bit number (alone, it's an int: how many values are between them): the addresses' distance,
    /// in values.
    fn far_apart(&mut self, e: &Expr) -> Option<Expr> {
        let Expr::Binary { left, op: Token::Minus, right } = unmarked(e) else { return None };
        let (l, r) = (self.types.of(left), self.types.of(right));
        if !l.is_ptr() || !r.is_ptr() {
            return None;
        }
        let whole = |p: &Expr| Expr::Cast { expr: Part::new(p.clone()), ty: Type::I64 };
        let apart = bin(whole(left), Token::Minus, whole(right));
        match self.size(&l.pointee()) {
            0 | 1 => Some(apart),
            size => Some(bin(apart, Token::IntDiv, int(size))),
        }
    }

    /// The lowered `value`, a number of type `from`, as one of type `to`.
    fn converted(&mut self, value: Expr, from: &Ty, to: &Ty) -> Expr {
        if to.is_wide() {
            if from.is_wide() && from.parts() >= to.parts() {
                return value; // the same bits (the low ones)
            }
            let out = self.wide_temp();
            return if from.is_wide() {
                // a 64-bit number as a 128-bit one: its sign, or zeros, above it
                call("__sf_big_extend", vec![out, value, int(from.parts()), int(i64::from(!from.is_unsigned())), int(to.parts())])
            } else if from.is_float() {
                self.wide("from_float", to, vec![out, value])
            } else if *from == Ty::U32 {
                self.wide("from_u32", to, vec![out, value])
            } else if from.is_ptr() && self.pointer == 8 {
                // (all its 64 bits)
                self.wide("from_pointer", to, vec![out, value])
            } else {
                self.wide("from_int", to, vec![out, value])
            };
        }
        if to.is_float() {
            let float = if from.is_wide() {
                self.wide("float", from, vec![value, int(i64::from(!from.is_unsigned()))])
            } else if *from == Ty::U32 && never_negative(&value) {
                // (one whose top bit is clear: the int it is)
                return cast(value, Type::Int);
            } else if *from == Ty::U32 {
                call("__sf_u32_float", vec![value])
            } else {
                return value;
            };
            return if *to == Ty::F32 { cast(float, Type::F32) } else { float };
        }
        if from.is_wide() {
            return deref(cast(value, pointer_to(Type::Int))); // its low half
        }
        if *to == Ty::U32 && from.is_float() {
            return call("__sf_float_u32", vec![value]);
        }
        value
    }

    /// An index as an int (a 64-bit one's low half).
    fn index(&mut self, e: &Expr) -> Expr {
        if self.types.of(e).is_wide() { self.convert(e, &Ty::Int) } else { self.expr(e) }
    }

    /// The same for an index into something with a length, written at `at`: one an int can't hold stops the program.
    fn near_index(&mut self, e: &Expr, at: &str) -> Expr {
        let ty = self.types.of(e);
        let mut value = self.expr(e);
        if ty == Ty::U32 {
            // (one past an int's would count from the end)
            return call("__sf_near_unsigned", vec![value, int(1), Expr::Literal(Literal::String(at.into()))]);
        }
        if !ty.is_wide() {
            return value;
        }
        // (worked out once, then read again where it was put: a place of its own, as the code generators take what's in a
        // `wide_temp` to be read only by what it's made for)
        let again = match wide_place(&mut value) {
            Some(place) => {
                let once = matches!(&*place, Expr::Unary { expr, .. } if matches!(&**expr, Expr::Variable(name) if name.contains("_.t")));
                if once {
                    *place = self.wide_kept(&ty);
                }
                place.clone()
            }
            None => {
                let (nothing, out) = (self.wide_constant(0, &ty), self.wide_kept(&ty));
                value = self.wide("or", &ty, vec![value, nothing, out.clone()]);
                out
            }
        };
        let low = |v: Expr| deref(cast(v, pointer_to(Type::Int)));
        let whole = self.converted(low(again.clone()), &Ty::Int, &ty);
        let same = bin(self.wide("cmp", &ty, vec![whole, again, int(1)]), Token::EqualEqual, int(0));
        call(if ty.is_unsigned() { "__sf_near_unsigned" } else { "__sf_near" }, vec![low(value), same, Expr::Literal(Literal::String(at.into()))])
    }

    /// Pointer `base` (lowered, of type `ty`) moved by `by`, a `u32` or a 64-bit (or wider) number: all of it, where a pointer has
    /// 64 bits.
    fn moved_far(&mut self, base: Expr, ty: &Ty, op: &Token, by: &Expr) -> Expr {
        if self.pointer != 8 {
            let by = self.convert(by, &Ty::Int);
            return bin(base, op.clone(), by);
        }
        let pointee = ty.pointee();
        let size = if pointee.in_memory() { self.size(&pointee) } else { self.size_align(&pointee.declared()).0 };
        let number = self.types.of(by);
        let mut by = self.expr(by);
        if number.parts() > 2 || !number.is_wide() {
            by = self.converted(by, &number, &Ty::I64);
        }
        if size != 1 {
            let (each, out) = (self.wide_constant(i128::from(size), &Ty::I64), self.wide_temp());
            by = self.wide("mul", &Ty::I64, vec![by, each, out]);
        }
        let out = self.wide_temp();
        let from = self.wide("from_pointer", &Ty::I64, vec![out, base]);
        let out = self.wide_temp();
        let moved = self.wide(if *op == Token::Minus { "sub" } else { "add" }, &Ty::I64, vec![from, by, out]);
        let to = self.lower_type(&ty.declared());
        deref(cast(moved, pointer_to(to)))
    }

    /// Whether a value of type `ty` is a list, a map, a set or a queue: true, as a condition, if it has any values.
    fn holds_values(&self, ty: &Ty) -> bool {
        self.types.list_element(ty).is_some() || self.types.map_types(ty).is_some() || self.types.set_element(ty).is_some() || self.types.queue_element(ty).is_some()
    }

    /// `e` as a condition: something that's zero or not.
    fn condition(&mut self, e: &Expr) -> Expr {
        let ty = self.types.of(e);
        if ty == Ty::Str {
            // a string: whether it has any text
            let text = self.string(e);
            call("__sf_str_size", vec![text])
        } else if ty.is_wide() {
            let value = self.expr(e);
            self.wide("truth", &ty, vec![value])
        } else if self.holds_values(&ty) {
            // Python's `while queue:`: whether it has any values
            bin(self.method(e, "len", &[]), Token::BangEqual, int(0))
        } else if ty == Ty::U8 {
            // (compared with 0: a byte alone is a bool to the generators, which may count with its 0 or 1)
            let value = self.expr(e);
            bin(value, Token::BangEqual, int(0))
        } else {
            self.expr(e)
        }
    }

    /// `e` (of type `ty`) lowered, if it's a `u32`'s or a 64-bit number's arithmetic, comparison
    /// or conversion.
    fn number_expr(&mut self, e: &Expr, ty: &Ty) -> Option<Expr> {
        let special = |t: &Ty| t.beyond_int();
        match e {
            Expr::Literal(Literal::Int(n)) if ty.is_wide() => Some(self.wide_constant(i128::from(*n), ty)),
            // a number of 128 bits written in the code
            _ if big_literal(e).is_some() => big_literal(e).map(|n| self.wide_constant(n as i128, ty)),
            // 32 bits written in another base, by themselves: the int they make
            _ if bits_literal(e).is_some() => bits_literal(e).map(|n| int(i64::from(n as i32))),
            // `-2147483648`: an int, though the 2147483648 in it isn't one
            Expr::Unary { op: Token::Minus, .. } if !ty.is_wide() && int_literal(e).is_some_and(|n| Ty::Int.holds(n)) => int_literal(e).map(int),
            Expr::Cast { expr, ty: to } => {
                let to_ty = Ty::from_declared(to);
                let from = self.types.of(expr);
                if !(special(&to_ty) || special(&from)) || to_ty == Ty::Bool || to_ty.in_memory() != to_ty.is_wide() || from.is_record() {
                    return None;
                }
                if to_ty.is_ptr() {
                    // (its low 64 bits, or 32 where a pointer has as many, as an int is turned into one)
                    if !from.is_wide() {
                        return None;
                    }
                    if self.pointer == 8 {
                        let value = self.expr(expr);
                        let to = self.lower_type(to);
                        return Some(deref(cast(value, pointer_to(to))));
                    }
                    let low = self.convert(expr, &Ty::Int);
                    let to = self.lower_type(to);
                    return Some(cast(low, to));
                }
                let value = self.convert(expr, &to_ty);
                Some(match to {
                    Type::I8 | Type::U8 | Type::I16 | Type::U16 | Type::Char => cast(value, to.clone()),
                    _ => value,
                })
            }
            Expr::Unary { op: Token::Minus, expr } if ty.is_wide() => {
                let value = self.convert(expr, ty);
                let out = self.wide_temp();
                Some(self.wide("neg", ty, vec![value, out]))
            }
            Expr::Unary { op: Token::Tilde, expr } if ty.is_wide() => {
                let value = self.convert(expr, ty);
                let out = self.wide_temp();
                Some(self.wide("not", ty, vec![value, out]))
            }
            Expr::Unary { op: Token::Bang, expr } if self.types.of(expr).is_wide() => {
                let of = self.types.of(expr);
                let value = self.expr(expr);
                Some(bin(self.wide("truth", &of, vec![value]), Token::EqualEqual, int(0)))
            }
            // `base ** power`: C's `pow` for floats, the runtime's for whole numbers
            Expr::At { expr, at } if matches!(&**expr, Expr::Binary { op: Token::Power, .. }) => {
                let Expr::Binary { left, right, .. } = &**expr else { unreachable!("checked above") };
                Some(self.power(left, right, ty, at))
            }
            Expr::Binary { left, op: Token::Power, right } => Some(self.power(left, right, ty, "")),
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => self.number_binary(left, op, right, Some(at)),
                _ => None,
            },
            Expr::Binary { left, op, right } => self.number_binary(left, op, right, None),
            // `c ? 1 : big`: each value as the type of both
            Expr::Ternary { cond, then, otherwise } if special(ty) || special(&self.types.of(then)) || special(&self.types.of(otherwise)) => {
                if !(ty.is_number() || *ty == Ty::Char) {
                    return None;
                }
                let cond = self.condition(cond);
                let (then, otherwise) = (self.convert(then, ty), self.convert(otherwise, ty));
                Some(Expr::Ternary { cond: Part::new(cond), then: Part::new(then), otherwise: Part::new(otherwise) })
            }
            // `a < b <= c`: each comparison, and all of them
            Expr::Chain { operands, ops } if operands.iter().any(|o| special(&self.types.of(o))) => {
                let mut all: Option<Expr> = None;
                for (i, op) in ops.iter().enumerate() {
                    let one = Expr::Binary { left: Part::new(operands[i].clone()), op: op.clone(), right: Part::new(operands[i + 1].clone()) };
                    all = Some(match all {
                        Some(before) => Expr::Binary { left: Part::new(before), op: Token::AndAnd, right: Part::new(one) },
                        None => one,
                    });
                }
                all.map(|e| self.expr(&e))
            }
            // abs, min and max
            Expr::Call { name, args } if super::runtime::typed_builtin(name) && !self.made_by_program(name) && args.iter().any(|a| special(&self.types.of(a))) => {
                if !special(ty) {
                    // with a float: as floats
                    let args = args.iter().map(|a| self.convert(a, &Ty::Float)).collect();
                    return Some(call(name, args));
                }
                let mut values: Vec<Expr> = args.iter().map(|a| self.convert(a, ty)).collect();
                Some(match (name.as_str(), ty) {
                    ("abs", t) if t.is_unsigned() => values.remove(0),
                    ("abs", _) => {
                        values.push(self.wide_temp());
                        self.wide("abs", ty, values)
                    }
                    (_, Ty::U32) => call(&format!("__sf_u32_{name}"), values),
                    _ => {
                        values.push(self.wide_temp());
                        values.push(int(i64::from(!ty.is_unsigned())));
                        self.wide(name, ty, values)
                    }
                })
            }
            _ => None,
        }
    }

    /// `base ** power`, of type `ty`, written at `at`.
    fn power(&mut self, base: &Expr, power: &Expr, ty: &Ty, at: &str) -> Expr {
        if ty.is_float() {
            let (base, power) = (self.convert(base, &Ty::Float), self.convert(power, &Ty::Float));
            let result = call("pow", vec![base, power]);
            return if *ty == Ty::F32 { cast(result, Type::F32) } else { result };
        }
        let message = Expr::Literal(Literal::String(format!("error: a whole number to a negative power at {at}\\n").into()));
        let (base, power) = (self.convert(base, ty), self.convert(power, &Ty::Int));
        if ty.is_wide() {
            let out = self.wide_temp();
            self.wide("pow", ty, vec![base, power, out, message])
        } else {
            call("__sf_pow_int", vec![base, power, message])
        }
    }

    /// `left op right` lowered, if a side is a `u32` or a 64-bit number; `at` is where a division
    /// is written.
    fn number_binary(&mut self, left: &Expr, op: &Token, right: &Expr, at: Option<&Name>) -> Option<Expr> {
        let special = |t: &Ty| t.beyond_int();
        let (l, r) = self.types.sides(left, right);
        // `&&` and `||`: whether each side is something other than zero
        if matches!(op, Token::AndAnd | Token::OrOr) {
            if !(l.is_wide() || r.is_wide()) {
                return None;
            }
            let (a, b) = (self.condition(left), self.condition(right));
            return Some(bin(a, op.clone(), b));
        }
        // (`xs[n]` of a list, `*(xs + n)`, isn't arithmetic)
        if !(special(&l) || special(&r)) || l.is_record() || r.is_record() || matches!(l, Ty::Cell(_)) || matches!(r, Ty::Cell(_)) {
            return None;
        }
        // a pointer moved by one: by an int (an index is turned into one by `checked`)
        if l.is_ptr() || r.is_ptr() {
            if matches!(right, Expr::Bounds { .. }) {
                return None;
            }
            return match op {
                Token::Plus | Token::Minus if l.is_ptr() && special(&r) => {
                    let base = self.expr(left);
                    Some(self.moved_far(base, &l, op, right))
                }
                Token::Plus if r.is_ptr() && special(&l) && self.calls_nothing(left) && self.calls_nothing(right) => {
                    let base = self.expr(right);
                    Some(self.moved_far(base, &r, op, left))
                }
                Token::Plus if r.is_ptr() && special(&l) => {
                    let (a, b) = (self.convert(left, &Ty::Int), self.expr(right));
                    Some(bin(a, Token::Plus, b))
                }
                _ => None,
            };
        }
        // a character moved by a number is a character: the number as an int
        if matches!(op, Token::Plus | Token::Minus) && (l == Ty::Char) != (r == Ty::Char) && !l.is_float() && !r.is_float() {
            let (a, b) = (self.convert(left, &Ty::Int), self.convert(right, &Ty::Int));
            return Some(bin(a, op.clone(), b));
        }
        let message = Expr::Literal(Literal::String(format!("error: division by zero at {}\\n", at.map_or("", |at| at.as_str())).into()));
        let located = |e: Expr| match at {
            Some(at) => Expr::At { expr: Part::new(e), at: at.clone() },
            None => e,
        };
        let common = Ty::arith(&l, &r);
        let comparison = matches!(op, Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual | Token::EqualEqual | Token::BangEqual);
        if comparison {
            if common.is_float() {
                let (a, b) = (self.convert(left, &Ty::Float), self.convert(right, &Ty::Float));
                return Some(bin(a, op.clone(), b));
            }
            // a signed number and a `u128`: no type holds both, so the sign is looked at first
            let signed = |t: &Ty| !t.promoted().is_unsigned();
            if l == Ty::U128 && signed(&r) {
                let (a, b) = (self.convert(right, &Ty::I128), self.convert(left, &Ty::U128));
                return Some(bin(int(0), op.clone(), call("__sf_big_cmp_mixed", vec![a, b, int(4)])));
            }
            if r == Ty::U128 && signed(&l) {
                let (a, b) = (self.convert(left, &Ty::I128), self.convert(right, &Ty::U128));
                return Some(bin(call("__sf_big_cmp_mixed", vec![a, b, int(4)]), op.clone(), int(0)));
            }
            // (a `u64` and a signed number of 64 bits or fewer: the same, not both made 128 bits)
            if common == Ty::I128
                && let Some(ty) = self.compared_as(left, right)
            {
                let (a, b) = (self.convert(left, &ty), self.convert(right, &ty));
                return Some(bin(self.wide("cmp", &ty, vec![a, b, int(i64::from(ty == Ty::I64))]), op.clone(), int(0)));
            }
            if common == Ty::I128 && l != Ty::I128 && r != Ty::I128 {
                if self.pointer == 8 && self.calls_nothing(left) && self.calls_nothing(right) {
                    return Some(if signed(&l) { self.mixed(left, op, right) } else { self.mixed(right, &turned(op), left) });
                }
                if signed(&r) {
                    if self.calls_nothing(left) && self.calls_nothing(right) {
                        let (a, b) = (self.convert(right, &Ty::I64), self.convert(left, &Ty::U64));
                        return Some(bin(int(0), op.clone(), call("__sf_wide_cmp_mixed", vec![a, b])));
                    }
                } else if signed(&l) {
                    let (a, b) = (self.convert(left, &Ty::I64), self.convert(right, &Ty::U64));
                    return Some(bin(call("__sf_wide_cmp_mixed", vec![a, b]), op.clone(), int(0)));
                }
            }
            let (a, b) = (self.convert(left, &common), self.convert(right, &common));
            return Some(if common == Ty::U32 {
                if matches!(op, Token::EqualEqual | Token::BangEqual) {
                    bin(a, op.clone(), b)
                } else {
                    // (with the top bit turned over, an int's comparison is a u32's)
                    let flip = |e: Expr| bin(e, Token::Caret, int(i64::from(i32::MIN)));
                    bin(flip(a), op.clone(), flip(b))
                }
            } else {
                bin(self.wide("cmp", &common, vec![a, b, int(i64::from(!common.is_unsigned()))]), op.clone(), int(0))
            });
        }
        match op {
            // `/` divides exactly: as floats
            Token::Slash => {
                let (a, b) = (self.convert(left, &Ty::Float), self.convert(right, &Ty::Float));
                Some(located(bin(a, Token::Slash, b)))
            }
            Token::Shl | Token::Shr => {
                let shifted = self.types.of(left).promoted();
                if !special(&shifted) {
                    // only the count: an int's shift
                    let (a, b) = (self.expr(left), self.convert(right, &Ty::Int));
                    return Some(bin(a, op.clone(), b));
                }
                let (a, count) = (self.convert(left, &shifted), self.convert(right, &Ty::Int));
                Some(match (&shifted, op) {
                    (Ty::U32, Token::Shl) => bin(a, Token::Shl, count),
                    // (by a number written: the int's shift, with the sign's copies taken off)
                    (Ty::U32, _) => match int_constant(&count) {
                        Some(0) => a,
                        Some(k @ 1..=31) => bin(bin(a, Token::Shr, int(k)), Token::Ampersand, int((1i64 << (32 - k)) - 1)),
                        _ => call("__sf_u32_shr", vec![a, count]),
                    },
                    (_, Token::Shl) => {
                        let out = self.wide_temp();
                        self.wide("shl", &shifted, vec![a, count, out])
                    }
                    _ => {
                        let out = self.wide_temp();
                        self.wide("shr", &shifted, vec![a, count, out, int(i64::from(!shifted.is_unsigned()))])
                    }
                })
            }
            Token::Plus | Token::Minus | Token::Star | Token::IntDiv | Token::Percent | Token::Ampersand | Token::Pipe | Token::Caret => {
                if common.is_float() {
                    let (a, b) = (self.convert(left, &Ty::Float), self.convert(right, &Ty::Float));
                    return Some(located(bin(a, op.clone(), b)));
                }
                // (more bits than it takes: worked out in 64, and made as wide as its type after)
                if common == Ty::I128 {
                    let whole = Expr::Binary { left: Part::new(left.clone()), op: op.clone(), right: Part::new(right.clone()) };
                    let whole = if let Some(at) = at { Expr::At { expr: Part::new(whole), at: at.clone() } } else { whole };
                    if let Some(value) = self.converted_from_64(&whole, &common) {
                        return Some(value);
                    }
                }
                let (a, b) = (self.convert(left, &common), self.convert(right, &common));
                if common == Ty::U32 {
                    // (by a power of 2 written in the code: its bits, `x % 4` is `x & 3`, and
                    // `x / 4` the bits from the third up)
                    if matches!(op, Token::IntDiv | Token::Percent)
                        && let Some(k) = int_constant(&b)
                        && k > 0
                        && k & (k - 1) == 0
                    {
                        let n = i64::from(k.trailing_zeros());
                        return Some(match op {
                            Token::Percent => bin(a, Token::Ampersand, int(k - 1)),
                            _ if n == 0 => a,
                            _ => bin(bin(a, Token::Shr, int(n)), Token::Ampersand, int((1i64 << (32 - n)) - 1)),
                        });
                    }
                    // (one whose top bit is clear by a number written above 0, `(x >> 8) % 2001`:
                    // an int's division, the same)
                    if matches!(op, Token::IntDiv | Token::Percent) && never_negative(&a) && matches!(int_constant(&b), Some(k) if k > 0 && k <= i64::from(i32::MAX)) {
                        return Some(bin(a, op.clone(), b));
                    }
                    // (no error to give where `b` is a number other than 0)
                    let message = if matches!(int_constant(&b), Some(k) if k != 0) { cast(int(0), bytes()) } else { message };
                    return Some(match op {
                        Token::IntDiv => call("__sf_u32_div", vec![a, b, message]),
                        Token::Percent => call("__sf_u32_rem", vec![a, b, message]),
                        _ => bin(a, op.clone(), b),
                    });
                }
                let out = self.wide_temp();
                let signed = int(i64::from(!common.is_unsigned()));
                Some(match op {
                    Token::Plus => self.wide("add", &common, vec![a, b, out]),
                    Token::Minus => self.wide("sub", &common, vec![a, b, out]),
                    Token::Star => self.wide("mul", &common, vec![a, b, out]),
                    Token::Ampersand => self.wide("and", &common, vec![a, b, out]),
                    Token::Pipe => self.wide("or", &common, vec![a, b, out]),
                    Token::Caret => self.wide("xor", &common, vec![a, b, out]),
                    Token::IntDiv => self.wide("div", &common, vec![a, b, out, signed, int(0), message]),
                    _ => self.wide("div", &common, vec![a, b, out, signed, int(1), message]),
                })
            }
            _ => None,
        }
    }

    /// The text of the lowered number `value` (a `u32` or a 64-bit number, of type `ty`) for
    /// placeholder `hole`: the runtime writes it, as wide as the placeholder says. With decimals
    /// (`{:.2}`) it's shown as a float is: the float.
    fn number_text(&mut self, value: Expr, ty: &Ty, hole: Option<&Hole>) -> Expr {
        if hole.is_some_and(|h| h.precision.is_some() || h.conversion == Some('f')) {
            return self.converted(value, ty, &Ty::Float);
        }
        let width = hole.and_then(|h| h.width).unwrap_or(0);
        // (C's conversion says whether the number has a sign: `%lld`, `%llu`)
        let with_sign = hole.filter(|h| h.percent).map_or(!ty.is_unsigned(), |h| matches!(h.conversion, Some('d' | 'i')));
        let flag = |c: char, bit: i64| if hole.is_some_and(|h| h.flags.contains(c)) { bit } else { 0 };
        let flags = flag('0', 1) | flag('-', 2) | if with_sign { flag('+', 4) } else { 0 };
        let (base, upper) = match hole.and_then(|h| h.conversion) {
            Some('x') => (16, 0),
            Some('X') => (16, 1),
            Some('o') => (8, 0),
            Some('b') => (2, 0),
            _ => (10, 0),
        };
        let buffer = self.temp(Type::Array(Box::new(Type::U8), width.max(130) + 2));
        let out = cast(address_of(Expr::Variable(buffer.into())), bytes());
        let signed = int(i64::from(with_sign));
        if matches!(ty, Ty::I64 | Ty::U64) && base == 10 && width == 0 && flags & 4 == 0 {
            return call("__sf_wide_plain", vec![value, signed, out]);
        }
        let args = vec![value, signed, int(base), int(upper), int(width as i64), int(flags), out];
        if *ty == Ty::U32 { call("__sf_u32_text", args) } else { self.wide("text", ty, args) }
    }

    /// Argument `a` of the C function `name`, as C takes it. A 64-bit number goes whole where
    /// registers hold one; on 32-bit systems `printf` and its kin get both halves (what `%lld`
    /// reads) and any other function the low half. A `u32` fills a 64-bit register with zeros
    /// above it, not its top bit.
    fn c_argument(&mut self, name: &str, a: &Expr, out: &mut Vec<Expr>) {
        let ty = self.types.of(a);
        // (said to be a 64-bit number's address: the variable it's in then needs no place in memory)
        let whole = |at: Expr| deref(cast(cast(at, pointer_to(Type::Float)), pointer_to(bytes())));
        if ty.is_float() && matches!(name, "printf" | "sprintf") {
            self.printed.floats.store(true, std::sync::atomic::Ordering::Relaxed);
            crate::ready::varies(&self.func);
        }
        if (ty.is_wide() || ty == Ty::U32) && c_double_function(name).is_some() {
            out.push(self.convert(a, &Ty::Float));
        } else if ty.is_wide() {
            let at = self.expr(a);
            if self.pointer == 8 {
                out.push(whole(at));
            } else if matches!(name, "printf" | "fprintf" | "sprintf" | "snprintf") {
                let at = self.settled(at);
                out.push(deref(at.clone()));
                out.push(deref(bin(at, Token::Plus, int(1))));
            } else {
                out.push(deref(cast(at, pointer_to(Type::Int))));
            }
        } else if ty == Ty::U32 && self.pointer == 8 {
            let value = self.expr(a);
            let place = self.wide_temp();
            out.push(whole(call("__sf_wide_from_u32", vec![place, value])));
        } else if ty == Ty::Str {
            // a string goes to C as its bytes
            out.push(self.c_text(a));
        } else if matches!(ty, Ty::Fn(..)) {
            out.push(self.c_function(a));
        } else {
            out.push(self.expr(a));
        }
    }

    /// Function `a` given to a C function (`qsort(a, n, 4, compare)`): the address of its code,
    /// which C calls with its own arguments only. A function written in the program is that as
    /// it is; a lambda that captures nothing gets a function that calls it with no value of its
    /// own.
    fn c_function(&mut self, a: &Expr) -> Expr {
        let mut written = a;
        while let Expr::At { expr, .. } = written {
            written = expr;
        }
        match written {
            Expr::Call { name, args } if name == structs::FUNCTION || (name == structs::CLOSURE && args.len() == 1) => {
                let Some(Expr::Literal(Literal::String(function))) = args.first() else { unreachable!("it names a function") };
                let code = if name == structs::CLOSURE {
                    if !self.c_lambdas.contains(function) {
                        self.c_lambdas.push(function.clone());
                    }
                    format!("__sf_c{function}")
                } else {
                    function.to_string()
                };
                call(FN_ADDRESS, vec![Expr::Literal(Literal::String(code.into()))])
            }
            _ => self.expr(a),
        }
    }

    /// The address `at` (of a 64-bit number) as a pointer to its halves that can be read twice:
    /// worked out once, before the statement, unless it's a variable's.
    fn settled(&mut self, at: Expr) -> Expr {
        let simple = match &at {
            Expr::Variable(_) => true,
            Expr::Unary { op: Token::Ampersand, expr } => matches!(**expr, Expr::Variable(_)),
            _ => false,
        };
        if simple {
            return cast(at, pointer_to(Type::Int));
        }
        let kept = self.temp(pointer_to(Type::Int));
        self.before.push(IRNode::Assign { name: kept.as_str().into(), value: cast(at, pointer_to(Type::Int)) });
        Expr::Variable(kept.into())
    }

    /// `e` as a bool, 1 or 0: whether it's something other than zero (a bool is one already).
    fn truth(&mut self, e: &Expr) -> Expr {
        if let Expr::Literal(Literal::Int(n)) = e {
            return int(i64::from(*n != 0));
        }
        let ty = self.types.of(e);
        let value = self.expr(e);
        if ty == Ty::Bool {
            return value;
        }
        if ty == Ty::Str {
            return bin(call("__sf_str_size", vec![value]), Token::BangEqual, int(0));
        }
        if ty.is_wide() {
            return self.wide("truth", &ty, vec![value]);
        }
        let zero = if ty.is_float() { Expr::Literal(Literal::Float(0.0)) } else { int(0) };
        bin(value, Token::BangEqual, zero)
    }

    /// Where field `field` is in struct `strukt`.
    fn offset(&mut self, strukt: &str, field: &str) -> i64 {
        self.layout(strukt).offsets[field]
    }

    /// The address of a field `offset` bytes into the struct at `base`, as a pointer to `ty`.
    fn at_offset(&mut self, base: Expr, offset: i64, ty: &Type) -> Expr {
        let ty = self.lower_type(ty);
        let base = cast(base, bytes());
        let moved = if offset == 0 { base } else { bin(base, Token::Plus, int(offset)) };
        cast(moved, pointer_to(ty))
    }

    /// The struct a view (at `view`) sees.
    fn view_data(&self, view: Expr) -> Expr {
        deref(cast(view, pointer_to(bytes())))
    }

    /// The number of the struct a view (at `view`) sees.
    fn view_id(&self, view: Expr) -> Expr {
        deref(cast(bin(cast(view, bytes()), Token::Plus, int(self.pointer)), pointer_to(Type::Int)))
    }

    /// The type new type `t` is made from, if it's one.
    fn newtype(&self, t: &Ty) -> Option<Type> {
        match t {
            Ty::Struct(name) => self.defs.newtype(name).cloned(),
            _ => None,
        }
    }

    /// The value `e` is, or holds if it's a new type.
    fn unwrap(&mut self, e: &Expr) -> Expr {
        let ty = self.types.of(e);
        let lowered = self.expr(e);
        match self.newtype(&ty) {
            Some(base) => self.value_at(lowered, &base),
            None => lowered,
        }
    }

    /// The value of type `base` held by the new type at `at` (lowered).
    fn value_at(&mut self, at: Expr, base: &Type) -> Expr {
        let lowered = self.lower_type(base);
        deref(cast(at, pointer_to(lowered)))
    }

    /// A new `newtype` holding `value` (lowered).
    fn wrap(&mut self, newtype: &str, value: Expr) -> Expr {
        let target = self.temp_record(&Ty::Struct(newtype.into()));
        let function = self.literal_function(newtype, &[0], &[]);
        call(&function, vec![target, value])
    }

    /// The structs that fit trait `interface`, in the order they're declared (for a class: it,
    /// and those made from it).
    fn fitting(&mut self, interface: &str) -> Vec<Name> {
        if let Some(found) = self.fitting.get(interface) {
            return found.clone();
        }
        if self.defs.strukt(interface).is_some() {
            let mut found = vec![Name::from(interface)];
            found.extend(self.defs.subclasses(interface));
            return found;
        }
        let found: Vec<Name> = self
            .defs
            .structs
            .iter()
            .filter(|s| fit_problems(self.defs, self.types, &s.name, interface).is_empty())
            .map(|s| s.name.clone())
            .collect();
        self.fitting.insert(interface.into(), found.clone());
        found
    }

    // ---------------------------------------------------------------- functions and statements

    /// Function `name` lowered. One that makes strings along the way (`f(a + b)`) keeps them in
    /// hidden places, let go of wherever it returns: how many is known once it's been lowered, so
    /// it's then lowered again knowing it.
    /// Whether anything's made for the whole program so far: its functions, texts and names.
    fn made_any(&self) -> bool {
        !(self.generated.is_empty()
            && self.made.is_empty()
            && self.literals.is_empty()
            && self.array_functions.is_empty()
            && self.by_value.is_empty()
            && self.texts.is_empty()
            && self.shorts.is_empty()
            && self.text_data.is_empty()
            && self.function_values.is_empty()
            && self.c_lambdas.is_empty()
            && self.deferred.is_empty())
    }

    /// Nothing made for the whole program so far.
    fn forget_made(&mut self) {
        self.generated.clear();
        self.made.clear();
        self.literals.clear();
        self.array_functions.clear();
        self.by_value.clear();
        self.texts.clear();
        self.shorts.clear();
        self.text_data.clear();
        self.function_values.clear();
        self.c_lambdas.clear();
        self.deferred.clear();
    }

    /// The functions among `nodes` lowered on several threads, each where it is there; none for one
    /// that's `later` or makes something for the whole program (a text, a function that makes a
    /// struct): those are numbered in order, so it's lowered in its turn. So it's as if all were.
    /// (What one that's done was made from is let go of at once: the next is made where it was.)
    /// Each with what's said of its 64-bit numbers (see `wide_signature`).
    fn ahead(&self, nodes: &mut [IRNode], later: impl Fn(&str) -> bool + Sync) -> Vec<Option<(IRNode, Option<Signature>)>> {
        let threads = crate::fast::threads(nodes.len(), crate::fast::few(200));
        if threads < 2 {
            return Vec::new();
        }
        let mut types: Vec<Types> = (0..threads).map(|_| self.types.another()).collect();
        let own: Vec<std::sync::Mutex<Option<Lent>>> = types.iter_mut().map(|types| std::sync::Mutex::new(Some(Lent::new(self.clone(), types)))).collect();
        let begin = |i: usize| {
            let mut l = own[i].lock().unwrap().take().expect("one each").take();
            l.forget_made();
            l
        };
        let made = crate::fast::parts_mut_with(nodes, threads, begin, |l, part| {
            let each = part.iter_mut().map(|n| {
                let IRNode::Function { name, params, return_type, body } = n else { return None };
                if later(name) {
                    return None;
                }
                let function = l.function(name, params, return_type, body);
                if l.made_any() {
                    l.forget_made();
                    return None;
                }
                drop(std::mem::take(body));
                Some((function, if l.pointer == 8 { l.wide_signature(name, params) } else { None }))
            });
            each.collect::<Vec<_>>()
        });
        made.into_iter().flatten().collect()
    }

    /// See the function of this name.
    fn wide_signature(&self, name: &str, params: &[(Name, Type)]) -> Option<Signature> {
        wide_signature(name, params.iter().map(|(p, _)| (*p, self.types.var(&param_var(name, p)))), self.types.returns(name))
    }

    fn function(&mut self, name: &str, params: &[(Name, Type)], return_type: &Type, body: &[IRNode]) -> IRNode {
        self.hold_count = 0;
        let lowered = self.function_once(name, params, return_type, body);
        if self.holds == 0 {
            return lowered;
        }
        self.hold_count = self.holds;
        let lowered = self.function_once(name, params, return_type, body);
        self.hold_count = 0;
        lowered
    }

    /// The hidden variable holding the strings made along the way in the function being lowered.
    fn holds_var(&self) -> String {
        format!("{}_.held{VAR_NAME_EXTENSION}", self.func)
    }

    /// The function's hidden places for strings let go of what they hold (where it returns).
    fn release_held(&self) -> Option<IRNode> {
        (self.hold_count > 0).then(|| {
            let places = cast(address_of(Expr::Variable(self.holds_var().into())), pointer_to(bytes()));
            statement(call(STR_RELEASE_ALL, vec![places, int(self.hold_count as i64)]))
        })
    }

    /// Where `main` returns, the globals let go of the strings they hold (newest first), so that
    /// the program ends having given back every block it got. (A global whose value has a
    /// destructor isn't cleaned up: as when it's given a new value.)
    fn release_globals(&mut self) -> Vec<IRNode> {
        if self.func != "main" {
            return Vec::new();
        }
        let mut out = Vec::new();
        for name in self.global_order.clone().iter().rev() {
            let ty = self.types.var(name);
            if self.leave && self.only_frees(&ty, &mut Vec::new()) {
                continue;
            }
            if ty.counted() {
                out.push(statement(call(STR_RELEASE, vec![Expr::Variable(name.clone())])));
            } else if ty.in_memory() && self.types.needs_drop(&ty) && !self.types.has_destructor(&ty) {
                let function = self.drop_function(&ty);
                out.push(statement(call(&function, vec![cast(self.var_address(name), bytes())])));
            }
        }
        // (and the small blocks kept for reuse are freed: see `__sf_block` in `strings.sf`)
        if !self.leave {
            out.push(statement(call("__sf_blocks_free", Vec::new())));
        }
        out
    }

    fn function_once(&mut self, name: &str, params: &[(Name, Type)], return_type: &Type, body: &[IRNode]) -> IRNode {
        self.func = name.into();
        self.holds = 0;
        self.here = Name::default();
        self.nonnull.clear();
        self.addressed.clear();
        addressed(body, &mut self.addressed);
        let marker = |s: &IRNode| matches!(s, IRNode::Eval(Expr::At { expr, .. }) if matches!(**expr, Expr::Literal(Literal::Int(0))));
        self.lone_return = matches!(body.iter().filter(|s| !marker(s)).collect::<Vec<_>>()[..], [IRNode::Return(_)]);
        self.empty_first.clear();
        self.unset.clear();
        self.fresh.clear();
        self.filled.clear();
        self.temps.clear();
        self.pointer_params.clear();
        self.sret = None;
        let mut lowered = Vec::new();
        for (param, declared) in params {
            let var = param_var(name, param);
            let ty = self.types.var(&var);
            if ty.in_memory() {
                self.pointer_params.insert(var.into());
                lowered.push((param.clone(), pointer_to(self.area(&ty))));
            } else if mentions_record(&ty) {
                lowered.push((param.clone(), self.lower_type(&ty.declared())));
            } else if ty.counted() {
                // (a string or a function, whether its type is written or worked out: an address)
                lowered.push((param.clone(), bytes()));
            } else {
                lowered.push((param.clone(), declared.clone()));
            }
        }
        // a parameter whose value has a destructor is the function's to clean up (`self` isn't)
        self.flags.clear();
        let mut owned = Vec::new();
        let mut set_flags = Vec::new();
        let lent = self.lends.get(name).cloned().unwrap_or_default();
        for (i, (param, _)) in params.iter().enumerate() {
            let var = param_var(name, param);
            let ty = self.types.var(&var);
            if lent.get(i) == Some(&true) {
                // (a struct lent to it: the caller's)
            } else if param != "self" && ty.in_memory() && self.types.needs_drop(&ty) {
                // (one that only holds strings is always cleaned up: cleaning up an empty one
                // does nothing; one with a destructor, only while it holds its value)
                if self.types.has_destructor(&ty) {
                    let flag = self.temp(Type::Int);
                    self.flags.insert(var.as_str().into(), flag.as_str().into());
                    set_flags.push(IRNode::Assign { name: flag.into(), value: int(1) });
                }
                owned.push((var.into(), ty));
            } else if ty.counted() && assigns(body, &var) {
                // a string is the caller's to hold; a parameter that's given new values holds its own
                set_flags.push(statement(call(STR_RETAIN, vec![Expr::Variable(var.as_str().into())])));
                owned.push((var.into(), ty));
            }
        }
        // a lambda's function: what the lambda captured is in its value, the first parameter.
        // Each captured variable is a variable here too, set from there as the function starts
        // (one kept in memory is where it is in the value).
        if let Some(captured) = self.closures.get(name).cloned() {
            let env = Expr::Variable(param_var(name, structs::ENV).into());
            for (var, ty, offset) in self.capture_slots(&captured).0 {
                let at = bin(env.clone(), Token::Plus, int(offset));
                if ty.in_memory() {
                    let area = pointer_to(self.area(&ty));
                    self.temps.push(Local { name: var.clone(), ty: area.clone(), init: None, data: None });
                    set_flags.push(IRNode::Assign { name: var.clone(), value: cast(at, area) });
                    self.pointer_params.insert(var);
                } else {
                    let lowered = self.capture_type(&ty);
                    self.temps.push(Local { name: var.clone(), ty: lowered.clone(), init: None, data: None });
                    set_flags.push(IRNode::Assign { name: var, value: deref(cast(at, pointer_to(lowered))) });
                }
            }
        }
        self.returns = self.types.returns(name);
        self.in_place = None;
        let returns = if self.returns.in_memory() {
            let area = pointer_to(self.area(&self.returns.clone()));
            lowered.push((("__sf_ret").into(), area.clone()));
            self.sret = Some(param_var(name, "__sf_ret").into());
            // (the struct it returns, made in the caller's place, not copied there)
            if let Some(v) = self.returned_in_place(name, params, body) {
                self.temps.push(Local { name: v.clone(), ty: area.clone(), init: None, data: None });
                set_flags.push(IRNode::Assign { name: v.clone(), value: Expr::Variable(param_var(name, "__sf_ret").into()) });
                self.pointer_params.insert(v.clone());
                self.in_place = Some(v);
            }
            area
        } else if mentions_record(&self.returns) {
            self.lower_type(&self.returns.declared())
        } else {
            return_type.clone()
        };
        self.drop_scopes = vec![DropScope { owned, is_loop: false }];
        let mut out = set_flags;
        out.extend(self.statements(body));
        let owned = self.drop_scopes.last().map(|s| s.owned.clone()).unwrap_or_default();
        out.extend(self.clean_up_function(&owned));
        self.drop_scopes.clear();
        for (i, empty) in std::mem::take(&mut self.empty_first).into_iter().enumerate() {
            out.insert(i, empty);
        }
        if self.holds > 0 {
            // the hidden places for strings made along the way: empty to start with
            let held = self.holds_var();
            self.temps.push(Local { name: held.as_str().into(), ty: Type::Array(Box::new(bytes()), self.holds), init: None, data: None });
            let all = cast(address_of(Expr::Variable(held.into())), bytes());
            out.insert(0, statement(call(ZERO, vec![all, int(self.holds as i64 * self.pointer)])));
        }
        if !self.temps.is_empty() {
            out.insert(0, IRNode::VarDecl(std::mem::take(&mut self.temps)));
        }
        // (what a lambda captured has a name of its own there: its code may be put in that of the function it was captured in,
        // whose variable goes on being another. `for k in 0..n { total += times(xs, |x| x * k); }`)
        if let Some(captured) = self.closures.get(name) {
            super::by_cpu::renamed(&mut out, false, &|v| captured.iter().any(|c| c == v).then(|| format!("{name}.{v}")).map(Name::from));
        }
        IRNode::Function { name: name.into(), params: lowered, return_type: returns, body: out }
    }

    /// The local struct a function that returns one in the caller's place (`__sf_ret`) can make
    /// right there, not in its frame: every `return` gives that variable, declared with nothing
    /// in it, its type the function's, with nothing to clean up; and nothing the caller's place
    /// could be is read while it's made: the parameters are numbers, and the function calls
    /// nothing and names no global (C compilers' named return value). `Snake s = snake_new();`
    fn returned_in_place(&self, name: &str, params: &[(Name, Type)], body: &[IRNode]) -> Option<Name> {
        fn walk<'n>(nodes: &'n [IRNode], returns: &mut Vec<&'n Expr>, decls: &mut Vec<&'n Local>, exprs: &mut Vec<&'n Expr>) {
            for n in nodes {
                match n {
                    IRNode::Return(Some(e)) => returns.push(e),
                    IRNode::Return(None) => returns.push(&ZERO_LITERAL),
                    IRNode::VarDecl(locals) => decls.extend(locals.iter()),
                    IRNode::Loop { cond, body, step } => {
                        exprs.extend(cond.iter());
                        walk(body, returns, decls, exprs);
                        walk(step, returns, decls, exprs);
                    }
                    IRNode::If { cond, then_branch, else_branch } => {
                        exprs.push(cond);
                        walk(then_branch, returns, decls, exprs);
                        walk(else_branch.as_deref().unwrap_or_default(), returns, decls, exprs);
                    }
                    IRNode::Call { .. } | IRNode::Print { .. } => exprs.push(&CALL_MARK),
                    IRNode::Assign { value, .. } | IRNode::Eval(value) => exprs.push(value),
                    IRNode::Store { dst, value } => {
                        exprs.push(dst);
                        exprs.push(value);
                    }
                    _ => {}
                }
            }
        }
        fn calls_or_globals(e: &Expr) -> bool {
            match e {
                Expr::Call { .. } | Expr::Method { .. } => true,
                Expr::Variable(v) if v.starts_with(super::parser::GLOBAL_PREFIX) => true,
                _ => super::optimize::children(e).into_iter().any(calls_or_globals),
            }
        }
        let (mut returns, mut decls, mut exprs) = (Vec::new(), Vec::new(), Vec::new());
        walk(body, &mut returns, &mut decls, &mut exprs);
        let unwrap = |e: &Expr| -> Option<Name> {
            match e {
                Expr::Variable(v) => Some(v.clone()),
                Expr::At { expr, .. } => match &**expr {
                    Expr::Variable(v) => Some(v.clone()),
                    _ => None,
                },
                _ => None,
            }
        };
        let first = unwrap(returns.first()?)?;
        if !returns.iter().all(|e| unwrap(e).as_deref() == Some(first.as_str())) {
            return None;
        }
        let declared = decls.iter().filter(|l| l.name == first).count() == 1 && decls.iter().any(|l| l.name == first && l.init.is_none());
        let ty = self.types.var(&first);
        let plain = |t: &Ty| !t.in_memory() && !t.is_ptr() && !t.counted() && !mentions_record(t);
        let numbers = params.iter().all(|(p, _)| plain(&self.types.var(&param_var(name, p))));
        let quiet = !exprs.iter().any(|e| std::ptr::eq(*e, &CALL_MARK) || calls_or_globals(e));
        // (one of Surf's libraries' functions, which names none of the program's globals: what it
        // calls, and what its parameters point to, can't be the caller's place, which a caller
        // gives only where its other values don't name it (see `optimize::direct_results`); a
        // struct holding a list too, given its value once, so that nothing it held is let go of)
        let library = super::preprocess::library_function(name)
            || super::structs::method_parts(name).is_some_and(|(owner, _)| super::preprocess::library_struct(owner.split("_of_").next().unwrap_or(owner)));
        let once = assigned_times(body, &first) <= 1;
        let plain = numbers && quiet && !self.types.needs_drop(&ty);
        (declared && (plain || (library && once)) && ty == self.returns && !self.borrowed(&first)).then_some(first)
    }

    /// The statements of a block that's a scope of its own (a branch, or a loop's body if
    /// `is_loop`): its variables are cleaned up where it ends.
    fn scoped(&mut self, stmts: &[IRNode], is_loop: bool) -> Vec<IRNode> {
        self.drop_scopes.push(DropScope { owned: Vec::new(), is_loop });
        let mut out = self.statements(stmts);
        out.extend(self.clean_up_scope());
        self.drop_scopes.pop();
        out
    }

    /// Clean up the variables of the innermost scope (newest first), those still holding values.
    fn clean_up_scope(&mut self) -> Vec<IRNode> {
        let owned = self.drop_scopes.last().map(|s| s.owned.clone()).unwrap_or_default();
        self.clean_up(&owned)
    }

    /// Clean up `owned` (newest last) where it's still held; and run what a `defer` among them
    /// put off.
    fn clean_up(&mut self, owned: &[(Name, Ty)]) -> Vec<IRNode> {
        let mut out = Vec::new();
        for (var, ty) in owned.iter().rev() {
            if let Some(deferred) = self.deferred.get(var) {
                out.extend(deferred.iter().cloned());
                continue;
            }
            if ty.counted() {
                out.push(statement(call(STR_RELEASE, vec![Expr::Variable(var.clone())])));
                continue;
            }
            let function = self.drop_function(ty);
            let at = cast(self.var_address(var), bytes());
            let dropped = statement(call(&function, vec![at]));
            match self.flags.get(var) {
                Some(flag) => out.push(IRNode::If { cond: Expr::Variable(flag.clone()), then_branch: vec![dropped], else_branch: None }),
                None => out.push(dropped),
            }
        }
        out
    }

    /// Clean up the variables of every scope up to and including that of the loop `loops`
    /// loops out (`break` and `continue`), or of every scope (`return`, with `None`).
    /// The variable `e` is, if a function's `return e` can move it out: one of the function's own
    /// that's cleaned up as it returns (not one it's lent, nor a loop's view), of the type it
    /// returns, that holds strings or lists but has no destructor (whose moves `value_into`
    /// makes). Its value becomes the caller's as it is: not held once more for the caller, then
    /// let go of here.
    fn moved_out(&self, e: &Expr, returns: &Ty) -> Option<Name> {
        let Expr::Variable(v) = unmarked(e) else { return None };
        let ty = self.types.of(e);
        let movable = ty == *returns
            && (self.types.needs_drop(&ty) || ty.counted())
            && !self.types.has_destructor(&ty)
            && !self.flags.contains_key(v)
            && !self.borrowed(v)
            && !self.globals.contains(v)
            && self.drop_scopes.iter().any(|s| s.owned.iter().any(|(n, _)| n == v));
        movable.then(|| v.clone())
    }

    /// What's cleaned up as the function returns (see `clean_up_leaving`), but variable `moved`,
    /// whose value the function returns (see `moved_out`).
    fn clean_up_returning(&mut self, moved: Option<&str>) -> Vec<IRNode> {
        let mut taken = Vec::new();
        if let Some(v) = moved {
            for (i, scope) in self.drop_scopes.iter_mut().enumerate() {
                if let Some(at) = scope.owned.iter().position(|(n, _)| n == v) {
                    taken.push((i, at, scope.owned.remove(at)));
                }
            }
        }
        let cleanup = self.clean_up_leaving(None);
        for (i, at, owned) in taken.into_iter().rev() {
            self.drop_scopes[i].owned.insert(at, owned);
        }
        cleanup
    }

    fn clean_up_leaving(&mut self, loops: Option<usize>) -> Vec<IRNode> {
        // the outermost scope left
        let mut first = 0;
        let mut left = loops;
        for (i, scope) in self.drop_scopes.iter().enumerate().rev() {
            first = i;
            if scope.is_loop
                && let Some(n) = left.as_mut()
            {
                if *n == 0 {
                    break;
                }
                *n -= 1;
            }
        }
        let owned: Vec<(Name, Ty)> = self.drop_scopes[first..].iter().flat_map(|s| s.owned.iter().cloned()).collect();
        if loops.is_none() { self.clean_up_function(&owned) } else { self.clean_up(&owned) }
    }

    /// What a function does as it ends: `owned` cleaned up, and the strings in its hidden places let go of. `main`
    /// lets go of the globals too, or leaves all that to the system, which takes a program's memory back whole
    /// (quicker than a block at a time, and no code).
    fn clean_up_function(&mut self, owned: &[(Name, Ty)]) -> Vec<IRNode> {
        if self.func == "main" && self.leave {
            let seen: Vec<(Name, Ty)> = owned.iter().filter(|(var, ty)| self.deferred.contains_key(var) || !self.only_frees(ty, &mut Vec::new())).cloned().collect();
            let mut out = self.clean_up(&seen);
            out.extend(self.release_held());
            out.extend(self.release_globals());
            return out;
        }
        let mut out = self.clean_up(owned);
        out.extend(self.release_held());
        out.extend(self.release_globals());
        out
    }

    /// Whether variable `var` is a loop's that sees a value where its list keeps it.
    fn borrowed(&self, var: &str) -> bool {
        self.defs.borrowed.contains(var) && !self.loans.kept.contains(var)
    }

    /// Whether `name` is one of Surf's own lists, maps and sets.
    fn surfs_own(&self, name: &str) -> bool {
        !self.defs.own_collections && ["List<", "Map<", "Set<"].iter().any(|own| name.starts_with(own))
    }

    /// Whether cleaning up a value of type `t` does nothing but free memory: a string, a list, a map or a set, an
    /// array or a struct of such. (Not what has a destructor of the program's own, or may hold something that has:
    /// a lambda, a shared variable.)
    fn only_frees(&self, t: &Ty, seen: &mut Vec<Name>) -> bool {
        match t {
            Ty::Fn(..) => false,
            // (a list, a map or a set that variables share; of a class, it might hold one made from it)
            Ty::Cell(inner) => matches!(&**inner, Ty::Struct(s) if self.surfs_own(s)) && self.only_frees(inner, seen),
            Ty::Array(elem, _) => self.only_frees(elem, seen),
            Ty::Struct(s) => {
                if seen.contains(s) {
                    return true;
                }
                seen.push(*s);
                if let Some(e) = self.defs.enum_def(s) {
                    return e.variants.iter().flat_map(|v| &v.fields).all(|f| self.only_frees(&Ty::from_declared(&f.ty), seen));
                }
                let Some(def) = self.defs.strukt(s) else { return false };
                // (what a list, a map or a set holds is cleaned up with it)
                let holds = self.surfs_own(s);
                if !holds && self.defs.lineage(s).iter().any(|class| self.defs.methods.has(class, DESTRUCTOR)) {
                    return false;
                }
                self.defs.lineage(s).iter().all(|class| self.defs.strukt(class).is_some())
                    && def.fields.iter().all(|f| {
                        let mut ty = Ty::from_declared(&f.ty);
                        while holds && let Ty::Ptr(to) = ty {
                            ty = *to;
                        }
                        self.only_frees(&ty, seen)
                    })
            }
            _ => true,
        }
    }

    /// `copy` (the address of a value of type `t`, just copied) with the number of its class
    /// written, if `t` is a class others are made from or made from another: a copy into a place
    /// for a `Base` is a `Base`, whatever it was copied from.
    /// `value` (of type `t`, `size` bytes) copied to `place`; or, made by a function from values
    /// that are all numbers (`(x, y)`, `[a, b, c]`: see `by_value`), made there instead of in a
    /// temporary that's then copied, as what makes it reads only its arguments, which are worked
    /// out before it writes anything (`p = (p.1, p.0)` too).
    fn copy_into(&self, place: Expr, value: Expr, size: i64, t: &Ty) -> Expr {
        let mut made = &value;
        while let Expr::Cast { expr, .. } | Expr::At { expr, .. } = made {
            made = expr;
        }
        if let Expr::Call { name, args } = made
            && !args.is_empty()
            && self.by_value.contains(name)
            && !self.types.needs_drop(t)
        {
            let mut args = args.clone();
            args[0] = cast(place, bytes());
            return call(name, args);
        }
        call(COPY, vec![place, wide_from(value, t), int(size)])
    }

    fn stamped(&self, copy: Expr, t: &Ty) -> Expr {
        match t {
            Ty::Struct(s) if self.defs.is_polymorphic(s) => call(STAMP, vec![copy, int(self.defs.struct_id(s))]),
            _ => copy,
        }
    }

    /// Whether `e` is the `self` of the method being lowered (which may be a value of a class
    /// made from its own, when it's that class's method).
    fn is_self(&self, e: &Expr) -> bool {
        structs::method_parts(&self.func).is_some() && matches!(e, Expr::Variable(v) if *v == param_var(&self.func, "self"))
    }

    /// A hidden variable of type `ty` in the current function.
    fn temp(&mut self, ty: Type) -> String {
        let name = format!("{}_.t{}{VAR_NAME_EXTENSION}", self.func, self.temps.len() + 1);
        self.temps.push(Local { name: name.as_str().into(), ty, init: None, data: None });
        name
    }

    /// The string whose characters a `for` loop goes through (see `Parser::for_each`), if it's one: `at < len(text)`, whose body
    /// starts with `c = *(text + at)`.
    fn string_gone_through<'e>(&self, cond: &'e Expr, body: &[IRNode]) -> Option<&'e Name> {
        if let Expr::Binary { left, op: Token::Less, right } = unmarked(cond)
            && let Expr::Variable(at) = unmarked(left)
            && at.contains("_.at")
            && let Expr::Call { name, args } = unmarked(right)
            && name == "len"
            && let [text] = &args[..]
            && let Expr::Variable(text) = unmarked(text)
            && self.types.var(text) == Ty::Str
            && let Some(IRNode::Assign { name: c, value }) = body.first()
            && self.types.var(c) == Ty::Char
            && let Expr::Unary { op: Token::Star, expr } = unmarked(value)
            && let Expr::Binary { left, op: Token::Plus, right } = unmarked(expr)
            && matches!(unmarked(left), Expr::Variable(v) if v == text)
            && matches!(unmarked(right), Expr::Variable(v) if v == at)
        {
            return Some(text);
        }
        None
    }

    /// A `for` loop through the characters of the string in variable `text`, which stays as it is: from one character's bytes to
    /// the next's, where they are and how many worked out once. (`text[at]` would look for each from the string's start.)
    fn characters(&mut self, text: &str, body_written: &[IRNode], step_written: &[IRNode], out: &mut Vec<IRNode>) {
        let (first, many, place, c) = (self.temp(bytes()), self.temp(Type::Int), self.temp(Type::Int), self.temp(Type::Int));
        let var = |name: &Name| Expr::Variable(name.clone());
        let set = |name: &Name, value: Expr| IRNode::Assign { name: name.clone(), value };
        let held = self.expr(&Expr::Variable(text.into()));
        let start = self.c_bytes(held.clone());
        out.push(set(&Name::from(&first), start));
        out.push(set(&Name::from(&many), call("__sf_str_size", vec![held])));
        out.push(set(&Name::from(&place), int(0)));
        let at = bin(var(&Name::from(&first)), Token::Plus, var(&Name::from(&place)));
        let next = set(&Name::from(&place), bin(var(&Name::from(&place)), Token::Plus, int(1)));
        let starts = bin(bin(deref(at.clone()), Token::Ampersand, int(0xC0)), Token::BangEqual, int(0x80));
        let more = bin(var(&Name::from(&place)), Token::Less, var(&Name::from(&many)));
        let Some(IRNode::Assign { name: character, .. }) = body_written.first() else { unreachable!("see `string_gone_through`") };
        let mut top = vec![
            set(&Name::from(&c), deref(at.clone())),
            next.clone(),
            // (one of more bytes: those after its first go with it)
            IRNode::If {
                cond: bin(var(&Name::from(&c)), Token::GreaterEqual, int(0x80)),
                then_branch: vec![
                    set(&Name::from(&c), call("__sf_str_decode_slow", vec![bin(at, Token::Minus, int(1))])),
                    IRNode::Loop { cond: Some(more.clone()), body: vec![IRNode::If { cond: starts, then_branch: vec![IRNode::Break(0)], else_branch: None }, next], step: Vec::new() },
                ],
                else_branch: None,
            },
            set(character, cast(var(&Name::from(&c)), Type::Char)),
        ];
        self.nonnull.retain(|v| !assigns(body_written, v) && !assigns(step_written, v));
        let known = self.nonnull.clone();
        let written_at = self.here.clone();
        top.extend(self.scoped(&body_written[1..], true));
        self.nonnull = known.clone();
        self.here = written_at;
        let step = self.scoped(step_written, false);
        self.nonnull = known;
        out.push(IRNode::Loop { cond: Some(more), body: top, step });
    }

    /// The address of a new temporary struct (or view) of type `t`.
    fn temp_record(&mut self, t: &Ty) -> Expr {
        let area = self.area(t);
        address_of(Expr::Variable(self.temp(area).into()))
    }

    fn statements(&mut self, stmts: &[IRNode]) -> Vec<IRNode> {
        let mut out = Vec::new();
        let ends = self.early_ends(stmts);
        for (i, s) in stmts.iter().enumerate() {
            // `let s = ...`: a string variable declared, then given its first value
            if let (IRNode::VarDecl(locals), Some(IRNode::Assign { name, .. })) = (s, stmts.get(i + 1))
                && locals.iter().any(|l| l.name == *name && l.init.is_none())
                && self.types.var(name).counted()
            {
                self.unset.insert(name.clone());
            }
            if let (IRNode::VarDecl(locals), Some(IRNode::Assign { name, value })) = (s, stmts.get(i + 1))
                && locals.iter().any(|l| l.name == *name && l.init.is_none())
                && self.fills_whole(name, value)
            {
                self.filled.insert(name.clone());
            }
            // `let x = f(...)` for a struct that only holds strings: nothing to clean up first
            // (and `let x = t.field` copies a whole one into it: nothing to clear first either)
            if let (IRNode::VarDecl(locals), Some(IRNode::Assign { name, value })) = (s, stmts.get(i + 1))
                && locals.iter().any(|l| l.name == *name && l.init.is_none())
                && let ty = self.types.var(name)
                && ty.in_memory()
                && self.types.needs_drop(&ty)
                && !self.types.has_destructor(&ty)
            {
                self.fresh.insert(name.clone());
                if self.copied_and_kept(value, &ty) && !self.borrowed(name) {
                    self.filled.insert(name.clone());
                }
            }
            for room in super::room_ahead::before(s, self.types, self.defs) {
                self.stmt(&room, &mut out);
            }
            self.stmt(s, &mut out);
            if let IRNode::Assign { name, .. } = s {
                self.fresh.remove(name);
            }
            // (what nothing uses after this, let go of here)
            for (_, v) in ends.iter().filter(|(last, _)| *last == i) {
                if let Some(scope) = self.drop_scopes.last_mut()
                    && let Some(at) = scope.owned.iter().position(|(n, _)| n == v)
                {
                    let owned = scope.owned.remove(at);
                    out.extend(self.clean_up(&[owned]));
                }
            }
        }
        out
    }

    /// The variables of block `stmts` let go of before its end, each with its last statement (see `last_use`).
    fn early_ends(&self, stmts: &[IRNode]) -> Vec<(usize, Name)> {
        if super::runtime::is_runtime(&self.func) || super::preprocess::library_code(&self.func) {
            return Vec::new();
        }
        let look = super::last_use::Look { types: self.types, defs: self.defs, sees: &|v| self.loans.lent.contains(v) || self.defs.borrowed.contains(v), keeps: self.keeps, left: self.leave && self.func == "main" };
        super::last_use::ends(stmts, &look, &|v, ty| {
            matches!(ty, Ty::Cell(inner) if matches!(&**inner, Ty::Struct(s) if self.surfs_own(s)))
                && self.only_frees(ty, &mut Vec::new())
                && !self.loans.lent.contains(v)
                && !super::cells::is_cell(v)
        })
    }

    /// Statement `s` lowered, with what has to run before it (clearing the flags of variables
    /// moved out of) and after it (cleaning up the temporary values it made).
    fn stmt(&mut self, s: &IRNode, out: &mut Vec<IRNode>) {
        let outer = (std::mem::take(&mut self.before), std::mem::take(&mut self.after));
        let mut lowered = Vec::new();
        self.lower_stmt(s, &mut lowered);
        let mut all = std::mem::replace(&mut self.before, outer.0);
        let mut after = std::mem::replace(&mut self.after, outer.1);
        all.extend(lowered);
        // a temporary each run of the statement makes (not in a part that may not run) holds its
        // value when it's cleaned up: it needn't be emptied first, nor after (see `expr`)
        let sure: HashSet<Name> = after.iter().filter_map(emptied).filter(|t| surely_reached(&all, t)).map(str::to_string).map(Name::from).collect();
        if !sure.is_empty() {
            after.retain(|s| !emptied(s).is_some_and(|t| sure.contains(t)));
            self.empty_first.retain(|s| !emptied(s).is_some_and(|t| sure.contains(t)));
        }
        all.extend(after);
        out.extend(self.checks_first(all));
    }

    /// Statements `nodes` (one written statement, lowered) with the null checks of their pointer
    /// variables made before the statement that uses them, once, wherever that changes nothing:
    /// the variable is the same all through the statement, and the statement surely uses it. So
    /// the uses themselves are left plain (`a[i]` is `[a + i*4]`), and the variable is known not
    /// to be null in the statements after.
    fn checks_first(&mut self, nodes: Vec<IRNode>) -> Vec<IRNode> {
        if super::runtime::is_runtime(&self.func) {
            return nodes;
        }
        let mut out = Vec::with_capacity(nodes.len());
        // the variables checked so far, and not given a value since
        let mut checked: Vec<Name> = Vec::new();
        for mut node in nodes {
            // (a check that's a statement already: see a loop's condition)
            if let IRNode::Eval(Expr::Call { name, args }) = &node
                && name == NONNULL
                && let [Expr::Variable(v), _] = &args[..]
            {
                if !checked.contains(v) {
                    checked.push(v.clone());
                    out.push(node);
                }
                continue;
            }
            // the checks the statement surely makes (a loop's condition is worked out again
            // each time around: its checks stay where they are)
            let mut sure = Vec::new();
            match &node {
                IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::If { cond: value, .. } => sure_checks(value, &mut sure),
                IRNode::Return(Some(value)) if !self.lone_return => sure_checks(value, &mut sure),
                IRNode::Store { dst, value } => {
                    sure_checks(dst, &mut sure);
                    sure_checks(value, &mut sure);
                }
                IRNode::Call { args, .. } => args.iter().for_each(|a| sure_checks(a, &mut sure)),
                IRNode::Print { args, .. } => args.iter().for_each(|a| {
                    if let PrintArg::Expr(e) = a {
                        sure_checks(e, &mut sure);
                    }
                }),
                // (a function that's one `return` can be put where it's called: its value is
                // left as it is)
                _ => {}
            }
            for (v, at) in sure {
                if !checked.contains(&v) && self.keeps_its_value(&v) && !binds(&node, &v) {
                    out.push(IRNode::Eval(call(NONNULL, vec![Expr::Variable(v.clone()), at])));
                    checked.push(v);
                }
            }
            // (a statement with others inside: those were looked at when they were lowered)
            match &mut node {
                IRNode::If { cond, .. } => unchecked(cond, &checked),
                IRNode::Loop { .. } | IRNode::Function { .. } | IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) => {}
                IRNode::Assign { value, .. } | IRNode::Eval(value) | IRNode::Return(Some(value)) => unchecked(value, &checked),
                IRNode::Return(None) => {}
                IRNode::Store { dst, value } => {
                    unchecked(dst, &checked);
                    unchecked(value, &checked);
                }
                IRNode::Call { args, .. } => args.iter_mut().for_each(|a| unchecked(a, &checked)),
                IRNode::Print { args, .. } => args.iter_mut().for_each(|a| {
                    if let PrintArg::Expr(e) = a {
                        unchecked(e, &checked);
                    }
                }),
            }
            checked.retain(|v| !assigns(std::slice::from_ref(&node), v));
            out.push(node);
        }
        self.nonnull.extend(checked);
        out
    }

    /// Whether pointer variable `v` can only change where the function gives it a value: not a
    /// global (any call may change one), and its address isn't taken.
    fn keeps_its_value(&self, v: &str) -> bool {
        !self.globals.contains(v) && !self.addressed.contains(v)
    }

    fn lower_stmt(&mut self, s: &IRNode, out: &mut Vec<IRNode>) {
        match s {
            // where the statements after it are written (see `Parser::place_marker`)
            IRNode::Eval(Expr::At { expr, at }) if matches!(**expr, Expr::Literal(Literal::Int(0))) => self.here = at.clone(),
            IRNode::VarDecl(locals) => {
                let mut zeroes = Vec::new();
                let mut lowered = Vec::new();
                for local in locals {
                    let ty = self.types.var(&local.name);
                    // (the struct made in the caller's place: that's cleared, nothing is made here)
                    if self.in_place.as_deref() == Some(local.name.as_str()) {
                        let size = self.size(&ty);
                        let zeroed = call(ZERO, vec![Expr::Variable(local.name.clone()), int(size)]);
                        zeroes.push(statement(self.stamped(zeroed, &ty)));
                        continue;
                    }
                    if ty.in_memory() {
                        let size = self.size(&ty);
                        lowered.push(Local { name: local.name.clone(), ty: self.area(&ty), init: None, data: None });
                        let at = address_of(Expr::Variable(local.name.clone()));
                        if !self.filled.remove(&local.name) && !self.defs.c {
                            let zeroed = call(ZERO, vec![at.clone(), int(size)]);
                            zeroes.push(statement(self.stamped(zeroed, &ty)));
                        }
                        // a value with a destructor is cleaned up where its scope ends, once it has
                        // one; one that only holds strings, always (it starts out empty, and
                        // cleaning up an empty one does nothing)
                        if self.types.needs_drop(&ty) && !self.borrowed(&local.name) {
                            if self.types.has_destructor(&ty) {
                                let flag = self.temp(Type::Int);
                                self.flags.insert(local.name.clone(), flag.as_str().into());
                                zeroes.push(IRNode::Assign { name: flag.into(), value: int(0) });
                            }
                            if let Some(scope) = self.drop_scopes.last_mut() {
                                scope.owned.push((local.name.clone(), ty.clone()));
                            }
                        }
                        // `i64 big = 5;`: a 64-bit number's value written in the code
                        if ty.is_wide()
                            && let Some(Literal::Int(n)) = &local.init
                        {
                            // (a 128-bit one's upper half is its sign, as the zeroes above are or -1s)
                            let (low, high) = (int(i64::from(*n as i32)), int(i64::from((*n >> 32) as i32)));
                            zeroes.push(statement(self.wide_set(low, high, Some(at.clone()))));
                            if ty.parts() == 4 && *n < 0 {
                                let upper = bin(cast(at.clone(), pointer_to(Type::Int)), Token::Plus, int(2));
                                zeroes.push(statement(self.wide_set(int(-1), int(-1), Some(upper))));
                            }
                        }
                        // `Option<int> n = 5;`, `string? s = "text";`: an optional's value written in the code
                        if self.types.optional_inner(&ty).is_some()
                            && let Some(init) = &local.init
                        {
                            let mut set = Vec::new();
                            self.lower_stmt(&IRNode::Assign { name: local.name.clone(), value: Expr::Literal(init.clone()) }, &mut set);
                            zeroes.extend(set);
                        }
                        // `let m: Meters = 2.5;`: a new type's value written in the code
                        if let (Some(base), Some(init)) = (self.newtype(&ty), &local.init) {
                            let place = self.value_at(at, &base);
                            zeroes.push(IRNode::Store { dst: place, value: Expr::Literal(init.clone()) });
                        }
                    } else if mentions_record(&ty) {
                        lowered.push(Local { ty: self.lower_type(&ty.declared()), ..local.clone() });
                    } else if let (Ty::Enum(name), Some(Literal::String(text))) = (&ty, &local.init) {
                        // `Dir d = "up";`: the value of an enum of strings that the string names
                        lowered.push(Local { init: None, ..local.clone() });
                        zeroes.push(IRNode::Assign { name: local.name.clone(), value: int(self.enum_named(name, text)) });
                    } else if ty.counted() {
                        // a string: no string yet (or the text written for it), and let go of
                        // where its scope ends
                        lowered.push(Local { name: local.name.clone(), ty: bytes(), init: None, data: None });
                        match &local.init {
                            Some(Literal::String(text)) => {
                                let value = self.string_literal(text);
                                zeroes.push(IRNode::Assign { name: local.name.clone(), value });
                            }
                            _ if self.unset.contains(&local.name) => {}
                            // a list declared without values (`std::vector<int> xs;`): an empty one;
                            // and so a `WaitGroup` (Go's `var wg sync.WaitGroup;`)
                            _ if shared_name(&ty).is_some_and(|shared| self.defs.method(&shared, "new").is_some()) => {
                                let new = self.defs.method(&shared_name(&ty).unwrap_or_default(), "new").map(|m| m.function.clone()).unwrap_or_default();
                                zeroes.push(IRNode::Assign { name: local.name.clone(), value: call(&new, Vec::new()) });
                            }
                            _ => zeroes.push(IRNode::Assign { name: local.name.clone(), value: cast(int(0), bytes()) }),
                        }
                        // (a loop's string, seen where the list keeps it: not held)
                        if let Some(scope) = self.drop_scopes.last_mut()
                            && !self.loans.lent.contains(&local.name)
                        {
                            scope.owned.push((local.name.clone(), ty.clone()));
                        }
                    } else {
                        lowered.push(local.clone());
                    }
                }
                out.push(IRNode::VarDecl(lowered));
                out.extend(zeroes);
            }
            IRNode::Assign { name, value } => {
                let ty = self.types.var(name);
                // (what it's given is worked out first: `p = p.next` uses the `p` known so far)
                if ty.is_ptr() {
                    // (a string's bytes are somewhere, an empty one's too: `for b in text.bytes()`)
                    let bytes = matches!(unmarked(value), Expr::Method { receiver, method, args } if matches!(method.as_str(), "bytes" | "as_bytes") && args.is_empty() && self.types.of(receiver) == Ty::Str);
                    let value = self.value_into(value, &ty);
                    self.nonnull.remove(name);
                    if bytes && self.keeps_its_value(name) {
                        self.nonnull.insert(name.clone());
                    }
                    out.push(IRNode::Assign { name: name.clone(), value });
                } else if ty == Ty::Str && matches!(unmarked(value), Expr::Call { name: f, args } if f == super::strings::RESET && matches!(args.as_slice(), [Expr::Variable(v)] if v == name)) {
                    // (a string variable kept from round to round, made empty: see `strings::reused`)
                    out.push(IRNode::Assign { name: name.clone(), value: call(super::strings::RESET, vec![Expr::Variable(name.clone())]) });
                } else if ty == Ty::Str
                    && let Some(pieces) = self.pieces_added(value, name)
                {
                    self.lower_stmt(&IRNode::Assign { name: name.clone(), value: pieces }, out);
                } else if ty == Ty::Str
                    && let Some(parts) = added_to(value, &Expr::Variable(name.clone()))
                    && parts.iter().all(|part| matches!(self.types.of(part), Ty::Str | Ty::Char) && !super::lending::mentions(part, name))
                    && !self.unset.contains(name)
                    && !self.globals.contains(name)
                    && !self.addressed.contains(name)
                    && !super::cells::is_cell(name)
                {
                    // `s += t`, and `s = s + t + u`: each added to the string `s` holds, where it is
                    // if only `s` holds it (see `__sf_str_append`), which `s` gives up for the new one
                    for part in parts {
                        let value = if self.types.of(part) == Ty::Char {
                            let added = self.expr(part);
                            call("__sf_str_append_char", vec![Expr::Variable(name.clone()), added])
                        } else if let Some(n) = self.int_text(part) {
                            let n = self.expr(n);
                            call("__sf_str_append_int", vec![Expr::Variable(name.clone()), n])
                        } else if let Some((n, sign)) = self.wide_shown(part) {
                            let n = self.expr(n);
                            call("__sf_str_append_wide", vec![Expr::Variable(name.clone()), n, int(i64::from(sign))])
                        } else {
                            let added = self.string(part);
                            call("__sf_str_append", vec![Expr::Variable(name.clone()), added])
                        };
                        out.push(IRNode::Assign { name: name.clone(), value });
                    }
                } else if ty == Ty::Str
                    && !self.unset.contains(name)
                    && !super::cells::is_cell(name)
                    && let Some(added) = added_to(value, &Expr::Variable(name.clone()))
                    && let Some(statements) = self.appended_at(&Expr::Variable(name.clone()), &added)
                {
                    // (a global, or a variable whose address is taken)
                    out.extend(statements);
                } else if self.loans.lent.contains(name) {
                    let value = self.string_value(value);
                    out.push(IRNode::Assign { name: name.clone(), value });
                } else if ty.counted() {
                    // the new string is made (held once for the variable), then the one it held is let go of
                    self.list_wanted = list_name(&ty);
                    let value = self.string_owned(value);
                    self.list_wanted = None;
                    if self.unset.remove(name) {
                        out.push(IRNode::Assign { name: name.clone(), value });
                    } else {
                        let made = self.temp(bytes());
                        out.push(IRNode::Assign { name: made.as_str().into(), value });
                        out.push(statement(call(STR_RELEASE, vec![Expr::Variable(name.clone())])));
                        out.push(IRNode::Assign { name: name.clone(), value: Expr::Variable(made.into()) });
                    }
                } else if let Some(made) = self.array_in_place(name, value, &ty) {
                    out.push(statement(made));
                } else if self.fresh.contains(name) && self.copied_and_kept(value, &ty) && !self.borrowed(name) {
                    // `let s = t.field` for a struct that only holds strings: copied into the
                    // variable's own place, and each string it holds held once more there
                    self.fresh.remove(name);
                    let from = self.value_into_place(value, &ty);
                    let size = self.size(&ty);
                    let keep = self.keep_function(&ty);
                    let copied = call(COPY, vec![self.var_address(name), from, int(size)]);
                    out.push(statement(call(&keep, vec![cast(self.stamped(copied, &ty), bytes())])));
                } else if ty.in_memory() {
                    self.borrowing = self.borrowed(name);
                    let value = self.value_into(value, &ty);
                    self.borrowing = false;
                    let size = self.size(&ty);
                    // the new value is made, the one it held is cleaned up, then it holds the new one (as in Rust)
                    // (one just declared holds nothing yet)
                    let flag = self.flags.get(name).cloned();
                    let fresh = self.fresh.remove(name);
                    let owned = flag.is_some() || self.drop_scopes.iter().any(|s| s.owned.iter().any(|(v, _)| v == name));
                    let value = if owned && !fresh {
                        let made = self.temp(bytes());
                        out.push(IRNode::Assign { name: made.as_str().into(), value: cast(value, bytes()) });
                        out.extend(self.clean_up(&[(name.clone(), ty.clone())]));
                        Expr::Variable(made.into())
                    } else if *name == param_var(&self.func, "self") && self.pointer_params.contains(name) && self.types.needs_drop(&ty) {
                        // `*self = ...`: what's in the caller's place is cleaned up, as a store's is
                        let made = self.temp(bytes());
                        out.push(IRNode::Assign { name: made.as_str().into(), value: cast(value, bytes()) });
                        let function = self.drop_function(&ty);
                        out.push(statement(call(&function, vec![cast(self.var_address(name), bytes())])));
                        Expr::Variable(made.into())
                    } else if self.globals.contains(name) && self.types.needs_drop(&ty) && !self.types.has_destructor(&ty) {
                        // a global that holds strings lets go of them (it starts out empty)
                        let made = self.temp(bytes());
                        out.push(IRNode::Assign { name: made.as_str().into(), value: cast(value, bytes()) });
                        let function = self.drop_function(&ty);
                        out.push(statement(call(&function, vec![cast(self.var_address(name), bytes())])));
                        Expr::Variable(made.into())
                    } else {
                        value
                    };
                    let copied = self.copy_into(self.var_address(name), value, size, &ty);
                    out.push(statement(self.stamped(copied, &ty)));
                    if let Some(flag) = flag {
                        out.push(IRNode::Assign { name: flag, value: int(1) });
                    }
                } else {
                    let value = self.value_into(value, &ty);
                    out.push(IRNode::Assign { name: name.clone(), value });
                }
            }
            IRNode::Store { dst, value } => {
                let ty = self.types.of(dst);
                if ty == Ty::Str
                    && let Some(added) = added_to(value, dst)
                    && let Some(statements) = self.appended_at(dst, &added)
                {
                    // `p.text += t`: `t` added where the string is, as a variable's
                    out.extend(statements);
                } else if ty.counted() {
                    // a string kept in memory (a field, an array's value, `*p`)
                    self.list_wanted = list_name(&ty);
                    let value = self.string_owned(value);
                    self.list_wanted = None;
                    let at = self.address(dst);
                    out.push(statement(call(STR_SET, vec![cast(at, pointer_to(bytes())), value])));
                } else if ty.in_memory() {
                    let value = self.value_into(value, &ty);
                    let place = self.address(dst);
                    let size = self.size(&ty);
                    let (place, value) = if self.types.needs_drop(&ty) {
                        // the new value is made, the one there is cleaned up, then it's put there
                        let made = self.temp(bytes());
                        out.push(IRNode::Assign { name: made.as_str().into(), value: cast(value, bytes()) });
                        let at = self.temp(bytes());
                        out.push(IRNode::Assign { name: at.as_str().into(), value: cast(place, bytes()) });
                        let function = self.drop_function(&ty);
                        out.push(statement(call(&function, vec![Expr::Variable(at.as_str().into())])));
                        (Expr::Variable(at.into()), Expr::Variable(made.into()))
                    } else {
                        (place, value)
                    };
                    let copied = self.copy_into(place, value, size, &ty);
                    out.push(statement(self.stamped(copied, &ty)));
                } else {
                    let value = self.value_into(value, &ty);
                    out.push(IRNode::Store { dst: self.place(dst), value });
                }
            }
            IRNode::Print { args, newline } => self.print(args, *newline, out),
            // `delete p`: the destructor of what `p` points to, if it has one, then `free`
            IRNode::Call { name, args } if name == DELETE => {
                crate::ready::varies(&self.func);
                let pointer = self.expr(&args[0]);
                let class = match self.types.of(&args[0]) {
                    Ty::Ptr(inner) => match *inner {
                        Ty::Struct(s) => Some(s),
                        _ => None,
                    },
                    _ => None,
                };
                let given_back = |l: &mut Self, at: Expr| match &class {
                    Some(s) if l.small_blocks && !l.defs.is_polymorphic(s) => {
                        let size = l.size(&Ty::Struct(s.clone()));
                        call("__sf_delete_small", vec![cast(at, bytes()), int(size)])
                    }
                    _ => call("free", vec![at]),
                };
                // cleaning up the class the value really is (through a pointer to a `Base`, maybe a class made from it)
                let destructor = class.clone().and_then(|s| {
                    let any = std::iter::once(s).chain(self.defs.subclasses(&s).iter().map(Name::from)).any(|c| self.types.needs_drop(&Ty::Struct(c)));
                    if !any {
                        None
                    } else if self.defs.is_polymorphic(&s) {
                        Some(self.drop_dispatcher(&s))
                    } else {
                        Some(self.drop_function(&Ty::Struct(s)))
                    }
                });
                match destructor {
                    Some(function) => {
                        let at = self.temp(pointer_to(Type::U8));
                        out.push(IRNode::Assign { name: at.as_str().into(), value: pointer });
                        out.push(statement(call(&function, vec![Expr::Variable(at.as_str().into())])));
                        let free = given_back(self, Expr::Variable(at.into()));
                        out.push(statement(free));
                    }
                    None => {
                        let free = given_back(self, pointer);
                        out.push(statement(free));
                    }
                }
            }
            // Rust's `drop(x)`: what `x` holds is let go of now (with a channel's last `Sender`, it
            // closes; with a lock's guard, the lock is)
            IRNode::Call { name, args } if name == "drop" && !self.made_by_program(name) && matches!(args.as_slice(), [Expr::Variable(_)]) => {
                let Some(Expr::Variable(var)) = args.first() else { unreachable!("checked above") };
                let ty = self.types.var(var);
                if ty.counted() {
                    out.push(statement(call(STR_RELEASE, vec![Expr::Variable(var.clone())])));
                    out.push(IRNode::Assign { name: var.clone(), value: cast(int(0), bytes()) });
                } else if let Some(flag) = self.flags.get(var).cloned() {
                    let function = self.drop_function(&ty);
                    let at = cast(self.var_address(var), bytes());
                    out.push(IRNode::If { cond: Expr::Variable(flag.clone()), then_branch: vec![statement(call(&function, vec![at]))], else_branch: None });
                    out.push(IRNode::Assign { name: flag, value: int(0) });
                } else if ty.in_memory() && self.types.needs_drop(&ty) && self.drop_scopes.iter().any(|s| s.owned.iter().any(|(v, _)| v == var)) {
                    // (one that only holds strings: emptied)
                    let function = self.drop_function(&ty);
                    let at = cast(self.var_address(var), bytes());
                    out.push(statement(call(&function, vec![at.clone()])));
                    let size = self.size(&ty);
                    out.push(statement(call(ZERO, vec![at, int(size)])));
                }
            }
            IRNode::Call { name, args } => {
                let e = self.call(name, args);
                // (a string it gives that nobody takes is let go of when the function ends)
                let e = if self.made_by_program(name) && self.types.returns(name).counted() { self.held(e) } else { e };
                out.push(statement(e));
            }
            IRNode::Eval(e) => {
                let e = match self.made_in_list(e).or_else(|| self.written_in_row(e)) {
                    Some(made) => made,
                    None => self.expr(e),
                };
                out.push(statement(e));
            }
            // the value is worked out, then what the function holds is cleaned up, then it returns
            IRNode::Return(Some(e)) => match self.sret.clone() {
                // (the struct made in the caller's place is there already)
                Some(ret) if self.in_place.is_some() => {
                    let cleanup = self.clean_up_leaving(None);
                    out.append(&mut self.after);
                    out.extend(cleanup);
                    out.push(IRNode::Return(Some(Expr::Variable(ret))));
                    let _ = e;
                }
                Some(ret) => {
                    let returns = self.returns.clone();
                    // (a variable the function cleans up as it returns: moved out as it is)
                    let moved = self.moved_out(e, &returns);
                    let value = if moved.is_some() { self.value_into_place(e, &returns) } else { self.value_into(e, &returns) };
                    let size = self.size(&returns);
                    let copied = self.copy_into(Expr::Variable(ret.clone()), value, size, &returns);
                    let copied = self.stamped(copied, &returns);
                    let cleanup = self.clean_up_returning(moved.as_deref());
                    if cleanup.is_empty() && self.after.is_empty() {
                        out.push(IRNode::Return(Some(copied)));
                    } else {
                        out.push(statement(copied));
                        out.append(&mut self.after);
                        out.extend(cleanup);
                        out.push(IRNode::Return(Some(Expr::Variable(ret))));
                    }
                }
                None => {
                    let returns = self.returns.clone();
                    // (a string is the caller's from here: held once for it)
                    self.list_wanted = list_name(&returns);
                    // (or a variable it cleans up as it returns, moved out as it is)
                    let moved = self.moved_out(e, &returns);
                    let value = if moved.is_some() && returns.counted() {
                        self.string_value(e)
                    } else if moved.is_some() {
                        self.value_into_place(e, &returns)
                    } else if returns.counted() {
                        self.string_owned(e)
                    } else {
                        self.value_into(e, &returns)
                    };
                    self.list_wanted = None;
                    let cleanup = self.clean_up_returning(moved.as_deref());
                    if cleanup.is_empty() && self.after.is_empty() {
                        out.push(IRNode::Return(Some(value)));
                    } else {
                        let lowered = if mentions_record(&returns) { self.lower_type(&returns.declared()) } else { returns.resolved().declared() };
                        let result = self.temp(lowered);
                        out.push(IRNode::Assign { name: result.as_str().into(), value });
                        out.append(&mut self.after);
                        out.extend(cleanup);
                        out.push(IRNode::Return(Some(Expr::Variable(result.into()))));
                    }
                }
            },
            IRNode::Return(None) => {
                out.extend(self.clean_up_leaving(None));
                out.push(IRNode::Return(None));
            }
            IRNode::Break(n) => {
                out.extend(self.clean_up_leaving(Some(*n)));
                out.push(IRNode::Break(*n));
            }
            IRNode::Continue(n) => {
                out.extend(self.clean_up_leaving(Some(*n)));
                out.push(IRNode::Continue(*n));
            }
            // `defer`: what it runs is lowered here, and runs wherever its scope ends (see
            // `clean_up`): after what's declared before it, before what's declared after it is
            // cleaned up. (Nothing known here about pointers is known there.)
            IRNode::If { cond: Expr::Call { name, .. }, then_branch, .. } if name == structs::DEFER => {
                let known = std::mem::take(&mut self.nonnull);
                let body = self.scoped(then_branch, false);
                self.nonnull = known;
                let key = format!("{}{}", structs::DEFER, self.deferred.len());
                self.deferred.insert(key.as_str().into(), body);
                if let Some(scope) = self.drop_scopes.last_mut() {
                    scope.owned.push((key.into(), Ty::Void));
                }
            }
            IRNode::If { cond: written, then_branch: then_written, else_branch: else_written } => {
                let made = self.after.len();
                let mut cond = self.condition(written);
                // (what working the condition out makes is cleaned up before either branch, which
                // may leave the function or the loop before the statement's end: `if
                // n.__mod__(p).is_zero() { return false; }`)
                if self.after.len() > made {
                    let holds = self.temp(Type::Int);
                    let worked = vec![IRNode::Assign { name: holds.as_str().into(), value: cond }];
                    let mut cleanups: Vec<IRNode> = self.after.drain(made..).collect();
                    // (one the condition surely makes holds its value: see `stmt`)
                    let sure: HashSet<Name> = cleanups.iter().filter_map(emptied).filter(|t| surely_reached(&worked, t)).map(str::to_string).map(Name::from).collect();
                    if !sure.is_empty() {
                        cleanups.retain(|s| !emptied(s).is_some_and(|t| sure.contains(t)));
                        self.empty_first.retain(|s| !emptied(s).is_some_and(|t| sure.contains(t)));
                    }
                    out.extend(self.before.drain(..));
                    out.extend(worked);
                    out.extend(cleanups);
                    cond = Expr::Variable(holds.into());
                }
                // (what the condition surely checked is known from here on)
                self.nonnull.extend(self.surely_checked(&cond));
                // what's known in each branch: what was before, and what the condition says
                let known = self.nonnull.clone();
                self.nonnull.extend(self.not_null_when(written, true));
                let then_branch = self.scoped(then_written, false);
                self.nonnull = known.clone();
                self.nonnull.extend(self.not_null_when(written, false));
                let else_branch = else_written.as_ref().map(|b| self.scoped(b, false));
                // after it: what was known before and isn't given a value in either; and if the
                // first branch always leaves (`if p == null { return; }`), what holds when it's skipped
                self.nonnull = known;
                if leaves(then_written) {
                    self.nonnull.extend(self.not_null_when(written, false));
                }
                self.nonnull.retain(|v| !assigns(then_written, v) && !else_written.as_ref().is_some_and(|b| assigns(b, v)));
                out.push(IRNode::If { cond, then_branch, else_branch });
            }
            IRNode::Loop { cond: Some(cond), body, step } if self.string_gone_through(cond, body).is_some() => {
                let text = self.string_gone_through(cond, body).expect("checked").clone();
                self.characters(&text, body, step, out);
            }
            IRNode::Loop { cond: written, body: body_written, step: step_written } => {
                // (a variable given a value in the loop isn't known the next time around)
                self.nonnull.retain(|v| !assigns(body_written, v) && !assigns(step_written, v));
                let known = self.nonnull.clone();
                let made = self.after.len();
                let cond = written.as_ref().map(|c| self.condition(c));
                // (what working the condition out makes is cleaned up each time it's worked out)
                let cond_after: Vec<IRNode> = self.after.drain(made..).collect();
                if let Some(written) = written {
                    self.nonnull.extend(self.not_null_when(written, true));
                }
                // (the condition is worked out before each round: what it surely checks, the body
                // knows; and of a variable the loop doesn't change, that's checked once, before
                // the loop, and known after it too)
                let mut cond = cond;
                let mut known = known;
                if let Some(cond) = &mut cond {
                    let mut sure = Vec::new();
                    sure_checks(cond, &mut sure);
                    let mut once = Vec::new();
                    for (v, at) in sure {
                        if !self.keeps_its_value(&v) {
                            continue;
                        }
                        if !assigns(body_written, &v) && !assigns(step_written, &v) && !binds_in(cond, &v) {
                            self.before.push(IRNode::Eval(call(NONNULL, vec![Expr::Variable(v.clone()), at])));
                            known.insert(v.clone());
                            once.push(v.clone());
                        }
                        self.nonnull.insert(v);
                    }
                    unchecked(cond, &once);
                }
                // (the step comes after the body, or after a `continue` anywhere in it: it knows
                // what the body knew at its start)
                let at_start = self.nonnull.clone();
                // (and it's written where the loop is, not where the body's last statement is)
                let written_at = self.here.clone();
                let body = self.scoped(body_written, true);
                self.nonnull = at_start;
                self.here = written_at;
                // (a `do { ... } while (c)` ends in its step: out of the loop from there, no further)
                let step = self.scoped(step_written, true);
                self.nonnull = known;
                match cond {
                    // (a condition that makes values to clean up: worked out at the top of each
                    // round, which they're cleaned up after; the loop ends there if it fails)
                    Some(cond) if !cond_after.is_empty() => {
                        let holds = self.temp(Type::Int);
                        let mut top = vec![IRNode::Assign { name: holds.as_str().into(), value: cond }];
                        top.extend(cond_after);
                        top.push(IRNode::If { cond: bin(Expr::Variable(holds.into()), Token::EqualEqual, int(0)), then_branch: vec![IRNode::Break(0)], else_branch: None });
                        top.extend(body);
                        out.push(IRNode::Loop { cond: None, body: top, step });
                    }
                    cond => out.push(IRNode::Loop { cond, body, step }),
                }
            }
            other => out.push(other.clone()),
        }
    }

    /// The address of variable `var`, a struct or view.
    fn var_address(&self, var: &str) -> Expr {
        if self.pointer_params.contains(var) { Expr::Variable(var.into()) } else { address_of(Expr::Variable(var.into())) }
    }

    /// The address of place `place` (a variable, `*p`, `a[i]` or a field) holding a struct.
    fn address(&mut self, place: &Expr) -> Expr {
        match place {
            Expr::Variable(v) => self.var_address(v),
            Expr::Unary { op: Token::Star, expr } if self.types.of(expr).is_ptr() => {
                let at = self.expr(expr);
                self.used_pointer(expr, at, None)
            }
            Expr::Unary { op: Token::Star, expr } => self.expr(expr),
            Expr::Field { base, field } => self.field_address(base, field),
            other => self.expr(other),
        }
    }

    /// Place `place` (`*p`, `a[i]`, a field) holding something other than a struct, to store to.
    fn place(&mut self, place: &Expr) -> Expr {
        match place {
            Expr::Unary { op: Token::Star, expr } if self.types.of(expr).is_ptr() => {
                let at = self.expr(expr);
                deref(self.used_pointer(expr, at, None))
            }
            Expr::Unary { op: Token::Star, expr } => deref(self.expr(expr)),
            Expr::Field { base, field } => deref(self.field_address(base, field)),
            other => self.expr(other),
        }
    }

    // ---------------------------------------------------------------- expressions

    /// `e` lowered; a struct (or view) is its address. A new value with a destructor made here
    /// (a struct or array written out, or returned by a call) that nothing takes over (see
    /// `value_into`) is a temporary: it's cleaned up after the statement.
    fn expr(&mut self, e: &Expr) -> Expr {
        // (a struct worked out where a division is written: what's made is the mark's value, taken
        // over or a temporary as that is)
        if let Expr::At { expr: inner, at } = e
            && self.types.of(e).in_memory()
            && !self.types.of(e).is_wide()
        {
            return match self.expr(inner) {
                lowered @ Expr::Binary { .. } => Expr::At { expr: Part::new(lowered), at: at.clone() },
                lowered => lowered,
            };
        }
        let consumed = std::mem::take(&mut self.consuming);
        self.last_temp = None;
        let lowered = self.lower_expr(e);
        let made = matches!(unmarked(e), Expr::StructLit { heap: Heap::No, .. } | Expr::Call { .. } | Expr::Method { .. } | Expr::ArrayLit { .. } | Expr::Variant { .. });
        if !consumed
            && made
            && let Some(at) = self.last_temp.take()
        {
            let ty = self.types.of(e);
            // (the temporary is this value's own only if the value is kept in memory: a call
            // that gives a number or a string may have made one for an argument, which isn't it)
            if ty.in_memory() && self.types.needs_drop(&ty) {
                let function = self.drop_function(&ty);
                self.after.push(statement(call(&function, vec![cast(at.clone(), bytes())])));
                // One that only holds strings may be in a part of the statement that doesn't
                // run (a side of `? :`), or run again (a loop): its place is empty before the
                // function's first statement and after each clean-up, and cleaning up an empty
                // place does nothing.
                if !self.types.has_destructor(&ty) {
                    let size = self.size(&ty);
                    let empty = statement(call(ZERO, vec![cast(at, bytes()), int(size)]));
                    self.after.push(empty.clone());
                    self.empty_first.push(empty);
                }
            }
        }
        lowered
    }

    fn lower_expr(&mut self, e: &Expr) -> Expr {
        if self.types.keep_row(e) {
            let lowered = self.lower_one(e);
            self.types.forget_row();
            return lowered;
        }
        self.lower_one(e)
    }

    fn lower_one(&mut self, e: &Expr) -> Expr {
        let ty = self.types.of(e);
        // a string: its value to look at (a new one is kept until the function ends)
        if ty.counted() {
            return self.string(e);
        }
        if let Some(lowered) = self.text_expr(e) {
            return lowered;
        }
        self.plain_expr(e, &ty)
    }

    /// `e` (of type `ty`) lowered, strings aside (see `string_value` and `text_expr`).
    fn plain_expr(&mut self, e: &Expr, ty: &Ty) -> Expr {
        let ty = ty.clone();
        if let Some(lowered) = self.newtype_expr(e, &ty) {
            return lowered;
        }
        if let Some(lowered) = self.number_expr(e, &ty) {
            return lowered;
        }
        match e {
            Expr::Variable(v) if ty.in_memory() => self.var_address(v),
            Expr::Variable(v) if ty == Ty::Int && self.defs.numbers.contains_key(v) => int(self.defs.numbers[v]),
            Expr::Variable(v) if matches!(ty, Ty::I64 | Ty::U64) && self.defs.wide_numbers.contains_key(v) => self.wide_constant(i128::from(self.defs.wide_numbers[v]), &ty),
            // `xs[i]`, written `*(xs + i)`: where a list's value number `i` is (counted from
            // the end if it's negative), or the program stops, saying where
            Expr::Binary { left, op: Token::Plus, right } if self.types.list_element(&self.types.of(left)).is_some() => {
                let element = self.types.list_element(&self.types.of(left)).unwrap_or(Ty::Unknown);
                let size = if element.in_memory() { self.size(&element) } else { self.size_align(&element.declared()).0 };
                let lowered = if element.in_memory() { self.area(&element) } else { self.capture_type(&element) };
                let list = self.before(std::slice::from_ref(right), |l| l.expr(left));
                let (index, at) = match &**right {
                    Expr::Bounds { index, at } => (self.near_index(index, at), at.clone()),
                    other => (self.near_index(other, &self.here.clone()), self.here.clone()),
                };
                // (an index written as a negative number)
                let back = match &index {
                    Expr::Literal(Literal::Int(n)) if *n < 0 => Some(-n),
                    Expr::Unary { op: Token::Minus, expr } => match &**expr {
                        Expr::Literal(Literal::Int(n)) if *n > 0 => Some(*n),
                        _ => None,
                    },
                    _ => None,
                };
                let (from, index) = match back {
                    Some(back) if i32::try_from(back).is_ok() => ("__sf_list_last", int(back)),
                    _ => ("__sf_list_at", index),
                };
                cast(call(from, vec![list, index, int(size), Expr::Literal(Literal::String(at))]), pointer_to(lowered))
            }
            // `len(xs)` of a list: its method
            Expr::Call { name, args }
                if name == "len"
                    && !self.made_by_program("len")
                    && args.len() == 1
                    && (self.types.list_element(&self.types.of(&args[0])).is_some() || self.types.map_types(&self.types.of(&args[0])).is_some() || self.types.set_element(&self.types.of(&args[0])).is_some() || self.types.queue_element(&self.types.of(&args[0])).is_some()) =>
            {
                self.method(&args[0], "len", &[])
            }
            // (how far a pointer is into an array, `p - a`: from its first value)
            Expr::Binary { left, op: Token::Minus, right } if matches!((self.types.of(left), self.types.of(right)), (Ty::Array(..), p) | (p, Ty::Array(..)) if p.is_ptr()) => {
                let sides = [left, right].map(|side| match self.types.of(side) {
                    Ty::Array(elem, _) => self.first_value(side, &elem),
                    _ => self.expr(side),
                });
                let [left, right] = sides;
                bin(left, Token::Minus, right)
            }
            // arrays: as a pointer to their first value (`a[i]`, its index checked; `a + 1`), and their length
            Expr::Binary { left, op: op @ (Token::Plus | Token::Minus), right } if matches!(self.types.of(left), Ty::Array(..)) => {
                let Ty::Array(elem, len) = self.types.of(left) else { unreachable!() };
                let first = self.first_value(left, &elem);
                let index = self.checked(right, Some(len));
                bin(first, op.clone(), index)
            }
            Expr::Binary { left, op, right } if matches!(&**right, Expr::Bounds { .. }) => {
                let base = self.expr(left);
                // (`p[i]`: where the index is written is where a null `p` is reported)
                let place = match &**right {
                    Expr::Bounds { at, .. } => Some(at.clone()),
                    _ => None,
                };
                let pointer = self.types.of(left);
                let base = if pointer.is_ptr() { self.used_pointer(left, base, place) } else { base };
                match &**right {
                    Expr::Bounds { index, .. } if pointer.is_ptr() && self.types.of(index).beyond_int() => self.moved_far(base, &pointer, op, index),
                    _ => bin(base, op.clone(), self.checked(right, None)),
                }
            }
            Expr::Bounds { index, .. } => self.index(index),
            Expr::Field { base, field } if field == "length" && self.types.of(base).array().is_some() => {
                int(self.types.of(base).array().unwrap().1 as i64)
            }
            Expr::Call { name, args } if name == "len" && !self.made_by_program("len") && args.len() == 1 && self.types.of(&args[0]).array().is_some() => {
                int(self.types.of(&args[0]).array().unwrap().1 as i64)
            }
            Expr::ArrayLit { elems, len, repeat, elem, .. } => {
                let elem = match elem {
                    Some(t) => Ty::from_declared(t),
                    None => ty.array().map(|(e, _)| e).unwrap_or(Ty::Int),
                };
                self.array_value(elems, *len, *repeat, &elem)
            }
            // what an optional holds: its `Some`'s value; anything else holds itself
            Expr::Field { base, field } if field == structs::VALUE => match self.types.optional_inner(&self.types.of(base)) {
                Some(_) => self.expr(&Expr::Field { base: base.clone(), field: structs::variant_field(structs::SOME, "0").into() }),
                None => self.expr(base),
            },
            // whether a pointer is something (`?Some`) or nothing; a value that's neither an
            // optional nor a pointer is always something
            Expr::Field { base, field } if structs::variant_tested(field).is_some() && !matches!(self.types.of(base).record(), Some(Ty::Struct(s)) if self.defs.enum_def(&s).is_some()) => {
                let some = structs::variant_tested(field) == Some(structs::SOME);
                if self.types.of(base).is_ptr() {
                    let pointer = self.expr(base);
                    bin(pointer, if some { Token::BangEqual } else { Token::EqualEqual }, int(0))
                } else {
                    int(i64::from(some))
                }
            }
            // whether an enum's value is a variant (a pattern's test)
            Expr::Field { base, field } if structs::variant_tested(field).is_some() => {
                let variant = structs::variant_tested(field).unwrap();
                let owner = match self.types.of(base).record() {
                    Some(Ty::Struct(s)) => s,
                    other => panic!("a variant's test on {other:?} reached `lower`"),
                };
                let value = self.defs.enum_def(&owner).and_then(|e| e.variant(variant)).map_or(0, |v| v.value);
                let at = self.expr(base);
                bin(self.enum_tag(at), Token::EqualEqual, int(value))
            }
            // what an enum's value knows of itself: `c.value`, `c.ordinal`
            Expr::Field { base, field } if matches!(self.types.of(base), Ty::Enum(_)) => {
                let Ty::Enum(name) = self.types.of(base) else { unreachable!() };
                self.enum_field(base, &name, field)
            }
            Expr::Field { base, field } => {
                let at = self.field_address(base, field);
                if ty.in_memory() { at } else { deref(at) }
            }
            Expr::Method { receiver, method, args } => self.method(receiver, method, args),
            Expr::StructLit { name: Some(name), fields, call, heap: Heap::Yes, .. } => self.heap(name, fields, *call),
            Expr::StructLit { name: Some(name), fields, call, .. } => self.literal(name, fields, *call),
            Expr::StructLit { name: None, .. } => panic!("a struct literal without a type reached `lower`"),
            Expr::Call { name, args } => self.call(name, args),
            // (Rust's `|x| *x > 1`: a lambda's value, the value itself, see `Types::lent_value`)
            Expr::Unary { op: Token::Star, expr } if self.types.lent_value(expr) => self.expr(expr),
            Expr::Unary { op: Token::Star, expr } if ty.in_memory() => {
                let at = self.expr(expr);
                self.used_pointer(expr, at, None)
            }
            // C's `*a`: an array's first value
            Expr::Unary { op: Token::Star, expr } if matches!(self.types.of(expr), Ty::Array(..)) => {
                let Ty::Array(elem, _) = self.types.of(expr) else { unreachable!() };
                deref(self.first_value(expr, &elem))
            }
            Expr::Unary { op: Token::Ampersand, expr } => match &**expr {
                // a struct's value is its address already
                inner if self.types.of(inner).in_memory() => self.expr(inner),
                Expr::Field { base, field } => self.field_address(base, field),
                inner => address_of(self.expr(inner)),
            },
            Expr::Binary { left, op: op @ (Token::EqualEqual | Token::BangEqual), right } if self.types.of(left).in_memory() => {
                let lt = self.types.of(left);
                let (a, b) = (self.expr(left), self.expr(right));
                let equal = match &lt {
                    Ty::Struct(s) => {
                        let f = self.equal_function(s);
                        call(&f, vec![a, b])
                    }
                    Ty::Array(elem, len) => {
                        let f = self.array_equal_function(elem, *len);
                        call(&f, vec![a, b])
                    }
                    _ => call(VIEW_EQUAL, vec![a, b]),
                };
                if *op == Token::EqualEqual { equal } else { bin(equal, Token::EqualEqual, int(0)) }
            }
            // two tuples in order: value by value (see `tuple_order`)
            Expr::Binary { left, op: op @ (Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual), right } if super::tuples::size_of(&self.types.of(left)).is_some() => {
                let Ty::Struct(tuple) = self.types.of(left) else { unreachable!("a tuple's type is a struct") };
                let (a, b) = (self.expr(left), self.expr(right));
                if let Some(f) = self.tuples_as_numbers(&tuple, op) {
                    return bin(call(&f, vec![a, b]), Token::BangEqual, int(0));
                }
                let f = self.tuple_order(&tuple);
                bin(call(&f, vec![a, b]), op.clone(), int(0))
            }
            Expr::Binary { left, op, right } => bin(self.expr(left), op.clone(), self.expr(right)),
            // `*p`: a null `p` stops the program, saying where
            Expr::Unary { op: Token::Star, expr } if self.types.of(expr).is_ptr() => {
                let at = self.expr(expr);
                deref(self.used_pointer(expr, at, None))
            }
            Expr::Unary { op, expr } => Expr::Unary { op: op.clone(), expr: Part::new(self.expr(expr)) },
            // `self` seen as the class it's made from (`super.area()`): the same address
            Expr::Cast { expr, ty: Type::Struct(_) } if self.types.of(expr).in_memory() => self.expr(expr),
            // `true`, `x as bool`, `bool(x)`
            Expr::Cast { expr, ty: Type::Bool } => self.truth(expr),
            Expr::Cast { expr, ty } => {
                let ty = self.lower_type(ty);
                cast(self.expr(expr), ty)
            }
            // (where something's written matters to what can fail there: a division, a power;
            // not in the functions written in the runtime's source, which divide by nothing that
            // can be 0)
            Expr::At { expr, at } => match self.expr(expr) {
                lowered @ Expr::Binary { .. } if !super::runtime::written(&self.func) => Expr::At { expr: Part::new(lowered), at: at.clone() },
                lowered => lowered,
            },
            // (one of two values that's an optional: each side as one)
            Expr::Ternary { cond, then, otherwise } if self.types.optional_inner(&ty).is_some() => Expr::Ternary {
                cond: Part::new(self.condition(cond)),
                then: Part::new(self.value_into_place(then, &ty)),
                otherwise: Part::new(self.value_into_place(otherwise, &ty)),
            },
            Expr::Ternary { cond, then, otherwise } => {
                let text = ty.is_ptr() && ty.is_text();
                let cond = self.condition(cond);
                let mut side = |e: &Expr| if text { self.c_side(e) } else { self.expr(e) };
                let (then, otherwise) = (side(then), side(otherwise));
                Expr::Ternary { cond: Part::new(cond), then: Part::new(then), otherwise: Part::new(otherwise) }
            }
            Expr::Chain { operands, ops } => Expr::Chain { operands: operands.iter().map(|o| self.expr(o)).collect(), ops: ops.clone() },
            Expr::Sizeof(t) => Expr::Sizeof(self.lower_type(t)),
            Expr::Bind { name, value, body } => self.bind(name, value, body),
            Expr::Variant { enum_name, variant, args } => self.variant(enum_name, variant, args),
            Expr::Literal(_) | Expr::Variable(_) => e.clone(),
        }
    }

    // ---------------------------------------------------------------- null
    //
    // A pointer that may be null is checked where it's used: `__sf_nonnull(p, at)` gives `p`, or
    // stops the program saying where (the runtime's function; the code generators make the check
    // in place when optimizing). A variable isn't checked again while it's known not to be null:
    // after a statement that surely used it (see `checks_first`), inside `if p != null { }`,
    // after `if p == null { return; }`, until it's given a new value.

    /// Pointer `e` (lowered: `pointer`) where it's used, checked not to be null; `at` is where
    /// (the statement, if not said).
    fn used_pointer(&mut self, e: &Expr, pointer: Expr, at: Option<Name>) -> Expr {
        // (the runtime's own code isn't checked: its pointers are the program's values)
        if super::runtime::is_runtime(&self.func) {
            return pointer;
        }
        let said = Expr::Literal(Literal::String(at.unwrap_or_else(|| self.here.clone())));
        match self.pointer_root(e) {
            None => pointer,
            Some(Some(v)) if self.nonnull.contains(&v) => pointer,
            // a variable (`p`, `p + 1`): the variable is what's checked, where it's read
            Some(Some(v)) => {
                let mut checked = pointer;
                if check_root(&mut checked, &v, &said) {
                    checked
                } else {
                    // (a shape not known here: looked at, then worked out)
                    let null = cast(call("__sf_null_used", vec![said]), pointer_to(Type::Infer));
                    Expr::Ternary { cond: Part::new(Expr::Variable(v)), then: Part::new(checked), otherwise: Part::new(null) }
                }
            }
            // (counted from a pointer checked where it was lowered: `p.items[i]` is `*(p.items + i)`)
            Some(None) if root_checked(&pointer) => pointer,
            // something read from memory, or a call's result (`a.next`, `*pp`, `find()`)
            Some(None) => call(NONNULL, vec![pointer, said]),
        }
    }

    /// The pointer variables `e` (lowered) surely checks, of those that keep their value.
    fn surely_checked(&self, e: &Expr) -> Vec<Name> {
        let mut sure = Vec::new();
        sure_checks(e, &mut sure);
        sure.into_iter().map(|(v, _)| v).filter(|v| self.keeps_its_value(v)).collect()
    }

    /// What decides whether pointer `e` is null: a variable (`p`, `p + 1`, `p as *u8`), something
    /// else (`Some(None)`: a call's result, a field), or nothing, when it can't be (`&x`, an
    /// array, `new`, a struct's own address).
    fn pointer_root(&self, e: &Expr) -> Option<Option<Name>> {
        // (an array is a place in memory, wherever it is: `p.items[i]` checks `p`, where the
        // field is reached)
        if !matches!(e, Expr::At { .. }) && matches!(self.types.of(e), Ty::Array(..)) {
            return None;
        }
        match e {
            Expr::At { expr, .. } => self.pointer_root(expr),
            // (a list's value: found, and checked to be there, by the runtime)
            Expr::Binary { left, op: Token::Plus, .. } if self.types.list_element(&self.types.of(left)).is_some() => None,
            // (a map's or a queue's value: found, or the program stopped, by its `__at__`)
            Expr::Method { receiver, method, .. } if method == "__at__" && !self.defs.own_collections && self.types.holds_values(&self.types.of(receiver)) => None,
            // (a shared variable's place is made where the variable is declared)
            Expr::Cast { expr, .. } if matches!(self.types.of(expr), Ty::Cell(_)) => None,
            Expr::Variable(v) if self.types.var(v).is_ptr() && !self.pointer_params.contains(v) => Some(Some(v.clone())),
            Expr::Variable(_) | Expr::Unary { op: Token::Ampersand, .. } | Expr::Literal(Literal::String(_)) | Expr::StructLit { .. } => None,
            Expr::Binary { left, op: Token::Plus | Token::Minus, .. } if self.types.of(left).is_ptr() || matches!(self.types.of(left), Ty::Array(..)) => self.pointer_root(left),
            Expr::Cast { expr, ty: Type::Pointer(_) } if self.types.of(expr).is_ptr() || matches!(self.types.of(expr), Ty::Array(..)) => self.pointer_root(expr),
            _ => Some(None),
        }
    }

    /// The pointer variables that aren't null when condition `cond` is true (or, with `!holds`,
    /// when it's false): `p`, `p != null`, and both sides of `&&` (of `||`, when false).
    fn not_null_when(&self, cond: &Expr, holds: bool) -> Vec<Name> {
        let null = |e: &Expr| match e {
            Expr::Literal(Literal::Int(0)) => true,
            Expr::Variant { enum_name, variant, .. } => enum_name == structs::OPTION && variant == structs::NONE,
            Expr::Cast { expr, ty: Type::Pointer(_) } => matches!(**expr, Expr::Literal(Literal::Int(0))),
            _ => false,
        };
        let pointer = |e: &Expr| match e {
            Expr::Variable(v) if self.types.var(v).is_ptr() && self.keeps_its_value(v) => Some(v.clone()),
            _ => None,
        };
        match cond {
            Expr::At { expr, .. } => self.not_null_when(expr, holds),
            Expr::Variable(_) if holds => pointer(cond).into_iter().collect(),
            Expr::Unary { op: Token::Bang, expr } => self.not_null_when(expr, !holds),
            Expr::Binary { left, op: Token::BangEqual, right } if holds => match (pointer(left), pointer(right)) {
                (Some(v), _) if null(right) => vec![v],
                (_, Some(v)) if null(left) => vec![v],
                _ => Vec::new(),
            },
            Expr::Binary { left, op: Token::EqualEqual, right } if !holds => match (pointer(left), pointer(right)) {
                (Some(v), _) if null(right) => vec![v],
                (_, Some(v)) if null(left) => vec![v],
                _ => Vec::new(),
            },
            Expr::Binary { left, op: Token::AndAnd, right } if holds => [self.not_null_when(left, true), self.not_null_when(right, true)].concat(),
            Expr::Binary { left, op: Token::OrOr, right } if !holds => [self.not_null_when(left, false), self.not_null_when(right, false)].concat(),
            _ => Vec::new(),
        }
    }

    // ---------------------------------------------------------------- enums
    //
    // An enum without data is a number: its value's. One with data is kept in memory as a struct
    // is: which variant it is (an int), then the variant's fields, laid out as a struct's are.

    /// The function giving the name of a value of enum `name` (its argument, the value's number)
    /// as C's text; `print` shows a value by it. With `text`, the function giving what a value
    /// of an enum of strings stands for (`Up = "UP"`), as a string.
    fn enum_text_function(&mut self, name: &str, text: bool) -> String {
        let function = format!("__sf_{}{}{name}", if text { 'v' } else { 'e' }, name.len());
        let def = self.defs.enum_def(name).unwrap_or_else(|| panic!("no enum `{name}` reached `lower`")).clone();
        let made = function.clone();
        self.generate(&made, vec![(("v").into(), Type::Int)], bytes(), move |l| {
            let v = Expr::Variable(param_var(&function, "v").into());
            let mut body = Vec::new();
            for variant in &def.variants {
                let shown = match (&variant.text, text) {
                    (Some(text), true) => l.string_literal(text),
                    (None, true) => l.string_literal(&variant.name),
                    (_, false) => Expr::Literal(Literal::String(variant.name.clone())),
                };
                body.push(IRNode::If { cond: bin(v.clone(), Token::EqualEqual, int(variant.value)), then_branch: vec![IRNode::Return(Some(shown))], else_branch: None });
            }
            let other = if text { cast(int(0), bytes()) } else { Expr::Literal(Literal::String(("?").into())) };
            body.push(IRNode::Return(Some(other)));
            body
        });
        made
    }

    /// The number of the value of enum `name` that's called `variant` (-1 if none is).
    fn enum_named(&self, name: &str, variant: &str) -> i64 {
        self.defs.enum_def(name).and_then(|e| e.variant(variant)).map_or(-1, |v| v.value)
    }

    /// The name of enum value `value` (lowered), of enum `name`: C's text.
    fn enum_name(&mut self, name: &str, value: Expr) -> Expr {
        let function = self.enum_text_function(name, false);
        call(&function, vec![value])
    }

    /// What enum value `e` (of enum `name`) knows of itself by `field` (see `Types::enum_field`).
    fn enum_field(&mut self, e: &Expr, name: &str, field: &str) -> Expr {
        let def = self.defs.enum_def(name).unwrap_or_else(|| panic!("no enum `{name}` reached `lower`")).clone();
        let value = self.expr(e);
        match field {
            "value" if def.of_strings() => {
                let function = self.enum_text_function(name, true);
                call(&function, vec![value])
            }
            "value" => value,
            // where it is among the enum's values
            "ordinal" => {
                let numbered = def.variants.iter().enumerate().all(|(i, v)| v.value == i as i64);
                if numbered {
                    return value;
                }
                let at = self.temp(Type::Int);
                self.before.push(IRNode::Assign { name: at.as_str().into(), value });
                let mut place = int(0);
                for (i, v) in def.variants.iter().enumerate().rev() {
                    place = Expr::Ternary { cond: Part::new(bin(Expr::Variable(at.as_str().into()), Token::EqualEqual, int(v.value))), then: Part::new(int(i as i64)), otherwise: Part::new(place) };
                }
                place
            }
            // its name, as a string (a new one)
            _ => call("__sf_str_of_c", vec![self.enum_name(name, value)]),
        }
    }

    /// `Color(n)`, `n as Color`: the value of enum `name` with number `e`, which must be one of
    /// its values' (checked as the program runs, unless it's written in the code); `at` is
    /// where it's written.
    fn enum_from(&mut self, e: &Expr, name: &str, at: &str) -> Expr {
        let def = self.defs.enum_def(name).unwrap_or_else(|| panic!("no enum `{name}` reached `lower`")).clone();
        let value = self.expr(e);
        if matches!(self.types.of(e), Ty::Enum(_)) || matches!(int_constant(e), Some(n) if def.variants.iter().any(|v| v.value == n)) {
            return value;
        }
        let function = format!("__sf_f{}{name}", name.len());
        let made = function.clone();
        let owner = name.to_string();
        self.generate(&made, vec![(("n").into(), Type::Int), (("at").into(), bytes())], Type::Int, move |_| {
            let n = Expr::Variable(param_var(&function, "n").into());
            let mut body: Vec<IRNode> = def
                .variants
                .iter()
                .map(|v| IRNode::If { cond: bin(n.clone(), Token::EqualEqual, int(v.value)), then_branch: vec![IRNode::Return(Some(n.clone()))], else_branch: None })
                .collect();
            let said = vec![n.clone(), Expr::Literal(Literal::String(owner.into())), Expr::Variable(param_var(&function, "at").into())];
            body.push(statement(call(super::runtime::ENUM_NO_VALUE, said)));
            body.push(IRNode::Return(Some(n)));
            body
        });
        call(&made, vec![value, Expr::Literal(Literal::String(at.into()))])
    }

    /// A value of enum `name`: variant `variant`, with its data `args`.
    fn variant(&mut self, name: &str, variant: &str, args: &[(Option<Name>, Expr)]) -> Expr {
        // nothing (`null`, `None`) by itself: a pointer to nothing
        if name == structs::OPTION && variant == structs::NONE && self.defs.enum_def(name).is_none() {
            return cast(int(0), bytes());
        }
        // `Some(x)`: a value of the optional type of what `x` is (a pointer is its own optional)
        if name == structs::OPTION && variant == structs::SOME && self.defs.enum_def(name).is_none() {
            let Some((_, value)) = args.first() else { return int(0) };
            let whole = Expr::Variant { enum_name: name.into(), variant: variant.into(), args: args.to_vec().into() };
            return match self.types.of(&whole) {
                Ty::Struct(optional) => self.variant(&optional, structs::SOME, args),
                _ => self.expr(value),
            };
        }
        let def = self.defs.enum_def(name).unwrap_or_else(|| panic!("no enum `{name}` reached `lower`")).clone();
        let value = def.variant(variant).map_or(0, |v| v.value);
        if !def.has_data() {
            return int(value);
        }
        let v = def.variant(variant).unwrap_or_else(|| panic!("no `{variant}` in `{name}` reached `lower`")).clone();
        // the value is made in a temporary place by a function for its variant, from its data
        // in the order it's declared
        let target = self.temp_record(&Ty::Struct(name.into()));
        let mut lowered = vec![target.clone()];
        for (i, f) in v.fields.iter().enumerate() {
            let given = args.iter().enumerate().find(|(k, (field, _))| match field {
                Some(field) => *field == f.name,
                None => *k == i,
            });
            let ty = Ty::from_declared(&f.ty);
            lowered.push(match given {
                Some((_, (_, value))) => self.value_into(value, &ty),
                None => int(0),
            });
        }
        let function = self.variant_function(&def, &v);
        self.last_temp = Some(target);
        call(&function, lowered)
    }

    /// The function making a value of `def`'s variant `v` at its first argument (which it
    /// returns), from the variant's data.
    fn variant_function(&mut self, def: &EnumDef, v: &structs::Variant) -> String {
        let name = format!("__sf_m{}{}_{}", def.name.len(), def.name, v.name);
        let t = Ty::Struct(def.name.as_str().into());
        let area = pointer_to(self.area(&t));
        let size = self.size(&t);
        let mut params = vec![("dst".into(), area.clone())];
        for (i, f) in v.fields.iter().enumerate() {
            let ty = Ty::from_declared(&f.ty);
            params.push((format!("f{i}").into(), self.param_type(&ty)));
        }
        let (made, owner, v) = (name.clone(), def.name.clone(), v.clone());
        self.generate(&made, params, area, move |l| {
            let dst = Expr::Variable(param_var(&name, "dst").into());
            let mut body = vec![statement(call(ZERO, vec![dst.clone(), int(size)]))];
            body.push(IRNode::Store { dst: deref(cast(dst.clone(), pointer_to(Type::Int))), value: int(v.value) });
            for (i, f) in v.fields.iter().enumerate() {
                let offset = l.offset(&owner, &structs::variant_field(&v.name, &f.name));
                let at = l.at_offset(dst.clone(), offset, &f.ty);
                let put = l.put(at, Expr::Variable(param_var(&name, &format!("f{i}")).into()), &Ty::from_declared(&f.ty), false);
                body.push(put);
            }
            body.push(IRNode::Return(Some(dst)));
            body
        });
        made
    }

    /// Which variant the enum value at `at` is: its number.
    fn enum_tag(&self, at: Expr) -> Expr {
        deref(cast(at, pointer_to(Type::Int)))
    }

    /// The statements that run `each` for the variant the value of enum `def` at `at` is, with
    /// that variant (only variants `each` gives statements for).
    fn by_variant(&mut self, def: &EnumDef, at: &Expr, mut each: impl FnMut(&mut Self, &structs::Variant) -> Vec<IRNode>) -> Vec<IRNode> {
        let mut out = Vec::new();
        for v in &def.variants {
            let then_branch = each(self, v);
            if !then_branch.is_empty() {
                out.push(IRNode::If { cond: bin(self.enum_tag(at.clone()), Token::EqualEqual, int(v.value)), then_branch, else_branch: None });
            }
        }
        out
    }

    // ---------------------------------------------------------------- strings
    //
    // A string is the address of its bytes, with who holds it counted before them (`strings.sf`).
    // A variable, a field or an array's value holds its string once: `string_owned` is a value
    // for such a place (a new string as it is, anything else held once more), and what the place
    // held is let go of. Anything that only looks at a string (an operator, a function's
    // argument, `print`) takes it as `string` gives it: a new string made there (`f(a + b)`) is
    // kept in one of the function's hidden places until the next one made there, or until the
    // function returns. A function's result is held once for its caller; a parameter is the
    // caller's to hold.

    /// Whether string `e` is a new one, held once for whoever takes it: a function's result, or
    /// what an operator or a conversion makes.
    fn new_string(&self, e: &Expr) -> bool {
        // (an array where a list is wanted: a new list of its values)
        if self.list_of_array(e).is_some() {
            return true;
        }
        match e {
            Expr::At { expr, .. } => self.new_string(expr),
            _ if !matches!(e, Expr::Literal(_)) && self.copied_text(&self.types.of(e)) => true,
            // (a function written in the program, as a value: data, never let go of)
            Expr::Call { name, .. } if name == structs::FUNCTION => false,
            // (an enum's `c.name` is made each time; the text an enum of strings stands for is written in the code)
            Expr::Field { base, field } if matches!(self.types.of(base), Ty::Enum(_)) => field != "value",
            Expr::Call { .. } | Expr::Method { .. } | Expr::Binary { .. } | Expr::Ternary { .. } | Expr::Bind { .. } => true,
            // `str(x)` makes one, unless `x` is a string already
            Expr::Cast { expr, .. } => self.types.of(expr) != Ty::Str || self.new_string(expr),
            _ => false,
        }
    }

    /// The elements' type and how many there are, if `e` is an array where a counted value is
    /// wanted (a list: see `string_value`). Not a shared variable's place that holds an array,
    /// which a lambda that changes the array captures (see `cells`): that's counted as it is.
    fn list_of_array(&self, e: &Expr) -> Option<(Ty, usize)> {
        let ty = self.types.of(e);
        if matches!(ty, Ty::Cell(_) | Ty::Ptr(_)) { None } else { ty.array() }
    }

    /// Whether working `e` out calls nothing of the program's, which could change any place.
    fn calls_nothing(&self, e: &Expr) -> bool {
        let plain = |e: &Expr| {
            let ty = self.types.of(e);
            ty == Ty::Str || !(ty.counted() || ty.in_memory())
        };
        match e {
            Expr::Literal(_) | Expr::Variable(_) => true,
            Expr::At { expr, .. } => self.calls_nothing(expr),
            Expr::Field { base, .. } => self.calls_nothing(base),
            Expr::Ternary { cond, then, otherwise } => [cond, then, otherwise].into_iter().all(|e| plain(e) && self.calls_nothing(e)),
            Expr::Method { receiver, method, args } => {
                strings::text_method(&self.types.of(receiver), method).is_some() && std::iter::once(&**receiver).chain(args).all(|e| plain(e) && self.calls_nothing(e))
            }
            Expr::Call { name, args } => (name == "len" || name == strings::FORMAT) && !self.made_by_program(name) && args.iter().all(|e| plain(e) && self.calls_nothing(e)),
            Expr::Bounds { index, .. } => self.calls_nothing(index),
            Expr::Unary { op: Token::Star, expr } => self.calls_nothing(expr),
            Expr::Unary { expr, .. } | Expr::Cast { expr, .. } => plain(expr) && self.calls_nothing(expr),
            // (`a + i`, an array's or a list's value, or an operation on plain ones)
            Expr::Binary { left, right, .. } => (plain(e) || matches!(**right, Expr::Bounds { .. })) && self.calls_nothing(left) && self.calls_nothing(right),
            _ => false,
        }
    }

    /// The 64-bit number whose digits `e` is, and whether it has a sign: `n` of `str(n)`.
    fn wide_shown<'e>(&self, e: &'e Expr) -> Option<(&'e Expr, bool)> {
        let Expr::Cast { expr, ty: Type::String } = unmarked(e) else { return None };
        match self.types.of(expr).resolved() {
            Ty::I64 => Some((expr, true)),
            Ty::U64 => Some((expr, false)),
            _ => None,
        }
    }

    /// `value` with each string put together from pieces that it adds to `name`'s (`s += f"w{n}, "`)
    /// taken apart: `s + "w" + str(n) + ", "`, so that each goes straight to where it stays. Only where
    /// that's how they're added (see `Assign`), and every piece is a text, a character or a whole
    /// number, shown as `str` shows it.
    fn pieces_added(&self, value: &Expr, name: &str) -> Option<Expr> {
        let place = Expr::Variable(name.into());
        let formats = |e: &Expr| matches!(unmarked(e), Expr::Call { name, .. } if name == strings::FORMAT);
        // (`s = f"{s}, {n}"` too: what it starts with is `s` itself)
        let rest;
        let parts = match unmarked(value) {
            Expr::Call { name: f, args } if f == strings::FORMAT => {
                let [Expr::Literal(Literal::String(template)), Expr::Variable(first), ..] = &args[..] else { return None };
                let template = template.strip_prefix("{}").filter(|_| first == name)?;
                let mut args = args.clone();
                args[0] = Expr::Literal(Literal::String(template.into()));
                args.remove(1);
                rest = Expr::Call { name: f.clone(), args };
                vec![&rest]
            }
            _ => added_to(value, &place)?,
        };
        if !parts.iter().any(|p| formats(p)) || self.unset.contains(name) || self.globals.contains(name) || self.addressed.contains(name) || super::cells::is_cell(name) {
            return None;
        }
        let mut sum = place;
        let mut add = |right: Expr| sum = Expr::Binary { left: Part::new(sum.clone()), op: Token::Plus, right: Part::new(right) };
        for part in parts {
            if !matches!(self.types.of(part), Ty::Str | Ty::Char) || super::lending::mentions(part, name) {
                return None;
            }
            let Expr::Call { name: f, args } = unmarked(part) else {
                add(part.clone());
                continue;
            };
            let Some(Expr::Literal(Literal::String(template))) = args.first().filter(|_| f == strings::FORMAT) else {
                add(part.clone());
                continue;
            };
            let mut values = args.iter().skip(1);
            for piece in format::parse_braces(template) {
                match piece {
                    Piece::Text(text) => add(Expr::Literal(Literal::String(text.into()))),
                    Piece::Hole(hole) => {
                        let value = values.next()?;
                        if hole.percent || !hole.flags.is_empty() || hole.width.is_some() || hole.precision.is_some() || hole.conversion.is_some() {
                            return None;
                        }
                        let ty = self.types.of(value);
                        match ty {
                            Ty::Str | Ty::Char => add(value.clone()),
                            Ty::Int | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::I64 | Ty::U64 => add(Expr::Cast { expr: Part::new(value.clone()), ty: Type::String }),
                            _ => return None,
                        }
                    }
                }
            }
        }
        Some(sum)
    }

    /// The int whose digits `e` is: `n` of `str(n)`.
    fn int_text<'e>(&self, e: &'e Expr) -> Option<&'e Expr> {
        let Expr::Cast { expr, .. } = unmarked(e) else { return None };
        matches!(self.types.of(expr).resolved(), Ty::Int | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16).then_some(&**expr)
    }

    /// `place = place + added`, one after the other: each added to the string where it is, if only
    /// `place` holds it.
    fn appended_at(&mut self, place: &Expr, added: &[&Expr]) -> Option<Vec<IRNode>> {
        if !added.iter().all(|a| matches!(self.types.of(a), Ty::Str | Ty::Char)) || !self.calls_nothing(place) {
            return None;
        }
        let quiet = added.iter().all(|a| self.calls_nothing(a) && !(added.len() > 1 && format!("{a:?}").contains(&format!("{place:?}"))));
        // (after the first, one that reads a place could read this one, under another name)
        let reads = |e: &Expr| !matches!(unmarked(e), Expr::Literal(_) | Expr::Variable(_));
        if quiet && !added[1..].iter().any(|a| reads(a)) {
            return Some(
                added
                    .iter()
                    .map(|a| {
                        let at = self.address(place);
                        let at = cast(at, pointer_to(bytes()));
                        statement(if self.types.of(a) == Ty::Char {
                            let c = self.expr(a);
                            call("__sf_str_append_char_at", vec![at, c])
                        } else if let Some(n) = self.int_text(a) {
                            let n = self.expr(n);
                            call("__sf_str_append_int_at", vec![at, n])
                        } else {
                            let b = self.string(a);
                            call("__sf_str_append_at", vec![at, b])
                        })
                    })
                    .collect(),
            );
        }
        // (else all put together first, the string there held meanwhile)
        if self.types.of(added[0]) != Ty::Str {
            return None;
        }
        let all = added[1..].iter().fold(added[0].clone(), |sum, a| Expr::Binary { left: Part::new(sum), op: Token::Plus, right: Part::new((*a).clone()) });
        let before = self.string(place);
        let before = call("__sf_str_retain", vec![before]);
        let b = self.string(&all);
        let at = self.address(place);
        Some(vec![statement(call("__sf_str_append_over", vec![before, b, cast(at, pointer_to(bytes()))]))])
    }

    /// String `e` for a place that holds it: held once for that.
    fn string_owned(&mut self, e: &Expr) -> Expr {
        let value = self.string_value(e);
        // (text written in the code is never let go of: nothing to count)
        if self.new_string(e) || written_text(e).is_some() { value } else { call(STR_RETAIN, vec![value]) }
    }

    /// What `made` lowers, which is read after `later` is worked out too: a string (a list, ...)
    /// it looks at in a place that `later` could change is held meanwhile (`g + change_g()`).
    fn before<T>(&mut self, later: &[Expr], made: impl FnOnce(&mut Self) -> T) -> T {
        let ahead = self.ahead;
        self.ahead |= !later.iter().all(|e| self.calls_nothing(e));
        let lowered = made(self);
        self.ahead = ahead;
        lowered
    }

    /// `e` where a `*u8` is wanted: text written in the code is C's text, not a string.
    fn c_side(&mut self, e: &Expr) -> Expr {
        match e {
            Expr::Literal(Literal::String(_)) => e.clone(),
            Expr::At { expr, .. } => self.c_side(expr),
            Expr::Ternary { cond, then, otherwise } => {
                let cond = self.condition(cond);
                Expr::Ternary { cond: Part::new(cond), then: Part::new(self.c_side(then)), otherwise: Part::new(self.c_side(otherwise)) }
            }
            _ => self.expr(e),
        }
    }

    /// Whether `e` is a `*u8` where a string is wanted (`s = p`, where nothing says what `s` is): what it points at is copied,
    /// as it has no count before it. (In the runtime's own functions a `*u8` is a string.)
    fn copied_text(&self, ty: &Ty) -> bool {
        ty.is_ptr() && ty.is_text() && !super::runtime::is_runtime(&self.func)
    }

    /// String `e` to look at.
    fn string(&mut self, e: &Expr) -> Expr {
        let value = self.string_value(e);
        if !self.new_string(e) {
            return if self.ahead && !self.steady(e) { self.held(call(STR_RETAIN, vec![value])) } else { value };
        }
        let slot = self.holds;
        let held = self.held(value);
        // (a `move` lambda given to a call is let go of once the statement is done, not when the
        // function returns: what it took goes when whatever it was given to lets go of it too,
        // as a channel's `Sender` given to a thread, see `Defs::moving`)
        let moving = matches!(e, Expr::Call { name, args } if name == structs::CLOSURE
            && matches!(args.first(), Some(Expr::Literal(Literal::String(f))) if self.defs.moving.contains(f))
            && args.iter().skip(1).any(|v| matches!(v, Expr::Variable(v) if self.takes_shared(v))));
        if moving {
            let place = deref(bin(cast(address_of(Expr::Variable(self.holds_var().into())), pointer_to(bytes())), Token::Plus, int(slot as i64)));
            self.after.push(statement(call(STR_RELEASE, vec![place.clone()])));
            self.after.push(IRNode::Store { dst: place, value: cast(int(0), bytes()) });
        }
        held
    }

    /// Whether a `move` lambda that captures `var` takes what it holds: a shared value (a list, a
    /// channel's `Sender`, ...), not the cell of a variable the lambda shares (see `cells`).
    fn takes_shared(&self, var: &str) -> bool {
        !super::cells::is_cell(var) && matches!(self.types.var(var).resolved(), Ty::Cell(inner) if matches!(*inner, Ty::Struct(_)))
    }

    /// `value`, a new string, kept in the function's next hidden place: let go of when another is
    /// kept there, or when the function returns.
    fn held(&mut self, value: Expr) -> Expr {
        let place = bin(cast(address_of(Expr::Variable(self.holds_var().into())), pointer_to(bytes())), Token::Plus, int(self.holds as i64));
        self.holds += 1;
        call(STR_HOLD, vec![place, value])
    }

    /// Whether string `e` stays there whatever functions are called: a new one, held for this,
    /// written text, or a variable that only this function can change.
    fn steady(&self, e: &Expr) -> bool {
        match unmarked(e) {
            Expr::Variable(v) => !self.globals.contains(v) && !self.addressed.contains(v) && !super::cells::is_cell(v),
            e => self.new_string(e) || written_text(e).is_some(),
        }
    }

    /// String `e` as an argument of one of the program's functions. One read from a place the
    /// function could change while it has it (a global, a field, an array) is held for the call.
    fn string_argument(&mut self, e: &Expr) -> Expr {
        if self.steady(e) {
            return self.string(e);
        }
        let value = self.string_value(e);
        self.held(call(STR_RETAIN, vec![value]))
    }

    /// String `e` as C reads one: the address of its bytes, with a 0 after them.
    fn c_text(&mut self, e: &Expr) -> Expr {
        match written_text(e) {
            Some(text) => Expr::Literal(Literal::String(text.clone())),
            None => {
                let s = self.string(e);
                self.c_bytes(s)
            }
        }
    }

    /// String `s` (lowered) for C to read: kept in a place of the function's own while C reads it
    /// (a short string's bytes are in its value: see `strings.sf`), its bytes' address.
    fn c_bytes(&mut self, s: Expr) -> Expr {
        // (and a 0 after it, where C's text ends)
        let place = self.temp(Type::Array(Box::new(bytes()), 2));
        call(STR_TEXT, vec![s, cast(address_of(Expr::Variable(place.into())), pointer_to(bytes()))])
    }

    /// Text written in the code, as a string: data that starts with a string's header (held by
    /// no one, so it's never freed; then its bytes and characters), and the address of the text
    /// after it.
    fn string_literal(&mut self, text: &str) -> Expr {
        // (text that fits in a short string: its value, read from 8 bytes of data; the empty
        // text, 0)
        if let Some(value) = self.short_value(text) {
            if value == 0 {
                return cast(int(0), bytes());
            }
            let name = match self.shorts.get(text) {
                Some(name) => name.clone(),
                None => {
                    let name = format!("__sf_short{}", self.shorts.len());
                    self.text_data.push(Local { name: name.as_str().into(), ty: bytes(), init: None, data: Some(Data::Bytes(value.to_le_bytes().to_vec())) });
                    self.shorts.insert(text.into(), name.as_str().into());
                    name.into()
                }
            };
            return Expr::Variable(name);
        }
        let name = match self.texts.get(text) {
            Some(name) => name.clone(),
            None => {
                let name = format!("__sf_text{}", self.texts.len());
                let text_bytes = crate::backend::common::string_bytes(text);
                let chars = text_bytes.iter().filter(|b| **b & 0xC0 != 0x80).count();
                let mut data = Vec::new();
                // (text with characters of more than one byte says so by the highest bit of its room, and
                // long text has a place at its end for the last one looked up and their number, as a string of
                // its size made by the program: see `strings.sf`)
                let wider = chars < text_bytes.len();
                let placed = wider && text_bytes.len() >= 60;
                let room = if placed { text_bytes.len() as i32 } else { 0 };
                for part in [-1, text_bytes.len() as i32, if wider { room | i32::MIN } else { 0 }] {
                    data.extend(part.to_le_bytes());
                }
                data.extend(&text_bytes);
                data.push(0);
                if placed {
                    data.extend([0; 8]);
                    data.extend((chars as i32).to_le_bytes());
                }
                self.text_data.push(Local { name: name.as_str().into(), ty: Type::Array(Box::new(Type::U8), data.len()), init: None, data: Some(Data::Bytes(data)) });
                self.texts.insert(text.into(), name.as_str().into());
                name.into()
            }
        };
        bin(cast(address_of(Expr::Variable(name)), bytes()), Token::Plus, int(STR_HEADER as i64))
    }

    /// The value of text written in the code as a short string, if it is one (see `strings.sf`):
    /// on a 64-bit target, text of up to `SHORT` bytes is held in the string's value itself (its
    /// size times 2 plus 1, then its bytes, then 0s), and the empty text is 0.
    fn short_value(&self, text: &str) -> Option<i64> {
        let bytes = crate::backend::common::string_bytes(text);
        if self.pointer != 8 || bytes.len() > SHORT {
            return None;
        }
        if bytes.is_empty() {
            return Some(0);
        }
        let mut value = [0u8; 8];
        value[0] = ((bytes.len() as u8) << 1) | 1;
        value[1..=bytes.len()].copy_from_slice(&bytes);
        Some(i64::from_le_bytes(value))
    }

    /// String `e`'s value: a new one's is held once (see `new_string`), any other is as its place holds it.
    fn string_value(&mut self, e: &Expr) -> Expr {
        // an array where a list is wanted (`let xs: List<int> = [1, 2, 3];`): a new list of its
        // values (see `lists.sf`)
        if let Some((element, n)) = self.list_of_array(e) {
            let list = self.list_wanted.take().unwrap_or_else(|| format!("List<{}>", super::types::generic_arg(&element)).into());
            // (an empty one: `let xs: List<int> = [];`)
            if n == 0
                && let Some(new) = self.defs.method(&list, "new").map(|m| m.function.clone())
            {
                return call(&new, Vec::new());
            }
            let from = self.defs.method(&list, "from").map(|m| m.function.clone()).unwrap_or_else(|| panic!("no `{list}` for a list of an array's values"));
            let values = self.expr(e);
            return call(&from, vec![cast(values, bytes()), int(n as i64)]);
        }
        // a list filled with a number, `vec![0; n]`, where one of other numbers is wanted
        if let Expr::Call { name, args } = e
            && let Some(value) = structs::filled_with(e)
            && let Some(list) = self.list_wanted.take()
            && name.strip_prefix("list_filled<") != list.strip_prefix("List<")
            && self.types.of(value).is_number()
            && let Some(filled) = self.defs.method(&list, "filled").map(|m| m.function.clone())
        {
            return self.string_value(&Expr::Call { name: filled, args: args.clone() });
        }
        match e {
            Expr::At { expr, .. } => self.string_value(expr),
            // a shared variable's place: new, zeroed, held once (see `cells`)
            Expr::Call { name, args } if name == structs::CELL => match args.first() {
                Some(Expr::Sizeof(held)) => {
                    let ty = Ty::from_declared(held);
                    let size = if ty.in_memory() { self.size(&ty) } else { 8 };
                    let drop = if self.types.needs_drop(&ty) {
                        let function = self.drop_function(&ty);
                        let name = format!("__sf_xl{function}");
                        let made = name.clone();
                        // (it's given where its own address is kept, 16 bytes before the place)
                        self.generate(&name, vec![(("slot").into(), bytes())], Type::Void, move |_| {
                            let place = bin(Expr::Variable(param_var(&made, "slot").into()), Token::Plus, int(OBJECT_HEADER as i64));
                            vec![statement(call(&function, vec![place]))]
                        });
                        call(FN_ADDRESS, vec![Expr::Literal(Literal::String(name.into()))])
                    } else {
                        cast(int(0), bytes())
                    };
                    call("__sf_cell_new", vec![int(size), drop])
                }
                _ => unreachable!("`#cell` says what it holds"),
            },
            // a lambda: a new object that holds what it captured
            Expr::Call { name, args } if name == structs::CLOSURE => match args.first() {
                Some(Expr::Literal(Literal::String(function))) => self.closure(function),
                _ => unreachable!("`#closure` names a function"),
            },
            // a function's name as a value (functions are counted as strings are: see below)
            Expr::Call { name, args } if name == structs::FUNCTION => match args.first() {
                Some(Expr::Literal(Literal::String(function))) => self.function_object(function),
                _ => unreachable!("`#function` names a function"),
            },
            Expr::Literal(Literal::String(text)) => self.string_literal(text),
            // `a + b`, with a character on either side too
            Expr::Binary { left, op: Token::Plus, right } => match (self.types.of(left), self.types.of(right)) {
                (Ty::Str, Ty::Char) => {
                    let (a, c) = (self.before(std::slice::from_ref(right), |l| l.string(left)), self.expr(right));
                    call("__sf_str_add_char", vec![a, c])
                }
                (Ty::Char, Ty::Str) => {
                    let (c, b) = (self.expr(left), self.string(right));
                    call("__sf_str_char_add", vec![c, b])
                }
                _ => {
                    let (a, b) = (self.before(std::slice::from_ref(right), |l| l.string(left)), self.string(right));
                    call("__sf_str_add", vec![a, b])
                }
            },
            // `s * 3`, `3 * s`
            Expr::Binary { left, op: Token::Star, right } => {
                let (text, times) = if self.types.of(left) == Ty::Str { (left, right) } else { (right, left) };
                let (text, times) = (self.before(std::slice::from_ref(times), |l| l.string(text)), self.index(times));
                call("__sf_str_repeat", vec![text, times])
            }
            // `str(x)`, `String(x)`, `x as string`
            Expr::Cast { expr, .. } => match self.types.of(expr) {
                Ty::Str => self.string_value(expr),
                from => self.as_string(expr, &from),
            },
            Expr::Ternary { cond, then, otherwise } => {
                let cond = self.condition(cond);
                Expr::Ternary { cond: Part::new(cond), then: Part::new(self.string_owned(then)), otherwise: Part::new(self.string_owned(otherwise)) }
            }
            Expr::Bind { name, value, body } => self.bind(name, value, body),
            Expr::Call { name, args } if name == strings::FORMAT => self.format(args),
            Expr::Call { name, args } if strings::reads_a_line(name) && !self.made_by_program(name) => {
                let prompt = match args.first() {
                    Some(a) => self.string(a),
                    None => cast(int(0), bytes()),
                };
                call("__sf_input", vec![prompt])
            }
            _ => {
                let ty = self.types.of(e);
                if self.copied_text(&ty) {
                    return self.as_string(e, &ty);
                }
                self.plain_expr(e, if ty.counted() { &ty } else { &Ty::Str })
            }
        }
    }

    // ---------------------------------------------------------------- functions as values
    //
    // A function as a value is the address of an object: its code's address, then what it keeps
    // (a lambda's captured variables). Before the object comes a string's header, and the object
    // is counted as a string is, by the same functions: a variable, a field or an array's value
    // holds it once, and it's freed when nothing does. The code takes the object as its first
    // argument. A function written in the program has an object in the program's data (never
    // freed), whose code is a small function that leaves the object out and calls it.

    /// Function `name` as a value: its object.
    fn function_object(&mut self, name: &str) -> Expr {
        let object = format!("__sf_fn{}{name}", name.len());
        if !self.function_values.iter().any(|f| f == name) {
            self.function_values.push(name.into());
            // (the header says nothing holds it; the code's address is written when it's first used)
            let mut data = Vec::new();
            for part in [0i32, 0, 0, -1, 0, 0] {
                data.extend(part.to_le_bytes());
            }
            data.extend(vec![0; self.pointer as usize]);
            self.text_data.push(Local { name: object.as_str().into(), ty: Type::Array(Box::new(Type::U8), data.len()), init: None, data: Some(Data::Bytes(data)) });
        }
        let at = bin(cast(address_of(Expr::Variable(object.into())), bytes()), Token::Plus, int(OBJECT_HEADER as i64));
        let code = call(FN_ADDRESS, vec![Expr::Literal(Literal::String(function_wrapper(name).into()))]);
        call("__sf_fn_static", vec![at, code])
    }

    /// A captured variable of type `ty` as the code generators know it, where it isn't kept in
    /// memory.
    fn capture_type(&mut self, ty: &Ty) -> Type {
        if ty.counted() {
            bytes()
        } else if mentions_record(ty) {
            self.lower_type(&ty.declared())
        } else {
            stored(&ty.declared())
        }
    }

    /// Where each of the variables `captured` is in a lambda's object (after the address of its
    /// code): its type and how many bytes in; and the object's size.
    fn capture_slots(&mut self, captured: &[Name]) -> (Vec<(Name, Ty, i64)>, i64) {
        let mut offset = 8;
        let mut slots = Vec::new();
        for var in captured {
            let ty = self.types.var(var).resolved();
            let size = if ty.in_memory() { self.size(&ty) } else { 8 };
            slots.push((var.clone(), ty, offset));
            offset += (size + 7) / 8 * 8;
        }
        (slots, offset)
    }

    /// The lambda whose function is `function`, where it's written: a new object, held once,
    /// with the variables it captured copied in (see `closure_maker`).
    fn closure(&mut self, function: &str) -> Expr {
        let captured = self.closures.get(function).cloned().unwrap_or_default();
        let maker = self.closure_maker(function, &captured);
        // (a `move` lambda takes the shared values it uses: the variables let go of them once
        // the statement is done, see `Defs::moving`)
        if self.defs.moving.contains(function) {
            for var in &captured {
                if self.takes_shared(var) {
                    self.after.push(statement(call(STR_RELEASE, vec![Expr::Variable(var.clone())])));
                    self.after.push(IRNode::Assign { name: var.clone(), value: cast(int(0), bytes()) });
                }
            }
        }
        let mut args = Vec::new();
        for var in &captured {
            let ty = self.types.var(var).resolved();
            let variable = Expr::Variable(var.clone());
            args.push(if ty.in_memory() {
                cast(self.var_address(var), bytes())
            } else if ty.counted() {
                self.string(&variable)
            } else {
                self.expr(&variable)
            });
        }
        call(&maker, args)
    }

    /// The function that makes the object of the lambda whose function is `function`: it takes
    /// the captured variables' values (the address of one kept in memory), and gives the object,
    /// held once. A string or a function in it is held once more; a struct is copied whole.
    /// With it comes the function that lets go of those when the object is freed, if any is.
    fn closure_maker(&mut self, function: &str, captured: &[Name]) -> String {
        let name = format!("__sf_mk{function}");
        let (slots, size) = self.capture_slots(captured);
        let dropped = slots.iter().any(|(_, ty, _)| self.types.needs_drop(ty));
        let dropper = format!("__sf_xc{function}");
        if dropped {
            let (made, slots) = (dropper.clone(), slots.clone());
            // (it's given where its own address is kept, 16 bytes before the object: see `__sf_str_release`)
            self.generate(&dropper, vec![(("slot").into(), bytes())], Type::Void, move |l| {
                let object = bin(Expr::Variable(param_var(&made, "slot").into()), Token::Plus, int(OBJECT_HEADER as i64));
                let mut body = Vec::new();
                for (_, ty, offset) in &slots {
                    if !l.types.needs_drop(ty) {
                        continue;
                    }
                    let at = bin(object.clone(), Token::Plus, int(*offset));
                    let drop = l.drop_function(ty);
                    body.push(statement(call(&drop, vec![at])));
                }
                body
            });
        }
        let mut params = Vec::new();
        for (i, (_, ty, _)) in slots.iter().enumerate() {
            let lowered = if ty.in_memory() { bytes() } else { self.capture_type(ty) };
            params.push((format!("c{i}").into(), lowered));
        }
        let (made, function, lowered_params) = (name.clone(), function.to_string(), params.clone());
        self.generate(&name, params, bytes(), move |l| {
            let object = param_var(&made, "object");
            let code = call(FN_ADDRESS, vec![Expr::Literal(Literal::String(function.into()))]);
            let drop = if dropped { call(FN_ADDRESS, vec![Expr::Literal(Literal::String(dropper.into()))]) } else { cast(int(0), bytes()) };
            let mut body = vec![
                IRNode::VarDecl(vec![Local { name: object.as_str().into(), ty: bytes(), init: None, data: None }]),
                IRNode::Assign { name: object.as_str().into(), value: call("__sf_fn_new", vec![int(size), code, drop]) },
            ];
            for (i, (_, ty, offset)) in slots.iter().enumerate() {
                let value = Expr::Variable(param_var(&made, &format!("c{i}")).into());
                let at = bin(Expr::Variable(object.as_str().into()), Token::Plus, int(*offset));
                if ty.in_memory() {
                    let bytes_in = l.size(ty);
                    body.push(IRNode::Call { name: COPY.into(), args: vec![at.clone(), wide_from(value, ty), int(bytes_in)] });
                    if l.types.needs_drop(ty) {
                        let keep = l.keep_function(ty);
                        body.push(statement(call(&keep, vec![at])));
                    }
                } else if ty.counted() {
                    body.push(IRNode::Store { dst: deref(cast(at, pointer_to(bytes()))), value: call(STR_RETAIN, vec![value]) });
                } else {
                    body.push(IRNode::Store { dst: deref(cast(at, pointer_to(lowered_params[i].1.clone()))), value });
                }
            }
            body.push(IRNode::Return(Some(Expr::Variable(object.into()))));
            body
        });
        name
    }

    /// `callee(args)`, where `callee` is a value: the function it holds, called with itself
    /// first (see `CALL`).
    fn call_value(&mut self, callee: &Expr, args: &[Expr]) -> Expr {
        let Ty::Fn(params, returns) = self.types.of(callee) else {
            panic!("a call of what isn't a function reached `lower`");
        };
        let function = self.string(callee);
        // (the lambda it's known to be, see `known`: called by its name)
        if let Expr::Variable(v) = callee
            && let Some(lambda) = self.defs.known.get(v)
        {
            let mut lowered = vec![function];
            lowered.extend(self.args(&params, args, (&[], false), None, false));
            if returns.in_memory() {
                let place = self.temp_record(&returns);
                lowered.push(place.clone());
                self.last_temp = Some(place);
            }
            return call(lambda, lowered);
        }
        // (no function in it: the program stops, saying where)
        let said = Expr::Literal(Literal::String(self.here.clone()));
        let function = if super::runtime::is_runtime(&self.func) { function } else { call(NONNULL, vec![function, said]) };
        let mut lowered = vec![function];
        lowered.extend(self.args(&params, args, (&[], false), None, false));
        let result = if returns.in_memory() {
            let place = self.temp_record(&returns);
            lowered.push(place.clone());
            self.last_temp = Some(place);
            bytes()
        } else {
            stored(&returns.declared())
        };
        lowered.insert(0, Expr::Sizeof(result));
        call(CALL, lowered)
    }

    /// `e` (of type `from`, not a string) as a string: `str(x)`.
    fn as_string(&mut self, e: &Expr, from: &Ty) -> Expr {
        match from.resolved() {
            // C's text: a string of it
            t if t.is_text() => {
                let text = self.expr(e);
                call("__sf_str_of_c", vec![text])
            }
            Ty::Char => {
                let c = self.expr(e);
                call("__sf_str_of_char", vec![c])
            }
            Ty::Int | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 => {
                let n = self.expr(e);
                call("__sf_str_of_int", vec![n])
            }
            Ty::Float => {
                let x = self.expr(e);
                call("__sf_str_of_float", vec![x])
            }
            Ty::Enum(name) => self.enum_field(e, &name, "name"),
            _ => {
                let plain = Hole { percent: false, flags: String::new(), width: None, precision: None, conversion: None, long: false };
                let pieces = self.format_value(call("__sf_fmt_new", Vec::new()), e, &plain);
                call("__sf_fmt_done", vec![pieces])
            }
        }
    }

    /// A string put together from pieces (`f"..."`, `format!(...)`): the template's text and the
    /// values in its placeholders, each added to what's built so far (see `strings.sf`). The
    /// values are worked out left to right, as `print`'s are.
    fn format(&mut self, args: &[Expr]) -> Expr {
        let template = match args.first() {
            Some(Expr::Literal(Literal::String(template))) => template.clone(),
            _ => String::new().into(),
        };
        let pieces = format::parse_braces(&template);
        if let Some(most) = self.most_formatted(&pieces, &args[args.len().min(1)..]) {
            return self.format_in_place(&pieces, &args[1..], most);
        }
        let built = self.built(pieces, args.get(1..).unwrap_or_default());
        call("__sf_fmt_done", vec![built])
    }

    /// `pieces` with `values` in their placeholders, each added to what's built so far.
    fn built(&mut self, pieces: Vec<Piece>, values: &[Expr]) -> Expr {
        let mut built = call("__sf_fmt_new", Vec::new());
        let mut values = values.iter();
        for piece in pieces {
            built = match piece {
                Piece::Text(text) => {
                    let size = crate::backend::common::string_bytes(&text).len();
                    call("__sf_fmt_bytes", vec![built, Expr::Literal(Literal::String(text.into())), int(size as i64)])
                }
                Piece::Hole(hole) => match values.next() {
                    Some(value) => self.format_value(built, value, &hole),
                    None => built,
                },
            };
        }
        built
    }

    /// The most bytes `pieces` can take with `values` in their placeholders, if that's known and few:
    /// text, whole numbers as they are and characters.
    fn most_formatted(&self, pieces: &[Piece], values: &[Expr]) -> Option<usize> {
        if self.pointer != 8 || values.is_empty() {
            return None;
        }
        let mut most = 0;
        let mut values = values.iter();
        for piece in pieces {
            most += match piece {
                Piece::Text(text) => crate::backend::common::string_bytes(text).len(),
                Piece::Hole(hole) => {
                    let plain = hole.flags.is_empty() && hole.width.unwrap_or(0) == 0 && hole.precision.is_none() && matches!(hole.conversion, None | Some('d'));
                    let ty = self.types.of(values.next()?);
                    if !plain || self.newtype(&ty).is_some() {
                        return None;
                    }
                    match ty.resolved() {
                        Ty::Int | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 => 11,
                        Ty::I64 | Ty::U64 => 20,
                        Ty::Char if hole.conversion.is_none() => 4,
                        _ => return None,
                    }
                }
            };
        }
        (most <= 200).then_some(most)
    }

    /// The string of `pieces` that take `most` bytes at most: written one after another in a place of
    /// the function's own, each piece's function giving where the next goes, then copied into a string
    /// of its size.
    fn format_in_place(&mut self, pieces: &[Piece], values: &[Expr], most: usize) -> Expr {
        // (8 bytes before them, which a short string is read with, and room after them for numbers
        // written 8 bytes at a time)
        let place = self.temp(Type::Array(Box::new(Type::U64), most.div_ceil(8) + 3));
        let start = bin(cast(address_of(Expr::Variable(place.into())), bytes()), Token::Plus, int(8));
        let (end, ascii) = self.pieces_at(start.clone(), pieces, values);
        call(if ascii { "__sf_pieces_ascii" } else { "__sf_pieces" }, vec![end, start])
    }

    /// `rows.add(f"id{n}")`, texts in a row (see `texts.rs`): the pieces are written where the text stays, with no
    /// string made of them first. Where they're sure to fit, and to be ASCII.
    fn written_in_row(&mut self, e: &Expr) -> Option<Expr> {
        let Expr::Method { receiver, method, args } = e else { return None };
        let (Expr::Variable(list), [value]) = (&**receiver, &args[..]) else { return None };
        if method != "add" || !matches!(self.types.var(list).resolved(), Ty::Struct(s) if s == super::texts::TEXTS) {
            return None;
        }
        let (mut pieces, mut values) = (Vec::new(), Vec::new());
        self.pieces_of(value, &mut pieces, &mut values)?;
        let (pieces, values) = (pieces, &values[..]);
        let row = || address_of(Expr::Variable(list.clone()));
        // (a text by itself is added as it is: `texts.sf` does that too)
        if pieces.len() < 2 && !values.first().is_some_and(|v| self.types.of(v).resolved() != Ty::Str) {
            return None;
        }
        let ascii = pieces.iter().all(|p| !matches!(p, Piece::Text(text) if !text.is_ascii())) && !values.iter().any(|v| self.types.of(v).resolved() == Ty::Char);
        if !ascii || !self.most_formatted(&pieces, values).is_some_and(|most| most <= super::texts::MOST) {
            let built = self.built(pieces, values);
            return Some(call(super::texts::ADD_BUILT, vec![row(), built]));
        }
        let start = call(super::texts::START, vec![row()]);
        let (end, _) = self.pieces_at(start, &pieces, values);
        Some(call(super::texts::PUT, vec![row(), end]))
    }

    /// The pieces of text `e`, and the values in them, if it's put together from some: `"id" + str(n)`, or what `format`
    /// makes.
    fn pieces_of(&self, e: &Expr, pieces: &mut Vec<Piece>, values: &mut Vec<Expr>) -> Option<()> {
        match unmarked(e) {
            Expr::Literal(Literal::String(text)) => pieces.push(Piece::Text(text.to_string())),
            Expr::Call { name, args } if name == strings::FORMAT => {
                let Some(Expr::Literal(Literal::String(template))) = args.first() else { return None };
                pieces.extend(format::parse_braces(template));
                values.extend(args[1..].iter().cloned());
            }
            Expr::Cast { expr, ty: Type::String } => {
                pieces.push(Piece::Hole(Hole { percent: false, flags: String::new(), width: None, precision: None, conversion: None, long: false }));
                values.push((**expr).clone());
            }
            Expr::Binary { left, op: Token::Plus, right } if self.types.of(left).resolved() == Ty::Str => {
                self.pieces_of(left, pieces, values)?;
                self.pieces_of(right, pieces, values)?;
            }
            // (any other text, as it is)
            e if self.types.of(e).resolved() == Ty::Str => {
                pieces.push(Piece::Hole(Hole { percent: false, flags: String::new(), width: None, precision: None, conversion: None, long: false }));
                values.push(e.clone());
            }
            _ => return None,
        }
        Some(())
    }

    /// `pieces` written from `end` on: where they end, and whether they're all ASCII.
    fn pieces_at(&mut self, mut end: Expr, pieces: &[Piece], values: &[Expr]) -> (Expr, bool) {
        let mut ascii = true;
        let mut values = values.iter();
        for piece in pieces {
            end = match piece {
                Piece::Text(text) => {
                    let text_bytes = crate::backend::common::string_bytes(text);
                    ascii &= text_bytes.is_ascii();
                    if text_bytes.len() <= 32 {
                        // (as numbers of 4 bytes)
                        for part in text_bytes.chunks(8) {
                            let mut whole = [0; 8];
                            whole[..part.len()].copy_from_slice(part);
                            let half = |at: usize| int(i64::from(i32::from_le_bytes([whole[at], whole[at + 1], whole[at + 2], whole[at + 3]])));
                            end = if part.len() <= 4 {
                                call("__sf_piece_half", vec![end, half(0), int(part.len() as i64)])
                            } else {
                                call("__sf_piece_word", vec![end, half(0), half(4), int(part.len() as i64)])
                            };
                        }
                        end
                    } else {
                        call("__sf_piece_text", vec![end, Expr::Literal(Literal::String(text.as_str().into())), int(text_bytes.len() as i64)])
                    }
                }
                Piece::Hole(_) => {
                    let Some(value) = values.next() else { continue };
                    let ty = self.types.of(value).resolved();
                    let lowered = self.expr(value);
                    match ty {
                        Ty::Char => {
                            ascii = false;
                            call("__sf_piece_char", vec![end, lowered])
                        }
                        Ty::I64 | Ty::U64 => call("__sf_piece_wide", vec![end, lowered, int(i64::from(!ty.is_unsigned()))]),
                        _ => call("__sf_piece_int", vec![end, lowered]),
                    }
                }
            };
        }
        (end, ascii)
    }

    /// `value` shown in placeholder `hole`, added to the pieces `built` so far.
    fn format_value(&mut self, built: Expr, value: &Expr, hole: &Hole) -> Expr {
        let ty = self.types.of(value);
        if let Some(base) = self.newtype(&ty) {
            // a new type: its value
            let inner = self.unwrap(value);
            return self.format_lowered(built, inner, &Ty::from_declared(&base), hole);
        }
        let lowered = match &ty {
            Ty::Str => self.string(value),
            _ => self.expr(value),
        };
        self.format_lowered(built, lowered, &ty, hole)
    }

    fn format_lowered(&mut self, built: Expr, value: Expr, ty: &Ty, hole: &Hole) -> Expr {
        let width = int(hole.width.unwrap_or(0) as i64);
        let exponent = matches!(hole.conversion, Some('e' | 'E'));
        let decimals = hole.precision.is_some() || hole.conversion == Some('f') || exponent;
        let float = |built: Expr, value: Expr, single: bool| {
            // (`{:.3e}`: C's `%e`, as Python's is)
            let conversion = match hole.conversion {
                Some(c @ ('e' | 'E')) => i64::from(c as u8),
                _ if decimals => i64::from(b'f'),
                _ => 0,
            };
            let precision = hole.precision.map_or(-1, |p| p as i64);
            call("__sf_fmt_float", vec![built, value, int(i64::from(single)), int(conversion), int(precision), int(0), width.clone()])
        };
        match ty.resolved() {
            Ty::Str => call("__sf_fmt_str", vec![built, value, width, int(0)]),
            Ty::Char => call("__sf_fmt_char", vec![built, value, width]),
            Ty::Bool => call("__sf_fmt_text", vec![built, bool_text(value)]),
            Ty::Enum(name) => {
                let shown = self.enum_name(&name, value);
                call("__sf_fmt_text", vec![built, shown])
            }
            Ty::Float => float(built, value, false),
            Ty::F32 => float(built, value, true),
            // (its digits alone, written where they go)
            t @ (Ty::I64 | Ty::U64) if hole.width.unwrap_or(0) == 0 && !decimals && hole.flags.is_empty() && !matches!(hole.conversion, Some('x' | 'X' | 'o' | 'b')) => {
                call("__sf_fmt_wide", vec![built, value, int(i64::from(!t.is_unsigned()))])
            }
            t if t.is_wide() || t == Ty::U32 => {
                // (with decimals, it's shown as a float is)
                let shown = self.number_text(value, &t, Some(hole));
                if decimals { float(built, shown, false) } else { call("__sf_fmt_text", vec![built, shown]) }
            }
            t if t.is_text() => call("__sf_fmt_text", vec![built, value]),
            _ if decimals => float(built, cast(value, Type::Float), false),
            _ => call("__sf_fmt_int", vec![built, value, width]),
        }
    }

    /// A method of a string or a character (see `strings.rs`): a call of the runtime's function
    /// for it. `at` is where it's written, for those that can fail.
    fn text_method(&mut self, receiver: &Expr, m: TextMethod, args: &[Expr], at: Option<&Name>) -> Expr {
        if m.function == strings::TO_STRING {
            let from = self.types.of(receiver);
            return self.as_string(receiver, &from);
        }
        let value = self.before(args, |l| l.expr(receiver));
        let mut lowered = vec![value];
        for (i, takes) in m.takes.iter().enumerate() {
            lowered.push(match (args.get(i), takes) {
                (Some(a), Takes::Text) => self.before(&args[i + 1..], |l| l.text_argument(a)),
                (Some(a), Takes::Number) => self.index(a),
                (Some(a), Takes::Fill) if self.types.of(a) == Ty::Str => {
                    let text = self.string(a);
                    call("__sf_str_first", vec![text])
                }
                (Some(a), Takes::Fill) => self.expr(a),
                (None, _) => int(m.defaults.get(i + m.optional - m.takes.len()).copied().unwrap_or(0)),
            });
        }
        lowered.extend(m.extra.iter().map(|n| int(*n)));
        if m.at {
            lowered.push(Expr::Literal(Literal::String(at.cloned().unwrap_or_default())));
        }
        // (a string's bytes for C: see `c_bytes`)
        if m.function == STR_TEXT {
            let s = lowered.remove(0);
            return self.c_bytes(s);
        }
        let made = call(m.function, lowered);
        if m.gives == Gives::Char { cast(made, Type::Char) } else { made }
    }

    /// Text given to a string's method: a string, or a character (as a string of it).
    fn text_argument(&mut self, a: &Expr) -> Expr {
        if self.types.of(a) == Ty::Char {
            let c = self.expr(a);
            return self.held(call("__sf_str_of_char", vec![c]));
        }
        self.string(a)
    }

    /// `e` lowered, if it's something other than a string made from strings: `s[i]`, a
    /// comparison, `len(s)`, a string as a condition, `int(s)`, ...
    fn text_expr(&mut self, e: &Expr) -> Option<Expr> {
        let is_string = |l: &Self, e: &Expr| l.types.of(e) == Ty::Str;
        let holds = |l: &Self, e: &Expr| {
            let ty = l.types.of(e);
            ty == Ty::Str || l.holds_values(&ty)
        };
        Some(match e {
            // `s[i]` (written `*(s + i)`): a character
            Expr::Unary { op: Token::Star, expr } if matches!(&**expr, Expr::Binary { left, op: Token::Plus, .. } if is_string(self, left)) => {
                let Expr::Binary { left, right, .. } = &**expr else { unreachable!() };
                let (index, at) = match &**right {
                    Expr::Bounds { index, at } => (self.near_index(index, at), at.clone()),
                    other => (self.index(other), Name::default()),
                };
                let text = self.string(left);
                cast(call("__sf_str_at", vec![text, index, Expr::Literal(Literal::String(at))]), Type::Char)
            }
            // an optional compared with nothing: whether it's its `None`
            Expr::Binary { left, op: op @ (Token::EqualEqual | Token::BangEqual), right }
                if (is_nothing(right) && self.types.optional_inner(&self.types.of(left)).is_some()) || (is_nothing(left) && self.types.optional_inner(&self.types.of(right)).is_some()) =>
            {
                let optional = if is_nothing(right) { left } else { right };
                let test = if *op == Token::EqualEqual { structs::NONE } else { structs::SOME };
                self.expr(&Expr::Field { base: optional.clone(), field: structs::variant_test(test).into() })
            }
            // an enum of strings compared with one of its strings: with the value it names
            Expr::Binary { left, op: op @ (Token::EqualEqual | Token::BangEqual), right }
                if matches!((self.types.of(left), written_text(right)), (Ty::Enum(_), Some(_))) || matches!((written_text(left), self.types.of(right)), (Some(_), Ty::Enum(_))) =>
            {
                let (value, text) = if written_text(right).is_some() { (left, right) } else { (right, left) };
                let Ty::Enum(name) = self.types.of(value) else { unreachable!() };
                let named = self.enum_named(&name, written_text(text).unwrap());
                let value = self.expr(value);
                bin(value, op.clone(), int(named))
            }
            // text compared: whether it's the same, or which comes first
            Expr::Binary { left, op, right }
                if matches!(op, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual)
                    && (is_string(self, left) || is_string(self, right)) =>
            {
                let (a, b) = (self.before(std::slice::from_ref(right), |l| l.text_argument(left)), self.text_argument(right));
                match op {
                    Token::EqualEqual => call("__sf_str_eq", vec![a, b]),
                    Token::BangEqual => bin(call("__sf_str_eq", vec![a, b]), Token::EqualEqual, int(0)),
                    _ => bin(call("__sf_str_cmp", vec![a, b]), op.clone(), int(0)),
                }
            }
            Expr::Chain { operands, ops } if operands.iter().any(|o| is_string(self, o)) => {
                let mut all: Option<Expr> = None;
                for (i, op) in ops.iter().enumerate() {
                    let pair = bin(operands[i].clone(), op.clone(), operands[i + 1].clone());
                    let lowered = self.text_expr(&pair).expect("a comparison of strings");
                    all = Some(match all {
                        Some(so_far) => bin(so_far, Token::AndAnd, lowered),
                        None => lowered,
                    });
                }
                all.unwrap_or(int(1))
            }
            // a string as a condition: whether it has any text
            Expr::Binary { left, op: op @ (Token::AndAnd | Token::OrOr), right } if holds(self, left) || holds(self, right) => {
                let (a, b) = (self.condition(left), self.condition(right));
                bin(a, op.clone(), b)
            }
            Expr::Unary { op: Token::Bang, expr } if is_string(self, expr) => {
                let text = self.string(expr);
                bin(call("__sf_str_size", vec![text]), Token::EqualEqual, int(0))
            }
            // (and a list, a map, a set or a queue: whether it has any values)
            Expr::Unary { op: Token::Bang, expr } if holds(self, expr) => Expr::Unary { op: Token::Bang, expr: Part::new(self.condition(expr)) },
            Expr::Call { name, args } if name == "len" && !self.made_by_program("len") && args.len() == 1 && is_string(self, &args[0]) => {
                let text = self.string(&args[0]);
                call("__sf_str_len", vec![text])
            }
            // JavaScript's `parseInt(s)` and `parseFloat(s)`: the number `s` starts with
            Expr::Call { name, args } if matches!(name.as_str(), "parseInt" | "parseFloat") && !self.made_by_program(name) && args.len() == 1 && is_string(self, &args[0]) => {
                let text = self.string(&args[0]);
                call(if name == "parseInt" { "__sf_str_to_int" } else { "__sf_str_to_float" }, vec![text, cast(int(0), bytes())])
            }
            Expr::Field { base, field } if is_string(self, base) => {
                let text = self.string(base);
                if field == "bytes" { self.c_bytes(text) } else { call("__sf_str_len", vec![text]) }
            }
            // a method that can fail says where it's written
            Expr::At { expr, at } if matches!(&**expr, Expr::Method { receiver, method, .. } if strings::text_method(&self.types.of(receiver), method).is_some()) => {
                let Expr::Method { receiver, method, args } = &**expr else { unreachable!() };
                let m = strings::text_method(&self.types.of(receiver), method).unwrap();
                self.text_method(receiver, m, args, Some(at))
            }
            // `Color(n)`, `n as Color`
            Expr::Cast { expr, ty: Type::Enum(name) } => {
                let (inner, at) = match &**expr {
                    Expr::At { expr, at } => (&**expr, at.clone()),
                    other => (other, Name::default()),
                };
                self.enum_from(inner, name, &at)
            }
            // `int(s)`, `float(s)`, `bool(s)`, `s as *u8`
            Expr::Cast { expr, ty } if is_string(self, expr) && *ty != Type::String => {
                let (inner, at) = match &**expr {
                    Expr::At { expr, at } => (&**expr, at.clone()),
                    other => (other, Name::default()),
                };
                let at = Expr::Literal(Literal::String(at));
                match Ty::from_declared(ty) {
                    Ty::Bool => {
                        let text = self.string(inner);
                        bin(call("__sf_str_size", vec![text]), Token::BangEqual, int(0))
                    }
                    t if t.is_float() => {
                        let text = self.string(inner);
                        let number = call("__sf_str_to_float", vec![text, at]);
                        if t == Ty::F32 { cast(number, Type::F32) } else { number }
                    }
                    t if t.is_ptr() => self.c_text(inner),
                    t => {
                        let text = self.string(inner);
                        let number = call("__sf_str_to_int", vec![text, at]);
                        if t == Ty::Int { number } else { cast(number, stored(ty)) }
                    }
                }
            }
            // (where a conversion is written only matters for a string's; a division's or a
            // power's own place stays)
            Expr::Cast { expr, ty }
                if matches!(&**expr, Expr::At { expr: inner, .. } if !matches!(**inner, Expr::Binary { op: Token::Slash | Token::IntDiv | Token::Percent | Token::Power, .. })) =>
            {
                let Expr::At { expr: inner, .. } = &**expr else { unreachable!() };
                self.expr(&Expr::Cast { expr: inner.clone(), ty: ty.clone() })
            }
            _ => return None,
        })
    }

    /// `value |> body`, where `body` reads the hidden variable `name` wherever `_` was written.
    /// Read once, the value goes where it's read. Read more, it's worked out once and kept:
    /// `keep(&name, value) ? body : 0`, where `keep` writes the value to the variable and gives 1
    /// (so the code generators need nothing new: a call, then the rest).
    fn bind(&mut self, name: &str, value: &Expr, body: &Expr) -> Expr {
        // (a string it gives is a new one, held once: see `new_string`)
        let result = self.types.of(body);
        // (an operand kept by `operators` is worked out first, however often it's read: it's
        // left of what its method is called on)
        if reads(body, name) < 2 && !super::operators::kept(name) {
            let mut body = body.clone();
            replace_variable(&mut body, name, value);
            return if result.counted() { self.string_owned(&body) } else { self.expr(&body) };
        }
        let ty = self.types.of(value);
        let variable = Expr::Variable(name.into());
        let kept = if ty.in_memory() {
            let area = self.area(&ty);
            self.temps.push(Local { name: name.into(), ty: area, init: None, data: None });
            let size = self.size(&ty);
            let from = self.expr(value);
            bin(call(COPY, vec![cast(address_of(variable), bytes()), from, int(size)]), Token::BangEqual, int(0))
        } else {
            let declared = match ty.resolved() {
                Ty::Unknown | Ty::Void => Type::Int,
                t => self.lower_type(&t.declared()),
            };
            self.temps.push(Local { name: name.into(), ty: declared, init: None, data: None });
            // the function that keeps a value of this size, and the type it takes
            let (keep, takes) = match ty.resolved() {
                Ty::Float => (KEEP_FLOAT, Type::Float),
                Ty::F32 => (KEEP_F32, Type::F32),
                Ty::U8 | Ty::I8 => (KEEP_BYTE, Type::U8),
                t if t.is_ptr() || t.counted() => (KEEP_ADDRESS, bytes()),
                _ => (KEEP_INT, Type::Int),
            };
            let value = self.expr(value);
            call(keep, vec![cast(address_of(variable), pointer_to(takes.clone())), cast(value, takes)])
        };
        let then = if result.counted() { self.string_owned(body) } else { self.expr(body) };
        let otherwise = match result.resolved() {
            Ty::Float => Expr::Literal(Literal::Float(0.0)),
            Ty::F32 => cast(Expr::Literal(Literal::Float(0.0)), Type::F32),
            Ty::Int | Ty::Unknown | Ty::Void => int(0),
            t if t.in_memory() => cast(int(0), pointer_to(self.area(&t))),
            t => cast(int(0), self.lower_type(&t.declared())),
        };
        Expr::Ternary { cond: Part::new(kept), then: Part::new(then), otherwise: Part::new(otherwise) }
    }

    /// `e` (of type `ty`) lowered, if it's arithmetic, a comparison or a conversion with a new type.
    fn newtype_expr(&mut self, e: &Expr, ty: &Ty) -> Option<Expr> {
        let is_newtype = |l: &Self, e: &Expr| l.newtype(&l.types.of(e)).is_some();
        let name = |t: &Ty| match t {
            Ty::Struct(n) => n.clone(),
            _ => unreachable!(),
        };
        Some(match e {
            // comparisons of the values (also `==`: a number written in the code has no struct)
            Expr::Binary { left, op, right }
                if matches!(op, Token::EqualEqual | Token::BangEqual | Token::Less | Token::LessEqual | Token::Greater | Token::GreaterEqual)
                    && (is_newtype(self, left) || is_newtype(self, right)) =>
            {
                let (l, r) = (self.unwrap(left), self.unwrap(right));
                bin(l, op.clone(), r)
            }
            Expr::Chain { operands, ops } if operands.iter().any(|o| is_newtype(self, o)) => {
                Expr::Chain { operands: operands.iter().map(|o| self.unwrap(o)).collect(), ops: ops.clone() }
            }
            _ if self.newtype(ty).is_none() => match e {
                // a new type's value as another type: `float(m)`, `m as int`
                Expr::Cast { expr, ty: target } if is_newtype(self, expr) => {
                    let value = self.unwrap(expr);
                    let target = self.lower_type(target);
                    cast(value, target)
                }
                _ => return None,
            },
            // arithmetic on the values, giving a new one
            Expr::Binary { left, op, right } if !matches!(op, Token::AndAnd | Token::OrOr) => {
                let (l, r) = (self.unwrap(left), self.unwrap(right));
                self.wrap(&name(ty), bin(l, op.clone(), r))
            }
            // a division keeps where it's written, for the error when it divides by zero
            Expr::At { expr, at } => match &**expr {
                Expr::Binary { left, op, right } => {
                    let (l, r) = (self.unwrap(left), self.unwrap(right));
                    let divided = Expr::At { expr: Part::new(bin(l, op.clone(), r)), at: at.clone() };
                    self.wrap(&name(ty), divided)
                }
                _ => return None,
            },
            Expr::Unary { op: op @ (Token::Minus | Token::Tilde), expr } => {
                let value = self.unwrap(expr);
                self.wrap(&name(ty), Expr::Unary { op: op.clone(), expr: Part::new(value) })
            }
            // `Meters(x)` written as a conversion: `x as Meters`, `(Meters)x`
            Expr::Cast { expr, ty: _ } => {
                let base = self.newtype(ty).unwrap();
                let value = self.unwrap(expr);
                let lowered = self.lower_type(&base);
                self.wrap(&name(ty), cast(value, lowered))
            }
            _ => return None,
        })
    }

    /// `e` going where a value of type `expected` is needed: a struct literal in braces alone
    /// takes that type, and a struct (or a pointer to one) becomes a view of a trait.
    fn value_into(&mut self, e: &Expr, expected: &Ty) -> Expr {
        // Rust's `f(&n)`, for a number that's a struct: the number itself (see `Types::by_value`)
        if let Expr::Unary { op: Token::Ampersand, expr } = e
            && matches!(expected, Ty::Struct(_) | Ty::Cell(_))
            && self.types.by_value(e) == *expected
        {
            return self.value_into(expr, expected);
        }
        if self.types.text_lent(e, expected)
            && let Expr::Unary { expr, .. } = super::maps::unmarked(e)
        {
            return self.value_into(expr, expected);
        }
        // a float written in the code where a decimal is wanted: the decimal its digits write; a
        // narrower number struct where a wider one is: made that (see `operators::widen`)
        if let Ty::Struct(s) = expected {
            if let Some(exact) = super::operators::float_as_decimal(self.defs, e, s) {
                return self.value_into(&exact, expected);
            }
            if let Ty::Struct(from) = self.types.of(e)
                && let Some(make) = super::operators::widen(self.defs, &from, s)
            {
                return self.value_into(&Expr::Call { name: make, args: vec![e.clone()] }, expected);
            }
        }
        // a number where a struct that makes numbers its own is wanted: made one (`let n: bigint = 5`)
        if let Ty::Struct(s) = expected
            && self.types.of(e).is_number()
            && let Some(make) = super::operators::coerce_from(self.defs, s, &self.types.of(e))
        {
            return self.value_into(&Expr::Call { name: make, args: vec![e.clone()] }, expected);
        }
        // an array where a list is wanted: a new list of its values, to look at (and one filled
        // with a number: of the numbers wanted)
        if expected.counted() && (self.types.of(e).array().is_some() || structs::filled_with(e).is_some()) {
            self.list_wanted = list_name(expected);
            let value = self.string(e);
            self.list_wanted = None;
            return value;
        }
        // a value with a destructor going into a place that holds it (not a view) is moved there:
        // a variable no longer holds it, and a new one isn't a temporary
        let found = self.types.of(e);
        if matches!(expected, Ty::Struct(_) | Ty::Array(..)) && self.types.needs_drop(&found) {
            // (a struct or array just made is taken over as it is, whatever it holds)
            let made = matches!(unmarked(e), Expr::StructLit { .. } | Expr::Call { .. } | Expr::Method { .. } | Expr::ArrayLit { .. } | Expr::Variant { .. });
            if !self.types.has_destructor(&found) && !made {
                // one that only holds strings is copied: the copy holds each of them once more
                // (a `for` loop's variable only looks at each value)
                let from = self.value_into_place(e, expected);
                if self.borrowing {
                    return from;
                }
                let copy = self.temp_record(expected);
                let size = self.size(expected);
                let keep = self.keep_function(expected);
                let copied = call(COPY, vec![copy, from, int(size)]);
                return call(&keep, vec![cast(self.stamped(copied, expected), bytes())]);
            }
            if let Expr::Variable(v) = e
                && let Some(flag) = self.flags.get(v)
            {
                self.before.push(IRNode::Assign { name: flag.clone(), value: int(0) });
            }
            self.consuming = true;
        }
        let value = self.value_into_place(e, expected);
        self.consuming = false;
        value
    }

    /// Whether `e`, going into a place of type `t`, is a copy of a struct (or array) that only
    /// holds strings, as `value_into` makes it: one of that type that isn't just made.
    fn copied_and_kept(&self, e: &Expr, t: &Ty) -> bool {
        matches!(t, Ty::Struct(_) | Ty::Array(..))
            && self.types.of(e) == *t
            && self.types.needs_drop(t)
            && !self.types.has_destructor(t)
            && !matches!(e, Expr::Unary { op: Token::Ampersand, .. })
            && !matches!(unmarked(e), Expr::StructLit { .. } | Expr::Call { .. } | Expr::Method { .. } | Expr::ArrayLit { .. } | Expr::Variant { .. })
    }

    fn value_into_place(&mut self, e: &Expr, expected: &Ty) -> Expr {
        if let (Expr::StructLit { name: None, fields, call, .. }, Ty::Struct(s)) = (e, expected) {
            return self.literal(s, fields, *call);
        }
        // `new Point(...)` going where a pointer is needed: on the heap
        if let (Expr::StructLit { name: Some(s), fields, call, heap: Heap::IfPointer, .. }, Ty::Ptr(pointee)) = (e, expected)
            && let Ty::Struct(class) = &**pointee
            && (s == class || self.defs.is_made_from(s, class))
        {
            return self.heap(s, fields, *call);
        }
        // `{1, 2, 3}` (C) and `[1, 2, 3]` going into an array: values of its type
        match (e, expected) {
            (Expr::StructLit { name: None, fields, .. }, Ty::Array(elem, len)) => {
                let values: Vec<Expr> = fields.iter().map(|(_, v)| v.clone()).collect();
                return self.array_value(&values, *len, false, elem);
            }
            (Expr::ArrayLit { elems, len, repeat, elem: None, .. }, Ty::Array(elem, _)) => return self.array_value(elems, *len, *repeat, elem),
            _ => {}
        }
        // a number written in the code, going into a new type
        if let (Some(_), Ty::Struct(s)) = (self.newtype(expected), expected)
            && self.types.of(e) != *expected
        {
            let value = self.expr(e);
            return self.wrap(s, value);
        }
        if let Ty::View(_) = expected
            && let Some(strukt) = self.viewed(e)
        {
            let data = self.expr(e);
            return self.view_of(data, &strukt);
        }
        // a number going into a bool is whether it's something other than zero (as in C)
        if *expected == Ty::Bool {
            return self.truth(e);
        }
        // a value where an optional is expected: nothing (`null`, `None`) is its `None`, anything
        // else that isn't one already is wrapped (`Some`)
        if let Ty::Struct(optional) = expected
            && self.defs.optional_inner(optional).is_some()
            && self.types.of(e) != *expected
        {
            let nothing = is_nothing(e);
            return if nothing { self.variant(optional, structs::NONE, &[]) } else { self.variant(optional, structs::SOME, &[(None, e.clone())]) };
        }
        // a string written in the code where a value of an enum of strings goes (`type Dir = "up" |
        // "down"`): the value it names; also as what a `? :` or a `match` gives
        if let Ty::Enum(name) = expected
            && let Some(named) = enum_strings(e, name)
        {
            return self.expr(&named);
        }
        // a string where C's text is needed (a `*u8`) goes as its bytes; text written in the code
        // is C's text there, as it is
        if self.types.of(e) == Ty::Str && expected.is_ptr() {
            return self.c_text(e);
        }
        // a number kept another way than the place it goes to (a `u32`, a 64-bit number): converted
        let found = self.types.of(e);
        let special = |t: &Ty| t.beyond_int();
        let number = |t: &Ty| t.is_number() || *t == Ty::Char;
        if (special(expected) || special(&found)) && number(expected) && number(&found) {
            return self.convert(e, expected);
        }
        self.expr(e)
    }

    /// The struct `e` is (or points to), if a view of it is made from it.
    fn viewed(&self, e: &Expr) -> Option<Name> {
        match self.types.of(e) {
            Ty::Struct(s) => Some(s.as_str().into()),
            Ty::Ptr(inner) => match *inner {
                Ty::Struct(s) => Some(s.as_str().into()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether `e` going where `expected` is needed makes a new struct (or view) no one else sees,
    /// which needn't be copied to be passed.
    fn fresh(&self, e: &Expr, expected: &Ty) -> bool {
        match unmarked(e) {
            Expr::StructLit { .. } => true,
            Expr::Call { .. } | Expr::Method { .. } | Expr::Variant { .. } if self.types.of(e).in_memory() => true,
            // a 64-bit number just worked out is in a place of its own; a variable's isn't
            _ if expected.is_wide() => matches!(e, Expr::Binary { .. } | Expr::Literal(_) | Expr::At { .. }),
            _ => matches!(expected, Ty::View(_)) && self.viewed(e).is_some(),
        }
    }

    /// Whether the program defines a function `name` itself.
    fn made_by_program(&self, name: &str) -> bool {
        self.types.param_types(name).is_some()
    }

    /// The address of array `array`'s first value (of type `elem`).
    fn first_value(&mut self, array: &Expr, elem: &Ty) -> Expr {
        let lowered = self.lower_type(&elem.declared());
        let at = self.expr(array);
        cast(at, pointer_to(lowered))
    }

    /// Index `e` (a `Bounds` keeps where it's written): checked to be below `len` while the
    /// program runs (unless it's a number in range).
    fn checked(&mut self, e: &Expr, len: Option<usize>) -> Expr {
        let Expr::Bounds { index, at } = e else { return self.index(e) };
        let lowered = if len.is_some() { self.near_index(index, at) } else { self.index(index) };
        match len {
            Some(len) if !matches!(int_constant(index), Some(k) if k >= 0 && k < len as i64) => {
                call(INDEX, vec![lowered, int(len as i64), Expr::Literal(Literal::String(at.clone()))])
            }
            _ => lowered,
        }
    }

    /// A view of struct `strukt` at `data` (of a class: of the class the value says it is).
    fn view_of(&mut self, data: Expr, strukt: &str) -> Expr {
        let view = self.temp_record(&Ty::View(String::new().into()));
        if self.defs.is_polymorphic(strukt) {
            return call(CLASS_VIEW, vec![view, cast(data, bytes())]);
        }
        call(VIEW, vec![view, cast(data, bytes()), int(self.defs.struct_id(strukt))])
    }

    /// Arguments `args` for parameters of types `params`: a struct goes as the address of a copy
    /// (unless it's a new one already), a struct for a trait as a view of it. `lent`: those lent to the function, and
    /// whether nothing changes while it runs (see `lending::still`).
    fn args(&mut self, params: &[Ty], args: &[Expr], (lent, still): (&[bool], bool), receiver: Option<&Expr>, fixed: bool) -> Vec<Expr> {
        args.iter()
            .enumerate()
            .map(|(i, a)| match params.get(i) {
                Some(p) if p.in_memory() && lent.get(i) == Some(&true) => {
                    let others: Vec<&Expr> = receiver.into_iter().chain(args.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| o)).collect();
                    if still && self.types.of(a) == *p && super::lending::place(a) && others.iter().all(|o| super::lending::calls_nothing(o)) {
                        return self.expr(a);
                    }
                    self.lent_arg(a, p, &others)
                }
                Some(p) if p.in_memory() => {
                    let value = self.value_into(a, p);
                    if self.fresh(a, p) {
                        value
                    } else {
                        let copy = self.temp_record(p);
                        let size = self.size(p);
                        self.stamped(call(COPY, vec![copy, wide_from(value, p), int(size)]), p)
                    }
                }
                Some(p) if p.counted() && (self.types.of(a).counted() || self.types.of(a).array().is_some()) => {
                    self.list_wanted = list_name(p);
                    // (a field's, for a function that can't change it: as it is, see `fixed`)
                    let value = if fixed && matches!(unmarked(a), Expr::Field { .. }) { self.string(a) } else { self.string_argument(a) };
                    self.list_wanted = None;
                    value
                }
                Some(p) => self.value_into(a, p),
                None => self.expr(a),
            })
            .collect()
    }

    /// Argument `a` for a struct parameter of type `p` lent to the function (see `lending`): a
    /// local variable's own place, or its field's (or a field's of a struct lent to this
    /// function), if nothing else in the call (`others`) can change it; a struct just made,
    /// cleaned up after the statement; anything else, a copy of its own cleaned up after the
    /// statement.
    fn lent_arg(&mut self, a: &Expr, p: &Ty, others: &[&Expr]) -> Expr {
        if self.types.of(a) == *p {
            let mut inner = a;
            while let Expr::At { expr, .. } = inner {
                inner = expr;
            }
            if let Expr::Variable(v) = inner
                && !self.globals.contains(v)
                && !self.addressed.contains(v)
                && !super::cells::is_cell(v)
                && !others.iter().any(|o| self.may_change(o, v))
            {
                return self.expr(a);
            }
            // (a field of a field ... of a variable, none of them reached through an address:
            // what only that variable holds; not `self`'s, which may be anything's, nor a
            // lambda's captured variable's, nor the struct being made in the caller's place)
            if let Some(v) = self.field_root(inner)
                && !self.globals.contains(&v)
                && !self.addressed.contains(&v)
                && !super::cells::is_cell(&v)
                && v != param_var(&self.func, "self")
                && self.in_place.as_ref() != Some(&v)
                && !self.closures.get(&self.func).is_some_and(|c| c.contains(&v))
                && !others.iter().any(|o| self.may_change(o, &v))
            {
                return self.expr(a);
            }
            if matches!(inner, Expr::Call { .. } | Expr::Method { .. }) {
                return self.expr(a);
            }
            // (a struct just made, `(x, y)`, holding nothing to let go of: lent where it's made)
            if matches!(inner, Expr::StructLit { heap: Heap::No, .. }) && !self.types.needs_drop(p) {
                return self.value_into(a, p);
            }
        }
        let value = self.value_into(a, p);
        let copy = self.temp_record(p);
        let size = self.size(p);
        let copied = self.stamped(call(COPY, vec![copy.clone(), wide_from(value, p), int(size)]), p);
        if !self.types.needs_drop(p) {
            return copied;
        }
        let function = self.drop_function(p);
        self.after.push(statement(call(&function, vec![cast(copy.clone(), bytes())])));
        let empty = statement(call(ZERO, vec![cast(copy, bytes()), int(size)]));
        self.after.push(empty.clone());
        self.empty_first.push(empty);
        copied
    }

    /// Whether working out `e` (another value of a call that's lent variable `v`) might change
    /// `v`: not where `v` is only read in it, as itself or a field of it, as a value given to a
    /// function (which gets a copy of its own, or `v` itself lent, to read), or as the receiver
    /// of a method that only reads `self` (`a.T @ a`, `v / norm(v)`).
    fn may_change(&self, e: &Expr, v: &str) -> bool {
        if !super::lending::mentions(e, v) {
            return false;
        }
        let read = |x: &Expr| matches!(unmarked(x), Expr::Variable(w) if w == v);
        match e {
            Expr::Variable(_) => false,
            Expr::At { expr, .. } | Expr::Cast { expr, .. } => self.may_change(expr, v),
            Expr::Field { base, .. } => !read(base) && self.may_change(base, v),
            Expr::Binary { left, op, right } if !matches!(op, Token::Assign) => self.may_change(left, v) || self.may_change(right, v),
            Expr::Call { name, args } if self.types.param_types(name).is_some() => args.iter().any(|a| !read(a) && self.may_change(a, v)),
            Expr::Method { receiver, method, args } => {
                let ty = self.types.of(receiver);
                let reads_self = match self.types.method_target(&ty, method) {
                    MethodTarget::Struct { method: m, .. } => !m.receiver || self.self_readers.contains(&m.function),
                    MethodTarget::Function(_) | MethodTarget::Len => true,
                    _ => false,
                };
                let receiver_ok = if read(receiver) { reads_self } else { !self.may_change(receiver, v) };
                !receiver_ok || args.iter().any(|a| !read(a) && self.may_change(a, v))
            }
            _ => true,
        }
    }

    /// The variable whose struct field `e` is (`v.a`, `v.a.b`), if each struct it's a field of
    /// is in that variable's own place, not reached through an address.
    fn field_root(&self, e: &Expr) -> Option<Name> {
        let Expr::Field { base, .. } = e else { return None };
        let mut base: &Expr = base;
        while let Expr::At { expr, .. } = base {
            base = expr;
        }
        if !matches!(self.types.of(base), Ty::Struct(_)) {
            return None;
        }
        match base {
            Expr::Variable(v) => Some(v.clone()),
            Expr::Field { .. } => self.field_root(base),
            _ => None,
        }
    }

    /// A call of `name`; a Surf function returning a struct gets where to put it.
    fn call(&mut self, name: &str, args: &[Expr]) -> Expr {
        // `__sf_same(&a, &b)` (in `lists.sf`): whether two values of any type are equal
        if name == "__sf_same"
            && let [a, b] = args
        {
            let held = self.types.of(a).pointee();
            let (a, b) = (self.expr(a), self.expr(b));
            let differ = self.differ(cast(a, bytes()), cast(b, bytes()), &held);
            return bin(differ, Token::EqualEqual, int(0));
        }
        // `__sf_shown(&x)` (in `maps.sf`'s messages): a value of any type as a string, if it can be
        // shown in one (a struct with a `__str__` is its call by now: see `operators`); the name of
        // its type if not (as C#'s `ToString` of a class without its own shows it)
        if name == "__sf_shown"
            && let [place] = args
        {
            let value = match place {
                Expr::Unary { op: Token::Ampersand, expr } => &**expr,
                other => other,
            };
            let ty = self.types.of(value);
            let whole = self.types.list_element(&ty).is_some() || self.types.map_types(&ty).is_some() || self.types.set_element(&ty).is_some();
            if whole || matches!(ty, Ty::Fn(..)) || (ty.is_record() && self.newtype(&ty).is_none()) {
                return self.string(&Expr::Literal(Literal::String(ty.name().into())));
            }
            if ty == Ty::Str {
                return self.string(value);
            }
            return self.as_string(value, &ty);
        }
        // `__sf_kept(x)`: a list's copy is made by `maps::brackets`, in a program with maps or
        // sets; one without has no use for it (a list's `__kept__`, unused): the value as it is
        if name == super::maps::KEPT
            && let [value] = args
        {
            return self.expr(value);
        }
        // `__sf_hash(&key)` (in `maps.sf`): a hash of a value of any type, equal for equal values
        if name == "__sf_hash"
            && let [place] = args
        {
            let held = self.types.of(place).pointee();
            let at = self.expr(place);
            return self.hash_at(cast(at, bytes()), &held);
        }
        // `__sf_fresh(&place)` (in `maps.sf`): a place just given zeros given a new value of its
        // type instead, where one is made new (an empty list or map: C++'s `m[k].push_back(x)`)
        if name == "__sf_fresh"
            && let [place] = args
        {
            let held = self.types.of(place).pointee();
            let new = shared_name(&held)
                .and_then(|shared| self.defs.method(&shared, "new"))
                .filter(|m| self.types.param_types(&m.function).is_some_and(|p| p.is_empty()))
                .map(|m| m.function.clone());
            let Some(new) = new else { return int(0) };
            let at = self.expr(place);
            let helper = format!("__sf_fresh{new}");
            let made = helper.clone();
            self.generate(&helper, vec![(("slot").into(), bytes())], Type::Void, move |_| {
                let slot = Expr::Variable(param_var(&made, "slot").into());
                vec![IRNode::Store { dst: deref(cast(slot, pointer_to(bytes()))), value: call(&new, Vec::new()) }]
            });
            return call(&helper, vec![cast(at, bytes())]);
        }
        // `__sf_held(&place)` (in `maps.sf`, `sets.sf`): 1 if a value of the place's type holds
        // others it lets go of (strings, lists, ...), else 0, as the program is made: a place it's
        // put in must hold zeros first (what's there is let go of), others needn't be cleared
        if name == "__sf_held"
            && let [place] = args
        {
            let held = self.types.of(place).pointee();
            return int(i64::from(self.types.needs_drop(&held)));
        }
        // `__sf_whole(&place)` (in `arrays.sf`): what whole number a place holds: 1 a `u32`, 2 an
        // int, 3 a `u64`, 4 an `i64`; 0 anything else
        if name == "__sf_whole_kind"
            && let [place] = args
        {
            return int(match self.types.of(place).pointee() {
                Ty::U32 => 1,
                Ty::Int => 2,
                Ty::U64 => 3,
                Ty::I64 => 4,
                _ => 0,
            });
        }
        // `__sf_number(&place)` (in `heap.sf`): 1 if a place holds a number, a character or a bool, which a register holds
        if name == "__sf_number"
            && let [place] = args
        {
            let held = self.types.of(place).pointee();
            return int(i64::from(held.is_number() || matches!(held, Ty::Bool | Ty::Char)));
        }
        // `__sf_pair(&place)` (in `heap.sf`): 1 if a place holds a tuple of two ints (or characters), compared quickest as
        // one number of 64 bits (not for the shortest code)
        if name == "__sf_pair"
            && let [place] = args
        {
            let fields = match self.types.of(place).pointee() {
                Ty::Struct(held) if super::tuples::size(&held) == Some(2) => self.defs.strukt(&held).map(|def| def.fields.iter().filter(|f| matches!(f.ty, Type::Int | Type::Char)).count()),
                _ => None,
            };
            return int(i64::from(fields == Some(2) && self.pointer == 8 && !self.small));
        }
        // `memcpy(to, from, sizeof(T))`, `memset(at, 0, 8)`: a few bytes, as many as told here, are moved
        // where they are, as a struct's are, with no call (where that takes a move or two of up to 16)
        if let ("memcpy", [to, from, size]) | ("memset", [to, from, size]) = (name, args)
            && !self.made_by_program(name)
            && self.types.of(to).is_ptr()
            && (if name == "memcpy" { self.types.of(from).is_ptr() } else { int_literal(from) == Some(0) })
            && let Some(size) = match size {
                Expr::Sizeof(t) => Some(self.size_align(t).0),
                size => int_literal(size),
            }
            && (matches!(size, 1..=6 | 8..=10 | 12) || (16..=64).contains(&size))
        {
            let to_held = self.types.of(to).pointee();
            let to = cast(self.expr(to), bytes());
            if name == "memset" {
                return call(ZERO, vec![to, int(size)]);
            }
            // (a 64-bit number from its place to another's, a sort's or a queue's: whole, see `wide_from`)
            let held = [to_held, self.types.of(from).pointee()];
            let from = cast(self.expr(from), bytes());
            let from = if size == 8 && held.iter().all(|t| matches!(t, Ty::I64 | Ty::U64)) { wide_from(from, &Ty::U64) } else { from };
            return call(COPY, vec![to, from, int(size)]);
        }
        // `__sf_forget(&place)` (in `lists.sf`): what's at a place of any type is let go of
        if name == "__sf_forget"
            && let [place] = args
        {
            let held = self.types.of(place).pointee();
            let at = self.expr(place);
            return if self.types.needs_drop(&held) {
                let drop = self.drop_function(&held);
                call(&drop, vec![cast(at, bytes())])
            } else {
                int(0)
            };
        }
        let params = self.types.param_types(name);
        // (Windows' C library has no `snprintf`: its values in memory, as its `_vsnprintf` takes them)
        if name == "snprintf"
            && params.is_none()
            && self.defs.windows
            && let [to, room, format, values @ ..] = args
        {
            let list = self.temp(Type::Array(Box::new(Type::Int), values.len() * 2 + 2));
            let list = cast(address_of(Expr::Variable(list.into())), bytes());
            let mut given = Vec::new();
            for a in [to, format] {
                self.c_argument(name, a, &mut given);
            }
            let room = self.convert(room, &Ty::Int);
            let mut at = 0;
            for a in values {
                let ty = self.types.of(a);
                let (held, size) = match &ty {
                    Ty::Float | Ty::F32 => (Type::Float, 8),
                    t if t.is_wide() => (bytes(), 8),
                    Ty::Str | Ty::Ptr(_) | Ty::Fn(..) => (bytes(), self.pointer),
                    Ty::U32 if self.pointer == 8 => (bytes(), 8),
                    _ => (Type::Int, self.pointer),
                };
                let mut parts = Vec::new();
                if held == Type::Float {
                    parts.push(self.convert(a, &Ty::Float));
                } else {
                    self.c_argument(name, a, &mut parts);
                }
                // (a 64-bit number is two ints on a 32-bit system)
                let (held, size) = if parts.len() > 1 { (Type::Int, 4) } else { (held, size) };
                for value in parts {
                    let place = deref(cast(bin(list.clone(), Token::Plus, int(at)), pointer_to(held.clone())));
                    self.before.push(IRNode::Store { dst: place, value });
                    at += size;
                }
            }
            let format = given.remove(1);
            return call("__sf_snprintf", vec![given.remove(0), room, format, list]);
        }
        let mut lowered = match &params {
            Some(p) => {
                let lent = self.lends.get(name).cloned().unwrap_or_default();
                let fixed = fixed(name, p, self.defs);
                self.args(p, args, (&lent, self.still.contains(name)), None, fixed)
            }
            None => {
                let mut lowered = Vec::new();
                for a in args {
                    self.c_argument(name, a, &mut lowered);
                }
                if name == "printf" && !super::runtime::is_runtime(&self.func) {
                    let mut format = args.first();
                    while let Some(Expr::At { expr, .. }) = format {
                        format = Some(expr);
                    }
                    if !matches!(format, Some(Expr::Literal(_))) {
                        self.printed.unknown_format.store(true, std::sync::atomic::Ordering::Relaxed);
                        crate::ready::varies(&self.func);
                    }
                }
                lowered
            }
        };
        let returns = self.types.returns(name);
        if params.is_some() && returns.in_memory() {
            let result = self.temp_record(&returns);
            lowered.push(result.clone());
            self.last_temp = Some(result);
        }
        call(name, lowered)
    }

    /// `receiver.method(args)`.
    fn method(&mut self, receiver: &Expr, method: &str, args: &[Expr]) -> Expr {
        if method == structs::CALL_VALUE {
            return self.call_value(receiver, args);
        }
        let ty = self.types.of(receiver);
        let (function, first, params, returns) = match self.types.method_target(&ty, method) {
            MethodTarget::Struct { strukt, method: m } => {
                let params = self.types.param_types(&m.function).unwrap_or_default();
                let returns = self.types.returns(&m.function);
                // through a pointer, a view or `self`, the value may be of a class made from
                // `strukt`: the version of the class it really is
                let maybe_other = matches!(ty, Ty::Ptr(_) | Ty::View(_)) || self.is_self(receiver);
                if m.receiver && maybe_other && !self.defs.subclasses(&strukt).is_empty() {
                    let function = self.class_dispatcher(&strukt, method);
                    let lowered = self.expr(receiver);
                    let this = if matches!(ty, Ty::View(_)) { self.view_data(lowered) } else { cast(lowered, bytes()) };
                    (function.into(), this, params.get(1..).unwrap_or_default().to_vec(), returns)
                } else {
                    let this = match &ty {
                        Ty::View(_) => {
                            let lowered = self.expr(receiver);
                            self.view_data(lowered)
                        }
                        _ => self.before(args, |l| l.expr(receiver)),
                    };
                    (m.function.clone(), this, params.get(1..).unwrap_or_default().to_vec(), returns)
                }
            }
            MethodTarget::Inherited { strukt, sig, .. } => {
                let this = self.expr(receiver);
                let view = self.view_of(this, &strukt);
                let params = sig.params.iter().map(|(_, t)| Ty::from_declared(t)).collect();
                (sig.default.clone().expect("an inherited method has a body"), view, params, Ty::from_declared(&sig.returns))
            }
            MethodTarget::Dynamic { interface, sig } => {
                let function = self.dispatcher(&interface.name, &sig.name);
                let view = self.expr(receiver);
                let params = sig.params.iter().map(|(_, t)| Ty::from_declared(t)).collect();
                (function.into(), view, params, Ty::from_declared(&sig.returns))
            }
            MethodTarget::Float => return self.expr(&super::runtime::float_method(receiver.clone(), method, args.to_vec())),
            MethodTarget::Len => return int(ty.array().map_or(0, |(_, n)| n as i64)),
            MethodTarget::Text(m) => return self.text_method(receiver, m, args, None),
            MethodTarget::Enum(field) => {
                let Ty::Enum(name) = &ty else { unreachable!() };
                return self.enum_field(receiver, name, &field);
            }
            // a function called as a method: `x.double()` is `double(x)`
            MethodTarget::Function(function) => {
                let mut all = vec![receiver.clone()];
                all.extend(args.iter().cloned());
                return self.call(&function, &all);
            }
            // an array's function (see `arrays.sf`): the array, how many values it has, then the rest
            MethodTarget::Array(function) => {
                let n = ty.array().map_or(0, |(_, n)| n as i64);
                let mut all = vec![receiver.clone(), int(n)];
                all.extend(args.iter().cloned());
                return self.call(&function, &all);
            }
            // a field that holds a function, called
            MethodTarget::Field(..) => {
                let field = Expr::Field { base: Part::new(receiver.clone()), field: method.into() };
                return self.call_value(&field, args);
            }
            // `super()` for a class made from one without a constructor: nothing to run
            MethodTarget::Missing if method == CONSTRUCTOR => return int(0),
            // (a library's that wasn't read: the program is read again, with it)
            MethodTarget::Missing if self.defs.methods.reading.is_some() => std::panic::resume_unwind(Box::new(format!("`{method}` of `{}` wasn't read", ty.name()))),
            MethodTarget::Missing => panic!("no method `{method}` on `{}` reached `lower`", ty.name()),
        };
        let lent = self.lends.get(&function).map(|l| l.get(1..).unwrap_or_default().to_vec()).unwrap_or_default();
        let mut lowered = vec![first];
        lowered.extend(self.args(&params, args, (&lent, self.still.contains(&function)), Some(receiver), false));
        if returns.in_memory() {
            let result = self.temp_record(&returns);
            lowered.push(result.clone());
            self.last_temp = Some(result);
        }
        call(&function, lowered)
    }

    /// The address of field `field` of what `base` is (or points to).
    fn field_address(&mut self, base: &Expr, field: &str) -> Expr {
        let ty = self.types.of(base);
        let field_ty = self.types.field_type(base, field).unwrap_or(Ty::Unknown).declared();
        match ty.record() {
            Some(Ty::Struct(s)) => {
                let at = self.expr(base);
                // (through a pointer: a null one stops the program, saying where)
                let at = if ty.is_ptr() { self.used_pointer(base, at, None) } else { at };
                let offset = self.offset(&s, field);
                self.at_offset(at, offset, &field_ty)
            }
            // a class's view: the field is where it is in the class (those made from it start the same)
            Some(Ty::View(t)) if self.defs.strukt(&t).is_some() => {
                let lowered = self.expr(base);
                let data = self.view_data(lowered);
                let offset = self.offset(&t, field);
                self.at_offset(data, offset, &field_ty)
            }
            Some(Ty::View(t)) => {
                let function = self.field_function(&t, field);
                let view = self.expr(base);
                let lowered = self.lower_type(&field_ty);
                cast(call(&function, vec![view]), pointer_to(lowered))
            }
            _ => panic!("a field of `{}` reached `lower` (in `{}`: {:?})", ty.name(), self.func, base),
        }
    }

    /// Struct `strukt` made by `new` from `fields`, on the heap, right where it stays: a pointer to it.
    fn heap(&mut self, strukt: &str, fields: &[(Option<Name>, Expr)], call_form: bool) -> Expr {
        let size = self.size(&Ty::Struct(strukt.into()));
        let area = pointer_to(self.area(&Ty::Struct(strukt.into())));
        let ty = self.lower_type(&Type::Pointer(Box::new(Type::Struct(strukt.into()))));
        // (a class others are made from, or made from one, is given back through a pointer that
        // may not say how big it is)
        crate::ready::varies(&self.func);
        let small = self.small_blocks && !self.defs.is_polymorphic(strukt);
        let room = cast(call(if small { "__sf_new_small" } else { NEW }, vec![int(size)]), area);
        let made = self.literal_in(room, strukt, fields, call_form);
        self.last_temp = None;
        cast(made, ty)
    }

    /// Struct `strukt` made from `fields` (see `Expr::StructLit`), in a temporary area.
    fn literal(&mut self, strukt: &str, fields: &[(Option<Name>, Expr)], call_form: bool) -> Expr {
        let target = self.temp_record(&Ty::Struct(strukt.into()));
        let value = self.literal_in(target.clone(), strukt, fields, call_form);
        self.last_temp = Some(target);
        value
    }

    /// `orders.append(Order { ... })`: the struct made right in its place in the list, not made
    /// elsewhere and copied there; where its values are the same with the list one longer (they
    /// read no memory and call nothing).
    fn made_in_list(&mut self, e: &Expr) -> Option<Expr> {
        let Expr::Method { receiver, method, args } = e else { return None };
        let [Expr::StructLit { name: Some(strukt), fields, call: false, heap: Heap::No, .. }] = &args[..] else { return None };
        if !matches!(&**receiver, Expr::Variable(_)) || !matches!(method.as_str(), "append" | "push" | "push_back" | "add") {
            return None;
        }
        let ty = self.types.of(receiver);
        let list = list_name(&ty)?;
        let element = self.types.list_element(&ty)?;
        let def = self.defs.strukt(strukt)?;
        if element != Ty::Struct(strukt.into()) || def.newtype.is_some() || self.defs.method(&list, "__next__sf").is_none() {
            return None;
        }
        fn same(e: &Expr) -> bool {
            match e {
                Expr::Literal(_) | Expr::Variable(_) => true,
                Expr::Unary { op: Token::Star | Token::Ampersand, .. } => false,
                Expr::Binary { .. } | Expr::Unary { .. } | Expr::Cast { .. } | Expr::At { .. } => super::optimize::children(e).into_iter().all(same),
                _ => false,
            }
        }
        if !fields.iter().all(|(_, value)| same(value) && !self.types.of(value).is_record()) {
            return None;
        }
        let area = pointer_to(self.area(&element));
        let place = self.expr(&Expr::Method { receiver: receiver.clone(), method: ("__next__sf").into(), args: Vec::new().into() });
        Some(self.literal_in(cast(place, area), strukt, fields, false))
    }

    /// What a field of type `ty` is where a struct's literal leaves it out, if that's more than zeros.
    fn empty_value(&self, ty: &Ty) -> Option<Expr> {
        if list_name(ty).is_some() {
            return Some(Expr::ArrayLit { elems: Vec::new().into(), len: 0, repeat: false, elem: None, at: 0 });
        }
        if let Some(name) = shared_name(ty).filter(|name| name.starts_with("Map<") || name.starts_with("Set<") || super::algorithms::counted_queue(name)) {
            let new = self.defs.method(&name, "new")?;
            return Some(call(&new.function, Vec::new()));
        }
        let Ty::Struct(name) = ty else { return None };
        let holds = self.defs.strukt(name)?.fields.iter().any(|f| self.empty_value(&Ty::from_declared(&f.ty)).is_some());
        holds.then(|| Expr::StructLit { name: Some(name.as_str().into()), fields: Vec::new(), call: false, at: 0, heap: super::Heap::No })
    }

    /// Struct `strukt` made from `fields` at `target`.
    fn literal_in(&mut self, target: Expr, strukt: &str, fields: &[(Option<Name>, Expr)], call_form: bool) -> Expr {
        if call_form && let Some(m) = self.defs.method(strukt, CONSTRUCTOR).cloned() {
            // the constructor's parameters, by position or name
            let names: Vec<Name> = self.types.params_of(&m.function).iter().skip(1).cloned().collect();
            let mut ordered: Vec<Option<&Expr>> = vec![None; names.len()];
            let mut next = 0;
            for (name, value) in fields {
                let i = match name {
                    Some(n) => names.iter().position(|p| *p == format!("{}_{n}{VAR_NAME_EXTENSION}", m.function)).unwrap_or(next),
                    None => next,
                };
                if let Some(slot) = ordered.get_mut(i) {
                    *slot = Some(value);
                }
                next = i + 1;
            }
            let values: Vec<Expr> = ordered.into_iter().map(|v| v.cloned().unwrap_or_else(|| int(0))).collect();
            let params = self.types.param_types(&m.function).unwrap_or_default();
            let function = self.constructor_function(strukt, &m.function);
            let mut args = vec![target];
            args.extend(self.args(params.get(1..).unwrap_or_default(), &values, (&[], false), None, false));
            return call(&function, args);
        }
        let def = self.defs.strukt(strukt).expect("a struct literal's struct").clone();
        if def.newtype.is_some()
            && let [(_, value)] = fields
        {
            // `Meters(x)`: the value (of another new type's, too)
            let value = self.unwrap(value);
            let function = self.literal_function(strukt, &[0], &[]);
            return call(&function, vec![target, value]);
        }
        let mut order: Vec<(usize, &Expr)> = Vec::new();
        let mut next = 0;
        for (name, value) in fields {
            let i = match name {
                Some(n) => def.fields.iter().position(|f| f.name == *n).expect("checked"),
                None => next,
            };
            order.push((i, value));
            next = i + 1;
        }
        // (a list, a map or a set left out is an empty one, not none; and so in a struct left out)
        let empty: Vec<(usize, Expr)> = def
            .fields
            .iter()
            .enumerate()
            .filter(|(i, _)| !order.iter().any(|(given, _)| given == i))
            .filter_map(|(i, field)| self.empty_value(&Ty::from_declared(&field.ty)).map(|value| (i, value)))
            .collect();
        order.extend(empty.iter().map(|(i, value)| (*i, value)));
        let indices: Vec<usize> = order.iter().map(|(i, _)| *i).collect();
        // (a string or a list just made by a call, `data: matrix_raw(n)`: the struct's from here,
        // as it is, not held by the function and then once more by the struct)
        let taken: Vec<usize> = order
            .iter()
            .filter(|(i, value)| {
                let ty = Ty::from_declared(&def.fields[*i].ty);
                let made = matches!(unmarked(value), Expr::Call { name, .. } if name != structs::FUNCTION && name != structs::CLOSURE) || matches!(unmarked(value), Expr::Method { .. });
                ty.counted() && made && self.types.of(value) == ty
            })
            .map(|(i, _)| *i)
            .collect();
        let function = self.literal_function(strukt, &indices, &taken);
        let mut args = vec![target];
        for (i, value) in order {
            let ty = Ty::from_declared(&def.fields[i].ty);
            let lowered = if taken.contains(&i) { self.string_value(value) } else { self.value_into(value, &ty) };
            args.push(lowered);
        }
        call(&function, args)
    }

    // ---------------------------------------------------------------- generated functions

    /// A generated function, unless it's made already; `body` makes its body.
    fn generate(&mut self, name: &str, params: Vec<(Name, Type)>, return_type: Type, body: impl FnOnce(&mut Self) -> Vec<IRNode>) {
        if !self.made.insert(name.into()) {
            return;
        }
        // (there's the code of this one)
        if crate::ready::library(name).is_some() {
            let body = vec![IRNode::Call { name: format!("{}{}", super::generics::UNWRITTEN, super::generics::AHEAD).into(), args: Vec::new() }];
            self.generated.push(IRNode::Function { name: name.into(), params, return_type, body });
            return;
        }
        let body = body(self);
        self.generated.push(IRNode::Function { name: name.into(), params, return_type, body });
    }

    /// The function making struct `strukt` from the fields at `indices` (in that order): it zeroes
    /// the struct at its first argument, sets those fields from the others, and returns it. A
    /// string or a list is held once more by the struct, but those at `taken`, which are given to
    /// it (just made: see `literal_in`).
    fn literal_function(&mut self, strukt: &str, indices: &[usize], taken: &[usize]) -> String {
        let key = (Name::from(strukt), indices.to_vec(), taken.to_vec());
        if let Some(name) = self.literals.get(&key) {
            return name.to_string();
        }
        // (named by what it sets: the same in every program)
        let set: Vec<Name> = indices.iter().map(|i| if taken.contains(i) { format!("{i}t") } else { i.to_string() }).map(Name::from).collect();
        let name = format!("__sf_l{}{strukt}_{}", strukt.len(), set.join("_"));
        self.literals.insert(key, name.as_str().into());
        let def = self.defs.strukt(strukt).unwrap().clone();
        let t = Ty::Struct(strukt.into());
        let area = pointer_to(self.area(&t));
        let size = self.size(&t);
        if indices.iter().all(|&i| {
            let ty = Ty::from_declared(&def.fields[i].ty);
            !ty.in_memory() && !ty.counted()
        }) {
            self.by_value.insert(name.as_str().into());
        }
        let mut params = vec![("dst".into(), area.clone())];
        for &i in indices {
            let ty = Ty::from_declared(&def.fields[i].ty);
            let lowered = if ty.in_memory() { pointer_to(self.area(&ty)) } else { self.lower_type(&def.fields[i].ty) };
            params.push((format!("f{i}").into(), lowered));
        }
        let (indices, taken) = (indices.to_vec(), taken.to_vec());
        let made = name.clone();
        self.generate(&made, params, area, move |l| {
            let dst = Expr::Variable(param_var(&name, "dst").into());
            // (an unsigned field of 1 or 2 bytes with nothing after it to the next 4: written with
            // those bytes as 4 (0s after it), so that the struct read back 4 bytes at a time is
            // read as written, see `lir`'s copies)
            let offsets: Vec<i64> = def.fields.iter().map(|f| l.offset(&def.name, &f.name)).collect();
            let widened = |i: usize| -> bool {
                let ty = Ty::from_declared(&def.fields[i].ty);
                let next = offsets.iter().copied().filter(|&o| o > offsets[i]).min().unwrap_or(size);
                matches!(ty, Ty::Bool | Ty::U8 | Ty::U16) && offsets[i] % 4 == 0 && next >= offsets[i] + 4
            };
            // (every byte written by the fields: nothing to zero first)
            let plain = indices.len() == def.fields.len() && !l.defs.is_polymorphic(&def.name) && def.fields.iter().all(|f| {
                let ty = Ty::from_declared(&f.ty);
                (!ty.in_memory() || matches!(ty, Ty::I64 | Ty::U64)) && !ty.counted()
            });
            let mut covered = vec![false; size as usize];
            if plain {
                for i in 0..def.fields.len() {
                    let ty = Ty::from_declared(&def.fields[i].ty);
                    let bytes = if widened(i) { 4 } else { l.size(&ty) };
                    for b in offsets[i]..(offsets[i] + bytes).min(size) {
                        covered[b as usize] = true;
                    }
                }
            }
            let mut body = Vec::new();
            if !(plain && covered.iter().all(|c| *c)) {
                let zeroed = call(ZERO, vec![dst.clone(), int(size)]);
                body.push(statement(l.stamped(zeroed, &t)));
            }
            for i in indices {
                let field = &def.fields[i];
                let value = Expr::Variable(param_var(&name, &format!("f{i}")).into());
                let offset = l.offset(&def.name, &field.name);
                let ty = Ty::from_declared(&field.ty);
                if widened(i) {
                    let at = l.at_offset(dst.clone(), offset, &Type::U32);
                    body.push(IRNode::Store { dst: deref(at), value: cast(value, Type::U32) });
                    continue;
                }
                let at = l.at_offset(dst.clone(), offset, &field.ty);
                if ty.in_memory() {
                    let size = l.size(&ty);
                    body.push(IRNode::Call { name: COPY.into(), args: vec![at, wide_from(value, &ty), int(size)] });
                } else if ty.counted() && taken.contains(&i) {
                    body.push(IRNode::Store { dst: deref(at), value });
                } else if ty.counted() {
                    // (the field holds the string from now on)
                    body.push(IRNode::Store { dst: deref(at), value: call(STR_RETAIN, vec![value]) });
                } else {
                    body.push(IRNode::Store { dst: deref(at), value });
                }
            }
            body.push(IRNode::Return(Some(dst)));
            body
        });
        made
    }

    /// The function for `Strukt(args)` when the struct has a constructor (`constructor`, IR
    /// function `function`): it zeroes the struct at its first argument, runs the constructor on
    /// it with the other arguments, and returns it.
    fn constructor_function(&mut self, strukt: &str, function: &str) -> String {
        let name = format!("__sf_n{}{strukt}", strukt.len());
        let t = Ty::Struct(strukt.into());
        let area = pointer_to(self.area(&t));
        let size = self.size(&t);
        let wanted = self.types.param_types(function).unwrap_or_default();
        let mut params = vec![("dst".into(), area.clone())];
        for (i, ty) in wanted.iter().enumerate().skip(1) {
            let lowered = if ty.in_memory() { pointer_to(self.area(ty)) } else { self.lower_type(&ty.declared()) };
            params.push((format!("a{i}").into(), lowered));
        }
        let count = wanted.len();
        let (made, function) = (name.clone(), function.to_string());
        self.generate(&made, params, area, move |l| {
            let dst = Expr::Variable(param_var(&name, "dst").into());
            let mut args = vec![dst.clone()];
            args.extend((1..count).map(|i| Expr::Variable(param_var(&name, &format!("a{i}")).into())));
            let zeroed = call(ZERO, vec![dst.clone(), int(size)]);
            vec![statement(l.stamped(zeroed, &t)), IRNode::Call { name: function.into(), args }, IRNode::Return(Some(dst))]
        });
        made
    }

    /// The function calling trait `interface`'s method `method` for whichever struct the view
    /// (its first argument) sees: that struct's method, or the trait's default one.
    fn dispatcher(&mut self, interface: &str, method: &str) -> String {
        let name = structs::dispatch_function(interface, method);
        if self.made.contains(name.as_str()) {
            return name;
        }
        let t = self.defs.trait_def(interface).expect("a trait").clone();
        let sig = t.methods.iter().find(|m| m.name == method).expect("a trait's method").clone();
        let view_area = pointer_to(self.area(&Ty::View(interface.into())));
        let returns = Ty::from_declared(&sig.returns);
        let mut params = vec![("self".into(), view_area)];
        for (i, (_, ty)) in sig.params.iter().enumerate() {
            let ty = Ty::from_declared(ty);
            let lowered = if ty.in_memory() { pointer_to(self.area(&ty)) } else { self.lower_type(&ty.declared()) };
            params.push((format!("a{i}").into(), lowered));
        }
        let return_type = if returns.in_memory() {
            let area = pointer_to(self.area(&returns));
            params.push(("__sf_ret".into(), area.clone()));
            area
        } else {
            sig.returns.clone()
        };
        let structs = self.fitting(interface);
        let made = name.clone();
        self.generate(&made, params, return_type, move |l| {
            let view = Expr::Variable(param_var(&name, "self").into());
            let others: Vec<Expr> = (0..sig.params.len()).map(|i| Expr::Variable(param_var(&name, &format!("a{i}")).into())).collect();
            let ret = returns.in_memory().then(|| Expr::Variable(param_var(&name, "__sf_ret").into()));
            let mut body = Vec::new();
            for strukt in structs {
                let (function, first) = match l.defs.method(&strukt, method) {
                    Some(m) => {
                        let area = pointer_to(l.area(&Ty::Struct(strukt.as_str().into())));
                        (m.function.clone(), cast(l.view_data(view.clone()), area))
                    }
                    None => (sig.default.clone().expect("a struct fits only if the method has a default"), view.clone()),
                };
                let mut args = vec![first];
                args.extend(others.iter().cloned());
                args.extend(ret.clone());
                let made = call(&function, args);
                let then_branch = if returns == Ty::Void { vec![statement(made), IRNode::Return(None)] } else { vec![IRNode::Return(Some(made))] };
                let cond = bin(l.view_id(view.clone()), Token::EqualEqual, int(l.defs.struct_id(&strukt)));
                body.push(IRNode::If { cond, then_branch, else_branch: None });
            }
            // (a view that sees no struct: an empty one)
            match &ret {
                Some(ret) => body.push(IRNode::Return(Some(ret.clone()))),
                None if returns != Ty::Void => body.push(IRNode::Return(Some(int(0)))),
                None => {}
            }
            body
        });
        made
    }

    /// The function calling method `method` of class `class` for whichever class the value (its
    /// first argument, an address) says it is: `class` or one made from it (each class has its own
    /// version, or that of the nearest class it's made from).
    fn class_dispatcher(&mut self, class: &str, method: &str) -> String {
        let name = format!("__sf_c{}{class}_{method}", class.len());
        if self.made.contains(name.as_str()) {
            return name;
        }
        let classes: Vec<Name> = std::iter::once(Name::from(class)).chain(self.defs.subclasses(class)).collect();
        let versions: Vec<(Name, Option<structs::Method>)> = classes.iter().map(|c| (c.clone(), self.defs.method(c, method).cloned())).collect();
        // the parameters and result are those of `class`'s version (or, for a destructor only
        // classes made from it have, of the first of those)
        let sig = versions.iter().find_map(|(_, m)| m.clone()).expect("some class has the method").function;
        let wanted = self.types.param_types(&sig).unwrap_or_default();
        let returns = self.types.returns(&sig);
        let mut params = vec![("self".into(), bytes())];
        for (i, ty) in wanted.iter().enumerate().skip(1) {
            let lowered = if ty.in_memory() { pointer_to(self.area(ty)) } else { self.lower_type(&ty.declared()) };
            params.push((format!("a{i}").into(), lowered));
        }
        let return_type = if returns.in_memory() {
            let area = pointer_to(self.area(&returns));
            params.push(("__sf_ret".into(), area.clone()));
            area
        } else if mentions_record(&returns) {
            self.lower_type(&returns.declared())
        } else {
            returns.resolved().declared()
        };
        let count = wanted.len();
        let made = name.clone();
        let fallback = versions[0].1.clone();
        self.generate(&made, params, return_type, move |l| {
            let me = Expr::Variable(param_var(&name, "self").into());
            let others: Vec<Expr> = (1..count).map(|i| Expr::Variable(param_var(&name, &format!("a{i}")).into())).collect();
            let ret = returns.in_memory().then(|| Expr::Variable(param_var(&name, "__sf_ret").into()));
            let run = |l: &mut Lowering, owner: &str, function: &str| {
                let area = pointer_to(l.area(&Ty::Struct(owner.into())));
                let mut args = vec![cast(me.clone(), area)];
                args.extend(others.iter().cloned());
                args.extend(ret.clone());
                let made = call(function, args);
                if returns == Ty::Void { vec![statement(made), IRNode::Return(None)] } else { vec![IRNode::Return(Some(made))] }
            };
            let mut body = Vec::new();
            let which = deref(cast(me.clone(), pointer_to(Type::Int)));
            for (c, version) in versions.iter().skip(1) {
                let Some(m) = version else { continue };
                if fallback.as_ref().is_some_and(|f| f.function == m.function) {
                    continue; // the same as `class`'s
                }
                let owner = l.defs.method_owner(c, method).unwrap_or_else(|| c.clone().into());
                let then_branch = run(l, &owner, &m.function);
                let cond = bin(which.clone(), Token::EqualEqual, int(l.defs.struct_id(c)));
                body.push(IRNode::If { cond, then_branch, else_branch: None });
            }
            match &fallback {
                Some(m) => {
                    let owner = l.defs.method_owner(&versions[0].0, method).unwrap_or_else(|| versions[0].0.clone());
                    body.extend(run(l, &owner, &m.function));
                }
                None => match &ret {
                    Some(ret) => body.push(IRNode::Return(Some(ret.clone()))),
                    None if returns != Ty::Void => body.push(IRNode::Return(Some(int(0)))),
                    None => {}
                },
            }
            body
        });
        made
    }

    /// The function cleaning up a value of type `t` (at its argument, an address): its class's
    /// destructor, then those of the classes it's made from (as in C++), then its fields' (as in
    /// Rust and C++); for an array, each of its values.
    fn drop_function(&mut self, t: &Ty) -> String {
        if t.counted() {
            return STR_DROP.to_string(); // (a string in memory: one place fewer holds it)
        }
        let name = match t {
            Ty::Struct(s) => format!("__sf_x{}{s}", s.len()),
            _ => {
                let key = format!("drop {t:?}");
                if let Some(name) = self.array_functions.get(key.as_str()) {
                    return name.to_string();
                }
                // (`__sf_drop_`: what lets an array's values go, see `x64::lir::static_texts`)
                let name = named_for(DROP_PREFIX, &key);
                self.array_functions.insert(key.into(), name.as_str().into());
                name
            }
        };
        let (made, t) = (name.clone(), t.clone());
        self.generate(&made, vec![(("at").into(), bytes())], Type::Void, move |l| {
            let at = Expr::Variable(param_var(&name, "at").into());
            let mut body = Vec::new();
            match &t {
                // an enum's value: what its variant carries
                Ty::Struct(s) if l.defs.enum_def(s).is_some() => {
                    let def = l.defs.enum_def(s).unwrap().clone();
                    body = l.by_variant(&def, &at, |l, v| {
                        let mut each = Vec::new();
                        for f in &v.fields {
                            let ty = Ty::from_declared(&f.ty);
                            if l.types.needs_drop(&ty) {
                                let function = l.drop_function(&ty);
                                let offset = l.offset(&def.name, &structs::variant_field(&v.name, &f.name));
                                each.push(statement(call(&function, vec![bin(cast(at.clone(), bytes()), Token::Plus, int(offset))])));
                            }
                        }
                        each
                    });
                }
                Ty::Struct(s) => {
                    let line: Vec<Name> = l.defs.lineage(s).into_iter().map(str::to_string).map(Name::from).collect();
                    for class in line {
                        if let Some(m) = l.defs.methods.get(&class, DESTRUCTOR).cloned() {
                            let area = pointer_to(l.area(&Ty::Struct(class.into())));
                            body.push(statement(call(&m.function, vec![cast(at.clone(), area)])));
                        }
                    }
                    let fields = l.defs.strukt(s).map(|d| d.fields.clone()).unwrap_or_default();
                    for f in fields {
                        let ty = Ty::from_declared(&f.ty);
                        if l.types.needs_drop(&ty) {
                            let function = l.drop_function(&ty);
                            let offset = l.offset(s, &f.name);
                            let place = bin(cast(at.clone(), bytes()), Token::Plus, int(offset));
                            body.push(statement(call(&function, vec![place])));
                        }
                    }
                }
                Ty::Array(elem, len) => {
                    let function = l.drop_function(elem);
                    let k = param_var(&name, "k");
                    let lowered = l.lower_type(&elem.declared());
                    let value = cast(bin(cast(at.clone(), pointer_to(lowered)), Token::Plus, Expr::Variable(k.as_str().into())), bytes());
                    body.push(IRNode::VarDecl(vec![Local { name: k.as_str().into(), ty: Type::Int, init: Some(Literal::Int(0)), data: None }]));
                    body.push(IRNode::Loop {
                        cond: Some(bin(Expr::Variable(k.as_str().into()), Token::Less, int(*len as i64))),
                        body: vec![statement(call(&function, vec![value]))],
                        step: vec![IRNode::Assign { name: k.as_str().into(), value: bin(Expr::Variable(k.into()), Token::Plus, int(1)) }],
                    });
                }
                _ => {}
            }
            body
        });
        made
    }

    /// The function for a copy just made of a value of type `t` (at its argument, an address,
    /// which it returns): each string in it (a field's, a value's of an array) is held once more.
    fn keep_function(&mut self, t: &Ty) -> String {
        if t.counted() {
            return STR_KEEP.to_string();
        }
        let name = match t {
            Ty::Struct(s) => format!("__sf_k{}{s}", s.len()),
            _ => {
                let key = format!("keep {t:?}");
                if let Some(name) = self.array_functions.get(key.as_str()) {
                    return name.to_string();
                }
                let name = named_for("__sf_a", &key);
                self.array_functions.insert(key.into(), name.as_str().into());
                name
            }
        };
        let (made, t) = (name.clone(), t.clone());
        self.generate(&made, vec![(("at").into(), bytes())], bytes(), move |l| {
            let at = Expr::Variable(param_var(&name, "at").into());
            let mut body = Vec::new();
            match &t {
                Ty::Struct(s) if l.defs.enum_def(s).is_some() => {
                    let def = l.defs.enum_def(s).unwrap().clone();
                    body = l.by_variant(&def, &at, |l, v| {
                        let mut each = Vec::new();
                        for f in &v.fields {
                            let ty = Ty::from_declared(&f.ty);
                            if l.types.needs_drop(&ty) {
                                let function = l.keep_function(&ty);
                                let offset = l.offset(&def.name, &structs::variant_field(&v.name, &f.name));
                                each.push(statement(call(&function, vec![bin(at.clone(), Token::Plus, int(offset))])));
                            }
                        }
                        each
                    });
                }
                Ty::Struct(s) => {
                    let fields = l.defs.strukt(s).map(|d| d.fields.clone()).unwrap_or_default();
                    for f in fields {
                        let ty = Ty::from_declared(&f.ty);
                        if l.types.needs_drop(&ty) {
                            let function = l.keep_function(&ty);
                            let offset = l.offset(s, &f.name);
                            let place = bin(at.clone(), Token::Plus, int(offset));
                            body.push(statement(call(&function, vec![place])));
                        }
                    }
                }
                Ty::Array(elem, len) => {
                    let function = l.keep_function(elem);
                    let k = param_var(&name, "k");
                    let lowered = l.lower_type(&elem.declared());
                    let value = cast(bin(cast(at.clone(), pointer_to(lowered)), Token::Plus, Expr::Variable(k.as_str().into())), bytes());
                    body.push(IRNode::VarDecl(vec![Local { name: k.as_str().into(), ty: Type::Int, init: Some(Literal::Int(0)), data: None }]));
                    body.push(IRNode::Loop {
                        cond: Some(bin(Expr::Variable(k.as_str().into()), Token::Less, int(*len as i64))),
                        body: vec![statement(call(&function, vec![value]))],
                        step: vec![IRNode::Assign { name: k.as_str().into(), value: bin(Expr::Variable(k.into()), Token::Plus, int(1)) }],
                    });
                }
                _ => {}
            }
            body.push(IRNode::Return(Some(at)));
            body
        });
        made
    }

    /// The function cleaning up the value of class `class` (or of one made from it) at its
    /// argument: that of the class it says it is (`delete` through a pointer to a `Base`).
    fn drop_dispatcher(&mut self, class: &str) -> String {
        let name = format!("__sf_y{}{class}", class.len());
        let classes: Vec<Name> = self.defs.subclasses(class).into_iter().chain(std::iter::once(Name::from(class))).collect();
        let made = name.clone();
        self.generate(&made, vec![(("at").into(), bytes())], Type::Void, move |l| {
            let at = Expr::Variable(param_var(&name, "at").into());
            let which = deref(cast(at.clone(), pointer_to(Type::Int)));
            let mut body = Vec::new();
            let last = classes.len() - 1;
            for (i, c) in classes.into_iter().enumerate() {
                let ty = Ty::Struct(c.as_str().into());
                if !l.types.needs_drop(&ty) {
                    continue;
                }
                let function = l.drop_function(&ty);
                let run = statement(call(&function, vec![at.clone()]));
                if i == last {
                    body.push(run);
                } else {
                    let cond = bin(which.clone(), Token::EqualEqual, int(l.defs.struct_id(&c)));
                    body.push(IRNode::If { cond, then_branch: vec![run, IRNode::Return(None)], else_branch: None });
                }
            }
            body
        });
        made
    }

    /// The function giving the address of trait `interface`'s field `field` in whichever struct
    /// the view (its argument) sees.
    fn field_function(&mut self, interface: &str, field: &str) -> String {
        let name = structs::field_function(interface, field);
        let view_area = pointer_to(self.area(&Ty::View(interface.into())));
        let structs = self.fitting(interface);
        let made = name.clone();
        let field = field.to_string();
        self.generate(&made, vec![(("self").into(), view_area)], bytes(), move |l| {
            let view = Expr::Variable(param_var(&name, "self").into());
            let mut body = Vec::new();
            for strukt in structs {
                let offset = l.offset(&strukt, &field);
                let at = bin(cast(l.view_data(view.clone()), bytes()), Token::Plus, int(offset));
                let cond = bin(l.view_id(view.clone()), Token::EqualEqual, int(l.defs.struct_id(&strukt)));
                body.push(IRNode::If { cond, then_branch: vec![IRNode::Return(Some(at))], else_branch: None });
            }
            body.push(IRNode::Return(Some(l.view_data(view))));
            body
        });
        made
    }

    /// A new array of `len` values of type `elem`, in a temporary area: `values` from the start
    /// (the rest 0), or with `repeat`, the one value in each place.
    fn array_value(&mut self, values: &[Expr], len: usize, repeat: bool, elem: &Ty) -> Expr {
        let target = self.temp_record(&Ty::Array(kept(elem.clone()), len));
        // (one value of zeros in each place, `[(0, 0); 12]`: the array cleared)
        if repeat && let [value] = values && zeros(value) && !self.types.needs_drop(elem) {
            let size = self.size(&Ty::Array(kept(elem.clone()), len));
            self.last_temp = Some(target.clone());
            return call(ZERO, vec![target, int(size)]);
        }
        if values.len() > AT_ONCE {
            let made = self.array_in_parts(target.clone(), values, len, elem);
            self.last_temp = Some(target);
            return made;
        }
        let lowered: Vec<Expr> = values.iter().map(|v| self.value_into(v, elem)).collect();
        let function = if repeat { self.fill_function(elem, len) } else { self.array_function(elem, len, values.len()) };
        let mut args = vec![target.clone()];
        args.extend(lowered);
        self.last_temp = Some(target);
        call(&function, args)
    }

    /// An array of more values than `AT_ONCE` (see `array_value`), at `target`: so many worked out and put there, then the next ones.
    fn array_in_parts(&mut self, target: Expr, values: &[Expr], len: usize, elem: &Ty) -> Expr {
        let array = Ty::Array(kept(elem.clone()), len);
        let size = self.size(&array);
        let area = pointer_to(self.area(&array));
        // (each part is made in the call for the next one: not too many calls in one another)
        let each = AT_ONCE.max(values.len().div_ceil(128));
        // (each byte written by a value: nothing cleared first)
        let whole = values.len() == len && size == len as i64 * self.size(elem);
        let mut made = if whole { cast(target, area) } else { cast(call(ZERO, vec![target, int(size)]), area) };
        for (k, part) in values.chunks(each).enumerate() {
            let mut args = vec![made, int((k * each) as i64)];
            args.extend(part.iter().map(|v| self.value_into(v, elem)));
            let function = self.part_function(elem, len, part.len());
            made = call(&function, args);
        }
        made
    }

    /// The function that puts `count` values of type `elem` in an array of `len` (its first argument, which it gives back), from
    /// the place its second one says on.
    fn part_function(&mut self, elem: &Ty, len: usize, count: usize) -> String {
        let key = format!("part {elem:?} {len} {count}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return name.to_string();
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        // (not one of `by_value`: its first argument may be the call for the part before, and what's given it may read the
        // variable the array is for, so it's made in a place of its own)
        let area = pointer_to(self.area(&Ty::Array(kept(elem.clone()), len)));
        let mut params = vec![("dst".into(), area.clone()), ("from".into(), Type::Int)];
        for i in 0..count {
            params.push((format!("v{i}").into(), self.param_type(elem)));
        }
        let (made, elem) = (name.clone(), elem.clone());
        self.generate(&made, params, area, move |l| {
            let dst = Expr::Variable(param_var(&name, "dst").into());
            let from = Expr::Variable(param_var(&name, "from").into());
            let lowered = l.lower_type(&elem.declared());
            let mut body = Vec::with_capacity(count + 1);
            for i in 0..count {
                let first = bin(cast(dst.clone(), pointer_to(lowered.clone())), Token::Plus, from.clone());
                let put = l.put(bin(first, Token::Plus, int(i as i64)), Expr::Variable(param_var(&name, &format!("v{i}")).into()), &elem, false);
                body.push(put);
            }
            body.push(IRNode::Return(Some(dst)));
            body
        });
        made
    }

    /// `a = [0; 12]`, `a = [7; 12]`, `a = [1, 2, 3]` for an array of numbers: made where the
    /// variable is, not in a temporary that's then copied there (each value is worked out before
    /// any is put there, so one that reads the array reads what it held); an array of zeroes is
    /// cleared.
    fn array_in_place(&mut self, name: &str, value: &Expr, ty: &Ty) -> Option<Expr> {
        // (one value of zeros in each place, a struct's too, `[(0, 0); 12]`: the array cleared)
        if let Expr::ArrayLit { elems, repeat: true, .. } = value
            && let [one] = &elems[..]
            && zeros(one)
            && ty.array().is_some_and(|(elem, _)| !self.types.needs_drop(&elem))
            && !self.flags.contains_key(name)
        {
            let at = self.var_address(name);
            let size = self.size(ty);
            return Some(call(ZERO, vec![at, int(size)]));
        }
        let (elem, len, elems, repeat) = number_array(ty, value)?;
        if self.flags.contains_key(name) {
            return None;
        }
        let at = self.var_address(name);
        if repeat && matches!(int_constant(&elems[0]), Some(0)) {
            let size = self.size(ty);
            return Some(call(ZERO, vec![at, int(size)]));
        }
        if elems.len() > AT_ONCE {
            // (one that reads the array reads what it held: made elsewhere, then copied)
            return (!elems.iter().any(|v| super::lending::mentions(v, name))).then(|| self.array_in_parts(at, elems, len, elem));
        }
        let lowered: Vec<Expr> = elems.iter().map(|v| self.value_into(v, elem)).collect();
        let function = if repeat { self.fill_function(elem, len) } else { self.array_function(elem, len, elems.len()) };
        let area = pointer_to(self.area(ty));
        let mut args = vec![cast(at, area)];
        args.extend(lowered);
        Some(call(&function, args))
    }

    /// Whether array variable `name` given `value` (see `array_in_place`) has each of its bytes
    /// written: by values written out (the rest cleared), or the one value in each place
    /// with nothing between them, or zeroes.
    fn fills_whole(&mut self, name: &str, value: &Expr) -> bool {
        let ty = self.types.var(name);
        if self.in_place.as_deref() == Some(name) || self.flags.contains_key(name) {
            return false;
        }
        // (a struct written out, `(i, j)`: made there whole, each field or zeros, see
        // `literal_function`)
        if let Expr::StructLit { name: Some(strukt), heap: Heap::No, call: false, .. } = unmarked(value)
            && ty == Ty::Struct(strukt.into())
            && !self.types.needs_drop(&ty)
            && !self.defs.is_polymorphic(strukt)
        {
            return true;
        }
        // (one value of zeros in each place: the array cleared, see `array_in_place`)
        if let Expr::ArrayLit { elems, repeat: true, .. } = value
            && let [one] = &elems[..]
            && zeros(one)
            && ty.array().is_some_and(|(elem, _)| !self.types.needs_drop(&elem))
        {
            return true;
        }
        let Some((elem, len, elems, repeat)) = number_array(&ty, value) else { return false };
        !repeat || matches!(int_constant(&elems[0]), Some(0)) || self.size(&ty) == len as i64 * self.size(elem)
    }

    /// The type of a parameter holding a value of type `t` (a struct's or array's address).
    fn param_type(&mut self, t: &Ty) -> Type {
        if t.in_memory() { pointer_to(self.area(t)) } else { self.lower_type(&t.declared()) }
    }

    /// Store `value` (a parameter, of type `t`) at address `at`: a struct or array is copied
    /// (taken over as it is; with `copies`, each of several copies of one value holds its strings
    /// once more), and a string is held once more.
    fn put(&mut self, at: Expr, value: Expr, t: &Ty, copies: bool) -> IRNode {
        if t.in_memory() {
            let size = self.size(t);
            let copied = self.copy_into(cast(at, bytes()), value, size, t);
            if copies && self.types.needs_drop(t) {
                let keep = self.keep_function(t);
                return statement(call(&keep, vec![copied]));
            }
            statement(copied)
        } else if t.counted() {
            IRNode::Store { dst: deref(cast(at, pointer_to(bytes()))), value: call(STR_RETAIN, vec![value]) }
        } else {
            let lowered = self.lower_type(&t.declared());
            IRNode::Store { dst: deref(cast(at, pointer_to(lowered))), value }
        }
    }

    /// The function making an array of `len` values of type `elem` from `count` values (the
    /// rest 0), at its first argument.
    fn array_function(&mut self, elem: &Ty, len: usize, count: usize) -> String {
        let key = format!("array {elem:?} {len} {count}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return name.to_string();
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        if !elem.in_memory() && !elem.counted() {
            self.by_value.insert(name.as_str().into());
        }
        let array = Ty::Array(kept(elem.clone()), len);
        let area = pointer_to(self.area(&array));
        let size = self.size(&array);
        // (each byte written by a value: nothing cleared first)
        let whole = count == len && size == len as i64 * self.size(elem);
        let mut params = vec![("dst".into(), area.clone())];
        for i in 0..count {
            params.push((format!("v{i}").into(), self.param_type(elem)));
        }
        let (made, elem) = (name.clone(), elem.clone());
        self.generate(&made, params, area, move |l| {
            let dst = Expr::Variable(param_var(&name, "dst").into());
            let lowered = l.lower_type(&elem.declared());
            let mut body = if whole { Vec::new() } else { vec![IRNode::Call { name: ZERO.into(), args: vec![dst.clone(), int(size)] }] };
            for i in 0..count {
                let at = bin(cast(dst.clone(), pointer_to(lowered.clone())), Token::Plus, int(i as i64));
                let put = l.put(at, Expr::Variable(param_var(&name, &format!("v{i}")).into()), &elem, false);
                body.push(put);
            }
            body.push(IRNode::Return(Some(dst)));
            body
        });
        made
    }

    /// The function filling an array of `len` values of type `elem` (at its first argument)
    /// with one value (its second): Rust's `[value; len]`.
    fn fill_function(&mut self, elem: &Ty, len: usize) -> String {
        let key = format!("fill {elem:?} {len}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return name.to_string();
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        if !elem.in_memory() && !elem.counted() {
            self.by_value.insert(name.as_str().into());
        }
        let array = Ty::Array(kept(elem.clone()), len);
        let area = pointer_to(self.area(&array));
        let params = vec![("dst".into(), area.clone()), ("v".into(), self.param_type(elem))];
        let (made, elem) = (name.clone(), elem.clone());
        self.generate(&made, params, area, move |l| {
            let dst = Expr::Variable(param_var(&name, "dst").into());
            let k = param_var(&name, "k");
            let lowered = l.lower_type(&elem.declared());
            let at = bin(cast(dst.clone(), pointer_to(lowered)), Token::Plus, Expr::Variable(k.as_str().into()));
            let put = l.put(at, Expr::Variable(param_var(&name, "v").into()), &elem, true);
            let mut body = vec![
                IRNode::VarDecl(vec![Local { name: k.as_str().into(), ty: Type::Int, init: Some(Literal::Int(0)), data: None }]),
                IRNode::Loop {
                    cond: Some(bin(Expr::Variable(k.as_str().into()), Token::Less, int(len as i64))),
                    body: vec![put],
                    step: vec![IRNode::Assign { name: k.as_str().into(), value: bin(Expr::Variable(k.into()), Token::Plus, int(1)) }],
                },
            ];
            // (the value that was copied is let go of: each copy holds its strings)
            if elem.in_memory() && l.types.needs_drop(&elem) {
                let function = l.drop_function(&elem);
                body.push(statement(call(&function, vec![cast(Expr::Variable(param_var(&name, "v").into()), bytes())])));
            }
            body.push(IRNode::Return(Some(dst)));
            body
        });
        made
    }

    /// Whether the values of type `t` at addresses `a` and `b` differ (an expression): a
    /// struct's by its own equality if it has one (see `own_equal`), else field by field; a
    /// list's, a set's and a map's by their values (see `__key_eq__` in `lists.sf`).
    fn differ(&mut self, a: Expr, b: Expr, t: &Ty) -> Expr {
        // (a struct of whole numbers, with no room between them: its bytes, a word at a time,
        // `(x, y)`'s as one 64-bit number)
        if let Some(fields) = self.plain_fields(t) {
            let size: i64 = fields.iter().map(|(_, _, n)| *n).sum();
            let mut differ: Option<Expr> = None;
            let mut offset = 0;
            while offset < size {
                let chunk = if size - offset >= 4 { Type::Int } else if size - offset >= 2 { Type::I16 } else { Type::U8 };
                let width = match chunk {
                    Type::I64 => 8,
                    Type::Int => 4,
                    Type::I16 => 2,
                    _ => 1,
                };
                let word = |at: &Expr| deref(cast(bin(cast(at.clone(), bytes()), Token::Plus, int(offset)), pointer_to(chunk.clone())));
                let one = bin(word(&a), Token::BangEqual, word(&b));
                differ = Some(match differ {
                    Some(before) => bin(before, Token::OrOr, one),
                    None => one,
                });
                offset += width;
            }
            return differ.unwrap_or_else(|| int(0));
        }
        let equal = match t {
            Ty::Struct(s) if self.own_equal(s).is_some() => {
                let f = self.own_function(s, true);
                call(&f, vec![a, b])
            }
            Ty::Struct(s) => {
                let f = self.equal_function(s);
                call(&f, vec![a, b])
            }
            Ty::Array(elem, len) => {
                let f = self.array_equal_function(elem, *len);
                call(&f, vec![a, b])
            }
            Ty::View(_) => call(VIEW_EQUAL, vec![a, b]),
            Ty::Str => {
                let text = |at: Expr| deref(cast(at, pointer_to(bytes())));
                call("__sf_str_eq", vec![text(a), text(b)])
            }
            t if self.key_method(t, "__key_eq__").is_some() => {
                let f = self.key_method(t, "__key_eq__").expect("matched above");
                let held = |at: Expr| deref(cast(at, pointer_to(bytes())));
                call(&f, vec![held(a), held(b)])
            }
            // (64 bits or 128: every one of them)
            t if t.is_wide() => {
                let ints = |at: Expr| cast(at, pointer_to(Type::Int));
                return bin(self.wide("cmp", t, vec![ints(a), ints(b), int(0)]), Token::BangEqual, int(0));
            }
            _ => {
                let lowered = self.lower_type(&t.declared());
                let (a, b) = (deref(cast(a, pointer_to(lowered.clone()))), deref(cast(b, pointer_to(lowered))));
                return bin(a, Token::BangEqual, b);
            }
        };
        bin(equal, Token::EqualEqual, int(0))
    }

    /// A hash of the value of type `t` at address `at` (a `u32`, see `__sf_hash_word` in
    /// `strings.sf`): equal for values `differ` finds equal (0 and -0.0 too). A struct's by its
    /// own hash if it has one (see `own_hash`), else of its fields (0 if it has an equality of
    /// its own but no hash: a map of them still works, by comparing each key); an array's of its
    /// values; a list's, a set's and a map's of theirs (see `__key_hash__` in `lists.sf`); an
    /// address's (a pointer's, a function's) of its bits.
    fn hash_at(&mut self, at: Expr, t: &Ty) -> Expr {
        let words = cast(at.clone(), pointer_to(Type::U32));
        let word = |k: i64| deref(bin(words.clone(), Token::Plus, int(k)));
        match t {
            Ty::Str => call("__sf_str_hash", vec![deref(cast(at, pointer_to(bytes())))]),
            Ty::Float => {
                let value = deref(cast(at, pointer_to(Type::Float)));
                let bits = call("__sf_hash_pair", vec![word(0), word(1)]);
                Expr::Ternary { cond: Part::new(bin(value, Token::EqualEqual, Expr::Literal(Literal::Float(0.0)))), then: Part::new(cast(int(0), Type::U32)), otherwise: Part::new(bits) }
            }
            Ty::F32 => {
                let value = deref(cast(at, pointer_to(Type::F32)));
                let bits = call("__sf_hash_word", vec![word(0)]);
                Expr::Ternary { cond: Part::new(bin(value, Token::EqualEqual, Expr::Literal(Literal::Float(0.0)))), then: Part::new(cast(int(0), Type::U32)), otherwise: Part::new(bits) }
            }
            t if t.is_wide() && t.parts() == 2 => call("__sf_hash_wide", vec![at]),
            t if t.is_wide() => {
                let mut hash = call("__sf_hash_pair", vec![word(0), word(1)]);
                for k in (2..t.parts()).step_by(2) {
                    hash = call("__sf_hash_pair", vec![bin(hash, Token::Caret, word(k)), word(k + 1)]);
                }
                hash
            }
            Ty::Int | Ty::Char | Ty::Bool | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::U32 | Ty::Enum(_) => {
                let lowered = self.lower_type(&t.declared());
                call("__sf_hash_word", vec![cast(deref(cast(at, pointer_to(lowered))), Type::U32)])
            }
            Ty::Struct(s) if self.own_hash(s).is_some() => {
                let f = self.own_function(s, false);
                call("__sf_hash_word", vec![cast(call(&f, vec![at]), Type::U32)])
            }
            Ty::Struct(s) if self.own_equal(s).is_some() => cast(int(0), Type::U32),
            // (a struct of whole numbers, with no room between them: two at a time as one 64-bit
            // number, `__sf_hash_fib(x, y)` for `(x, y)` (see `strings.sf`), each one after folded
            // in with what's hashed so far; a number alone, as a number is)
            Ty::Struct(_) if self.plain_fields(t).is_some() => {
                let fields = self.plain_fields(t).expect("checked");
                let one = fields.len() == 1;
                let mut hash: Option<Expr> = None;
                for (offset, ty, _) in fields {
                    let value = cast(deref(cast(bin(cast(at.clone(), bytes()), Token::Plus, int(offset)), pointer_to(ty))), Type::Int);
                    hash = Some(match hash {
                        Some(h) => cast(call("__sf_hash_fib", vec![h, value]), Type::Int),
                        None => value,
                    });
                }
                match hash {
                    Some(h) if one => call("__sf_hash_word", vec![cast(h, Type::U32)]),
                    Some(h) => cast(h, Type::U32),
                    None => cast(int(0), Type::U32),
                }
            }
            Ty::Struct(_) | Ty::Array(..) => {
                let f = self.hash_function(t);
                call(&f, vec![cast(at, bytes())])
            }
            Ty::Ptr(_) | Ty::Fn(..) if self.pointer == 8 => call("__sf_hash_pair", vec![word(0), word(1)]),
            Ty::Ptr(_) | Ty::Fn(..) => call("__sf_hash_word", vec![word(0)]),
            t if self.key_method(t, "__key_hash__").is_some() => {
                let f = self.key_method(t, "__key_hash__").expect("matched above");
                call(&f, vec![deref(cast(at, pointer_to(bytes())))])
            }
            _ => cast(int(0), Type::U32),
        }
    }

    /// The fields of struct type `t`, if it holds whole numbers only (of 32 bits or fewer: ints,
    /// characters, bools, enums' numbers), with no room between them or after them (whose bytes
    /// are what equal values have alike): each one's place, its lowered type and its size. A
    /// tuple of ints is one, `(int, int)`.
    fn plain_fields(&mut self, t: &Ty) -> Option<Vec<(i64, Type, i64)>> {
        let Ty::Struct(s) = t else { return None };
        if self.defs.enum_def(s).is_some() || self.own_equal(s).is_some() || self.own_hash(s).is_some() || self.newtype(t).is_some() {
            return None;
        }
        let def = self.defs.strukt(s)?.clone();
        let mut fields = Vec::new();
        let mut total = 0;
        for f in &def.fields {
            let ty = Ty::from_declared(&f.ty);
            if !matches!(ty, Ty::Int | Ty::Char | Ty::Bool | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::U32 | Ty::Enum(_)) {
                return None;
            }
            let lowered = self.lower_type(&ty.declared());
            let (size, _) = self.size_align(&ty.declared());
            fields.push((self.offset(s, &f.name), lowered, size));
            total += size;
        }
        (!fields.is_empty() && total == self.size(t)).then_some(fields)
    }

    /// The function of a list's, a set's or a map's (type `t`) named `method`, which compares or
    /// hashes it as a key (see `__key_eq__` in `lists.sf`), if it's one of those.
    fn key_method(&self, t: &Ty, method: &str) -> Option<Name> {
        let shared = shared_name(t).filter(|s| s.starts_with("List<") || s.starts_with("Set<") || s.starts_with("Map<"))?;
        self.defs.method(&shared, method).map(|m| m.function.clone())
    }

    /// Struct `s`'s own equality, which a map's keys of it are compared by: Python's `__eq__`,
    /// Java's `equals`, C#'s `Equals`, or Rust's `eq` in an `impl PartialEq`.
    fn own_equal(&self, s: &str) -> Option<Name> {
        let has = |m: &str| self.defs.method(s, m).is_some_and(|m| m.receiver);
        if let Some(m) = ["__eq__", "equals", "Equals"].into_iter().find(|m| has(m)) {
            return Some(m.into());
        }
        let implements = self.defs.lineage(s).into_iter().any(|class| self.defs.impls.iter().any(|(c, t, _)| c == class && t == "PartialEq"));
        ((has("eq") && implements).then(|| "eq".to_string())).map(Name::from)
    }

    /// Struct `s`'s own hash, which a map's keys of it are hashed by: Python's `__hash__`,
    /// Java's `hashCode`, C#'s `GetHashCode`.
    fn own_hash(&self, s: &str) -> Option<Name> {
        (["__hash__", "hashCode", "GetHashCode"].into_iter().find(|m| self.defs.method(s, m).is_some_and(|m| m.receiver)).map(str::to_string)).map(Name::from)
    }

    /// The function calling struct `s`'s own equality (`equal`: 1 if the values at its two
    /// arguments, addresses, are equal) or its own hash (of the value at its argument), see
    /// `own_equal` and `own_hash`. The value it's called on is lent to the method, as `self`
    /// always is; the other, if the method keeps or changes it, is a copy that holds its parts
    /// once more (see `keep_function`), which the method cleans up.
    fn own_function(&mut self, s: &str, equal: bool) -> String {
        let method = if equal { self.own_equal(s) } else { self.own_hash(s) }.expect("a struct with its own equality or hash");
        let key = format!("own {s} {method}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return name.to_string();
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        let function = self.defs.method(s, &method).expect("found above").function.clone();
        let params: Vec<(Name, Type)> = if equal { vec![(("a").into(), bytes()), (("b").into(), bytes())] } else { vec![(("a").into(), bytes())] };
        let t = Ty::Struct(s.into());
        let made = name.clone();
        self.generate(&made, params, Type::Int, move |l| {
            let area = pointer_to(l.area(&t));
            let mut body = Vec::new();
            let mut args = vec![cast(Expr::Variable(param_var(&name, "a").into()), area.clone())];
            if equal {
                let b = Expr::Variable(param_var(&name, "b").into());
                let other = l.types.param_types(&function).and_then(|p| p.get(1).cloned()).unwrap_or_else(|| t.clone());
                let lent = l.lends.get(&function).and_then(|lent| lent.get(1).copied()).unwrap_or(false);
                args.push(if other.in_memory() && !lent {
                    // (a copy of its own, its parts held once more)
                    let copy = param_var(&name, "copy");
                    let size = l.size(&other);
                    let keep = l.keep_function(&other);
                    body.push(IRNode::VarDecl(vec![Local { name: copy.as_str().into(), ty: l.area(&other), init: None, data: None }]));
                    let at = address_of(Expr::Variable(copy.into()));
                    body.push(statement(call(COPY, vec![at.clone(), b, int(size)])));
                    body.push(statement(call(&keep, vec![at.clone()])));
                    cast(at, area)
                } else if other.in_memory() || other.is_ptr() {
                    cast(b, area)
                } else {
                    let lowered = l.lower_type(&other.declared());
                    deref(cast(b, pointer_to(lowered)))
                });
            }
            let result = call(&function, args);
            let returns = l.types.returns(&function);
            let result = if equal || matches!(returns, Ty::Bool | Ty::U8 | Ty::I8) { bin(result, Token::BangEqual, int(0)) } else { result };
            body.push(IRNode::Return(Some(result)));
            body
        });
        made
    }

    /// The function saying whether tuple `a` of struct `tuple` is before `b` (or `op` says else), both at addresses,
    /// if their values are whole numbers that fit in 64 bits together: each tuple is one number, and two such numbers
    /// are in the order of their tuples. One comparison says which comes first, where a value at a time takes up to
    /// three, each a jump that's hard to foresee (`(cost, place)` in a heap).
    ///
    /// The last values are the number's low half, those before them its high half, with the sign of the first. All but
    /// that one are counted from the least they can be, so that none takes anything from the ones above.
    fn tuples_as_numbers(&mut self, tuple: &str, op: &Token) -> Option<Name> {
        let def = self.defs.strukt(tuple)?;
        let whole = |t: &Type| match t {
            // (a character is its number, an int)
            Type::Int | Type::Char => Some((32, true)),
            Type::I16 => Some((16, true)),
            Type::I8 => Some((8, true)),
            Type::U16 => Some((16, false)),
            Type::U8 | Type::Bool => Some((8, false)),
            _ => None,
        };
        let fields: Vec<(Name, Type, u32, bool)> = def.fields.iter().map(|f| whole(&f.ty).map(|(bits, signed)| (f.name.clone(), f.ty.clone(), bits, signed))).collect::<Option<_>>()?;
        let bits = |fields: &[(Name, Type, u32, bool)]| fields.iter().map(|f| f.2).sum::<u32>();
        if self.pointer != 8 || self.small || fields.len() < 2 {
            return None;
        }
        // (all in 32 bits, or as many of the last as are)
        let split = if bits(&fields) <= 32 { fields.len() } else { (1..fields.len()).find(|k| bits(&fields[*k..]) <= 32)? };
        if bits(&fields[..split]) > 32 {
            return None;
        }
        let key = format!("{op:?} {tuple}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return Some(name.clone());
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        let (made, tuple, op) = (name.clone(), tuple.to_string(), op.clone());
        self.generate(&made, vec![(("a").into(), bytes()), (("b").into(), bytes())], Type::Int, move |l| {
            // (some of a tuple's values as one int: a signed one's order if they're the first, else an unsigned one's)
            let mut half = |of: &str, first: bool| {
                let part = if first { &fields[..split] } else { &fields[split..] };
                let mut number: Option<Expr> = None;
                for (field, ty, size, signed) in part {
                    let offset = l.offset(&tuple, field);
                    let lowered = l.lower_type(ty);
                    let value = deref(cast(l.at_offset(Expr::Variable(param_var(&name, of).into()), offset, ty), pointer_to(lowered)));
                    let least = if *signed { -(1i64 << (size - 1)) } else { 0 };
                    let counted = |value: Expr| match (least, size) {
                        (0, _) => value,
                        (least, 32) => bin(value, Token::Caret, int(least)),
                        _ => bin(value, Token::Minus, int(least)),
                    };
                    number = Some(match number {
                        // (an unsigned one that takes the sign's bit: moved to where a signed one's are)
                        None if first && !signed && bits(part) == 32 => bin(value, Token::Minus, int(1i64 << (size - 1))),
                        None if first => value,
                        None => counted(value),
                        Some(above) => bin(bin(above, Token::Shl, int(i64::from(*size))), Token::Plus, counted(value)),
                    });
                }
                number.expect("some of its values")
            };
            let (a, b) = (half("a", true), half("b", true));
            if split == fields.len() {
                return vec![IRNode::Return(Some(bin(a, op, b)))];
            }
            let (low_a, low_b) = (half("a", false), half("b", false));
            let area = l.area(&Ty::I64);
            let places = ["x", "y"].map(|n| Name::from(param_var(&name, n)));
            let at = |n: usize| Some(address_of(Expr::Variable(places[n])));
            let (a, b) = (l.wide_set(low_a, a, at(0)), l.wide_set(low_b, b, at(1)));
            let holds = bin(l.wide("cmp", &Ty::I64, vec![a, b, int(1)]), op, int(0));
            vec![IRNode::VarDecl(places.map(|name| Local { name: name.into(), ty: area.clone(), init: None, data: None }).to_vec()), IRNode::Return(Some(holds))]
        });
        Some(made.into())
    }

    /// The function ordering two tuples of struct `tuple` (at its arguments, addresses), as
    /// Python orders them: by their first values, then (where those are equal) their second, ...:
    /// -1 if the first tuple comes first, 1 if the second does, 0 if they're equal. Numbers,
    /// characters and bools by their values, strings by their characters (`__sf_str_cmp`),
    /// tuples in turn by theirs (see `typecheck`'s `orderable`).
    fn tuple_order(&mut self, tuple: &str) -> String {
        let key = format!("order {tuple}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return name.to_string();
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        let def = self.defs.strukt(tuple).expect("a tuple's struct").clone();
        let (made, tuple) = (name.clone(), tuple.to_string());
        self.generate(&made, vec![(("a").into(), bytes()), (("b").into(), bytes())], Type::Int, move |l| {
            let (a, b) = (Expr::Variable(param_var(&name, "a").into()), Expr::Variable(param_var(&name, "b").into()));
            let mut body = Vec::new();
            let ret = |n: i64| vec![IRNode::Return(Some(int(n)))];
            for f in &def.fields {
                let offset = l.offset(&tuple, &f.name);
                let ty = Ty::from_declared(&f.ty);
                let (fa, fb) = (l.at_offset(a.clone(), offset, &f.ty), l.at_offset(b.clone(), offset, &f.ty));
                let order = match &ty {
                    Ty::Str => Some(call("__sf_str_cmp", vec![deref(cast(fa.clone(), pointer_to(bytes()))), deref(cast(fb.clone(), pointer_to(bytes())))])),
                    Ty::Struct(inner) if super::tuples::size(inner).is_some() => {
                        let f = l.tuple_order(inner);
                        Some(call(&f, vec![fa.clone(), fb.clone()]))
                    }
                    _ => None,
                };
                match order {
                    Some(order) => {
                        let c = param_var(&name, &format!("c{offset}"));
                        body.push(IRNode::VarDecl(vec![Local { name: c.as_str().into(), ty: Type::Int, init: None, data: None }]));
                        body.push(IRNode::Assign { name: c.as_str().into(), value: order });
                        body.push(IRNode::If { cond: bin(Expr::Variable(c.as_str().into()), Token::BangEqual, int(0)), then_branch: vec![IRNode::Return(Some(Expr::Variable(c.into())))], else_branch: None });
                    }
                    None => {
                        let lowered = l.lower_type(&ty.declared());
                        let (x, y) = (deref(cast(fa, pointer_to(lowered.clone()))), deref(cast(fb, pointer_to(lowered))));
                        body.push(IRNode::If { cond: bin(x.clone(), Token::Less, y.clone()), then_branch: ret(-1), else_branch: None });
                        body.push(IRNode::If { cond: bin(y, Token::Less, x), then_branch: ret(1), else_branch: None });
                    }
                }
            }
            body.push(IRNode::Return(Some(int(0))));
            body
        });
        made
    }

    /// The function hashing a struct's or an array's value (of type `t`) at its argument (an
    /// address): each field's or value's hash (a number's, its value) folded into what's hashed
    /// so far, as `__sf_hash_word(h ^ value)`; an enum's, its variant's number first, then its
    /// fields'.
    fn hash_function(&mut self, t: &Ty) -> String {
        let key = format!("hash {t:?}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return name.to_string();
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        let (made, t) = (name.clone(), t.clone());
        self.generate(&made, vec![(("at").into(), bytes())], Type::U32, move |l| {
            let at = Expr::Variable(param_var(&name, "at").into());
            let h = param_var(&name, "h");
            let fold = |l: &mut Self, place: Expr, ty: &Ty| -> IRNode {
                // (a number of 32 bits or fewer: its value, which equal ones have alike)
                let value = match ty {
                    Ty::Int | Ty::Char | Ty::Bool | Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::U32 | Ty::Enum(_) => {
                        let lowered = l.lower_type(&ty.declared());
                        cast(deref(cast(place, pointer_to(lowered))), Type::U32)
                    }
                    _ => l.hash_at(place, ty),
                };
                IRNode::Assign { name: h.as_str().into(), value: call("__sf_hash_word", vec![bin(Expr::Variable(h.as_str().into()), Token::Caret, value)]) }
            };
            let mut body = vec![IRNode::VarDecl(vec![Local { name: h.as_str().into(), ty: Type::U32, init: Some(Literal::Int(0)), data: None }])];
            match &t {
                Ty::Struct(s) if l.defs.enum_def(s).is_some() => {
                    let def = l.defs.enum_def(s).expect("checked").clone();
                    let tag = l.enum_tag(at.clone());
                    body.push(IRNode::Assign { name: h.as_str().into(), value: call("__sf_hash_word", vec![cast(tag, Type::U32)]) });
                    let each = l.by_variant(&def, &at, |l, v| {
                        let mut each = Vec::new();
                        for f in &v.fields {
                            let offset = l.offset(&def.name, &structs::variant_field(&v.name, &f.name));
                            let place = bin(cast(at.clone(), bytes()), Token::Plus, int(offset));
                            each.push(fold(l, place, &Ty::from_declared(&f.ty)));
                        }
                        each
                    });
                    body.extend(each);
                }
                Ty::Struct(s) => {
                    let fields = l.defs.strukt(s).map(|d| d.fields.clone()).unwrap_or_default();
                    for f in fields {
                        let offset = l.offset(s, &f.name);
                        let place = bin(cast(at.clone(), bytes()), Token::Plus, int(offset));
                        body.push(fold(l, place, &Ty::from_declared(&f.ty)));
                    }
                }
                Ty::Array(elem, len) => {
                    let k = param_var(&name, "k");
                    let lowered = l.lower_type(&elem.declared());
                    let value = cast(bin(cast(at.clone(), pointer_to(lowered)), Token::Plus, Expr::Variable(k.as_str().into())), bytes());
                    let step = fold(l, value, elem);
                    body.push(IRNode::VarDecl(vec![Local { name: k.as_str().into(), ty: Type::Int, init: Some(Literal::Int(0)), data: None }]));
                    body.push(IRNode::Loop {
                        cond: Some(bin(Expr::Variable(k.as_str().into()), Token::Less, int(*len as i64))),
                        body: vec![step],
                        step: vec![IRNode::Assign { name: k.as_str().into(), value: bin(Expr::Variable(k.into()), Token::Plus, int(1)) }],
                    });
                }
                _ => {}
            }
            body.push(IRNode::Return(Some(Expr::Variable(h.into()))));
            body
        });
        made
    }

    /// The function comparing two arrays of `len` values of type `elem` (at its arguments) value
    /// by value: 1 if all are equal.
    fn array_equal_function(&mut self, elem: &Ty, len: usize) -> String {
        let key = format!("equal {elem:?} {len}");
        if let Some(name) = self.array_functions.get(key.as_str()) {
            return name.to_string();
        }
        let name = named_for("__sf_a", &key);
        self.array_functions.insert(key.into(), name.as_str().into());
        let area = pointer_to(self.area(&Ty::Array(kept(elem.clone()), len)));
        let (made, elem) = (name.clone(), elem.clone());
        self.generate(&made, vec![(("a").into(), area.clone()), (("b").into(), area)], Type::Int, move |l| {
            let k = param_var(&name, "k");
            let lowered = l.lower_type(&elem.declared());
            let at = |side: &str| bin(cast(Expr::Variable(param_var(&name, side).into()), pointer_to(lowered.clone())), Token::Plus, Expr::Variable(k.as_str().into()));
            let differ = l.differ(at("a"), at("b"), &elem);
            vec![
                IRNode::VarDecl(vec![Local { name: k.as_str().into(), ty: Type::Int, init: Some(Literal::Int(0)), data: None }]),
                IRNode::Loop {
                    cond: Some(bin(Expr::Variable(k.as_str().into()), Token::Less, int(len as i64))),
                    body: vec![IRNode::If { cond: differ, then_branch: vec![IRNode::Return(Some(int(0)))], else_branch: None }],
                    step: vec![IRNode::Assign { name: k.as_str().into(), value: bin(Expr::Variable(k.into()), Token::Plus, int(1)) }],
                },
                IRNode::Return(Some(int(1))),
            ]
        });
        made
    }

    /// The function comparing two `strukt`s (at its arguments) field by field: 1 if all are equal.
    fn equal_function(&mut self, strukt: &str) -> String {
        let name = structs::equal_function(strukt);
        let area = pointer_to(self.area(&Ty::Struct(strukt.into())));
        // two values of an enum: the same variant, carrying the same
        if let Some(def) = self.defs.enum_def(strukt).cloned() {
            let made = name.clone();
            self.generate(&made, vec![(("a").into(), area.clone()), (("b").into(), area)], Type::Int, move |l| {
                let (a, b) = (Expr::Variable(param_var(&name, "a").into()), Expr::Variable(param_var(&name, "b").into()));
                let mut body = vec![IRNode::If { cond: bin(l.enum_tag(a.clone()), Token::BangEqual, l.enum_tag(b.clone())), then_branch: vec![IRNode::Return(Some(int(0)))], else_branch: None }];
                body.extend(l.by_variant(&def, &a, |l, v| {
                    let mut each = Vec::new();
                    for f in &v.fields {
                        let offset = l.offset(&def.name, &structs::variant_field(&v.name, &f.name));
                        let (fa, fb) = (l.at_offset(a.clone(), offset, &f.ty), l.at_offset(b.clone(), offset, &f.ty));
                        let differ = l.differ(fa, fb, &Ty::from_declared(&f.ty));
                        each.push(IRNode::If { cond: differ, then_branch: vec![IRNode::Return(Some(int(0)))], else_branch: None });
                    }
                    each
                }));
                body.push(IRNode::Return(Some(int(1))));
                body
            });
            return made;
        }
        let def = self.defs.strukt(strukt).unwrap().clone();
        let made = name.clone();
        self.generate(&made, vec![(("a").into(), area.clone()), (("b").into(), area)], Type::Int, move |l| {
            let (a, b) = (Expr::Variable(param_var(&name, "a").into()), Expr::Variable(param_var(&name, "b").into()));
            let mut body = Vec::new();
            for f in &def.fields {
                let offset = l.offset(&def.name, &f.name);
                let (fa, fb) = (l.at_offset(a.clone(), offset, &f.ty), l.at_offset(b.clone(), offset, &f.ty));
                let differ = l.differ(fa, fb, &Ty::from_declared(&f.ty));
                body.push(IRNode::If { cond: differ, then_branch: vec![IRNode::Return(Some(int(0)))], else_branch: None });
            }
            body.push(IRNode::Return(Some(int(1))));
            body
        });
        made
    }

    // ---------------------------------------------------------------- print

    /// `print(...)` with structs among its values (or `{:?}` placeholders): each value is kept in
    /// a variable first (once, left to right as `print` evaluates them), then the format is written out with each struct's
    /// fields, as Rust's `{:?}` shows them (`Point { x: 1, y: 2 }`, strings in quotes). A view's
    /// struct is known only while running: the `print` is made for each struct it may be.
    fn print(&mut self, args: &[PrintArg], newline: bool, out: &mut Vec<IRNode>) {
        // `print(f"{n} found")` is `print("{} found", n)`: the text shown as it goes, not put
        // together first (for the values shown alike either way: whole numbers, strings, bools,
        // each in a plain `{}`, with no `%` in the text, which `print` could take for C's)
        if let [PrintArg::Expr(e)] = args
            && let Expr::Call { name, args: pieces } = unmarked(e)
            && name == strings::FORMAT
            && let Some(Expr::Literal(Literal::String(template))) = pieces.first()
            && format::parse_braces(template).iter().all(|p| match p {
                Piece::Text(text) => !text.contains('%'),
                Piece::Hole(h) => !h.percent && h.flags.is_empty() && h.width.is_none() && h.precision.is_none() && h.conversion.is_none(),
            })
            && pieces[1..].iter().all(|v| {
                let ty = self.types.of(v);
                (ty.is_integer() || matches!(ty, Ty::Str | Ty::Bool)) && self.newtype(&ty).is_none()
            })
        {
            let mut direct = vec![PrintArg::Literal(Literal::String(template.clone()))];
            direct.extend(pieces[1..].iter().map(|v| PrintArg::Expr(v.clone())));
            return self.print(&direct, newline, out);
        }
        let as_expr = |a: &PrintArg| match a {
            PrintArg::Literal(l) => Expr::Literal(l.clone()),
            PrintArg::Variable(v) => Expr::Variable(v.clone()),
            PrintArg::Expr(e) => e.clone(),
        };
        let (template, values): (Option<Name>, Vec<Expr>) = match args.first() {
            Some(PrintArg::Literal(Literal::String(t))) => (Some(t.clone()), args[1..].iter().map(as_expr).collect()),
            _ => (None, args.iter().map(as_expr).collect()),
        };
        let types: Vec<Ty> = values.iter().map(|v| self.types.of(v)).collect();
        let pieces = template.as_deref().map(format::parse).unwrap_or_default();
        let debug = pieces.iter().any(|p| matches!(p, Piece::Hole(h) if h.conversion == Some('?')));
        // (a struct, an array, a list or a map is shown piece by piece)
        let whole = |ty: &Ty| ty.is_record() || self.types.list_element(ty).is_some() || self.types.map_types(ty).is_some() || self.types.set_element(ty).is_some() || self.types.queue_element(ty).is_some();
        if !types.iter().any(whole) && !debug {
            // (a bool is shown as `true` or `false`, but by C's `%d` as 1 or 0)
            let mut holes = pieces.iter().filter_map(|p| match p {
                Piece::Hole(hole) => Some(hole),
                Piece::Text(_) => None,
            });
            let first = usize::from(template.is_some());
            // (a long number is given as its text: `%lld` becomes `%s`)
            let mut each = types.iter();
            let mut long = false;
            let mut spelled = String::new();
            for piece in &pieces {
                match piece {
                    Piece::Text(text) => spelled.push_str(&text.replace('%', "%%")),
                    Piece::Hole(hole) => {
                        let wide = each.next().is_some_and(Ty::is_wide) && hole.percent;
                        long |= wide;
                        spelled.push_str(&if wide { "%s".to_string() } else { hole.spelled() });
                    }
                }
            }
            let mut lowered: Vec<PrintArg> = args
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    if i < first {
                        return a.clone();
                    }
                    let hole = holes.next();
                    let percent = hole.is_some_and(|hole| hole.percent);
                    let ty = &types[i - first];
                    if *ty == Ty::Bool && !percent {
                        let value = self.expr(&values[i - first]);
                        return PrintArg::Expr(bool_text(value));
                    }
                    // a `u32` or a 64-bit number: its text (C's `%u` and `%x` show a `u32` themselves)
                    if ty.is_wide() || (*ty == Ty::U32 && !percent) {
                        let value = self.expr(&values[i - first]);
                        return PrintArg::Expr(self.number_text(value, ty, hole));
                    }
                    // an enum's value is shown by its name (C's `%d` shows its number)
                    if let (Ty::Enum(name), false) = (ty, percent) {
                        let value = self.expr(&values[i - first]);
                        return PrintArg::Expr(self.enum_name(name, value));
                    }
                    // a string is shown as C's text: its bytes
                    if *ty == Ty::Str {
                        return match written_text(&values[i - first]) {
                            Some(_) => a.clone(),
                            None => PrintArg::Expr(self.before(&values[i - first + 1..], |l| l.c_text(&values[i - first]))),
                        };
                    }
                    match a {
                        PrintArg::Expr(e) => PrintArg::Expr(self.expr(e)),
                        other => other.clone(),
                    }
                })
                .collect();
            if long {
                lowered[0] = PrintArg::Literal(Literal::String(spelled.into()));
            }
            out.push(IRNode::Print { args: lowered, newline });
            return;
        }
        // (left to right, as `print` evaluates its values)
        let mut kept = Vec::new();
        for (value, ty) in values.iter().zip(&types) {
            let var_ty = if ty.in_memory() { pointer_to(self.area(ty)) } else { self.lower_type(&ty.declared()) };
            let var = self.temp(var_ty);
            out.push(IRNode::Assign { name: var.as_str().into(), value: self.expr(value) });
            kept.push(Expr::Variable(var.into()));
        }
        let mut segs = Vec::new();
        let mut next = 0;
        for piece in &pieces {
            match piece {
                Piece::Text(text) => segs.push(Seg::Text(text.clone())),
                Piece::Hole(hole) => {
                    if let (Some(value), Some(ty)) = (kept.get(next), types.get(next)) {
                        self.show(value.clone(), ty, Some(hole), &mut segs);
                    }
                    next += 1;
                }
            }
        }
        for i in next..kept.len() {
            self.show(kept[i].clone(), &types[i], None, &mut segs);
        }
        let nodes = self.expand(segs, newline);
        out.extend(nodes);
    }

    /// The pieces showing `value` (of type `ty`) in placeholder `hole` (`{}` if none).
    fn show(&mut self, value: Expr, ty: &Ty, hole: Option<&Hole>, segs: &mut Vec<Seg>) {
        if let Some(base) = self.newtype(ty) {
            let inner = self.value_at(value, &base);
            return self.show(inner, &Ty::from_declared(&base), hole, segs);
        }
        let value = if *ty == Ty::Bool && !hole.is_some_and(|h| h.percent) { bool_text(value) } else { value };
        let value = if *ty == Ty::Str { self.c_bytes(value) } else { value };
        if let (Ty::Enum(name), false) = (ty, hole.is_some_and(|h| h.percent)) {
            let shown = self.enum_name(name, value);
            segs.push(Seg::Hole(("{}").into(), shown));
            return;
        }
        if ty.is_wide() || (*ty == Ty::U32 && !hole.is_some_and(|h| h.percent)) {
            let plain = hole.filter(|h| h.conversion != Some('?'));
            let decimals = plain.is_some_and(|h| h.precision.is_some() || h.conversion == Some('f'));
            let shown = self.number_text(value, ty, plain);
            segs.push(Seg::Hole(if decimals { hole_text(plain.unwrap()).into() } else { ("{}").into() }, shown));
            return;
        }
        if let Some(elem) = self.types.list_element(ty) {
            segs.push(Seg::List { list: value, elem });
            return;
        }
        if let (Some((key, of)), Ty::Cell(inner)) = (self.types.map_types(ty), ty)
            && let Ty::Struct(owner) = &**inner
        {
            segs.push(Seg::Map { map: value, owner: owner.to_string(), key, value: of });
            return;
        }
        if let (Some(elem), Ty::Cell(inner)) = (self.types.set_element(ty), ty)
            && let Ty::Struct(owner) = &**inner
        {
            segs.push(Seg::Set { set: value, owner: owner.to_string(), elem, frozen: false });
            return;
        }
        if let (Some(elem), Ty::Cell(inner)) = (self.types.queue_element(ty), ty)
            && let Ty::Struct(owner) = &**inner
        {
            segs.push(Seg::Queue { queue: value, owner: owner.to_string(), elem });
            return;
        }
        match ty {
            Ty::Struct(s) => self.show_struct(s, value, segs),
            Ty::View(t) => segs.push(Seg::View(value, t.as_str().into())),
            Ty::Array(elem, len) => {
                let hole = hole.filter(|h| h.width.is_some() || h.precision.is_some()).cloned();
                segs.push(Seg::Array { at: value, elem: (**elem).clone(), len: *len, hole });
            }
            _ => match hole {
                Some(h) if h.conversion == Some('?') => self.show_debug(value, ty, segs),
                Some(h) => segs.push(Seg::Hole(hole_text(h).into(), value)),
                None => segs.push(Seg::Hole(("{}").into(), value)),
            },
        }
    }

    /// `value` as Rust's `{:?}` shows it: strings (and C's `char*`) and characters in quotes; other
    /// pointers as `print` shows them.
    fn show_debug(&mut self, value: Expr, ty: &Ty, segs: &mut Vec<Seg>) {
        let quote = match ty {
            t if t.is_text() => "\"",
            Ty::Char => "'",
            _ => "",
        };
        segs.push(Seg::Text(quote.to_string()));
        segs.push(Seg::Hole(("{}").into(), value));
        segs.push(Seg::Text(quote.to_string()));
    }

    /// The struct `strukt` at `at`, as `Point { x: 1, y: 2 }`.
    fn show_struct(&mut self, strukt: &str, at: Expr, segs: &mut Vec<Seg>) {
        if self.defs.enum_def(strukt).is_some() {
            segs.push(Seg::Enum(at, strukt.into()));
            return;
        }
        if let Some(elem) = self.types.queue_element(&Ty::Struct(strukt.into())) {
            segs.push(Seg::Queue { queue: at, owner: strukt.to_string(), elem });
            return;
        }
        let def = self.defs.strukt(strukt).unwrap().clone();
        if let Some(base) = &def.newtype {
            // a new type: its value
            let inner = self.value_at(at, base);
            return self.show_debug(inner, &Ty::from_declared(base), segs);
        }
        if def.fields.is_empty() {
            segs.push(Seg::Text(strukt.to_string()));
            return;
        }
        // a tuple: as Python shows one, `(1, "a")`, and `(1,)` of one value
        if super::tuples::size(strukt).is_some() {
            segs.push(Seg::Text("(".to_string()));
            for (i, f) in def.fields.iter().enumerate() {
                if i > 0 {
                    segs.push(Seg::Text(", ".to_string()));
                }
                let offset = self.offset(strukt, &f.name);
                let field = self.at_offset(at.clone(), offset, &f.ty);
                self.show_at(field, &Ty::from_declared(&f.ty), None, segs);
            }
            segs.push(Seg::Text(if def.fields.len() == 1 { ",)" } else { ")" }.to_string()));
            return;
        }
        segs.push(Seg::Text(format!("{strukt} {{ ")));
        for (i, f) in def.fields.iter().enumerate() {
            segs.push(Seg::Text(format!("{}{}: ", if i > 0 { ", " } else { "" }, f.name)));
            let offset = self.offset(strukt, &f.name);
            let field = self.at_offset(at.clone(), offset, &f.ty);
            self.show_at(field, &Ty::from_declared(&f.ty), None, segs);
        }
        segs.push(Seg::Text(" }".to_string()));
    }

    /// The value of type `ty` at address `at` (a field, an array's value), as Rust's `{:?}`
    /// shows it, or in `hole` if it has decimals or a width.
    fn show_at(&mut self, at: Expr, ty: &Ty, hole: Option<&Hole>, segs: &mut Vec<Seg>) {
        if let Some(base) = self.newtype(ty) {
            let inner = self.value_at(at, &base);
            return self.show_scalar(inner, &Ty::from_declared(&base), hole, segs);
        }
        if let Some(elem) = self.types.list_element(ty) {
            segs.push(Seg::List { list: deref(cast(at, pointer_to(bytes()))), elem });
            return;
        }
        if let (Some((key, value)), Ty::Cell(inner)) = (self.types.map_types(ty), ty)
            && let Ty::Struct(owner) = &**inner
        {
            segs.push(Seg::Map { map: deref(cast(at, pointer_to(bytes()))), owner: owner.to_string(), key, value });
            return;
        }
        if let (Some(elem), Ty::Cell(inner)) = (self.types.set_element(ty), ty)
            && let Ty::Struct(owner) = &**inner
        {
            segs.push(Seg::Set { set: deref(cast(at, pointer_to(bytes()))), owner: owner.to_string(), elem, frozen: false });
            return;
        }
        if let (Some(elem), Ty::Cell(inner)) = (self.types.queue_element(ty), ty)
            && let Ty::Struct(owner) = &**inner
        {
            segs.push(Seg::Queue { queue: deref(cast(at, pointer_to(bytes()))), owner: owner.to_string(), elem });
            return;
        }
        match ty {
            Ty::Struct(s) => self.show_struct(s, at, segs),
            Ty::View(t) => segs.push(Seg::View(at, t.as_str().into())),
            Ty::Array(elem, len) => segs.push(Seg::Array { at, elem: (**elem).clone(), len: *len, hole: hole.cloned() }),
            _ => {
                let lowered = self.lower_type(&ty.declared());
                // (a 64-bit number is handled by where it is)
                let value = if ty.is_wide() { at } else { deref(cast(at, pointer_to(lowered))) };
                self.show_scalar(value, ty, hole, segs);
            }
        }
    }

    /// A number, character or string inside a struct or array: in `hole` if it has decimals or a
    /// width, else as Rust's `{:?}` shows it.
    fn show_scalar(&mut self, value: Expr, ty: &Ty, hole: Option<&Hole>, segs: &mut Vec<Seg>) {
        let value = if *ty == Ty::Bool { bool_text(value) } else { value };
        let value = if *ty == Ty::Str { self.c_bytes(value) } else { value };
        // (an enum's value in a struct or an array: its name)
        if let Ty::Enum(name) = ty {
            let shown = self.enum_name(name, value);
            segs.push(Seg::Hole(("{}").into(), shown));
            return;
        }
        if ty.beyond_int() {
            let decimals = hole.is_some_and(|h| h.precision.is_some() || h.conversion == Some('f'));
            let shown = self.number_text(value, ty, hole);
            segs.push(Seg::Hole(if decimals { hole_text(hole.unwrap()).into() } else { ("{}").into() }, shown));
            return;
        }
        match hole {
            Some(h) if h.width.is_some() || h.precision.is_some() => segs.push(Seg::Hole(hole_text(h).into(), value)),
            _ => self.show_debug(value, ty, segs),
        }
    }

    /// The statements showing the set at variable `kept` (of struct `owner`, values of type
    /// `elem`) the way `way` says: 0 Python's (`{1, 2}`, `set()`), 1 Python's, or Rust's `{}` where
    /// it's empty and was made Rust's way, 2 Java's (`[a, 2]`), 3 JavaScript's
    /// (`Set(2) { 'a', 2 }`). The holes are passed over (values taken out, see `sets.sf`).
    fn set_shown(&mut self, kept: &str, owner: &str, elem: &Ty, way: i64) -> Vec<IRNode> {
        let layout = self.layout(owner);
        let field = |name: &str, ty: Type| deref(cast(bin(Expr::Variable(kept.into()), Token::Plus, int(layout.offsets[name])), pointer_to(ty)));
        let count = field("used", Type::Int);
        let holes = field("holes", Type::Int);
        let made = field("made", Type::Int);
        let size = if elem.in_memory() { self.size(elem) } else { self.size_align(&elem.declared()).0 };
        let k = self.temp(Type::Int);
        let at_k = Expr::Variable(k.as_str().into());
        let shown_count = self.temp(Type::Int);
        let mut nodes = vec![IRNode::Assign { name: k.as_str().into(), value: int(0) }, IRNode::Assign { name: shown_count.as_str().into(), value: int(0) }];
        let place = bin(field("items", bytes()), Token::Plus, bin(at_k.clone(), Token::Star, int(size)));
        let mut shown = Vec::new();
        let plain = matches!(way, 2 | 3) && !elem.in_memory();
        if plain {
            // (Java's and JavaScript's: strings as they are, or in single quotes)
            let lowered = self.lower_type(&elem.declared());
            let value = if elem.is_wide() { place } else { deref(cast(place, pointer_to(lowered))) };
            let quote = way == 3 && *elem == Ty::Str;
            if quote {
                shown.push(Seg::Text("'".to_string()));
            }
            let value = match elem {
                Ty::Bool => bool_text(value),
                Ty::Str => self.c_bytes(value),
                _ => value,
            };
            if elem.beyond_int() {
                let text = self.number_text(value, elem, None);
                shown.push(Seg::Hole(("{}").into(), text));
            } else {
                shown.push(Seg::Hole(("{}").into(), value));
            }
            if quote {
                shown.push(Seg::Text("'".to_string()));
            }
        } else {
            self.show_at(place, elem, None, &mut shown);
            frozen(&mut shown);
        }
        let (open, between, close, empty): (Vec<Seg>, &str, &str, &str) = match way {
            2 => (vec![Seg::Text("[".to_string())], ", ", "]", "[]"),
            // (Python's set as another's value or a map's key: a `frozenset`)
            4 => (vec![Seg::Text("frozenset({".to_string())], ", ", "})", "frozenset()"),
            3 => (vec![Seg::Text("Set(".to_string()), Seg::Hole(("{}").into(), bin(count.clone(), Token::Minus, holes.clone())), Seg::Text(") { ".to_string())], ", ", " }", "Set(0) {}"),
            _ => (vec![Seg::Text("{".to_string())], ", ", "}", "set()"),
        };
        let open = self.expand(open, false);
        let separator = self.expand(vec![Seg::Text(between.to_string())], false);
        let gone = Expr::Binary {
            left: Part::new(bin(field("hole", bytes()), Token::BangEqual, int(0))),
            op: Token::AndAnd,
            right: Part::new(bin(deref(bin(field("hole", bytes()), Token::Plus, at_k.clone())), Token::BangEqual, int(0))),
        };
        let mut body = vec![
            IRNode::If { cond: gone, then_branch: vec![IRNode::Continue(0)], else_branch: None },
            IRNode::If { cond: bin(Expr::Variable(shown_count.as_str().into()), Token::Greater, int(0)), then_branch: separator, else_branch: Some(open) },
            IRNode::Assign { name: shown_count.as_str().into(), value: bin(Expr::Variable(shown_count.into()), Token::Plus, int(1)) },
        ];
        body.extend(self.expand(shown, false));
        nodes.push(IRNode::Loop { cond: Some(bin(at_k.clone(), Token::Less, count.clone())), body, step: vec![IRNode::Assign { name: k.into(), value: bin(at_k, Token::Plus, int(1)) }] });
        let mut empty_text = self.expand(vec![Seg::Text(empty.to_string())], false);
        if way == 1 {
            // (Rust's empty set: `{}`)
            let rust_empty = self.expand(vec![Seg::Text("{}".to_string())], false);
            empty_text = vec![IRNode::If { cond: bin(made, Token::EqualEqual, int(1)), then_branch: rust_empty, else_branch: Some(empty_text) }];
        }
        let close = self.expand(vec![Seg::Text(close.to_string())], false);
        nodes.push(IRNode::If { cond: bin(bin(count, Token::Minus, holes), Token::EqualEqual, int(0)), then_branch: empty_text, else_branch: Some(close) });
        nodes
    }

    /// The statements printing `segs` (ending the line if `newline`): for a view among them, a
    /// `print` for each struct it may see; for an array, its values printed in a loop.
    fn expand(&mut self, segs: Vec<Seg>, newline: bool) -> Vec<IRNode> {
        if let Some(i) = segs.iter().position(|s| matches!(s, Seg::View(..) | Seg::Array { .. } | Seg::Enum(..) | Seg::List { .. } | Seg::Map { .. } | Seg::Set { .. } | Seg::Queue { .. })) {
            // a set: `{`, each value (`, ` between them), `}`, and `set()` if it has none, as
            // Python shows one (`{}` if it was made Rust's way); `[a, b]` if made Java's way, and
            // `Set(2) { 'a', 'b' }` JavaScript's (see `made` in `sets.sf`)
            if let Seg::Set { set, owner, elem, frozen } = segs[i].clone() {
                let mut nodes = self.expand(segs[..i].to_vec(), false);
                let kept = self.temp(bytes());
                nodes.push(IRNode::Assign { name: kept.as_str().into(), value: set });
                let made = deref(cast(bin(Expr::Variable(kept.as_str().into()), Token::Plus, int(self.layout(&owner).offsets["made"])), pointer_to(Type::Int)));
                crate::ready::varies(&self.func);
                let [_, rust, java, js] = self.set_ways;
                let mut shown = self.set_shown(&kept, &owner, &elem, if rust { 1 } else { 0 });
                if frozen {
                    let python = self.set_shown(&kept, &owner, &elem, 4);
                    shown = vec![IRNode::If { cond: bin(made.clone(), Token::EqualEqual, int(0)), then_branch: python, else_branch: Some(shown) }];
                }
                for (way, used) in [(3, js), (2, java)] {
                    if used {
                        let other = self.set_shown(&kept, &owner, &elem, way);
                        shown = vec![IRNode::If { cond: bin(made.clone(), Token::EqualEqual, int(way)), then_branch: other, else_branch: Some(shown) }];
                    }
                }
                nodes.extend(shown);
                nodes.extend(self.expand(segs[i + 1..].to_vec(), newline));
                return nodes;
            }
            // a map: `{`, each key and its value (`key: value`, `, ` between them), `}`
            if let Seg::Map { map, owner, key, value } = segs[i].clone() {
                // (in a program with Python's `collections`, the `{` comes after what they print first)
                crate::ready::varies(&self.func);
                let collecting = self.collections;
                let mut before = segs[..i].to_vec();
                if !collecting {
                    before.push(Seg::Text("{".to_string()));
                }
                let mut nodes = self.expand(before, false);
                let kept = self.temp(bytes());
                nodes.push(IRNode::Assign { name: kept.as_str().into(), value: map });
                // (its entries, each a key, its value and its hash: see `maps.sf`)
                let layout = self.layout(&owner);
                let entry = format!("MapEntry{}", &owner["Map".len()..]);
                let entry_layout = self.layout(&entry);
                let entries = deref(cast(bin(Expr::Variable(kept.as_str().into()), Token::Plus, int(layout.offsets["entries"])), pointer_to(bytes())));
                let field = |name: &str, ty: Type| deref(cast(bin(Expr::Variable(kept.as_str().into()), Token::Plus, int(layout.offsets[name])), pointer_to(ty)));
                let count = field("used", Type::Int);
                let live = bin(count.clone(), Token::Minus, field("holes", Type::Int));
                let place = |at: &Expr, part: &str| bin(bin(entries.clone(), Token::Plus, bin(at.clone(), Token::Star, int(entry_layout.size))), Token::Plus, int(entry_layout.offsets[part]));
                // (the holes passed over: keys taken out, see `maps.sf`)
                let gone = |at: &Expr| Expr::Binary {
                    left: Part::new(bin(field("hole", bytes()), Token::BangEqual, int(0))),
                    op: Token::AndAnd,
                    right: Part::new(bin(deref(bin(field("hole", bytes()), Token::Plus, at.clone())), Token::BangEqual, int(0))),
                };
                let k = self.temp(Type::Int);
                let at_k = Expr::Variable(k.as_str().into());
                // (how many it's shown, for the `, ` before the others)
                let shown_count = self.temp(Type::Int);
                // the entry at `at`, shown (`key: value`, after `, ` if it isn't the first)
                let entry_shown = |l: &mut Self, at: &Expr| {
                    let mut shown = Vec::new();
                    l.show_at(place(at, "first"), &key, None, &mut shown);
                    frozen(&mut shown);
                    shown.push(Seg::Text(": ".to_string()));
                    l.show_at(place(at, "second"), &value, None, &mut shown);
                    let separator = l.expand(vec![Seg::Text(", ".to_string())], false);
                    let mut body = vec![
                        IRNode::If { cond: bin(Expr::Variable(shown_count.as_str().into()), Token::Greater, int(0)), then_branch: separator, else_branch: None },
                        IRNode::Assign { name: shown_count.as_str().into(), value: bin(Expr::Variable(shown_count.as_str().into()), Token::Plus, int(1)) },
                    ];
                    body.extend(l.expand(shown, false));
                    body
                };
                // each entry in order
                let mut body = vec![IRNode::If { cond: gone(&at_k), then_branch: vec![IRNode::Continue(0)], else_branch: None }];
                body.extend(entry_shown(self, &at_k));
                let in_order_loop = IRNode::Loop { cond: Some(bin(at_k.clone(), Token::Less, count.clone())), body, step: vec![IRNode::Assign { name: k.as_str().into(), value: bin(at_k.clone(), Token::Plus, int(1)) }] };
                if !collecting {
                    nodes.push(IRNode::Assign { name: k.into(), value: int(0) });
                    nodes.push(IRNode::Assign { name: shown_count.into(), value: int(0) });
                    nodes.push(in_order_loop);
                    let mut after = vec![Seg::Text("}".to_string())];
                    after.extend(segs[i + 1..].iter().cloned());
                    nodes.extend(self.expand(after, newline));
                    return nodes;
                }
                let in_order = vec![IRNode::Assign { name: k.as_str().into(), value: int(0) }, in_order_loop];
                // (Python's `collections`, by `made`: `Counter({...})`, most common first, and
                // `Counter()`; `defaultdict(<class 'int'>, {...})`; `OrderedDict({...})`, and
                // `OrderedDict()`; see `maps.sf`)
                let collection = Some({
                    let made = field("made", Type::Int);
                    let class = match &value {
                        Ty::Int | Ty::I64 => "int",
                        Ty::Float | Ty::F32 => "float",
                        Ty::Str => "str",
                        Ty::Bool => "bool",
                        t if self.types.list_element(t).is_some() => "list",
                        t if self.types.set_element(t).is_some() => "set",
                        t if self.types.map_types(t).is_some() => "dict",
                        _ => "object",
                    };
                    (made, class)
                });
                let shown = match &collection {
                    None => unreachable!("only in a program with `collections`"),
                    Some((made, class)) => {
                        let is = |n: i64| bin(made.clone(), Token::EqualEqual, int(n));
                        // (a `Counter`'s greatest count first, equal ones in the order they were
                        // counted: the greatest not yet shown, again and again, marked once shown)
                        let ordered = if matches!(value, Ty::Int) {
                            let (marks, r, e, best) = (self.temp(bytes()), self.temp(Type::Int), self.temp(Type::Int), self.temp(Type::Int));
                            let (at_e, at_best) = (Expr::Variable(e.as_str().into()), Expr::Variable(best.as_str().into()));
                            let mark = |at: &Expr| deref(bin(Expr::Variable(marks.as_str().into()), Token::Plus, at.clone()));
                            let count_at = |at: &Expr| deref(cast(place(at, "second"), pointer_to(Type::Int)));
                            let better = Expr::Binary {
                                left: Part::new(Expr::Binary { left: Part::new(Expr::Unary { op: Token::Bang, expr: Part::new(gone(&at_e)) }), op: Token::AndAnd, right: Part::new(bin(mark(&at_e), Token::EqualEqual, int(0))) }),
                                op: Token::AndAnd,
                                right: Part::new(Expr::Binary { left: Part::new(bin(at_best.clone(), Token::Less, int(0))), op: Token::OrOr, right: Part::new(bin(count_at(&at_e), Token::Greater, count_at(&at_best))) }),
                            };
                            let mut round = vec![
                                IRNode::Assign { name: best.as_str().into(), value: int(-1) },
                                IRNode::Assign { name: e.as_str().into(), value: int(0) },
                                IRNode::Loop {
                                    cond: Some(bin(at_e.clone(), Token::Less, count.clone())),
                                    body: vec![IRNode::If { cond: better, then_branch: vec![IRNode::Assign { name: best.as_str().into(), value: at_e.clone() }], else_branch: None }],
                                    step: vec![IRNode::Assign { name: e.as_str().into(), value: bin(at_e.clone(), Token::Plus, int(1)) }],
                                },
                                IRNode::Store { dst: mark(&at_best), value: int(1) },
                            ];
                            round.extend(entry_shown(self, &at_best));
                            Some(vec![
                                IRNode::Assign { name: marks.as_str().into(), value: call("malloc", vec![bin(count.clone(), Token::Plus, int(1))]) },
                                statement(call("memset", vec![Expr::Variable(marks.as_str().into()), int(0), bin(count.clone(), Token::Plus, int(1))])),
                                IRNode::Assign { name: r.as_str().into(), value: int(0) },
                                IRNode::Loop {
                                    cond: Some(bin(Expr::Variable(r.as_str().into()), Token::Less, live.clone())),
                                    body: round,
                                    step: vec![IRNode::Assign { name: r.as_str().into(), value: bin(Expr::Variable(r.as_str().into()), Token::Plus, int(1)) }],
                                },
                                statement(call("free", vec![Expr::Variable(marks.into())])),
                            ])
                        } else {
                            None
                        };
                        let body = match ordered {
                            Some(ordered) => vec![IRNode::If { cond: is(4), then_branch: ordered, else_branch: Some(in_order) }],
                            None => in_order,
                        };
                        let open = |l: &mut Self, text: String| l.expand(vec![Seg::Text(text)], false);
                        let (counter, default, odict) = (open(self, "Counter({".to_string()), open(self, format!("defaultdict(<class '{class}'>, {{")), open(self, "OrderedDict({".to_string()));
                        let plain = open(self, "{".to_string());
                        let close = open(self, "})".to_string());
                        let close_plain = open(self, "}".to_string());
                        let python = Expr::Binary { left: Part::new(bin(made.clone(), Token::GreaterEqual, int(4))), op: Token::AndAnd, right: Part::new(bin(made.clone(), Token::LessEqual, int(6))) };
                        let mut whole = vec![IRNode::If {
                            cond: is(4),
                            then_branch: counter,
                            else_branch: Some(vec![IRNode::If { cond: is(5), then_branch: default, else_branch: Some(vec![IRNode::If { cond: is(6), then_branch: odict, else_branch: Some(plain) }]) }]),
                        }];
                        whole.extend(body);
                        whole.push(IRNode::If { cond: python, then_branch: close, else_branch: Some(close_plain) });
                        // (an empty `Counter` or `OrderedDict`: `Counter()`, `OrderedDict()`)
                        let empty_counter = open(self, "Counter()".to_string());
                        let empty_odict = open(self, "OrderedDict()".to_string());
                        let empty = Expr::Binary { left: Part::new(bin(live.clone(), Token::EqualEqual, int(0))), op: Token::AndAnd, right: Part::new(Expr::Binary { left: Part::new(is(4)), op: Token::OrOr, right: Part::new(is(6)) }) };
                        vec![IRNode::If {
                            cond: empty,
                            then_branch: vec![IRNode::If { cond: is(4), then_branch: empty_counter, else_branch: Some(empty_odict) }],
                            else_branch: Some(whole),
                        }]
                    }
                };
                nodes.push(IRNode::Assign { name: shown_count.into(), value: int(0) });
                nodes.extend(shown);
                nodes.extend(self.expand(segs[i + 1..].to_vec(), newline));
                return nodes;
            }
            // a list: `[`, each of its values (`, ` between them), `]`, as an array's are shown
            if let Seg::List { list, elem } = segs[i].clone() {
                let mut before = segs[..i].to_vec();
                before.push(Seg::Text("[".to_string()));
                let mut nodes = self.expand(before, false);
                // (the list is looked at once; it starts with where its values are, then how many)
                let kept = self.temp(bytes());
                nodes.push(IRNode::Assign { name: kept.as_str().into(), value: list });
                let items = deref(cast(Expr::Variable(kept.as_str().into()), pointer_to(bytes())));
                let count = deref(cast(bin(Expr::Variable(kept.into()), Token::Plus, int(self.pointer)), pointer_to(Type::Int)));
                let k = self.temp(Type::Int);
                let at_k = Expr::Variable(k.as_str().into());
                nodes.push(IRNode::Assign { name: k.as_str().into(), value: int(0) });
                let lowered = if elem.in_memory() { self.area(&elem) } else { self.capture_type(&elem) };
                let item = bin(cast(items, pointer_to(lowered)), Token::Plus, at_k.clone());
                let mut shown = Vec::new();
                self.show_at(item, &elem, None, &mut shown);
                let separator = self.expand(vec![Seg::Text(", ".to_string())], false);
                let mut body = vec![IRNode::If { cond: bin(at_k.clone(), Token::Greater, int(0)), then_branch: separator, else_branch: None }];
                body.extend(self.expand(shown, false));
                nodes.push(IRNode::Loop { cond: Some(bin(at_k.clone(), Token::Less, count)), body, step: vec![IRNode::Assign { name: k.into(), value: bin(at_k, Token::Plus, int(1)) }] });
                let mut after = vec![Seg::Text("]".to_string())];
                after.extend(segs[i + 1..].iter().cloned());
                nodes.extend(self.expand(after, newline));
                return nodes;
            }
            // a queue: its values from the front (a C# stack's from the top) as a list's, inside Python's
            // `deque(...)`, with the most it holds if that's written
            if let Seg::Queue { queue, owner, elem } = segs[i].clone() {
                let at = |base: Expr, offset: i64, ty: Type| deref(cast(bin(base, Token::Plus, int(offset)), pointer_to(ty)));
                let python = owner.starts_with("deque<");
                let ring = match self.defs.field_type(&owner, "ring") {
                    Some(Type::Struct(ring)) => Some(ring),
                    _ => None,
                };
                let mut before = segs[..i].to_vec();
                before.push(Seg::Text(if python { "deque([" } else { "[" }.to_string()));
                let mut nodes = self.expand(before, false);
                let (whole, held, k) = (self.temp(bytes()), self.temp(bytes()), self.temp(Type::Int));
                nodes.push(IRNode::Assign { name: whole.as_str().into(), value: queue });
                // (the ring's in the queue, a stack's list a place of its own)
                let place = match &ring {
                    Some(_) => bin(Expr::Variable(whole.as_str().into()), Token::Plus, int(self.offset(&owner, "ring"))),
                    None => at(Expr::Variable(whole.as_str().into()), self.offset(&owner, "xs"), bytes()),
                };
                nodes.push(IRNode::Assign { name: held.as_str().into(), value: place });
                nodes.push(IRNode::Assign { name: k.as_str().into(), value: int(0) });
                let (held, at_k) = (Expr::Variable(held.into()), Expr::Variable(k.as_str().into()));
                let items = deref(cast(held.clone(), pointer_to(bytes())));
                let (count, place) = match &ring {
                    Some(ring) => {
                        let field = |l: &mut Self, name: &str| at(held.clone(), l.offset(ring, name), Type::Int);
                        let (front, back, mask) = (field(self, "front"), field(self, "back"), field(self, "mask"));
                        (bin(back, Token::Minus, front.clone()), bin(bin(front, Token::Plus, at_k.clone()), Token::Ampersand, mask))
                    }
                    None => {
                        let count = at(held.clone(), self.pointer, Type::Int);
                        let from_top = bin(bin(count.clone(), Token::Minus, int(1)), Token::Minus, at_k.clone());
                        (count, if owner.starts_with("__sf_net") { from_top } else { at_k.clone() })
                    }
                };
                let lowered = if elem.in_memory() { self.area(&elem) } else { self.capture_type(&elem) };
                let mut shown = Vec::new();
                self.show_at(bin(cast(items, pointer_to(lowered)), Token::Plus, place), &elem, None, &mut shown);
                let separator = self.expand(vec![Seg::Text(", ".to_string())], false);
                let mut body = vec![IRNode::If { cond: bin(at_k.clone(), Token::Greater, int(0)), then_branch: separator, else_branch: None }];
                body.extend(self.expand(shown, false));
                nodes.push(IRNode::Loop { cond: Some(bin(at_k.clone(), Token::Less, count)), body, step: vec![IRNode::Assign { name: k.into(), value: bin(at_k, Token::Plus, int(1)) }] });
                nodes.extend(self.expand(vec![Seg::Text("]".to_string())], false));
                if python {
                    let most = at(Expr::Variable(whole.into()), self.offset(&owner, "maxlen"), Type::Int);
                    let said = self.expand(vec![Seg::Text(", maxlen=".to_string()), Seg::Hole(("{}").into(), most.clone())], false);
                    nodes.push(IRNode::If { cond: bin(most, Token::GreaterEqual, int(0)), then_branch: said, else_branch: None });
                }
                let mut after = vec![Seg::Text(if python { ")" } else { "" }.to_string())];
                after.extend(segs[i + 1..].iter().cloned());
                nodes.extend(self.expand(after, newline));
                return nodes;
            }
            // an enum's value: a `print` for each variant it may be, as Rust's `{:?}` shows it
            // (`Circle(2.5)`, `Rect { w: 3, h: 4 }`, `Empty`)
            if let Seg::Enum(at, name) = segs[i].clone() {
                let def = self.defs.enum_def(&name).unwrap().clone();
                let mut nodes: Option<Vec<IRNode>> = None;
                for v in def.variants.iter().rev() {
                    let mut shown = segs[..i].to_vec();
                    let (open, close) = match (v.fields.is_empty(), v.named) {
                        (true, _) => ("", ""),
                        (_, true) => (" { ", " }"),
                        _ => ("(", ")"),
                    };
                    shown.push(Seg::Text(format!("{}{open}", v.name)));
                    for (k, f) in v.fields.iter().enumerate() {
                        let label = if v.named { format!("{}: ", f.name) } else { String::new() };
                        shown.push(Seg::Text(format!("{}{label}", if k > 0 { ", " } else { "" })));
                        let offset = self.offset(&name, &structs::variant_field(&v.name, &f.name));
                        let field = self.at_offset(at.clone(), offset, &f.ty);
                        self.show_at(field, &Ty::from_declared(&f.ty), None, &mut shown);
                    }
                    shown.push(Seg::Text(close.to_string()));
                    shown.extend(segs[i + 1..].iter().cloned());
                    let then_branch = self.expand(shown, newline);
                    let cond = bin(self.enum_tag(at.clone()), Token::EqualEqual, int(v.value));
                    nodes = Some(match nodes {
                        Some(rest) => vec![IRNode::If { cond, then_branch, else_branch: Some(rest) }],
                        None => then_branch,
                    });
                }
                return nodes.unwrap_or_default();
            }
            if let Seg::View(view, interface) = segs[i].clone() {
                // a view that sees no struct (never set)
                let mut empty = segs.clone();
                empty[i] = Seg::Text("null".to_string());
                let mut nodes = self.expand(empty, newline);
                for strukt in self.fitting(&interface).into_iter().rev() {
                    let area = pointer_to(self.area(&Ty::Struct(strukt.as_str().into())));
                    let data = cast(self.view_data(view.clone()), area);
                    let mut shown = segs[..i].to_vec();
                    self.show_struct(&strukt, data, &mut shown);
                    shown.extend(segs[i + 1..].iter().cloned());
                    let then_branch = self.expand(shown, newline);
                    let cond = bin(self.view_id(view.clone()), Token::EqualEqual, int(self.defs.struct_id(&strukt)));
                    nodes = vec![IRNode::If { cond, then_branch, else_branch: Some(nodes) }];
                }
                return nodes;
            }
            let Seg::Array { at, elem, len, hole } = segs[i].clone() else { unreachable!() };
            // `[`, then each value (`, ` between them), then `]` and the rest
            let mut before = segs[..i].to_vec();
            before.push(Seg::Text("[".to_string()));
            let mut nodes = self.expand(before, false);
            let k = self.temp(Type::Int);
            let at_k = Expr::Variable(k.as_str().into());
            nodes.push(IRNode::Assign { name: k.as_str().into(), value: int(0) });
            let lowered = self.lower_type(&elem.declared());
            let item = bin(cast(at, pointer_to(lowered)), Token::Plus, at_k.clone());
            let mut shown = Vec::new();
            self.show_at(item, &elem, hole.as_ref(), &mut shown);
            let separator = self.expand(vec![Seg::Text(", ".to_string())], false);
            let mut body = vec![IRNode::If { cond: bin(at_k.clone(), Token::Greater, int(0)), then_branch: separator, else_branch: None }];
            body.extend(self.expand(shown, false));
            nodes.push(IRNode::Loop {
                cond: Some(bin(at_k.clone(), Token::Less, int(len as i64))),
                body,
                step: vec![IRNode::Assign { name: k.into(), value: bin(at_k, Token::Plus, int(1)) }],
            });
            let mut after = vec![Seg::Text("]".to_string())];
            after.extend(segs[i + 1..].iter().cloned());
            nodes.extend(self.expand(after, newline));
            return nodes;
        }
        // a `{}` format (with a placeholder, so it's read as one)
        let mut template = String::new();
        let mut values = Vec::new();
        for seg in segs {
            match seg {
                Seg::Text(text) => template.push_str(&escape_braces(&text)),
                Seg::Hole(hole, value) => {
                    template.push_str(&hole);
                    values.push(PrintArg::Expr(value));
                }
                Seg::View(..) | Seg::Array { .. } | Seg::Enum(..) | Seg::List { .. } | Seg::Map { .. } | Seg::Set { .. } | Seg::Queue { .. } => unreachable!(),
            }
        }
        if values.is_empty() {
            if template.is_empty() && !newline {
                return Vec::new();
            }
            template.push_str("{}");
            values.push(PrintArg::Expr(Expr::Literal(Literal::String(String::new().into()))));
        }
        let mut args = vec![PrintArg::Literal(Literal::String(template.into()))];
        args.extend(values);
        vec![IRNode::Print { args, newline }]
    }
}

/// An array of numbers given values written out (`[0; 12]`, `[1, 2, 3]`): the type of its
/// elements, how many it holds, the values, and whether the one value is in each place.
fn number_array<'a>(ty: &'a Ty, value: &'a Expr) -> Option<(&'a Ty, usize, &'a [Expr], bool)> {
    let (Ty::Array(elem, len), Expr::ArrayLit { elems, len: count, repeat, .. }) = (ty, value) else { return None };
    let numbers = matches!(**elem, Ty::Int | Ty::Float | Ty::F32 | Ty::Char | Ty::I8 | Ty::U8 | Ty::Bool | Ty::I16 | Ty::U16 | Ty::U32);
    (numbers && count == len && !elems.is_empty()).then_some((&**elem, *len, &elems[..], *repeat))
}

/// Whether statements `stmts` may change variable `var`, or what it holds: give it a value, write
/// in it (`var[i] = x`, `var.x = 1`), take its address, call a method of it or give it to a
/// function (which may change an array given it). As much as can be said: what a pointer copied
/// from it points to isn't followed.
fn writes(stmts: &[IRNode], var: &str) -> bool {
    fn names(e: &Expr, var: &str) -> bool {
        matches!(e, Expr::Variable(v) if v == var) || crate::frontend::optimize::children(e).into_iter().any(|c| names(c, var))
    }
    fn changes(e: &Expr, var: &str) -> bool {
        match e {
            Expr::Unary { op: Token::Ampersand, expr } if names(expr, var) => true,
            Expr::Method { receiver, .. } if names(receiver, var) => true,
            // (`len(xs)` only reads it)
            Expr::Call { name, args } if name != "len" && args.iter().any(|a| matches!(a, Expr::Variable(v) if v == var)) => true,
            _ => crate::frontend::optimize::children(e).into_iter().any(|c| changes(c, var)),
        }
    }
    stmts.iter().any(|s| match s {
        IRNode::Assign { name, value } => name == var || changes(value, var),
        IRNode::Store { dst, value } => names(dst, var) || changes(value, var),
        IRNode::Eval(e) | IRNode::Return(Some(e)) => changes(e, var),
        IRNode::Call { args, .. } => args.iter().any(|a| matches!(a, Expr::Variable(v) if v == var) || changes(a, var)),
        IRNode::Print { args, .. } => args.iter().any(|a| matches!(a, PrintArg::Expr(e) if changes(e, var))),
        IRNode::If { cond, then_branch, else_branch } => changes(cond, var) || writes(then_branch, var) || else_branch.as_ref().is_some_and(|b| writes(b, var)),
        IRNode::Loop { cond, body, step } => cond.as_ref().is_some_and(|c| changes(c, var)) || writes(body, var) || writes(step, var),
        IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => false,
        _ => true,
    })
}

/// Program `nodes` with each `for` loop through a variable of its function going through that
/// variable itself, not a copy of it made first (see `Parser::for_each`), where nothing can change
/// the variable while the loop runs: the loop doesn't, and no other name can reach what it holds
/// (its address is never taken, it's never given another variable but a loop's copy, kept
/// anywhere, returned or given a function, `len` aside).
///
/// A matrix or a vector (a variable in `shared`, see `matrices::Brackets::shared`) given another
/// variable or a function is that same matrix: what can change it while the loop runs is only a
/// write to the variable itself, so only its address taken, or a lambda's use of it, stops that.
fn loop_views(mut nodes: Vec<IRNode>, shared: &HashSet<Name>) -> Vec<IRNode> {
    // (whether a function has a loop's copy at all)
    let copies = |body: &[IRNode]| {
        let mut found = false;
        each_statement(body, &mut |n| found |= matches!(n, IRNode::Assign { name, value } if name.contains("_.items") && matches!(unmarked(value), Expr::Variable(_))));
        found
    };
    crate::fast::parts_mut(&mut nodes, |part| {
        for node in part {
            if let IRNode::Function { name, body, .. } = node
                && name != GLOBALS_FUNCTION
                && copies(body)
            {
                let whole = body.clone();
                let mut renames = Vec::new();
                views_in(body, &whole, &mut renames, shared);
                for (from, to) in &renames {
                    rename_var(body, from, to);
                }
            }
        }
    });
    nodes
}

/// `loop_views` in statements `stmts` (and those in them), of a function whose statements are
/// `whole`: each loop's copy that's left out, and the variable it was a copy of, added to
/// `renames`.
fn views_in(stmts: &mut [IRNode], whole: &[IRNode], renames: &mut Vec<(Name, Name)>, shared: &HashSet<Name>) {
    for s in stmts.iter_mut() {
        match s {
            IRNode::If { then_branch, else_branch, .. } => {
                views_in(then_branch, whole, renames, shared);
                if let Some(b) = else_branch {
                    views_in(b, whole, renames, shared);
                }
            }
            IRNode::Loop { body, step, .. } => {
                views_in(body, whole, renames, shared);
                views_in(step, whole, renames, shared);
            }
            _ => {}
        }
    }
    // (a matrix or a vector: see `loop_views`)
    let reached = |v: &str| if shared.contains(v) { taken(whole, v) } else { escapes(whole, v) };
    for i in 0..stmts.len().saturating_sub(1) {
        let found = match (&stmts[i], &stmts[i + 1]) {
            (IRNode::VarDecl(locals), IRNode::Assign { name: all, value }) if all.contains("_.items") && locals.iter().any(|l| l.name == *all) => match unmarked(value) {
                Expr::Variable(v) if !v.starts_with(super::parser::GLOBAL_PREFIX) && declares(whole, v) && !reached(v) => {
                    let after = stmts[i + 2..].iter().find(|s| matches!(s, IRNode::Loop { .. }));
                    after.filter(|l| !writes(std::slice::from_ref(*l), v) && !put_in(std::slice::from_ref(*l), all)).map(|_| (all.clone(), v.clone()))
                }
                _ => None,
            },
            _ => None,
        };
        if let Some((all, v)) = found {
            if let IRNode::VarDecl(locals) = &mut stmts[i] {
                locals.retain(|l| l.name != all);
            }
            stmts[i + 1] = IRNode::Eval(Expr::Literal(Literal::Int(0)));
            renames.push((all, v));
        }
    }
}

/// Whether statements `stmts` give variable `var` a value, write in it (C++'s `for (auto& x : xs)`
/// puts `x` back in its loop's copy) or take its address.
fn put_in(stmts: &[IRNode], var: &str) -> bool {
    let mut found = false;
    super::operators::each_expr(stmts, &mut |e| {
        if let Expr::Unary { op: Token::Ampersand, expr } = e
            && super::lending::mentions(expr, var)
        {
            found = true;
        }
    });
    fn changed(stmts: &[IRNode], var: &str) -> bool {
        stmts.iter().any(|s| match s {
            IRNode::Assign { name, .. } => name == var,
            IRNode::Store { dst, .. } => super::lending::mentions(dst, var),
            IRNode::If { then_branch, else_branch, .. } => changed(then_branch, var) || else_branch.as_ref().is_some_and(|b| changed(b, var)),
            IRNode::Loop { body, step, .. } => changed(body, var) || changed(step, var),
            _ => false,
        })
    }
    found || changed(stmts, var)
}

/// Whether statements `stmts` (or those in them) declare variable `var`.
fn declares(stmts: &[IRNode], var: &str) -> bool {
    stmts.iter().any(|s| match s {
        IRNode::VarDecl(locals) => locals.iter().any(|l| l.name == var),
        IRNode::If { then_branch, else_branch, .. } => declares(then_branch, var) || else_branch.as_ref().is_some_and(|b| declares(b, var)),
        IRNode::Loop { body, step, .. } => declares(body, var) || declares(step, var),
        _ => false,
    })
}

/// Whether statements `stmts` take variable `var`'s address, or give it a lambda (see
/// `loop_views`), or have a function inside.
fn taken(stmts: &[IRNode], var: &str) -> bool {
    let mut found = false;
    super::operators::each_expr(stmts, &mut |e| match e {
        Expr::Unary { op: Token::Ampersand, expr } if super::lending::mentions(expr, var) => found = true,
        Expr::Call { name, args } if name == structs::CLOSURE && args.iter().any(|a| super::lending::mentions(a, var)) => found = true,
        _ => {}
    });
    found || stmts.iter().any(|s| matches!(s, IRNode::Function { .. }))
}

/// Whether another name can reach what variable `var` holds after statements `stmts` (see
/// `loop_views`): its address taken, it given another variable (a loop's copy, see
/// `Parser::for_each`, aside), kept, returned or given a function (`len` aside), or a method of a
/// part of it called (a method of the variable itself keeps nothing of it: a list's, a set's).
fn escapes(stmts: &[IRNode], var: &str) -> bool {
    fn bare(e: &Expr, var: &str) -> bool {
        matches!(unmarked(e), Expr::Variable(v) if v == var)
    }
    fn expr(e: &Expr, var: &str) -> bool {
        match e {
            Expr::Unary { op: Token::Ampersand, expr: inner } if super::lending::mentions(inner, var) => true,
            Expr::Method { receiver, .. } if !bare(receiver, var) && super::lending::mentions(receiver, var) => true,
            Expr::Call { name, args } if name != "len" && args.iter().any(|a| bare(a, var)) => true,
            Expr::Method { args, .. } if args.iter().any(|a| bare(a, var)) => true,
            Expr::StructLit { fields, .. } if fields.iter().any(|(_, v)| bare(v, var)) => true,
            Expr::ArrayLit { elems, .. } if elems.iter().any(|v| bare(v, var)) => true,
            _ => super::optimize::children(e).into_iter().any(|c| expr(c, var)),
        }
    }
    stmts.iter().any(|s| match s {
        IRNode::Assign { name, value } => (bare(value, var) && !name.contains("_.items")) || expr(value, var),
        IRNode::Store { dst, value } => bare(value, var) || expr(dst, var) || expr(value, var),
        IRNode::Eval(e) => expr(e, var),
        IRNode::Return(Some(e)) => bare(e, var) || expr(e, var),
        IRNode::Call { args, .. } => args.iter().any(|a| bare(a, var) || expr(a, var)),
        IRNode::Print { args, .. } => args.iter().any(|a| matches!(a, PrintArg::Expr(e) if expr(e, var))),
        IRNode::If { cond, then_branch, else_branch } => expr(cond, var) || escapes(then_branch, var) || else_branch.as_ref().is_some_and(|b| escapes(b, var)),
        IRNode::Loop { cond, body, step } => cond.as_ref().is_some_and(|c| expr(c, var)) || escapes(body, var) || escapes(step, var),
        IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => false,
        IRNode::Function { .. } => true,
    })
}

/// Program `nodes` with each array of numbers, of tuples of numbers or of texts written in the code that a
/// function only reads (`let moves = [(1, 0), (0, 1)];`) a global of its own instead, which
/// `constant_globals` makes the program's data: nothing to make it each time the function runs.
fn constant_arrays(mut out: Vec<IRNode>) -> Vec<IRNode> {
    // (a number that fits an int, or a struct written out of them, its fields named or not)
    fn number(e: &Expr) -> bool {
        matches!(int_constant(e), Some(n) if Ty::Int.holds(n)) || matches!(e, Expr::Literal(Literal::Char(_)))
    }
    fn constant(e: &Expr) -> bool {
        match e {
            Expr::StructLit { name: Some(_), fields, call: false, heap: Heap::No, .. } => !fields.is_empty() && fields.iter().all(|(_, v)| number(v)),
            e => number(e),
        }
    }
    let text = |e: &Expr| matches!(e, Expr::Literal(Literal::String(_)));
    let hoisted = crate::fast::parts_mut(&mut out, |part| {
        let mut hoisted: Vec<(Name, Expr)> = Vec::new();
        for node in part {
            if let IRNode::Function { name, body, .. } = node
                && name != GLOBALS_FUNCTION
            {
                let mut renames: Vec<(Name, Name)> = Vec::new();
                let mut i = 0;
                while i + 1 < body.len() {
                    let found = match (&body[i], &body[i + 1]) {
                        (IRNode::VarDecl(locals), IRNode::Assign { name: var, value: Expr::ArrayLit { elems, repeat: false, .. } })
                            if locals.len() == 1 && locals[0].name == *var && locals[0].init.is_none() && locals[0].ty == Type::Infer && !elems.is_empty() && (elems.iter().all(constant) || elems.iter().all(text)) =>
                        {
                            let rest: Vec<IRNode> = body.iter().enumerate().filter(|(k, _)| *k != i + 1).map(|(_, n)| n.clone()).collect();
                            (!writes(&rest, var)).then(|| var.clone())
                        }
                        _ => None,
                    };
                    if let Some(var) = found {
                        let IRNode::Assign { value, .. } = body.remove(i + 1) else { unreachable!("matched above") };
                        body.remove(i);
                        let global = format!("{}{name}__{var}", super::parser::GLOBAL_PREFIX);
                        hoisted.push((global.as_str().into(), value));
                        renames.push((var, global.into()));
                        continue;
                    }
                    i += 1;
                }
                for (from, to) in &renames {
                    rename_var(body, from, to);
                }
            }
        }
        hoisted
    });
    let hoisted: Vec<(Name, Expr)> = hoisted.into_iter().flatten().collect();
    if hoisted.is_empty() {
        return out;
    }
    // (each a global, set where the globals are: with data, nothing sets it)
    let at = out.iter().position(|n| matches!(n, IRNode::Function { .. })).unwrap_or(0);
    out.insert(at, IRNode::VarDecl(hoisted.iter().map(|(g, _)| Local { name: g.clone(), ty: Type::Infer, init: None, data: None }).collect()));
    let sets: Vec<IRNode> = hoisted.into_iter().map(|(g, value)| IRNode::Assign { name: g, value }).collect();
    match out.iter_mut().find(|n| matches!(n, IRNode::Function { name, .. } if name == GLOBALS_FUNCTION)) {
        Some(IRNode::Function { body, .. }) => body.extend(sets),
        _ => out.push(IRNode::Function { name: GLOBALS_FUNCTION.into(), params: Vec::new(), return_type: Type::Void, body: sets }),
    }
    out
}

/// Statements `stmts` with variable `from` named `to` wherever it's used.
fn rename_var(stmts: &mut [IRNode], from: &str, to: &str) {
    fn expr(e: &mut Expr, from: &str, to: &str) {
        if let Expr::Variable(v) = e
            && v == from
        {
            *v = to.into();
        }
        for c in super::optimize::children_mut(e) {
            expr(c, from, to);
        }
    }
    super::cells::exprs_mut(stmts, &mut |e| expr(e, from, to));
    printed(stmts, from, to);
}

/// The variables `stmts` print as they are, `from` named `to`.
fn printed(stmts: &mut [IRNode], from: &str, to: &str) {
    for s in stmts {
        match s {
            IRNode::Print { args, .. } => {
                for a in args {
                    if let PrintArg::Variable(v) = a
                        && v == from
                    {
                        *v = to.into();
                    }
                }
            }
            IRNode::If { then_branch, else_branch, .. } => {
                printed(then_branch, from, to);
                printed(else_branch.as_deref_mut().unwrap_or_default(), from, to);
            }
            IRNode::Loop { body, step, .. } => {
                printed(body, from, to);
                printed(step, from, to);
            }
            _ => {}
        }
    }
}

/// The functions of `maps.sf` that make Python's `Counter`, `defaultdict` and `OrderedDict`.
pub const COLLECTION_MAKERS: [&str; 6] = ["list_counter<", "text_counter<", "map_counter_add<", "map_counter_sub<", "defaultdict_of<", "ordered_dict<"];

/// The most values written out (`[a, b, c, ...]`) that are all worked out before any is put in its array: each takes a register, or
/// a place in the frame.
const AT_ONCE: usize = 32;

/// What has all that never runs of the program (see `unreached::leave_never_run`): nothing calls it.
const NEVER_RUN: &str = "__sf_never_run";

/// The function (empty) a program that makes a `defaultdict` or an `OrderedDict` is given, so
/// that what's done after lowering knows (see `makes_collections`).
pub const COLLECTIONS_MADE: &str = "__sf_collections_made";

/// Whether program `nodes` makes Python's `collections` (see `COLLECTION_MAKERS`).
pub fn makes_collections(nodes: &[IRNode]) -> bool {
    nodes.iter().any(|n| matches!(n, IRNode::Function { name, .. } if name == COLLECTIONS_MADE || COLLECTION_MAKERS.iter().any(|p| name.starts_with(p))))
}

/// Whether `e` is a value of zeros written in the code: `0`, `0.0`, `false`, or a struct or array
/// of them (`(0, 0)`, `Point { x: 0, y: 0 }`, with no fields left out; `[0; 3]`).
fn zeros(e: &Expr) -> bool {
    match e {
        Expr::Literal(Literal::Int(0)) => true,
        Expr::Literal(Literal::Float(f)) => f.to_bits() == 0,
        Expr::Cast { expr, .. } | Expr::At { expr, .. } => zeros(expr),
        Expr::StructLit { name: Some(_), fields, heap: Heap::No, call: false, .. } => !fields.is_empty() && fields.iter().all(|(_, v)| zeros(v)),
        // (an array of them, `[0; 3]`, `[0, 0]`)
        Expr::ArrayLit { elems, .. } => !elems.is_empty() && elems.iter().all(zeros),
        _ => false,
    }
}

/// The value of an int written in the code (`5`, `-5`).
/// Whether lowered 32-bit value `e` (a `u32`'s bits) is never below 0 as an int, its top bit
/// clear, from how it's made: bits taken with a mask written in the code (`(x >> 8) & 0xFFFFFF`,
/// as a `u32`'s shift is made), or a remainder or quotient of such a value by a number written
/// above 0 (a `u32`'s by any number but 1).
fn never_negative(e: &Expr) -> bool {
    let at_least = |e: &Expr, low: i64| matches!(int_constant(e), Some(k) if k >= low && k <= i64::from(i32::MAX));
    match e {
        Expr::At { expr, .. } => never_negative(expr),
        Expr::Literal(Literal::Int(_)) => at_least(e, 0),
        Expr::Binary { left, op: Token::Ampersand, right } => at_least(left, 0) || at_least(right, 0),
        Expr::Binary { left, op: Token::Percent | Token::IntDiv, right } => never_negative(left) && at_least(right, 1),
        Expr::Call { name, args } if name == "__sf_u32_rem" => args.get(1).is_some_and(|b| at_least(b, 1)),
        Expr::Call { name, args } if name == "__sf_u32_div" => args.get(1).is_some_and(|b| at_least(b, 2)),
        _ => false,
    }
}

fn int_constant(e: &Expr) -> Option<i64> {
    match e {
        Expr::Literal(Literal::Int(n)) => Some(*n),
        Expr::Unary { op: Token::Minus, expr } => int_constant(expr).map(|n| -n),
        _ => None,
    }
}

/// The globals that `GLOBALS_FUNCTION` sets to constants, and the bytes each starts with: an int,
/// a character or a float set to a number, or an array of numbers (ints of any size, characters, bytes,
/// floats) set to a list of numbers (the elements left out are 0). They're the program's data, as
/// C's are.
fn constant_globals(l: &mut Lowering, nodes: &[IRNode], types: &Types) -> HashMap<Name, Data> {
    let number = |e: &Expr| int_constant(e).or(bits_literal(e).map(|n| i64::from(n as i32))).or(match e {
        Expr::Literal(Literal::Char(c)) => Some(i64::from(*c)),
        _ => None,
    });
    // (a float's value, and an element's bytes for an array of 64-bit ints or of floats)
    fn float_constant(e: &Expr) -> Option<f64> {
        match e {
            Expr::Literal(Literal::Float(f)) => Some(*f),
            Expr::Literal(Literal::Int(n)) if n.unsigned_abs() <= 1 << 53 => Some(*n as f64),
            Expr::Unary { op: Token::Minus, expr } => float_constant(expr).map(|f| -f),
            Expr::Cast { expr, ty: Type::Float | Type::F32 } => float_constant(expr),
            _ => None,
        }
    }
    let element_bytes = |t: &Ty, e: &Expr| -> Option<Vec<u8>> {
        match t {
            Ty::Float => float_constant(e).map(|f| f.to_bits().to_le_bytes().to_vec()),
            Ty::F32 => float_constant(e).map(|f| (f as f32).to_bits().to_le_bytes().to_vec()),
            Ty::I64 | Ty::U64 => int_constant(e)
                .or(bits_literal(e))
                .or(match e {
                    // (`0xFFFFFFFFFFFFFFFF`, `5u64`: its bits)
                    Expr::Cast { expr, ty: Type::I64 | Type::U64 } => match &**expr {
                        Expr::Literal(Literal::Int(n)) => Some(*n),
                        _ => None,
                    },
                    _ => None,
                })
                .map(|n| n.to_le_bytes().to_vec()),
            _ => None,
        }
    };
    let width = |t: &Ty| match t {
        Ty::Int | Ty::Char | Ty::U32 => Some(4),
        Ty::U8 | Ty::I8 => Some(1),
        Ty::U16 | Ty::I16 => Some(2),
        _ => None,
    };
    let mut constants = HashMap::default();
    let globals = nodes.iter().find_map(|n| match n {
        IRNode::Function { name, body, .. } if name == GLOBALS_FUNCTION => Some(body),
        _ => None,
    });
    for statement in globals.into_iter().flatten() {
        let IRNode::Assign { name, value } = statement else { continue };
        let bytes: Option<Vec<u8>> = match (types.var(name), value) {
            // (a variable takes 8 bytes: the number, sign-extended)
            (Ty::Int | Ty::Char, value) => number(value).map(|n| (n as i32 as i64).to_le_bytes().to_vec()),
            // (a float: its 8 bytes, `const PI: float = 3.14;`)
            (Ty::Float, value) => float_constant(value).map(|f| f.to_bits().to_le_bytes().to_vec()),
            (Ty::Array(element, len), Expr::StructLit { name: None, fields, call: false, .. }) => width(&element).and_then(|size| {
                let values: Option<Vec<i64>> = fields.iter().map(|(field, value)| field.is_none().then(|| number(value)).flatten()).collect();
                values.filter(|v| v.len() <= len).map(|v| v.iter().flat_map(|n| n.to_le_bytes()[..size].to_vec()).collect())
            }),
            // (an array of structs of whole numbers written in the code, tuples too: each struct's
            // bytes, see `plain_fields`)
            (Ty::Array(element, len), Expr::ArrayLit { elems, repeat: false, .. }) if elems.len() == len && l.plain_fields(&element).is_some() => {
                let fields = l.plain_fields(&element).expect("checked");
                let Ty::Struct(strukt) = &*element else { unreachable!("a struct's fields") };
                let names: Vec<Name> = l.defs.strukt(strukt).map(|d| d.fields.iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
                let size = l.size(&element) as usize;
                let mut bytes = Vec::with_capacity(size * len);
                let mut ok = true;
                for e in elems {
                    let mut one = vec![0u8; size];
                    match e {
                        Expr::StructLit { fields: given, call: false, .. } if given.len() == fields.len() => {
                            for (k, (field, value)) in given.iter().enumerate() {
                                let i = field.as_ref().and_then(|f| names.iter().position(|n| n == f)).unwrap_or(k);
                                match (fields.get(i), number(value)) {
                                    (Some((offset, _, width)), Some(n)) => one[*offset as usize..(*offset + *width) as usize].copy_from_slice(&n.to_le_bytes()[..*width as usize]),
                                    _ => ok = false,
                                }
                            }
                        }
                        _ => ok = false,
                    }
                    bytes.extend(one);
                }
                ok.then_some(bytes)
            }
            (Ty::Array(element, len), Expr::ArrayLit { elems, repeat: false, .. }) if matches!(*element, Ty::Float | Ty::F32 | Ty::I64 | Ty::U64) => {
                let values: Option<Vec<Vec<u8>>> = elems.iter().map(|e| element_bytes(&element, e)).collect();
                values.filter(|v| v.len() <= len).map(|v| v.concat())
            }
            (Ty::Array(element, len), Expr::ArrayLit { elems, repeat: false, .. }) => width(&element).and_then(|size| {
                let values: Option<Vec<i64>> = elems.iter().map(number).collect();
                values.filter(|v| v.len() <= len).map(|v| v.iter().flat_map(|n| n.to_le_bytes()[..size].to_vec()).collect())
            }),
            // (`[0; 48]`: the number in each element)
            (Ty::Array(element, len), Expr::ArrayLit { elems, repeat: true, len: count, .. }) if *count == len && elems.len() == 1 => width(&element).and_then(|size| {
                number(&elems[0]).map(|n| std::iter::repeat_n(n.to_le_bytes()[..size].to_vec(), len).flatten().collect())
            }),
            _ => None,
        };
        if let Some(bytes) = bytes {
            constants.insert(name.clone(), Data::Bytes(bytes));
            continue;
        }
        // (an array of strings written in the code, `["bubble", "heap"]`: their texts' addresses,
        // each held by no one, as a string written in the code always is)
        if let (Ty::Array(element, len), Expr::ArrayLit { elems, repeat: false, .. }) = (types.var(name), value)
            && *element == Ty::Str
            && elems.len() == len
            && elems.iter().all(|e| matches!(e, Expr::Literal(Literal::String(_))))
        {
            // (a short string's value as it is, with no address: see `Data::Addresses`)
            let at = elems
                .iter()
                .map(|e| {
                    let Expr::Literal(Literal::String(text)) = e else { unreachable!() };
                    if let Some(value) = l.short_value(text) {
                        return (Name::default(), value);
                    }
                    l.string_literal(text);
                    (l.texts[text.as_str()].as_str().into(), STR_HEADER as i64)
                })
                .collect();
            constants.insert(name.clone(), Data::Addresses(at));
        }
    }
    // (and those that have theirs already: see `runtime::table`)
    for local in nodes.iter().filter_map(|n| if let IRNode::VarDecl(locals) = n { Some(locals) } else { None }).flatten() {
        if let Some(data) = &local.data {
            constants.insert(local.name, data.clone());
        }
    }
    constants
}

/// Those of the globals `constants` that something may write to after they have their first values: all but the
/// ones only read, an array's elements one by one (or its length). An array whose address gets anywhere counts as written.
fn written_globals(nodes: &[IRNode], constants: &HashMap<Name, Data>, types: &Types) -> HashSet<Name> {
    struct Reads<'a> {
        /// whether each is an array
        globals: &'a HashMap<&'a str, bool>,
        written: HashSet<Name>,
    }
    impl Reads<'_> {
        fn is_array(&self, e: &Expr) -> bool {
            matches!(e, Expr::Variable(v) if self.globals.get(v.as_str()) == Some(&true))
        }
        /// `e` worked out for its value
        fn read(&mut self, e: &Expr) {
            match e {
                Expr::Variable(v) => {
                    if self.is_array(e) {
                        self.written.insert(v.clone());
                    }
                }
                // (`a[i]`)
                Expr::Unary { op: Token::Star, expr } if matches!(&**expr, Expr::Binary { left, op: Token::Plus, .. } if self.is_array(left)) => {
                    let Expr::Binary { right, .. } = &**expr else { unreachable!("matched above") };
                    self.read(right);
                }
                Expr::Unary { op: Token::Ampersand, expr } => self.write(expr),
                Expr::Method { receiver, args, .. } => {
                    self.write(receiver);
                    args.iter().for_each(|a| self.read(a));
                }
                Expr::Call { name, args } if name == "len" && args.len() == 1 && self.is_array(&args[0]) => {}
                _ => super::optimize::children(e).into_iter().for_each(|c| self.read(c)),
            }
        }
        /// What `e` is written to
        fn write(&mut self, e: &Expr) {
            match e {
                Expr::Variable(v) => {
                    if self.globals.contains_key(v.as_str()) {
                        self.written.insert(v.clone());
                    }
                }
                Expr::Unary { expr, .. } | Expr::Field { base: expr, .. } | Expr::Cast { expr, .. } | Expr::At { expr, .. } => self.write(expr),
                Expr::Binary { left, right, .. } => {
                    self.write(left);
                    self.read(right);
                }
                _ => self.read(e),
            }
        }
        fn statements(&mut self, nodes: &[IRNode], first: bool) {
            for n in nodes {
                match n {
                    IRNode::Function { name, body, .. } => self.statements(body, name == GLOBALS_FUNCTION),
                    IRNode::Assign { name, value } => {
                        if !first && self.globals.contains_key(name.as_str()) {
                            self.written.insert(name.clone());
                        }
                        self.read(value);
                    }
                    IRNode::Store { dst, value } => {
                        self.write(dst);
                        self.read(value);
                    }
                    IRNode::Eval(e) | IRNode::Return(Some(e)) => self.read(e),
                    IRNode::Call { args, .. } => args.iter().for_each(|a| self.read(a)),
                    IRNode::Print { args, .. } => args.iter().for_each(|a| if let PrintArg::Expr(e) = a { self.read(e) }),
                    IRNode::If { cond, then_branch, else_branch } => {
                        self.read(cond);
                        self.statements(then_branch, false);
                        else_branch.iter().for_each(|b| self.statements(b, false));
                    }
                    IRNode::Loop { cond, body, step } => {
                        cond.iter().for_each(|c| self.read(c));
                        self.statements(body, false);
                        self.statements(step, false);
                    }
                    IRNode::VarDecl(_) | IRNode::Break(_) | IRNode::Continue(_) | IRNode::Return(None) => {}
                }
            }
        }
    }
    let globals: HashMap<&str, bool> = constants.keys().map(|name| (name.as_str(), matches!(types.var(name), Ty::Array(..)))).collect();
    let found = crate::fast::parts(nodes, |part| {
        let mut reads = Reads { globals: &globals, written: HashSet::default() };
        reads.statements(part, false);
        reads.written
    });
    // (a row of an array of arrays is an address in it)
    let rows = constants.keys().filter(|name| matches!(types.var(name), Ty::Array(element, _) if matches!(*element, Ty::Array(..)))).cloned();
    rows.chain(found.into_iter().flatten()).collect()
}

/// Placeholder `hole` written out again (`{}`, `{:8.2}`, `{:.2f}`).
fn hole_text(hole: &Hole) -> String {
    let mut spec = String::new();
    if let Some(w) = hole.width {
        spec.push_str(&w.to_string());
    }
    if let Some(p) = hole.precision {
        spec.push_str(&format!(".{p}"));
    }
    if let Some(c @ ('f' | 'e' | 'E')) = hole.conversion {
        spec.push(c);
    }
    if spec.is_empty() { "{}".to_string() } else { format!("{{:{spec}}}") }
}
