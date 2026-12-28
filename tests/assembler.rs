//! The built-in assembler (`src/assembler.rs`) against Visual Studio's `ml64`: the same bytes, addresses and
//! symbols for every instruction in `tests/assembler/*.asm`, and for listings in the folder `SURF_LISTINGS`
//! names, if it does.
#![cfg(windows)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use surf_lang::assembler::assemble_like;
use surf_lang::backend::{Backend, Target};
use surf_lang::toolchain;

/// What a linker sees of an object.
#[derive(PartialEq, Debug)]
struct Object {
    /// each section's name, flags, size and bytes
    sections: Vec<(String, u32, u32, Vec<u8>)>,
    /// each address the linker fills in: its section, where, whose, and of which kind
    addresses: Vec<(usize, u32, String, u16)>,
    /// the symbols other objects see: section and value
    symbols: BTreeMap<String, (i16, u32)>,
}

fn read(data: &[u8]) -> Object {
    let u16_at = |at: usize| u16::from_le_bytes(data[at..at + 2].try_into().unwrap());
    let u32_at = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    let (count, table, symbols) = (u16_at(2) as usize, u32_at(8) as usize, u32_at(12) as usize);
    let strings = table + 18 * symbols;
    let name = |i: usize| {
        let at = table + 18 * i;
        let bytes = if u32_at(at) == 0 { &data[strings + u32_at(at + 4) as usize..] } else { &data[at..at + 8] };
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(8);
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    };
    let mut found = Object { sections: Vec::new(), addresses: Vec::new(), symbols: BTreeMap::new() };
    for s in 0..count {
        let at = 20 + 40 * s;
        let title = String::from_utf8_lossy(&data[at..at + 8]).trim_end_matches('\0').to_string();
        // (`ml64` says which file it made it from; and which sections are there but empty makes no difference)
        if title == ".debug$S" || u32_at(at + 16) == 0 {
            continue;
        }
        let (size, raw, list) = (u32_at(at + 16), u32_at(at + 20) as usize, u32_at(at + 24) as usize);
        let bytes = if raw == 0 { Vec::new() } else { data[raw..raw + size as usize].to_vec() };
        for r in 0..u16_at(at + 32) as usize {
            let r = list + 10 * r;
            found.addresses.push((s, u32_at(r), name(u32_at(r + 4) as usize), u16_at(r + 8)));
        }
        found.sections.push((title, u32_at(at + 36), size, bytes));
    }
    found.addresses.sort();
    let mut i = 0;
    while i < symbols {
        let at = table + 18 * i;
        if data[at + 16] == 2 {
            found.symbols.insert(name(i), (u16_at(at + 12) as i16, u32_at(at + 8)));
        }
        i += 1 + data[at + 17] as usize;
    }
    found
}

fn code_of(object: &Object) -> Option<&[u8]> {
    object.sections.iter().find(|s| s.0 == ".text$mn").map(|s| &s.3[..])
}

/// What's different between the objects made here and by `ml64`, if anything is.
fn difference(ours: &Object, theirs: &Object) -> Option<String> {
    for (a, b) in ours.sections.iter().zip(&theirs.sections) {
        if a != b {
            let at = a.3.iter().zip(&b.3).position(|(x, y)| x != y).unwrap_or(a.3.len().min(b.3.len()));
            let near = |bytes: &[u8]| format!("{:02x?}", &bytes[at.saturating_sub(8).min(bytes.len())..(at + 12).min(bytes.len())]);
            return Some(format!("{} (flags {:x}, {:x}; sizes {}, {}) from byte {at:x}: {} here, {} there", a.0, a.1, b.1, a.2, b.2, near(&a.3), near(&b.3)));
        }
    }
    if let Some((a, b)) = ours.addresses.iter().zip(&theirs.addresses).find(|(a, b)| a != b) {
        return Some(format!("address {a:x?} here, {b:x?} there"));
    }
    if let Some((a, b)) = ours.symbols.iter().zip(&theirs.symbols).find(|(a, b)| a != b) {
        return Some(format!("symbol {a:x?} here, {b:x?} there"));
    }
    (ours != theirs).then(|| format!("{} addresses, {} symbols here, {}, {} there", ours.addresses.len(), ours.symbols.len(), theirs.addresses.len(), theirs.symbols.len()))
}

fn listings(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "asm")).collect();
    found.sort();
    found
}

