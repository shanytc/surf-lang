//! Import libraries: what tells Microsoft's linker, and LLVM's, which DLL has a function. Each has the
//! three small objects that make up the DLL's entry in the program's import table, and a header for each
//! function (see "Import Library Format" in Microsoft's PE format documentation). `lib.exe` makes the same
//! from a .def file, but starting it takes longer than compiling a small program.

const DESCRIPTOR_FLAGS: u32 = 0xC030_0040; // data to read and write, on 4 bytes
const NAME_FLAGS: u32 = 0xC020_0040; // on 2 bytes
const WIDE_FLAGS: u32 = 0xC040_0040; // on 8 bytes
const EXTERNAL: u8 = 2;
const STATIC: u8 = 3;
const SECTION: u8 = 0x68;
/// Offsets from where the program is loaded: IMAGE_REL_AMD64_ADDR32NB, IMAGE_REL_I386_DIR32NB.
const OFFSET_X64: u16 = 3;
const OFFSET_X86: u16 = 7;

struct Section {
    name: &'static str,
    data: Vec<u8>,
    flags: u32,
    /// (where, the number of the symbol whose offset goes there)
    offsets: Vec<(u32, u32)>,
}

/// A symbol of an object: its name, value, section (from 1; 0 if it's another object's) and class.
type Symbol<'s> = (&'s str, u32, u16, u8);

