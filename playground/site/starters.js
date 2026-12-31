import { EXAMPLE_SOURCES } from "./examples.js";
import { langForFilename } from "./highlight.js";

// Starter templates for every (binaryKind, platform) combination plus curated examples.
// Used on first visit (and whenever the editor still holds an unmodified starter)
// so switching Platform or Binary always gives clean, compiling code out of the box.

export const TARGET_META = {
  "linux-x64": { label: "Linux x86-64", family: "linux", arch: "x86-64", execFmt: "ELF64 PIE", sharedExt: ".so" },
  "linux-aarch64": { label: "Linux AArch64", family: "linux", arch: "AArch64", execFmt: "ELF64 PIE", sharedExt: ".so" },
  "macos-aarch64": { label: "macOS AArch64", family: "macos", arch: "AArch64", execFmt: "Mach-O (ad-hoc signed)", sharedExt: ".dylib" },
  "windows-x64": { label: "Windows x64", family: "windows", arch: "x86-64", execFmt: "PE32+ console .exe", sharedExt: ".dll" },
  "windows-arm64": { label: "Windows ARM64", family: "windows", arch: "ARM64", execFmt: "PE32+ console .exe", sharedExt: ".dll" },
};

export const BINARY_KINDS = {
  exe: { compat: "all", defaultTarget: "linux-x64" },
  shared: { compat: "all", defaultTarget: "linux-x64" },
  obj: { compat: "all", defaultTarget: "linux-x64" },
  "win-gui": { compat: "windows", defaultTarget: "windows-x64" },
  "win-driver": { compat: "windows", defaultTarget: "windows-x64" },
  "win-native": { compat: "windows", defaultTarget: "windows-x64" },
  "efi-app": { compat: "windows", defaultTarget: "windows-x64" },
  "efi-boot": { compat: "windows", defaultTarget: "windows-x64" },
  "efi-runtime": { compat: "windows", defaultTarget: "windows-x64" },
  "efi-rom": { compat: "windows", defaultTarget: "windows-x64" },
  freestanding: { compat: "linux", defaultTarget: "linux-x64" },
  "macos-bundle": { compat: "macos", defaultTarget: "macos-aarch64" },
};

export function isKindCompatible(kind, target) {
  if (!Object.hasOwn(BINARY_KINDS, kind) || !Object.hasOwn(TARGET_META, target)) return false;
  const info = BINARY_KINDS[kind];
  const meta = TARGET_META[target];
  return info.compat === "all" || info.compat === meta.family;
}

