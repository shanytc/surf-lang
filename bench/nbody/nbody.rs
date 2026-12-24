// "adjusted": built for the CPU's AVX2; the program is the same.
const STEPS: usize = 5_000_000;
const PI: f64 = 3.141592653589793;

struct Body { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64 }

fn energy(b: &[Body; 5]) -> f64 {
    let mut e = 0.0;
    for i in 0..5 {
        e += 0.5 * b[i].mass * (b[i].vx * b[i].vx + b[i].vy * b[i].vy + b[i].vz * b[i].vz);
        for j in i + 1..5 {
            let (dx, dy, dz) = (b[i].x - b[j].x, b[i].y - b[j].y, b[i].z - b[j].z);
            e -= b[i].mass * b[j].mass / (dx * dx + dy * dy + dz * dz).sqrt();
        }
    }
    e
}

fn advance(b: &mut [Body; 5], dt: f64) {
    for i in 0..5 {
        for j in i + 1..5 {
            let (dx, dy, dz) = (b[i].x - b[j].x, b[i].y - b[j].y, b[i].z - b[j].z);
            let d2 = dx * dx + dy * dy + dz * dz;
            let mag = dt / (d2 * d2.sqrt());
            let (mi, mj) = (b[i].mass * mag, b[j].mass * mag);
            b[i].vx -= dx * mj;
            b[i].vy -= dy * mj;
            b[i].vz -= dz * mj;
            b[j].vx += dx * mi;
            b[j].vy += dy * mi;
            b[j].vz += dz * mi;
        }
    }
    for p in b.iter_mut() {
        p.x += dt * p.vx;
        p.y += dt * p.vy;
        p.z += dt * p.vz;
    }
}

fn main() {
    let mut b = [
        Body { x: 0.0, y: 0.0, z: 0.0, vx: 0.0 * 365.24, vy: 0.0 * 365.24, vz: 0.0 * 365.24, mass: 1.0 * 4.0 * PI * PI },
        Body { x: 4.841431442464721, y: -1.1603200440274284, z: -0.10362204447112311, vx: 0.001660076642744037 * 365.24, vy: 0.007699011184197404 * 365.24, vz: -0.0000690460016972063023 * 365.24, mass: 0.0009547919384243266 * 4.0 * PI * PI },
        Body { x: 8.34336671824458, y: 4.124798564124305, z: -0.4035234171143214, vx: -0.002767425107264118 * 365.24, vy: 0.004998528012349172 * 365.24, vz: 0.0000230417297573763929 * 365.24, mass: 0.0002858859806661308 * 4.0 * PI * PI },
        Body { x: 12.894369562139131, y: -15.111151401698631, z: -0.22330757889265573, vx: 0.002964601375647616 * 365.24, vy: 0.0023784717395948095 * 365.24, vz: -0.0000296589568540237556 * 365.24, mass: 0.0000436624404335156298 * 4.0 * PI * PI },
        Body { x: 15.379697114850917, y: -25.919314609987964, z: 0.17925877295037118, vx: 0.0026806777249038932 * 365.24, vy: 0.001628241700382423 * 365.24, vz: -0.0000951592254519715870 * 365.24, mass: 0.0000515138902046611451 * 4.0 * PI * PI },
    ];
    let (mut px, mut py, mut pz) = (0.0, 0.0, 0.0);
    for p in &b {
        px += p.vx * p.mass;
        py += p.vy * p.mass;
        pz += p.vz * p.mass;
    }
    b[0].vx = -px / b[0].mass;
    b[0].vy = -py / b[0].mass;
    b[0].vz = -pz / b[0].mass;
    println!("{:.9}", energy(&b));
    let mut sum = 0.0;
    for step in 0..STEPS {
        if cfg!(variant) {
            advance(&mut b, 0.02);
            if step % 100 == 0 {
                sum += energy(&b);
            }
        } else {
            advance(&mut b, 0.01);
        }
    }
    println!("{:.9} {:.9}", energy(&b), sum);
}
