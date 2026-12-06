//! Differential fuzzing against C.
//!
//! Each seed deterministically generates a random program and writes it out twice, once in
//! Surf and once in C. The C program is compiled and run once, the Surf program once per
//! backend (MASM, NASM, FASM), and every output must be identical to C's.
//!
//! A program has:
//! - leaf helpers: loops, locals and early `return`s, or bounded recursion
//! - mid helpers that may call the leaf helpers (call depth is capped so programs stay fast)
//! - `main` with int variables, an optional array (`arr[i]` and `*(arr + i)`; from `malloc`, or
//!   a fixed-size one in C's, Rust's or Go's style, its indexes checked while running), nested
//!   `if`s and loops, assignments, compound assignments, `++`/`--`, array stores and `print`s
//! - every operator: arithmetic, comparisons (also chained, Python-style: C gets them as `&&`s),
//!   `&&`/`||` and Python's `and`/`or`/`not`, `& | ^ << >>`, `! ~ -`, `?:`, `true`/`True`
//! - loops in every style Surf accepts: C `for (;;)`, Rust `a..b`/`a..=b`/`.rev()`/
//!   `.step_by()`, Python `range()`/`reversed()`, `while`, Go `for cond`, `loop`, `do ... while`;
//!   `break`/`continue`, sometimes to an outer labelled loop (`'L3:` or `L3:`; `goto` in C)
//! - block-local `let`s, some hiding an outer variable of the same name
//! - sometimes a struct `Pair`, declared in C's, Rust's or TypeScript's style or as a `class`:
//!   two of them in `main`, made in every style, with fields read and written (also through a
//!   pointer), copied, compared, printed, passed to and returned from functions and changed by a
//!   method; C gets the same struct and functions taking pointers for the methods
//!
//! Helpers have no side effects, so C's unspecified argument order and its short-circuiting
//! `&&`/`||` can't change the output. Expressions are fully parenthesised (precedence is
//! covered by `tests/cases/`). Divisors are always 1..=16 (no division by zero, no
//! INT_MIN / -1), array indexes are masked to the array size, and the C side is compiled with
//! -fwrapv so overflow wraps like x86.
//!
//! Environment:
//!   SURF_FUZZ_SEED=<n>    run only this seed (to reproduce a failure)
//!   SURF_FUZZ_COUNT=<n>   number of seeds to run (default 60)
//!   SURF_FUZZ_START=<n>   first seed (default 1)
//! Sources of failing programs are kept under target/tmp/fuzz/<seed>/.

mod common;

use std::fmt::Write as _;

const DEFAULT_COUNT: u64 = 60;

#[test]
fn surf_matches_c_on_random_programs() {
    let env = |key: &str| {
        std::env::var(key).ok().map(|v| v.parse::<u64>().unwrap_or_else(|_| panic!("{key} must be a number")))
    };
    let seeds: Vec<u64> = match env("SURF_FUZZ_SEED") {
        Some(seed) => vec![seed],
        None => {
            let start = env("SURF_FUZZ_START").unwrap_or(1);
            (start..start + env("SURF_FUZZ_COUNT").unwrap_or(DEFAULT_COUNT)).collect()
        }
    };

    let failures: Vec<String> = common::parallel_map(&seeds, |&seed| check_seed(seed))
        .into_iter()
        .flatten()
        .collect();
    println!("{} random programs, {} failures", seeds.len(), failures.len());

    if !failures.is_empty() {
        panic!(
            "{} of {} random programs diverge from C:\n\n{}\n\nreproduce one with: SURF_FUZZ_SEED=<seed> cargo test --test fuzz\n",
            failures.len(),
            seeds.len(),
            failures.join("\n\n")
        );
    }
}

fn check_seed(seed: u64) -> Option<String> {
    let program = Generator::new(seed).program();
    let name = format!("fuzz/{seed}");

    let expected = match common::run_c(&name, &program.c) {
        Ok(out) => out,
        Err(e) => return Some(format!("[seed {seed}] generated C program failed (generator bug?):\n{e}")),
    };
    let mut problems = Vec::new();
    for config in common::every_level() {
        let label = config.label();
        match common::run_surf(&name, &program.surf, config) {
            Ok(actual) if actual == expected => {}
            Ok(actual) => problems.push(format!("{label}: {}", common::diff_report(&expected, &actual))),
            Err(e) => problems.push(format!("{label}: {e}")),
        }
    }
    // keep the Surf source next to the C one for inspection
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(&name);
    let _ = std::fs::write(dir.join("prog.sf"), &program.surf);
    if problems.is_empty() {
        return None;
    }
    Some(format!("[seed {seed}] {}\n  sources: {}", problems.join("\n"), dir.display()))
}

struct Program {
    surf: String,
    c: String,
}

/// SplitMix64: tiny, deterministic and good enough for test generation.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

const ARITH: &[&str] = &["+", "-", "*", "div", "~/", "%"];
const ARITH_NO_DIV: &[&str] = &["+", "-", "*"];

/// The C side's start: headers, and repr(), Python's text for a double (Surf's `{}`): the fewest
/// digits that read back as the same number, plain for powers of ten -4 to 15.
const C_PRELUDE: &str = include_str!("fuzz_prelude.c");
const COMPARE: &[&str] = &["<", "<=", ">", ">=", "==", "!="];
const LOGIC: &[&str] = &["&&", "||", "and", "or"];
const BITS: &[&str] = &["&", "|", "^", "<<", ">>"];

/// Length of `main`'s heap array; indexes are masked with `& (ARRAY_LEN - 1)`.
const ARRAY_LEN: usize = 8;

/// What an expression may contain.
#[derive(Clone, Copy)]
struct Opts {
    calls: bool,
    division: bool,
    array: bool,
    /// the structs `s` and `t` (in `main`) and their functions
    pair: bool,
}

#[derive(Clone)]
struct Func {
    name: String,
    arity: usize,
    /// first argument is the recursion depth and gets masked to 0..=7
    recursive: bool,
}

