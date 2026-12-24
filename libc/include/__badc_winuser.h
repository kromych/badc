// Win32 GUI / GDI / WGL surface (user32.dll, gdi32.dll, opengl32.dll,
// shell32.dll). Widths and field order are pinned to the Win64 (LLP64) ABI so
// the structs match what the OS reads/writes on the other side of a call.
// Handles are opaque pointers (8 bytes). Bindings for the entry points below
// live in the consumer's link header; only the declarations are here.
// ---------------------------------------------------------------------------


// Empty error code returned by XInputGetKeystroke / message peeks.
#ifndef ERROR_DEVICE_NOT_CONNECTED
#define ERROR_DEVICE_NOT_CONNECTED 1167
#endif
#ifndef ERROR_EMPTY
#define ERROR_EMPTY 4306
#endif

// Word extraction from message parameters (minwindef.h).
#define LOWORD(l) ((WORD)((DWORD_PTR)(l) & 0xffff))
#define HIWORD(l) ((WORD)(((DWORD_PTR)(l) >> 16) & 0xffff))
#define MAKEINTRESOURCEA(i) ((LPSTR)((ULONG_PTR)((WORD)(i))))
#define MAKEINTRESOURCEW(i) ((LPWSTR)((ULONG_PTR)((WORD)(i))))
#define MAKEINTRESOURCE __MINGW_NAME_AW(MAKEINTRESOURCE)

struct tagPOINT { LONG x; LONG y; };
typedef struct tagPOINT POINT;
typedef struct tagPOINT *LPPOINT;
typedef struct tagPOINT *PPOINT;

struct tagRECT { LONG left; LONG top; LONG right; LONG bottom; };
typedef struct tagRECT RECT;
typedef struct tagRECT *LPRECT;
typedef struct tagRECT *PRECT;
typedef struct tagRECT *NPRECT;
typedef const RECT *LPCRECT;
typedef struct tagPOINT *NPPOINT;

// The other windef.h geometry types.
typedef struct _RECTL {
    LONG left;
    LONG top;
    LONG right;
    LONG bottom;
} RECTL, *PRECTL, *LPRECTL;
typedef const RECTL *LPCRECTL;
typedef struct _POINTL {
    LONG x;
    LONG y;
} POINTL, *PPOINTL;
typedef struct tagSIZE {
    LONG cx;
    LONG cy;
} SIZE, *PSIZE, *LPSIZE;
typedef SIZE SIZEL;
typedef SIZE *PSIZEL, *LPSIZEL;
typedef struct tagPOINTS {
    SHORT x;
    SHORT y;
} POINTS, *PPOINTS, *LPPOINTS;

struct tagMSG {
    HWND   hwnd;
    UINT   message;
    WPARAM wParam;
    LPARAM lParam;
    DWORD  time;
    POINT  pt;
};
typedef struct tagMSG MSG;
typedef struct tagMSG *LPMSG;
typedef struct tagMSG *PMSG;

#ifndef NOGDI
#include <wingdi.h>
#endif

// WndProc and enumeration callback shapes.
typedef LRESULT (*WNDPROC)(HWND, UINT, WPARAM, LPARAM);
typedef BOOL (CALLBACK *MONITORENUMPROC)(HMONITOR, HDC, LPRECT, LPARAM);

struct tagWNDCLASSA {
    UINT    style;
    WNDPROC lpfnWndProc;
    int     cbClsExtra;
    int     cbWndExtra;
    HINSTANCE hInstance;
    HICON   hIcon;
    HCURSOR hCursor;
    HBRUSH  hbrBackground;
    LPCSTR  lpszMenuName;
    LPCSTR  lpszClassName;
};
typedef struct tagWNDCLASSA WNDCLASSA;
typedef struct tagWNDCLASSA *LPWNDCLASSA;

struct tagWNDCLASSW {
    UINT    style;
    WNDPROC lpfnWndProc;
    int     cbClsExtra;
    int     cbWndExtra;
    HINSTANCE hInstance;
    HICON   hIcon;
    HCURSOR hCursor;
    HBRUSH  hbrBackground;
    const WCHAR *lpszMenuName;
    const WCHAR *lpszClassName;
};
typedef struct tagWNDCLASSW WNDCLASSW;
typedef struct tagWNDCLASSW *LPWNDCLASSW;

struct tagMINMAXINFO {
    POINT ptReserved;
    POINT ptMaxSize;
    POINT ptMaxPosition;
    POINT ptMinTrackSize;
    POINT ptMaxTrackSize;
};
typedef struct tagMINMAXINFO MINMAXINFO;
typedef struct tagMINMAXINFO *PMINMAXINFO;

struct tagWINDOWPLACEMENT {
    UINT  length;
    UINT  flags;
    UINT  showCmd;
    POINT ptMinPosition;
    POINT ptMaxPosition;
    RECT  rcNormalPosition;
};
typedef struct tagWINDOWPLACEMENT WINDOWPLACEMENT;
typedef struct tagWINDOWPLACEMENT *PWINDOWPLACEMENT;
typedef struct tagWINDOWPLACEMENT *LPWINDOWPLACEMENT;

struct tagMONITORINFO {
    DWORD cbSize;
    RECT  rcMonitor;
    RECT  rcWork;
    DWORD dwFlags;
};
typedef struct tagMONITORINFO MONITORINFO;
typedef struct tagMONITORINFO *LPMONITORINFO;

#ifndef CCHDEVICENAME
#define CCHDEVICENAME 32
#endif
typedef struct tagMONITORINFOEXW {
    DWORD cbSize;
    RECT  rcMonitor;
    RECT  rcWork;
    DWORD dwFlags;
    WCHAR szDevice[CCHDEVICENAME];
} MONITORINFOEXW, *LPMONITORINFOEXW;
typedef struct tagMONITORINFOEXA {
    DWORD cbSize;
    RECT  rcMonitor;
    RECT  rcWork;
    DWORD dwFlags;
    char  szDevice[CCHDEVICENAME];
} MONITORINFOEXA, *LPMONITORINFOEXA;

// Raw input (winuser.h).
struct tagRAWINPUTHEADER {
    DWORD  dwType;
    DWORD  dwSize;
    HANDLE hDevice;
    WPARAM wParam;
};
typedef struct tagRAWINPUTHEADER RAWINPUTHEADER;

struct tagRAWMOUSE {
    USHORT usFlags;
    USHORT usReserved;
    ULONG  ulButtons;
    ULONG  ulRawButtons;
    LONG   lLastX;
    LONG   lLastY;
    ULONG  ulExtraInformation;
};
typedef struct tagRAWMOUSE RAWMOUSE;

struct tagRAWKEYBOARD {
    USHORT MakeCode;
    USHORT Flags;
    USHORT Reserved;
    USHORT VKey;
    UINT   Message;
    ULONG  ExtraInformation;
};
typedef struct tagRAWKEYBOARD RAWKEYBOARD;

struct tagRAWHID {
    DWORD dwSizeHid;
    DWORD dwCount;
    BYTE  bRawData[1];
};
typedef struct tagRAWHID RAWHID;

struct tagRAWINPUT {
    RAWINPUTHEADER header;
    union {
        RAWMOUSE    mouse;
        RAWKEYBOARD keyboard;
        RAWHID      hid;
    } data;
};
typedef struct tagRAWINPUT RAWINPUT;

