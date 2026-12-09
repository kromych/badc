// The two loops of the C version, which badc vectorizes at -O from Zig
// too: compare the Asm output with C's, or with -fno-vectorize.

export fn sum_i32(a: [*]const i32, n: usize) i32 {
    var s: i32 = 0;
    var i: usize = 0;
    while (i < n) : (i += 1) {
        s +%= a[i];
    }
    return s;
}

export fn add_f32(out: [*]f32, a: [*]const f32, b: [*]const f32, n: usize) void {
    var i: usize = 0;
    while (i < n) : (i += 1) {
        out[i] = a[i] + b[i];
    }
}
