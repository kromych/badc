// A Windows GUI application: the loader enters WinMain, which shows a
// message box through user32.dll's MessageBoxA. Hare names no library in
// its source; `-luser32` among the flags names it.
@symbol("MessageBoxA") fn message_box(hwnd: nullable *opaque, text: *const u8,
	caption: *const u8, kind: u32) int;

def MB_ICONINFORMATION: u32 = 0x40;

// The address of a literal's bytes, which carry their own terminator.
fn cstr(s: str) *const u8 = *(&s: **const u8);

export @symbol("WinMain") fn win_main(instance: *opaque, prev: nullable *opaque,
		cmdline: *u8, show: int) int = {
	message_box(null, cstr("Hello from Hare!\0"), cstr("badc GUI\0"),
		MB_ICONINFORMATION);
	return 0;
};
