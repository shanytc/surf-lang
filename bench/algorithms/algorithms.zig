// See algorithms.cpp: the same six jobs with Zig's own functions, and written out here what its library doesn't have. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

fn numbers(gpa: std.mem.Allocator, x: *u64, n: usize, below: u64) ![]i32 {
    const v = try gpa.alloc(i32, n);
    for (v) |*a| a.* = @intCast((next(x) >> 33) % below);
    return v;
}

const Order = struct { id: i64, price: i32, count: i32 };

fn rule(_: void, a: i32, b: i32) bool {
    const x = @rem(a, 1000);
    const y = @rem(b, 1000);
    return if (x != y) x < y else a < b;
}

fn cheaper(_: void, a: Order, b: Order) bool {
    return a.price < b.price;
}

fn order(key: i32, a: i32) std.math.Order {
    return std.math.order(key, a);
}

// the value that belongs at n put there, none greater before it, none less after it
fn select(v: []i32, n: isize) void {
    var from: isize = 0;
    var to: isize = @as(isize, @intCast(v.len)) - 1;
    while (from < to) {
        const a = v[@intCast(from)];
        const b = v[@intCast(from + @divTrunc(to - from, 2))];
        const c = v[@intCast(to)];
        const middle = @max(@min(a, b), @min(@max(a, b), c));
        var i = from;
        var j = to;
        while (i <= j) {
            while (v[@intCast(i)] < middle) i += 1;
            while (v[@intCast(j)] > middle) j -= 1;
            if (i <= j) {
                std.mem.swap(i32, &v[@intCast(i)], &v[@intCast(j)]);
                i += 1;
                j -= 1;
            }
        }
        if (n <= j) to = j else if (n >= i) from = i else break;
    }
}

fn nextPermutation(p: []i32) bool {
    var i = p.len - 1;
    while (i > 0 and p[i - 1] >= p[i]) i -= 1;
    if (i > 0) {
        var j = p.len - 1;
        while (p[j] <= p[i - 1]) j -= 1;
        std.mem.swap(i32, &p[i - 1], &p[j]);
    }
    std.mem.reverse(i32, p[i..]);
    return i > 0;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var x: u64 = 88172645463325252;
    if (!VARIANT) {
        const v = try numbers(gpa, &x, 3_000_000, 1_000_000_000);
        defer gpa.free(v);
        std.mem.sortUnstable(i32, v, {}, rule);
        try out.print("{d} {d} {d}\n", .{ v[0], v[1_500_000], v[2_999_999] });

        const w = try numbers(gpa, &x, 8_000_000, 1_000_000_000);
        defer gpa.free(w);
        const m = try gpa.dupe(i32, w);
        defer gpa.free(m);
        select(m, 4_000_000);
        try out.print("{d}\n", .{m[4_000_000]});
        select(w, 100);
        std.mem.sortUnstable(i32, w[0..100], {}, std.sort.asc(i32));
        try out.print("{d} {d}\n", .{ w[0], w[99] });

        const u = try numbers(gpa, &x, 8_000_000, 20);
        defer gpa.free(u);
        var kept: usize = 0;
        for (u) |a| {
            if (@rem(a, 5) != 0) {
                u[kept] = a;
                kept += 1;
            }
        }
        var n: usize = @min(kept, 1);
        for (u[n..kept]) |a| {
            if (a != u[n - 1]) {
                u[n] = a;
                n += 1;
            }
        }
        for (u[0..n]) |*a| a.* = a.* * 3 + 1;
        var sum: i32 = 0;
        var many: i32 = 0;
        for (u[0..n]) |a| sum += a;
        for (u[0..n]) |a| many += @intFromBool(a > 30);
        try out.print("{d} {d} {d}\n", .{ n, sum, many });

        var p = [10]i32{ 0, 1, 2, 3, 4, 5, 6, 7, 8, 9 };
        var up: i32 = 0;
        while (true) {
            up += @intFromBool(p[0] < p[9]);
            if (!nextPermutation(&p)) break;
        }
        try out.print("{d}\n", .{up});

        std.mem.sortUnstable(i32, v, {}, std.sort.asc(i32));
        var places: u64 = 0;
        for (0..3_000_000) |_| {
            const key: i32 = @intCast((next(&x) >> 33) % 1_000_000_000);
            places += std.sort.lowerBound(i32, v, key, order);
        }
        try out.print("{d}\n", .{places});
    } else {
        const orders = try gpa.alloc(Order, 2_000_000);
        defer gpa.free(orders);
        for (orders, 0..) |*o, i| o.* = .{ .id = @intCast(i), .price = @intCast((next(&x) >> 33) % 100_000), .count = @intCast(i % 7) };
        std.mem.sort(Order, orders, {}, cheaper);
        var sum: i64 = 0;
        for (orders) |o| sum = @rem(sum * 31, 1_000_000_007) + o.id + o.count;
        try out.print("{d} {d} {d}\n", .{ orders[0].price, orders[1_000_000].id, sum });
    }
    try out.flush();
}
