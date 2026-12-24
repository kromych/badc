// The user-mode program of the IOCTL driver: it opens \\.\BadcIoctl and
// sends the driver's METHOD_BUFFERED control codes with DeviceIoControl.
//   badc_ioctl_ctl.exe [message]   the statistics, and a message XORed twice
//   badc_ioctl_ctl.exe --reset     resets the statistics
const std = @import("std");

const Handle = ?*anyopaque;
const invalid_handle: Handle = @ptrFromInt(std.math.maxInt(usize));
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const OPEN_EXISTING: u32 = 3;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x80;

extern "kernel32" fn CreateFileA(
    name: [*:0]const u8,
    access: u32,
    share: u32,
    security: ?*anyopaque,
    disposition: u32,
    flags: u32,
    template: Handle,
) callconv(.winapi) Handle;
extern "kernel32" fn DeviceIoControl(
    device: Handle,
    code: u32,
    in: ?*const anyopaque,
    in_size: u32,
    out: ?*anyopaque,
    out_size: u32,
    returned: *u32,
    overlapped: ?*anyopaque,
) callconv(.winapi) i32;
extern "kernel32" fn CloseHandle(handle: Handle) callconv(.winapi) i32;
extern "kernel32" fn GetLastError() callconv(.winapi) u32;

// The protocol of ioctl_shared.h in the driver's example.
const device_name = "\\\\.\\BadcIoctl";
const device_type: u32 = 0x8000;
const method_buffered: u32 = 0;
const file_read_access: u32 = 1;
const file_write_access: u32 = 2;
const max_payload = 64;

fn ctlCode(function: u32, access: u32) u32 {
    return device_type << 16 | access << 14 | function << 2 | method_buffered;
}

const ioctl_get_info = ctlCode(0x800, file_read_access);
const ioctl_echo_xor = ctlCode(0x801, file_read_access | file_write_access);
const ioctl_reset_stats = ctlCode(0x802, file_write_access);

const DriverInfo = extern struct {
    version: u32 = 0,
    reserved: u32 = 0,
    ioctl_count: u64 = 0,
    bytes_transformed: u64 = 0,
};

const EchoRequest = extern struct {
    key: u8,
    reserved: [3]u8 = .{ 0, 0, 0 },
    length: u32,
    data: [max_payload]u8 = @splat(0),
};

const EchoResponse = extern struct {
    length: u32 = 0,
    sequence: u32 = 0,
    data: [max_payload]u8 = @splat(0),
};

const IoctlError = error{IoctlFailed};

fn control(device: Handle, code: u32, name: []const u8, in: ?*const anyopaque, in_size: usize, out: ?*anyopaque, out_size: usize) IoctlError!void {
    var returned: u32 = 0;
    if (DeviceIoControl(device, code, in, @intCast(in_size), out, @intCast(out_size), &returned, null) == 0) {
        std.debug.print("{s} failed (err={d})\n", .{ name, GetLastError() });
        return error.IoctlFailed;
    }
}

fn queryInfo(device: Handle) IoctlError!void {
    var info: DriverInfo = .{};
    try control(device, ioctl_get_info, "IOCTL_BADC_GET_INFO", null, 0, &info, @sizeOf(DriverInfo));
    _ = std.c.printf(
        "Driver v%u.%u  ioctls=%llu  bytes=%llu\n",
        info.version >> 16,
        info.version & 0xFFFF,
        @as(c_ulonglong, info.ioctl_count),
        @as(c_ulonglong, info.bytes_transformed),
    );
}

fn sendXor(device: Handle, key: u8, in: []const u8) IoctlError!EchoResponse {
    const len = @min(in.len, max_payload);
    var req: EchoRequest = .{ .key = key, .length = @intCast(len) };
    @memcpy(req.data[0..len], in[0..len]);
    var out: EchoResponse = .{};
    try control(device, ioctl_echo_xor, "IOCTL_BADC_ECHO_XOR", &req, @sizeOf(EchoRequest), &out, @sizeOf(EchoResponse));
    return out;
}

fn printHex(bytes: []const u8) void {
    for (bytes, 0..) |b, i| {
        const sep: [*:0]const u8 = if (i + 1 < bytes.len) " " else "";
        _ = std.c.printf("%02x%s", @as(c_uint, b), sep);
    }
    _ = std.c.printf("\n");
}

fn exchange(device: Handle, args: []const [*:0]const u8) IoctlError!void {
    if (args.len > 1 and std.mem.eql(u8, std.mem.span(args[1]), "--reset")) {
        try control(device, ioctl_reset_stats, "IOCTL_BADC_RESET_STATS", null, 0, null, 0);
        _ = std.c.printf("Driver statistics reset.\n");
        queryInfo(device) catch {};
        return;
    }

    const msg: []const u8 = if (args.len > 1) std.mem.span(args[1]) else "Hello from user mode via badc!";
    queryInfo(device) catch {};

    const key: u8 = 0x5A;
    const encoded = try sendXor(device, key, msg);
    _ = std.c.printf("Encoded (#%u, key=0x%02x): ", encoded.sequence, @as(c_uint, key));
    printHex(encoded.data[0..@min(encoded.length, max_payload)]);

    const decoded = try sendXor(device, key, encoded.data[0..@min(encoded.length, max_payload)]);
    _ = std.c.printf("Decoded (#%u): %.*s\n", decoded.sequence, @as(c_int, @intCast(@min(decoded.length, max_payload))), &decoded.data);

    queryInfo(device) catch {};
}

pub export fn main(argc: c_int, argv: [*]const [*:0]const u8) c_int {
    const device = CreateFileA(device_name, GENERIC_READ | GENERIC_WRITE, 0, null, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, null);
    if (device == invalid_handle) {
        std.debug.print("Failed to open {s} (err={d}). Is the IOCTL driver started?\n", .{ device_name, GetLastError() });
        return 1;
    }
    defer _ = CloseHandle(device);
    exchange(device, argv[0..@intCast(argc)]) catch return 1;
    return 0;
}