struct tagRAWINPUTDEVICE {
    USHORT usUsagePage;
    USHORT usUsage;
    DWORD  dwFlags;
    HWND   hwndTarget;
};
typedef struct tagRAWINPUTDEVICE RAWINPUTDEVICE;
typedef struct tagRAWINPUTDEVICE *PRAWINPUTDEVICE;
typedef const RAWINPUTDEVICE *PCRAWINPUTDEVICE;

// Raw-input device enumeration surface (GetRawInputDeviceList /
// GetRawInputDeviceInfo). Used to identify XInput HID devices.
typedef struct tagRAWINPUTDEVICELIST {
    HANDLE hDevice;
    DWORD  dwType;
} RAWINPUTDEVICELIST, *PRAWINPUTDEVICELIST;

typedef struct tagRID_DEVICE_INFO_MOUSE {
    DWORD dwId;
    DWORD dwNumberOfButtons;
    DWORD dwSampleRate;
    BOOL  fHasHorizontalWheel;
} RID_DEVICE_INFO_MOUSE;

typedef struct tagRID_DEVICE_INFO_KEYBOARD {
    DWORD dwType;
    DWORD dwSubType;
    DWORD dwKeyboardMode;
    DWORD dwNumberOfFunctionKeys;
    DWORD dwNumberOfIndicators;
    DWORD dwNumberOfKeysTotal;
} RID_DEVICE_INFO_KEYBOARD;

typedef struct tagRID_DEVICE_INFO_HID {
    DWORD  dwVendorId;
    DWORD  dwProductId;
    DWORD  dwVersionNumber;
    USHORT usUsagePage;
    USHORT usUsage;
} RID_DEVICE_INFO_HID;

typedef struct tagRID_DEVICE_INFO {
    DWORD cbSize;
    DWORD dwType;
    union {
        RID_DEVICE_INFO_MOUSE    mouse;
        RID_DEVICE_INFO_KEYBOARD keyboard;
        RID_DEVICE_INFO_HID      hid;
    };
} RID_DEVICE_INFO, *PRID_DEVICE_INFO;

#define RIM_TYPEMOUSE    0
#define RIM_TYPEKEYBOARD 1
#define RIM_TYPEHID      2
#define RIDI_DEVICENAME  0x20000007
#define RIDI_DEVICEINFO  0x2000000b

UINT GetRawInputDeviceList(PRAWINPUTDEVICELIST pRawInputDeviceList, PUINT puiNumDevices,
                           UINT cbSize);
UINT GetRawInputDeviceInfoA(HANDLE hDevice, UINT uiCommand, LPVOID pData, PUINT pcbSize);
UINT GetRawInputDeviceInfoW(HANDLE hDevice, UINT uiCommand, LPVOID pData, PUINT pcbSize);

struct _ICONINFO {
    BOOL    fIcon;
    DWORD   xHotspot;
    DWORD   yHotspot;
    HBITMAP hbmMask;
    HBITMAP hbmColor;
};
typedef struct _ICONINFO ICONINFO;
typedef struct _ICONINFO *PICONINFO;


// Window messages (winuser.h).
#define WM_NULL         0x0000
#define WM_DESTROY      0x0002
#define WM_MOVE         0x0003
#define WM_SIZE         0x0005
#define WM_ACTIVATE     0x0006
#define WM_PAINT        0x000F
#define WM_CLOSE        0x0010
#define WM_QUIT         0x0012
#define WM_GETMINMAXINFO 0x0024
#define WM_DEVICECHANGE 0x0219
#define WM_INPUT        0x00FF

// The CreateWindow position and size that picks the default (winuser.h).
#define CW_USEDEFAULT ((int)0x80000000)

// Window class styles (winuser.h).
#define CS_VREDRAW         0x0001
#define CS_HREDRAW         0x0002
#define CS_DBLCLKS         0x0008
#define CS_OWNDC           0x0020
#define CS_CLASSDC         0x0040
#define CS_PARENTDC        0x0080
#define CS_NOCLOSE         0x0200
#define CS_SAVEBITS        0x0800
#define CS_BYTEALIGNCLIENT 0x1000
#define CS_BYTEALIGNWINDOW 0x2000
#define CS_GLOBALCLASS     0x4000
#define CS_IME             0x00010000
#define CS_DROPSHADOW      0x00020000

// Window messages, styles, virtual keys and metrics RGFW's win32 backend
// reads. Canonical Win32 values; guarded so this augments the surface above.
#ifndef WM_MOUSEACTIVATE
#define WM_MOUSEACTIVATE 0x0021
#endif
#ifndef WM_SETICON
#define WM_SETICON 0x0080
#endif
#ifndef WM_NCHITTEST
#define WM_NCHITTEST 0x0084
#endif
#ifndef WM_NCLBUTTONDOWN
#define WM_NCLBUTTONDOWN 0x00A1
#endif
#ifndef WM_CHAR
#define WM_CHAR 0x0102
#endif
#ifndef WM_SYSKEYDOWN
#define WM_SYSKEYDOWN 0x0104
#endif
#ifndef WM_SYSKEYUP
#define WM_SYSKEYUP 0x0105
#endif
#ifndef WM_SYSCHAR
#define WM_SYSCHAR 0x0106
#endif
#ifndef WM_UNICHAR
#define WM_UNICHAR 0x0109
#endif
#ifndef WM_TIMER
#define WM_TIMER 0x0113
#endif
#ifndef WM_SIZING
#define WM_SIZING 0x0214
#endif
#ifndef WM_CAPTURECHANGED
#define WM_CAPTURECHANGED 0x0215
#endif
#ifndef WM_MOUSEHWHEEL
#define WM_MOUSEHWHEEL 0x020E
#endif
#ifndef WM_XBUTTONDOWN
#define WM_XBUTTONDOWN 0x020B
#endif
#ifndef WM_XBUTTONUP
#define WM_XBUTTONUP 0x020C
#endif
#ifndef WM_DISPLAYCHANGE
#define WM_DISPLAYCHANGE 0x007E
#endif
#ifndef WM_ENTERSIZEMOVE
#define WM_ENTERSIZEMOVE 0x0231
#endif
#ifndef WM_EXITSIZEMOVE
#define WM_EXITSIZEMOVE 0x0232
#endif
#ifndef WM_DPICHANGED
#define WM_DPICHANGED 0x02E0
#endif
#ifndef WM_DWMCOMPOSITIONCHANGED
#define WM_DWMCOMPOSITIONCHANGED 0x031E
#endif
#ifndef WM_DWMCOLORIZATIONCOLORCHANGED
#define WM_DWMCOLORIZATIONCOLORCHANGED 0x0320
#endif

