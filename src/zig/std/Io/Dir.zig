const Dir = @This();

const std = @import("std");
const fs = std.fs;
const Io = std.Io;
const File = Io.File;

pub fn cwd() Dir {
    return .{};
}

pub fn openFile(_: Dir, _: Io, sub_path: []const u8, flags: File.OpenFlags) !File {
    const f = try fs.cwd().openFile(sub_path, flags);
    return .{ .handle = f.handle };
}
