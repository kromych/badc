const Node = struct { left: ?*Node, right: ?*Node };

extern fn malloc(size: usize) ?*Node;
extern fn free(node: *Node) void;
extern fn abort() noreturn;

fn build(depth: i32) *Node {
    const node = malloc(@sizeOf(Node)) orelse abort();
    if (depth > 0) {
        node.left = build(depth - 1);
        node.right = build(depth - 1);
    } else {
        node.left = null;
        node.right = null;
    }
    return node;
}

fn count(node: *const Node) i64 {
    const left = node.left orelse return 1;
    return 1 + count(left) + count(node.right.?);
}

fn destroy(node: *Node) void {
    if (node.left) |left| {
        destroy(left);
        destroy(node.right.?);
    }
    free(node);
}

export fn bench(depth: c_int) f64 {
    const stretch = build(depth + 1);
    var total = count(stretch);
    destroy(stretch);
    const long_lived = build(depth);
    var d: i32 = 4;
    while (d <= depth) : (d += 2) {
        const iterations = @as(usize, 1) << @intCast(depth - d + 4);
        var sum: i64 = 0;
        for (0..iterations) |_| {
            const tree = build(d);
            sum += count(tree);
            destroy(tree);
        }
        total += sum;
    }
    total += count(long_lived);
    destroy(long_lived);
    return @floatFromInt(total);
}
