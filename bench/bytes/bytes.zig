// See bytes.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const SIZE = 1_000_000;
const ROUNDS = 2000;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

fn count(data: []const u8, byte: u8) usize {
    var n: usize = 0;
    for (data) |b| n += @intFromBool(if (VARIANT) b < byte else b == byte);
    return n;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var x: u64 = 88172645463325252;
    const data = try gpa.alloc(u8, SIZE);
    defer gpa.free(data);
    for (data) |*b| b.* = @truncate(next(&x) >> 24);
    var total: usize = 0;
    for (0..ROUNDS) |r| total += count(data, @truncate(r));
    try out.print("{d}\n", .{total});
    try out.flush();
}
