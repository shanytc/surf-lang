// See text.sf. Adjusted: numbers written into the text (write!), not made strings first.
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

fn main() {
    let mut random = Random(88172645463325252);
    let mut text = String::new();
    if VARIANT {
        for _ in 0..60_000_000 {
            let n = random.next();
            text.push(if n % 32 == 0 { '\n' } else { (97 + (n % 26) as u8) as char });
        }
    } else {
        for i in 0..4_000_000 {
            let n = random.next();
            if cfg!(adjusted) {
                writeln!(text, "line {i}: {}", n % 1_000_000).unwrap();
            } else {
                text += "line ";
                text += &i.to_string();
                text += ": ";
                text += &(n % 1_000_000).to_string();
                text.push('\n');
            }
        }
    }
    let mut lines = 0;
    let mut check = 0u64;
    for b in text.bytes() {
        if b == b'\n' { lines += 1; }
        check = check.wrapping_mul(31).wrapping_add(b as u64);
    }
    println!("{} {lines} {check}", text.len());
}
