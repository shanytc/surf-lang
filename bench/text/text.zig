// See text.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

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
    var text: std.ArrayList(u8) = .empty;
    defer text.deinit(gpa);
    if (VARIANT) {
        for (0..60_000_000) |_| {
            const n = next(&x);
            try text.append(gpa, if (n % 32 == 0) '\n' else @intCast(97 + n % 26));
        }
    } else {
        for (0..4_000_000) |i| try text.print(gpa, "line {d}: {d}\n", .{ i, next(&x) % 1_000_000 });
    }
    var lines: u32 = 0;
    var check: u64 = 0;
    for (text.items) |b| {
        if (b == '\n') lines += 1;
        check = check *% 31 +% b;
    }
    try out.print("{d} {d} {d}\n", .{ text.items.len, lines, check });
    try out.flush();
}
