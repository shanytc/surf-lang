// See sieve.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const N: usize = if (VARIANT) 50_000_000 else 5_000_000;
const ROUNDS: usize = if (VARIANT) 2 else 20;

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var total: u64 = 0;
    for (0..ROUNDS) |round| {
        const prime = try gpa.alloc(bool, N + 1);
        defer gpa.free(prime);
        @memset(prime, true);
        var i: usize = 2;
        while (i * i <= N) : (i += 1) {
            if (prime[i]) {
                var j = i * i;
                while (j <= N) : (j += i) prime[j] = false;
            }
        }
        for (prime[2 .. N - round + 1], 2..) |p, k| {
            if (p) total += k;
        }
    }
    try out.print("{d}\n", .{total});
    try out.flush();
}
