// See intmap.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const MANY = 4_000_000;
const KEYS = 1_048_576;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

fn key(n: u64) u64 {
    return if (VARIANT) n else n *% 0x9E3779B97F4A7C15;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var x: u64 = 88172645463325252;
    var m: std.AutoHashMapUnmanaged(u64, u64) = .empty;
    defer m.deinit(gpa);
    for (0..MANY) |_| {
        const e = try m.getOrPut(gpa, key(next(&x) % KEYS));
        if (!e.found_existing) e.value_ptr.* = 0;
        e.value_ptr.* += 1;
    }
    var found: u64 = 0;
    var sum: u64 = 0;
    for (0..MANY) |_| {
        const n = m.get(key(next(&x) % (2 * KEYS))) orelse 0;
        found += @intFromBool(n > 0);
        sum += n;
    }
    try out.print("{d} {d} {d}\n", .{ m.count(), found, sum });
    try out.flush();
}
