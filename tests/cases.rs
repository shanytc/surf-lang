//! Differential tests against C.
//!
//! Every `tests/cases/<name>.sf` has a C twin `tests/cases/<name>.c` that does the same thing.
//! The C program is compiled and run once, the Surf program once per backend (MASM, NASM,
//! FASM), and every backend must print exactly what the C program prints. The expected output
//! always comes from a real compiler, never from hand-written expectations.
//!
//! Known divergences are marked with a `// xfail: <reason>` line in the `.sf` file. Such a
//! case must still differ from C; once it matches, the suite fails so the marker gets removed.
//!
//! Adding a case: write `<name>.sf` and `<name>.c` (end every C `printf` with `\n`, since
//! Surf's `print` appends one when it is missing) and run `cargo test --test cases`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use surf_lang::backend::{Backend, Cpu, Format, Opt, Target};
use surf_lang::toolchain;

fn cases_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("cases")
}

/// Case `name`'s Surf program: `<name>.sf`, or `<name>/main.sf` for a program of several files.
fn surf_file(dir: &Path, name: &str) -> PathBuf {
    let single = dir.join(format!("{name}.sf"));
    if single.exists() { single } else { dir.join(name).join("main.sf") }
}

/// Case `name`'s C twin: `<name>.c`, or `<name>/main.c`.
fn c_file(dir: &Path, name: &str) -> PathBuf {
    let single = dir.join(format!("{name}.c"));
    if single.exists() { single } else { dir.join(name).join("main.c") }
}

/// The names of the cases (`<name>.sf`, or a folder `<name>` with `main.sf` and the files it
/// uses), sorted; every C file must have a Surf twin.
fn case_names(dir: &Path) -> Vec<String> {
    let mut names = Vec::new();
    let mut orphans = Vec::new();
    for entry in fs::read_dir(dir).expect("tests/cases exists") {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        if path.is_dir() && path.join("main.sf").exists() {
            names.push(stem);
            continue;
        }
        match path.extension().and_then(|e| e.to_str()) {
            Some("sf") => names.push(stem),
            Some("c") if !path.with_extension("sf").exists() => orphans.push(format!("{stem}.c")),
            _ => {}
        }
    }
    names.sort();
    assert!(orphans.is_empty(), "C files without a Surf twin: {orphans:?}");
    assert!(!names.is_empty(), "no cases found in {}", dir.display());
    names
}

#[test]
fn surf_matches_c_reference() {
    let dir = cases_dir();
    let names = case_names(&dir);

    let outcomes = common::parallel_map(&names, |name| check_case(&dir, name));

    let mut failures = Vec::new();
    let mut passed = 0;
    for (name, outcome) in names.iter().zip(outcomes) {
        match outcome {
            Outcome::Pass => passed += 1,
            // shown with `cargo test --test cases -- --nocapture`
            Outcome::KnownBug(how) => println!("xfail {name}: {}", how.lines().next().unwrap_or("")),
            Outcome::Fail(msg) => failures.push(msg),
        }
    }
    println!("{passed} cases match C, {} failed, {} known bugs", failures.len(), names.len() - passed - failures.len());

    if !failures.is_empty() {
        panic!(
            "{} of {} cases failed:\n\n{}\n",
            failures.len(),
            names.len(),
            failures.join("\n\n")
        );
    }
}

