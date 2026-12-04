//! The programs in `examples/`, built on every configuration that runs here (target × backend ×
//! linker) and assembled for the other targets, and compared with their C versions.
//!
//! Snake (`examples/snake`): the game must build everywhere (as a game, played live), and its demo
//! (`-D DEMO`, a game the program plays by itself) must print exactly what `snake.c`'s demo does.
//! That goes for both of its Surf versions: `main.sf`, and `plain.sf`, which is written as
//! `snake.c` is.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use sulfur_lang::backend::{Backend, Format, Opt, Target};
use sulfur_lang::toolchain;

fn snake_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples").join("snake")
}

/// Snake in Surf, twice: in every style Surf has (main.sf and the files it uses), and written as
/// snake.c is (plain.sf), to compare what the two compilers make of the same program.
const PROGRAMS: [&str; 2] = ["main.sf", "plain.sf"];

fn demo() -> Vec<(String, String)> {
    vec![("DEMO".to_string(), "1".to_string())]
}

#[test]
fn snake_plays_like_its_c_version() {
    let dir = snake_dir();
    let c = fs::read_to_string(dir.join("snake.c")).unwrap();
    let expected = common::run_c("examples/snake-demo", &format!("#define DEMO 1\n{c}")).expect("the C version's demo runs");
    assert!(expected.contains("Score"), "the C version's demo printed:\n{expected}");
    // the C version builds as a game too
    common::compile_c("examples/snake-live", &c).expect("the C version builds as a game");

    // main.sf (the game in every style Surf has) and plain.sf (written as snake.c is)
    let runs: Vec<(&str, common::Config)> = PROGRAMS.iter().flat_map(|p| common::every_level().iter().map(move |c| (*p, *c))).collect();
    let failures: Vec<String> = common::parallel_map(&runs, |(program, config)| {
        let main = dir.join(program);
        let label = format!("{program}/{}", config.label());
        // the demo plays as the C version's does
        match common::run_sulfur_file(&format!("examples/snake-demo/{label}"), &main, &demo(), config) {
            Ok(actual) if actual == expected => {}
            Ok(actual) => return Some(format!("{label}: the demo differs from the C version's\n{}", common::diff_report(&expected, &actual))),
            Err(e) => return Some(format!("{label}: the demo: {e}")),
        }
        // and the game builds (it isn't run: it waits for keys)
        let built = common::compile_sulfur_file(&main, &[], config.backend, config.target, config.linker.input_format(), config.opt)
            .and_then(|(asm, libs)| common::build_asm_with(&format!("examples/snake-live/{label}"), &asm, &libs, config.target, config.backend, config.linker));
        built.err().map(|e| format!("{label}: the game: {e}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(failures.is_empty(), "{} of {} configurations failed:\n\n{}\n", failures.len(), runs.len(), failures.join("\n\n"));
}

/// The game and its demo assemble for the targets this machine can't run (with each installed
/// assembler), so code only CI builds (Linux's and macOS's keyboard code) is checked here too.
#[test]
fn snake_assembles_for_the_targets_this_machine_cannot_run() {
    let mut builds = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| !t.runs_on_host()) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            if let Ok(tool) = toolchain::find_assembler(backend, target) {
                for (number, program) in PROGRAMS.iter().enumerate() {
                    for defines in [Vec::new(), demo()] {
                        for opt in [Opt::O0, Opt::default()] {
                            builds.push((target, backend, tool.clone(), defines.clone(), opt, number, snake_dir().join(program)));
                        }
                    }
                }
            }
        }
    }
    let failures: Vec<String> = common::parallel_map(&builds, |(target, backend, tool, defines, opt, number, main)| {
        let what = format!("{} {target}/{} {}{}", PROGRAMS[*number], backend.name(), opt.name(), if defines.is_empty() { "" } else { " (demo)" });
        let format = toolchain::default_linker(*backend, *target).input_format();
        let (asm, _) = common::compile_sulfur_file(&main, defines, *backend, *target, format, *opt).map_err(|e| format!("{what}: {e}"))?;
        let out = common::scratch_dir(&format!("examples/snake-cross/{number}-{target}-{}-{}{}", backend.name(), defines.len(), &opt.name()[1..]));
        let asm_path = out.join("prog.asm");
        fs::write(&asm_path, asm).unwrap();
        let product = out.join(if format == Format::Executable { "prog.exe" } else { "prog.obj" });
        toolchain::assemble(*backend, *target, tool, &asm_path, &product).map_err(|e| format!("{what}: {e}"))
    })
    .into_iter()
    .filter_map(Result::err)
    .collect();
    assert!(failures.is_empty(), "{} builds failed:\n\n{}\n", failures.len(), failures.join("\n\n"));
}
