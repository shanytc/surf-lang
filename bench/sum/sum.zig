// See sum.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const Number = if (VARIANT) u64 else u32;
const N = 100_000;
const ROUNDS = 100_000;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

fn sum(a: []const Number) Number {
    var s: Number = 0;
    for (a) |x| s +%= x;
    return s;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var a: std.ArrayList(Number) = .empty;
    defer a.deinit(gpa);
    var x: u64 = 88172645463325252;
    for (0..N) |_| try a.append(gpa, @truncate(next(&x)));
    var total: Number = 0;
    for (0..ROUNDS) |round| {
        a.items[round % N] = @truncate(round);
        total = total *% 3 +% sum(a.items);
    }
    try out.print("{d}\n", .{total});
    try out.flush();
}
