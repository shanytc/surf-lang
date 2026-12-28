// See sort.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const MANY = 10_000_000;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var x: u64 = 88172645463325252;
    var v: std.ArrayList(u64) = .empty;
    defer v.deinit(gpa);
    for (0..MANY) |i| {
        const n = next(&x);
        try v.append(gpa, if (!VARIANT) n else if (n % 100 == 0) n >> 40 else i);
    }
    std.mem.sortUnstable(u64, v.items, {}, std.sort.asc(u64));
    var check: u64 = 0;
    for (v.items) |n| check = check *% 31 +% n;
    try out.print("{d} {d} {d}\n", .{ v.items[0], v.items[MANY / 2], check });
    try out.flush();
}
