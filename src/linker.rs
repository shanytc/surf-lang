//! The linker built in: the objects of a 64-bit Windows program (what `crate::assembler`, `ml64` and NASM make)
//! put together into the executable. Its code comes first, with the table of the functions it imports after it
//! (a section of its own would take 512 bytes more of the file), then its data. It knows what Surf's programs
//! need and no more: anything else is an error, and another linker's to do (see `toolchain::link_all`).
//! For 64-bit Linux it makes programs that need nothing beside them (see `link_linux`).

use crate::fast::HashMap;

const BASE: u64 = 0x1_4000_0000;
const PAGE: usize = 0x1000;
/// The smallest piece of the file.
const PIECE: usize = 0x200;

/// What the parts of the program are: a section of an object goes to one of them.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Code,
    Data,
    Zeros,
    /// data nothing writes to
    Fixed,
}

struct Section<'o> {
    part: Part,
    /// where it is in its part, once that's known
    at: usize,
    size: usize,
    align: usize,
    bytes: &'o [u8],
    addresses: &'o [u8],
}

struct Object<'o> {
    /// (none: a section that's no part of the program, such as what a debugger reads)
    sections: Vec<Option<Section<'o>>>,
    /// each symbol's name, section (from 1; 0: another object's), value, and whether other objects see it
    symbols: Vec<(&'o str, i16, u32, bool)>,
}

type Done<T> = Result<T, String>;

/// How many bytes the last piece of `program`'s code (what `link` gives) has left.
pub fn room_after_code(program: &[u8]) -> u32 {
    // (its first section's size: after the header and the table of what's where)
    let size = u32_at(program, 60).and_then(|header| u32_at(program, header as usize + 24 + 240 + 8)).unwrap_or(0);
    size.next_multiple_of(PIECE as u32) - size
}

fn u16_at(data: &[u8], at: usize) -> Done<u16> {
    data.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]])).ok_or_else(|| "an object cut short".to_string())
}

fn u32_at(data: &[u8], at: usize) -> Done<u32> {
    data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or_else(|| "an object cut short".to_string())
}

fn piece(data: &[u8], at: usize, size: usize) -> Done<&[u8]> {
    data.get(at..).and_then(|rest| rest.get(..size)).ok_or_else(|| "an object cut short".to_string())
}

fn read(data: &[u8]) -> Done<Object<'_>> {
    if u16_at(data, 0)? != 0x8664 {
        return Err("not an x64 object".to_string());
    }
    let (count, table, entries, header) = (u16_at(data, 2)? as usize, u32_at(data, 8)? as usize, u32_at(data, 12)? as usize, u16_at(data, 16)? as usize);
    let strings = data.get(table + 18 * entries..).unwrap_or_default();
    let text = |bytes: &'_ [u8]| -> Done<usize> { Ok(bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len())) };
    let mut sections = Vec::with_capacity(count);
    for i in 0..count {
        let at = 20 + header + 40 * i;
        let name = piece(data, at, 8)?;
        let name = &name[..text(name)?];
        let (size, raw, list, listed, flags) = (u32_at(data, at + 16)? as usize, u32_at(data, at + 20)? as usize, u32_at(data, at + 24)? as usize, u16_at(data, at + 32)? as usize, u32_at(data, at + 36)?);
        let part = match name {
            b".text" | b".text$mn" => Part::Code,
            b".data" => Part::Data,
            b".bss" => Part::Zeros,
            b".rdata" => Part::Fixed,
            // (IMAGE_SCN_LNK_REMOVE, IMAGE_SCN_MEM_DISCARDABLE, IMAGE_SCN_LNK_INFO)
            _ if flags & 0x0200_0A00 != 0 || size == 0 => {
                sections.push(None);
                continue;
            }
            _ => return Err(format!("a section named {}", String::from_utf8_lossy(name))),
        };
        // (IMAGE_SCN_LNK_NRELOC_OVFL: how many addresses there are is in an entry before them, that counts itself)
        let (list, listed) = match flags & 0x0100_0000 {
            0 => (list, listed),
            _ => (list + 10, (u32_at(data, list)? as usize).checked_sub(1).ok_or("an object cut short")?),
        };
        let align = match flags >> 20 & 15 {
            0 => 16,
            n => 1 << (n - 1),
        };
        let bytes = if part == Part::Zeros || raw == 0 { &[] } else { piece(data, raw, size)? };
        sections.push(Some(Section { part, at: 0, size, align, bytes, addresses: piece(data, list, if listed == 0 { 0 } else { 10 * listed })? }));
    }
    let mut symbols = Vec::with_capacity(entries);
    let mut skip = 0;
    for i in 0..entries {
        let entry = piece(data, table + 18 * i, 18)?;
        if skip > 0 {
            skip -= 1;
            symbols.push(("", -2, 0, false));
            continue;
        }
        let name = if u32_at(entry, 0)? == 0 { strings.get(u32_at(entry, 4)? as usize..).ok_or("an object cut short")? } else { &entry[..8] };
        let name = std::str::from_utf8(&name[..text(name)?]).map_err(|_| "a symbol's name")?;
        let (value, section, class) = (u32_at(entry, 8)?, u16_at(entry, 12)? as i16, entry[16]);
        // (one of no section with a value is a variable any object may make)
        if class == 2 && section == 0 && value != 0 || class == 105 {
            return Err(format!("how {name} is defined"));
        }
        symbols.push((name, section, value, class == 2));
        skip = entry[17];
    }
    Ok(Object { sections, symbols })
}