export function getStarter(binaryKind, target) {
  const safeTarget = Object.hasOwn(TARGET_META, target) ? target : "linux-x64";
  const meta = TARGET_META[safeTarget];

  switch (binaryKind) {
    case "exe":
      return `/* ${meta.label} (${meta.execFmt}) */
#include <stdio.h>

static long fib(int n) {
    long a = 0, b = 1;
    for (int i = 0; i < n; i++) {
        long t = a + b;
        a = b;
        b = t;
    }
    return a;
}

int main(void) {
    printf("Hello from badc on ${meta.label}!\\n");
    for (int n = 0; n <= 10; n++) {
        printf("fib(%2d) = %ld\\n", n, fib(n));
    }
    return 0;
}
`;

    case "shared":
      if (meta.family === "windows") {
        return `/* ${meta.label} PE32+ DLL (${meta.sharedExt}) -- non-static functions are exported */
#include <stddef.h>
#include <stdint.h>

int64_t add_i64(int64_t a, int64_t b) {
    return a + b;
}

uint32_t fnv1a_32(const uint8_t *data, size_t len) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < len; i++) {
        h ^= data[i];
        h *= 16777619u;
    }
    return h;
}

int DllMain(void *hinst, uint32_t reason, void *reserved) {
    (void)hinst;
    (void)reason;
    (void)reserved;
    return 1; /* TRUE */
}
`;
      }
      return `/* ${meta.label} Shared Library (${meta.sharedExt}) -- non-static functions are exported */
#include <stddef.h>
#include <stdint.h>

int64_t add_i64(int64_t a, int64_t b) {
    return a + b;
}

uint32_t fnv1a_32(const uint8_t *data, size_t len) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < len; i++) {
        h ^= data[i];
        h *= 16777619u;
    }
    return h;
}
`;

    case "obj":
      return `/* ${meta.label} Relocatable Object (.o) -- link with your system linker */
#include <stddef.h>
#include <stdint.h>

extern uint64_t external_combine(uint64_t acc, uint64_t item);

uint64_t fold_u32(const uint32_t *items, size_t count) {
    uint64_t acc = 0;
    for (size_t i = 0; i < count; i++) {
        acc = external_combine(acc, items[i]);
    }
    return acc;
}

int popcnt32(uint32_t x) {
    return __builtin_popcount(x);
}
`;

    case "win-gui":
      return `/* ${meta.label} GUI Executable (IMAGE_SUBSYSTEM_WINDOWS_GUI) */
#pragma dylib(user32, "user32.dll")
#pragma binding(user32::MessageBoxA, "MessageBoxA")

extern int MessageBoxA(void *hwnd, const char *text, const char *caption, unsigned int type);

int WinMain(void *hInstance, void *hPrevInstance, char *lpCmdLine, int nShowCmd) {
    (void)hInstance;
    (void)hPrevInstance;
    (void)lpCmdLine;
    (void)nShowCmd;
    MessageBoxA(0, "Hello from badc (${meta.label})!", "badc GUI", 0x40u);
    return 0;
}
`;

    case "win-driver":
      return `/* ${meta.label} Kernel Driver (.sys, IMAGE_SUBSYSTEM_NATIVE, non-paged) */
#include <stdint.h>

typedef int32_t NTSTATUS;
typedef struct DRIVER_OBJECT DRIVER_OBJECT;
typedef void (*PDRIVER_UNLOAD)(DRIVER_OBJECT *);

struct DRIVER_OBJECT {
    int16_t type;
    int16_t size;
    void *device_object;
    uint32_t flags;
    void *driver_start;
    uint32_t driver_size;
    void *driver_section;
    void *driver_extension;
    uint64_t driver_name[2];
    void *hardware_database;
    void *fast_io_dispatch;
    void *driver_init;
    void *driver_start_io;
    PDRIVER_UNLOAD driver_unload;
};

static volatile uint64_t g_unloads = 0;

static void driver_unload(DRIVER_OBJECT *drv) {
    (void)drv;
    g_unloads++;
}

NTSTATUS DriverEntry(DRIVER_OBJECT *driver_object, void *registry_path) {
    (void)registry_path;
    if (driver_object) {
        driver_object->driver_unload = driver_unload;
    }
    return 0; /* STATUS_SUCCESS */
}
`;

    case "win-native":
      return `/* ${meta.label} NT Native Application (IMAGE_SUBSYSTEM_NATIVE, no Win32) */
#include <stdint.h>

typedef int32_t NTSTATUS;

static volatile uint64_t g_boot_ticks = 0;

NTSTATUS NtProcessStartup(void *peb) {
    if (peb) {
        g_boot_ticks++;
    }
    return 0; /* STATUS_SUCCESS */
}
`;

    case "efi-app":
      return `/* ${meta.label} UEFI Application (.efi, IMAGE_SUBSYSTEM_EFI_APPLICATION) */
#include <stdint.h>

typedef uint64_t EFI_STATUS;
typedef void *EFI_HANDLE;
typedef uint16_t CHAR16;

typedef struct EFI_SIMPLE_TEXT_OUTPUT EFI_SIMPLE_TEXT_OUTPUT;
struct EFI_SIMPLE_TEXT_OUTPUT {
    EFI_STATUS (*Reset)(EFI_SIMPLE_TEXT_OUTPUT *self, uint8_t extended);
    EFI_STATUS (*OutputString)(EFI_SIMPLE_TEXT_OUTPUT *self, const CHAR16 *str);
};

typedef struct {
    uint64_t Signature;
    uint32_t Revision;
    uint32_t HeaderSize;
    uint32_t CRC32;
    uint32_t Reserved;
} EFI_TABLE_HEADER;

typedef struct {
    EFI_TABLE_HEADER Hdr;
    CHAR16 *FirmwareVendor;
    uint32_t FirmwareRevision;
    EFI_HANDLE ConsoleInHandle;
    void *ConIn;
    EFI_HANDLE ConsoleOutHandle;
    EFI_SIMPLE_TEXT_OUTPUT *ConOut;
} EFI_SYSTEM_TABLE;

EFI_STATUS efi_main(EFI_HANDLE image_handle, EFI_SYSTEM_TABLE *st) {
    (void)image_handle;
    static const CHAR16 msg[] = {
        'H','e','l','l','o',' ','U','E','F','I','!','\\r','\\n', 0
    };
    if (st && st->ConOut && st->ConOut->OutputString) {
        st->ConOut->OutputString(st->ConOut, msg);
    }
    return 0; /* EFI_SUCCESS */
}
`;

    case "efi-boot":
      return `/* ${meta.label} UEFI Boot Service Driver (.efi, IMAGE_SUBSYSTEM_EFI_BOOT_SERVICE_DRIVER) */
#include <stdint.h>

typedef uint64_t EFI_STATUS;
typedef void *EFI_HANDLE;

typedef struct {
    uint64_t Signature;
    uint32_t Revision;
    uint32_t HeaderSize;
    uint32_t CRC32;
    uint32_t Reserved;
} EFI_TABLE_HEADER;

typedef struct {
    EFI_TABLE_HEADER Hdr;
} EFI_SYSTEM_TABLE;

static uint32_t g_uefi_revision = 0;

EFI_STATUS efi_main(EFI_HANDLE image_handle, EFI_SYSTEM_TABLE *st) {
    (void)image_handle;
    if (!st) return 0x8000000000000002ULL; /* EFI_INVALID_PARAMETER */
    g_uefi_revision = st->Hdr.Revision;
    return 0; /* EFI_SUCCESS */
}
`;

    case "efi-runtime":
      return `/* ${meta.label} UEFI Runtime Driver (.efi, IMAGE_SUBSYSTEM_EFI_RUNTIME_DRIVER) */
#include <stdint.h>

typedef uint64_t EFI_STATUS;
typedef void *EFI_HANDLE;

static volatile uint64_t g_runtime_ready = 0;

EFI_STATUS efi_main(EFI_HANDLE image_handle, void *system_table) {
    (void)image_handle;
    if (!system_table) return 0x8000000000000002ULL; /* EFI_INVALID_PARAMETER */
    g_runtime_ready = 1;
    return 0; /* EFI_SUCCESS */
}
`;

    case "efi-rom":
      return `/* ${meta.label} UEFI PCI Option ROM (.rom, IMAGE_SUBSYSTEM_EFI_ROM) */
#include <stdint.h>

typedef uint64_t EFI_STATUS;
typedef void *EFI_HANDLE;

static volatile uint32_t g_rom_loaded = 0;

EFI_STATUS efi_main(EFI_HANDLE image_handle, void *system_table) {
    (void)image_handle;
    (void)system_table;
    g_rom_loaded = 1;
    return 0; /* EFI_SUCCESS */
}
`;

    case "freestanding":
      if (target === "linux-aarch64") {
        return `/* Linux AArch64 Freestanding ELF (_start, raw Linux syscalls, no libc) */
#include <stddef.h>

static void sys_write(int fd, const char *buf, size_t len) {
    register long x8 __asm__("x8") = 64;
    register long x0 __asm__("x0") = fd;
    register const char *x1 __asm__("x1") = buf;
    register size_t x2 __asm__("x2") = len;
    __asm__ volatile("svc #0" : "+r"(x0) : "r"(x8), "r"(x1), "r"(x2) : "memory");
}

static void sys_exit(int code) {
    register long x8 __asm__("x8") = 93;
    register long x0 __asm__("x0") = code;
    __asm__ volatile("svc #0" : : "r"(x8), "r"(x0));
    for (;;) {}
}

void _start(void) {
    static const char msg[] = "Hello from freestanding AArch64 ELF!\\n";
    sys_write(1, msg, sizeof(msg) - 1);
    sys_exit(0);
}
`;
      }
      return `/* Linux x86-64 Freestanding ELF (_start, raw Linux syscalls, no libc) */
#include <stddef.h>

static void sys_write(int fd, const char *buf, size_t len) {
    long ret;
    __asm__ volatile("syscall"
        : "=a"(ret)
        : "0"(1L), "D"((long)fd), "S"(buf), "d"(len)
        : "rcx", "r11", "memory");
    (void)ret;
}

static void sys_exit(int code) {
    __asm__ volatile("syscall" : : "a"(60L), "D"((long)code) : "rcx", "r11");
    for (;;) {}
}

void _start(void) {
    static const char msg[] = "Hello from freestanding x86-64 ELF!\\n";
    sys_write(1, msg, sizeof(msg) - 1);
    sys_exit(0);
}
`;

    case "macos-bundle":
      return `/* macOS AArch64 Loadable Bundle (.bundle, Mach-O MH_BUNDLE for dlopen) */
#include <stdint.h>

uint32_t bundle_api_version(void) {
    return 1;
}

int64_t bundle_transform(int64_t x, int64_t scale) {
    return x * scale + 1;
}
`;

    default:
      return getStarter("exe", target);
  }
}

