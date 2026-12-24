// "adjusted": built for the CPU's AVX2; the program is the same.
const W: i32 = 1200;
const H: i32 = 800;
#[cfg(not(variant))]
const VIEW: (f64, f64, f64, i32) = (-2.0, -1.0, 0.0025, 300);
#[cfg(variant)]
const VIEW: (f64, f64, f64, i32) = (-0.7463, 0.1102, 0.0000025, 1000);

fn steps(cx: f64, cy: f64) -> i32 {
    let (mut x, mut y) = (0.0, 0.0);
    for i in 0..VIEW.3 {
        let (xx, yy) = (x * x, y * y);
        if xx + yy > 4.0 {
            return i;
        }
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
    }
    VIEW.3
}

fn main() {
    let (left, top, step, most) = VIEW;
    let (mut total, mut inside) = (0u64, 0);
    for row in 0..H {
        for col in 0..W {
            let n = steps(left + col as f64 * step, top + row as f64 * step);
            total += n as u64;
            if n == most {
                inside += 1;
            }
        }
    }
    println!("{total} {inside}");
}
