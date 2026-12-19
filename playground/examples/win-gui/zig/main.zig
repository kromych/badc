// A Windows GUI application: the loader enters WinMain, which shows a
// message box through user32.dll's MessageBoxA; `extern "user32"` names the
// library.
const MB_ICONINFORMATION: u32 = 0x40;

extern "user32" fn MessageBoxA(
    hwnd: ?*anyopaque,
    text: [*:0]const u8,
    caption: [*:0]const u8,
    kind: u32,
) callconv(.c) c_int;

pub export fn WinMain(
    instance: ?*anyopaque,
    prev: ?*anyopaque,
    cmdline: ?[*:0]const u8,
    show: c_int,
) c_int {
    _ = instance;
    _ = prev;
    _ = cmdline;
    _ = show;
    _ = MessageBoxA(null, "Hello from Zig!", "badc GUI", MB_ICONINFORMATION);
    return 0;
}