/// Which of `object`'s names its code (or data) has an address of, and are another's.
fn wanted(object: &Object) -> Vec<bool> {
    let mut wanted = vec![false; object.symbols.len()];
    for section in object.sections.iter().flatten() {
        for address in section.addresses.chunks_exact(10) {
            let symbol = u32::from_le_bytes([address[4], address[5], address[6], address[7]]) as usize;
            if let Some((_, 0, ..)) = object.symbols.get(symbol) {
                wanted[symbol] = true;
            }
        }
    }
    wanted
}

/// The code of `object`, one the built-in assembler made, the addresses in it, and its names: the section each is in, and where.
pub fn code_of(object: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<(String, i16, u32)>) {
    let object = read(object).expect("an object of ours");
    let code = object.sections.iter().flatten().find(|s| s.part == Part::Code).expect("its code");
    (code.bytes.to_vec(), code.addresses.to_vec(), object.symbols.iter().map(|(name, section, at, _)| (name.to_string(), *section, *at)).collect())
}

/// Each of `objects`, read, on all this machine's threads.
fn read_all<O: AsRef<[u8]> + Sync>(objects: &[O]) -> Done<Vec<Object<'_>>> {
    let threads = crate::fast::threads(objects.len(), 2).min(objects.len()).max(1);
    let read = crate::fast::abreast(threads, |i| objects.iter().enumerate().skip(i).step_by(threads).map(|(n, o)| (n, read(o.as_ref()))).collect::<Vec<_>>());
    read.into_iter().flatten().collect::<std::collections::BTreeMap<_, _>>().into_values().collect()
}

/// The names that `objects` have an address of and none of them has.
fn missing<'o>(objects: &[Object<'o>]) -> crate::fast::HashSet<&'o str> {
    let has: crate::fast::HashSet<&str> = objects.iter().flat_map(|o| &o.symbols).filter(|(_, section, _, outside)| *outside && *section > 0).map(|(name, ..)| *name).collect();
    objects.iter().flat_map(|o| wanted(o).into_iter().zip(&o.symbols)).filter(|(wanted, (name, ..))| *wanted && !has.contains(name)).map(|(_, (name, ..))| *name).collect()
}

/// Adds the small C library's `object` to a program's others. (In a program made small, the code of it is one part right
/// after another.)
fn add_small_c<'o>(objects: &mut Vec<Object<'o>>, object: &'o [u8]) -> Done<()> {
    let mut object = read(object)?;
    let close = objects.iter().flat_map(|o| &o.sections).flatten().filter(|s| s.part == Part::Code).all(|s| s.align == 1);
    object.sections.iter_mut().flatten().filter(|s| close && s.part == Part::Code).for_each(|s| s.align = 1);
    objects.push(object);
    Ok(())
}

/// Where each section goes in its part, one after another; how big each part is.
fn laid_out(objects: &mut [Object]) -> [usize; 4] {
    let mut sizes = [0usize; 4];
    for section in objects.iter_mut().flat_map(|o| &mut o.sections).flatten() {
        let size = &mut sizes[section.part as usize];
        // (one with nothing in it takes no room, for where it would start either)
        section.at = if section.size == 0 { *size } else { size.next_multiple_of(section.align) };
        *size = section.at + section.size;
    }
    sizes
}

/// What each object has for the others: which part it's in, and where.
type Known<'o> = HashMap<&'o str, (Part, usize)>;

fn known<'o>(objects: &[Object<'o>]) -> Done<Known<'o>> {
    let mut known: Known = HashMap::default();
    known.reserve(objects.iter().map(|o| o.symbols.len()).sum());
    for object in objects {
        for (name, section, value, outside) in &object.symbols {
            if !outside || *section <= 0 {
                continue;
            }
            let Some(Some(s)) = object.sections.get(*section as usize - 1) else { return Err(format!("where {name} is")) };
            if known.insert(name, (s.part, s.at + *value as usize)).is_some() {
                return Err(format!("{name} is defined twice"));
            }
        }
    }
    Ok(known)
}

/// The bytes of an object's sections, and where whole addresses are in them.
type Filled = (Vec<Vec<u8>>, Vec<u32>);