export function getAsmStarter(target) {
  const safeTarget = Object.hasOwn(TARGET_META, target) ? target : "linux-x64";
  const meta = TARGET_META[safeTarget];
  if (meta.arch === "AArch64" || meta.arch === "ARM64") {
    return `// ${meta.label} assembly (assembled directly by badc)
.text
.globl add_scaled
add_scaled:
    lsl x1, x1, #2
    add x0, x0, x1
    ret

.globl sum_four
sum_four:
    add x0, x0, x1
    add x2, x2, x3
    add x0, x0, x2
    ret
`;
  }
  return `# ${meta.label} AT&T assembly (assembled directly by badc)
.text
.globl add_scaled
add_scaled:
    leaq (%rdi, %rsi, 4), %rax
    ret

.globl sum_four
sum_four:
    leaq (%rdi, %rsi), %rax
    addq %rdx, %rax
    addq %rcx, %rax
    ret
`;
}

export const LANGUAGE_STARTERS = {
  modula2: `(* Modula-2: ISO/IEC 10514-1 with the bundled library; (* comments *) nest *)
MODULE Fibonacci;

FROM InOut IMPORT WriteString, WriteCard, WriteLn;

CONST
  LIMIT = 10;

PROCEDURE Fib(n: CARDINAL): CARDINAL;
VAR
  a, b, t, i: CARDINAL;
BEGIN
  a := 0;
  b := 1;
  FOR i := 1 TO n DO
    t := a + b;
    a := b;
    b := t;
  END;
  RETURN a;
END Fib;

VAR
  k: CARDINAL;
BEGIN
  FOR k := 0 TO LIMIT DO
    WriteString("fib = ");
    WriteCard(Fib(k), 4);
    WriteLn;
  END;
END Fibonacci.
`,
  hare: `// Hare 0.26. Hare's standard library is not bundled: this program
// prints through the C library's putchar.
@symbol("putchar") fn putchar(c: int) int;

def LIMIT: uint = 10;

fn print(s: str) void = {
\tconst b = *(&s: *[]u8);
\tfor (let i = 0z; i < len(b); i += 1) {
\t\t_ = putchar(b[i]: int);
\t};
};

fn printu(n: u64) void = {
\tif (n >= 10) {
\t\tprintu(n / 10);
\t};
\t_ = putchar(48 + (n % 10): int);
};

fn fib(n: uint) u64 = {
\tlet a: u64 = 0u64, b: u64 = 1u64;
\tfor (let i: uint = 0; i < n; i += 1) {
\t\tconst t = a + b;
\t\ta = b;
\t\tb = t;
\t};
\treturn a;
};

export fn main() void = {
\tprint("Hello from Hare!\\n");
\tfor (let i: uint = 0; i <= LIMIT; i += 1) {
\t\tprint("fib(");
\t\tprintu(i);
\t\tprint(") = ");
\t\tprintu(fib(i));
\t\tprint("\\n");
\t};
};
`,
  c3: `// C3 with the bundled std::io, std::math and collections
module playground;
import std::io;

<* Compute the nth Fibonacci number.
   @require n >= 0 *>
fn ulong fib(int n) @inline {
    ulong a = 0;
    ulong b = 1;
    for (int i = 0; i < n; i++) {
        ulong t = a + b;
        a = b;
        b = t;
    }
    return a;
}

const int LIMIT = 10;

fn int main() {
    $if env::LINUX:
        io::printn("Hello from C3 on Linux!");
    $else
        io::printn("Hello from C3!");
    $endif
    for (int i = 0; i <= LIMIT; i++) {
        io::printfn("fib(%2d) = %d", i, fib(i));
    }
    return 0;
}
`,
  zig: `// Zig with the bundled std and @import("builtin")
const std = @import("std");
const builtin = @import("builtin");

fn fib(n: u32) u64 {
    var a: u64 = 0;
    var b: u64 = 1;
    var i: u32 = 0;
    while (i < n) : (i += 1) {
        const t = a + b;
        a = b;
        b = t;
    }
    return a;
}

const limit: u32 = 10;

pub fn main() !void {
    const io = std.Io.Threaded.global_single_threaded.io();
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    const out = &stdout.interface;
    if (builtin.os.tag == .linux) {
        try out.print("Hello from Zig on Linux!\\n", .{});
    } else {
        try out.print("Hello from Zig!\\n", .{});
    }
    var i: u32 = 0;
    while (i <= limit) : (i += 1) {
        try out.print("fib({d:2}) = {d}\\n", .{ i, fib(i) });
    }
}
`,
  fortran: `! Fortran 90/77 frontend lowering directly to badc SSA and native code
program fibonacci
    implicit none
    integer, parameter :: LIMIT = 10
    integer :: i

    print '(A)', 'Hello from Fortran 90!'
    do i = 0, LIMIT
        print '(A,I2,A,I0)', 'fib(', i, ') = ', fib(i)
    end do
contains
    pure integer(8) function fib(n) result(res)
        integer, intent(in) :: n
        integer(8) :: a, b, t
        integer :: k
        a = 0_8
        b = 1_8
        do k = 1, n
            t = a + b
            a = b
            b = t
        end do
        res = a
    end function fib
end program fibonacci
`,
  rust: `// Rust, checked and compiled by badc's own frontend
fn fib(n: u32) -> u64 {
    let (mut a, mut b) = (0, 1);
    for _ in 0..n {
        (a, b) = (b, a + b);
    }
    a
}

fn main() {
    println!("Hello from Rust!");
    for i in 0..=10 {
        println!("fib({i:2}) = {}", fib(i));
    }
}
`,
};