/// A COFF object.
fn object(x64: bool, sections: &[Section], symbols: &[Symbol]) -> Vec<u8> {
    let mut out = Vec::new();
    let raw: usize = 20 + 40 * sections.len();
    let total: usize = sections.iter().map(|s| s.data.len() + 10 * s.offsets.len()).sum();
    out.extend(if x64 { 0x8664u16 } else { 0x14c }.to_le_bytes());
    out.extend((sections.len() as u16).to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(((raw + total) as u32).to_le_bytes());
    out.extend((symbols.len() as u32).to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out.extend(if x64 { 0u16 } else { 0x100 }.to_le_bytes());
    let mut at = raw;
    for s in sections {
        let mut name = [0; 8];
        name[..s.name.len()].copy_from_slice(s.name.as_bytes());
        out.extend(name);
        let offsets = if s.offsets.is_empty() { 0 } else { at + s.data.len() };
        for v in [0, 0, s.data.len(), at, offsets, 0] {
            out.extend((v as u32).to_le_bytes());
        }
        out.extend((s.offsets.len() as u16).to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend(s.flags.to_le_bytes());
        at += s.data.len() + 10 * s.offsets.len();
    }
    for s in sections {
        out.extend(&s.data);
        for (at, symbol) in &s.offsets {
            out.extend(at.to_le_bytes());
            out.extend(symbol.to_le_bytes());
            out.extend(if x64 { OFFSET_X64 } else { OFFSET_X86 }.to_le_bytes());
        }
    }
    let mut names: Vec<u8> = Vec::new();
    for (name, value, section, class) in symbols {
        if name.len() <= 8 {
            let mut short = [0; 8];
            short[..name.len()].copy_from_slice(name.as_bytes());
            out.extend(short);
        } else {
            out.extend(0u32.to_le_bytes());
            out.extend((names.len() as u32 + 4).to_le_bytes());
            names.extend(name.as_bytes());
            names.push(0);
        }
        out.extend(value.to_le_bytes());
        out.extend(section.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out.extend([*class, 0]);
    }
    out.extend((names.len() as u32 + 4).to_le_bytes());
    out.extend(names);
    out
}

/// The import library for `functions` of `dll` (`msvcrt.dll`), for an x64 program or an x86 one (where C's
/// functions have a `_` before their names).
pub fn import_library(dll: &str, functions: &[&str], x64: bool) -> Vec<u8> {
    let stem = dll.strip_suffix(".dll").unwrap_or(dll);
    let descriptor = format!("__IMPORT_DESCRIPTOR_{stem}");
    let last_descriptor = "__NULL_IMPORT_DESCRIPTOR";
    let last_thunk = format!("\x7f{stem}_NULL_THUNK_DATA");
    let mut dll_name = [dll.as_bytes(), &[0]].concat();
    dll_name.resize(dll_name.len().next_multiple_of(2), 0);
    let thunk = |name| Section { name, data: vec![0; if x64 { 8 } else { 4 }], flags: if x64 { WIDE_FLAGS } else { DESCRIPTOR_FLAGS }, offsets: Vec::new() };

    // each member of the library, and the symbols a program finds it by
    let mut members: Vec<(Vec<u8>, Vec<String>)> = vec![
        (
            object(
                x64,
                &[
                    // (where its names' table is, its DLL's name, and where its addresses are)
                    Section { name: ".idata$2", data: vec![0; 20], flags: DESCRIPTOR_FLAGS, offsets: vec![(12, 2), (0, 3), (16, 4)] },
                    Section { name: ".idata$6", data: dll_name, flags: NAME_FLAGS, offsets: Vec::new() },
                ],
                &[
                    (&descriptor, 0, 1, EXTERNAL),
                    (".idata$2", 0xC000_0040, 1, SECTION),
                    (".idata$6", 0, 2, STATIC),
                    (".idata$4", 0xC000_0040, 0, SECTION),
                    (".idata$5", 0xC000_0040, 0, SECTION),
                    (last_descriptor, 0, 0, EXTERNAL),
                    (&last_thunk, 0, 0, EXTERNAL),
                ],
            ),
            vec![descriptor.clone()],
        ),
        (
            object(x64, &[Section { name: ".idata$3", data: vec![0; 20], flags: DESCRIPTOR_FLAGS, offsets: Vec::new() }], &[(last_descriptor, 0, 1, EXTERNAL)]),
            vec![last_descriptor.to_string()],
        ),
        (object(x64, &[thunk(".idata$5"), thunk(".idata$4")], &[(&last_thunk, 0, 1, EXTERNAL)]), vec![last_thunk.clone()]),
    ];
    let mut functions = functions.to_vec();
    functions.sort_unstable();
    functions.dedup();
    for (hint, function) in functions.iter().enumerate() {
        let symbol = if x64 { function.to_string() } else { format!("_{function}") };
        let mut header = Vec::new();
        for v in [0, 0xffff, 0, if x64 { 0x8664 } else { 0x14c }, 0, 0u16] {
            header.extend(v.to_le_bytes());
        }
        header.extend((symbol.len() as u32 + dll.len() as u32 + 2).to_le_bytes());
        header.extend((hint as u16).to_le_bytes());
        // (code, found by its name: as it is, or without the `_`)
        header.extend(if x64 { 1u16 << 2 } else { 2 << 2 }.to_le_bytes());
        header.extend([symbol.as_bytes(), &[0], dll.as_bytes(), &[0]].concat());
        members.push((header, vec![format!("__imp_{symbol}"), symbol]));
    }

    // (a name of more than 15 letters is in a member of its own)
    let long = dll.len() > 15;
    let member_name = if long { "/0".to_string() } else { format!("{dll}/") };
    let count: usize = members.iter().map(|(_, symbols)| symbols.len()).sum();
    let names: usize = members.iter().flat_map(|(_, symbols)| symbols).map(|s| s.len() + 1).sum();
    let even = |n: usize| n.next_multiple_of(2);
    let (first, second) = (4 + 4 * count + names, 8 + 4 * members.len() + 2 * count + names);
    let mut at = 8 + 60 + even(first) + 60 + even(second) + if long { 60 + even(dll.len() + 1) } else { 0 };
    let places: Vec<u32> = members
        .iter()
        .map(|(data, _)| {
            let place = at as u32;
            at += 60 + even(data.len());
            place
        })
        .collect();
    let mut out = b"!<arch>\n".to_vec();
    let mut add = |name: &str, data: &[u8]| {
        out.extend(format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", 0, "", "", 0, data.len()).as_bytes());
        out.extend(data);
        if data.len() % 2 == 1 {
            out.push(b'\n');
        }
    };
    // which member has each symbol: in the members' order, then by name
    let mut index = (count as u32).to_be_bytes().to_vec();
    for ((_, symbols), place) in members.iter().zip(&places) {
        symbols.iter().for_each(|_| index.extend(place.to_be_bytes()));
    }
    members.iter().flat_map(|(_, symbols)| symbols).for_each(|s| index.extend([s.as_bytes(), &[0]].concat()));
    add("/", &index);
    let mut sorted: Vec<(&String, u16)> = members.iter().enumerate().flat_map(|(i, (_, symbols))| symbols.iter().map(move |s| (s, i as u16 + 1))).collect();
    sorted.sort_unstable();
    let mut index = (members.len() as u32).to_le_bytes().to_vec();
    places.iter().for_each(|p| index.extend(p.to_le_bytes()));
    index.extend((count as u32).to_le_bytes());
    sorted.iter().for_each(|(_, member)| index.extend(member.to_le_bytes()));
    sorted.iter().for_each(|(s, _)| index.extend([s.as_bytes(), &[0]].concat()));
    add("/", &index);
    if long {
        add("//", &[dll.as_bytes(), &[0]].concat());
    }
    members.iter().for_each(|(data, _)| add(&member_name, data));
    out
}

#[cfg(test)]
mod tests {
    use super::import_library;

    /// Each symbol's place in the index is where a member starts, whatever the DLL's name's length.
    #[test]
    fn index_points_at_members() {
        for (dll, x64) in [("msvcrt.dll", true), ("msvcrt.dll", false), ("a_library_with_a_long_name.dll", true)] {
            let lib = import_library(dll, &["printf", "malloc", "printf"], x64);
            assert_eq!(&lib[..8], b"!<arch>\n");
            let size = |at: usize| std::str::from_utf8(&lib[at + 48..at + 58]).unwrap().trim().parse::<usize>().unwrap();
            let mut starts = Vec::new();
            let mut at = 8;
            while at < lib.len() {
                assert_eq!(&lib[at + 58..at + 60], b"`\n");
                starts.push(at);
                at += 60 + size(at).next_multiple_of(2);
            }
            assert_eq!(at, lib.len());
            let long = usize::from(dll.len() > 15);
            // (two indexes, the three objects, two functions)
            assert_eq!(starts.len(), 7 + long);
            let count = u32::from_be_bytes(lib[68..72].try_into().unwrap()) as usize;
            assert_eq!(count, 7);
            for i in 0..count {
                let place = u32::from_be_bytes(lib[72 + 4 * i..76 + 4 * i].try_into().unwrap()) as usize;
                assert!(starts[2 + long..].contains(&place));
            }
        }
    }
}
