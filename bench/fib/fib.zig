// See fib.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

fn fib(n: i32) i32 {
    return if (n < 2) n else fib(n - 1) + fib(n - 2);
}

fn ack(m: i32, n: i32) i32 {
    if (m == 0) return n + 1;
    if (n == 0) return ack(m - 1, 1);
    return ack(m - 1, ack(m, n - 1));
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    if (VARIANT) {
        var total: i32 = 0;
        var i: i32 = 0;
        while (i < 36) : (i += 1) total += ack(3, 7 + @rem(total + i, 4));
        try out.print("{d}\n", .{total});
    } else {
        try out.print("{d}\n", .{fib(42)});
    }
    try out.flush();
}