#ifndef WS_EX_TOPMOST
#define WS_EX_TOPMOST 0x00000008
#endif
#ifndef WS_EX_APPWINDOW
#define WS_EX_APPWINDOW 0x00040000
#endif
#ifndef SW_MAXIMIZE
#define SW_MAXIMIZE 3
#endif
#ifndef SWP_NOACTIVATE
#define SWP_NOACTIVATE 0x0010
#endif
#ifndef SWP_NOOWNERZORDER
#define SWP_NOOWNERZORDER 0x0200
#endif
#ifndef HWND_TOPMOST
#define HWND_TOPMOST ((HWND)-1)
#endif
#ifndef HWND_NOTOPMOST
#define HWND_NOTOPMOST ((HWND)-2)
#endif
#ifndef SM_XVIRTUALSCREEN
#define SM_XVIRTUALSCREEN 76
#endif
#ifndef SM_YVIRTUALSCREEN
#define SM_YVIRTUALSCREEN 77
#endif
#ifndef SM_CXVIRTUALSCREEN
#define SM_CXVIRTUALSCREEN 78
#endif
#ifndef SM_CYVIRTUALSCREEN
#define SM_CYVIRTUALSCREEN 79
#endif
#ifndef MAPVK_VK_TO_VSC
#define MAPVK_VK_TO_VSC 0
#endif
#ifndef MAPVK_VSC_TO_VK
#define MAPVK_VSC_TO_VK 1
#endif
#ifndef KF_EXTENDED
#define KF_EXTENDED 0x0100
#endif
#ifndef HTCLIENT
#define HTCLIENT 1
#endif
#ifndef HTCAPTION
#define HTCAPTION 2
#endif
#ifndef UNICODE_NOCHAR
#define UNICODE_NOCHAR 0xFFFF
#endif
#ifndef MOUSE_MOVE_ABSOLUTE
#define MOUSE_MOVE_RELATIVE 0
#define MOUSE_MOVE_ABSOLUTE 0x01
#define MOUSE_VIRTUAL_DESKTOP 0x02
#endif
#ifndef XBUTTON1
#define XBUTTON1 0x0001
#define XBUTTON2 0x0002
#endif
#ifndef GET_X_LPARAM
#define GET_X_LPARAM(lp) ((int)(short)LOWORD(lp))
#define GET_Y_LPARAM(lp) ((int)(short)HIWORD(lp))
#define GET_XBUTTON_WPARAM(wp) (HIWORD(wp))
#endif
#ifndef ICON_SMALL
#define ICON_SMALL 0
#define ICON_BIG 1
#endif
#ifndef WMSZ_LEFT
#define WMSZ_LEFT 1
#define WMSZ_RIGHT 2
#define WMSZ_TOP 3
#define WMSZ_TOPLEFT 4
#define WMSZ_TOPRIGHT 5
#define WMSZ_BOTTOM 6
#define WMSZ_BOTTOMLEFT 7
#define WMSZ_BOTTOMRIGHT 8
#endif
#ifndef IMAGE_ICON
#define IMAGE_ICON 1
#endif
#ifndef LR_DEFAULTSIZE
#define LR_DEFAULTSIZE 0x00000040
#endif
#ifndef LR_SHARED
#define LR_SHARED 0x00008000
#endif
#ifndef IDI_APPLICATION
#define IDI_APPLICATION MAKEINTRESOURCE(32512)
#endif
#ifndef MONITORINFOF_PRIMARY
#define MONITORINFOF_PRIMARY 0x00000001
#endif
#ifndef ENUM_CURRENT_SETTINGS
#define ENUM_CURRENT_SETTINGS ((DWORD)-1)
#endif
#ifndef DISP_CHANGE_SUCCESSFUL
#define DISP_CHANGE_SUCCESSFUL 0
#endif
#ifndef CDS_UPDATEREGISTRY
#define CDS_UPDATEREGISTRY 0x00000001
#endif
#ifndef CDS_TEST
#define CDS_TEST 0x00000002
#endif
#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef FLASHW_STOP
#define FLASHW_STOP 0
#endif
#ifndef FLASHW_TRAY
#define FLASHW_TRAY 0x00000002
#endif
#ifndef FLASHW_TIMERNOFG
#define FLASHW_TIMERNOFG 0x0000000C
#endif

// Virtual-key codes (winuser.h).
#define VK_BACK      0x08
#define VK_TAB       0x09
#define VK_ESCAPE    0x1B
#define VK_DELETE    0x2E
#define VK_SEPARATOR 0x6C
#ifndef VK_RETURN
#define VK_RETURN 0x0D
#endif
#ifndef VK_CONTROL
#define VK_CONTROL 0x11
#endif
#ifndef VK_PAUSE
#define VK_PAUSE 0x13
#endif
#ifndef VK_PRIOR
#define VK_PRIOR 0x21
#endif
#ifndef VK_NEXT
#define VK_NEXT 0x22
#endif
#ifndef VK_END
#define VK_END 0x23
#endif
#ifndef VK_HOME
#define VK_HOME 0x24
#endif
#ifndef VK_LEFT
#define VK_LEFT 0x25
#endif
#ifndef VK_UP
#define VK_UP 0x26
#endif
#ifndef VK_RIGHT
#define VK_RIGHT 0x27
#endif
#ifndef VK_DOWN
#define VK_DOWN 0x28
#endif
#ifndef VK_SNAPSHOT
#define VK_SNAPSHOT 0x2C
#endif
#ifndef VK_INSERT
#define VK_INSERT 0x2D
#endif
#ifndef VK_LWIN
#define VK_LWIN 0x5B
#endif
#ifndef VK_RWIN
#define VK_RWIN 0x5C
#endif
#ifndef VK_APPS
#define VK_APPS 0x5D
#endif
#ifndef VK_NUMPAD0
#define VK_NUMPAD0 0x60
#define VK_NUMPAD1 0x61
#define VK_NUMPAD2 0x62
#define VK_NUMPAD3 0x63
#define VK_NUMPAD4 0x64
#define VK_NUMPAD5 0x65
#define VK_NUMPAD6 0x66
#define VK_NUMPAD7 0x67
#define VK_NUMPAD8 0x68
#define VK_NUMPAD9 0x69
#endif
#ifndef VK_MULTIPLY
#define VK_MULTIPLY 0x6A
#define VK_ADD 0x6B
#define VK_SUBTRACT 0x6D
#define VK_DECIMAL 0x6E
#define VK_DIVIDE 0x6F
#endif
#ifndef VK_F1
#define VK_F1 0x70
#define VK_F2 0x71
#define VK_F3 0x72
#define VK_F4 0x73
#define VK_F5 0x74
#define VK_F6 0x75
#define VK_F7 0x76
#define VK_F8 0x77
#define VK_F9 0x78
#define VK_F10 0x79
#define VK_F11 0x7A
#define VK_F12 0x7B
#define VK_F13 0x7C
#define VK_F14 0x7D
#define VK_F15 0x7E
#define VK_F16 0x7F
#define VK_F17 0x80
#define VK_F18 0x81
#define VK_F19 0x82
#define VK_F20 0x83
#define VK_F21 0x84
#define VK_F22 0x85
#define VK_F23 0x86
#define VK_F24 0x87
#endif
#ifndef VK_SCROLL
#define VK_SCROLL 0x91
#endif
#ifndef VK_LSHIFT
#define VK_LSHIFT 0xA0
#define VK_RSHIFT 0xA1
#define VK_LCONTROL 0xA2
#define VK_RCONTROL 0xA3
#define VK_LMENU 0xA4
#define VK_RMENU 0xA5
#endif
#ifndef MAKELONG
#define MAKELONG(a, b) ((LONG)(((WORD)((a) & 0xffff)) | ((DWORD)((WORD)((b) & 0xffff))) << 16))
#endif
#define WM_KEYDOWN      0x0100
#define WM_KEYUP        0x0101
#define WM_MOUSEMOVE    0x0200
#define WM_LBUTTONDOWN  0x0201
#define WM_LBUTTONUP    0x0202
#define WM_LBUTTONDBLCLK 0x0203
#define WM_RBUTTONDOWN  0x0204
#define WM_RBUTTONUP    0x0205
#define WM_MBUTTONDOWN  0x0207
#define WM_MBUTTONUP    0x0208
#define WM_MOUSEWHEEL   0x020A
#define WM_DROPFILES    0x0233
#define WM_MOUSELEAVE   0x02A3
#define WA_INACTIVE     0

