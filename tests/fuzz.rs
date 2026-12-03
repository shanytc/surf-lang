//! Differential fuzzing against C.
//!
//! Each seed deterministically generates a random program and writes it out twice, once in
//! Sulfur and once in C. The C program is compiled and run once, the Sulfur program once per
//! backend (MASM, NASM, FASM), and every output must be identical to C's.
//!
//! A program has:
//! - leaf helpers: loops, locals and early `return`s, or bounded recursion
//! - mid helpers that may call the leaf helpers (call depth is capped so programs stay fast)
//! - `main` with int variables, an optional heap array (`arr[i]` and `*(arr + i)`), nested
//!   `if`/`while`, assignments, compound assignments, array stores and `print`s
//!
//! Helpers have no side effects, so C's unspecified argument order and its short-circuiting
//! `&&`/`||` can't change the output. Expressions are fully parenthesised (precedence is
//! covered by `tests/cases/`). Divisors are always 1..=16 (no division by zero, no
//! INT_MIN / -1), array indexes are masked to the array size, and the C side is compiled with
//! -fwrapv so overflow wraps like x86.
//!
//! Environment:
//!   SULFUR_FUZZ_SEED=<n>    run only this seed (to reproduce a failure)
//!   SULFUR_FUZZ_COUNT=<n>   number of seeds to run (default 60)
//!   SULFUR_FUZZ_START=<n>   first seed (default 1)
//! Sources of failing programs are kept under target/tmp/fuzz/<seed>/.

mod common;

use std::fmt::Write as _;

const DEFAULT_COUNT: u64 = 60;

