//! On Windows, a program shows its text the same on every backend and linker, whatever the
//! console's code page.
//!
//! Surf's strings and characters are UTF-8, but a Windows console reads a program's bytes in
//! its code page, usually an old one (437 in the US), where `é` shows as `├⌐`. So `main` switches
//! the console to UTF-8 while it runs and gives it back its code page before it ends. The other
//! tests read programs' output through pipes, where nothing is decoded; this one runs each
//! program on a real console set to code page 437 and reads back what the console shows.
//!
//! The console belongs to a helper: this test binary, started again with `CREATE_NO_WINDOW` (a
//! console without a window), running `console_helper`.
#![cfg(windows)]

mod common;

use std::fs::OpenOptions;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;
use surf_lang::backend::{Backend, Os, Target};
use surf_lang::toolchain::Linker;

const PROGRAM: &str = r#"fn main() {
    print("é € Ω");
    print('ö');
    let c = 'ñ';
    print("{} {}", c, c + 1);
    print("%c%c", 'Ω', 233);
}
"#;

/// What the console must show. (Characters beyond U+FFFF are left out: consoles store them in
/// two cells, differently on different Windows versions.)
const SHOWN: &[&str] = &["é € Ω", "ö", "ñ ò", "Ωé"];

/// A program that ends with an error (exit code 1): the console gets its code page back then too.
const STOPPED: &str = "fn main() {\n    print(\"é {}\", 2.5);\n    let zero = 0;\n    print(1 div zero);\n}\n";
const STOPPED_SHOWN: &[&str] = &["é 2.5", "error: division by zero at input.sf:4:13"];

/// The console's code page before each program, which it must have again afterwards.
const OLD_CODE_PAGE: u32 = 437;