/// Compare the listings in `dir`; `all`: each must be known here. Objects of `ml64`'s beside them are used.
fn compare(dir: &Path, all: bool) {
    let mut wrong = Vec::new();
    let mut shorter = 0;
    let (mut same, mut unknown) = (0, BTreeMap::<String, usize>::new());
    for path in listings(dir) {
        let made = path.with_extension("obj");
        let theirs = if made.exists() {
            std::fs::read(&made).unwrap()
        } else {
            let tool = toolchain::find_assembler(Backend::MASM32, Target::WINDOWS_X64).expect("ml64.exe");
            let made = std::env::temp_dir().join(format!("surf-assembler-{}-{}.obj", std::process::id(), path.file_stem().unwrap().to_string_lossy()));
            toolchain::assemble(Backend::MASM32, Target::WINDOWS_X64, &tool, &path, &made).unwrap();
            let bytes = std::fs::read(&made).unwrap();
            let _ = std::fs::remove_file(made);
            bytes
        };
        let theirs = read(&theirs);
        let code = code_of(&theirs);
        let text = std::fs::read_to_string(&path).unwrap();
        // (with jumps as short as they can be the code is no longer)
        if let Ok(own) = assemble_like(&text, None).map(|own| read(&own)) {
            let (a, b) = (code_of(&own).map_or(0, <[u8]>::len), code.map_or(0, <[u8]>::len));
            if a > b {
                wrong.push(format!("{}: {a} bytes here, {b} there", path.display()));
            } else {
                shorter += b - a;
            }
        }
        match assemble_like(&text, code) {
            Ok(ours) => match difference(&read(&ours), &theirs) {
                None => same += 1,
                Some(what) => wrong.push(format!("{}: {what}", path.display())),
            },
            Err(what) if all => wrong.push(format!("{}: {what}", path.display())),
            Err(what) => *unknown.entry(what).or_default() += 1,
        }
    }
    eprintln!("{same} the same, {} different, {} not known here: {:#?}", wrong.len(), unknown.values().sum::<usize>(), unknown.iter().take(40).collect::<Vec<_>>());
    eprintln!("{shorter} bytes shorter with its own jumps");
    assert!(wrong.is_empty(), "{} are different:\n{}", wrong.len(), wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    assert!(same > 0 || !all);
}

#[test]
fn every_instruction() {
    compare(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("assembler"), true);
}

/// Where there's a shorter way to write one than `ml64`'s: that (8 bytes read or written with AVX's `vmovq`, which `ml64`
/// writes as for a general register).
#[test]
fn shorter_instructions() {
    let made = surf_lang::assembler::assemble("option casemap:none\nsurf_text segment align(1) alias(\".text$mn\") 'CODE'\nf proc\n    vmovq qword ptr [rsp+64], xmm9\n    vmovq xmm13, qword ptr [r11]\n    vmovq xmm2, qword ptr [rbp+r11*8+16]\n    vmovq xmm0, qword ptr [rdx]\nf endp\nsurf_text ends\nend\n").unwrap();
    let bytes = [0xc5, 0x79, 0xd6, 0x4c, 0x24, 0x40, 0xc4, 0x41, 0x7a, 0x7e, 0x2b, 0xc4, 0xa1, 0x7a, 0x7e, 0x54, 0xdd, 0x10, 0xc5, 0xfa, 0x7e, 0x02];
    assert!(made.windows(bytes.len()).any(|w| w == bytes), "{made:02x?}");
}

#[test]
fn listings_given() {
    if let Some(dir) = std::env::var_os("SURF_LISTINGS") {
        compare(Path::new(&dir), false);
    }
}

/// The section programs' code is in, aligned by 64: `ml64` makes it beside an empty one of its own, so its
/// code is compared, what fills the room before each loop with it.
#[test]
fn aligned_loops() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("assembler").join("lines").join("loops.asm");
    let tool = toolchain::find_assembler(Backend::MASM32, Target::WINDOWS_X64).expect("ml64.exe");
    let made = std::env::temp_dir().join(format!("surf-assembler-{}-loops.obj", std::process::id()));
    toolchain::assemble(Backend::MASM32, Target::WINDOWS_X64, &tool, &path, &made).unwrap();
    let theirs = read(&std::fs::read(&made).unwrap());
    let _ = std::fs::remove_file(made);
    let theirs = theirs.sections.iter().filter(|s| s.0 == ".text$mn").max_by_key(|s| s.2).unwrap();
    let ours = read(&assemble_like(&std::fs::read_to_string(&path).unwrap(), Some(&theirs.3)).unwrap());
    let ours = ours.sections.iter().find(|s| s.0 == ".text$mn").unwrap();
    assert_eq!((ours.1, ours.2, &ours.3), (theirs.1, theirs.2, &theirs.3));
}
