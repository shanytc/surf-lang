//! Surf's math as a library of its own beside the program (`--shared-runtime`): `surf.dll`,
//! `libsurf.so` or `libsurf.dylib`, as gcc's programs have C's library in `cygwin1.dll` or
//! `msvcrt.dll`. A program that calls C's math functions is then only as big as its calls of them.
//!
//! The library is made from a Surf program that names each math function (`fn surf_exp(x: float) ->
//! float { return exp(x); }`), whose code is the runtime's function itself (`dialect::shared`), compiled at `-O3` and linked with the tools the program is made
//! with. It ends with a stamp, the SHA-256 of the code it was made from: a build makes it only if
//! it isn't there yet or its stamp is another's. What its functions are called and take never
//! changes, so a program built earlier runs with a library made later.
//!
//! The library for 64-bit programs that may run on any CPU has its functions twice: as every such
//! CPU runs them, and for those with AVX2 and FMA, which work them out quicker; each call goes to
//! the ones for the CPU it runs on (`common::cpu_choice`), as in Microsoft's and GNU's C libraries. Both
//! give the double nearest the true value, so what a program prints doesn't depend on it. (Where
//! FASM writes the library itself, in one go, it has the first alone.)

use crate::backend::ir_translator::IRTranslator;
use crate::backend::dialect::Dialect;
use crate::backend::{common, Backend, Cpu, Format, Opt, Os, Target};
use crate::frontend::runtime::{self, MathFrom};
use crate::frontend::{lower, optimize, preprocess, Parser};
use crate::toolchain::{self, Linker, LinkerTools};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What comes before the hash at the end of the library's file.
const STAMP: &[u8] = b"\nsurf shared runtime ";

/// The library's file for programs for `target` that may use the instructions of `cpu`.
pub fn file_name(target: Target, cpu: Cpu) -> String {
    let stem = runtime::shared_stem(target, cpu);
    match target.os {
        Os::Windows => format!("{stem}.dll"),
        Os::Linux => format!("lib{stem}.so"),
        Os::MacOs => format!("lib{stem}.dylib"),
    }
}

/// Whether a program that uses `libraries` (as code generation gives them) needs the library.
pub fn needed(libraries: &[String]) -> bool {
    libraries.iter().any(|l| runtime::is_shared_library(l))
}

/// The library's program.
fn source(target: Target, cpu: Cpu) -> String {
    runtime::SHARED
        .iter()
        .map(|(name, values)| {
            let symbol = runtime::shared_symbol(name, target, cpu);
            match values {
                1 => format!("fn {symbol}(x: float) -> float {{ return {}(x); }}\n", if *name == "sincos" { "__sf_sincos" } else { name }),
                _ => format!("fn {symbol}(x: float, y: float) -> float {{ return {name}(x, y); }}\n"),
            }
        })
        .collect()
}

/// The library's assembly (without checks: what they guard is tested, and a library that can't
/// stop the program needs nothing else to run).
fn assembly(backend: Backend, target: Target, format: Format, cpu: Cpu) -> (String, Vec<String>) {
    let options = preprocess::Options { target, ..preprocess::Options::default() };
    let mut parser = Parser::from_source("surf_runtime.sf", &source(target, cpu), None, &options);
    let ir = parser.parse_program().expect("the shared runtime's program has no errors");
    let (mut ir, functions) = lower::lower(ir, &parser.functions, &parser.defs, target.pointer_size());
    optimize::remove_checks(&mut ir);
    optimize::own_math(&mut ir, target, MathFrom::Own);
    IRTranslator::translate_cpu(&ir, &functions, backend, target, format, Opt::O3, cpu)
}

