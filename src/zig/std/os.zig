pub const windows = struct {
    pub const kernel32 = struct {
        pub extern "kernel32" fn WriteFile(file: isize, buf: [*]const u8, len: u32, written: ?*u32, overlapped: ?*anyopaque) c_int;
        pub fn SetConsoleOutputCP(cp: u32) c_int {
            _ = cp;
            return 1;
        }
    };
};