// An example names a `target` only when it is bound to that target's OS; the
// page opens the others on linux-x64.
export const EXAMPLES = [
  {
    id: "hello-fib",
    name: "Hello & Fibonacci",
    group: ["Cross-platform"],
    mode: "run",
    binaryKind: "exe",
    flags: "-O -Wall",
    // Each language's starter greets in its own words.
    sameOutput: false,
    // A variant is the files a language gives the example, or a function of
    // the target that returns them.
    variants: {
      c: (target) => ({ files: [{ name: "main.c", content: getStarter("exe", target) }] }),
      modula2: { files: [{ name: "Fibonacci.mod", content: LANGUAGE_STARTERS.modula2 }] },
      hare: { files: [{ name: "main.ha", content: LANGUAGE_STARTERS.hare }] },
      c3: { files: [{ name: "main.c3", content: LANGUAGE_STARTERS.c3 }] },
      zig: { files: [{ name: "main.zig", content: LANGUAGE_STARTERS.zig }] },
      fortran: { files: [{ name: "main.f90", content: LANGUAGE_STARTERS.fortran }] },
      rust: { files: [{ name: "main.rs", content: LANGUAGE_STARTERS.rust }] },
      asm: (target) => ({
        files: [{ name: "main.s", content: getAsmStarter(target) }],
        mode: "build",
        binaryKind: "obj",
      }),
    },
  },
  // Each language's version of these is under playground/examples/.
  ...EXAMPLE_SOURCES,
  {
    id: "modula2-modules",
    name: "Modula-2 Modules (Main.mod + Stack.def + Stack.mod)",
    group: ["Cross-platform"],
    mode: "run",
    binaryKind: "exe",
    flags: "-O",
    files: [
      {
        name: "Main.mod",
        content: `(* A program module importing a library module: Stack.def declares it,
   Stack.mod implements it, and the bundled STextIO and SWholeIO print. *)
MODULE Main;

FROM Stack IMPORT Push, Pop, Empty;
FROM STextIO IMPORT WriteString, WriteLn;
FROM SWholeIO IMPORT WriteInt;

VAR i: INTEGER;

BEGIN
  FOR i := 1 TO 6 DO
    Push(i * i)
  END;
  WriteString("squares, last first:");
  WHILE NOT Empty() DO
    WriteInt(Pop(), 4)
  END;
  WriteLn
END Main.
`,
      },
      {
        name: "Stack.def",
        content: `DEFINITION MODULE Stack;

PROCEDURE Push(x: INTEGER);
PROCEDURE Pop(): INTEGER;
PROCEDURE Empty(): BOOLEAN;

END Stack.
`,
      },
      {
        name: "Stack.mod",
        content: `IMPLEMENTATION MODULE Stack;

CONST Max = 64;

VAR
  items: ARRAY [0..Max - 1] OF INTEGER;
  top: CARDINAL;

PROCEDURE Push(x: INTEGER);
BEGIN
  items[top] := x;
  INC(top)
END Push;

PROCEDURE Pop(): INTEGER;
BEGIN
  DEC(top);
  RETURN items[top]
END Pop;

PROCEDURE Empty(): BOOLEAN;
BEGIN
  RETURN top = 0
END Empty;

BEGIN
  top := 0
END Stack.
`,
      },
    ],
  },
  {
    id: "hare-tagged-unions",
    name: "Hare Tagged Unions & Errors",
    group: ["Cross-platform"],
    mode: "run",
    binaryKind: "exe",
    flags: "-O",
    files: [
      {
        name: "shapes.ha",
        content: `// Tagged unions, an error type and match. Hare's standard library is not
// bundled, so the program prints through the C library's putchar.
@symbol("putchar") fn putchar(c: int) int;

type circle = struct { r: uint };
type square = struct { side: uint };
type shape = (circle | square);
type degenerate = !void;

fn print(s: str) void = {
	const b = *(&s: *[]u8);
	for (let i = 0z; i < len(b); i += 1) {
		_ = putchar(b[i]: int);
	};
};

fn printu(n: u64) void = {
	if (n >= 10) {
		printu(n / 10);
	};
	_ = putchar(48 + (n % 10): int);
};

// An approximation good enough for a demo: pi is 3.
fn area(s: shape) (uint | degenerate) = {
	match (s) {
	case let c: circle =>
		if (c.r == 0) {
			return degenerate;
		};
		return 3 * c.r * c.r;
	case let q: square =>
		return q.side * q.side;
	};
};

export fn main() void = {
	const shapes: [_]shape = [circle { r = 2 }, square { side = 3 }, circle { r = 0 }];
	for (let s .. shapes) {
		match (area(s)) {
		case let a: uint =>
			print("area ");
			printu(a);
			print("\\n");
		case degenerate =>
			print("degenerate shape\\n");
		};
	};
};
`,
      },
    ],
  },
  {
    id: "c3-optionals",
    name: "C3 Optionals, Faults & Generic List",
    group: ["Cross-platform"],
    mode: "run",
    binaryKind: "exe",
    flags: "-O",
    files: [
      {
        name: "lists.c3",
        content: `// Optionals and faults, a generic List from the bundled collections, and
// contracts checked at run time.
module lists;
import std::io;
import std::collections::list;

faultdef NOT_FOUND;

<* @require values.len > 0 *>
fn int? index_of(int[] values, int wanted) {
    foreach (i, v : values) {
        if (v == wanted) return (int)i;
    }
    return NOT_FOUND?;
}

fn int main() {
    List{int} squares;
    for (int i = 1; i <= 6; i++) squares.push(i * i);
    io::printfn("%d squares, the last %d", squares.len(), squares[squares.len() - 1]);

    int[] values = { 4, 8, 15, 16, 23, 42 };
    foreach (wanted : (int[]){ 23, 7 }) {
        if (try at = index_of(values, wanted)) {
            io::printfn("%d is at %d", wanted, at);
        } else {
            io::printfn("%d is not there", wanted);
        }
    }
    squares.free();
    return 0;
}
`,
      },
    ],
  },
  {
    id: "zig-comptime-errors",
    name: "Zig Comptime Generics & Error Unions",
    group: ["Cross-platform"],
    mode: "run",
    binaryKind: "exe",
    flags: "-O",
    files: [
      {
        name: "comptime_stack.zig",
        content: `// Comptime generic stack, error unions, tagged unions, and @Vector reduction.
const std = @import("std");

const StackError = error{ Empty, Full };

fn BoundedStack(comptime T: type, comptime cap: usize) type {
    return struct {
        items: [cap]T = undefined,
        len: usize = 0,

        pub fn push(self: *@This(), v: T) StackError!void {
            if (self.len >= cap) return error.Full;
            self.items[self.len] = v;
            self.len += 1;
        }

        pub fn pop(self: *@This()) StackError!T {
            if (self.len == 0) return error.Empty;
            self.len -= 1;
            return self.items[self.len];
        }
    };
}

pub fn main() !void {
    const io = std.Io.Threaded.global_single_threaded.io();
    var stdout = std.Io.File.stdout().writerStreaming(io, &.{});
    const out = &stdout.interface;
    var stack = BoundedStack(i32, 4){};
    var i: i32 = 1;
    while (i <= 5) : (i += 1) {
        stack.push(i * i) catch {
            try out.print("stack full at {d}\\n", .{i});
        };
    }
    try out.print("popped:", .{});
    while (stack.pop()) |v| {
        try out.print(" {d}", .{v});
    } else |_| {}
    try out.print("\\n", .{});

    const a: @Vector(4, i32) = .{ 10, 20, 30, 40 };
    const b: @Vector(4, i32) = .{ 1, 2, 3, 4 };
    try out.print("dot = {d}\\n", .{@reduce(.Add, a * b)});
}
`,
      },
    ],
  },
  {
    id: "fortran-modules",
    name: "Fortran 90 Modules, Arrays & Linear Algebra",
    group: ["Cross-platform"],
    mode: "run",
    binaryKind: "exe",
    flags: "-O",
    files: [
      {
        name: "main.f90",
        content: `! Multi-file Fortran 90: modules, derived types, whole-array ops, MATMUL,
! DOT_PRODUCT, ALLOCATABLE arrays, and formatted I/O.
program fortran_demo
    use linalg_mod, only: vec3, cross, norm2_vec, mat_trace
    implicit none

    type(vec3) :: u, v, w
    real(8), allocatable :: a(:,:), b(:,:), c(:,:)
    real(8) :: vals(6)
    integer :: i, j

    u = vec3(1.0d0, 2.0d0, 3.0d0)
    v = vec3(4.0d0, 5.0d0, 6.0d0)
    w = cross(u, v)
    print '(A,3(F6.2,1X))', 'u x v = ', w%x, w%y, w%z
    print '(A,F8.4)', '|u x v| = ', norm2_vec(w)

    allocate(a(3, 3), b(3, 3), c(3, 3))
    do j = 1, 3
        do i = 1, 3
            a(i, j) = dble(i + 2 * j)
            b(i, j) = dble(4 - i + j)
        end do
    end do
    c = matmul(a, b)
    print '(A,F8.2)', 'trace(A * B) = ', mat_trace(c)
    deallocate(a, b, c)

    vals = [(dble(i * i), i = 1, 6)]
    print '(A,F8.2,A,F8.2)', 'sum(squares) = ', sum(vals), ', dot(1..6, 1..6) = ', &
        dot_product([(dble(i), i = 1, 6)], [(dble(i), i = 1, 6)])
end program fortran_demo
`,
      },
      {
        name: "linalg_mod.f90",
        content: `module linalg_mod
    implicit none

    type :: vec3
        real(8) :: x, y, z
    end type vec3

contains
    pure type(vec3) function cross(a, b) result(r)
        type(vec3), intent(in) :: a, b
        r%x = a%y * b%z - a%z * b%y
        r%y = a%z * b%x - a%x * b%z
        r%z = a%x * b%y - a%y * b%x
    end function cross

    pure real(8) function norm2_vec(v) result(r)
        type(vec3), intent(in) :: v
        r = sqrt(v%x * v%x + v%y * v%y + v%z * v%z)
    end function norm2_vec

    pure real(8) function mat_trace(m) result(tr)
        real(8), intent(in) :: m(:,:)
        integer :: k, n
        n = min(size(m, 1), size(m, 2))
        tr = 0.0d0
        do k = 1, n
            tr = tr + m(k, k)
        end do
    end function mat_trace
end module linalg_mod
`,
      },
    ],
  },
];

