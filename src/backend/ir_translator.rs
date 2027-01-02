use crate::frontend::names::Name;
use crate::fast::HashMap;
use crate::backend::dialect::{Dialect, Syntax};
use crate::backend::target::{Os, Target};
use crate::backend::{x64, x86};
use crate::frontend::types::Types;
use crate::frontend::within::Within;
use crate::frontend::{IRNode, Type};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    JavaScript,
    /// MASM: ml.exe (32-bit) or ml64.exe (64-bit), Windows only
    MASM32,
    /// NASM: every target
    NASM,
    /// FASM: Windows and Linux (it can't write macOS Mach-O files)
    FASM,
}

/// How much the compiler optimizes (C's `-O` levels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Opt {
    /// `-O0`: the quickest to build: values in registers, and what's cheap to find left out (64-bit
    /// targets; see `x64::lir`), or one simple pattern per operation (32-bit ones)
    O0,
    /// `-O1`: all of `-O2` but doing several rounds of a loop at once (64-bit targets), or cheap
    /// improvements: constants used directly, conditions as compare-and-jump, and the peephole
    /// clean-ups (32-bit ones)
    O1,
    /// `-O2` (the default): everything that makes the code faster (on 32-bit targets, also constants
    /// folded and carried through, code that can't run left out, and variables kept in registers)
    #[default]
    O2,
    /// `-O3`: the same as `-O2`
    O3,
    /// `-Os`: as `-O3`, choosing the shorter code where `-O3` chooses the faster: `idiv` to divide,
    /// loops neither unrolled nor done several elements at a time, and only functions shorter than
    /// a call (or called from one place) put in place of their calls
    Os,
}

impl Opt {
    /// The level as the command line writes it: `-O0`, `-O1`, `-O2`.
    pub fn name(self) -> &'static str {
        match self {
            Opt::O0 => "-O0",
            Opt::O1 => "-O1",
            Opt::O2 => "-O2",
            Opt::O3 => "-O3",
            Opt::Os => "-Os",
        }
    }

    /// The level of `-O<text>` (`-O` alone is `-O2`).
    pub fn parse(text: &str) -> Option<Opt> {
        match text {
            "0" => Some(Opt::O0),
            "1" => Some(Opt::O1),
            "" | "2" => Some(Opt::O2),
            "3" => Some(Opt::O3),
            "s" => Some(Opt::Os),
            _ => None,
        }
    }
}

/// The x86 instruction sets the program may use (`--cpu`, like gcc's `-march`): what's faster
/// with wider vector registers is done with them, and the program checks as it starts that the
/// CPU has them (stopping with an error if not). Every level gives the same results.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Cpu {
    /// any: SSE2, which every 64-bit x86 CPU has, and AVX2 in the loops and the math functions that gain by it, where
    /// the program finds as it starts that its CPU has it (the default)
    #[default]
    Any,
    /// SSE2 only: 128-bit vectors
    Sse2,
    /// AVX2 (Intel since 2013, AMD since 2015): 256-bit vectors, and the fused multiply-add
    /// (FMA3) the same CPUs have
    Avx2,
    /// AVX-512 (F, BW, DQ and VL): 512-bit vectors
    Avx512,
}

impl Cpu {
    /// The name `--cpu` takes.
    pub fn name(self) -> &'static str {
        match self {
            Cpu::Any => "any",
            Cpu::Sse2 => "sse2",
            Cpu::Avx2 => "avx2",
            Cpu::Avx512 => "avx512",
        }
    }

    /// The level as the program's start-up check counts it (see `common::CPU_CHECK`).
    pub fn level(self) -> u32 {
        match self {
            Cpu::Any | Cpu::Sse2 => 0,
            Cpu::Avx2 => 1,
            Cpu::Avx512 => 2,
        }
    }

    /// The best level the CPU this compiler runs on has (`--cpu native`).
    pub fn native() -> Cpu {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        {
            if std::arch::is_x86_feature_detected!("avx512f")
                && std::arch::is_x86_feature_detected!("avx512bw")
                && std::arch::is_x86_feature_detected!("avx512dq")
                && std::arch::is_x86_feature_detected!("avx512vl")
            {
                return Cpu::Avx512;
            }
            if std::arch::is_x86_feature_detected!("avx2") {
                return Cpu::Avx2;
            }
        }
        Cpu::Sse2
    }
}

