// "adjusted": built for the CPU's AVX2; the program is the same.
#[cfg(not(variant))]
const N: usize = 4_000_000;
#[cfg(not(variant))]
const ROUNDS: usize = 1;
#[cfg(variant)]
const N: usize = 200_000;
#[cfg(variant)]
const ROUNDS: usize = 20;

fn sift(a: &mut [u64], start: usize, end: usize) {
    let mut root = start;
    let value = a[root];
    loop {
        let mut child = 2 * root + 1;
        if child >= end {
            break;
        }
        if child + 1 < end && a[child] < a[child + 1] {
            child += 1;
        }
        if a[child] <= value {
            break;
        }
        a[root] = a[child];
        root = child;
    }
    a[root] = value;
}

fn main() {
    let mut x: u64 = 88172645463325252;
    let mut hash: u64 = 0;
    for _ in 0..ROUNDS {
        let mut a = Vec::new();
        for _ in 0..N {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            a.push(x);
        }
        for i in (0..N / 2).rev() {
            sift(&mut a, i, N);
        }
        for end in (1..N).rev() {
            a.swap(0, end);
            sift(&mut a, 0, end);
        }
        for v in &a {
            hash = hash.wrapping_mul(31).wrapping_add(*v);
        }
    }
    println!("{hash}");
}