/// `object`'s code and data, the addresses in it filled in; and where whole addresses are, which change with where the
/// program is loaded: at `base`. `place` says how far from there something in a part is, `outside` where what no
/// object has is.
fn filled_in(object: &Object, wanted: &[bool], known: &Known, base: u64, place: &(dyn Fn((Part, usize)) -> usize + Sync), outside: &(dyn Fn(&str) -> Option<usize> + Sync)) -> Done<Filled> {
    // (none: nothing in the program has an address of it)
    let mut places: Vec<Option<u32>> = Vec::with_capacity(object.symbols.len());
    for (n, (name, section, value, _)) in object.symbols.iter().enumerate() {
        places.push(match *section {
            0 if wanted[n] => Some(match known.get(name) {
                Some(at) => place(*at),
                None => outside(name).ok_or_else(|| format!("where {name} is"))?,
            } as u32),
            section if section > 0 => object.sections.get(section as usize - 1).and_then(|s| s.as_ref()).map(|s| place((s.part, s.at + *value as usize)) as u32),
            _ => None,
        });
    }
    let (mut all, mut whole) = (Vec::new(), Vec::new());
    for section in object.sections.iter().flatten().filter(|s| s.part != Part::Zeros) {
        let mut bytes = section.bytes.to_vec();
        let start = place((section.part, section.at));
        for address in section.addresses.chunks_exact(10) {
            let (at, symbol, kind) = (u32_at(address, 0)? as usize, u32_at(address, 4)? as usize, u16_at(address, 8)?);
            let to = places.get(symbol).copied().flatten().ok_or("an address of nothing")? as usize;
            match kind {
                // (IMAGE_REL_AMD64_ADDR64)
                1 => {
                    let field = bytes.get_mut(at..at + 8).ok_or("an address outside its section")?;
                    let plus = u64::from_le_bytes(field.try_into().expect("8 bytes"));
                    field.copy_from_slice(&(base + to as u64).wrapping_add(plus).to_le_bytes());
                    whole.push((start + at) as u32);
                }
                // (IMAGE_REL_AMD64_REL32 to REL32_5: from the end of the instruction, so many bytes after it)
                4..=9 => {
                    let field = bytes.get_mut(at..at + 4).ok_or("an address outside its section")?;
                    let plus = i32::from_le_bytes(field.try_into().expect("4 bytes"));
                    let from = start + at + 4 + (kind - 4) as usize;
                    field.copy_from_slice(&(to as i32).wrapping_sub(from as i32).wrapping_add(plus).to_le_bytes());
                }
                _ => return Err(format!("an address of kind {kind}")),
            }
        }
        all.push(bytes);
    }
    Ok((all, whole))
}

/// Puts what `objects` have for `part` in the file `out`, where the part starts at `start`; `with` is between them.
fn put(out: &mut Vec<u8>, objects: &[Object], filled: &[Filled], part: Part, start: usize, with: u8) {
    for (object, (bytes, _)) in objects.iter().zip(filled) {
        let own = object.sections.iter().flatten().filter(|s| s.part != Part::Zeros);
        for (section, bytes) in own.zip(bytes).filter(|(s, _)| s.part == part && s.size > 0) {
            out.resize(start + section.at, with);
            out.extend(bytes);
        }
    }
}

