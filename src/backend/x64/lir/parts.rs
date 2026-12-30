//! What's left of a loop over small numbers after its vector rounds, done as one round of half a vector and one of a quarter.
//!
//! Bytes go 16 to a vector, so up to 15 of them are left to the loop itself, and an array of 12 has no round at all. The same
//! round does with 8 bytes, and with 4: they're read into the lower part of a register, the rest of it 0, and only that part's
//! written. What's added up of the lanes above is taken out first, where it may not be 0 (a mask of `a[i] < 5`, say), and for the
//! greatest the lanes read fill those above.
//!
//! ```text
//! c[i] = (a[i] * 77 + b[i] * 179) >> 8    12 elements: 12 rounds of one  ->  a round of 8, one of 4
//! ```
use super::*;

/// Whether an instruction's lanes go by those at the same place in what it's given, `bytes` bytes to a lane or fewer.
fn in_place(word: &str, bytes: i64) -> bool {
    let word = word.trim_start_matches('v');
    if word == "psadbw" {
        return bytes >= 8;
    }
    !(word.starts_with("punpck") || word.starts_with("pack") || word.starts_with("psh") || word.ends_with("dq") || word.ends_with('q') && bytes < 8)
}

/// The rounds of less than a vector that are worth doing after those of `plan`: how many bytes each reads of an array.
pub(super) fn parts(plan: &Plan, cpu: Cpu) -> Vec<i64> {
    let ints = !plan.real && !plan.float && plan.apart() <= 2 && plan.size <= 4;
    if !ints || cpu > Cpu::Avx2 || !plan.stops.is_empty() || plan.lag.is_some() || plan.refs.iter().any(|r| r.stride != 1) {
        return Vec::new();
    }
    let folds = plan.folds.iter().all(|(_, how, _)| matches!(how, Fold::Sum | Fold::Bytes | Fold::Count | Fold::Most(_)));
    let known = |bytes: i64| {
        plan.values.iter().all(|value| match value {
            LanesOf::Load(_) | LanesOf::Splat(_) | LanesOf::Number(_) | LanesOf::Bin(..) | LanesOf::Shift { .. } | LanesOf::Not(_) | LanesOf::Mask { .. } | LanesOf::Ones { .. } => true,
            LanesOf::Plain(word, ..) | LanesOf::By(word, ..) => in_place(word, bytes),
            _ => false,
        })
    };
    let all: &[i64] = if cpu == Cpu::Avx2 { &[16, 8, 4] } else { &[8, 4] };
    if !folds { Vec::new() } else { all.iter().copied().take_while(|bytes| known(*bytes)).collect() }
}

/// Of each value, whether its lanes are 0 where those read are.
fn nothing_of_nothing(values: &[Lanes]) -> Vec<bool> {
    let mut none = vec![false; values.len()];
    for (i, value) in values.iter().enumerate() {
        none[i] = match value {
            LanesOf::Load(_) => true,
            LanesOf::Splat(Op::I(c)) | LanesOf::Number(c) => *c == 0,
            LanesOf::Bin(VBin::And | VBin::Mul, a, b) => none[*a] || none[*b],
            LanesOf::Bin(VBin::Add | VBin::Sub | VBin::Or | VBin::Xor, a, b) => none[*a] && none[*b],
            LanesOf::Plain(word, a, b) => match *word {
                "pand" | "pmullw" | "pmulhuw" | "pmaddwd" => none[*a] || none[*b],
                _ if word.starts_with("pcmp") => false,
                "pandn" => none[*b],
                _ => none[*a] && none[*b],
            },
            LanesOf::Shift { a, .. } | LanesOf::By(_, a, _) => none[*a],
            _ => false,
        };
    }
    none
}

/// The move of `part` bytes between memory and a vector register.
fn moving(part: i64, vex: bool) -> &'static str {
    match (part, vex) {
        (16, _) => "vmovdqu",
        (8, true) => "vmovq",
        (8, false) => "movq",
        (_, true) => "vmovd",
        _ => "movd",
    }
}

impl VectorCode {
    /// Vector register `i` = `part` bytes from memory, the rest of it 0.
    pub(super) fn part_read(&mut self, part: i64, i: usize, mem: String) {
        self.line(format!("{} xmm{i}, {mem}", moving(part, self.cpu == Cpu::Avx2)));
    }

    /// Memory = the lowest `part` bytes of vector register `i`.
    pub(super) fn part_written(&mut self, part: i64, i: usize, mem: String) {
        self.line(format!("{} {mem}, xmm{i}", moving(part, self.cpu == Cpu::Avx2)));
    }

    /// Register 13 = the lowest `part` bytes of register `i`, and 0.
    fn part_alone(&mut self, part: i64, i: usize) {
        match (part, self.cpu == Cpu::Avx2) {
            (16, _) => self.line(format!("vmovdqa xmm13, xmm{i}")),
            (8, true) => self.line(format!("vmovq xmm13, xmm{i}")),
            (8, false) => self.line(format!("movq xmm13, xmm{i}")),
            // (as the highest four: which lane it's in makes no difference to a sum)
            (_, true) => self.line(format!("vpslldq xmm13, xmm{i}, 12")),
            _ => {
                self.copy(13, i);
                self.line("pslldq xmm13, 12".to_string());
            }
        }
    }

    /// Register 13 = the lowest `part` bytes of register `i`, over and over.
    fn part_repeated(&mut self, part: i64, i: usize) {
        self.line(match (part, self.cpu == Cpu::Avx2) {
            (16, _) => format!("vperm2i128 ymm13, ymm{i}, ymm{i}, 0"),
            (8, true) => format!("vpbroadcastq ymm13, xmm{i}"),
            (_, true) => format!("vpbroadcastd ymm13, xmm{i}"),
            (8, false) => format!("pshufd xmm13, xmm{i}, 68"),
            _ => format!("pshufd xmm13, xmm{i}, 0"),
        });
    }

    /// The folds `folds` of a round of `part` bytes: each value's register is `place`'s, each fold's the `first`th and on.
    pub(super) fn part_folded(&mut self, part: i64, k: &Kernel, place: &[usize], first: usize) {
        let width = vector_bytes(self.cpu);
        let none = nothing_of_nothing(&k.values);
        for (n, fold) in k.folds.iter().enumerate() {
            let (acc, mut from) = (first + n, place[fold.value]);
            if let Fold::Most(most) = fold.how {
                // (0 is no greater than any number without a sign)
                if !(none[fold.value] && most.greatest && most.word.starts_with("pmaxu")) {
                    self.part_repeated(part, from);
                    from = 13;
                }
                self.plain(most.word, width, acc, acc, from);
                continue;
            }
            if !none[fold.value] {
                self.part_alone(part, from);
                from = 13;
            }
            if fold.how == Fold::Bytes {
                self.zero(15);
                match self.cpu {
                    Cpu::Avx2 => self.line(format!("vpsadbw ymm15, ymm15, ymm{from}")),
                    _ => self.line(format!("psadbw xmm15, xmm{from}")),
                }
                from = 15;
            }
            let op = if fold.how == Fold::Count { VBin::Sub } else { fold_op(fold.how) };
            self.bin(op, if k.size == 8 { 8 } else { 4 }, width, acc, acc, from);
        }
    }
}
