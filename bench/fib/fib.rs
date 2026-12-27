// See fib.sf.
fn fib(n: i32) -> i32 {
    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
}

fn ack(m: i32, n: i32) -> i32 {
    if m == 0 {
        n + 1
    } else if n == 0 {
        ack(m - 1, 1)
    } else {
        ack(m - 1, ack(m, n - 1))
    }
}

fn main() {
    if cfg!(variant) {
        let mut total = 0;
        for i in 0..36 {
            total += ack(3, 7 + (total + i) % 4);
        }
        println!("{total}");
    } else {
        println!("{}", fib(42));
    }
}
