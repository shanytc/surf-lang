// See records.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const N = if (VARIANT) 100_000 else 2_000_000;
const ROUNDS = if (VARIANT) 400 else 20;

fn next(x: *u64) u64 {
    x.* ^= x.* << 13;
    x.* ^= x.* >> 7;
    x.* ^= x.* << 17;
    return x.*;
}

const Order = struct {
    id: i64, price: i64, customer: i32, quantity: i32, created: i64, shipped: i64,
    discount: i64, weight: i64, region: i32, status: i32, warehouse: i32, flags: i32,
};

fn worth(orders: []const Order, status: i32) i64 {
    var total: i64 = 0;
    for (orders) |*o| {
        if (o.status == status) total += o.price * o.quantity;
    }
    return total;
}

fn pieces(orders: []const Order) i64 {
    var count: i64 = 0;
    for (orders) |*o| count += o.quantity;
    return count;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var x: u64 = 88172645463325252;
    var orders: std.ArrayList(Order) = .empty;
    defer orders.deinit(gpa);
    for (0..N) |i| {
        const k: i64 = @intCast(i);
        _ = next(&x);
        try orders.append(gpa, .{
            .id = k, .price = @intCast(x % 10000), .customer = @intCast((x >> 20) & 65535), .quantity = @intCast((x >> 40) & 15),
            .created = k * 7, .shipped = k * 9, .discount = 5, .weight = 15, .region = @intCast((x >> 50) & 7),
            .status = @intCast((x >> 55) & 3), .warehouse = @intCast(k & 63), .flags = 0,
        });
    }
    var total: i64 = 0;
    for (0..ROUNDS) |round| total += worth(orders.items, @intCast(round & 3)) + pieces(orders.items);
    var sum: i64 = 0;
    for (0..200_000) |_| {
        const o = &orders.items[next(&x) % N];
        sum += o.id + o.price + o.customer + o.quantity + o.created + o.shipped + o.discount + o.weight + o.region + o.status + o.warehouse + o.flags;
    }
    try out.print("{d} {d}\n", .{ total, sum });
    try out.flush();
}
