// See wordcount.sf. Adjusted: a quick hash without a seed, and keys that are parts of the text
// instead of copies of the words.
use std::collections::HashMap;
use std::fmt::Write;
const VARIANT: bool = cfg!(variant);

struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

const MANY: usize = 8_000_000;
const WORDS: u64 = if VARIANT { 1_000_000 } else { 5000 };

#[cfg(adjusted)]
struct Quick(u32);
#[cfg(adjusted)]
impl Default for Quick {
    fn default() -> Self { Quick(2166136261) }
}
#[cfg(adjusted)]
impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 { (self.0 as u64).wrapping_mul(0x9E3779B97F4A7C15) }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes { self.0 = (self.0 ^ *b as u32).wrapping_mul(16777619) }
    }
}

fn main() {
    let mut random = Random(88172645463325252);
    let mut text = String::new();
    for i in 0..MANY {
        write!(text, "w{}", random.next() % WORDS).unwrap();
        text.push(if i % 12 == 11 { '\n' } else { ' ' });
    }
    #[cfg(adjusted)]
    let mut counts: HashMap<&str, i32, std::hash::BuildHasherDefault<Quick>> = HashMap::default();
    #[cfg(not(adjusted))]
    let mut counts: HashMap<String, i32> = HashMap::new();
    for word in text.split_whitespace() {
        *counts.entry(word.into()).or_insert(0) += 1;
    }
    let (best, most) = counts.iter().min_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0))).unwrap();
    println!("{} {} {best} {most}", text.len(), counts.len());
}
