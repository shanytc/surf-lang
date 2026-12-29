//! Surf's math as a library of its own beside the program (`--shared-runtime`): `surf.dll`,
//! `libsurf.so` or `libsurf.dylib`, as gcc's programs have C's library in `cygwin1.dll` or
//! `msvcrt.dll`. A program that calls C's math functions is then only as big as its calls of them
//! (and on 64-bit targets the text of a float it prints is made there too, as C's printf does it).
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

/// The library's program: its math, and with `texts` what makes floats' texts.
fn source(target: Target, cpu: Cpu, texts: bool) -> String {
    let math: String = runtime::SHARED
        .iter()
        .map(|(name, values)| {
            let symbol = runtime::shared_symbol(name, target, cpu);
            match values {
                1 => format!("fn {symbol}(x: float) -> float {{ return {}(x); }}\n", if *name == "sincos" { "__sf_sincos" } else { name }),
                _ => format!("fn {symbol}(x: float, y: float) -> float {{ return {name}(x, y); }}\n"),
            }
        })
        .collect();
    if !texts || !target.is_64_bit() {
        return math;
    }
    let named = |name| runtime::shared_symbol(name, target, cpu);
    format!(
        "{math}fn {}(x: float, spec: int, out: *u8) -> *u8 {{ {}(x, spec, out); return out; }}\nfn {}(format: *u8, values: *i64) {{ {}(format, values); }}\n",
        named("float_spec"),
        runtime::FLOAT_SPEC,
        named("printf"),
        runtime::PRINTF
    )
}

/// The library's assembly (without checks: what they guard is tested, and a library that can't
/// stop the program needs nothing else to run).
fn assembly(backend: Backend, target: Target, format: Format, cpu: Cpu, texts: bool) -> (String, Vec<String>) {
    let options = preprocess::Options { target, ..preprocess::Options::default() };
    let mut parser = Parser::from_source("surf_runtime.sf", &source(target, cpu, texts), None, &options);
    let ir = parser.parse_program().expect("the shared runtime's program has no errors");
    let (mut ir, functions) = lower::lower(ir, &parser.functions, &parser.defs, target.pointer_size(), false, false, crate::frontend::known::Copies::None);
    optimize::remove_checks(&mut ir);
    optimize::own_math(&mut ir, target, MathFrom::Own);
    let (asm, libraries) = IRTranslator::translate_cpu(&ir, &functions, backend, target, format, Opt::O3, cpu);
    (if target.os == Os::Linux && target.is_64_bit() { by_table(&asm, backend) } else { asm }, libraries)
}

/// Linux's library `asm` with its calls of C's functions by its table of where they are (the PLT):
/// its code is the same wherever it's loaded, and so doesn't say how far away they are.
/// (Not in 32-bit code: there the table's code finds it by ebx, which this code uses as any other;
/// its calls are set right as it's loaded.)
fn by_table(asm: &str, backend: Backend) -> String {
    let c: Vec<&str> = asm.lines().filter_map(|l| l.trim().strip_prefix(if backend == Backend::NASM { "extern " } else { "extrn " })).collect();
    asm.lines()
        .map(|line| match line.trim().split_once(' ') {
            Some((word @ ("call" | "jmp"), name)) if c.contains(&name) && !name.starts_with("sf_") => {
                if backend == Backend::NASM { format!("    {word} {name} wrt ..plt\n") } else { format!("    {word} plt {name}\n") }
            }
            _ => format!("{line}\n"),
        })
        .collect()
}

/// The library's assembly, in as many parts as it's assembled in: one, or for each kind of CPU
/// (see the top of this file) if `by_cpu`, those two and what tells one CPU from another.
fn parts(backend: Backend, target: Target, format: Format, cpu: Cpu, by_cpu: bool) -> Vec<String> {
    if !(by_cpu && target.is_64_bit() && cpu == Cpu::Sse2) {
        return vec![assembly(backend, target, format, cpu, true).0];
    }
    // (floats' texts are made the same way on every CPU, by the first)
    let (plain, fused) = std::thread::scope(|threads| {
        let fused = threads.spawn(|| assembly(backend, target, format, Cpu::Avx2, false).0);
        (assembly(backend, target, format, cpu, true).0, fused.join().expect("the shared runtime's code made"))
    });
    let mut d = Dialect::new(backend.syntax(), target, format);
    // (what this makes is the library's: its functions are marked as such, see `Dialect::exports`)
    d.shared = runtime::SHARED_LIBRARIES.iter().map(|(start, _)| *start).find(|start| *start == runtime::shared_symbol("", target, cpu));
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
    // (a program's name for a function is that of the jump to the right one)
    let functions: Vec<(String, String, String)> = runtime::SHARED
        .iter()
        .map(|(math, _)| {
            let of = |cpu| d.extern_symbol(&runtime::shared_symbol(math, target, cpu));
            (of(cpu), d.extern_symbol(&format!("surf_plain_{math}")), of(Cpu::Avx2))
        })
        .collect();
    let plain = renamed(&plain, |word| functions.iter().find(|f| f.0 == word).map(|f| f.1.clone()));
    vec![plain, fused, common::cpu_choice(d, &functions)]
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
    /// (none: see `toolchain::assemble_text`)
    pub assembler: Option<&'a Path>,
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
            let exports: Vec<String> = runtime::shared_names(target).map(|name| runtime::shared_symbol(name, target, cpu)).collect();
            toolchain::link_library(tools.linker, target, linker_tools, &objects, &exports, &library)?;
        }
    }
    let mut data = std::fs::read(&library).map_err(|e| format!("cannot read {}: {e}", library.display()))?;
    data.extend_from_slice(stamp);
    std::fs::write(&library, data).map_err(|e| format!("cannot write {}: {e}", library.display()))?;
    Ok(library)
}