/// The test above builds only the targets this machine can run, so code for a target that only
/// CI runs (32-bit Linux on a Windows machine, say) could fail to assemble unnoticed until it is
/// pushed. Every case is also assembled for each of the other targets, with every installed
/// assembler that supports it; and for this machine's targets too with each `--cpu` its CPU
/// hasn't (AVX-512 code, say). Missing assemblers are skipped with a note.
#[test]
fn every_case_assembles_for_the_targets_this_machine_cannot_run() {
    let dir = cases_dir();
    let names = case_names(&dir);
    let mut tools = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| !t.runs_on_host() || t.is_64_bit()) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            match toolchain::find_assembler(backend, target) {
                Ok(tool) => tools.push((target, backend, tool)),
                Err(_) => eprintln!("note: not assembling for {target} with {}: it isn't installed", backend.name()),
            }
        }
    }
    // (and at -O3 with each wider --cpu, whatever this machine's CPU has)
    let variants = |target: Target| {
        let mut all: Vec<(Opt, Cpu)> = Vec::new();
        if !target.runs_on_host() {
            all.extend(common::levels(target).into_iter().map(|opt| (opt, Cpu::default())));
        }
        if target.is_64_bit() {
            let run = if target.runs_on_host() { common::cpus() } else { Vec::new() };
            all.extend([Cpu::Sse2].into_iter().chain(common::WIDER).filter(|cpu| !run.contains(cpu)).map(|cpu| (Opt::O3, cpu)));
        }
        all
    };
    let builds: Vec<(&String, &(Target, Backend, PathBuf), (Opt, Cpu))> =
        names.iter().flat_map(|n| tools.iter().flat_map(move |t| variants(t.0).into_iter().map(move |v| (n, t, v)))).collect();
    let failures: Vec<String> = common::parallel_map(&builds, |(name, (target, backend, tool), (opt, cpu))| {
        let format = toolchain::default_linker(*backend, *target).input_format();
        let (asm, _) = common::compile_surf_file_for(&surf_file(&dir, name), &[], *backend, *target, format, *opt, *cpu)
            .map_err(|e| format!("[{name}] {target}/{} {} {}: {e}", backend.name(), opt.name(), cpu.name()))?;
        let out = common::scratch_dir(&format!("cross/{name}/{target}-{}-{}-{}", backend.name(), &opt.name()[1..], cpu.name()));
        let asm_path = out.join("prog.asm");
        let product = out.join(if format == Format::Executable { "prog.exe" } else { "prog.obj" });
        toolchain::assemble_text(*backend, *target, Some(tool), &asm, &asm_path, &product).map(|_| ()).map_err(|e| format!("[{name}] {target}/{} {} {}: {e}", backend.name(), opt.name(), cpu.name()))
    })
    .into_iter()
    .filter_map(Result::err)
    .collect();
    println!("{} cases assembled with {} other target/assembler pairs", names.len(), tools.len());
    assert!(failures.is_empty(), "{} builds failed:\n\n{}\n", failures.len(), failures.join("\n\n"));
}

/// A program made for any CPU does its loops with AVX2 where there is one, and prints the same on a CPU without it: each
/// case that asks is run both ways, at `-O2`.
#[test]
fn loops_are_the_same_on_a_processor_without_avx2() {
    let Some(config) = common::configs().iter().find(|c| c.target.is_64_bit() && c.target.runs_on_host()) else { return };
    let dir = cases_dir();
    let names = case_names(&dir);
    let results: Vec<Option<Result<(), String>>> = common::parallel_map(&names, |name| {
        let (asm, libs) = common::compile_surf_file_for(&surf_file(&dir, name), &[], config.backend, config.target, config.linker.input_format(), Opt::O2, Cpu::Any).ok()?;
        let without = common::without_avx2(&asm)?;
        let run = |way: &str, asm: &str| common::run_asm_with(&format!("no-avx2/{name}-{way}"), asm, &libs, config.target, config.backend, config.linker);
        let (has, hasnt) = (run("as-it-is", &asm), run("without", &without));
        Some(if has == hasnt { Ok(()) } else { Err(format!("[{name}] with AVX2: {has:?}\nwithout: {hasnt:?}")) })
    });
    let asked = results.iter().flatten().count();
    let failures: Vec<String> = results.into_iter().flatten().filter_map(Result::err).collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert!(asked >= 60, "only {asked} cases ask what CPU they run on");
}

