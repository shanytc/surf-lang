// See algorithms.cpp: the same six jobs with Rust's own functions. (Its library has no next permutation: written out here,
// as C++'s does it; and no partial sort: the least 100 are put first, then sorted.)
// "adjusted": sorted by keys, worked out once for each number.
const VARIANT: bool = cfg!(variant);
const ADJUSTED: bool = cfg!(adjusted);

struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn numbers(&mut self, n: usize, below: u64) -> Vec<i32> {
        (0..n).map(|_| ((self.next() >> 33) % below) as i32).collect()
    }
}

#[derive(Clone, Copy)]
struct Order {
    id: i64,
    price: i32,
    count: i32,
}

fn next_permutation(p: &mut [i32]) -> bool {
    let Some(i) = p.windows(2).rposition(|w| w[0] < w[1]) else {
        p.reverse();
        return false;
    };
    let j = p.iter().rposition(|&x| x > p[i]).unwrap();
    p.swap(i, j);
    p[i + 1..].reverse();
    true
}

fn main() {
    let mut random = Random(88172645463325252);
    if !VARIANT {
        let mut v = random.numbers(3_000_000, 1_000_000_000);
        if ADJUSTED {
            let mut keys: Vec<u64> = v.iter().map(|&a| (((a % 1000) as u64) << 32) | a as u64).collect();
            keys.sort_unstable();
            for (to, key) in v.iter_mut().zip(&keys) {
                *to = *key as i32;
            }
        } else {
            v.sort_unstable_by_key(|&a| (a % 1000, a));
        }
        println!("{} {} {}", v[0], v[1_500_000], v[2_999_999]);

        let mut w = random.numbers(8_000_000, 1_000_000_000);
        let mut m = w.clone();
        m.select_nth_unstable(4_000_000);
        println!("{}", m[4_000_000]);
        w.select_nth_unstable(100);
        w[..100].sort_unstable();
        println!("{} {}", w[0], w[99]);

        let mut u = random.numbers(8_000_000, 20);
        u.retain(|a| a % 5 != 0);
        u.dedup();
        for a in u.iter_mut() {
            *a = *a * 3 + 1;
        }
        println!("{} {} {}", u.len(), u.iter().sum::<i32>(), u.iter().filter(|&&a| a > 30).count());

        let mut p = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
        let mut up = 0;
        loop {
            up += (p[0] < p[9]) as i32;
            if !next_permutation(&mut p) {
                break;
            }
        }
        println!("{up}");

        v.sort_unstable();
        let mut places = 0i64;
        for _ in 0..3_000_000 {
            let key = ((random.next() >> 33) % 1_000_000_000) as i32;
            places += v.partition_point(|&a| a < key) as i64;
        }
        println!("{places}");
    } else {
        let mut orders: Vec<Order> = (0..2_000_000).map(|i| Order { id: i as i64, price: ((random.next() >> 33) % 100_000) as i32, count: i % 7 }).collect();
        orders.sort_by_key(|o| o.price);
        let mut sum = 0i64;
        for o in &orders {
            sum = sum * 31 % 1_000_000_007 + o.id + o.count as i64;
        }
        println!("{} {} {}", orders[0].price, orders[1_000_000].id, sum);
    }
}
