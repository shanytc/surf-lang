// See random.sf: the same jobs. Rust's library has no random numbers, so the Mersenne Twister is written out here.
// "adjusted": the bits a limit has counted by one instruction (`leading_zeros`), and no check of an index known to be right.
const VARIANT: bool = cfg!(variant);
const ADJUSTED: bool = cfg!(adjusted);

struct Twister {
    state: [u32; 624],
    at: usize,
}

impl Twister {
    fn new(key: u32) -> Twister {
        let mut s = [0u32; 624];
        s[0] = 19650218;
        for i in 1..624 {
            s[i] = 1812433253u32.wrapping_mul(s[i - 1] ^ (s[i - 1] >> 30)).wrapping_add(i as u32);
        }
        let mut i = 1;
        for _ in 0..624 {
            s[i] = (s[i] ^ (s[i - 1] ^ (s[i - 1] >> 30)).wrapping_mul(1664525)).wrapping_add(key);
            i += 1;
            if i >= 624 {
                s[0] = s[623];
                i = 1;
            }
        }
        for _ in 0..623 {
            s[i] = (s[i] ^ (s[i - 1] ^ (s[i - 1] >> 30)).wrapping_mul(1566083941)).wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                s[0] = s[623];
                i = 1;
            }
        }
        s[0] = 0x80000000;
        Twister { state: s, at: 624 }
    }

    fn more(&mut self) {
        let s = &mut self.state;
        let twist = |a: u32, b: u32, c: u32| {
            let y = (a & 0x80000000) | (b & 0x7fffffff);
            c ^ (y >> 1) ^ ((b & 1).wrapping_neg() & 0x9908b0df)
        };
        for i in 0..227 {
            s[i] = twist(s[i], s[i + 1], s[i + 397]);
        }
        for i in 227..623 {
            s[i] = twist(s[i], s[i + 1], s[i - 227]);
        }
        s[623] = twist(s[623], s[0], s[396]);
        self.at = 0;
    }

    #[inline]
    fn next(&mut self) -> u32 {
        if self.at >= 624 {
            self.more();
        }
        let mut y = if ADJUSTED { unsafe { *self.state.get_unchecked(self.at) } } else { self.state[self.at] };
        self.at += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680;
        y ^= (y << 15) & 0xefc60000;
        y ^ (y >> 18)
    }

    #[inline]
    fn random(&mut self) -> f64 {
        let (a, b) = (self.next() >> 5, self.next() >> 6);
        (a as f64 * 67108864.0 + b as f64) * (1.0 / 9007199254740992.0)
    }

    #[inline]
    fn below(&mut self, n: u32) -> u32 {
        let shift = if ADJUSTED {
            n.leading_zeros()
        } else {
            let mut bits = 0;
            while bits < 32 && (n >> bits) != 0 {
                bits += 1;
            }
            32 - bits
        };
        loop {
            let r = self.next() >> shift;
            if r < n {
                return r;
            }
        }
    }

    fn shuffle(&mut self, v: &mut [i32]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i as u32 + 1) as usize);
        }
    }
}

fn main() {
    let mut g = Twister::new(42);
    if !VARIANT {
        let mut inside = 0;
        for _ in 0..20_000_000 {
            let x = g.random();
            let y = g.random();
            if x * x + y * y < 1.0 {
                inside += 1;
            }
        }
        println!("{inside}");

        let mut counts = [0i32; 7];
        for _ in 0..30_000_000 {
            counts[1 + g.below(6) as usize] += 1;
        }
        println!("{} {} {} {} {} {}", counts[1], counts[2], counts[3], counts[4], counts[5], counts[6]);

        let mut v: Vec<i32> = (0..1_000_000).collect();
        for _ in 0..5 {
            g.shuffle(&mut v);
        }
        println!("{} {} {}", v[0], v[500_000], v[999_999]);
    } else {
        let v: Vec<i32> = (0..10_000).map(|i| i * 7 % 1000).collect();
        let mut sum = 0i64;
        for _ in 0..5_000_000 {
            sum += v[g.below(10_000) as usize] as i64;
        }
        println!("{sum}");
        let mut mixed = 0i64;
        for _ in 0..16_000_000 {
            mixed ^= g.next() as i64;
        }
        println!("{mixed}");
        let mut w: Vec<i32> = (0..4_000_000).collect();
        g.shuffle(&mut w);
        println!("{} {} {}", w[0], w[2_000_000], w[3_999_999]);
    }
}