/// A list of texts that's only added to and gone through is kept as its texts in a row (`texts.rs`), whichever language's
/// way it's written: its answers are the same as any list's, so nothing else would say that it no longer is.
#[test]
fn lists_of_texts_are_kept_in_a_row() {
    let programs = [
        ("python", "fn main() { let v: list[str] = []; for i in 0..3000 { v.append(f\"name {i}\"); } let n = 0; for s in v { n += len(s); } print(n); }"),
        ("rust", "fn main() { let mut v: Vec<String> = Vec::new(); for i in 0..3000 { v.push(format!(\"name {}\", i)); } let mut n = 0; for s in &v { n += s.len(); } print(n); }"),
        (
            "cpp",
            "int main() { std::vector<std::string> v; for (int i = 0; i < 3000; i++) { v.push_back(\"name \" + std::to_string(i)); } int n = 0; for (const auto& s : v) { n += s.size(); } print(n); return 0; }",
        ),
    ];
    for (name, text) in programs {
        let file = common::scratch_dir("texts_in_a_row").join(format!("{name}.sf"));
        std::fs::write(&file, text).unwrap();
        for opt in [Opt::O2, Opt::O3, Opt::Os] {
            let target = Target::WINDOWS_X64;
            let format = toolchain::default_linker(Backend::NASM, target).input_format();
            let (asm, _) = common::compile_surf_file(&file, &[], Backend::NASM, target, format, opt).unwrap_or_else(|e| panic!("{name} {}: {e}", opt.name()));
            assert!(asm.contains("__sf_Texts"), "{name} {}: a list as others are", opt.name());
        }
    }
}

/// A function of a few instructions goes in place of its calls in a loop, whatever stands behind those: a 64-bit division or an
/// index's check is instructions too, however long the runtime's function of that name is. And a shift by nothing is none.
#[test]
fn small_functions_go_in_loops() {
    let text = "fn steps(from: i64, to: i64, step: i64) -> i64 {
            if step > 0i64 { return from < to ? (to - from - 1i64) div step + 1i64 : 0i64; }
            return from > to ? (from - to - 1i64) div (0i64 - step) + 1i64 : 0i64;
        }
        fn swap_in(a: *int, i: int, j: int, k: int) { let t = a[i]; a[i] = a[j]; a[j] = a[k] ; a[k] = t >> 0; }
        fn main() {
            let all = 0i64, held = [5, 3, 9, 1, 7, 2, 8];
            for i in 0..len(held) { all += steps(held[i] as i64, 30i64, held[i] as i64); }
            for i in 0..len(held) { all += steps(held[i] as i64, 90i64, 7i64); }
            for i in 0..5 { swap_in(held, i, i + 1, i + 2); }
            for i in 0..4 { swap_in(held, i + 1, i, i + 3); }
            print(all, held[0], held[6]);
        }";
    let file = common::scratch_dir("small_in_loops").join("small.sf");
    std::fs::write(&file, text).unwrap();
    for opt in [Opt::O1, Opt::O2, Opt::O3] {
        let target = Target::WINDOWS_X64;
        let format = toolchain::default_linker(Backend::NASM, target).input_format();
        let (asm, _) = common::compile_surf_file(&file, &[], Backend::NASM, target, format, opt).unwrap_or_else(|e| panic!("{}: {e}", opt.name()));
        for line in asm.lines().map(str::trim) {
            assert!(!(line.starts_with("call") && (line.ends_with("steps") || line.ends_with("swap_in"))), "{}: {line}", opt.name());
            assert!(!(line.starts_with("sh") || line.starts_with("sa")) || !line.ends_with(", 0"), "{}: {line}", opt.name());
        }
    }
}

/// A row of functions, each of which calls the one before twice, doesn't double from one to the next.
#[test]
fn a_row_of_functions_stays_as_long_as_it_is() {
    let mut text = String::from("fn row0(x: int) -> int { return x * 3 + 1; }\n");
    (1..60).for_each(|n| text += &format!("fn row{n}(x: int) -> int {{ if x > 1000000 {{ return row{0}(x - 999999) ^ {n}; }} return row{0}(x + {n}) - 7; }}\n", n - 1));
    text += "fn main() { let all = 0; for i in 0..5 { all += row59(i) ^ row58(i); } print(all); }";
    let file = common::scratch_dir("row_of_functions").join("row.sf");
    std::fs::write(&file, text).unwrap();
    for opt in [Opt::O1, Opt::O2, Opt::O3] {
        let target = Target::WINDOWS_X64;
        let format = toolchain::default_linker(Backend::NASM, target).input_format();
        let (asm, _) = common::compile_surf_file(&file, &[], Backend::NASM, target, format, opt).unwrap_or_else(|e| panic!("{}: {e}", opt.name()));
        let lines = asm.lines().count();
        assert!(lines < 12_000, "{}: {lines} lines", opt.name());
    }
}

