//! A small program put together of its functions' machine code (`src/backend/x64/pieces.rs`) against the same program written
//! as assembly, which is read again: the same program, byte for byte. (Its objects may be cut another way: the library's functions are
//! always in one of their own here, whose names the program's has to say.)

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use surf_lang::backend::{Backend, Cpu, Format, Opt, Target};
use surf_lang::toolchain;

/// The program `path` made the two ways; None if it's always written as assembly (a big one, say).
fn both(path: &Path, opt: Opt, cpu: Cpu) -> Option<[Vec<u8>; 2]> {
    let made = || surf_lang::try_compile_file_with(path, &[], Backend::MASM32, Target::WINDOWS_X64, Format::Object, opt, cpu);
    toolchain::leave_uncut(true);
    toolchain::want_objects(true);
    let first = made();
    let objects = toolchain::made_objects();
    toolchain::want_objects(false);
    let (asm, libraries) = first.ok()?;
    if !asm.is_empty() {
        return None;
    }
    let linked = |objects: &[Vec<u8>], libraries: &[String]| toolchain::program_of(objects, libraries).unwrap_or_else(|e| panic!("{} {opt:?}: {e}", path.display()));
    let quick = linked(&objects.unwrap_or_else(|| panic!("{} {opt:?}: something in it isn't known", path.display())), &libraries);
    let (asm, libraries) = made().expect("made a moment ago");
    let (own, runtime) = toolchain::split_runtime(&asm);
    let read = toolchain::objects_of(&[own.to_string()], runtime).expect("the assembly is known here");
    Some([quick, linked(&read, &libraries)])
}

#[test]
fn the_program_is_that_of_the_assembly() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let mut programs: Vec<PathBuf> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "sf")).collect();
    programs.sort();
    let (next, compared) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|all| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) {
            all.spawn(|| {
                while let Some((i, path)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|i| Some((i, programs.get(i)?))) {
                    let other = [(Opt::O0, Cpu::Any), (Opt::O1, Cpu::Avx2), (Opt::O3, Cpu::Sse2), (Opt::O2, Cpu::Avx2)][i % 4];
                    for (opt, cpu) in [(Opt::O2, Cpu::default()), other] {
                        let Some([made, read]) = both(path, opt, cpu) else { continue };
                        assert!(made == read, "{} {opt:?} {cpu:?}: not the same program", path.display());
                        compared.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    assert!(compared.into_inner() > programs.len(), "most programs are made both ways");
}
