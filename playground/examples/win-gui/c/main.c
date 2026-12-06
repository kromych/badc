/* A Windows GUI application: the loader enters WinMain, which shows a
   message box through user32.dll's MessageBoxA. */
#include <windows.h>

int WINAPI WinMain(HINSTANCE instance, HINSTANCE prev, LPSTR cmdline, int show) {
    (void)instance;
    (void)prev;
    (void)cmdline;
    (void)show;
    MessageBoxA(NULL, "Hello from C!", "badc GUI", MB_ICONINFORMATION);
    return 0;
}