/// What a loop strikes out in a big array is done a piece at a time (`strikes.rs`), which takes more code than the loop: in
/// the smallest code only where the array is bigger than the second cache. The answers are the same either way.
#[test]
fn huge_arrays_are_struck_out_in_pieces() {
    for (size, opt, wanted) in [(2_000_000, Opt::O2, true), (2_000_000, Opt::Os, false), (3_000_000, Opt::O2, true), (3_000_000, Opt::Os, true)] {
        let text = format!(
            "fn main() {{ let p = vec![true; {size} + 1]; let i = 2; while i * i <= {size} {{ if p[i] {{ let j = i * i; while j <= {size} {{ p[j] = false; j += i; }} }} i += 1; }} let n = 0; for x in p {{ if x {{ n += 1; }} }} print(n); }}"
        );
        let file = common::scratch_dir("struck_out").join(format!("s{size}{}.sf", opt.name()));
        std::fs::write(&file, text).unwrap();
        let target = Target::WINDOWS_X64;
        let format = toolchain::default_linker(Backend::NASM, target).input_format();
        let (asm, _) = common::compile_surf_file(&file, &[], Backend::NASM, target, format, opt).unwrap_or_else(|e| panic!("{size} {}: {e}", opt.name()));
        assert_eq!(asm.contains("__sf_strikes_slow"), wanted, "{size} bytes, {}", opt.name());
    }
}

/// Where the upper half of a wide register is in use, an instruction of the older kind (`movaps`, `addsd`) takes tens of
/// times as long, on every processor its own way: the program's answers are right, and it's many times slower. So on every
/// way from an instruction with a wide register to one of those, or to a call or a return, there's a `vzeroupper`.
#[test]
fn wide_registers_are_put_away_before_older_instructions() {
    let dir = cases_dir();
    let variant = |n: &str| vec![("VARIANT".to_string(), n.to_string())];
    let mut files: Vec<(PathBuf, Vec<(String, String)>)> = case_names(&dir).iter().map(|name| (surf_file(&dir, name), Vec::new())).collect();
    // (and the programs that are timed, with their variations: the one this was found in is among them)
    let bench = Path::new(env!("CARGO_MANIFEST_DIR")).join("bench");
    for name in std::fs::read_dir(&bench).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()) {
        let file = bench.join(&name).join(format!("{name}.sf"));
        if file.is_file() {
            files.extend(["0", "1"].map(|n| (file.clone(), variant(n))));
        }
    }
    let builds: Vec<(&(PathBuf, Vec<(String, String)>), Opt, Cpu)> =
        files.iter().flat_map(|f| [Opt::O1, Opt::O3, Opt::Os].into_iter().flat_map(move |opt| [Cpu::Avx2, Cpu::Avx512].map(|cpu| (f, opt, cpu)))).collect();
    let looked_at = common::parallel_map(&builds, |((file, defines), opt, cpu)| {
        let target = Target::WINDOWS_X64;
        let format = toolchain::default_linker(Backend::NASM, target).input_format();
        let (asm, _) = match common::compile_surf_file_for(file, defines, Backend::NASM, target, format, *opt, *cpu) {
            Ok(made) => made,
            Err(e) => return (0, Some(format!("{} {} {}: not compiled: {e}", file.display(), opt.name(), cpu.name()))),
        };
        let lines: Vec<&str> = asm.lines().collect();
        let labels: std::collections::HashMap<&str, usize> = lines.iter().enumerate().filter_map(|(i, l)| l.strip_suffix(':').map(|l| (l, i))).collect();
        let wide = |l: &str| l.contains("ymm") || l.contains("zmm");
        let mut todo: Vec<usize> = (0..lines.len()).filter(|i| lines[*i].starts_with("    v") && wide(lines[*i])).map(|i| i + 1).collect();
        let (found, mut seen) = (todo.len(), vec![false; lines.len()]);
        while let Some(i) = todo.pop() {
            if i >= lines.len() || std::mem::replace(&mut seen[i], true) {
                continue;
            }
            let line = lines[i].trim();
            let op = line.split(' ').next().unwrap_or("");
            let last = line.rsplit(' ').next().unwrap_or("");
            // (the program ends in this one, with its message)
            if op == "vzeroupper" || line.starts_with("call ") && line.contains("__sf_division_by_zero") {
                continue;
            }
            if op == "ret" || op == "call" || line.contains("xmm") && !op.starts_with('v') {
                return (found, Some(format!("{} {} {}: line {}: `{line}`", file.display(), opt.name(), cpu.name(), i + 1)));
            }
            if op.starts_with('j') {
                todo.extend(labels.get(last));
            }
            if op != "jmp" {
                todo.push(i + 1);
            }
        }
        (found, None)
    });
    let found: usize = looked_at.iter().map(|(found, _)| found).sum();
    let failures: Vec<String> = looked_at.into_iter().filter_map(|(_, failure)| failure).collect();
    assert!(found > 1000, "only {found} instructions with wide registers: the check checks nothing");
    assert!(failures.is_empty(), "{} programs wait for a wide register:\n\n{}\n", failures.len(), failures.join("\n"));
}

