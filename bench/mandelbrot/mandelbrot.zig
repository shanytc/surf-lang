// See mandelbrot.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const W = 1200;
const H = 800;
const LEFT: f64 = if (VARIANT) -0.7463 else -2.0;
const TOP: f64 = if (VARIANT) 0.1102 else -1.0;
const STEP: f64 = if (VARIANT) 0.0000025 else 0.0025;
const MOST: i32 = if (VARIANT) 1000 else 300;

fn steps(cx: f64, cy: f64) i32 {
    var x: f64 = 0;
    var y: f64 = 0;
    var i: i32 = 0;
    while (i < MOST) : (i += 1) {
        const xx = x * x;
        const yy = y * y;
        if (xx + yy > 4.0) return i;
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
    }
    return MOST;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    var total: u64 = 0;
    var inside: i32 = 0;
    for (0..H) |row| {
        for (0..W) |col| {
            const n = steps(LEFT + @as(f64, @floatFromInt(col)) * STEP, TOP + @as(f64, @floatFromInt(row)) * STEP);
            total += @intCast(n);
            if (n == MOST) inside += 1;
        }
    }
    try out.print("{d} {d}\n", .{ total, inside });
    try out.flush();
}
