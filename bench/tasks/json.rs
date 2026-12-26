// JSON read into a document and written back, with sonic-rs: `json MANY PASSES`, of MANY objects made here, the same as json.sf's.
use std::fmt::Write;
use std::time::Instant;

struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn part(&mut self) -> &'static str {
        ["Ka", "Lo", "Mir", "Sten", "Va", "Ohr", "Be", "Tun", "Are", "Qui", "Nor", "Ely"][(self.next() % 12) as usize]
    }
    fn parts(&mut self, out: &mut String, many: u64) {
        for _ in 0..self.next() % many + 2 {
            out.push_str(self.part());
        }
    }
    fn float(&mut self, out: &mut String) {
        let (a, b, c) = (self.next() % 100000, self.next() % 10, self.next() % 9 + 1);
        write!(out, "{a}.{b}{c}").unwrap();
    }
}

fn make(many: usize) -> String {
    let (mut r, mut t) = (Random(88172645463325252), String::with_capacity(many * 512));
    t.push('[');
    for i in 0..many {
        if i > 0 {
            t.push(',');
        }
        write!(t, "{{\"id\":{i},\"name\":\"").unwrap();
        r.parts(&mut t, 3);
        t.push(' ');
        r.parts(&mut t, 4);
        write!(t, "\",\"email\":\"user{i}@example.com\",\"active\":{},\"score\":", r.next() & 1 == 1).unwrap();
        r.float(&mut t);
        t.push_str(",\"tags\":[");
        for k in 0..r.next() % 5 {
            write!(t, "{}\"{}\"", if k > 0 { "," } else { "" }, r.part()).unwrap();
        }
        write!(t, "],\"address\":{{\"street\":\"{}", r.next() % 1000).unwrap();
        t.push_str(if r.next() & 7 == 0 { " \\\"Old\\\" Road\\n" } else { " Main Street" });
        write!(t, "\",\"city\":\"{}", r.part()).unwrap();
        if r.next() & 3 == 0 {
            t.push('ë');
        }
        write!(t, "\",\"zip\":{}}},\"balance\":-", r.next() % 100000).unwrap();
        r.float(&mut t);
        t.push_str(",\"note\":null}");
    }
    t.push(']');
    t
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let text = make(args[1].parse().unwrap());
    let passes: u32 = args[2].parse().unwrap();
    let (mut reading, mut writing, mut same) = (0.0, 0.0, false);
    for i in 0..=passes {
        let from = Instant::now();
        let value: sonic_rs::Value = sonic_rs::from_str(&text).unwrap();
        let read = Instant::now();
        let out = sonic_rs::to_string(&value).unwrap();
        let done = Instant::now();
        if i > 0 {
            reading += (read - from).as_secs_f64() * 1000.0;
            writing += (done - read).as_secs_f64() * 1000.0;
        }
        same = out == text;
    }
    let n = f64::from(passes);
    println!("bytes={} same={same}\n{:.3} ms ({:.3} read, {:.3} written)", text.len(), (reading + writing) / n, reading / n, writing / n);
}