/// What's on a function's stack, above all its caller left there (see `off_balance`).
#[derive(Clone, PartialEq, Debug)]
enum Held<'a> {
    /// a register to be given back
    Saved(&'a str),
    /// so many bytes of its frame (`push rax` makes one of 8)
    Bytes(u64),
}

/// How many ways out of a function there are whose instructions and labels are `code`, each way through it gone as far as it
/// goes; or what's wrong with the stack on one: something else than what was pushed is popped, there's something left at a
/// `ret` or a jump to another function, two ways come to a place with the stack another way, or rsp isn't what a call needs.
fn off_balance(code: &[&str], windows: bool) -> Result<usize, String> {
    let at: std::collections::HashMap<&str, usize> = code.iter().enumerate().filter_map(|(i, l)| Some((l.strip_suffix(':')?, i))).collect();
    let in_tables: Vec<usize> = code.iter().filter(|i| i.starts_with("dq ") || i.starts_with("dd ")).filter_map(|i| at.get(i.split([' ', '-']).nth(1)?).copied()).collect();
    let trap = |label: &str| label.starts_with("__sf_trap_");
    // (an error path, which aligns rsp itself: it's come to from before the frame is made and from after)
    let never_back = |i: usize| code[i..].iter().find(|l| !l.ends_with(':') && !l.starts_with("lea ") && !l.starts_with("mov ")) == Some(&"and rsp, -16");
    let add = |stack: &mut Vec<Held>, n: u64| match stack.last_mut() {
        Some(Held::Bytes(more)) => *more += n,
        _ => stack.push(Held::Bytes(n)),
    };
    let mut seen: std::collections::HashMap<usize, Vec<Held>> = std::collections::HashMap::new();
    let mut gone = vec![false; code.len()];
    let mut todo: Vec<(usize, Vec<Held>)> = vec![(0, Vec::new())];
    let mut ways_out = 0;
    while let Some((mut i, mut stack)) = todo.pop() {
        loop {
            let Some(line) = code.get(i).copied() else {
                // (on into the next function, as a jump to it would; or its last call is one that never comes back)
                let last = code.iter().rfind(|l| !l.starts_with("align")).copied().unwrap_or("");
                if !stack.is_empty() && !last.starts_with("call ") {
                    return Err(format!("goes on past its end with {stack:?} left"));
                }
                ways_out += 1;
                break;
            };
            gone[i] = true;
            if line.ends_with(':') {
                match seen.get(&i) {
                    Some(was) if *was == stack || never_back(i) => break,
                    Some(was) => return Err(format!("comes to {line} with {stack:?} and with {was:?}")),
                    None => seen.insert(i, stack.clone()),
                };
                i += 1;
                continue;
            }
            // (on Windows a frame bigger than a page is touched a page at a time first, each touch a
            // `test dword [rsp-4096], eax`; or, for more than four pages, a loop that takes and touches one at a time:
            // `mov r11d, pages` / `sub rsp, 4096` / `test dword [rsp], eax` / `dec r11d` / `jnz` / the rest)
            if let (Some(pages), [_, _, "sub rsp, 4096", "test dword [rsp], eax", "dec r11d", again, ..]) = (line.strip_prefix("mov r11d, ").and_then(|n| n.parse::<u64>().ok()), &code[i..])
                && again.starts_with("jnz ")
            {
                if !windows || pages <= 4 {
                    return Err(format!("touches {pages} pages in a loop"));
                }
                add(&mut stack, pages * 4096);
                i += 6;
                continue;
            }
            let (what, rest) = line.split_once(' ').unwrap_or((line, ""));
            match what {
                // (pushed and popped at once: a register or a number put in another)
                "push" if code.get(i + 1).is_some_and(|next| next.starts_with("pop ")) => i += 1,
                "push" if rest == "rax" => add(&mut stack, 8),
                "push" => stack.push(Held::Saved(rest)),
                "pop" => match stack.pop() {
                    Some(Held::Saved(r)) if r == rest => {}
                    // (not rcx, which `__sf_list_back_slow` promises to leave alone)
                    Some(Held::Bytes(n)) if rest == "rdx" && n >= 8 => stack.extend((n > 8).then_some(Held::Bytes(n - 8))),
                    held => return Err(format!("`{line}` where the last thing held is {held:?}")),
                },
                "sub" if rest.starts_with("rsp, ") => {
                    let n: u64 = rest[5..].parse().map_err(|_| format!("`{line}`"))?;
                    let touched = code[..i].iter().rev().take_while(|l| l.starts_with("test dword [rsp-")).count() as u64;
                    if touched != if windows { n / 4096 } else { 0 } {
                        return Err(format!("`{line}` after touching {touched} pages"));
                    }
                    add(&mut stack, n);
                }
                "add" if rest.starts_with("rsp, ") => match (stack.pop(), rest[5..].parse::<u64>()) {
                    (Some(Held::Bytes(n)), Ok(less)) if n >= less => stack.extend((n > less).then_some(Held::Bytes(n - less))),
                    (held, _) => return Err(format!("`{line}` where the last thing held is {held:?}")),
                },
                // (its error paths, which never come back, align rsp themselves, and what a failed check calls does so for its
                // caller)
                "and" if rest == "rsp, -16" => break,
                "call" if rest.ends_with("sf___sf_trapped") => break,
                "ud2" | "int3" | "hlt" => break,
                "call" => {
                    let below: u64 = 8 + stack.iter().map(|held| if let Held::Bytes(n) = held { *n } else { 8 }).sum::<u64>();
                    if below % 16 != 0 || windows && !matches!(stack.last(), Some(Held::Bytes(n)) if *n >= 32) {
                        return Err(format!("`{line}` with rsp {below} bytes below where it started: {stack:?}"));
                    }
                    // (this one never comes back)
                    if matches!(rest.trim_start_matches('_'), "exit" | "ExitProcess") {
                        break;
                    }
                }
                "ret" if stack.is_empty() => {
                    ways_out += 1;
                    break;
                }
                "ret" => return Err(format!("returns with {stack:?} left")),
                _ if what.starts_with('j') => {
                    let to = rest.rsplit(' ').next().unwrap_or(rest);
                    let goes_on = what != "jmp";
                    let through_table = !goes_on && !at.contains_key(to) && !in_tables.is_empty() && (rest.contains('[') || rest.starts_with('r'));
                    if let Some(to) = at.get(to) {
                        todo.push((*to, stack.clone()));
                    } else if through_table {
                        todo.extend(in_tables.iter().map(|to| (*to, stack.clone())));
                    } else if !trap(to) {
                        if !stack.is_empty() {
                            return Err(format!("`{line}`, another function, with {stack:?} left"));
                        }
                        ways_out += 1;
                    }
                    if !goes_on {
                        break;
                    }
                }
                _ if ["rsp,", "esp,"].iter().any(|r| rest.starts_with(r)) && !matches!(what, "cmp" | "test") => return Err(format!("changes rsp: `{line}`")),
                _ => {}
            }
            i += 1;
        }
    }
    // (what's come to by a failed check only)
    let fine = |i: usize| code[i].ends_with("sf___sf_trapped") || code[i.saturating_sub(2)..i].contains(&"and rsp, -16");
    match (0..code.len()).find(|i| !gone[*i] && code[*i].starts_with("call ") && !fine(*i)) {
        Some(i) if code[..i].iter().any(|l| trap(l)) => Err(format!("`{}` after a failed check, with rsp as it is", code[i])),
        _ => Ok(ways_out),
    }
}