// Window styles.
#define WS_OVERLAPPEDWINDOW 0x00CF0000
#define WS_POPUP            0x80000000
#define WS_VISIBLE         0x10000000
#define WS_CLIPSIBLINGS    0x04000000
#define WS_CLIPCHILDREN    0x02000000
#define WS_CAPTION         0x00C00000
#define WS_BORDER          0x00800000
#define WS_SYSMENU         0x00080000
#define WS_THICKFRAME      0x00040000
#define WS_SIZEBOX         0x00040000
#define WS_MINIMIZEBOX     0x00020000
#define WS_MAXIMIZEBOX     0x00010000
#define WS_EX_TRANSPARENT  0x00000020
#define WS_EX_LAYERED      0x00080000

// Pixel format flags / types (wingdi.h).

#define PM_REMOVE       0x0001
#define SW_HIDE         0
#define SW_SHOWNORMAL   1
#define SW_SHOWMINIMIZED 2
#define SW_SHOWMAXIMIZED 3
#define SW_MINIMIZE     6
#define SW_RESTORE      9
#define GWL_STYLE       (-16)
#define GWL_EXSTYLE     (-20)
#define GCLP_HICON      (-14)
#define GCLP_HCURSOR    (-12)
#define VK_SHIFT        0x10
#define VK_CAPITAL      0x14
#define VK_NUMLOCK      0x90
#define VK_LBUTTON                         0x01
#define VK_RBUTTON                         0x02
#define VK_CANCEL                          0x03
#define VK_MBUTTON                         0x04
#define VK_XBUTTON1                        0x05
#define VK_XBUTTON2                        0x06
#define VK_CLEAR                           0x0C
#define VK_MENU                            0x12
#define VK_KANA                            0x15
#define VK_HANGEUL                         0x15
#define VK_HANGUL                          0x15
#define VK_IME_ON                          0x16
#define VK_JUNJA                           0x17
#define VK_FINAL                           0x18
#define VK_HANJA                           0x19
#define VK_KANJI                           0x19
#define VK_IME_OFF                         0x1A
#define VK_CONVERT                         0x1C
#define VK_NONCONVERT                      0x1D
#define VK_ACCEPT                          0x1E
#define VK_MODECHANGE                      0x1F
#define VK_SPACE                           0x20
#define VK_SELECT                          0x29
#define VK_PRINT                           0x2A
#define VK_EXECUTE                         0x2B
#define VK_HELP                            0x2F
#define VK_SLEEP                           0x5F
#define VK_NAVIGATION_VIEW                 0x88
#define VK_NAVIGATION_MENU                 0x89
#define VK_NAVIGATION_UP                   0x8A
#define VK_NAVIGATION_DOWN                 0x8B
#define VK_NAVIGATION_LEFT                 0x8C
#define VK_NAVIGATION_RIGHT                0x8D
#define VK_NAVIGATION_ACCEPT               0x8E
#define VK_NAVIGATION_CANCEL               0x8F
#define VK_OEM_NEC_EQUAL                   0x92
#define VK_OEM_FJ_JISHO                    0x92
#define VK_OEM_FJ_MASSHOU                  0x93
#define VK_OEM_FJ_TOUROKU                  0x94
#define VK_OEM_FJ_LOYA                     0x95
#define VK_OEM_FJ_ROYA                     0x96
#define VK_BROWSER_BACK                    0xA6
#define VK_BROWSER_FORWARD                 0xA7
#define VK_BROWSER_REFRESH                 0xA8
#define VK_BROWSER_STOP                    0xA9
#define VK_BROWSER_SEARCH                  0xAA
#define VK_BROWSER_FAVORITES               0xAB
#define VK_BROWSER_HOME                    0xAC
#define VK_VOLUME_MUTE                     0xAD
#define VK_VOLUME_DOWN                     0xAE
#define VK_VOLUME_UP                       0xAF
#define VK_MEDIA_NEXT_TRACK                0xB0
#define VK_MEDIA_PREV_TRACK                0xB1
#define VK_MEDIA_STOP                      0xB2
#define VK_MEDIA_PLAY_PAUSE                0xB3
#define VK_LAUNCH_MAIL                     0xB4
#define VK_LAUNCH_MEDIA_SELECT             0xB5
#define VK_LAUNCH_APP1                     0xB6
#define VK_LAUNCH_APP2                     0xB7
#define VK_OEM_1                           0xBA
#define VK_OEM_PLUS                        0xBB
#define VK_OEM_COMMA                       0xBC
#define VK_OEM_MINUS                       0xBD
#define VK_OEM_PERIOD                      0xBE
#define VK_OEM_2                           0xBF
#define VK_OEM_3                           0xC0
#define VK_GAMEPAD_A                       0xC3
#define VK_GAMEPAD_B                       0xC4
#define VK_GAMEPAD_X                       0xC5
#define VK_GAMEPAD_Y                       0xC6
#define VK_GAMEPAD_RIGHT_SHOULDER          0xC7
#define VK_GAMEPAD_LEFT_SHOULDER           0xC8
#define VK_GAMEPAD_LEFT_TRIGGER            0xC9
#define VK_GAMEPAD_RIGHT_TRIGGER           0xCA
#define VK_GAMEPAD_DPAD_UP                 0xCB
#define VK_GAMEPAD_DPAD_DOWN               0xCC
#define VK_GAMEPAD_DPAD_LEFT               0xCD
#define VK_GAMEPAD_DPAD_RIGHT              0xCE
#define VK_GAMEPAD_MENU                    0xCF
#define VK_GAMEPAD_VIEW                    0xD0
#define VK_GAMEPAD_LEFT_THUMBSTICK_BUTTON  0xD1
#define VK_GAMEPAD_RIGHT_THUMBSTICK_BUTTON 0xD2
#define VK_GAMEPAD_LEFT_THUMBSTICK_UP      0xD3
#define VK_GAMEPAD_LEFT_THUMBSTICK_DOWN    0xD4
#define VK_GAMEPAD_LEFT_THUMBSTICK_RIGHT   0xD5
#define VK_GAMEPAD_LEFT_THUMBSTICK_LEFT    0xD6
#define VK_GAMEPAD_RIGHT_THUMBSTICK_UP     0xD7
#define VK_GAMEPAD_RIGHT_THUMBSTICK_DOWN   0xD8
#define VK_GAMEPAD_RIGHT_THUMBSTICK_RIGHT  0xD9
#define VK_GAMEPAD_RIGHT_THUMBSTICK_LEFT   0xDA
#define VK_OEM_4                           0xDB
#define VK_OEM_5                           0xDC
#define VK_OEM_6                           0xDD
#define VK_OEM_7                           0xDE
#define VK_OEM_8                           0xDF
#define VK_OEM_AX                          0xE1
#define VK_OEM_102                         0xE2
#define VK_ICO_HELP                        0xE3
#define VK_ICO_00                          0xE4
#define VK_PROCESSKEY                      0xE5
#define VK_ICO_CLEAR                       0xE6
#define VK_PACKET                          0xE7
#define VK_OEM_RESET                       0xE9
#define VK_OEM_JUMP                        0xEA
#define VK_OEM_PA1                         0xEB
#define VK_OEM_PA2                         0xEC
#define VK_OEM_PA3                         0xED
#define VK_OEM_WSCTRL                      0xEE
#define VK_OEM_CUSEL                       0xEF
#define VK_OEM_ATTN                        0xF0
#define VK_OEM_FINISH                      0xF1
#define VK_OEM_COPY                        0xF2
#define VK_OEM_AUTO                        0xF3
#define VK_OEM_ENLW                        0xF4
#define VK_OEM_BACKTAB                     0xF5
#define VK_ATTN                            0xF6
#define VK_CRSEL                           0xF7
#define VK_EXSEL                           0xF8
#define VK_EREOF                           0xF9
#define VK_PLAY                            0xFA
#define VK_ZOOM                            0xFB
#define VK_NONAME                          0xFC
#define VK_PA1                             0xFD
#define VK_OEM_CLEAR                       0xFE
#define MAPVK_VK_TO_CHAR 2
#define SM_CXSCREEN     0
#define SM_CYSCREEN     1
#define RID_INPUT       0x10000003
#define RIDEV_REMOVE    0x00000001
#define RIM_TYPEMOUSE   0
#define MONITOR_DEFAULTTOPRIMARY 0x00000001
#define WHEEL_DELTA     120
#define IDC_ARROW       MAKEINTRESOURCE(32512)
#define OCR_NORMAL      32512
#define OCR_IBEAM       32513
#define OCR_CROSS       32515
#define OCR_SIZENWSE    32642
#define OCR_SIZENESW    32643
#define OCR_SIZEWE      32644
#define OCR_SIZENS      32645
#define OCR_SIZEALL     32646
#define OCR_NO          32648
#define OCR_HAND        32649
#define OCR_WAIT        32514
#define OCR_UP          32516
#define OCR_APPSTARTING 32650
#define QS_ALLINPUT     0x04FF
#define CF_UNICODETEXT  13
#define CF_DIB          8
#define GMEM_MOVEABLE   0x0002
#define LWA_ALPHA       0x00000002
#define SWP_NOSIZE      0x0001
#define SWP_NOMOVE      0x0002
#define SWP_NOZORDER    0x0004
#define SWP_FRAMECHANGED 0x0020
#define SWP_SHOWWINDOW  0x0040
#define HWND_TOP        ((HWND)0)