// Precomputed set of every unmodified starter/example source so we never
// overwrite a user's own edits when they switch Platform or Binary dropdowns.
const KNOWN_STARTER_SOURCES = new Set();
for (const kind of Object.keys(BINARY_KINDS)) {
  for (const target of Object.keys(TARGET_META)) {
    if (isKindCompatible(kind, target)) {
      KNOWN_STARTER_SOURCES.add(getStarter(kind, target));
    }
  }
}
for (const target of Object.keys(TARGET_META)) {
  KNOWN_STARTER_SOURCES.add(getAsmStarter(target));
}
for (const src of Object.values(LANGUAGE_STARTERS)) {
  KNOWN_STARTER_SOURCES.add(src);
}

/// The example's version in `lang` for `target`: its language, files, mode,
/// binary kind and flags, or null when the example has none. An example without
/// variants comes only in the language its first file's name implies.
export function exampleVariant(ex, lang, target) {
  const files = ex.files || [{ name: "main.c", content: ex.source }];
  const v = ex.variants
    ? ex.variants[lang]
    : lang === langForFilename(files[0].name)
      ? { files }
      : null;
  const variant = typeof v === "function" ? v(target) : v;
  if (!variant) return null;
  return {
    lang,
    files: variant.files || null,
    bytes: variant.bytes,
    mode: variant.mode || ex.mode,
    binaryKind: variant.binaryKind || ex.binaryKind || "exe",
    flags: variant.flags ?? ex.flags,
  };
}

