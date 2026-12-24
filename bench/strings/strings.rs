// See strings.sf.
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

const MANY: usize = 3_000_000;

fn main() {
    let mut random = Random(88172645463325252);
    let mut v: Vec<String> = Vec::new();
    for _ in 0..MANY {
        let n = random.next() % 10_000_000;
        v.push(if VARIANT { format!("a longer name, number id{n}") } else { format!("id{n}") });
    }
    let bytes: usize = v.iter().map(|s| s.len()).sum();
    let sevens = v.iter().filter(|s| s.ends_with('7')).count();
    println!("{bytes} {sevens}");
}
