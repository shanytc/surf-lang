// See bytes.sf. Adjusted: counted in bytes, 255 at a time (as many as a byte counts), which are then added up.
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

const SIZE: usize = 1_000_000;
const ROUNDS: usize = 2000;

#[cfg(adjusted)]
fn count(data: &[u8], byte: u8) -> usize {
    let few = |part: &[u8]| part.iter().map(|&b| if VARIANT { b < byte } else { b == byte } as u8).sum::<u8>() as usize;
    data.chunks(255).map(few).sum()
}

#[cfg(not(adjusted))]
fn count(data: &[u8], byte: u8) -> usize {
    if VARIANT {
        data.iter().filter(|&&b| b < byte).count()
    } else {
        data.iter().filter(|&&b| b == byte).count()
    }
}

fn main() {
    let mut random = Random(88172645463325252);
    let data: Vec<u8> = (0..SIZE).map(|_| (random.next() >> 24) as u8).collect();
    let total: usize = (0..ROUNDS).map(|r| count(&data, r as u8)).sum();
    println!("{total}");
}