/// The library's assembly, in as many parts as it's assembled in: one, or for each kind of CPU
/// (see the top of this file) if `by_cpu`, those two and what tells one CPU from another.
fn parts(backend: Backend, target: Target, format: Format, cpu: Cpu, by_cpu: bool) -> Vec<String> {
    if !(by_cpu && target.is_64_bit() && cpu == Cpu::Sse2) {
        return vec![assembly(backend, target, format, cpu).0];
    }
    let (plain, fused) = std::thread::scope(|threads| {
        let fused = threads.spawn(|| assembly(backend, target, format, Cpu::Avx2).0);
        (assembly(backend, target, format, cpu).0, fused.join().expect("the shared runtime's code made"))
    });
    let d = Dialect::new(backend.syntax(), target, format);
    let name = |start: &str, name: &str| d.extern_symbol(&format!("{start}{name}"));
    // (what's Surf's own has the same names in both, and so have the numbers in the code and the
    // places in it, which GoLink sees too)
    let (own, other) = (d.extern_symbol("sf_"), d.extern_symbol("sf_avx2_"));
    let fused = renamed(&fused, |word| match word.strip_prefix("lit").or_else(|| word.strip_prefix("label_")) {
        Some(n) if n.parse::<u32>().is_ok() => Some(format!("{}_avx2_{n}", word.trim_end_matches(n).trim_end_matches('_'))),
        _ => word.strip_prefix(own.as_str()).map(|rest| format!("{other}{rest}")),
    });
    // (NASM's `align` makes labels of its own, numbered by the macros used before them, and GoLink
    // finds the same ones in both: here the numbers start past any of the other's)
    let fused = fused.replace("alignmode p6\n", "alignmode p6\n%macro surf_none 0\n%endmacro\n%rep 50000\nsurf_none\n%endrep\n");
    debug_assert!(plain.matches("align ").count() < 10_000);
    let mut firsts = String::new();
    let mut elsewhere = Vec::new();
    let mut starts = HashMap::new();
    for (math, _) in runtime::SHARED {
        let (plain, first, fused) = (d.extern_symbol(&runtime::shared_symbol(math, target, cpu)), name("surf_first_", math), d.extern_symbol(&runtime::shared_symbol(math, target, Cpu::Avx2)));
        starts.insert(d.function_start(&plain), common::cpu_choice(d, &fused, &first));
        elsewhere.push(fused);
        firsts.push_str(&common::cpu_first(d, &plain, &first));
    }
    // (the object that has the functions: the last, with its own header)
    let at = plain.rfind(toolchain::RUNTIME_PART).unwrap_or(0);
    let mut chosen = plain[..at].to_string();
    let mut imported = false;
    for line in plain[at..].split_inclusive('\n') {
        // (what's in the other objects is named before the first section of this one)
        if !imported && d.code_section().trim_start() == line {
            chosen.push_str(&common::cpu_choice_imports(d, &elsewhere));
            chosen.push_str(line);
            chosen.push_str(&firsts);
            imported = true;
            continue;
        }
        chosen.push_str(line);
        if let Some(choice) = starts.remove(line) {
            chosen.push_str(&choice);
        }
    }
    assert!(imported && starts.is_empty(), "the shared runtime's functions are where they're expected");
    vec![chosen, fused, common::cpu_finder(d)]
}

/// `asm` with each word `to` gives another for replaced by it.
fn renamed(asm: &str, to: impl Fn(&str) -> Option<String>) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::with_capacity(asm.len() + asm.len() / 8);
    let mut rest = asm;
    while let Some(start) = rest.find(part) {
        let end = rest[start..].find(|c| !part(c)).map_or(rest.len(), |n| start + n);
        let word = &rest[start..end];
        out.push_str(&rest[..start]);
        out.push_str(&to(word).unwrap_or_else(|| word.to_string()));
        rest = &rest[end..];
    }
    out + rest
}

/// The stamp the library made by this compiler has: the same whichever assembler and linker made
/// it, as they give the same instructions.
fn stamp(target: Target, cpu: Cpu, by_cpu: bool) -> Vec<u8> {
    let asm = parts(Backend::NASM, target, Format::Object, cpu, by_cpu).concat();
    [STAMP, crate::sha256::hex_digest(asm.as_bytes()).as_bytes(), b"\n"].concat()
}

/// How the file at `path` compares with the library wanted.
enum Found {
    Nothing,
    /// the library this compiler makes
    Current,
    /// one another version of the compiler made
    Older,
    /// something else by that name
    Foreign,
}

