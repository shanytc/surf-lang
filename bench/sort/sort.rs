// See sort.sf. Adjusted: sort_unstable, which needs no second array.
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

const MANY: usize = 10_000_000;

fn main() {
    let mut random = Random(88172645463325252);
    let mut v: Vec<u64> = Vec::new();
    for i in 0..MANY {
        let n = random.next();
        v.push(if !VARIANT { n } else if n % 100 == 0 { n >> 40 } else { i as u64 });
    }
    if cfg!(adjusted) { v.sort_unstable() } else { v.sort() }
    let check = v.iter().fold(0u64, |c, n| c.wrapping_mul(31).wrapping_add(*n));
    println!("{} {} {check}", v[0], v[MANY / 2]);
}
