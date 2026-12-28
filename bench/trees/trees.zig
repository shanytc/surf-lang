// See trees.sf. (VARIANT: written as true by scripts/rivals.py for the variation.)
const std = @import("std");
const VARIANT = false;

const DEPTH: u32 = if (VARIANT) 20 else 10;
const TREES = if (VARIANT) 12 else 12_000;

const Node = struct { left: ?*Node, right: ?*Node };

fn make(gpa: std.mem.Allocator, depth: u32) !*Node {
    const n = try gpa.create(Node);
    n.* = if (depth == 0) .{ .left = null, .right = null } else .{ .left = try make(gpa, depth - 1), .right = try make(gpa, depth - 1) };
    return n;
}

fn count(n: *const Node) u64 {
    const left = n.left orelse return 1;
    return 1 + count(left) + count(n.right.?);
}

fn free(gpa: std.mem.Allocator, n: *Node) void {
    if (n.left) |left| {
        free(gpa, left);
        free(gpa, n.right.?);
    }
    gpa.destroy(n);
}

pub fn main(init: std.process.Init) !void {
    var buffer: [256]u8 = undefined;
    var file: std.Io.File.Writer = .init(.stdout(), init.io, &buffer);
    const out = &file.interface;

    const gpa = init.gpa;
    const kept = try make(gpa, 16);
    defer free(gpa, kept);
    var total: u64 = 0;
    for (0..TREES) |_| {
        const tree = try make(gpa, DEPTH);
        total += count(tree);
        free(gpa, tree);
    }
    try out.print("{d} {d}\n", .{ total, count(kept) });
    try out.flush();
}
