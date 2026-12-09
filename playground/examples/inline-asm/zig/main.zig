// An asm expression adds the two operands with the target's own instruction,
// chosen by a comptime switch on builtin.cpu.arch; any other architecture
// adds in Zig.
const std = @import("std");
const builtin = @import("builtin");

fn addViaAsm(a: u64, b: u64) u64 {
    return switch (builtin.cpu.arch) {
        .x86_64 => asm ("addq %[rhs], %[ret]"
            : [ret] "=r" (-> u64),
            : [lhs] "0" (a),
              [rhs] "r" (b),
        ),
        .aarch64 => asm ("add %[ret], %[lhs], %[rhs]"
            : [ret] "=r" (-> u64),
            : [lhs] "r" (a),
              [rhs] "r" (b),
        ),
        else => a + b,
    };
}

pub fn main() void {
    _ = std.c.printf("20 + 22 = %llu\n", addViaAsm(20, 22));
}
