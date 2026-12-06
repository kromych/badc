// A Windows GUI application: the loader enters WinMain, which shows a
// message box through user32.dll's MessageBoxA; `@link` names the library.
module gui;

const uint MB_ICONINFORMATION = 0x40;

extern fn int message_box(void* hwnd, char* text, char* caption, uint kind)
    @extern("MessageBoxA") @link("user32");

fn int win_main(void* instance, void* prev, char* cmdline, int show) @export("WinMain")
{
    message_box(null, "Hello from C3!", "badc GUI", MB_ICONINFORMATION);
    return 0;
}
