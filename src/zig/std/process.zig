const std = @import("std");
const c = std.c;

pub fn exit(status: u8) noreturn {
    c.exit(status);
}

pub fn abort() noreturn {
    c.abort();
}