// kernel32 movable-memory allocation (used for clipboard transfers).
#pragma binding(kernel32::GlobalAlloc,  "GlobalAlloc")
#pragma binding(kernel32::GlobalFree,   "GlobalFree")
#pragma binding(kernel32::GlobalLock,   "GlobalLock")
#pragma binding(kernel32::GlobalUnlock, "GlobalUnlock")
#pragma binding(kernel32::GlobalSize,   "GlobalSize")
HGLOBAL GlobalAlloc(UINT uFlags, SIZE_T dwBytes);
HGLOBAL GlobalFree(HGLOBAL hMem);
LPVOID GlobalLock(HGLOBAL hMem);
BOOL GlobalUnlock(HGLOBAL hMem);
SIZE_T GlobalSize(HGLOBAL hMem);

// A module's resources (libloaderapi.h) and the predefined types (winuser.h).
#pragma binding(kernel32::FindResourceA,   "FindResourceA")
#pragma binding(kernel32::FindResourceW,   "FindResourceW")
#pragma binding(kernel32::FindResourceExA, "FindResourceExA")
#pragma binding(kernel32::FindResourceExW, "FindResourceExW")
#pragma binding(kernel32::LoadResource,    "LoadResource")
#pragma binding(kernel32::LockResource,    "LockResource")
#pragma binding(kernel32::SizeofResource,  "SizeofResource")
#pragma binding(kernel32::FreeResource,    "FreeResource")
#pragma binding(user32::LoadStringA,       "LoadStringA")
#pragma binding(user32::LoadStringW,       "LoadStringW")
HRSRC FindResourceA(HMODULE hModule, LPCSTR lpName, LPCSTR lpType);
HRSRC FindResourceW(HMODULE hModule, LPCWSTR lpName, LPCWSTR lpType);
HRSRC FindResourceExA(HMODULE hModule, LPCSTR lpType, LPCSTR lpName, WORD wLanguage);
HRSRC FindResourceExW(HMODULE hModule, LPCWSTR lpType, LPCWSTR lpName, WORD wLanguage);
HGLOBAL LoadResource(HMODULE hModule, HRSRC hResInfo);
LPVOID LockResource(HGLOBAL hResData);
DWORD SizeofResource(HMODULE hModule, HRSRC hResInfo);
BOOL FreeResource(HGLOBAL hResData);
int LoadStringA(HINSTANCE hInstance, UINT uID, LPSTR lpBuffer, int cchBufferMax);
int LoadStringW(HINSTANCE hInstance, UINT uID, LPWSTR lpBuffer, int cchBufferMax);
#define FindResource __MINGW_NAME_AW(FindResource)
#define FindResourceEx __MINGW_NAME_AW(FindResourceEx)
#define LoadString __MINGW_NAME_AW(LoadString)
#define RT_CURSOR       MAKEINTRESOURCE(1)
#define RT_BITMAP       MAKEINTRESOURCE(2)
#define RT_ICON         MAKEINTRESOURCE(3)
#define RT_MENU         MAKEINTRESOURCE(4)
#define RT_DIALOG       MAKEINTRESOURCE(5)
#define RT_STRING       MAKEINTRESOURCE(6)
#define RT_FONTDIR      MAKEINTRESOURCE(7)
#define RT_FONT         MAKEINTRESOURCE(8)
#define RT_ACCELERATOR  MAKEINTRESOURCE(9)
#define RT_RCDATA       MAKEINTRESOURCE(10)
#define RT_MESSAGETABLE MAKEINTRESOURCE(11)
#define RT_GROUP_CURSOR MAKEINTRESOURCE(12)
#define RT_GROUP_ICON   MAKEINTRESOURCE(14)
#define RT_VERSION      MAKEINTRESOURCE(16)
#define RT_DLGINCLUDE   MAKEINTRESOURCE(17)
#define RT_PLUGPLAY     MAKEINTRESOURCE(19)
#define RT_VXD          MAKEINTRESOURCE(20)
#define RT_ANICURSOR    MAKEINTRESOURCE(21)
#define RT_ANIICON      MAKEINTRESOURCE(22)
#define RT_HTML         MAKEINTRESOURCE(23)
#define RT_MANIFEST     MAKEINTRESOURCE(24)

