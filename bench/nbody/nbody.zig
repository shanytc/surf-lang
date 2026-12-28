// See nbody.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const PI = 3.141592653589793;
const YEAR = 365.24;

const Body = struct { x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64 };

fn energy(b: *const [5]Body) f64 {
    var e: f64 = 0;
    for (b, 0..) |*p, i| {
        e += 0.5 * p.mass * (p.vx * p.vx + p.vy * p.vy + p.vz * p.vz);
        for (b[i + 1 ..]) |*q| {
            const dx = p.x - q.x;
            const dy = p.y - q.y;
            const dz = p.z - q.z;
            e -= p.mass * q.mass / @sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    return e;
}

fn advance(b: *[5]Body, dt: f64) void {
    for (b, 0..) |*p, i| {
        for (b[i + 1 ..]) |*q| {
            const dx = p.x - q.x;
            const dy = p.y - q.y;
            const dz = p.z - q.z;
            const d2 = dx * dx + dy * dy + dz * dz;
            const mag = dt / (d2 * @sqrt(d2));
            const mi = p.mass * mag;
            const mj = q.mass * mag;
            p.vx -= dx * mj;
            p.vy -= dy * mj;
            p.vz -= dz * mj;
            q.vx += dx * mi;
            q.vy += dy * mi;
            q.vz += dz * mi;
        }
    }
    for (b) |*p| {
        p.x += dt * p.vx;
        p.y += dt * p.vy;
        p.z += dt * p.vz;
    }
}

fn body(x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64, mass: f64) Body {
    return .{ .x = x, .y = y, .z = z, .vx = vx * YEAR, .vy = vy * YEAR, .vz = vz * YEAR, .mass = mass * 4.0 * PI * PI };
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    var b = [5]Body{
        body(0, 0, 0, 0, 0, 0, 1),
        body(4.841431442464721, -1.1603200440274284, -0.10362204447112311, 0.001660076642744037, 0.007699011184197404, -0.0000690460016972063023, 0.0009547919384243266),
        body(8.34336671824458, 4.124798564124305, -0.4035234171143214, -0.002767425107264118, 0.004998528012349172, 0.0000230417297573763929, 0.0002858859806661308),
        body(12.894369562139131, -15.111151401698631, -0.22330757889265573, 0.002964601375647616, 0.0023784717395948095, -0.0000296589568540237556, 0.0000436624404335156298),
        body(15.379697114850917, -25.919314609987964, 0.17925877295037118, 0.0026806777249038932, 0.001628241700382423, -0.0000951592254519715870, 0.0000515138902046611451),
    };
    var px: f64 = 0;
    var py: f64 = 0;
    var pz: f64 = 0;
    for (&b) |*p| {
        px += p.vx * p.mass;
        py += p.vy * p.mass;
        pz += p.vz * p.mass;
    }
    b[0].vx = -px / b[0].mass;
    b[0].vy = -py / b[0].mass;
    b[0].vz = -pz / b[0].mass;
    try out.print("{d:.9}\n", .{energy(&b)});
    var sum: f64 = 0;
    for (0..5_000_000) |step| {
        advance(&b, if (VARIANT) 0.02 else 0.01);
        if (VARIANT and step % 100 == 0) sum += energy(&b);
    }
    try out.print("{d:.9} {d:.9}\n", .{ energy(&b), sum });
    try out.flush();
}
