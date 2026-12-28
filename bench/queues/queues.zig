// See queues.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

fn flood(gpa: std.mem.Allocator, x: *u64, w: u32, h: u32) !i64 {
    const far = try gpa.alloc(i32, w * h);
    defer gpa.free(far);
    for (far) |*f| f.* = if (next(x) % 100 < 30) -2 else -1;
    var q: std.Deque(u32) = .empty;
    defer q.deinit(gpa);
    far[0] = 0;
    try q.pushBack(gpa, 0);
    var sum: i64 = 0;
    while (q.popFront()) |at| {
        const d = far[at] + 1;
        sum += d;
        const col = at % w;
        if (col > 0 and far[at - 1] == -1) {
            far[at - 1] = d;
            try q.pushBack(gpa, at - 1);
        }
        if (col + 1 < w and far[at + 1] == -1) {
            far[at + 1] = d;
            try q.pushBack(gpa, at + 1);
        }
        if (at >= w and far[at - w] == -1) {
            far[at - w] = d;
            try q.pushBack(gpa, at - w);
        }
        if (at + w < w * h and far[at + w] == -1) {
            far[at + w] = d;
            try q.pushBack(gpa, at + w);
        }
    }
    return sum;
}

fn greatest(gpa: std.mem.Allocator, x: *u64, n: u32, k: u32) !i64 {
    const v = try gpa.alloc(i32, n);
    defer gpa.free(v);
    for (v) |*n_| n_.* = @intCast(next(x) >> 40);
    var q: std.Deque(u32) = .empty;
    defer q.deinit(gpa);
    var sum: i64 = 0;
    for (0..n) |i| {
        while (q.back()) |last| {
            if (v[last] > v[i]) break;
            _ = q.popBack();
        }
        try q.pushBack(gpa, @intCast(i));
        if (q.front().? + k <= i) _ = q.popFront();
        if (i + 1 >= k) sum += v[q.front().?];
    }
    return sum;
}

fn around(gpa: std.mem.Allocator, n: i32, times: i32) !i64 {
    var q: std.Deque(i32) = .empty;
    defer q.deinit(gpa);
    var k: i32 = 0;
    while (k < n) : (k += 1) try q.pushBack(gpa, k);
    var sum: i64 = 0;
    var i: i32 = 0;
    while (i < times) : (i += 1) {
        const first = q.popFront().?;
        sum += first;
        try q.pushBack(gpa, (first + i) & 1048575);
    }
    return sum;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var x: u64 = 88172645463325252;
    if (VARIANT) {
        try out.print("{d}\n", .{try around(gpa, 1000, 30_000_000)});
    } else {
        try out.print("{d}\n", .{try flood(gpa, &x, 3000, 2000)});
        try out.print("{d}\n", .{try greatest(gpa, &x, 5_000_000, 1000)});
    }
    try out.flush();
}