impl std::str::FromStr for Cpu {
    type Err = String;

    /// `any`, `sse2`, `avx2`, `avx512` or `native` (this machine's), in any case.
    fn from_str(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "any" => Ok(Cpu::Any),
            "sse2" | "x86-64" => Ok(Cpu::Sse2),
            "avx2" | "x86-64-v3" => Ok(Cpu::Avx2),
            "avx512" | "avx-512" | "x86-64-v4" => Ok(Cpu::Avx512),
            "native" => Ok(Cpu::native()),
            _ => Err(format!("unknown cpu `{name}` (expected any, sse2, avx2, avx512 or native)")),
        }
    }
}

/// What the generated assembly assembles into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    /// An object file (COFF, ELF or Mach-O), to be linked.
    #[default]
    Object,
    /// A finished Windows executable, no linker needed (FASM only).
    Executable,
}

impl Backend {
    /// Every assembler backend.
    pub const ALL: [Backend; 3] = [Backend::MASM32, Backend::NASM, Backend::FASM];

    /// Short lowercase name, as accepted by `--backend`.
    pub fn name(self) -> &'static str {
        match self {
            Backend::MASM32 => "masm",
            Backend::NASM => "nasm",
            Backend::FASM => "fasm",
            Backend::JavaScript => "javascript",
        }
    }

    /// Whether this backend can generate code for `target`.
    pub fn supports_target(self, target: Target) -> bool {
        match self {
            Backend::MASM32 => target.os == Os::Windows,
            Backend::NASM => true,
            Backend::FASM => target.os != Os::MacOs,
            Backend::JavaScript => false,
        }
    }

    /// Whether this backend can produce `format` for `target`.
    pub fn supports(self, target: Target, format: Format) -> bool {
        self.supports_target(target)
            && match format {
                Format::Object => true,
                Format::Executable => self == Backend::FASM && target.os == Os::Windows,
            }
    }

    /// The backend `--backend` defaults to on `target`: MASM on Windows, NASM elsewhere.
    pub fn default_for(target: Target) -> Backend {
        if target.os == Os::Windows { Backend::MASM32 } else { Backend::NASM }
    }

    pub(crate) fn syntax(self) -> Syntax {
        match self {
            Backend::MASM32 => Syntax::Masm,
            Backend::NASM => Syntax::Nasm,
            Backend::FASM => Syntax::Fasm,
            Backend::JavaScript => unreachable!("the JavaScript backend has no assembler syntax"),
        }
    }
}

impl std::str::FromStr for Backend {
    type Err = String;

    /// Parse a backend name (case-insensitive): `masm` (or `masm32`), `nasm`, `fasm`.
    fn from_str(name: &str) -> Result<Self, String> {
        match name.to_ascii_lowercase().as_str() {
            "masm" | "masm32" => Ok(Backend::MASM32),
            "nasm" => Ok(Backend::NASM),
            "fasm" => Ok(Backend::FASM),
            _ => Err(format!("unknown backend `{name}` (expected masm, nasm or fasm)")),
        }
    }
}

pub struct IRTranslator;

impl IRTranslator {
    /// Generate 32-bit Windows assembly that assembles into an object file.
    pub fn translate(
        nodes: &[IRNode],
        functions: &HashMap<Name, (Vec<(Name, Type)>, Type)>,
        backend: Backend) -> (String, Vec<String>) {
        Self::translate_for(nodes, functions, backend, Target::WINDOWS_X86, Format::Object)
    }

    /// Generate assembly for `backend` and `target` that assembles into `format`.
    /// Panics if the combination isn't supported (see `Backend::supports`).
    pub fn translate_for(
        nodes: &[IRNode],
        functions: &HashMap<Name, (Vec<(Name, Type)>, Type)>,
        backend: Backend,
        target: Target,
        format: Format) -> (String, Vec<String>) {
        Self::translate_opt(nodes, functions, backend, target, format, Opt::default())
    }

    /// Like `translate_for`, optimized as much as `opt` says.
    pub fn translate_opt(
        nodes: &[IRNode],
        functions: &HashMap<Name, (Vec<(Name, Type)>, Type)>,
        backend: Backend,
        target: Target,
        format: Format,
        opt: Opt) -> (String, Vec<String>) {
        Self::translate_cpu(nodes, functions, backend, target, format, opt, Cpu::default())
    }

