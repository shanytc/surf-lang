// See heapsort.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const N: usize = if (VARIANT) 200_000 else 4_000_000;
const ROUNDS = if (VARIANT) 20 else 1;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

fn sift(a: []u64, start: usize, end: usize) void {
    var root = start;
    const value = a[root];
    while (true) {
        var child = 2 * root + 1;
        if (child >= end) break;
        if (child + 1 < end and a[child] < a[child + 1]) child += 1;
        if (a[child] <= value) break;
        a[root] = a[child];
        root = child;
    }
    a[root] = value;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var x: u64 = 88172645463325252;
    var hash: u64 = 0;
    for (0..ROUNDS) |_| {
        var list: std.ArrayList(u64) = .empty;
        defer list.deinit(gpa);
        for (0..N) |_| try list.append(gpa, next(&x));
        const a = list.items;
        var i = N / 2;
        while (i > 0) {
            i -= 1;
            sift(a, i, N);
        }
        var end = N - 1;
        while (end > 0) : (end -= 1) {
            std.mem.swap(u64, &a[0], &a[end]);
            sift(a, 0, end);
        }
        for (a) |v| hash = hash *% 31 +% v;
    }
    try out.print("{d}\n", .{hash});
    try out.flush();
}