/// The check below sees each kind of mistake, and takes none of the ways code is rightly made for one.
#[test]
fn functions_without_their_stack_in_balance_are_found() {
    let late = ["test edx, edx", "jg label_1", "ret", "label_1:", "push rbx", "sub rsp, 32", "call sf_f", "add rsp, 32", "pop rbx", "ret"];
    assert_eq!(off_balance(&late, true), Ok(2));
    // (each instruction of it that moves rsp left out, or another in its place)
    for at in [4, 5, 7, 8] {
        let without: Vec<&str> = late.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, l)| *l).collect();
        assert!(off_balance(&without, true).is_err(), "`{}` is missing", late[at]);
    }
    for (at, other) in [(5, "sub rsp, 40"), (5, "sub rsp, 16"), (7, "add rsp, 48"), (8, "pop rsi"), (9, "jmp label_2"), (1, "jg label_2")] {
        let mut wrong = late.to_vec();
        wrong[at] = other;
        wrong.insert(5, "label_2:");
        assert!(off_balance(&wrong, true).is_err(), "`{other}` for `{}`", late[at]);
    }
    assert!(off_balance(&["push rbx", "jmp sf_f"], false).is_err() && off_balance(&["sub rsp, 8192", "add rsp, 8192", "ret"], true).is_err());
    assert_eq!(off_balance(&["push rax", "call sf_f", "pop rdx", "jmp sf_g"], false), Ok(1));
}

