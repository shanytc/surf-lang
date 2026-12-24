// See trees.sf.
const DEPTH: u32 = if cfg!(variant) { 20 } else { 10 };
const TREES: usize = if cfg!(variant) { 12 } else { 12_000 };

struct Node(Option<(Box<Node>, Box<Node>)>);

fn make(depth: u32) -> Box<Node> {
    Box::new(Node(if depth == 0 { None } else { Some((make(depth - 1), make(depth - 1))) }))
}
fn count(n: &Node) -> u64 {
    match &n.0 {
        None => 1,
        Some((l, r)) => 1 + count(l) + count(r),
    }
}

fn main() {
    let kept = make(16);
    let total: u64 = (0..TREES).map(|_| count(&make(DEPTH))).sum();
    println!("{total} {}", count(&kept));
}