/// The program for 64-bit Linux made of `objects` and what they call of the small C library for it, whose `printf` has
/// to know `forms` (none: they have what they call); it starts at `_start`, or at `main` if there's none. There's nothing
/// beside it: no library, and no program that would load one. What nothing writes to is with its code, as is the start
/// of the file: one piece of it goes to memory as it is, and its data, a page further on there, is right after that in
/// the file.
pub fn link_linux<O: AsRef<[u8]> + Sync>(objects: &[O], forms: Option<crate::small_c::Forms>) -> Done<Vec<u8>> {
    const BASE: u64 = 0x40_0000;
    let mut read = read_all(objects)?;
    let own_c = match forms {
        Some(forms) => {
            let mut functions: Vec<&str> = missing(&read).into_iter().collect();
            functions.sort_unstable();
            Some(crate::small_c::linux_object(&functions, forms).ok_or_else(|| format!("{} of C's library", crate::small_c::not_on_linux(&functions).join(", ")))?)
        }
        None => None,
    };
    if let Some(object) = &own_c {
        add_small_c(&mut read, object)?;
    }
    let sizes = laid_out(&mut read);
    let known = known(&read)?;

    // where each part is, from where the program is loaded: after the file's header and the list of what goes to memory
    // (that, the data, and that the stack is never run), its code and what's only read; its data
    let written = sizes[1] + sizes[2] > 0;
    let header = 64 + 56 * (2 + usize::from(written));
    let align = |part: Part| read.iter().flat_map(|o| &o.sections).flatten().filter(|s| s.part == part && s.size > 0).map(|s| s.align).max().unwrap_or(1);
    let code_at = header.next_multiple_of(align(Part::Code));
    let fixed_at = (code_at + sizes[0]).next_multiple_of(align(Part::Fixed));
    let first = if sizes[3] == 0 { code_at + sizes[0] } else { fixed_at + sizes[3] };
    // (as far into its page there as it is in the file)
    let data_file = first.next_multiple_of(align(Part::Data).max(align(Part::Zeros)));
    let data_at = data_file.next_multiple_of(PAGE) + data_file % PAGE;
    let zeros_at = (data_at + sizes[1]).next_multiple_of(align(Part::Zeros));
    let data_size = if sizes[2] == 0 { sizes[1] } else { zeros_at + sizes[2] - data_at };
    let starts = [code_at, data_at, zeros_at, fixed_at];
    let place = |(part, at): (Part, usize)| starts[part as usize] + at;
    let filled = crate::fast::abreast(read.len(), |i| filled_in(&read[i], &wanted(&read[i]), &known, BASE, &place, &|_| None));
    let filled: Vec<Filled> = filled.into_iter().collect::<Done<_>>()?;
    let entry = ["_start", "main"].iter().find_map(|name| known.get(name)).filter(|(part, _)| *part == Part::Code).map(|at| place(*at)).ok_or("there's no `main`")?;

    let mut out: Vec<u8> = Vec::with_capacity(data_file + sizes[1]);
    // (64 bits, its lowest byte first, for the x86-64, at a place of its own)
    out.extend(b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0\x02\0\x3e\0\x01\0\0\0");
    for n in [BASE + entry as u64, 64, 0] {
        out.extend(n.to_le_bytes());
    }
    out.extend(0u32.to_le_bytes());
    for n in [64u16, 56, 2 + u16::from(written), 64, 0, 0] {
        out.extend(n.to_le_bytes());
    }
    let mut goes = |kind: u32, may: u32, file: usize, at: u64, in_file: usize, size: usize, align: usize| {
        out.extend(kind.to_le_bytes());
        out.extend(may.to_le_bytes());
        for n in [file as u64, at, at, in_file as u64, size as u64, align as u64] {
            out.extend(n.to_le_bytes());
        }
    };
    // (PT_LOAD: read and run; read and write. PT_GNU_STACK: read and write)
    goes(1, 5, 0, BASE, first, first, PAGE);
    if written {
        goes(1, 6, data_file, BASE + data_at as u64, sizes[1], data_size, PAGE);
    }
    goes(0x6474_e551, 6, 0, 0, 0, 0, 16);
    out.resize(code_at, 0xcc);
    put(&mut out, &read, &filled, Part::Code, code_at, 0xcc);
    if sizes[3] > 0 {
        out.resize(fixed_at, 0);
        put(&mut out, &read, &filled, Part::Fixed, fixed_at, 0);
    }
    if sizes[1] > 0 {
        out.resize(data_file, 0);
        put(&mut out, &read, &filled, Part::Data, data_file, 0);
    }
    // (the header's word for how much of it goes to memory)
    debug_assert_eq!(out.len(), if sizes[1] > 0 { data_file + sizes[1] } else { first });
    Ok(out)
}

/// The program made of `objects`, which starts at its function `main`; or, with `exports`, the DLL of that name
/// that has those functions for programs. `library` says which DLL a function that none of them has is from. With
/// `small_c`, a program that uses no more of C's library than `small_c` has gets that, and not `msvcrt.dll` (its
/// `printf` the whole one, or not).
/// `ready` is the code of the runtime's functions made ahead that it calls (see `crate::ready`).
pub fn link<O: AsRef<[u8]> + Sync>(objects: &[O], ready: Option<&crate::ready::Linked>, library: &(dyn Fn(&str) -> String + Sync), exports: Option<(&str, &[String])>, small_c: Option<crate::small_c::Forms>) -> Done<Vec<u8>> {
    let mut read = read_all(objects)?;
    if let Some(ready) = ready {
        let code = Section { part: Part::Code, at: 0, size: ready.code.len(), align: 64, bytes: &ready.code, addresses: &ready.addresses };
        read.push(Object { sections: vec![Some(code)], symbols: ready.symbols.iter().map(|(name, section, at, outside)| (name.as_str(), *section, *at, *outside)).collect() });
    }

    // (what the program needs of C's library, if that's all there)
    let own_c = if let Some(forms) = small_c {
        let named = missing(&read);
        let threads = named.contains("CreateThread");
        let functions: Vec<&str> = named.into_iter().filter(|name| library(name) == "msvcrt.dll").collect();
        crate::small_c::object(&functions, forms, threads)
    } else {
        None
    };
    if let Some(object) = &own_c {
        add_small_c(&mut read, object)?;
    }
    let library = |name: &str| match crate::small_c::dll_of(name) {
        Some(dll) if own_c.is_some() => dll.to_string(),
        _ => library(name),
    };

    let sizes = laid_out(&mut read);
    let known = known(&read)?;

    // the functions the program's code calls that none of them has: only these are imported
    let wanted: Vec<Vec<bool>> = crate::fast::abreast(read.len(), |i| wanted(&read[i]));
    let mut imports: Vec<(&str, bool)> = Vec::new();
    let mut numbers: HashMap<&str, u32> = HashMap::default();
    for (object, wanted) in read.iter().zip(&wanted) {
        for ((name, ..), _) in object.symbols.iter().zip(wanted).filter(|(_, wanted)| **wanted) {
            let function = name.strip_prefix("__imp_").unwrap_or(name);
            if known.contains_key(name) {
                continue;
            }
            let number = *numbers.entry(function).or_insert_with(|| {
                imports.push((function, false));
                imports.len() as u32 - 1
            });
            imports[number as usize].1 |= function.len() == name.len();
        }
    }
    let table = imported(&imports, &library);

    // the program's layout: its code, the jumps to what it imports, the table of that; its data. What nothing writes
    // to goes after the code or after the other data, wherever the file is the shorter for it (a part of the file is
    // whole pieces: there's often room left in one), and with the code if it's as long either way
    let jumps_at = sizes[0].next_multiple_of(2);
    let mut jump_places = vec![0; imports.len()];
    let mut end = jumps_at;
    for ((_, called), place) in imports.iter().zip(&mut jump_places) {
        *place = PAGE + end;
        end += if *called { 6 } else { 0 };
    }
    let table_at = end.next_multiple_of(16);
    let imported_end = if imports.is_empty() { end } else { table_at + table.size };
    let exports_at = imported_end.next_multiple_of(4);
    let exported = match exports {
        // (code comes first in the program: where it is doesn't depend on the table)
        Some((name, functions)) => exported(name, functions, PAGE + exports_at, &|f| match known.get(f) {
            Some((Part::Code, at)) => Ok((PAGE + at) as u32),
            _ => Err(format!("where {f} is")),
        })?,
        None => Vec::new(),
    };
    let code_size = if exported.is_empty() { imported_end } else { exports_at + exported.len() };
    let after = |size: usize| if sizes[3] == 0 { size } else { size.next_multiple_of(16) + sizes[3] };
    let takes = |code: usize, data: usize| (code.next_multiple_of(PIECE) + data.next_multiple_of(PIECE), code.div_ceil(PAGE) + data.div_ceil(PAGE));
    let with_code = takes(after(code_size), sizes[1]) <= takes(code_size, after(sizes[1]));
    let (code_all, data_all) = if with_code { (after(code_size), sizes[1]) } else { (code_size, after(sizes[1])) };
    let data_at = (PAGE + code_all).next_multiple_of(PAGE);
    let fixed_at = if with_code { PAGE + code_size.next_multiple_of(16) } else { data_at + sizes[1].next_multiple_of(16) };
    let zeros_at = data_at + data_all.next_multiple_of(16);
    let data_size = if sizes[2] == 0 { data_all } else { data_all.next_multiple_of(16) + sizes[2] };
    let starts = [PAGE, data_at, zeros_at, fixed_at];
    let place = |(part, at): (Part, usize)| starts[part as usize] + at;
    let slot = |number: u32| PAGE + table_at + table.slots[number as usize];
    // (`SURF_SIZES=1`: how many bytes each function takes, with what's between it and the next)
    if std::env::var_os("SURF_SIZES").is_some() {
        let mut all: Vec<(usize, &str)> = known.iter().filter(|(_, (part, _))| *part == Part::Code).map(|(name, at)| (place(*at), *name)).collect();
        all.sort();
        all.push((PAGE + sizes[0], ""));
        all.windows(2).for_each(|w| eprintln!("SIZE {} {}", w[1].0 - w[0].0, w[0].1));
        eprintln!("PARTS code {} imports {} data {} zeros {} fixed {} all {code_all} {data_all}", sizes[0], imported_end - sizes[0], sizes[1], sizes[2], sizes[3]);
    }

    // (an imported function's: the jump to it, or where its address is, which the system fills in)
    let outside = |name: &str| match name.strip_prefix("__imp_") {
        Some(function) => numbers.get(function).map(|n| slot(*n)),
        None => numbers.get(name).map(|n| jump_places[*n as usize]),
    };
    let filled: Vec<Done<Filled>> = crate::fast::abreast(read.len(), |i| filled_in(&read[i], &wanted[i], &known, BASE, &place, &outside));
    let filled: Vec<Filled> = filled.into_iter().collect::<Done<_>>()?;
    let entry = match exports {
        Some(_) => 0,
        None => known.get("main").filter(|(part, _)| *part == Part::Code).map(|at| place(*at)).ok_or("there's no `main`")?,
    };

    // the file
    let mut whole: Vec<u32> = filled.iter().flat_map(|(_, whole)| whole.iter().copied()).collect();
    whole.sort_unstable();
    let moved = moved(&whole);
    let moved_at = (data_at + data_size).next_multiple_of(PAGE);
    let mut sections: Vec<(&[u8; 8], usize, usize, u32)> = vec![(b".text\0\0\0", PAGE, code_all, 0x6000_0020)];
    if data_size > 0 {
        sections.push((b".data\0\0\0", data_at, data_size, 0xC000_0040));
    }
    if !moved.is_empty() {
        sections.push((b".reloc\0\0", moved_at, moved.len(), 0x4200_0040));
    }
    let image = sections.last().map(|(_, at, size, _)| (at + size).next_multiple_of(PAGE)).expect("code at least");
    let code_file = code_all.next_multiple_of(PIECE);
    let data_file = data_all.next_multiple_of(PIECE);
    let mut out: Vec<u8> = Vec::with_capacity(PIECE + code_file + data_file + moved.len().next_multiple_of(PIECE));
    out.extend(DOS);
    out.extend(b"PE\0\0");
    out.extend(0x8664u16.to_le_bytes());
    out.extend((sections.len() as u16).to_le_bytes());
    // (no time: the same program is the same file)
    out.extend([0; 12]);
    out.extend(0xf0u16.to_le_bytes());
    // (an executable that can be anywhere in 64 bits; a DLL)
    out.extend(if exports.is_some() { 0x2022u16 } else { 0x22 }.to_le_bytes());
    let mut numbers = |bytes: &[(u64, usize)]| bytes.iter().for_each(|(n, size)| out.extend(&n.to_le_bytes()[..*size]));
    numbers(&[
        (0x20b, 2),
        (14, 2),
        (code_file as u64, 4),
        ((data_file + moved.len().next_multiple_of(PIECE)) as u64, 4),
        (0, 4),
        (entry as u64, 4),
        (PAGE as u64, 4),
        (BASE, 8),
        (PAGE as u64, 4),
        (PIECE as u64, 4),
        // (Windows Vista or later)
        (6, 4),
        (0, 4),
        (6, 4),
        (0, 4),
        (image as u64, 4),
        (PIECE as u64, 4),
        (0, 4),
        // (a console's)
        (3, 2),
        // (loaded anywhere, its data never run)
        (0x8160, 2),
        (0x10_0000, 8),
        (0x1000, 8),
        (0x10_0000, 8),
        (0x1000, 8),
        (0, 4),
        (16, 4),
    ]);
    // (where the table of what's imported is, the addresses in what moves, and the slots the system fills in)
    for directory in 0..16 {
        let (at, size) = match directory {
            0 if !exported.is_empty() => (PAGE + exports_at, exported.len()),
            1 if !imports.is_empty() => (PAGE + table_at, table.list),
            5 if !moved.is_empty() => (moved_at, moved.len()),
            12 if !imports.is_empty() => (PAGE + table_at + table.first_slot, table.slots_size),
            _ => (0, 0),
        };
        numbers(&[(at as u64, 4), (size as u64, 4)]);
    }
    let mut from = PIECE;
    for (name, at, size, flags) in &sections {
        let in_file = match flags {
            0xC000_0040 => data_file,
            _ => size.next_multiple_of(PIECE),
        };
        out.extend(*name);
        for n in [*size, *at, in_file, if in_file == 0 { 0 } else { from }, 0, 0, 0] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(flags.to_le_bytes());
        from += in_file;
    }
    if out.len() > PIECE {
        return Err("more sections than there's room for".to_string());
    }
    out.resize(PIECE, 0);

    // (between functions, code that stops the program)
    let fill = |out: &mut Vec<u8>, part: Part, start: usize, with: u8| put(out, &read, &filled, part, start, with);
    fill(&mut out, Part::Code, PIECE, 0xcc);
    out.resize(PIECE + jumps_at, 0xcc);
    for (number, (_, called)) in imports.iter().enumerate() {
        if *called {
            let after = jump_places[number] + 6;
            out.extend([0xff, 0x25]);
            out.extend(((slot(number as u32) as i32) - after as i32).to_le_bytes());
        }
    }
    if !imports.is_empty() {
        out.resize(PIECE + table_at, 0xcc);
        out.extend(table.bytes(PAGE + table_at));
    }
    if !exported.is_empty() {
        out.resize(PIECE + exports_at, 0);
        out.extend(&exported);
    }
    if with_code {
        fill(&mut out, Part::Fixed, PIECE + fixed_at - PAGE, 0);
    }
    out.resize(PIECE + code_file, 0);
    fill(&mut out, Part::Data, PIECE + code_file, 0);
    if !with_code {
        fill(&mut out, Part::Fixed, PIECE + code_file + fixed_at - data_at, 0);
    }
    out.resize(PIECE + code_file + data_file, 0);
    out.extend(&moved);
    out.resize(out.len().next_multiple_of(PIECE), 0);
    Ok(out)
}

/// What a program that isn't for Windows, or for one too old, does with it: says so.
const DOS: &[u8; 0x80] = b"MZ\x90\0\x03\0\0\0\x04\0\0\0\xff\xff\0\0\xb8\0\0\0\0\0\0\0\x40\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x80\0\0\0\
\x0e\x1f\xba\x0e\0\xb4\x09\xcd\x21\xb8\x01\x4c\xcd\x21This program cannot be run in DOS mode.\r\r\n$\0\0\0\0\0\0\0";

/// The table of what's imported.
struct Table {
    /// each DLL's name and the numbers of the functions from it
    libraries: Vec<(String, Vec<u32>)>,
    names: Vec<String>,
    /// how long the list of DLLs is
    list: usize,
    first_slot: usize,
    slots_size: usize,
    /// where each function's address goes
    slots: Vec<usize>,
    size: usize,
}

fn imported(imports: &[(&str, bool)], library: &dyn Fn(&str) -> String) -> Table {
    let mut libraries: Vec<(String, Vec<u32>)> = Vec::new();
    for (number, (name, _)) in imports.iter().enumerate() {
        let from = library(name);
        match libraries.iter_mut().find(|(l, _)| *l == from) {
            Some((_, functions)) => functions.push(number as u32),
            None => libraries.push((from, vec![number as u32])),
        }
    }
    // the addresses first (each DLL's end with a 0), the list of DLLs, their functions' names' places, the names
    let slots_size = 8 * libraries.iter().map(|(_, functions)| functions.len() + 1).sum::<usize>();
    let mut slots = vec![0; imports.len()];
    let mut at = 0;
    for (_, functions) in &libraries {
        for number in functions {
            slots[*number as usize] = at;
            at += 8;
        }
        at += 8;
    }
    let list = 20 * (libraries.len() + 1);
    let names: usize = libraries.iter().map(|(l, _)| (l.len() + 1).next_multiple_of(2)).sum::<usize>() + imports.iter().map(|(name, _)| (name.len() + 3).next_multiple_of(2)).sum::<usize>();
    // (the list is on 4 bytes, the places on 8)
    let size = 2 * slots_size + list.next_multiple_of(8) + names;
    Table { libraries, names: imports.iter().map(|(name, _)| name.to_string()).collect(), list, first_slot: list.next_multiple_of(8), slots_size, slots: slots.into_iter().map(|s| s + list.next_multiple_of(8)).collect(), size }
}

impl Table {
    /// The table, `start` from where the program is loaded.
    fn bytes(&self, start: usize) -> Vec<u8> {
        let places_at = self.first_slot + self.slots_size;
        let names_at = places_at + self.slots_size;
        let mut names: Vec<u8> = Vec::new();
        let mut places: Vec<u8> = Vec::with_capacity(self.slots_size);
        let mut list: Vec<u8> = Vec::with_capacity(self.first_slot);
        for (library, functions) in &self.libraries {
            let own = places.len();
            for number in functions {
                places.extend(((start + names_at + names.len()) as u64).to_le_bytes());
                // (where it may be in the DLL's list: not known)
                names.extend([0, 0]);
                names.extend(self.names[*number as usize].as_bytes());
                names.push(0);
                names.resize(names.len().next_multiple_of(2), 0);
            }
            places.extend([0; 8]);
            for n in [start + places_at + own, 0, 0, start + names_at + names.len(), start + self.first_slot + own] {
                list.extend((n as u32).to_le_bytes());
            }
            names.extend(library.as_bytes());
            names.push(0);
            names.resize(names.len().next_multiple_of(2), 0);
        }
        list.resize(self.first_slot, 0);
        // (the slots start as the places of the names)
        let out = [list, places.clone(), places, names].concat();
        debug_assert_eq!(out.len(), self.size);
        out
    }
}

/// The table of the functions the DLL called `library` has for programs, `start` from where it's loaded; `place`
/// says where each is.
fn exported(library: &str, functions: &[String], start: usize, place: &dyn Fn(&str) -> Done<u32>) -> Done<Vec<u8>> {
    // (looked up by halves: in the order of their bytes)
    let mut functions: Vec<&str> = functions.iter().map(String::as_str).collect();
    functions.sort_unstable();
    functions.dedup();
    let count = functions.len();
    let (places_at, names_at, order_at) = (40, 40 + 4 * count, 40 + 8 * count);
    let text_at = order_at + 2 * count;
    let mut text = library.as_bytes().to_vec();
    text.push(0);
    let (mut places, mut names) = (Vec::new(), Vec::new());
    for f in &functions {
        places.extend(place(f)?.to_le_bytes());
        names.extend(((start + text_at + text.len()) as u32).to_le_bytes());
        text.extend(f.as_bytes());
        text.push(0);
    }
    let mut out = Vec::with_capacity(text_at + text.len());
    // (no time or version; the numbers of the functions start at 1)
    for n in [0, 0, 0, start + text_at, 1, count, count, start + places_at, start + names_at, start + order_at] {
        out.extend((n as u32).to_le_bytes());
    }
    out.extend(places);
    out.extend(names);
    (0..count as u16).for_each(|n| out.extend(n.to_le_bytes()));
    out.extend(text);
    Ok(out)
}

/// The list of the whole addresses in the program, which are at `places` (in order): for each page of it, where
/// in the page they are.
fn moved(places: &[u32]) -> Vec<u8> {
    let mut out = Vec::new();
    for page in places.chunk_by(|a, b| a / PAGE as u32 == b / PAGE as u32) {
        let count = page.len().next_multiple_of(2);
        out.extend((page[0] / PAGE as u32 * PAGE as u32).to_le_bytes());
        out.extend((8 + 2 * count as u32).to_le_bytes());
        // (IMAGE_REL_BASED_DIR64)
        page.iter().for_each(|at| out.extend((0xA000 | (at % PAGE as u32) as u16).to_le_bytes()));
        out.resize(out.len() + 2 * (count - page.len()), 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(text: &str) -> Vec<u8> {
        crate::assembler::assemble(text).unwrap()
    }

    /// A call from one object to another, an imported function and data: each ends up where it's said to be.
    #[test]
    fn joins_objects() {
        let first = object("extrn other:proc\nextrn puts:proc\n.data\nword1 dq main\n.code\npublic main\nmain proc\n    call other\n    call puts\n    ret\nmain endp\nend\n");
        let second = object(".code\npublic other\nother proc\n    ret\nother endp\nend\n");
        let out = link(&[first, second], None, &|_| "msvcrt.dll".to_string(), None, None).unwrap();
        assert_eq!(out.len() % PIECE, 0);
        let to = |at: usize| PIECE + at + 5 + u32_at(&out, PIECE + at + 1).unwrap() as usize;
        assert_eq!((out[PIECE], out[to(0)]), (0xe8, 0xc3), "the other object's function");
        assert_eq!(out[to(5)..to(5) + 2], [0xff, 0x25], "a jump to the imported function");
        assert!(out.windows(12).any(|w| w == b"puts\0\0msvcrt"), "its name and its DLL's");
        let whole = (BASE + PAGE as u64).to_le_bytes();
        assert!(out.windows(8).any(|w| w == whole), "the address of `main`");
    }

    /// What's only read is in one section with the code, 16 bytes aligned: a program with no other data has no other.
    #[test]
    fn fixed_data_is_with_the_code() {
        let one = object("extrn there:byte\n.const\nalign 16\nwide db 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7\n.code\npublic main\nmain proc\n    lea rcx, [wide]\n    lea rdx, [there]\n    ret\nmain endp\nend\n");
        let other = object(".const\npublic there\nthere db \"a text\",0\nend\n");
        let out = link(&[one.clone(), other.clone()], None, &|_| String::new(), None, None).unwrap();
        let header = u32_at(&out, 60).unwrap() as usize;
        assert_eq!((out[header + 6], out.len()), (1, 2 * PIECE), "one section, one piece of the file");
        let to = |at: usize| PIECE + at + 7 + u32_at(&out, PIECE + at + 3).unwrap() as usize;
        assert_eq!((&out[to(0)..to(0) + 16], to(0) % 16), (&[7u8; 16][..], 0));
        assert_eq!(&out[to(7)..to(7) + 7], b"a text\0");
        // (and with data that's written to: there or here, where the file is the shorter)
        let written = object(".data\npublic counted\ncounted dd 1\nend\n");
        let out = link(&[one, other, written], None, &|_| String::new(), None, None).unwrap();
        assert!(out.windows(7).any(|w| w == b"a text\0") && out.len() <= 3 * PIECE);
    }

    /// A program for Linux: its code where the file's header says, its data a page on in memory and right after in the file.
    #[test]
    fn makes_programs_for_linux() {
        let one = object("extrn puts:proc\n.const\nhello db \"hello\",0\n.data\nalign 8\ncount dq hello\n.data?\nroom db 8 dup(?)\n.code\npublic main\nmain proc\n    mov rdi, qword ptr [count]\n    mov qword ptr [room], rdi\n    call puts\n    ret\nmain endp\nend\n");
        let out = link_linux(&[one], Some(crate::small_c::Forms::Plain)).unwrap();
        assert!(out.starts_with(b"\x7fELF") && out.len() < 2048, "{}", out.len());
        let n = |at: usize| u64::from_le_bytes(out[at..at + 8].try_into().unwrap());
        // (the code goes to memory from the start of the file; the data as far into its page as in the file)
        assert_eq!((n(64 + 8), n(64 + 16)), (0, 0x40_0000));
        let (file, at, in_file, size) = (n(120 + 8), n(120 + 16), n(120 + 32), n(120 + 40));
        assert_eq!((file % 4096, file + in_file), (at % 4096, out.len() as u64));
        assert!(at / 4096 > (0x40_0000 + n(64 + 32) - 1) / 4096 && size > in_file, "never on a page with code");
        let hello = n(file as usize) - 0x40_0000;
        assert_eq!(&out[hello as usize..][..6], b"hello\0");
        assert_eq!(out[24 + 2], 0x40, "it starts in its code");
        assert!(link_linux(&[object("extrn qsort:proc\n.code\npublic main\nmain proc\n    call qsort\n    ret\nmain endp\nend\n")], Some(crate::small_c::Forms::Plain)).unwrap_err().contains("qsort"));
    }

    /// What it doesn't know is an error, for another linker to do, never a wrong program.
    #[test]
    fn says_what_it_does_not_know() {
        let none = |_: &str| String::new();
        assert!(link(&[vec![1, 2, 3]], None, &none, None, None).is_err());
        let main = object(".code\npublic main\nmain proc\n    ret\nmain endp\nend\n");
        assert!(link(&[main.clone(), main.clone()], None, &none, None, None).unwrap_err().contains("twice"));
        let mut other = main.clone();
        let at = other.windows(5).position(|w| w == b".text").unwrap();
        other[at..at + 5].copy_from_slice(b".tls$");
        assert!(link(&[other], None, &none, None, None).unwrap_err().contains(".tls$"));
        for cut in 0..main.len() {
            let _ = link(&[main[..cut].to_vec()], None, &none, None, None);
        }
    }
}