/// What only other systems run is checked here for a mistake that would crash it, at each level that
/// makes the code another way. 64-bit functions have no frame pointer: each one pushes the
/// registers it must give back and makes its frame (`sub rsp`), at its start or where it first needs them, and undoes
/// exactly that before every `ret`, whichever way it's come to; and where it calls something, rsp is a multiple of 16
/// there (it's 8 short of one on entry), with the 32 bytes a Windows callee may use. A mistake here crashes the program,
/// and macOS's code is never run before it's pushed.
#[test]
fn functions_without_a_frame_pointer_keep_the_stack_balanced() {
    let dir = cases_dir();
    let names = case_names(&dir);
    let builds: Vec<(Target, &String, Opt)> = Target::ALL
        .into_iter()
        .filter(|t| t.is_64_bit())
        .flat_map(|target| names.iter().flat_map(move |name| [Opt::O0, Opt::O1, Opt::O3, Opt::Os].map(|opt| (target, name, opt))))
        .collect();
    let looked_at = common::parallel_map(&builds, |(target, name, opt)| {
        let format = toolchain::default_linker(Backend::NASM, *target).input_format();
        let mut failures = Vec::new();
        let (mut checked, mut late) = (0, 0);
        // (a case that doesn't compile fails `surf_matches_c_reference`)
        if let Ok((asm, _)) = common::compile_surf_file(&surf_file(&dir, name), &[], Backend::NASM, *target, format, *opt) {
            // each function: the instructions and labels from its name to the next function's
            let mut functions: Vec<(&str, Vec<&str>)> = Vec::new();
            // (what `main` starts with where loops are chosen by the CPU, `common::cpu_look`: each way out of it has taken
            // back all but what it pushed first, which the pops after it do; `main` as ever comes then)
            let mut to_pop: Vec<String> = Vec::new();
            for line in asm.lines() {
                if line == "__sf_cpu_known:" {
                    let look = functions.last_mut().map(|(_, code)| std::mem::take(code)).unwrap_or_default();
                    let kept: Vec<&str> = look.iter().map_while(|i| i.strip_prefix("push ").filter(|r| r.starts_with('r'))).collect();
                    let mut pushed = 0;
                    let mut balanced = !kept.is_empty() && !look.iter().any(|i| i.starts_with("call") || i.starts_with("ret") || i.contains("rsp"));
                    for i in &look {
                        pushed += usize::from(i.starts_with("push "));
                        pushed -= usize::from(i.starts_with("pop "));
                        balanced &= !i.starts_with('j') || pushed == kept.len();
                    }
                    if !balanced || pushed != kept.len() {
                        failures.push(format!("[{name}] {target} {}: asking what the CPU has leaves the stack another way", opt.name()));
                    }
                    to_pop = kept.iter().map(|r| format!("pop {r}")).collect();
                } else if let Some(pop) = to_pop.pop() {
                    if line.trim() != pop {
                        failures.push(format!("[{name}] {target} {}: `{line}` where `{pop}` was to come", opt.name()));
                    }
                } else if let Some(label) = line.strip_suffix(':').filter(|l| !l.starts_with(' ') && !l.starts_with("label_") && !l.starts_with("lit") && !l.starts_with("__sf_trap_")) {
                    functions.push((label, Vec::new()));
                } else if let Some((_, code)) = functions.last_mut()
                    && (line.starts_with("    ") || line.ends_with(':') && !line.starts_with("lit"))
                {
                    code.push(line.trim());
                }
            }
            for (label, code) in functions {
                if code.starts_with(&["push rbp", "mov rbp, rsp"]) {
                    continue; // (made the first way, with a frame pointer)
                }
                checked += 1;
                // (its stack first changed after it may have gone another way)
                late += usize::from(code.iter().take_while(|i| !i.starts_with("push ") && !i.starts_with("sub rsp, ")).any(|i| i.starts_with('j')) && code.iter().any(|i| i.starts_with("sub rsp, ")));
                if let Err(what) = off_balance(&code, target.os == surf_lang::backend::Os::Windows) {
                    failures.push(format!("[{name}] {target} {}: `{label}` {what}", opt.name()));
                }
            }
        }
        (checked, late, failures)
    });
    let checked: usize = looked_at.iter().map(|(checked, ..)| checked).sum();
    let late: usize = looked_at.iter().map(|(_, late, _)| late).sum();
    let failures: Vec<String> = looked_at.into_iter().flat_map(|(.., failures)| failures).collect();
    assert!(checked > 100 && late > 100, "only {checked} functions without a frame pointer, {late} that make their frame late: the check checks nothing");
    assert!(failures.is_empty(), "{} functions would crash:

{}
", failures.len(), failures.join("
"));
}

enum Outcome {
    Pass,
    /// marked xfail and still diverges from C (carries how it diverges)
    KnownBug(String),
    Fail(String),
}

fn check_case(dir: &Path, name: &str) -> Outcome {
    let path = surf_file(dir, name);
    let surf = fs::read_to_string(&path).unwrap();
    let Ok(c) = fs::read_to_string(c_file(dir, name)) else {
        return Outcome::Fail(format!("[{name}] missing C twin {name}.c"));
    };

    let expected = match common::run_c(&format!("cases/{name}"), &c) {
        Ok(out) => out,
        Err(e) => return Outcome::Fail(format!("[{name}] the C reference itself failed:\n{e}")),
    };
    // every backend must match C on its own
    let mut diverging = Vec::new();
    let mut matching = Vec::new();
    for config in common::every_way() {
        let label = config.label();
        match common::run_surf_file(&format!("cases/{name}"), &path, &[], config) {
            Ok(actual) if actual == expected => matching.push(label),
            Ok(actual) => diverging.push(format!("{label}: output differs from C\n{}", common::diff_report(&expected, &actual))),
            Err(e) => diverging.push(format!("{label}: {e}")),
        }
    }

    match xfail_reason(&surf) {
        None if diverging.is_empty() => Outcome::Pass,
        None => Outcome::Fail(format!("[{name}] {}", diverging.join("\n"))),
        Some(_) if matching.is_empty() => Outcome::KnownBug(diverging[0].replace('\n', " ")),
        Some(reason) => Outcome::Fail(format!(
            "[{name}] is marked `xfail: {reason}` but now matches C on {}: remove the xfail line{}",
            matching.join(", "),
            if diverging.is_empty() { String::new() } else { format!(" once these match too:\n{}", diverging.join("\n")) }
        )),
    }
}

fn xfail_reason(src: &str) -> Option<String> {
    src.lines()
        .filter_map(|l| l.trim().strip_prefix("//"))
        .find_map(|l| l.trim().strip_prefix("xfail:"))
        .map(|r| r.trim().to_string())
}
