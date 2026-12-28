// See random.sf: the same jobs. Zig's library has no Mersenne Twister, so it's written out here, as in random.rs. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const Twister = struct {
    state: [624]u32,
    at: usize,

    fn init(key: u32) Twister {
        var s: [624]u32 = undefined;
        s[0] = 19650218;
        for (1..624) |i| s[i] = 1812433253 *% (s[i - 1] ^ (s[i - 1] >> 30)) +% @as(u32, @intCast(i));
        var i: usize = 1;
        for (0..624) |_| {
            s[i] = (s[i] ^ ((s[i - 1] ^ (s[i - 1] >> 30)) *% 1664525)) +% key;
            i += 1;
            if (i >= 624) {
                s[0] = s[623];
                i = 1;
            }
        }
        for (0..623) |_| {
            s[i] = (s[i] ^ ((s[i - 1] ^ (s[i - 1] >> 30)) *% 1566083941)) -% @as(u32, @intCast(i));
            i += 1;
            if (i >= 624) {
                s[0] = s[623];
                i = 1;
            }
        }
        s[0] = 0x80000000;
        return .{ .state = s, .at = 624 };
    }

    fn twist(a: u32, b: u32, c: u32) u32 {
        const y = (a & 0x80000000) | (b & 0x7fffffff);
        return c ^ (y >> 1) ^ ((0 -% (b & 1)) & 0x9908b0df);
    }

    fn more(g: *Twister) void {
        const s = &g.state;
        for (0..227) |i| s[i] = twist(s[i], s[i + 1], s[i + 397]);
        for (227..623) |i| s[i] = twist(s[i], s[i + 1], s[i - 227]);
        s[623] = twist(s[623], s[0], s[396]);
        g.at = 0;
    }

    fn next(g: *Twister) u32 {
        if (g.at >= 624) g.more();
        var y = g.state[g.at];
        g.at += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680;
        y ^= (y << 15) & 0xefc60000;
        return y ^ (y >> 18);
    }

    fn random(g: *Twister) f64 {
        const a: f64 = @floatFromInt(g.next() >> 5);
        const b: f64 = @floatFromInt(g.next() >> 6);
        return (a * 67108864.0 + b) * (1.0 / 9007199254740992.0);
    }

    fn below(g: *Twister, n: u32) u32 {
        const shift: u5 = @intCast(@clz(n));
        var r = g.next() >> shift;
        while (r >= n) r = g.next() >> shift;
        return r;
    }

    fn shuffle(g: *Twister, v: []i32) void {
        var i = v.len - 1;
        while (i > 0) : (i -= 1) std.mem.swap(i32, &v[i], &v[g.below(@intCast(i + 1))]);
    }
};

fn upTo(gpa: std.mem.Allocator, n: usize) ![]i32 {
    const v = try gpa.alloc(i32, n);
    for (v, 0..) |*a, i| a.* = @intCast(i);
    return v;
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    var g = Twister.init(42);
    if (!VARIANT) {
        var inside: i32 = 0;
        for (0..20_000_000) |_| {
            const x = g.random();
            const y = g.random();
            if (x * x + y * y < 1.0) inside += 1;
        }
        try out.print("{d}\n", .{inside});

        var counts: [7]i32 = @splat(0);
        for (0..30_000_000) |_| counts[1 + g.below(6)] += 1;
        try out.print("{d} {d} {d} {d} {d} {d}\n", .{ counts[1], counts[2], counts[3], counts[4], counts[5], counts[6] });

        const v = try upTo(gpa, 1_000_000);
        defer gpa.free(v);
        for (0..5) |_| g.shuffle(v);
        try out.print("{d} {d} {d}\n", .{ v[0], v[500_000], v[999_999] });
    } else {
        const v = try gpa.alloc(i32, 10_000);
        defer gpa.free(v);
        for (v, 0..) |*a, i| a.* = @intCast(i * 7 % 1000);
        var sum: i64 = 0;
        for (0..5_000_000) |_| sum += v[g.below(10_000)];
        try out.print("{d}\n", .{sum});
        var mixed: i64 = 0;
        for (0..16_000_000) |_| mixed ^= g.next();
        try out.print("{d}\n", .{mixed});
        const w = try upTo(gpa, 4_000_000);
        defer gpa.free(w);
        g.shuffle(w);
        try out.print("{d} {d} {d}\n", .{ w[0], w[2_000_000], w[3_999_999] });
    }
    try out.flush();
}
