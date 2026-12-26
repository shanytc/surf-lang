// See records.sf.
const N: usize = if cfg!(variant) { 100_000 } else { 2_000_000 };
const ROUNDS: i32 = if cfg!(variant) { 400 } else { 20 };

struct Order {
    id: i64, price: i64, customer: i32, quantity: i32, created: i64, shipped: i64,
    discount: i64, weight: i64, region: i32, status: i32, warehouse: i32, flags: i32,
}

fn worth(orders: &[Order], status: i32) -> i64 {
    orders.iter().filter(|o| o.status == status).map(|o| o.price * o.quantity as i64).sum()
}

fn pieces(orders: &[Order]) -> i64 {
    orders.iter().map(|o| o.quantity as i64).sum()
}

fn main() {
    let mut x: u64 = 88172645463325252;
    let mut next = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
    let mut orders = Vec::new();
    for k in 0..N as i64 {
        let x = next();
        orders.push(Order {
            id: k, price: (x % 10000) as i64, customer: ((x >> 20) & 65535) as i32, quantity: ((x >> 40) & 15) as i32,
            created: k * 7, shipped: k * 9, discount: 5, weight: 15, region: ((x >> 50) & 7) as i32,
            status: ((x >> 55) & 3) as i32, warehouse: (k & 63) as i32, flags: 0,
        });
    }
    let mut total = 0i64;
    for round in 0..ROUNDS { total += worth(&orders, round & 3) + pieces(&orders); }
    let mut sum = 0i64;
    for _ in 0..200000 {
        let o = &orders[(next() % N as u64) as usize];
        sum += o.id + o.price + o.customer as i64 + o.quantity as i64 + o.created + o.shipped + o.discount + o.weight
            + o.region as i64 + o.status as i64 + o.warehouse as i64 + o.flags as i64;
    }
    println!("{total} {sum}");
}
