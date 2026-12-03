use std::path::Path;
use std::process::{Command, ExitCode};
use sulfur_lang::backend::{Backend, IRTranslator as IR};
use sulfur_lang::frontend::{Lexer, Parser};
use sulfur_lang::toolchain;

const USAGE: &str = "\
usage: sulfur-lang [--backend <masm|nasm|fasm>]

Compiles src/main.sf to assembly, then assembles, links and runs it.

options:
  -b, --backend <name>   assembler to generate code for: masm (default), nasm or fasm
  -h, --help             print this help";

fn main() -> ExitCode {
    let backend = match parse_args(std::env::args().skip(1)) {
        Ok(Some(backend)) => backend,
        Ok(None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("error: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };

    // open file called main.sf
    let src = std::fs::read_to_string("src/main.sf")
        .expect("Failed to read source file");
    let lexer = Lexer::new(src.as_str());
    let mut parser = Parser::new(lexer);
    let ir = parser.parse_program();
    println!("--------------- IR OUTPUT ---------------");
    println!("{:?}", ir);
    println!("----------------------------------------");

    let (asm, libs) = IR::translate(&ir, &parser.functions, &parser.ptr_vars, backend);

    let output_file = Path::new("c:\\masm32\\test.asm");
    let exe_path = output_file.with_extension("exe");
    let work_dir = output_file.parent().unwrap();
    std::fs::write(output_file, &asm).expect("Unable to write file");

    let name = backend.name().to_uppercase();
    println!("----------------- {name} OUTPUT ------------------");
    println!("{}", asm);
    println!("-------------------------------------------------");
    println!("\n{name} code generated and saved to: {}", output_file.display());

    let obj_path = match toolchain::assemble(backend, output_file) {
        Ok(obj) => obj,
        Err(e) => {
            println!("Assembly failed!\n{e}");
            return ExitCode::FAILURE;
        }
    };
    println!("Assembly successful!");

    if let Err(e) = toolchain::link(&obj_path, &libs, &exe_path) {
        println!("Linking failed!\n{e}");
        return ExitCode::FAILURE;
    }
    println!("Linking successful! Executable created: {}", exe_path.display());

    println!("\n----------------- RUN OUTPUT ------------------");
    let run = Command::new(&exe_path)
        .current_dir(work_dir)
        .output() // captures stdout + stderr
        .expect("failed to launch executable");
    print!("{}", String::from_utf8_lossy(&run.stdout));
    println!("\n---------------- {} ---------------------", run.status);
    ExitCode::SUCCESS
}

/// Parse command-line arguments; `Ok(None)` means `--help` was requested.
fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Option<Backend>, String> {
    let mut backend = Backend::MASM32;
    while let Some(arg) = args.next() {
        let value = match arg.as_str() {
            "-h" | "--help" => return Ok(None),
            "-b" | "--backend" => args.next().ok_or_else(|| format!("`{arg}` needs a value: masm, nasm or fasm"))?,
            _ => match arg.strip_prefix("--backend=") {
                Some(value) => value.to_string(),
                None => return Err(format!("unknown argument `{arg}`")),
            },
        };
        backend = value.parse()?;
    }
    Ok(Some(backend))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Option<Backend>, String> {
        parse_args(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn defaults_to_masm() {
        assert_eq!(parse(&[]), Ok(Some(Backend::MASM32)));
    }

    #[test]
    fn selects_each_backend() {
        assert_eq!(parse(&["--backend", "masm"]), Ok(Some(Backend::MASM32)));
        assert_eq!(parse(&["--backend", "nasm"]), Ok(Some(Backend::NASM)));
        assert_eq!(parse(&["-b", "fasm"]), Ok(Some(Backend::FASM)));
        assert_eq!(parse(&["--backend=NASM"]), Ok(Some(Backend::NASM)));
        assert_eq!(parse(&["--backend", "masm32"]), Ok(Some(Backend::MASM32)));
    }

    #[test]
    fn last_backend_wins() {
        assert_eq!(parse(&["-b", "nasm", "-b", "fasm"]), Ok(Some(Backend::FASM)));
    }

    #[test]
    fn help() {
        assert_eq!(parse(&["--help"]), Ok(None));
        assert_eq!(parse(&["-b", "nasm", "-h"]), Ok(None));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse(&["--backend"]).unwrap_err().contains("needs a value"));
        assert!(parse(&["--backend", "gas"]).unwrap_err().contains("unknown backend `gas`"));
        assert!(parse(&["--backend=javascript"]).unwrap_err().contains("unknown backend"));
        assert!(parse(&["main.sf"]).unwrap_err().contains("unknown argument `main.sf`"));
    }
}