/// The function currently being generated.
struct Scope {
    /// assignable int variables
    vars: Vec<String>,
    /// variables that can be read but not assigned (loop variables and counters)
    reads: Vec<String>,
    /// variables declared in the current block (a block can't declare a name twice)
    declared_here: Vec<String>,
    /// loop counters `i0..` used so far; declared up front
    counters: usize,
    /// helpers are pure (no print, no array) and may `return` early
    helper: bool,
    opts: Opts,
    /// the loops around the current statement, innermost last
    loops: Vec<LoopCtx>,
}

impl Scope {
    fn new(vars: Vec<String>, helper: bool, opts: Opts) -> Scope {
        Scope { vars, reads: Vec::new(), declared_here: Vec::new(), counters: 0, helper, opts, loops: Vec::new() }
    }

    /// Everything an expression may read.
    fn readable(&self) -> Vec<String> {
        self.vars.iter().chain(&self.reads).cloned().collect()
    }
}

struct LoopCtx {
    /// `L<id>`: Surf's label, and the prefix of C's `goto` targets `L<id>_next`/`L<id>_end`
    label: Option<String>,
    /// `continue` is safe: the loop's step isn't in its body (`for` loops)
    continue_ok: bool,
}

struct Generator {
    rng: Rng,
    /// numbers loops and block-local variables, so their names are unique in the program
    ids: usize,
    /// functions the code being generated may call
    callable: Vec<Func>,
    /// the program has the struct `Pair` (see `pair_struct`)
    pair: bool,
    surf: String,
    c: String,
}

impl Generator {
    fn new(seed: u64) -> Self {
        Generator { rng: Rng(seed), ids: 0, callable: Vec::new(), pair: false, surf: String::new(), c: String::new() }
    }

    fn program(mut self) -> Program {
        self.c.push_str(C_PRELUDE);
        if self.rng.chance(50) {
            self.pair_struct();
        }

        // leaf helpers call nothing; mid helpers call only leaves: call depth stays bounded
        let mut leaves = Vec::new();
        for k in 0..self.rng.below(3) {
            leaves.push(if self.rng.chance(35) {
                self.recursive_helper(format!("r{k}"))
            } else {
                self.helper(format!("f{k}"), false)
            });
        }
        self.callable = leaves.clone();
        let mut mids = Vec::new();
        for k in 0..self.rng.below(3) {
            mids.push(self.helper(format!("g{k}"), true));
        }
        self.callable = leaves.into_iter().chain(mids).collect();

        self.main();
        Program { surf: self.surf, c: self.c }
    }