// user32.dll window, message, input, monitor, and clipboard entry points.
#pragma binding(user32::AdjustWindowRectEx,         "AdjustWindowRectEx")
#pragma binding(user32::BeginPaint,                 "BeginPaint")
#pragma binding(user32::BringWindowToTop,           "BringWindowToTop")
#pragma binding(user32::ChangeDisplaySettingsExW,   "ChangeDisplaySettingsExW")
#pragma binding(user32::ChangeDisplaySettingsExA,   "ChangeDisplaySettingsExA")
#pragma binding(user32::CharLowerBuffA,             "CharLowerBuffA")
#pragma binding(user32::CharLowerBuffW,             "CharLowerBuffW")
#pragma binding(user32::ClientToScreen,             "ClientToScreen")
#pragma binding(user32::ClipCursor,                 "ClipCursor")
#pragma binding(user32::CloseClipboard,             "CloseClipboard")
#pragma binding(user32::CreateIconIndirect,         "CreateIconIndirect")
#pragma binding(user32::CreateWindowExA,            "CreateWindowExA")
#pragma binding(user32::CreateWindowExW,            "CreateWindowExW")
#pragma binding(user32::DefWindowProcA,             "DefWindowProcA")
#pragma binding(user32::DefWindowProcW,             "DefWindowProcW")
#pragma binding(user32::DestroyCursor,              "DestroyCursor")
#pragma binding(user32::DestroyIcon,                "DestroyIcon")
#pragma binding(user32::DestroyWindow,              "DestroyWindow")
#pragma binding(user32::DispatchMessageA,           "DispatchMessageA")
#pragma binding(user32::DispatchMessageW,           "DispatchMessageW")
#pragma binding(user32::GetMessageA,                "GetMessageA")
#pragma binding(user32::GetMessageW,                "GetMessageW")
#pragma binding(user32::IsClipboardFormatAvailable, "IsClipboardFormatAvailable")
#pragma binding(user32::PeekMessageW,               "PeekMessageW")
#pragma binding(user32::PostQuitMessage,            "PostQuitMessage")
#pragma binding(user32::ReleaseCapture,             "ReleaseCapture")
#pragma binding(user32::SetCapture,                 "SetCapture")
#pragma binding(user32::SetRect,                    "SetRect")
#pragma binding(user32::UnregisterClassA,           "UnregisterClassA")
#pragma binding(user32::UnregisterClassW,           "UnregisterClassW")
#pragma binding(user32::EmptyClipboard,             "EmptyClipboard")
#pragma binding(user32::EndPaint,                   "EndPaint")
#pragma binding(user32::EnumDisplayDevicesA,        "EnumDisplayDevicesA")
#pragma binding(user32::EnumDisplayDevicesW,        "EnumDisplayDevicesW")
#pragma binding(user32::EnumDisplayMonitors,        "EnumDisplayMonitors")
#pragma binding(user32::EnumDisplaySettingsW,       "EnumDisplaySettingsW")
#pragma binding(user32::EnumDisplaySettingsA,       "EnumDisplaySettingsA")
#pragma binding(user32::FlashWindowEx,              "FlashWindowEx")
#pragma binding(user32::GetClientRect,              "GetClientRect")
#pragma binding(user32::GetClipboardData,           "GetClipboardData")
#pragma binding(user32::GetCursorPos,               "GetCursorPos")
#pragma binding(user32::GetDC,                      "GetDC")
#pragma binding(user32::GetForegroundWindow,        "GetForegroundWindow")
#pragma binding(user32::GetKeyNameTextA,            "GetKeyNameTextA")
#pragma binding(user32::GetKeyNameTextW,            "GetKeyNameTextW")
#pragma binding(user32::GetKeyState,                "GetKeyState")
#pragma binding(user32::GetKeyboardLayout,          "GetKeyboardLayout")
#pragma binding(user32::GetKeyboardState,           "GetKeyboardState")
#pragma binding(user32::GetLayeredWindowAttributes, "GetLayeredWindowAttributes")
#pragma binding(user32::GetMonitorInfoA,            "GetMonitorInfoA")
#pragma binding(user32::GetMonitorInfoW,            "GetMonitorInfoW")
#pragma binding(user32::GetPropW,                   "GetPropW")
#pragma binding(user32::GetPropA,                   "GetPropA")
#pragma binding(user32::GetRawInputData,            "GetRawInputData")
#pragma binding(user32::GetRawInputDeviceInfoA,     "GetRawInputDeviceInfoA")
#pragma binding(user32::GetRawInputDeviceInfoW,     "GetRawInputDeviceInfoW")
#pragma binding(user32::GetRawInputDeviceList,      "GetRawInputDeviceList")
#pragma binding(user32::GetSystemMetrics,           "GetSystemMetrics")
#pragma binding(user32::GetUpdateRect,              "GetUpdateRect")
#pragma binding(user32::GetUpdateRgn,               "GetUpdateRgn")
#pragma binding(user32::GetWindowLongA,             "GetWindowLongA")
#pragma binding(user32::GetWindowLongPtrA,          "GetWindowLongPtrA")
#pragma binding(user32::GetWindowLongPtrW,          "GetWindowLongPtrW")
#pragma binding(user32::GetWindowLongW,             "GetWindowLongW")
#pragma binding(user32::GetWindowPlacement,         "GetWindowPlacement")
#pragma binding(user32::GetWindowRect,              "GetWindowRect")
#pragma binding(user32::IsWindow,                   "IsWindow")
#pragma binding(user32::IsWindowVisible,            "IsWindowVisible")
#pragma binding(user32::IsZoomed,                   "IsZoomed")
#pragma binding(user32::KillTimer,                  "KillTimer")
#pragma binding(user32::LoadCursorA,                "LoadCursorA")
#pragma binding(user32::LoadCursorW,                "LoadCursorW")
#pragma binding(user32::LoadIconA,                  "LoadIconA")
#pragma binding(user32::LoadIconW,                  "LoadIconW")
#pragma binding(user32::LoadImageA,                 "LoadImageA")
#pragma binding(user32::LoadImageW,                 "LoadImageW")
#pragma binding(user32::MapVirtualKeyA,             "MapVirtualKeyA")
#pragma binding(user32::MapVirtualKeyW,             "MapVirtualKeyW")
#pragma binding(user32::MessageBoxA,                "MessageBoxA")
#pragma binding(user32::MessageBoxW,                "MessageBoxW")
#pragma binding(user32::MonitorFromPoint,           "MonitorFromPoint")
#pragma binding(user32::MonitorFromWindow,          "MonitorFromWindow")
#pragma binding(user32::MoveWindow,                 "MoveWindow")
#pragma binding(user32::MsgWaitForMultipleObjects,  "MsgWaitForMultipleObjects")
#pragma binding(user32::OpenClipboard,              "OpenClipboard")
#pragma binding(user32::PeekMessageA,               "PeekMessageA")
#pragma binding(user32::PostMessageA,               "PostMessageA")
#pragma binding(user32::PostMessageW,               "PostMessageW")
#pragma binding(user32::RegisterClassA,             "RegisterClassA")
#pragma binding(user32::RegisterClassW,             "RegisterClassW")
#pragma binding(user32::RegisterRawInputDevices,    "RegisterRawInputDevices")
#pragma binding(user32::ReleaseDC,                  "ReleaseDC")
#pragma binding(user32::RemovePropW,                "RemovePropW")
#pragma binding(user32::RemovePropA,                "RemovePropA")
#pragma binding(user32::ScreenToClient,             "ScreenToClient")
#pragma binding(user32::SendMessageA,               "SendMessageA")
#pragma binding(user32::SendMessageW,               "SendMessageW")
#pragma binding(user32::SetClassLongPtrA,           "SetClassLongPtrA")
#pragma binding(user32::SetClassLongPtrW,           "SetClassLongPtrW")
#pragma binding(user32::SetClipboardData,           "SetClipboardData")
#pragma binding(user32::SetCursor,                  "SetCursor")
#pragma binding(user32::SetCursorPos,               "SetCursorPos")
#pragma binding(user32::SetFocus,                   "SetFocus")
#pragma binding(user32::SetForegroundWindow,        "SetForegroundWindow")
#pragma binding(user32::SetLayeredWindowAttributes, "SetLayeredWindowAttributes")
#pragma binding(user32::SetProcessDPIAware,         "SetProcessDPIAware")
#pragma binding(user32::SetPropW,                   "SetPropW")
#pragma binding(user32::SetPropA,                   "SetPropA")
#pragma binding(user32::SetTimer,                   "SetTimer")
#pragma binding(user32::SetWindowLongA,             "SetWindowLongA")
#pragma binding(user32::SetWindowLongPtrA,          "SetWindowLongPtrA")
#pragma binding(user32::SetWindowLongPtrW,          "SetWindowLongPtrW")
#pragma binding(user32::SetWindowLongW,             "SetWindowLongW")
#pragma binding(user32::SetWindowPos,               "SetWindowPos")
#pragma binding(user32::SetWindowTextA,             "SetWindowTextA")
#pragma binding(user32::SetWindowTextW,             "SetWindowTextW")
#pragma binding(user32::ShowWindow,                 "ShowWindow")
#pragma binding(user32::ToAscii,                    "ToAscii")
#pragma binding(user32::ToUnicodeEx,                "ToUnicodeEx")
#pragma binding(user32::TranslateMessage,           "TranslateMessage")
#define CreateWindowA(cls, name, style, x, y, w, h, parent, menu, inst, param) \
    CreateWindowExA(0, cls, name, style, x, y, w, h, parent, menu, inst, param)
