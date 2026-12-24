// "adjusted": built for the CPU's AVX2; the program is the same. (`wrapping_add`: a plain `+`
// wraps the same way in this build.)
#[cfg(not(variant))]
type Number = u32;
#[cfg(variant)]
type Number = u64;
const N: usize = 100_000;
const ROUNDS: usize = 100_000;

fn sum(a: &[Number]) -> Number {
    a.iter().fold(0, |s: Number, x| s.wrapping_add(*x))
}

fn main() {
    let mut a: Vec<Number> = Vec::new();
    let mut x: u64 = 88172645463325252;
    for _ in 0..N {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        a.push(x as Number);
    }
    let mut total: Number = 0;
    for round in 0..ROUNDS {
        a[round % N] = round as Number;
        total = total.wrapping_mul(3).wrapping_add(sum(&a));
    }
    println!("{total}");
}