#[cfg(windows)]
#[test]
fn sulfur_matches_c_on_random_programs() {
    let env = |key: &str| {
        std::env::var(key).ok().map(|v| v.parse::<u64>().unwrap_or_else(|_| panic!("{key} must be a number")))
    };
    let seeds: Vec<u64> = match env("SULFUR_FUZZ_SEED") {
        Some(seed) => vec![seed],
        None => {
            let start = env("SULFUR_FUZZ_START").unwrap_or(1);
            (start..start + env("SULFUR_FUZZ_COUNT").unwrap_or(DEFAULT_COUNT)).collect()
        }
    };

    let failures: Vec<String> = common::parallel_map(&seeds, |&seed| check_seed(seed))
        .into_iter()
        .flatten()
        .collect();
    println!("{} random programs, {} failures", seeds.len(), failures.len());

    if !failures.is_empty() {
        panic!(
            "{} of {} random programs diverge from C:\n\n{}\n\nreproduce one with: SULFUR_FUZZ_SEED=<seed> cargo test --test fuzz\n",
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
    for config in common::configs() {
        let label = config.label();
        match common::run_sulfur(&name, &program.sulfur, config) {
            Ok(actual) if actual == expected => {}
            Ok(actual) => problems.push(format!("{label}: {}", common::diff_report(&expected, &actual))),
            Err(e) => problems.push(format!("{label}: {e}")),
        }
    }
    if problems.is_empty() {
        return None;
    }

    // keep the Sulfur source next to the C one for inspection
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(&name);
    let _ = std::fs::write(dir.join("prog.sf"), &program.sulfur);
    Some(format!("[seed {seed}] {}\n  sources: {}", problems.join("\n"), dir.display()))
}

struct Program {
    sulfur: String,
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

const ARITH: &[&str] = &["+", "-", "*", "/", "%"];
const ARITH_NO_DIV: &[&str] = &["+", "-", "*"];
const COMPARE: &[&str] = &["<", "<=", ">", ">=", "==", "!="];
const LOGIC: &[&str] = &["&&", "||", "&", "|"];

/// Length of `main`'s heap array; indexes are masked with `& (ARRAY_LEN - 1)`.
const ARRAY_LEN: usize = 8;

/// What an expression may contain.
#[derive(Clone, Copy)]
struct Opts {
    calls: bool,
    division: bool,
    array: bool,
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
    /// loop counters `i0..` used so far; declared up front
    counters: usize,
    /// helpers are pure (no print, no array) and may `return` early
    helper: bool,
    opts: Opts,
}

struct Generator {
    rng: Rng,
    /// functions the code being generated may call
    callable: Vec<Func>,
    sulfur: String,
    c: String,
}

impl Generator {
    fn new(seed: u64) -> Self {
        Generator { rng: Rng(seed), callable: Vec::new(), sulfur: String::new(), c: String::new() }
    }

    fn program(mut self) -> Program {
        self.c.push_str("#include <stdio.h>\n#include <stdlib.h>\n\n");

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
        Program { sulfur: self.sulfur, c: self.c }
    }

    /// A pure helper with locals, loops and early returns.
    fn helper(&mut self, name: String, may_call: bool) -> Func {
        let arity = 1 + self.rng.below(3) as usize;
        let params: Vec<String> = (0..arity).map(|i| format!("p{i}")).collect();
        let opts = Opts { calls: may_call, division: true, array: false };

        // locals start from the params only (C forbids using a later local in an initialiser);
        // a parameter in every initialiser keeps it from being all literals, which `let`
        // constant-folds and can't fold comparisons (known bug: tests/cases/xfail_let_comparison)
        let mut decls = Vec::new();
        for i in 0..self.rng.below(3) {
            let param = self.rng.pick(&params).clone();
            let init = format!("({param} + {})", self.expr(&params, 2, opts));
            decls.push((format!("l{i}"), init));
        }

        let mut vars = params.clone();
        vars.extend(decls.iter().map(|(name, _)| name.clone()));
        let mut scope = Scope { vars, counters: 0, helper: true, opts };
        let mut body = Body::default();
        let count = 1 + self.rng.below(5);
        self.block(&mut scope, &mut body, 1, 2, count);
        let ret = self.root_expr(&scope.vars, 3, opts);
        body.line(1, &format!("return {ret};"), &format!("return {ret};"));

        for i in 0..scope.counters {
            decls.push((format!("i{i}"), "0".to_string()));
        }
        let c_params: Vec<String> = params.iter().map(|p| format!("int {p}")).collect();
        self.function(
            &format!("fn {name}({}) -> int {{", params.join(", ")),
            &format!("int {name}({}) {{", c_params.join(", ")),
            &decls,
            &body,
        );
        Func { name, arity, recursive: false }
    }

    /// `name(n, a)` recurses n times (callers mask n to 0..=7).
    fn recursive_helper(&mut self, name: String) -> Func {
        let opts = Opts { calls: false, division: true, array: false };
        let base = self.expr(&["a".to_string()], 2, opts);
        let step = self.expr(&["n".to_string(), "a".to_string()], 2, opts);
        let combine = self.expr(&["n".to_string(), "a".to_string(), "t".to_string()], 2, opts);

        let mut body = Body::default();
        body.line(1, "if (n <= 0) {", "if (n <= 0) {");
        body.line(2, &format!("return {base};"), &format!("return {base};"));
        body.line(1, "}", "}");
        body.line(1, &format!("t = {step};"), &format!("t = {step};"));
        let ret = format!("return ({combine} + {name}((n - 1), t));");
        body.line(1, &ret, &ret);

        self.function(
            &format!("fn {name}(n, a) -> int {{"),
            &format!("int {name}(int n, int a) {{"),
            &[("t".to_string(), "0".to_string())],
            &body,
        );
        Func { name, arity: 2, recursive: true }
    }

    fn main(&mut self) {
        let vars: Vec<String> = (0..2 + self.rng.below(4)).map(|i| format!("v{i}")).collect();
        let mut decls = Vec::new();
        for v in &vars {
            // half literal, half literal-only expression (exercises `let` constant folding)
            let init = if self.rng.chance(50) { self.literal() } else { self.const_expr(2) };
            decls.push((v.clone(), init));
        }

        let array = self.rng.chance(60);
        let opts = Opts { calls: true, division: true, array };
        let mut scope = Scope { vars, counters: 0, helper: false, opts };
        let mut body = Body::default();
        if array {
            for i in 0..ARRAY_LEN {
                let s = format!("arr[{i}] = {};", self.literal());
                body.line(1, &s, &s);
            }
        }
        let count = 4 + self.rng.below(8);
        self.block(&mut scope, &mut body, 1, 2, count);
        if array {
            body.line(1, "free(arr);", "free(arr);");
        }

        for i in 0..scope.counters {
            decls.push((format!("i{i}"), "0".to_string()));
        }
        let mut header_sf = String::from("fn main() {");
        let mut header_c = String::from("int main(void) {");
        if array {
            let alloc = format!("malloc({ARRAY_LEN} * sizeof(int));");
            header_sf.push_str(&format!("\n    let arr = {alloc}"));
            header_c.push_str(&format!("\n    int *arr = {alloc}"));
        }
        body.line(1, "", "return 0;");
        self.function(&header_sf, &header_c, &decls, &body);
    }

    /// Emit a function: header line, `let`/`int` declarations, then the body.
    fn function(&mut self, header_sf: &str, header_c: &str, decls: &[(String, String)], body: &Body) {
        let _ = writeln!(self.sulfur, "{header_sf}");
        let _ = writeln!(self.c, "{header_c}");
        for (name, init) in decls {
            let _ = writeln!(self.sulfur, "    let {name} = {init};");
            let _ = writeln!(self.c, "    int {name} = {init};");
        }
        self.sulfur.push_str(&body.sulfur);
        self.c.push_str(&body.c);
        self.sulfur.push_str("}\n\n");
        self.c.push_str("}\n\n");
    }

    fn block(&mut self, scope: &mut Scope, out: &mut Body, indent: usize, depth: u32, count: u64) {
        for _ in 0..count {
            self.statement(scope, out, indent, depth);
        }
    }

    fn statement(&mut self, scope: &mut Scope, out: &mut Body, indent: usize, depth: u32) {
        let opts = scope.opts;
        match self.rng.below(100) {
            0..=27 if !scope.helper => {
                let e = self.root_expr(&scope.vars, 3, opts);
                out.line(indent, &format!("print(\"%d\\n\", {e});"), &format!("printf(\"%d\\n\", {e});"));
            }
            28..=35 if !scope.helper => {
                let (a, b) = (self.root_expr(&scope.vars, 2, opts), self.expr(&scope.vars, 2, opts));
                out.line(
                    indent,
                    &format!("print(\"%d %d\\n\", {a}, {b});"),
                    &format!("printf(\"%d %d\\n\", {a}, {b});"),
                );
            }
            36..=43 if opts.array => {
                // the value is computed first and held in EDX while the address is computed,
                // so the index must not divide or call (known bug: tests/cases/xfail_store_index_call)
                let index_opts = Opts { calls: false, division: false, array: true };
                let index = format!("({} & {})", self.expr(&scope.vars, 2, index_opts), ARRAY_LEN - 1);
                let value = self.expr(&scope.vars, 3, opts);
                let s = if self.rng.chance(50) {
                    format!("arr[{index}] = {value};")
                } else {
                    format!("*(arr + {index}) = {value};")
                };
                out.line(indent, &s, &s);
            }
            70..=78 if depth > 0 => {
                let cond = self.expr(&scope.vars, 2, opts);
                let s = format!("if ({cond}) {{");
                out.line(indent, &s, &s);
                let n = 1 + self.rng.below(3);
                self.block(scope, out, indent + 1, depth - 1, n);
                if self.rng.chance(50) {
                    out.line(indent, "} else {", "} else {");
                    let n = 1 + self.rng.below(3);
                    self.block(scope, out, indent + 1, depth - 1, n);
                }
                out.line(indent, "}", "}");
            }
            79..=88 if depth > 0 => {
                // bounded loop with its own counter; the body never assigns the counter
                let i = format!("i{}", scope.counters);
                scope.counters += 1;
                let times = 1 + self.rng.below(4);
                let init = format!("{i} = 0;");
                out.line(indent, &init, &init);
                let head = format!("while ({i} < {times}) {{");
                out.line(indent, &head, &head);
                let n = 1 + self.rng.below(3);
                self.block(scope, out, indent + 1, depth - 1, n);
                let step = format!("{i} += 1;");
                out.line(indent + 1, &step, &step);
                out.line(indent, "}", "}");
            }
            89..=99 if scope.helper => {
                // early return, possibly from inside a loop
                let cond = self.expr(&scope.vars, 2, opts);
                let value = self.expr(&scope.vars, 2, opts);
                let head = format!("if ({cond}) {{");
                out.line(indent, &head, &head);
                let ret = format!("return {value};");
                out.line(indent + 1, &ret, &ret);
                out.line(indent, "}", "}");
            }
            60..=69 => {
                let v = self.rng.pick(&scope.vars).clone();
                let op = *self.rng.pick(&["+=", "-=", "*=", "/=", "%="]);
                let e = self.expr(&scope.vars, 2, opts);
                let rhs = if op == "/=" || op == "%=" { safe_divisor(&e) } else { e };
                let s = format!("{v} {op} {rhs};");
                out.line(indent, &s, &s);
            }
            _ => {
                let v = self.rng.pick(&scope.vars).clone();
                let e = self.expr(&scope.vars, 3, opts);
                let s = format!("{v} = {e};");
                out.line(indent, &s, &s);
            }
        }
    }

    /// An expression with at least one operator at the top (worth printing).
    fn root_expr(&mut self, vars: &[String], depth: u32, opts: Opts) -> String {
        match self.rng.below(3) {
            0 => self.binary(ARITH, vars, depth, opts),
            1 => self.binary(COMPARE, vars, depth, opts),
            _ => self.binary(LOGIC, vars, depth, opts),
        }
    }

    /// A random int expression, fully parenthesised; the same text in Sulfur and C.
    fn expr(&mut self, vars: &[String], depth: u32, opts: Opts) -> String {
        if depth == 0 || self.rng.chance(20) {
            return self.leaf(vars, depth, opts);
        }
        match self.rng.below(13) {
            0 => format!("(-{})", self.expr(vars, depth - 1, opts)),
            1 | 2 if opts.calls && !self.callable.is_empty() => self.call(vars, depth, opts),
            3..=6 => self.binary(ARITH, vars, depth, opts),
            7..=9 => self.binary(COMPARE, vars, depth, opts),
            _ => self.binary(LOGIC, vars, depth, opts),
        }
    }

    fn binary(&mut self, ops: &[&str], vars: &[String], depth: u32, opts: Opts) -> String {
        let ops = if ops == ARITH && !opts.division { ARITH_NO_DIV } else { ops };
        let op = *self.rng.pick(ops);
        let l = self.expr(vars, depth.saturating_sub(1), opts);
        let r = self.expr(vars, depth.saturating_sub(1), opts);
        match op {
            "/" | "%" => format!("({l} {op} {})", safe_divisor(&r)),
            _ => format!("({l} {op} {r})"),
        }
    }

    fn call(&mut self, vars: &[String], depth: u32, opts: Opts) -> String {
        let f = self.rng.pick(&self.callable).clone();
        let args: Vec<String> = (0..f.arity)
            .map(|i| {
                let arg = self.expr(vars, depth - 1, opts);
                if f.recursive && i == 0 { format!("({arg} & 7)") } else { arg }
            })
            .collect();
        format!("{}({})", f.name, args.join(", "))
    }

    fn leaf(&mut self, vars: &[String], depth: u32, opts: Opts) -> String {
        let roll = self.rng.below(100);
        if opts.array && roll < 15 {
            let index = format!("({} & {})", self.expr(vars, depth.min(1), opts), ARRAY_LEN - 1);
            return if self.rng.chance(50) { format!("arr[{index}]") } else { format!("*(arr + {index})") };
        }
        if !vars.is_empty() && roll < 70 {
            self.rng.pick(vars).clone()
        } else {
            self.literal()
        }
    }

    /// Literal-only expression using the operators `let` constant folding supports.
    fn const_expr(&mut self, depth: u32) -> String {
        if depth == 0 || self.rng.chance(25) {
            return self.rng.range(0, 50).to_string();
        }
        let op = *self.rng.pick(&["+", "-", "*", "/", "%", "&", "|", "&&", "||"]);
        let l = self.const_expr(depth - 1);
        let r = self.const_expr(depth - 1);
        match op {
            "/" | "%" => format!("({l} {op} {})", safe_divisor(&r)),
            _ => format!("({l} {op} {r})"),
        }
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

#[derive(Default)]
struct Body {
    sulfur: String,
    c: String,
}

impl Body {
    /// Append one line to each language; an empty string skips that language.
    fn line(&mut self, indent: usize, sulfur: &str, c: &str) {
        let pad = "    ".repeat(indent);
        if !sulfur.is_empty() {
            let _ = writeln!(self.sulfur, "{pad}{sulfur}");
        }
        if !c.is_empty() {
            let _ = writeln!(self.c, "{pad}{c}");
        }
    }
}