/// The version with its `files`, which a version build.py wrote to a file of
/// its own (`src`) has once that file is read.
export async function loadExampleVariant(ex, lang, target) {
  const variant = exampleVariant(ex, lang, target);
  if (!variant || variant.files) return variant;
  const own = ex.variants[lang];
  const url = new URL(own.src, import.meta.url);
  if (url.protocol === "file:") {
    const { readFile } = await import("node:fs/promises");
    own.files = JSON.parse(await readFile(url, "utf8"));
  } else {
    const resp = await fetch(url);
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    own.files = await resp.json();
  }
  return exampleVariant(ex, lang, target);
}

/// The order of the example menu's top-level groups.
const EXAMPLE_GROUP_ORDER = ["Cross-platform", "Playground Graphics", "Linux", "macOS", "Windows", "UEFI"];

/// The example menu's tree, from each example's `group` path (such as
/// `["Windows", "Drivers"]`): `{ label, path, items, groups, count }` per group.
export function buildExampleTree(examples = EXAMPLES) {
  const root = { label: "", path: "", items: [], groups: [], count: 0 };
  const byPath = new Map([["", root]]);

  function ensureGroup(segments) {
    let parent = root;
    let acc = "";
    for (const seg of segments) {
      acc = acc ? `${acc}/${seg}` : seg;
      let node = byPath.get(acc);
      if (!node) {
        node = { label: seg, path: acc, items: [], groups: [], count: 0 };
        byPath.set(acc, node);
        parent.groups.push(node);
      }
      parent = node;
    }
    return parent;
  }

  for (const ex of examples) {
    const segs = Array.isArray(ex.group) ? ex.group : [];
    ensureGroup(segs).items.push(ex);
  }

  const rankGroup = (label) => {
    const idx = EXAMPLE_GROUP_ORDER.indexOf(label);
    return idx === -1 ? EXAMPLE_GROUP_ORDER.length : idx;
  };
  root.groups.sort((a, b) => rankGroup(a.label) - rankGroup(b.label) || a.label.localeCompare(b.label));

  function tally(node) {
    let total = node.items.length;
    for (const child of node.groups) total += tally(child);
    node.count = total;
    return total;
  }
  tally(root);
  return root;
}