HWND CreateWindowExA(DWORD dwExStyle, LPCSTR lpClassName, LPCSTR lpWindowName,
                     DWORD dwStyle, int X, int Y, int nWidth, int nHeight,
                     HWND hWndParent, HMENU hMenu, HINSTANCE hInstance, LPVOID lpParam);
ATOM RegisterClassA(const WNDCLASSA *lpWndClass);
LRESULT DefWindowProcA(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);

#define CreateWindowW(cls, name, style, x, y, w, h, parent, menu, inst, param) \
    CreateWindowExW(0, cls, name, style, x, y, w, h, parent, menu, inst, param)
HWND CreateWindowExW(DWORD dwExStyle, LPCWSTR lpClassName, LPCWSTR lpWindowName,
                     DWORD dwStyle, int X, int Y, int nWidth, int nHeight,
                     HWND hWndParent, HMENU hMenu, HINSTANCE hInstance, LPVOID lpParam);
ATOM RegisterClassW(const WNDCLASSW *lpWndClass);
LRESULT DefWindowProcW(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
HANDLE GetPropW(HWND hWnd, LPCWSTR lpString);
HANDLE GetPropA(HWND hWnd, LPCSTR lpString);
BOOL SetPropW(HWND hWnd, LPCWSTR lpString, HANDLE hData);
BOOL SetPropA(HWND hWnd, LPCSTR lpString, HANDLE hData);
HANDLE RemovePropW(HWND hWnd, LPCWSTR lpString);
HANDLE RemovePropA(HWND hWnd, LPCSTR lpString);

// Registry read used for the Windows dark-mode query.
#pragma binding(advapi32::RegGetValueW, "RegGetValueW")
#pragma binding(advapi32::RegGetValueA, "RegGetValueA")
#define RRF_RT_REG_DWORD 0x00000010
LSTATUS RegGetValueW(HKEY hkey, LPCWSTR lpSubKey, LPCWSTR lpValue, DWORD dwFlags,
                     LPDWORD pdwType, PVOID pvData, LPDWORD pcbData);
LSTATUS RegGetValueA(HKEY hkey, LPCSTR lpSubKey, LPCSTR lpValue, DWORD dwFlags,
                     LPDWORD pdwType, PVOID pvData, LPDWORD pcbData);

// The display, paint and timer surface.
typedef void (CALLBACK *TIMERPROC)(HWND, UINT, UINT_PTR, DWORD);


typedef struct tagPAINTSTRUCT {
    HDC  hdc;
    BOOL fErase;
    RECT rcPaint;
    BOOL fRestore;
    BOOL fIncUpdate;
    BYTE rgbReserved[32];
} PAINTSTRUCT, *LPPAINTSTRUCT;

typedef struct tagFLASHWINFO {
    UINT  cbSize;
    HWND  hwnd;
    DWORD dwFlags;
    UINT  uCount;
    DWORD dwTimeout;
} FLASHWINFO, *PFLASHWINFO;

BOOL GetKeyboardState(PBYTE lpKeyState);
HKL GetKeyboardLayout(DWORD idThread);
UINT MapVirtualKeyW(UINT uCode, UINT uMapType);
int ToUnicodeEx(UINT wVirtKey, UINT wScanCode, const BYTE *lpKeyState, LPWSTR pwszBuff,
                int cchBuff, UINT wFlags, HKL dwhkl);
// The display-mode calls take <wingdi.h>'s structures, as in winuser.h.
#ifndef NOGDI
LONG ChangeDisplaySettingsExW(LPCWSTR lpszDeviceName, DEVMODEW *lpDevMode, HWND hwnd,
                              DWORD dwflags, LPVOID lParam);
LONG ChangeDisplaySettingsExA(LPCSTR lpszDeviceName, DEVMODEA *lpDevMode, HWND hwnd,
                              DWORD dwflags, LPVOID lParam);
BOOL EnumDisplayDevicesW(LPCWSTR lpDevice, DWORD iDevNum,
                         PDISPLAY_DEVICEW lpDisplayDevice, DWORD dwFlags);
BOOL EnumDisplaySettingsW(LPCWSTR lpszDeviceName, DWORD iModeNum, DEVMODEW *lpDevMode);
BOOL EnumDisplaySettingsA(LPCSTR lpszDeviceName, DWORD iModeNum, DEVMODEA *lpDevMode);
#endif
BOOL FlashWindowEx(PFLASHWINFO pfwi);
BOOL GetMonitorInfoW(HMONITOR hMonitor, LPMONITORINFO lpmi);
BOOL IsZoomed(HWND hWnd);
HICON LoadIconA(HINSTANCE hInstance, LPCSTR lpIconName);
HICON LoadIconW(HINSTANCE hInstance, LPCWSTR lpIconName);
HANDLE LoadImageA(HINSTANCE hInst, LPCSTR name, UINT type, int cx, int cy, UINT fuLoad);
HANDLE LoadImageW(HINSTANCE hInst, LPCWSTR name, UINT type, int cx, int cy, UINT fuLoad);
LONG_PTR GetWindowLongPtrA(HWND hWnd, int nIndex);
LONG_PTR GetWindowLongPtrW(HWND hWnd, int nIndex);
LONG_PTR SetWindowLongPtrA(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
LONG_PTR SetWindowLongPtrW(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
BOOL SetWindowTextW(HWND hWnd, LPCWSTR lpString);
LRESULT SendMessageA(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
LRESULT SendMessageW(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
HWND SetFocus(HWND hWnd);
BOOL SetForegroundWindow(HWND hWnd);
UINT_PTR SetTimer(HWND hWnd, UINT_PTR nIDEvent, UINT uElapse, TIMERPROC lpTimerFunc);
BOOL KillTimer(HWND hWnd, UINT_PTR uIDEvent);
HDC BeginPaint(HWND hWnd, LPPAINTSTRUCT lpPaint);
BOOL EndPaint(HWND hWnd, const PAINTSTRUCT *lpPaint);
BOOL GetUpdateRect(HWND hWnd, LPRECT lpRect, BOOL bErase);
int GetUpdateRgn(HWND hWnd, HRGN hRgn, BOOL bErase);
BOOL BringWindowToTop(HWND hWnd);
BOOL AdjustWindowRectEx(LPRECT lpRect, DWORD dwStyle, BOOL bMenu, DWORD dwExStyle);
BOOL MoveWindow(HWND hWnd, int X, int Y, int nWidth, int nHeight, BOOL bRepaint);

// Message boxes (winuser.h): the button set, the icon, and the button chosen.
#define MB_OK                0x00000000L
#define MB_OKCANCEL          0x00000001L
#define MB_ABORTRETRYIGNORE  0x00000002L
#define MB_YESNOCANCEL       0x00000003L
#define MB_YESNO             0x00000004L
#define MB_RETRYCANCEL       0x00000005L
#define MB_ICONHAND          0x00000010L
#define MB_ICONQUESTION      0x00000020L
#define MB_ICONEXCLAMATION   0x00000030L
#define MB_ICONASTERISK      0x00000040L
#define MB_ICONERROR         MB_ICONHAND
#define MB_ICONSTOP          MB_ICONHAND
#define MB_ICONWARNING       MB_ICONEXCLAMATION
#define MB_ICONINFORMATION   MB_ICONASTERISK
#define IDOK     1
#define IDCANCEL 2
#define IDABORT  3
#define IDRETRY  4
#define IDIGNORE 5
#define IDYES    6
#define IDNO     7
int MessageBoxA(HWND hWnd, LPCSTR lpText, LPCSTR lpCaption, UINT uType);
int MessageBoxW(HWND hWnd, LPCWSTR lpText, LPCWSTR lpCaption, UINT uType);
BOOL ShowWindow(HWND hWnd, int nCmdShow);
HDC GetDC(HWND hWnd);
int ReleaseDC(HWND hWnd, HDC hDC);
BOOL GetWindowRect(HWND hWnd, LPRECT lpRect);
BOOL GetClientRect(HWND hWnd, LPRECT lpRect);
BOOL DestroyWindow(HWND hWnd);
BOOL GetMessageA(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax);
BOOL GetMessageW(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax);
BOOL PeekMessageW(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax,
                  UINT wRemoveMsg);
LRESULT DispatchMessageW(const MSG *lpMsg);
VOID PostQuitMessage(int nExitCode);
HWND SetCapture(HWND hWnd);
BOOL ReleaseCapture(VOID);
BOOL SetRect(LPRECT lprc, int xLeft, int yTop, int xRight, int yBottom);
BOOL IsClipboardFormatAvailable(UINT format);
BOOL UnregisterClassA(LPCSTR lpClassName, HINSTANCE hInstance);
BOOL UnregisterClassW(LPCWSTR lpClassName, HINSTANCE hInstance);
BOOL PeekMessageA(LPMSG lpMsg, HWND hWnd, UINT wMsgFilterMin, UINT wMsgFilterMax,
                  UINT wRemoveMsg);
BOOL TranslateMessage(const MSG *lpMsg);
LRESULT DispatchMessageA(const MSG *lpMsg);
BOOL PostMessageA(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
BOOL PostMessageW(HWND hWnd, UINT Msg, WPARAM wParam, LPARAM lParam);
DWORD MsgWaitForMultipleObjects(DWORD nCount, const HANDLE *pHandles, BOOL fWaitAll,
                                DWORD dwMilliseconds, DWORD dwWakeMask);
HCURSOR LoadCursorA(HINSTANCE hInstance, LPCSTR lpCursorName);
HCURSOR LoadCursorW(HINSTANCE hInstance, LPCWSTR lpCursorName);
SHORT GetKeyState(int nVirtKey);
int GetKeyNameTextA(LONG lParam, LPSTR lpString, int cchSize);
int GetKeyNameTextW(LONG lParam, LPWSTR lpString, int cchSize);
UINT MapVirtualKeyA(UINT uCode, UINT uMapType);
int ToAscii(UINT uVirtKey, UINT uScanCode, const BYTE *lpKeyState, LPWORD lpChar,
            UINT uFlags);
UINT GetRawInputData(HRAWINPUT hRawInput, UINT uiCommand, LPVOID pData, PUINT pcbSize,
                     UINT cbSizeHeader);
BOOL RegisterRawInputDevices(PCRAWINPUTDEVICE pRawInputDevices, UINT uiNumDevices,
                             UINT cbSize);
BOOL ClipCursor(const RECT *lpRect);
BOOL GetCursorPos(LPPOINT lpPoint);
BOOL SetCursorPos(int X, int Y);
BOOL ClientToScreen(HWND hWnd, LPPOINT lpPoint);
BOOL ScreenToClient(HWND hWnd, LPPOINT lpPoint);
BOOL IsWindow(HWND hWnd);
BOOL IsWindowVisible(HWND hWnd);
BOOL GetWindowPlacement(HWND hWnd, WINDOWPLACEMENT *lpwndpl);
ULONG_PTR SetClassLongPtrA(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
ULONG_PTR SetClassLongPtrW(HWND hWnd, int nIndex, LONG_PTR dwNewLong);
HCURSOR SetCursor(HCURSOR hCursor);
BOOL DestroyCursor(HCURSOR hCursor);
BOOL DestroyIcon(HICON hIcon);
BOOL SetWindowPos(HWND hWnd, HWND hWndInsertAfter, int X, int Y, int cx, int cy,
                  UINT uFlags);
BOOL SetWindowTextA(HWND hWnd, LPCSTR lpString);
LONG GetWindowLongW(HWND hWnd, int nIndex);
LONG SetWindowLongW(HWND hWnd, int nIndex, LONG dwNewLong);
LONG GetWindowLongA(HWND hWnd, int nIndex);
LONG SetWindowLongA(HWND hWnd, int nIndex, LONG dwNewLong);
BOOL GetLayeredWindowAttributes(HWND hwnd, COLORREF *pcrKey, BYTE *pbAlpha,
                                DWORD *pdwFlags);
BOOL SetLayeredWindowAttributes(HWND hwnd, COLORREF crKey, BYTE bAlpha, DWORD dwFlags);
int GetSystemMetrics(int nIndex);
HMONITOR MonitorFromPoint(POINT pt, DWORD dwFlags);
HMONITOR MonitorFromWindow(HWND hwnd, DWORD dwFlags);
BOOL EnumDisplayMonitors(HDC hdc, LPCRECT lprcClip, MONITORENUMPROC lpfnEnum,
                         LPARAM dwData);
#ifndef NOGDI
BOOL EnumDisplayDevicesA(LPCSTR lpDevice, DWORD iDevNum,
                         PDISPLAY_DEVICEA lpDisplayDevice, DWORD dwFlags);
#endif
BOOL GetMonitorInfoA(HMONITOR hMonitor, LPMONITORINFO lpmi);
BOOL SetProcessDPIAware(VOID);
HWND GetForegroundWindow(VOID);
BOOL OpenClipboard(HWND hWndNewOwner);
BOOL CloseClipboard(VOID);
HANDLE GetClipboardData(UINT uFormat);
BOOL EmptyClipboard(VOID);
HANDLE SetClipboardData(UINT uFormat, HANDLE hMem);
DWORD CharLowerBuffA(LPSTR lpsz, DWORD cchLength);
DWORD CharLowerBuffW(LPWSTR lpsz, DWORD cchLength);

HICON CreateIconIndirect(PICONINFO piconinfo);
