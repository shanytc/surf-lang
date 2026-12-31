//! What's particular to the compiler's program, `surf`: the runtime's functions made ahead, by the compiler itself (see
//! `src/ready.rs`), which are in it as machine code, and the tokens of Surf's libraries (see `src/frontend/libraries/lexed.rs`). And on Windows its first thread has the room its work needs (see
//! `main`), where any other has it from the thread it starts.

/// The room the compiler's work needs (see `main`).
const ROOM: usize = 512 << 20;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // (a debug build has none, and makes each program whole: it would take longer to make them than it saves)
    let settings: &[_] = if std::env::var("PROFILE").is_ok_and(|p| p == "release") { &surf_lang::ready::SETTINGS } else { &[] };
    let settings = settings.to_vec();
    let made = std::thread::Builder::new().stack_size(ROOM).spawn(move || (surf_lang::ready::make(&settings), surf_lang::frontend::preprocess::library_tokens()));
    let (ready, tokens) = made.expect("a thread").join().expect("the runtime's functions made ahead");
    for (name, made) in [("ready.bin", ready), ("tokens.bin", tokens)] {
        let path = std::path::Path::new(&std::env::var("OUT_DIR").expect("cargo's OUT_DIR")).join(name);
        std::fs::write(&path, made).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
    let is = |what: &str, value: &str| std::env::var(format!("CARGO_CFG_TARGET_{what}")).is_ok_and(|v| v == value);
    // (Rust's library asks Windows for random numbers for the names of pipes, and for tables the compiler has none of: what gives
    // them is loaded when it's asked, not each time the compiler starts)
    if is("ENV", "msvc") {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:bcryptprimitives.dll");
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
    }
    if is("ENV", "msvc") && is("POINTER_WIDTH", "64") {
        println!("cargo:rustc-link-arg-bins=/STACK:{ROOM}");
    }
}