/// The languages an example comes in, in the page's order.
export function exampleLanguages(ex) {
  return ["c", "modula2", "hare", "c3", "zig", "fortran", "rust", "asm"].filter((l) => exampleVariant(ex, l, "linux-x64"));
}

export function isStarterSource(src) {
  return src === "" || KNOWN_STARTER_SOURCES.has(src);
}

function exampleCatalogEntry(ex) {
  const group = Array.isArray(ex.group) ? ex.group : [];
  return {
    id: ex.id,
    name: ex.name,
    group,
    group_path: group.length ? group.join("/") : "root",
    target: ex.target || "linux-x64",
    binary_kind: ex.binaryKind || "exe",
    mode: ex.mode || "run",
    flags: ex.flags || "-O -Wall",
    languages: exampleLanguages(ex),
  };
}

/**
 * Search built-in playground examples by keyword query, hierarchical group,
 * and/or language. Returns ranked catalog entries.
 */
export function searchExamples({ query = "", group = "", language = "" } = {}, examples = EXAMPLES) {
  const wantGroup = String(group || "").trim().toLowerCase();
  const wantLang = String(language || "").trim().toLowerCase();
  const q = String(query || "").trim().toLowerCase();
  const tokens = q ? q.split(/[^a-z0-9_+]+/).filter(Boolean) : [];

  const scored = [];
  for (const ex of examples) {
    const entry = exampleCatalogEntry(ex);
    const gPath = entry.group_path.toLowerCase();
    if (wantGroup) {
      if (wantGroup === "root") {
        if (gPath !== "root") continue;
      } else if (gPath !== wantGroup && !gPath.startsWith(wantGroup + "/")) {
        continue;
      }
    }
    if (wantLang && !entry.languages.includes(wantLang)) continue;

    if (!tokens.length) {
      scored.push({ entry, score: 1 });
      continue;
    }

    const idL = entry.id.toLowerCase();
    const nameL = entry.name.toLowerCase();
    const hay = [
      idL,
      nameL,
      gPath,
      entry.target.toLowerCase(),
      entry.binary_kind.toLowerCase(),
      entry.languages.join(" "),
    ].join(" ");

    let score = 0;
    if (idL === q || nameL === q) {
      score = 100;
    } else if (idL.startsWith(q) || nameL.startsWith(q)) {
      score = 85;
    } else if (idL.includes(q) || nameL.includes(q)) {
      score = 72;
    } else {
      let matched = 0;
      let nameHits = 0;
      for (const tok of tokens) {
        if (hay.includes(tok)) {
          matched++;
          if (idL.includes(tok) || nameL.includes(tok)) nameHits++;
        }
      }
      if (matched === 0) continue;
      score = matched === tokens.length ? 50 + nameHits * 5 : matched * 10 + nameHits * 3;
    }
    scored.push({ entry, score });
  }

  scored.sort((a, b) => b.score - a.score || a.entry.name.localeCompare(b.entry.name));
  return scored.map(({ entry, score }) => (tokens.length ? { ...entry, score } : entry));
}

