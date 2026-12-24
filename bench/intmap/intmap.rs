// See intmap.sf. Adjusted: a quick hash without a seed, in place of the standard SipHash.
use std::collections::HashMap;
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

const MANY: usize = 4_000_000;
const KEYS: u64 = 1_048_576;

#[cfg(adjusted)]
#[derive(Default, Clone)]
struct Quick(u64);
#[cfg(adjusted)]
impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 { self.0 }
    fn write(&mut self, _: &[u8]) { unreachable!() }
    fn write_u64(&mut self, n: u64) {
        let h = n.wrapping_mul(0xD6E8FEB86659FD93);
        self.0 = h ^ (h >> 32);
    }
}
#[cfg(adjusted)]
type Map = HashMap<u64, u64, std::hash::BuildHasherDefault<Quick>>;
#[cfg(not(adjusted))]
type Map = HashMap<u64, u64>;

fn key(n: u64) -> u64 {
    if VARIANT { n } else { n.wrapping_mul(0x9E3779B97F4A7C15) }
}

fn main() {
    let mut random = Random(88172645463325252);
    let mut m = Map::default();
    for _ in 0..MANY {
        *m.entry(key(random.next() % KEYS)).or_insert(0) += 1;
    }
    let (mut found, mut sum) = (0u64, 0u64);
    for _ in 0..MANY {
        let n = m.get(&key(random.next() % (2 * KEYS))).copied().unwrap_or(0);
        found += (n > 0) as u64;
        sum += n;
    }
    println!("{} {found} {sum}", m.len());
}