/// Set for the helper: the programs to run, separated by `;`.
const HELPER_ENV: &str = "SURF_CONSOLE_HELPER";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[test]
fn every_backend_shows_utf8_text_on_a_console() {
    // every Windows target, backend and linker that can be used here
    let mut configs = Vec::new();
    for target in Target::ALL.into_iter().filter(|t| t.os == Os::Windows && t.runs_on_host()) {
        for backend in Backend::ALL.into_iter().filter(|b| b.supports_target(target)) {
            for linker in Linker::ALL.into_iter().filter(|l| l.supports(backend, target)) {
                let config = common::Config { target, backend, linker, opt: Default::default(), cpu: Default::default() };
                match config.missing() {
                    None => configs.push(config),
                    Some(why) if std::env::var_os("SURF_REQUIRE_ALL").is_some() && linker == common::Config::new(target, backend).linker => {
                        panic!("{} can't be tested: {why}", config.label())
                    }
                    Some(why) => eprintln!("note: skipping {}: {why}", config.label()),
                }
            }
        }
    }
    assert!(!configs.is_empty(), "no Windows target can be built here");

    // each program with every configuration: (program, its exit code, what it shows)
    let programs = [(PROGRAM, "0", SHOWN), (STOPPED, "1", STOPPED_SHOWN)];
    let runs: Vec<(usize, usize)> = (0..programs.len()).flat_map(|p| (0..configs.len()).map(move |c| (p, c))).collect();
    let exes: Vec<PathBuf> = runs
        .iter()
        .map(|&(p, c)| {
            common::build_surf(&format!("console{p}"), programs[p].0, &configs[c]).unwrap_or_else(|e| panic!("{}: {e}", configs[c].label()))
        })
        .collect();
    let list: Vec<String> = exes.iter().map(|e| e.display().to_string()).collect();

    let mut helper = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "console_helper", "--nocapture", "--test-threads=1"])
        .env(HELPER_ENV, list.join(";"))
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cannot start the console helper");
    let started = Instant::now();
    while helper.try_wait().unwrap().is_none() {
        if started.elapsed() > common::RUN_TIMEOUT * (runs.len() as u32 + 1) {
            let _ = helper.kill();
            panic!("the console helper hung");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let out = helper.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "the console helper failed:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr));

    // RESULT <index> <exit status> <code page after> <rows, separated by \x1f> (the first one
    // follows the test harness's `test console_helper ... ` on its line)
    let mut failures = Vec::new();
    let mut seen = 0;
    for line in stdout.lines().filter_map(|l| l.find("RESULT\t").map(|at| &l[at + "RESULT\t".len()..])) {
        let fields: Vec<&str> = line.splitn(4, '\t').collect();
        let (program, config) = runs[fields[0].parse::<usize>().unwrap()];
        let (_, code, shown) = programs[program];
        let config = &configs[config];
        let rows: Vec<&str> = fields[3].split('\x1f').collect();
        seen += 1;
        if fields[1] != code {
            failures.push(format!("{}: exited with {} (expected {code})", config.label(), fields[1]));
        }
        if rows != shown {
            failures.push(format!("{}: the console shows\n    {}\nexpected\n    {}", config.label(), rows.join("\n    "), shown.join("\n    ")));
        }
        if fields[2] != OLD_CODE_PAGE.to_string() {
            failures.push(format!("{}: left the console on code page {} (it was {OLD_CODE_PAGE})", config.label(), fields[2]));
        }
    }
    assert_eq!(seen, runs.len(), "the helper reported {seen} of {} programs:\n{stdout}", runs.len());
    assert!(failures.is_empty(), "{} problems:\n\n{}", failures.len(), failures.join("\n\n"));
}

/// Run each program in `SURF_CONSOLE_HELPER` on this process's console (set to code page
/// 437) and report what the console shows. Does nothing in a normal test run.
#[test]
fn console_helper() {
    let Ok(exes) = std::env::var(HELPER_ENV) else { return };
    let console = OpenOptions::new().read(true).write(true).open("CONOUT$").expect("this process has no console");
    let handle = console.as_raw_handle() as isize;
    for (i, exe) in exes.split(';').enumerate() {
        unsafe { SetConsoleOutputCP(OLD_CODE_PAGE) };
        let start = cursor(handle).y;
        let mut child = Command::new(exe)
            .stdin(Stdio::null())
            .stdout(console.try_clone().unwrap())
            .stderr(console.try_clone().unwrap())
            .spawn()
            .unwrap_or_else(|e| panic!("cannot start {exe}: {e}"));
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status.code().map_or("crashed".to_string(), |c| c.to_string());
            }
            if started.elapsed() > common::RUN_TIMEOUT {
                let _ = child.kill();
                break "hung".to_string();
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        let end = cursor(handle);
        let rows: Vec<String> = (start..end.y).map(|y| row(handle, y)).collect();
        let code_page = unsafe { GetConsoleOutputCP() };
        println!("RESULT\t{i}\t{status}\t{code_page}\t{}", rows.join("\x1f"));
    }
}

fn cursor(console: isize) -> Coord {
    let mut info = ScreenBufferInfo::default();
    assert!(unsafe { GetConsoleScreenBufferInfo(console, &mut info) } != 0, "can't read the console");
    info.cursor
}

/// The text on row `y` of the console, without the spaces after it.
fn row(console: isize, y: i16) -> String {
    let mut info = ScreenBufferInfo::default();
    unsafe { GetConsoleScreenBufferInfo(console, &mut info) };
    let mut buf = vec![0u16; info.size.x as usize];
    let mut read = 0;
    unsafe { ReadConsoleOutputCharacterW(console, buf.as_mut_ptr(), buf.len() as u32, Coord { x: 0, y }, &mut read) };
    String::from_utf16_lossy(&buf[..read as usize]).trim_end().to_string()
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct Coord {
    x: i16,
    y: i16,
}

#[repr(C)]
#[derive(Debug, Default)]
struct ScreenBufferInfo {
    size: Coord,
    cursor: Coord,
    attributes: u16,
    window: [i16; 4],
    max_window: Coord,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetConsoleOutputCP() -> u32;
    fn SetConsoleOutputCP(code_page: u32) -> i32;
    fn GetConsoleScreenBufferInfo(console: isize, info: *mut ScreenBufferInfo) -> i32;
    fn ReadConsoleOutputCharacterW(console: isize, chars: *mut u16, len: u32, at: Coord, read: *mut u32) -> i32;
}
