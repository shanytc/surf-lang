// See strings.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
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
    var v: std.ArrayList([]u8) = .empty;
    defer v.deinit(gpa);
    for (0..3_000_000) |_| {
        const n = next(&x) % 10_000_000;
        try v.append(gpa, if (VARIANT) try std.fmt.allocPrint(gpa, "a longer name, number id{d}", .{n}) else try std.fmt.allocPrint(gpa, "id{d}", .{n}));
    }
    var bytes: usize = 0;
    var sevens: usize = 0;
    for (v.items) |s| bytes += s.len;
    for (v.items) |s| sevens += @intFromBool(std.mem.endsWith(u8, s, "7"));
    for (v.items) |s| gpa.free(s);
    try out.print("{d} {d}\n", .{ bytes, sevens });
    try out.flush();
}