fn look(path: &Path, stamp: &[u8]) -> Result<Found, String> {
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Found::Nothing),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let end = &data[data.len().saturating_sub(stamp.len())..];
    Ok(if end == stamp {
        Found::Current
    } else if end.starts_with(STAMP) {
        Found::Older
    } else {
        Found::Foreign
    })
}

/// The tools a library is made with: the program's.
pub struct Tools<'a> {
    pub backend: Backend,
    pub assembler: &'a Path,
    pub linker: Linker,
    /// (none with the direct linker: FASM writes the library itself)
    pub linker_tools: Option<&'a LinkerTools>,
}

/// Have the library in folder `dir`: made there, unless the one this compiler makes is there
/// already. Its path, and whether it was made now.
pub fn provide(dir: &Path, target: Target, cpu: Cpu, tools: &Tools) -> Result<(PathBuf, bool), String> {
    let cpu = runtime::shared_cpu(target, cpu);
    let path = dir.join(file_name(target, cpu));
    // (FASM alone makes the simpler one, but the other does as well)
    let by_cpu = tools.linker_tools.is_some();
    let stamp = stamp(target, cpu, by_cpu);
    let found = match look(&path, &stamp)? {
        Found::Older if !by_cpu => look(&path, &self::stamp(target, cpu, true))?,
        found => found,
    };
    match found {
        Found::Current => return Ok((path, false)),
        Found::Foreign => return Err(format!("{} is not Surf's runtime: move it, or build the program into another folder", path.display())),
        Found::Nothing | Found::Older => {}
    }
    // (made in a folder of its own and moved into place whole: another build, or a program
    // starting, never sees half of it)
    let work = toolchain::unique_dir_in(dir, ".surf-runtime")?;
    let made = make(&work, target, cpu, tools, &stamp);
    let placed = made.and_then(|made| match std::fs::rename(&made, &path) {
        Ok(()) => Ok(()),
        // (another build put the same one there first, and a program is running with it)
        Err(_) if matches!(look(&path, &stamp), Ok(Found::Current)) => Ok(()),
        Err(e) => Err(format!("cannot replace {}: {e} (is a program that uses it running?)", path.display())),
    });
    let _ = std::fs::remove_dir_all(&work);
    placed.map(|()| (path, true))
}

/// Make the library in folder `work`.
fn make(work: &Path, target: Target, cpu: Cpu, tools: &Tools, stamp: &[u8]) -> Result<PathBuf, String> {
    let format = tools.linker.input_format();
    let mut parts = parts(tools.backend, target, format, cpu, tools.linker_tools.is_some());
    if tools.linker == Linker::GoLink && !target.is_64_bit() {
        // (GoLink exports a name as the code has it: here without 32-bit C's underscore, which it
        // drops from the names programs import; MASM adds none to a `syscall` function's)
        for asm in &mut parts {
            *asm = asm.replace("_surf32_", "surf32_");
            *asm = asm.lines().map(|l| if l.starts_with("surf32_") && l.ends_with(" proc") { format!("{l} syscall\n") } else { format!("{l}\n") }).collect();
        }
    }
    let library = work.join(file_name(target, cpu));
    match tools.linker_tools {
        None => {
            toolchain::assemble_text(tools.backend, target, tools.assembler, &parts[0], &work.join("runtime.asm"), &library)?;
        }
        Some(linker_tools) => {
            let mut objects = Vec::new();
            for (i, asm) in parts.iter().enumerate() {
                let part = work.join(format!("runtime{i}"));
                let obj = part.with_extension(target.obj_extension());
                objects.extend(toolchain::assemble_text(tools.backend, target, tools.assembler, asm, &part.with_extension("asm"), &obj)?);
            }
            let objects: Vec<&Path> = objects.iter().map(PathBuf::as_path).collect();
            let exports: Vec<String> = runtime::SHARED.iter().map(|(name, _)| runtime::shared_symbol(name, target, cpu)).collect();
            toolchain::link_library(tools.linker, target, linker_tools, &objects, &exports, &library)?;
        }
    }
    let mut data = std::fs::read(&library).map_err(|e| format!("cannot read {}: {e}", library.display()))?;
    data.extend_from_slice(stamp);
    std::fs::write(&library, data).map_err(|e| format!("cannot write {}: {e}", library.display()))?;
    Ok(library)
}
