// See queues.sf. "adjusted": built for the CPU's AVX2; the program is the same.
use std::collections::VecDeque;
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

fn flood(random: &mut Random, w: usize, h: usize) -> i64 {
    let mut far: Vec<i32> = (0..w * h).map(|_| if random.next() % 100 < 30 { -2 } else { -1 }).collect();
    let mut q: VecDeque<u32> = VecDeque::new();
    far[0] = 0;
    q.push_back(0);
    let mut sum = 0i64;
    while let Some(at) = q.pop_front() {
        let at = at as usize;
        let d = far[at] + 1;
        sum += d as i64;
        let x = at % w;
        if x > 0 && far[at - 1] == -1 {
            far[at - 1] = d;
            q.push_back((at - 1) as u32);
        }
        if x + 1 < w && far[at + 1] == -1 {
            far[at + 1] = d;
            q.push_back((at + 1) as u32);
        }
        if at >= w && far[at - w] == -1 {
            far[at - w] = d;
            q.push_back((at - w) as u32);
        }
        if at + w < w * h && far[at + w] == -1 {
            far[at + w] = d;
            q.push_back((at + w) as u32);
        }
    }
    sum
}

fn greatest(random: &mut Random, n: usize, k: usize) -> i64 {
    let v: Vec<i32> = (0..n).map(|_| (random.next() >> 40) as i32).collect();
    let mut q: VecDeque<u32> = VecDeque::new();
    let mut sum = 0i64;
    for i in 0..n {
        while let Some(&last) = q.back() {
            if v[last as usize] > v[i] {
                break;
            }
            q.pop_back();
        }
        q.push_back(i as u32);
        if q[0] as usize + k <= i {
            q.pop_front();
        }
        if i + 1 >= k {
            sum += v[q[0] as usize] as i64;
        }
    }
    sum
}

fn round(n: i32, times: i32) -> i64 {
    let mut q: VecDeque<i32> = (0..n).collect();
    let mut sum = 0i64;
    for i in 0..times {
        let first = q.pop_front().unwrap();
        sum += first as i64;
        q.push_back((first + i) & 1048575);
    }
    sum
}

fn main() {
    let mut random = Random(88172645463325252);
    if VARIANT {
        println!("{}", round(1000, 30_000_000));
    } else {
        println!("{}", flood(&mut random, 3000, 2000));
        println!("{}", greatest(&mut random, 5_000_000, 1000));
    }
}