    /// Like `translate_opt`, for a CPU with the instruction sets of `cpu`.
    pub fn translate_cpu(
        nodes: &[IRNode],
        functions: &HashMap<Name, (Vec<(Name, Type)>, Type)>,
        backend: Backend,
        target: Target,
        format: Format,
        opt: Opt,
        cpu: Cpu) -> (String, Vec<String>) {
        Self::translate_all(nodes.to_vec(), functions.clone(), backend, target, format, opt, cpu).expect("a program read whole")
    }

    /// Like `translate_cpu`, for a program that's of no more use after. None if it comes to a library's method left
    /// without its body: it's to be read again, whole (see `preprocess::Options`).
    pub fn translate_all(
        nodes: Vec<IRNode>,
        functions: HashMap<Name, (Vec<(Name, Type)>, Type)>,
        backend: Backend,
        target: Target,
        format: Format,
        opt: Opt,
        cpu: Cpu) -> Option<(String, Vec<String>)> {
        let mut nodes = nodes;
        if target.os != Os::Linux {
            crate::frontend::optimize::without_linux(&mut nodes);
        }
        // (the runtime's functions made ahead: all of them, see `ready`)
        let making = crate::ready::making();
        let mut varying: crate::fast::HashSet<Name> = Default::default();
        let others = if making {
            nodes.retain(|n| !matches!(n, IRNode::Function { body, .. } if crate::frontend::optimize::called_without(body).is_some()));
            varying = crate::frontend::optimize::told_of_floats(&nodes, &Within::of(&nodes));
            Default::default()
        } else {
            crate::frontend::optimize::drop_unreached(&mut nodes, target)?
        };
        crate::fast::done("what's used found");
        // (the libraries' choices between speed and size made: see `optimize::speed`)
        let shared = crate::frontend::runtime::SHARED_LIBRARIES.iter().map(|(start, _)| *start).find(|start| functions.contains_key(format!("{start}exp").as_str()));
        // (its math functions for CPUs with AVX2 and FMA too, unless the program is made to be small:
        // see `by_cpu`)
        let twice = if target.is_64_bit() && cpu == Cpu::Any && opt >= Opt::O1 && opt != Opt::Os && shared.is_none() {
            crate::frontend::by_cpu::math_by_cpu(&nodes, &functions)
        } else {
            None
        };
        let (mut chosen, mut functions) = twice.unwrap_or((nodes, functions));
        let pointer = if target.is_64_bit() { 8 } else { 4 };
        // (what each has, looked at once)
        let mut within = Within::of(&chosen);
        crate::fast::done("what's in each");
        crate::frontend::optimize::speed(&mut chosen, &within, opt != Opt::Os, target.is_64_bit() && cpu >= Cpu::Avx2, shared.is_some(), target.os == Os::Linux, pointer);
        crate::fast::done("chosen: speed");
        // (loops that ask whether they're at the edge: the rounds between by themselves, see `edges`)
        if opt >= Opt::O2 && opt != Opt::Os {
            crate::frontend::edges::edges(&mut chosen, &within);
        }
        crate::fast::done("chosen: edges");
        // (its loops through lists made quick: see `list_loops`)
        let mut chosen = if opt >= Opt::O1 && target.is_64_bit() { crate::frontend::list_loops::list_loops(chosen, &within, 8, opt == Opt::Os) } else { chosen };
        crate::fast::done("chosen: list loops");
        // (what a round writes and the next one reads kept in a variable: see `carried`)
        if opt >= Opt::O1 && target.is_64_bit() {
            crate::frontend::carried::carried(&mut chosen, &within);
            // (and how long something has held, by where it began: see `streaks`)
            if opt != Opt::Os {
                crate::frontend::streaks::streaks(&mut chosen, &within);
            }
        }
        // (and what they strike out in big arrays, a piece at a time: see `strikes`; in the smallest code, where it takes more
        // than the loop itself, only those it makes several times as fast)
        crate::frontend::strikes::strikes(&mut chosen, if opt == Opt::Os { crate::frontend::strikes::HUGE } else { 0 });
        crate::fast::done("chosen: carried, streaks, strikes");
        // (what every caller of a function tells it the same built into it: see `told`)
        if opt >= Opt::O1 && target.is_64_bit() && functions.contains_key("main") && crate::incremental::is_alone(&chosen) {
            crate::frontend::told::build_in(&mut chosen, &mut functions);
        }
        let functions = &functions;
        crate::fast::done("chosen: told");
        // (a function that gives the same in every round of a loop called once, before it: see `once`)
        if opt >= Opt::O1 && !making {
            crate::frontend::once::once(&mut chosen, &within);
        }
        // the types of the program as written: the optimizer and the code generators use the same
        crate::fast::done("chosen by processor and speed");
        crate::incremental::functions(&chosen);
        crate::fast::done("who calls whom kept");
        let mut types = Types::infer(&chosen);
        crate::fast::done("types: found");
        if opt >= Opt::O1 {
            crate::frontend::recursion::loops(&mut chosen, &mut within, &mut types, target.is_64_bit(), match opt {
                Opt::Os => crate::frontend::recursion::FOR_SHORT,
                _ => crate::frontend::recursion::FOR_SPEED,
            });
        }
        crate::fast::done("types: recursion");
        // (64-bit numbers handed over in registers: see `by_value`; a library's functions are others' to call)
        // (a program of C's functions always take them so: who calls one by its address knows only what C says)
        let of_c = |name: &str| name.ends_with(crate::frontend::clib::OWN);
        let always = opt < Opt::O1 && chosen.iter().any(|n| matches!(n, IRNode::Function { name, .. } if of_c(name)));
        let by_value = if (opt >= Opt::O1 || always) && target.is_64_bit() && shared.is_none() && functions.contains_key("main") {
            crate::frontend::by_value::plan(&chosen, &within, functions, &mut types, |name| crate::frontend::runtime::by_value(name) || always && !of_c(name))
        } else {
            Default::default()
        };
        types.share();
        crate::fast::done("types");
        // (bytes compared eight at a time: see `byte_loops`)
        if opt >= Opt::O2 && opt != Opt::Os && target.is_64_bit() {
            crate::frontend::byte_loops::byte_loops(&mut chosen, &within, &types);
        }
        crate::fast::done("optimized: bytes");
        // (and the texts of floats it makes: the runtime's code for others left out)
        if !crate::incremental::is_off() || !crate::frontend::optimize::told_of_floats(&chosen, &within).is_empty() {
            let kinds = crate::incremental::settle_bits("floats", crate::backend::common::float_kinds(&chosen, &types) as u64) as i64;
            crate::frontend::optimize::floats(&mut chosen, &within, kinds);
        }
        crate::fast::done("optimized: floats");
        if opt >= if target.is_64_bit() { Opt::O1 } else { Opt::O2 } {
            chosen = crate::frontend::optimize::optimize(chosen, &within, &types);
        }
        crate::fast::done("optimized: all");
        crate::frontend::by_value::apply(&mut chosen, &by_value);
        if crate::ready::is_used() {
            for name in chosen.iter().filter(|n| crate::ready::is_ready(n)).filter_map(|n| if let IRNode::Function { name, .. } = n { Some(name) } else { None }) {
                assert_eq!(crate::ready::get(name).or_else(|| crate::ready::library(name)).map(|f| f.by_value), Some(by_value.contains_key(name)), "{name}: how it's handed 64-bit numbers");
            }
        }
        let nodes = &chosen[..];
        crate::incremental::left(nodes);
        crate::fast::done("optimized");
        if backend == Backend::JavaScript {
            todo!("the JavaScript backend is not implemented");
        }
        assert!(
            backend.supports(target, format) || (backend, target, format) == (Backend::MASM32, Target::LINUX_X64, Format::Object),
            "the {} backend can't produce {format:?} for {target}", backend.name()
        );
        let mut dialect = Dialect::new(backend.syntax(), target, format);
        if making {
            x64::make_ready(nodes, functions, dialect, opt, cpu, &types, varying, &by_value.keys().cloned().collect());
            return Some(Default::default());
        }
        dialect.library = !functions.contains_key("main");
        dialect.shared = if dialect.library { shared } else { None };
        let peephole = |asm: String| if opt >= Opt::O1 { crate::backend::peephole::optimize(&asm, target.is_64_bit()) } else { asm };
        if !target.is_64_bit() {
            dialect.unicode = crate::backend::common::prints_unicode(nodes, &Within::of(nodes));
            let (asm, libs) = x86::generate(nodes, functions, dialect, opt, cpu, &types);
            return Some((peephole(asm), libs));
        }
        // (-Os: the program made with each weight of a call against a function's code in its
        // place, and the one with the fewest instructions kept; see `x64::lir::CALLS`)
        let weights: &[usize] = if opt == Opt::Os { &x64::CALLS } else { &x64::CALLS[1..2] };
        let limits: &[usize] = if opt == Opt::Os { &x64::ONCE_LIMITS } else { &x64::ONCE_LIMITS[..1] };
        let mut ways: Vec<(usize, usize)> = weights.iter().flat_map(|weight| limits.iter().map(move |limit| (*weight, *limit))).collect();
        // (a program built again: the way it was made in)
        if let Some(way) = crate::incremental::way().and_then(|way| ways.get(way)).copied() {
            ways = vec![way];
        }
        // (each function's code is tidied as it's made: see `x64::CodeGen::tidied`)
        let made: Vec<(usize, (usize, usize), String, Vec<String>)> = x64::generate(nodes, functions, &others, dialect, opt, cpu, &types, &ways, &|way, mut asm, libs| {
            // (one kept to be built again from is whole)
            if opt >= Opt::O1 && backend != Backend::FASM && !asm.is_empty() && crate::incremental::is_kept_whole(&asm) == Some(false) {
                asm = crate::backend::fold::fold(asm, dialect.syntax == Syntax::Masm, &crate::ready::named());
            }
            crate::fast::done("generated: folded");
            (if ways.len() > 1 { code_bytes(&asm) } else { 0 }, way, asm, libs)
        });
        let (_, way, asm, libs) = made.into_iter().min_by_key(|(bytes, ..)| *bytes).expect("a weight to try");
        crate::incremental::made_in_way(crate::incremental::way().unwrap_or_else(|| ways.iter().position(|w| *w == way).unwrap_or(0)), way);
        crate::fast::done("generated: the way chosen");
        // (what it was made from isn't waited for)
        let count = chosen.len();
        crate::fast::left((types, others, by_value, within));
        if crate::fast::is_one() {
            crate::fast::left(chosen);
        } else {
            crate::fast::aside(chosen, count);
        }
        Some((asm, libs))
    }
}

