import { EXAMPLE_SOURCES } from "./examples.js";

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
};

export const EXAMPLES = [
  {
    id: "hello-fib",
    name: "Hello & Fibonacci",
    target: "linux-x64",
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
    id: "multifile-c",
    name: "Multi-file C (main.c + math.h + math.c)",
    target: "linux-x64",
    mode: "run",
    binaryKind: "exe",
    flags: "-O -Wall",
    files: [
      {
        name: "main.c",
        content: `/* Multi-file C project: runs in the SSA interpreter AND links natively! */
#include <stdio.h>
#include "math_utils.h"

int main(void) {
    printf("gcd(84, 30)   = %lld\\n", (long long)gcd_i64(84, 30));
    printf("pow(2, 16)    = %lld\\n", (long long)ipow_i64(2, 16));
    printf("calls so far  = %d\\n", g_math_calls);
    return 0;
}
`,
      },
      {
        name: "math_utils.h",
        content: `#pragma once
#include <stdint.h>

extern int g_math_calls;

int64_t gcd_i64(int64_t a, int64_t b);
int64_t ipow_i64(int64_t base, int exp);
`,
      },
      {
        name: "math_utils.c",
        content: `#include "math_utils.h"

int g_math_calls = 0;

int64_t gcd_i64(int64_t a, int64_t b) {
    g_math_calls++;
    if (a < 0) a = -a;
    if (b < 0) b = -b;
    while (b != 0) {
        int64_t t = a % b;
        a = b;
        b = t;
    }
    return a;
}

int64_t ipow_i64(int64_t base, int exp) {
    g_math_calls++;
    int64_t res = 1;
    while (exp > 0) {
        if (exp & 1) res *= base;
        base *= base;
        exp >>= 1;
    }
    return res;
}
`,
      },
    ],
  },
  {
    id: "multifile-c-asm",
    name: "C + Assembly Linked (main.c + fast.S)",
    target: "linux-x64",
    mode: "build",
    binaryKind: "exe",
    flags: "-O -Wall",
    files: [
      {
        name: "main.c",
        content: `/* Links C with cross-platform assembly (fast.S) into one native binary!
 * Switch Platform (Linux / macOS / Windows, x86-64 / AArch64) and build. */
#include <stdint.h>
#include <stdio.h>

extern int64_t add_scaled(int64_t base, int64_t index);

int main(void) {
    for (int64_t i = 0; i < 5; i++) {
        printf("add_scaled(100, %lld) = %lld\\n", (long long)i, (long long)add_scaled(100, i));
    }
    return 0;
}
`,
      },
      {
        name: "fast.S",
        content: `/* Preprocessed assembly (.S): builds for Linux, macOS, and Windows (x86-64 & AArch64)! */
#if defined(__APPLE__)
#  define SYM(x) _##x
#else
#  define SYM(x) x
#endif

.text
.globl SYM(add_scaled)
SYM(add_scaled):
#if defined(__x86_64__)
#  if defined(_WIN32)
    /* Windows x64 ABI: rcx = base, rdx = index */
    leaq (%rcx, %rdx, 4), %rax
#  else
    /* System V x86-64 ABI: rdi = base, rsi = index */
    leaq (%rdi, %rsi, 4), %rax
#  endif
    ret
#elif defined(__aarch64__)
    /* AAPCS64 / ARM64: x0 = base, x1 = index */
    add x0, x0, x1, lsl #2
    ret
#endif
`,
      },
    ],
  },
  {
    id: "multifile-shared",
    name: "Multi-file Shared Library (api.h + api.c + hash.c)",
    target: "linux-x64",
    mode: "build",
    binaryKind: "shared",
    flags: "-O -Wall",
    files: [
      {
        name: "api.h",
        content: `#pragma once
#include <stddef.h>
#include <stdint.h>

uint32_t fnv1a_32(const uint8_t *data, size_t len);
uint32_t checksum_tagged(uint32_t tag, const uint8_t *data, size_t len);
`,
      },
      {
        name: "api.c",
        content: `#include "api.h"

uint32_t checksum_tagged(uint32_t tag, const uint8_t *data, size_t len) {
    return (tag * 2654435761u) ^ fnv1a_32(data, len);
}
`,
      },
      {
        name: "hash.c",
        content: `#include "api.h"

uint32_t fnv1a_32(const uint8_t *data, size_t len) {
    uint32_t h = 2166136261u;
    for (size_t i = 0; i < len; i++) {
        h ^= data[i];
        h *= 16777619u;
    }
    return h;
}
`,
      },
    ],
  },
  {
    id: "track-pointers",
    name: "Use-After-Free (--track-pointers)",
    target: "linux-x64",
    // The run stops at the access after free, which is what it shows.
    expectError: "use-after-free",
    mode: "run",
    binaryKind: "exe",
    flags: "--track-pointers -Wall",
    source: `#include <stdio.h>
#include <stdlib.h>

int main(void) {
    int *buf = (int *)malloc(4 * sizeof(int));
    if (!buf) return 1;
    buf[0] = 42;
    printf("before free: buf[0] = %d\\n", buf[0]);
    free(buf);

    /* With --track-pointers, the SSA interpreter stops here: */
    printf("after free:  buf[0] = %d\\n", buf[0]);
    return 0;
}
`,
  },
  {
    id: "math-clock",
    name: "Math & Clock (<math.h>)",
    target: "linux-x64",
    mode: "run",
    binaryKind: "exe",
    flags: "-O -Wall",
    source: `#include <math.h>
#include <stdio.h>
#include <time.h>

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1000.0 + (double)ts.tv_nsec / 1e6;
}

int main(void) {
    double t0 = now_ms();
    double sum = 0.0;
    for (int i = 1; i <= 200; i++) {
        double x = (double)i * 0.01;
        sum += sin(x) * cos(x) + exp(-x) + sqrt(x);
    }
    double t1 = now_ms();
    printf("sum = %.9f (erf(1.0) = %.9f)\\n", sum, erf(1.0));
    printf("elapsed: %.2f ms\\n", t1 - t0);
    return 0;
}
`,
  },
  {
    id: "qsort",
    name: "qsort & Heap Allocation",
    target: "linux-x64",
    mode: "run",
    binaryKind: "exe",
    flags: "-O -Wall",
    source: `#include <stdio.h>
#include <stdlib.h>

static int cmp_int(const void *a, const void *b) {
    int x = *(const int *)a;
    int y = *(const int *)b;
    return (x > y) - (x < y);
}

int main(void) {
    enum { N = 16 };
    int *a = (int *)malloc(N * sizeof(int));
    unsigned seed = 2026;
    for (int i = 0; i < N; i++) {
        seed = seed * 1103515245u + 12345u;
        a[i] = (int)((seed >> 16) % 100);
    }
    qsort(a, N, sizeof(int), cmp_int);
    for (int i = 0; i < N; i++) {
        printf("%s%d", i ? " " : "", a[i]);
    }
    printf("\\n");
    free(a);
    return 0;
}
`,
  },
  {
    id: "inline-asm",
    name: "Inline Assembly (x86-64 / AArch64)",
    target: "linux-x64",
    mode: "run",
    binaryKind: "exe",
    flags: "-O -Wall",
    source: `#include <stdint.h>
#include <stdio.h>

static uint64_t add_via_asm(uint64_t a, uint64_t b) {
    uint64_t out;
#if defined(__x86_64__)
    __asm__("addq %2, %0" : "=r"(out) : "0"(a), "r"(b));
#elif defined(__aarch64__)
    __asm__("add %0, %1, %2" : "=r"(out) : "r"(a), "r"(b));
#else
    out = a + b;
#endif
    return out;
}

int main(void) {
    printf("20 + 22 = %llu\\n", (unsigned long long)add_via_asm(20, 22));
    return 0;
}
`,
  },
  {
    id: "shared-lib",
    name: "Shared Library (.so / .dylib / .dll)",
    target: "linux-x64",
    mode: "build",
    binaryKind: "shared",
    flags: "-O -Wall",
    source: getStarter("shared", "linux-x64"),
  },
  {
    id: "win-gui",
    name: "Windows GUI App (WinMain)",
    target: "windows-x64",
    mode: "build",
    binaryKind: "win-gui",
    flags: "-O -Wall",
    source: getStarter("win-gui", "windows-x64"),
  },
  {
    id: "win-driver",
    name: "Windows Kernel Driver (.sys)",
    target: "windows-x64",
    mode: "build",
    binaryKind: "win-driver",
    flags: "-O -Wall",
    source: getStarter("win-driver", "windows-x64"),
  },
  {
    id: "uefi-app",
    name: "UEFI Application (.efi)",
    target: "windows-x64",
    mode: "build",
    binaryKind: "efi-app",
    flags: "-O -Wall",
    source: getStarter("efi-app", "windows-x64"),
  },
  {
    id: "freestanding-elf",
    name: "Freestanding ELF (_start)",
    target: "linux-x64",
    mode: "build",
    binaryKind: "freestanding",
    flags: "-O -Wall",
    source: getStarter("freestanding", "linux-x64"),
  },
  {
    id: "macos-bundle",
    name: "macOS Loadable Bundle (.bundle)",
    target: "macos-aarch64",
    mode: "build",
    binaryKind: "macos-bundle",
    flags: "-O -Wall",
    source: getStarter("macos-bundle", "macos-aarch64"),
  },
  {
    id: "modula2-modules",
    name: "Modula-2 Modules (Main.mod + Stack.def + Stack.mod)",
    target: "linux-x64",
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
    target: "linux-x64",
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
    target: "linux-x64",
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

/// The example's version in `lang` for `target`: its language, files, mode
/// and binary kind, or null when the example has none. An example without
/// variants is C only.
export function exampleVariant(ex, lang, target) {
  const v = ex.variants
    ? ex.variants[lang]
    : lang === "c"
      ? { files: ex.files || [{ name: "main.c", content: ex.source }] }
      : null;
  const variant = typeof v === "function" ? v(target) : v;
  if (!variant) return null;
  return {
    lang,
    files: variant.files,
    mode: variant.mode || ex.mode,
    binaryKind: variant.binaryKind || ex.binaryKind || "exe",
  };
}

/// The languages an example comes in, in the page's order.
export function exampleLanguages(ex) {
  return ["c", "modula2", "hare", "c3", "asm"].filter((l) => exampleVariant(ex, l, "linux-x64"));
}

export function isStarterSource(src) {
  return src === "" || KNOWN_STARTER_SOURCES.has(src);
}
