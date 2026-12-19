// A UEFI application: the firmware calls efi_main with the image's handle
// and the system table, and the program prints through the console's
// OutputString, which takes UTF-16.
const TableHeader = extern struct {
    signature: u64,
    revision: u32,
    header_size: u32,
    crc32: u32,
    reserved: u32,
};

const ResetFn = *const fn (*SimpleTextOutput, bool) callconv(.c) u64;
const OutputStringFn = *const fn (*SimpleTextOutput, [*]const u16) callconv(.c) u64;

const SimpleTextOutput = extern struct {
    reset: ResetFn,
    output_string: OutputStringFn,
};

const SystemTable = extern struct {
    hdr: TableHeader,
    firmware_vendor: ?[*]const u16,
    firmware_revision: u32,
    console_in_handle: ?*anyopaque,
    con_in: ?*anyopaque,
    console_out_handle: ?*anyopaque,
    con_out: *SimpleTextOutput,
};

const hello = [_]u16{
    'H', 'e', 'l', 'l', 'o', ' ', 'f', 'r', 'o', 'm', ' ', 'Z', 'i', 'g', '!', '\r', '\n', 0,
};

pub export fn efi_main(image: ?*anyopaque, st: *SystemTable) u64 {
    _ = image;
    _ = st.con_out.output_string(st.con_out, &hello);
    return 0;
}
