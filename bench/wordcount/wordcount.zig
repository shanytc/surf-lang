// See wordcount.sf: the keys are parts of the text. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const WORDS: u64 = if (VARIANT) 1_000_000 else 5000;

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
    for (0..8_000_000) |i| {
        try text.print(gpa, "w{d}", .{next(&x) % WORDS});
        try text.append(gpa, if (i % 12 == 11) '\n' else ' ');
    }
    var counts: std.StringHashMapUnmanaged(i32) = .empty;
    defer counts.deinit(gpa);
    var words = std.mem.tokenizeAny(u8, text.items, " \n");
    while (words.next()) |word| {
        const e = try counts.getOrPut(gpa, word);
        if (!e.found_existing) e.value_ptr.* = 0;
        e.value_ptr.* += 1;
    }
    var best: []const u8 = "";
    var most: i32 = 0;
    var all = counts.iterator();
    while (all.next()) |e| {
        const n = e.value_ptr.*;
        if (n > most or (n == most and std.mem.order(u8, e.key_ptr.*, best) == .lt)) {
            best = e.key_ptr.*;
            most = n;
        }
    }
    try out.print("{d} {d} {s} {d}\n", .{ text.items.len, counts.count(), best, most });
    try out.flush();
}