    /// The struct `Pair { a, b }`, declared in one of Surf's styles, with functions making one,
    /// taking a copy, and methods reading and changing one (in C, functions taking a pointer).
    fn pair_struct(&mut self) {
        self.pair = true;
        let receiver = *self.rng.pick(&["&self", "self", "&mut self"]);
        let rust_methods = format!(
            "impl Pair {{
    fn total({receiver}) -> int {{
        return self.a + self.b;
    }}
    fn bump(&mut self, k: int) {{
        self.a += k;
        self.b -= k;
    }}
}}"
        );
        // the struct with its methods: declared in one of the ways structs are, with the methods in
        // `impl`, or as a whole class (C++, Java, TypeScript, Python) whose methods use the
        // fields by name alone or through `this`/`self`
        let declaration = match self.rng.below(11) {
            0 => format!("struct Pair {{ a: int, b: int }}\n\n{rust_methods}"),
            1 => format!("struct Pair {{ int a; int b; }};\n\n{rust_methods}"),
            2 => format!("type Pair = {{ a: int; b: int }};\n\n{rust_methods}"),
            3 => format!("class Pair {{ a: int; b: int; }}\n\n{rust_methods}"),
            4 => format!("typedef struct {{ int a, b; }} Pair;\n\n{rust_methods}"),
            5 => format!("struct Pair {{ i32 a, b; }}\n\n{rust_methods}"),
            // a class made from another: it has that one's field first
            6 => format!("class PairBase {{ a: int; }}\n\nclass Pair extends PairBase {{ b: int; }}\n\n{rust_methods}"),
            7 => "class Pair {
public:
    int a, b;
    int total() const { return a + b; }
    void bump(int k) {
        a += k;
        b -= k;
    }
};"
            .to_string(),
            8 => "class Pair {
    public int a;
    public int b;
    public int total() { return this.a + b; }
    public void bump(int k) { a += k; this.b -= k; }
}"
            .to_string(),
            9 => "class Pair {
    a: int;
    b: int;
    total(): int { return this.a + this.b; }
    bump(k: int) {
        this.a += k;
        this.b -= k;
    }
}"
            .to_string(),
            _ => "class Pair:
    a: int
    b: int

    def total(self):
        return self.a + self.b

    def bump(self, k):
        self.a += k
        self.b -= k"
                .to_string(),
        };
        let made = *self.rng.pick(&["Pair { a: x, b: y }", "Pair(x, y)", "{x, y}", "{ a: x, b: y }", "Pair(b=y, a=x)", "(Pair){ .a = x, .b = y }"]);
        let _ = writeln!(
            self.surf,
            "{declaration}

fn make(x: int, y: int) -> Pair {{
    return {made};
}}

fn mix(p: Pair, k: int) -> int {{
    p.a += k;
    p.b = p.b * 2;
    return p.a - p.b;
}}
"
        );
        self.c.push_str(
            "typedef struct { int a, b; } Pair;

Pair make(int x, int y) {
    Pair p = {x, y};
    return p;
}

int mix(Pair p, int k) {
    p.a += k;
    p.b = p.b * 2;
    return p.a - p.b;
}

int total(Pair *self) {
    return self->a + self->b;
}

void bump(Pair *self, int k) {
    self->a += k;
    self->b -= k;
}

",
        );
    }

    /// A `Pair` statement in `main` (see `pair_struct`).
    fn pair_statement(&mut self, reads: &[String], out: &mut Body, indent: usize, opts: Opts) {
        let (x, y) = (*self.rng.pick(&["s", "t"]), *self.rng.pick(&["s", "t"]));
        let (field, other) = (*self.rng.pick(&["a", "b"]), *self.rng.pick(&["a", "b"]));
        let e = self.expr(reads, 2, opts);
        let f = self.expr(reads, 2, opts);
        let (sf, c) = match self.rng.below(11) {
            0 => (format!("{x}.{field} = {};", e.sf), format!("{x}.{field} = {};", e.c)),
            1 => {
                let op = *self.rng.pick(&["+=", "-=", "^=", "*="]);
                (format!("{x}.{field} {op} {};", e.sf), format!("{x}.{field} {op} {};", e.c))
            }
            2 => (format!("{x} = {y};"), format!("{x} = {y};")),
            3 => (format!("{x} = make({}, {});", e.sf, f.sf), format!("{x} = make({}, {});", e.c, f.c)),
            4 => (format!("{x}.bump({});", e.sf), format!("bump(&{x}, {});", e.c)),
            5 => (format!("print({x});"), format!("printf(\"Pair {{ a: %d, b: %d }}\\n\", {x}.a, {x}.b);")),
            6 => (
                format!("print(\"{{}} and {{:?}}\", {x}, {y});"),
                format!("printf(\"Pair {{ a: %d, b: %d }} and Pair {{ a: %d, b: %d }}\\n\", {x}.a, {x}.b, {y}.a, {y}.b);"),
            ),
            7 => (
                format!("print(\"%d %d\\n\", {x} == {y}, {x} != {y});"),
                format!("printf(\"%d %d\\n\", {x}.a == {y}.a && {x}.b == {y}.b, !({x}.a == {y}.a && {x}.b == {y}.b));"),
            ),
            8 => (format!("{x}.{field}++;"), format!("{x}.{field}++;")),
            9 => (format!("(&{x})->{other} = {};", e.sf), format!("(&{x})->{other} = {};", e.c)),
            _ => {
                let sf = match self.rng.below(4) {
                    0 => format!("{x} = Pair {{ a: {}, b: {} }};", e.sf, f.sf),
                    1 => format!("{x} = Pair({}, {});", e.sf, f.sf),
                    2 => format!("{x} = {{ b: {}, a: {} }};", f.sf, e.sf),
                    _ => format!("{x} = (Pair){{ {}, {} }};", e.sf, f.sf),
                };
                (sf, format!("{x} = (Pair){{ {}, {} }};", e.c, f.c))
            }
        };
        out.line(indent, &sf, &c);
    }

    /// A pure helper with locals, loops and early returns.
    fn helper(&mut self, name: String, may_call: bool) -> Func {
        let arity = 1 + self.rng.below(3) as usize;
        let params: Vec<String> = (0..arity).map(|i| format!("p{i}")).collect();
        let opts = Opts { calls: may_call, division: true, array: false, pair: false };

        // locals start from the params only (C forbids using a later local in an initialiser)
        let mut decls = Vec::new();
        for i in 0..self.rng.below(3) {
            let param = self.rng.pick(&params).clone();
            let init = self.expr(&params, 2, opts).map(|e| format!("({param} + {e})"));
            decls.push((format!("l{i}"), init));
        }

        let mut vars = params.clone();
        vars.extend(decls.iter().map(|(name, _)| name.clone()));
        let mut scope = Scope::new(vars, true, opts);
        let mut body = Body::default();
        let count = 1 + self.rng.below(5);
        self.block(&mut scope, &mut body, 1, 2, count);
        let ret = self.root_expr(&scope.vars, 3, opts);
        body.line(1, &format!("return {};", ret.sf), &format!("return {};", ret.c));

        for i in 0..scope.counters {
            decls.push((format!("i{i}"), Code::same("0")));
        }
        let c_params: Vec<String> = params.iter().map(|p| format!("int {p}")).collect();
        let header = self.int_function_header(&name, &params);
        self.function(&header, &format!("int {name}({}) {{", c_params.join(", ")), &decls, &body);
        Func { name, arity, recursive: false }
    }

    /// `name(n, a)` recurses n times (callers mask n to 0..=7).
    fn recursive_helper(&mut self, name: String) -> Func {
        let opts = Opts { calls: false, division: true, array: false, pair: false };
        let base = self.expr(&["a".to_string()], 2, opts);
        let step = self.expr(&["n".to_string(), "a".to_string()], 2, opts);
        let combine = self.expr(&["n".to_string(), "a".to_string(), "t".to_string()], 2, opts);

        let mut body = Body::default();
        body.line(1, "if (n <= 0) {", "if (n <= 0) {");
        body.line(2, &format!("return {};", base.sf), &format!("return {};", base.c));
        body.line(1, "}", "}");
        body.line(1, &format!("t = {};", step.sf), &format!("t = {};", step.c));
        body.line(
            1,
            &format!("return ({} + {name}((n - 1), t));", combine.sf),
            &format!("return ({} + {name}((n - 1), t));", combine.c),
        );

        let header = self.int_function_header(&name, &["n".to_string(), "a".to_string()]);
        self.function(&header, &format!("int {name}(int n, int a) {{"), &[("t".to_string(), Code::same("0"))], &body);
        Func { name, arity: 2, recursive: true }
    }

    fn main(&mut self) {
        let vars: Vec<String> = (0..2 + self.rng.below(4)).map(|i| format!("v{i}")).collect();
        let mut decls = Vec::new();
        for v in &vars {
            // half literal, half literal-only expression (exercises `let` constant folding)
            let init = if self.rng.chance(50) { Code::same(&self.literal()) } else { self.const_expr(2) };
            decls.push((v.clone(), init));
        }

        let array = self.rng.chance(60);
        // half the time a fixed-size array (its indexes checked while running) instead of `malloc`'s
        let fixed = array && self.rng.chance(50);
        let opts = Opts { calls: true, division: true, array, pair: self.pair };
        let mut scope = Scope::new(vars, false, opts);
        let mut body = Body::default();
        if array {
            for i in 0..ARRAY_LEN {
                let s = format!("arr[{i}] = {};", self.literal());
                body.line(1, &s, &s);
            }
        }
        if self.pair {
            for name in ["s", "t"] {
                let (a, b) = (self.literal(), self.literal());
                let sf = match self.rng.below(5) {
                    0 => format!("let {name} = Pair {{ a: {a}, b: {b} }};"),
                    1 => format!("Pair {name} = {{{a}, {b}}};"),
                    2 => format!("let {name}: Pair = {{ a: {a}, b: {b} }};"),
                    3 => format!("let {name} = Pair({a}, {b});"),
                    _ => format!("auto {name} = make({a}, {b});"),
                };
                body.line(1, &sf, &format!("Pair {name} = {{{a}, {b}}};"));
            }
        }
        let count = 4 + self.rng.below(8);
        self.block(&mut scope, &mut body, 1, 2, count);
        if array && !fixed {
            body.line(1, "free(arr);", "free(arr);");
        }

        for i in 0..scope.counters {
            decls.push((format!("i{i}"), Code::same("0")));
        }
        let mut header_sf = String::from(if self.rng.chance(70) { "fn main() {" } else { "void main() {" });
        let mut header_c = String::from("int main(void) {");
        if fixed {
            let n = ARRAY_LEN;
            let arr = self.rng.pick(&[format!("int arr[{n}];"), format!("let arr: [int; {n}];"), format!("var arr [{n}]int;"), format!("let arr = [0; {n}];")]).clone();
            header_sf.push_str(&format!("\n    {arr}"));
            header_c.push_str(&format!("\n    int arr[{n}];"));
        } else if array {
            let alloc = format!("malloc({ARRAY_LEN} * sizeof(int));");
            let arr = *self.rng.pick(&["let arr", "let arr: *int", "int* arr", "int *arr", "auto arr", "arr: *int", "let arr: *_", "let arr: i32*"]);
            header_sf.push_str(&format!("\n    {arr} = {alloc}"));
            header_c.push_str(&format!("\n    int *arr = {alloc}"));
        }
        body.line(1, "", "return 0;");
        self.function(&header_sf, &header_c, &decls, &body);
    }

    /// Emit a function: header line, `let`/`int` declarations, then the body.
    fn function(&mut self, header_sf: &str, header_c: &str, decls: &[(String, Code)], body: &Body) {
        let _ = writeln!(self.surf, "{header_sf}");
        let _ = writeln!(self.c, "{header_c}");
        for (name, init) in decls {
            let declaration = self.declaration(name, &init.sf);
            let _ = writeln!(self.surf, "    {declaration}");
            let _ = writeln!(self.c, "    int {name} = {};", init.c);
        }
        self.surf.push_str(&body.surf);
        self.c.push_str(&body.c);
        self.surf.push_str("}\n\n");
        self.c.push_str("}\n\n");
    }

    /// Declare int variable `name`, set to `init`, in one of the ways Surf allows: `let`, `auto`
    /// (C++), `mut` (Rust), `dim` (Visual Basic), or with the type written C, Rust or Python style.
    fn declaration(&mut self, name: &str, init: &str) -> String {
        match self.rng.below(14) {
            0..=2 => format!("let {name} = {init};"),
            3 => format!("let {name}: int = {init};"),
            4 => format!("let {name}: i32 = {init};"),
            5 => format!("int {name} = {init};"),
            6 => format!("let int {name} = {init};"),
            7 => format!("auto {name} = {init};"),
            8 => format!("let auto {name} = {init};"),
            9 => format!("mut {name} = {init};"),
            10 => format!("let mut {name}: int = {init};"),
            11 => format!("dim {name} = {init};"),
            12 => format!("Dim {name} As Integer = {init}"),
            _ => format!("{name}: int = {init};"),
        }
    }

    /// Declare read-only int `name`, set to `init`, in one of the ways Surf allows.
    fn constant(&mut self, name: &str, init: &str) -> String {
        match self.rng.below(10) {
            0 => format!("const {name} = {init};"),
            1 => format!("let const {name} = {init};"),
            2 => format!("let {name}: const = {init};"),
            3 => format!("let {name} = {init} as const;"),
            4 => format!("enum {name} = {init};"),
            5 => format!("imut {name} = {init};"),
            6 => format!("const {name}: int = {init};"),
            7 => format!("const int {name} = {init};"),
            8 => format!("let {name}: const i32 = {init};"),
            _ => format!("{name}: const = {init};"),
        }
    }

    /// The first line of a function returning an int, with its parameters' types written or not:
    /// `fn f(a, b: int) -> int {`, `int f(int a, b) {`, ...
    fn int_function_header(&mut self, name: &str, params: &[String]) -> String {
        let params: Vec<String> = params
            .iter()
            .map(|p| match self.rng.below(4) {
                0 => p.clone(),
                1 => format!("{p}: int"),
                2 => format!("int {p}"),
                _ => format!("{p}: i32"),
            })
            .collect();
        let params = params.join(", ");
        match self.rng.below(4) {
            0 | 1 => format!("fn {name}({params}) -> int {{"),
            2 => format!("int {name}({params}) {{"),
            _ => format!("fn {name}({params}) -> i32 {{"),
        }
    }

    fn block(&mut self, scope: &mut Scope, out: &mut Body, indent: usize, depth: u32, count: u64) {
        // variables declared in the block end with it
        let (vars, reads, declared) = (scope.vars.len(), scope.reads.len(), std::mem::take(&mut scope.declared_here));
        for _ in 0..count {
            self.statement(scope, out, indent, depth);
        }
        scope.vars.truncate(vars);
        scope.reads.truncate(reads);
        scope.declared_here = declared;
    }

    fn statement(&mut self, scope: &mut Scope, out: &mut Body, indent: usize, depth: u32) {
        let opts = scope.opts;
        let reads = scope.readable();
        match self.rng.below(100) {
            44..=49 if !scope.loops.is_empty() => self.break_or_continue(scope, out, indent),
            50..=53 if indent > 1 => {
                // a block-local variable, sometimes hiding an outer one with the same name; its
                // initial value doesn't read that name (C would read the new, uninitialised one)
                let hide = self.rng.chance(50) && !scope.vars.is_empty();
                let mut name = if hide { self.rng.pick(&scope.vars).clone() } else { String::new() };
                if name.is_empty() || scope.declared_here.contains(&name) {
                    self.ids += 1;
                    name = format!("w{}", self.ids);
                }
                let others: Vec<String> = reads.iter().filter(|v| **v != name).cloned().collect();
                let init = self.expr(&others, 2, opts);
                scope.declared_here.push(name.clone());
                if !hide && self.rng.chance(35) {
                    // a read-only one, which is only ever read
                    let constant = self.constant(&name, &init.sf);
                    out.line(indent, &constant, &format!("const int {name} = {};", init.c));
                    scope.reads.push(name);
                } else {
                    let declaration = self.declaration(&name, &init.sf);
                    out.line(indent, &declaration, &format!("int {name} = {};", init.c));
                    if !scope.vars.contains(&name) {
                        scope.vars.push(name);
                    }
                }
            }
            0..=27 if !scope.helper => {
                let e = self.root_expr(&reads, 3, opts);
                out.line(indent, &format!("print(\"%d\\n\", {});", e.sf), &format!("printf(\"%d\\n\", {});", e.c));
            }
            // a float, shown as Python shows it (the C side's repr() works it out the same way,
            // with the C library's exact printf and strtod)
            28..=31 if !scope.helper => {
                let a = self.expr(&reads, 2, opts);
                let b = self.expr(&reads, 2, opts).map(safe_divisor);
                let (sf, c) = match self.rng.below(4) {
                    0 => (format!("{} / {}", a.sf, b.sf), format!("(double)({}) / {}", a.c, b.c)),
                    1 => (format!("{} * 0.5 - 0.25", a.sf), format!("({}) * 0.5 - 0.25", a.c)),
                    2 => (format!("sqrt(fabs(float({})))", a.sf), format!("sqrt(fabs((double)({})))", a.c)),
                    _ => (format!("({} + 0.1) * {}", a.sf, b.sf), format!("((double)({}) + 0.1) * {}", a.c, b.c)),
                };
                out.line(indent, &format!("print(\"{{}}\", {sf});"), &format!("printf(\"%s\\n\", repr({c}));"));
            }
            32..=35 if !scope.helper => {
                let (a, b) = (self.root_expr(&reads, 2, opts), self.expr(&reads, 2, opts));
                out.line(
                    indent,
                    &format!("print(\"%d %d\\n\", {}, {});", a.sf, b.sf),
                    &format!("printf(\"%d %d\\n\", {}, {});", a.c, b.c),
                );
            }
            36..=43 if opts.array => {
                // the index may call and divide: the value waits on the stack meanwhile
                let index_opts = Opts { calls: true, division: true, array: true, pair: false };
                let index = self.expr(&reads, 2, index_opts).map(|e| format!("({e} & {})", ARRAY_LEN - 1));
                let value = self.expr(&reads, 3, opts);
                let s = if self.rng.chance(50) {
                    Code { sf: format!("arr[{}] = {};", index.sf, value.sf), c: format!("arr[{}] = {};", index.c, value.c) }
                } else {
                    Code { sf: format!("*(arr + {}) = {};", index.sf, value.sf), c: format!("*(arr + {}) = {};", index.c, value.c) }
                };
                out.line(indent, &s.sf, &s.c);
            }
            70..=78 if depth > 0 => {
                let cond = self.expr(&reads, 2, opts);
                out.line(indent, &format!("if ({}) {{", cond.sf), &format!("if ({}) {{", cond.c));
                let n = 1 + self.rng.below(3);
                self.block(scope, out, indent + 1, depth - 1, n);
                if self.rng.chance(50) {
                    out.line(indent, "} else {", "} else {");
                    let n = 1 + self.rng.below(3);
                    self.block(scope, out, indent + 1, depth - 1, n);
                }
                out.line(indent, "}", "}");
            }
            79..=88 if depth > 0 => self.loop_statement(scope, out, indent, depth),
            89..=95 if opts.pair && !scope.helper => self.pair_statement(&reads, out, indent, opts),
            89..=99 if scope.helper => {
                // early return, possibly from inside a loop
                let cond = self.expr(&reads, 2, opts);
                let value = self.expr(&reads, 2, opts);
                out.line(indent, &format!("if ({}) {{", cond.sf), &format!("if ({}) {{", cond.c));
                out.line(indent + 1, &format!("return {};", value.sf), &format!("return {};", value.c));
                out.line(indent, "}", "}");
            }
            60..=62 => {
                let v = self.rng.pick(&scope.vars).clone();
                let s = match self.rng.below(4) {
                    0 => format!("{v}++;"),
                    1 => format!("{v}--;"),
                    2 => format!("++{v};"),
                    _ => format!("--{v};"),
                };
                out.line(indent, &s, &s);
            }
            63..=69 => {
                let v = self.rng.pick(&scope.vars).clone();
                let op = *self.rng.pick(&["+=", "-=", "*=", "div=", "~/=", "%=", "&=", "|=", "^=", "<<=", ">>="]);
                let e = self.expr(&reads, 2, opts);
                let rhs = match op {
                    "div=" | "~/=" | "%=" => e.map(safe_divisor),
                    "<<=" | ">>=" => e.map(|e| format!("({e} & 31)")),
                    _ => e,
                };
                // integer division: `div` (Pascal) or `~/` (Dart); `/` divides exactly
                let c_op = if op == "div=" || op == "~/=" { "/=" } else { op };
                out.line(indent, &format!("{v} {op} {};", rhs.sf), &format!("{v} {c_op} {};", rhs.c));
            }
            _ => {
                let v = self.rng.pick(&scope.vars).clone();
                let e = self.expr(&reads, 3, opts);
                out.line(indent, &format!("{v} = {};", e.sf), &format!("{v} = {};", e.c));
            }
        }
    }

    /// A loop in one of Surf's styles, with the same loop in C. It runs a bounded number of
    /// times: the body never assigns the loop variable or counter.
    fn loop_statement(&mut self, scope: &mut Scope, out: &mut Body, indent: usize, depth: u32) {
        self.ids += 1;
        let id = self.ids;
        let label = self.rng.chance(50).then(|| format!("L{id}"));
        let prefix = match &label {
            Some(l) if self.rng.chance(50) => format!("'{l}: "),
            Some(l) => format!("{l}: "),
            None => String::new(),
        };
        let reads = scope.readable();
        let opts = Opts { calls: false, division: false, array: false, pair: false };

        let form = self.rng.below(12);
        if form < 8 {
            // a `for` loop over a range; C works the bounds out first, as Surf does
            let k = format!("k{id}");
            let (lo, hi) = if self.rng.chance(50) {
                let lo = self.rng.range(-3, 3);
                (Code::same(&lo.to_string()), Code::same(&(lo + self.rng.range(0, 4)).to_string()))
            } else {
                (
                    self.expr(&reads, 1, opts).map(|e| format!("(({e} & 3) - 2)")),
                    self.expr(&reads, 1, opts).map(|e| format!("(({e} & 7) - 2)")),
                )
            };
            let (lo_sf, hi_sf) = (&lo.sf, &hi.sf);
            let s = 1 + self.rng.below(3);
            let up = format!("for (int {k} = lo{id}; {k} < hi{id}; {k}++) {{");
            let down = format!("for (int {k} = hi{id} - 1; {k} >= lo{id}; {k}--) {{");
            let (surf, c) = match form {
                0 => (format!("for (let {k} = lo{id}; {k} < hi{id}; {k}++) {{"), up.clone()),
                1 => (format!("for {k} in {lo_sf}..{hi_sf} {{"), up.clone()),
                2 => (format!("for {k} in {lo_sf}..={hi_sf} {{"), format!("for (int {k} = lo{id}; {k} <= hi{id}; {k}++) {{")),
                3 => (format!("for {k} in ({lo_sf}..{hi_sf}).rev() {{"), down.clone()),
                4 => (format!("for {k} in range({lo_sf}, {hi_sf}) {{"), up.clone()),
                5 => (format!("for {k} in range({hi_sf}, {lo_sf}, -{s}) {{"), format!("for (int {k} = hi{id}; {k} > lo{id}; {k} -= {s}) {{")),
                6 => (format!("for {k} in ({lo_sf}..{hi_sf}).step_by({s}) {{"), format!("for (int {k} = lo{id}; {k} < hi{id}; {k} += {s}) {{")),
                _ => (format!("for {k} in reversed(range({lo_sf}, {hi_sf})) {{"), down.clone()),
            };
            if form == 0 {
                // a C-style loop reads its bounds every round in both languages: keep them in variables
                out.line(indent, &format!("let lo{id} = {};", lo.sf), &format!("int lo{id} = {};", lo.c));
                out.line(indent, &format!("let hi{id} = {};", hi.sf), &format!("int hi{id} = {};", hi.c));
                out.line(indent, "", "{");
            } else {
                out.line(indent, "", "{");
                out.line(indent, "", &format!("int lo{id} = {}, hi{id} = {};", lo.c, hi.c));
            }
            out.line(indent, &format!("{prefix}{surf}"), &c);
            scope.reads.push(k);
            self.loop_body(scope, out, indent, depth, label.clone(), true);
            scope.reads.pop();
            out.line(indent, "}", "}");
            out.line(indent, "", "}");
        } else {
            // a counted loop whose counter is stepped in the body: `continue` would skip the step
            let i = format!("i{}", scope.counters);
            scope.counters += 1;
            let times = 1 + self.rng.below(4);
            let init = format!("{i} = 0;");
            out.line(indent, &init, &init);
            let step = if self.rng.chance(50) { format!("{i}++;") } else { format!("{i} += 1;") };
            scope.reads.push(i.clone());
            match form {
                8 => {
                    let head = format!("while ({i} < {times}) {{");
                    out.line(indent, &format!("{prefix}{head}"), &head);
                    self.loop_body(scope, out, indent, depth, label.clone(), false);
                    out.line(indent + 1, &step, &step);
                    out.line(indent, "}", "}");
                }
                9 => {
                    out.line(indent, &format!("{prefix}for {i} < {times} {{"), &format!("while ({i} < {times}) {{"));
                    self.loop_body(scope, out, indent, depth, label.clone(), false);
                    out.line(indent + 1, &step, &step);
                    out.line(indent, "}", "}");
                }
                10 => {
                    out.line(indent, &format!("{prefix}loop {{"), "for (;;) {");
                    out.line(indent + 1, &format!("if ({i} >= {times}) {{ break; }}"), &format!("if ({i} >= {times}) break;"));
                    self.loop_body(scope, out, indent, depth, label.clone(), false);
                    out.line(indent + 1, &step, &step);
                    out.line(indent, "}", "}");
                }
                _ => {
                    out.line(indent, &format!("{prefix}do {{"), "do {");
                    self.loop_body(scope, out, indent, depth, label.clone(), false);
                    out.line(indent + 1, &step, &step);
                    let tail = format!("}} while ({i} < {times});");
                    out.line(indent, &tail, &tail);
                }
            }
            scope.reads.pop();
        }
        if let Some(l) = &label {
            out.line(indent, "", &format!("{l}_end:;"));
        }
    }

    /// A loop's body; C gets the target of `continue L<id>` at its end.
    fn loop_body(&mut self, scope: &mut Scope, out: &mut Body, indent: usize, depth: u32, label: Option<String>, continue_ok: bool) {
        scope.loops.push(LoopCtx { label: label.clone(), continue_ok });
        let n = 1 + self.rng.below(3);
        self.block(scope, out, indent + 1, depth - 1, n);
        // nested loops, so `break`/`continue` can target an outer, labelled one
        if depth >= 2 && self.rng.chance(40) {
            self.loop_statement(scope, out, indent + 1, depth - 1);
        }
        if self.rng.chance(40) {
            self.break_or_continue(scope, out, indent + 1);
        }
        scope.loops.pop();
        if let (Some(l), true) = (&label, continue_ok) {
            out.line(indent + 1, "", &format!("{l}_next:;"));
        }
    }

    /// `if (cond) { break; }` or `continue`, for the innermost loop or a labelled outer one.
    fn break_or_continue(&mut self, scope: &mut Scope, out: &mut Body, indent: usize) {
        let reads = scope.readable();
        let cond = self.expr(&reads, 2, Opts { calls: false, division: false, array: false, pair: false });
        let labelled: Vec<usize> = (0..scope.loops.len()).filter(|&i| scope.loops[i].label.is_some()).collect();
        let innermost = scope.loops.len() - 1;
        let target = if !labelled.is_empty() && self.rng.chance(60) { *self.rng.pick(&labelled) } else { innermost };
        let is_continue = scope.loops[target].continue_ok && self.rng.chance(40);
        let word = if is_continue { "continue" } else { "break" };
        let (surf, c) = match &scope.loops[target].label {
            Some(l) if target != innermost || self.rng.chance(50) => {
                let quote = if self.rng.chance(50) { "'" } else { "" };
                let c = if target == innermost { format!("{word};") } else { format!("goto {l}_{};", if is_continue { "next" } else { "end" }) };
                (format!("{word} {quote}{l};"), c)
            }
            _ => (format!("{word};"), format!("{word};")),
        };
        out.line(indent, &format!("if ({}) {{", cond.sf), &format!("if ({}) {{", cond.c));
        out.line(indent + 1, &surf, &c);
        out.line(indent, "}", "}");
    }

    /// An expression with at least one operator at the top (worth printing).
    fn root_expr(&mut self, vars: &[String], depth: u32, opts: Opts) -> Code {
        match self.rng.below(5) {
            0 => self.binary(ARITH, vars, depth, opts),
            1 => self.binary(COMPARE, vars, depth, opts),
            2 => self.binary(LOGIC, vars, depth, opts),
            3 => self.binary(BITS, vars, depth, opts),
            _ => self.chain(vars, depth, opts),
        }
    }

    /// A random int expression, fully parenthesised.
    fn expr(&mut self, vars: &[String], depth: u32, opts: Opts) -> Code {
        if depth == 0 || self.rng.chance(20) {
            return self.leaf(vars, depth, opts);
        }
        match self.rng.below(20) {
            // a byte, in every spelling; in arithmetic it's an int again, as in C
            18 => {
                let x = self.expr(vars, depth - 1, opts);
                let (sf_type, c_type) = *self.rng.pick(&[("u8", "unsigned char"), ("byte", "unsigned char"), ("i8", "signed char"), ("sbyte", "signed char")]);
                let sf = match self.rng.below(3) {
                    0 => format!("({} as {sf_type})", x.sf),
                    1 => format!("(({sf_type}){})", x.sf),
                    _ => format!("{sf_type}({})", x.sf),
                };
                Code { sf, c: format!("(({c_type})({}))", x.c) }
            }
            // a character made from a number and back: 'a' + n is a character n letters on
            19 => {
                let x = self.expr(vars, depth - 1, opts);
                match self.rng.below(3) {
                    0 => Code { sf: format!("ord(chr({} & 65535))", x.sf), c: format!("({} & 65535)", x.c) },
                    1 => Code { sf: format!("(('a' + ({} & 15)) - 'a')", x.sf), c: format!("({} & 15)", x.c) },
                    _ => Code { sf: format!("((({} & 127) as char) as int)", x.sf), c: format!("({} & 127)", x.c) },
                }
            }
            0 | 1 => {
                let x = self.expr(vars, depth - 1, opts);
                match *self.rng.pick(&["-", "!", "~", "not"]) {
                    // Python's `not`; in parentheses it means the same as C's `!`
                    "not" => Code { sf: format!("(not {})", x.sf), c: format!("(!{})", x.c) },
                    op => x.map(|e| format!("({op}{e})")),
                }
            }
            2 | 3 if opts.calls && !self.callable.is_empty() => self.call(vars, depth, opts),
            4..=7 => self.binary(ARITH, vars, depth, opts),
            8 | 9 => self.binary(COMPARE, vars, depth, opts),
            10 => self.chain(vars, depth, opts),
            11 | 12 => self.binary(LOGIC, vars, depth, opts),
            13 | 14 => self.binary(BITS, vars, depth, opts),
            15 => {
                let (cond, a, b) = (self.expr(vars, depth - 1, opts), self.expr(vars, depth - 1, opts), self.expr(vars, depth - 1, opts));
                Code { sf: format!("({} ? {} : {})", cond.sf, a.sf, b.sf), c: format!("({} ? {} : {})", cond.c, a.c, b.c) }
            }
            _ => self.binary(ARITH, vars, depth, opts),
        }
    }

    fn binary(&mut self, ops: &[&str], vars: &[String], depth: u32, opts: Opts) -> Code {
        let ops = if ops == ARITH && !opts.division { ARITH_NO_DIV } else { ops };
        let op = *self.rng.pick(ops);
        let l = self.expr(vars, depth.saturating_sub(1), opts);
        let r = self.expr(vars, depth.saturating_sub(1), opts);
        let r = match op {
            "div" | "~/" | "%" => r.map(safe_divisor),
            // the count stays in 0..=31 (C leaves bigger counts undefined)
            "<<" | ">>" => r.map(|e| format!("({e} & 31)")),
            _ => r,
        };
        // Python's `and`/`or` are C's `&&`/`||`; `div` and `~/` are C's `/` on ints
        let c_op = match op {
            "and" => "&&",
            "or" => "||",
            "div" | "~/" => "/",
            op => op,
        };
        Code { sf: format!("({} {op} {})", l.sf, r.sf), c: format!("({} {c_op} {})", l.c, r.c) }
    }

    /// `(a < b <= c)` (Python); in C `((a < b) && (b <= c))`.
    fn chain(&mut self, vars: &[String], depth: u32, opts: Opts) -> Code {
        let count = 2 + self.rng.below(2) as usize;
        let operands: Vec<Code> = (0..=count).map(|_| self.expr(vars, depth.saturating_sub(1), opts)).collect();
        let ops: Vec<&str> = (0..count).map(|_| *self.rng.pick(COMPARE)).collect();
        let mut sf = operands[0].sf.clone();
        let mut c = Vec::new();
        for (i, op) in ops.iter().enumerate() {
            sf.push_str(&format!(" {op} {}", operands[i + 1].sf));
            c.push(format!("({} {op} {})", operands[i].c, operands[i + 1].c));
        }
        Code { sf: format!("({sf})"), c: format!("({})", c.join(" && ")) }
    }

    fn call(&mut self, vars: &[String], depth: u32, opts: Opts) -> Code {
        let f = self.rng.pick(&self.callable).clone();
        let args: Vec<Code> = (0..f.arity)
            .map(|i| {
                let arg = self.expr(vars, depth - 1, opts);
                if f.recursive && i == 0 { arg.map(|e| format!("({e} & 7)")) } else { arg }
            })
            .collect();
        let join = |pick: fn(&Code) -> &String| args.iter().map(pick).cloned().collect::<Vec<_>>().join(", ");
        let c = format!("{}({})", f.name, join(|a| &a.c));
        // Surf's other ways to write the call: an argument piped in (`a |> f(b)`, `b |> f(a, _)`,
        // `a |> f`), or the function as a method of its first argument (`(a).f(b)`)
        let after_first = args.iter().skip(1).map(|a| a.sf.clone()).collect::<Vec<_>>().join(", ");
        let sf = match self.rng.below(10) {
            0 if !args.is_empty() => format!("({} |> {}({after_first}))", args[0].sf, f.name),
            1 if args.len() == 1 => format!("({} |> {})", args[0].sf, f.name),
            2 if !args.is_empty() => format!("({}).{}({after_first})", args[0].sf, f.name),
            3 if !args.is_empty() => {
                let piped = self.rng.below(args.len() as u64) as usize;
                let list = args.iter().enumerate().map(|(i, a)| if i == piped { "_".to_string() } else { a.sf.clone() }).collect::<Vec<_>>().join(", ");
                format!("({} |> {}({list}))", args[piped].sf, f.name)
            }
            _ => format!("{}({})", f.name, join(|a| &a.sf)),
        };
        Code { sf, c }
    }

    fn leaf(&mut self, vars: &[String], depth: u32, opts: Opts) -> Code {
        let roll = self.rng.below(100);
        if opts.array && roll < 15 {
            let index = self.expr(vars, depth.min(1), opts).map(|e| format!("({e} & {})", ARRAY_LEN - 1));
            return if self.rng.chance(50) { index.map(|i| format!("arr[{i}]")) } else { index.map(|i| format!("*(arr + {i})")) };
        }
        if opts.pair && (15..25).contains(&roll) {
            let (x, field) = (*self.rng.pick(&["s", "t"]), *self.rng.pick(&["a", "b"]));
            return match self.rng.below(4) {
                0 => Code { sf: format!("{x}.total()"), c: format!("total(&{x})") },
                1 if depth > 0 => self.expr(vars, depth - 1, opts).map(|e| format!("mix({x}, {e})")),
                2 if depth > 0 => {
                    let e = self.expr(vars, depth - 1, opts);
                    Code { sf: format!("make({}, 3).{field}", e.sf), c: format!("make({}, 3).{field}", e.c) }
                }
                _ => Code::same(&format!("{x}.{field}")),
            };
        }
        if !vars.is_empty() && roll < 70 {
            Code::same(&self.rng.pick(vars).clone())
        } else if roll < 74 {
            // Rust's and Python's booleans; C has 1 and 0
            let (word, value) = *self.rng.pick(&[("true", "1"), ("false", "0"), ("True", "1"), ("False", "0")]);
            Code { sf: word.to_string(), c: value.to_string() }
        } else {
            Code::same(&self.literal())
        }
    }

    /// Literal-only expression for a `let`, which the compiler computes itself.
    fn const_expr(&mut self, depth: u32) -> Code {
        if depth == 0 || self.rng.chance(25) {
            return Code::same(&self.rng.range(0, 50).to_string());
        }
        if self.rng.chance(10) {
            return self.chain(&[], depth, Opts { calls: false, division: false, array: false, pair: false });
        }
        let op = *self.rng.pick(&["+", "-", "*", "div", "~/", "%", "&", "|", "^", "<<", ">>", "&&", "||", "and", "or", "<", "<=", "==", "!="]);
        let l = self.const_expr(depth - 1);
        let r = self.const_expr(depth - 1);
        let r = match op {
            "div" | "~/" | "%" => r.map(safe_divisor),
            "<<" | ">>" => r.map(|e| format!("({e} & 31)")),
            _ => r,
        };
        let c_op = match op {
            "and" => "&&",
            "or" => "||",
            "div" | "~/" => "/",
            op => op,
        };
        Code { sf: format!("({} {op} {})", l.sf, r.sf), c: format!("({} {c_op} {})", l.c, r.c) }
    }

    fn literal(&mut self) -> String {
        match self.rng.range(-50, 50) {
            n if n < 0 => format!("(-{})", -n),
            n => n.to_string(),
        }
    }
}

/// Always in 1..=16: no division by zero and never -1 (so no INT_MIN / -1 trap).
fn safe_divisor(e: &str) -> String {
    format!("(({e} & 15) + 1)")
}

/// An expression in both languages: the same text, except where Surf has syntax C lacks
/// (`and`, `or`, `not`, chained comparisons, `true`/`True`).
#[derive(Clone)]
struct Code {
    sf: String,
    c: String,
}

impl Code {
    fn same(text: &str) -> Code {
        Code { sf: text.to_string(), c: text.to_string() }
    }

    /// The same change to both texts.
    fn map(&self, f: impl Fn(&str) -> String) -> Code {
        Code { sf: f(&self.sf), c: f(&self.c) }
    }
}

#[derive(Default)]
struct Body {
    surf: String,
    c: String,
}

impl Body {
    /// Append one line to each language; an empty string skips that language.
    fn line(&mut self, indent: usize, surf: &str, c: &str) {
        let pad = "    ".repeat(indent);
        if !surf.is_empty() {
            let _ = writeln!(self.surf, "{pad}{surf}");
        }
        if !c.is_empty() {
            let _ = writeln!(self.c, "{pad}{c}");
        }
    }
}