/// About how many bytes the instructions of 64-bit assembly `asm` take (to choose the shortest of
/// a few ways of making a program at `-Os`): a jump 2, a call 5, a push or pop 1 (2 with r8 to
/// r15), anything else 3, a byte more for a 64-bit register or r8 to r15, a byte more for memory,
/// and 4 more for a number or a distance beyond a byte's or a symbol's address.
pub fn code_bytes(asm: &str) -> usize {
    let mut total = 0;
    for line in asm.lines() {
        if !line.starts_with("    ") {
            continue;
        }
        let text = line.trim();
        let mnemonic = text.split_whitespace().next().unwrap_or_default();
        if text.is_empty() || matches!(mnemonic, "db" | "dw" | "dd" | "dq" | "align" | "section" | "global" | "extern" | "default") || text.starts_with(['.', ';']) || text.contains(" db ") || text.contains(" dd ") || text.contains(" dq ") {
            continue;
        }
        let operands = text[mnemonic.len()..].trim();
        let numbers = operands.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).filter(|w| !w.is_empty());
        let big = numbers.clone().any(|w| w.parse::<i64>().is_ok_and(|n| !(-128..=127).contains(&n)))
            || operands.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|w| w.starts_with("lit") || w.starts_with("sf_"));
        let rex = numbers.clone().any(|w| w.starts_with('r') && w.len() <= 4 && !w.starts_with("rel"));
        total += match mnemonic {
            // (to a label, near; to a function, 4 bytes for where: a tail call)
            m if m.starts_with('j') && !operands.starts_with("label_") && !operands.starts_with('.') => 5,
            m if m.starts_with('j') => 2,
            "call" => 5,
            "push" | "pop" => 1 + usize::from(rex && operands.starts_with("r") && operands.chars().nth(1).is_some_and(|c| c.is_ascii_digit())),
            _ => 3 + usize::from(rex) + usize::from(operands.contains('[')) + if big { 4 } else { 0 },
        };
    }
    total
}
