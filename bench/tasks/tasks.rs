// The common tasks, in Rust: `tasks ints MANY PASSES`, `tasks sort MANY PASSES`, `tasks csv MANY PASSES`, of text and numbers made
// here. Each does its work once untimed, then PASSES times: prints a checksum of what came out, and the milliseconds a pass took.
use std::time::Instant;

fn next(x: &mut u64) -> u64 {
    *x ^= *x << 13;
    *x ^= *x >> 7;
    *x ^= *x << 17;
    *x
}

fn made_ints(many: usize, x: &mut u64) -> Vec<u8> {
    let mut text = Vec::with_capacity(many * 10 + 64);
    for _ in 0..many {
        text.extend_from_slice((next(x) % 1_000_000_000).to_string().as_bytes());
        text.push(b'\n');
    }
    text
}

fn made_csv(many: usize, x: &mut u64) -> Vec<u8> {
    let parts = ["Ka", "Lo", "Mir", "Sten", "Va", "Ohr", "Be", "Tun", "Are", "Qui", "Nor", "Ely"];
    let names: Vec<String> = (0..154)
        .map(|i| {
            let many = next(x) % 4 + 1;
            let mut name = String::new();
            for _ in 0..many {
                name.push_str(parts[(next(x) % 12) as usize]);
            }
            name + &format!(" {i}")
        })
        .collect();
    let mut text = Vec::with_capacity(many * 32 + 64);
    for _ in 0..many {
        text.extend_from_slice(names[(next(x) % 154) as usize].as_bytes());
        text.push(b';');
        let t = (next(x) % 2001) as i32 - 1000;
        if t < 0 {
            text.push(b'-');
        }
        text.extend_from_slice(format!("{}.{}\n", t.abs() / 10, t.abs() % 10).as_bytes());
    }
    text
}

fn ints(text: &[u8]) -> u64 {
    let (mut sum, mut n) = (0u64, 0u64);
    for &b in text {
        let c = b.wrapping_sub(48);
        if c < 10 {
            n = n * 10 + u64::from(c);
        } else {
            sum += n;
            n = 0;
        }
    }
    sum
}

fn radix_sort<'a>(mut v: &'a mut [u64], mut spare: &'a mut [u64], counts: &mut [u32; 65536]) {
    for shift in [0, 16, 32, 48] {
        counts.fill(0);
        for &x in v.iter() {
            counts[(x >> shift) as usize & 65535] += 1;
        }
        let mut at = 0;
        for c in counts.iter_mut() {
            at += std::mem::replace(c, at);
        }
        for &x in v.iter() {
            let c = &mut counts[(x >> shift) as usize & 65535];
            spare[*c as usize] = x;
            *c += 1;
        }
        std::mem::swap(&mut v, &mut spare);
    }
}

#[derive(Clone, Copy, Default)]
struct Station<'a> {
    name: &'a [u8],
    hash: u64,
    sum: i64,
    count: i32,
    low: i32,
    high: i32,
}

fn csv<'a>(text: &'a [u8], table: &mut [Station<'a>; 4096]) -> i32 {
    table.fill(Station::default());
    let mut stations = 0;
    let mut p = 0;
    while p < text.len() {
        let from = p;
        let mut hash = 0u64;
        while text[p] != b';' {
            hash = (hash ^ u64::from(text[p])).wrapping_mul(0x9E3779B97F4A7C15);
            p += 1;
        }
        let name = &text[from..p];
        p += 1;
        let minus = text[p] == b'-';
        p += usize::from(minus);
        let mut t = 0;
        while text[p] != b'.' {
            t = t * 10 + i32::from(text[p]) - 48;
            p += 1;
        }
        t = t * 10 + i32::from(text[p + 1]) - 48;
        p += 3;
        if minus {
            t = -t;
        }
        let mut at = (hash >> 52) as usize;
        while table[at].count != 0 && !(table[at].hash == hash && table[at].name == name) {
            at = (at + 1) & 4095;
        }
        let s = &mut table[at];
        if s.count == 0 {
            *s = Station { name, hash, sum: 0, count: 0, low: t, high: t };
            stations += 1;
        }
        s.count += 1;
        s.sum += i64::from(t);
        s.low = s.low.min(t);
        s.high = s.high.max(t);
    }
    stations
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (many, passes): (usize, u32) = (args[2].parse().unwrap(), args[3].parse().unwrap());
    let mut x = 88172645463325252u64;
    let mut spent = 0.0;
    let mut timed = |i: u32, work: &mut dyn FnMut()| {
        let from = Instant::now();
        work();
        if i > 0 {
            spent += from.elapsed().as_secs_f64() * 1000.0;
        }
    };
    match args[1].as_str() {
        "ints" => {
            let text = made_ints(many, &mut x);
            let mut sum = 0;
            for i in 0..=passes {
                timed(i, &mut || sum += ints(&text));
            }
            println!("sum={sum}");
        }
        "sort" => {
            let (mut v, mut spare) = (vec![0u64; many], vec![0u64; many]);
            let mut counts = Box::new([0u32; 65536]);
            let mut check = 0u64;
            for i in 0..=passes {
                v.iter_mut().for_each(|v| *v = next(&mut x));
                timed(i, &mut || radix_sort(&mut v, &mut spare, &mut counts));
                v.iter().for_each(|v| check = check.wrapping_mul(31).wrapping_add(*v));
            }
            println!("check={check}");
        }
        "csv" => {
            let text = made_csv(many, &mut x);
            let mut table = Box::new([Station::default(); 4096]);
            let mut stations = 0;
            for i in 0..=passes {
                timed(i, &mut || stations = csv(&text, &mut table));
            }
            let all = |f: fn(&Station) -> i64| table.iter().map(f).sum::<i64>();
            println!("stations={stations} count={} sum={} low={} high={}", all(|s| i64::from(s.count)), all(|s| s.sum), all(|s| i64::from(s.low)), all(|s| i64::from(s.high)));
        }
        _ => std::process::exit(2),
    }
    println!("{:.3} ms", spent / f64::from(passes));
}