/**
 * Resolve an example by exact ID/name or ranked keyword search.
 * Returns `{ ok: true, example }` when unambiguously found, or
 * `{ ok: false, ambiguous, error, matches }` otherwise.
 */
export function resolveExampleMatch({ id = "", query = "", group = "", language = "" } = {}, examples = EXAMPLES) {
  const idClean = String(id || "").trim();
  const qClean = String(query || "").trim();
  if (!idClean && !qClean) {
    return { ok: false, ambiguous: false, error: "Provide an example 'id' or search 'query'.", matches: [] };
  }

  if (idClean) {
    const exact = examples.find(
      (e) => e.id.toLowerCase() === idClean.toLowerCase() || e.name.toLowerCase() === idClean.toLowerCase()
    );
    if (exact) return { ok: true, example: exact, matches: [exampleCatalogEntry(exact)] };
  }

  const matches = searchExamples({ query: qClean || idClean, group, language }, examples);
  if (!matches.length) {
    return {
      ok: false,
      ambiguous: false,
      error: `No built-in example matched "${qClean || idClean}".`,
      matches: [],
    };
  }
  if (
    matches.length === 1 ||
    ((matches[0].score ?? 0) >= 70 && (matches[0].score ?? 0) > (matches[1]?.score ?? 0))
  ) {
    const found = examples.find((e) => e.id === matches[0].id);
    return { ok: true, example: found, matches: matches.slice(0, 5) };
  }
  return {
    ok: false,
    ambiguous: true,
    error: `Multiple examples matched "${qClean || idClean}": ${matches.slice(0, 6).map((m) => `${m.id} (${m.name})`).join(", ")}. Specify an exact id.`,
    matches: matches.slice(0, 8),
  };
}
