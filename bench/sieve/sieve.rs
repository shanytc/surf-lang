// "adjusted": built for the CPU's AVX2; the program is the same.
#[cfg(not(variant))]
const N: usize = 5_000_000;
#[cfg(not(variant))]
const ROUNDS: usize = 20;
#[cfg(variant)]
const N: usize = 50_000_000;
#[cfg(variant)]
const ROUNDS: usize = 2;

fn main() {
    let mut total: u64 = 0;
    for round in 0..ROUNDS {
        let mut prime = vec![true; N + 1];
        let mut i = 2;
        while i * i <= N {
            if prime[i] {
                for j in (i * i..=N).step_by(i) {
                    prime[j] = false;
                }
            }
            i += 1;
        }
        for (i, p) in prime[..=N - round].iter().enumerate().skip(2) {
            if *p {
                total += i as u64;
            }
        }
    }
    println!("{total}");
}
