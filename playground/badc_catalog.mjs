// Authoritative catalog of badc's bundled headers (mirrors src/c5/headers.rs),
// source-to-assembly/SSA line-map annotation helpers, and deterministic
// systems-programming benchmark tasks for AI agents & YouTube evaluations.

export const EMBEDDED_HEADERS = {
  standard_c: [
    "assert.h", "ctype.h", "errno.h", "fenv.h", "float.h", "inttypes.h",
    "iso646.h", "limits.h", "locale.h", "math.h", "setjmp.h", "signal.h",
    "stdalign.h", "stdarg.h", "stdatomic.h", "stdbool.h", "stddef.h",
    "stdint.h", "stdio.h", "stdlib.h", "stdnoreturn.h", "string.h",
    "tgmath.h", "time.h", "uchar.h", "wchar.h", "wctype.h",
  ],
  portable_compat: [
    "dirent.h", "dlfcn.h", "fcntl.h", "fnmatch.h", "ftw.h", "getopt.h",
    "libgen.h", "memory.h", "msvc_compat.h", "pthread.h", "regex.h",
    "sched.h", "search.h", "semaphore.h", "strings.h", "sys/cdefs.h",
    "sys/file.h", "sys/param.h", "sys/stat.h", "sys/time.h", "sys/types.h",
    "unistd.h", "utime.h",
  ],
  posix: [
    "aio.h", "alloca.h", "arpa/inet.h", "cpio.h", "err.h", "execinfo.h",
    "fmtmsg.h", "fts.h", "glob.h", "grp.h", "iconv.h", "langinfo.h",
    "monetary.h", "net/ethernet.h", "net/if.h", "netdb.h", "netinet/in.h",
    "netinet/tcp.h", "nl_types.h", "poll.h", "pwd.h", "spawn.h",
    "sys/errno.h", "sys/ioctl.h", "sys/ipc.h", "sys/mman.h", "sys/mount.h",
    "sys/msg.h", "sys/queue.h", "sys/random.h", "sys/reboot.h",
    "sys/resource.h", "sys/select.h", "sys/sem.h", "sys/shm.h",
    "sys/socket.h", "sys/statvfs.h", "sys/syscall.h", "sys/times.h",
    "sys/ucontext.h", "sys/uio.h", "sys/un.h", "sys/utsname.h",
    "sys/wait.h", "sys/xattr.h", "sysexits.h", "syslog.h", "tar.h",
    "termios.h", "ucontext.h", "ulimit.h", "utmp.h", "utmpx.h", "wordexp.h",
  ],
  linux: [
    "asm/types.h", "asm/unistd.h", "byteswap.h", "elf.h", "endian.h",
    "features.h", "libintl.h", "link.h", "linux/auxvec.h", "linux/blkzoned.h",
    "linux/can.h", "linux/can/bcm.h", "linux/can/isotp.h", "linux/can/j1939.h",
    "linux/can/raw.h", "linux/cdrom.h", "linux/dm-ioctl.h", "linux/errqueue.h",
    "linux/falloc.h", "linux/fd.h", "linux/fs.h", "linux/futex.h",
    "linux/hdreg.h", "linux/if_alg.h", "linux/ioctl.h", "linux/limits.h",
    "linux/magic.h", "linux/memfd.h", "linux/mman.h", "linux/netfilter.h",
    "linux/netfilter_ipv4.h", "linux/netlink.h", "linux/parport.h",
    "linux/ppdev.h", "linux/prctl.h", "linux/qrtr.h", "linux/random.h",
    "linux/sched.h", "linux/time_types.h", "linux/tipc.h", "linux/types.h",
    "linux/unistd.h", "linux/vm_sockets.h", "linux/wait.h", "malloc.h",
    "mqueue.h", "netpacket/packet.h", "pty.h", "scsi/sg.h", "shadow.h",
    "sys/auxv.h", "sys/epoll.h", "sys/eventfd.h", "sys/inotify.h",
    "sys/pidfd.h", "sys/prctl.h", "sys/sendfile.h", "sys/signalfd.h",
    "sys/sysinfo.h", "sys/sysmacros.h", "sys/timerfd.h", "sys/vfs.h",
  ],
  macos: [
    "AvailabilityMacros.h", "CommonCrypto/CommonCryptoError.h",
    "CommonCrypto/CommonRandom.h", "CoreFoundation/CoreFoundation.h",
    "CoreVideo/CVBase.h", "CoreVideo/CVHostTime.h", "CoreVideo/CVReturn.h",
    "CoreVideo/CoreVideo.h", "SystemConfiguration/SCDynamicStoreCopySpecific.h",
    "TargetConditionals.h", "copyfile.h", "crt_externs.h",
    "libkern/OSByteOrder.h", "libproc.h", "mach-o/dyld.h", "mach-o/fat.h",
    "mach-o/loader.h", "mach-o/nlist.h", "mach/mach.h", "mach/mach_time.h",
    "mach/mach_vm.h", "mach/machine.h", "mach/task.h", "mach/vm_prot.h",
    "mach/vm_region.h", "mach/vm_statistics.h", "machine/endian.h",
    "malloc/malloc.h", "ndbm.h", "os/lock.h", "os/log.h", "sys/attr.h",
    "sys/endian.h", "sys/paths.h", "sys/proc.h", "sys/sys_domain.h",
    "sys/sysctl.h", "sys/syslimits.h", "util.h", "xlocale.h",
  ],
  windows: [
    "aclapi.h", "bcrypt.h", "conio.h", "corecrt.h", "crtdbg.h", "delayimp.h",
    "direct.h", "excpt.h", "fibersapi.h", "fileapi.h", "hvsocket.h",
    "intrin.h", "intsafe.h", "io.h", "iphlpapi.h", "lmcons.h", "malloc.h",
    "mbctype.h", "mbstring.h", "mstcpip.h", "mswsock.h", "pathcch.h",
    "poppack.h", "process.h", "psapi.h", "pshpack1.h", "pshpack2.h",
    "pshpack4.h", "rpc.h", "sal.h", "sddl.h", "sdkddkver.h", "share.h",
    "shlwapi.h", "stringapiset.h", "sys/locking.h", "sys/utime.h", "tchar.h",
    "versionhelpers.h", "winapifamily.h", "winbase.h", "wincrypt.h",
    "windows.h", "winerror.h", "wingdi.h", "winhttp.h", "winioctl.h",
    "winsock2.h", "winternl.h", "ws2bth.h", "ws2tcpip.h",
  ],
  x86_64_intrinsics: [
    "adxintrin.h", "avx2intrin.h", "avx512bwintrin.h", "avx512cdintrin.h",
    "avx512dqintrin.h", "avx512fintrin.h", "avx512vlbwintrin.h",
    "avx512vldqintrin.h", "avx512vlintrin.h", "avx512vnniintrin.h",
    "avxintrin.h", "bmi2intrin.h", "bmiintrin.h", "clflushoptintrin.h",
    "clwbintrin.h", "cpuid.h", "emmintrin.h", "f16cintrin.h", "fmaintrin.h",
    "ia32intrin.h", "immintrin.h", "lzcntintrin.h", "mm_malloc.h",
    "mmintrin.h", "nmmintrin.h", "pmmintrin.h", "prfchwintrin.h",
    "rdseedintrin.h", "shaintrin.h", "smmintrin.h", "tmmintrin.h",
    "vaesintrin.h", "vpclmulqdqintrin.h", "wmmintrin.h", "x86gprintrin.h",
    "x86intrin.h", "xmmintrin.h", "xsaveintrin.h",
  ],
  aarch64_intrinsics: [
    "arm64_neon.h", "arm_acle.h", "arm_neon.h", "arm_sve.h",
  ],
};

export function headersForTarget(target) {
  const isWin = target === "windows-x64" || target === "windows-arm64";
  const isLinux = target === "linux-x64" || target === "linux-aarch64";
  const isMac = target === "macos-aarch64";
  const isX64 = target === "linux-x64" || target === "windows-x64";

  return {
    target,
    standard_c: EMBEDDED_HEADERS.standard_c,
    portable_compat: EMBEDDED_HEADERS.portable_compat,
    ...(isLinux ? { posix: EMBEDDED_HEADERS.posix, linux: EMBEDDED_HEADERS.linux } : {}),
    ...(isMac ? { posix: EMBEDDED_HEADERS.posix, macos: EMBEDDED_HEADERS.macos } : {}),
    ...(isWin ? { windows: EMBEDDED_HEADERS.windows } : {}),
    intrinsics: isX64 ? EMBEDDED_HEADERS.x86_64_intrinsics : EMBEDDED_HEADERS.aarch64_intrinsics,
  };
}

/**
 * Annotate an assembly or SSA listing with `; file:line` tags derived from
 * badc's `asm_line_map` or `ssa_line_map` ({ files: string[], rows: [line, fileIdx, srcLine][] }).
 */
export function annotateListingWithLineMap(listing, lineMap) {
  if (!listing || !lineMap || !Array.isArray(lineMap.files) || !Array.isArray(lineMap.rows)) {
    return listing || "";
  }
  const byLine = new Map();
  for (const row of lineMap.rows) {
    if (!Array.isArray(row) || row.length < 3) continue;
    const [asmLine, fileIdx, srcLine] = row;
    if (!byLine.has(asmLine)) {
      byLine.set(asmLine, `${lineMap.files[fileIdx] || "source"}:${srcLine}`);
    }
  }
  const lines = listing.split("\n");
  let prevTag = "";
  return lines
    .map((line, idx) => {
      const tag = byLine.get(idx);
      if (!tag || tag === prevTag) return line;
      prevTag = tag;
      return `${line.padEnd(44)} ; @ ${tag}`;
    })
    .join("\n");
}

/**
 * Curated deterministic systems-programming benchmark tasks verified by badc.
 * Each task has objective pass/fail criteria (compiler exit, SSA VM stdout,
 * binary structure, SEH .pdata, or signing verification).
 */
export const BENCHMARK_TASKS = [
  {
    id: "c-ringbuf-debug",
    title: "Fix & Verify Lock-Free-Style Ring Buffer (C + SSA VM)",
    difficulty: "easy",
    target: "linux-x64",
    binary_kind: "exe",
    flags: "-O -Wall -Wextra -Werror --track-pointers",
    verify_mode: "run",
    prompt:
      "Fix the wrap-around and full/empty ambiguity bugs in `ringbuf.c` without changing the public API, keep `-Wall -Wextra -Werror --track-pointers` completely clean, and run the program so all self-tests print `ALL_PASS` and exit with code 0.",
    verification: [
      "compile_or_run(mode='run') returns ok=true, exit_code=0, zero diagnostics",
      "stdout contains 'ALL_PASS'",
    ],
    files: [
      {
        name: "ringbuf.c",
        content: `#include <assert.h>
#include <stdint.h>
#include <stdio.h>

#define CAP 4

typedef struct {
    uint32_t buf[CAP];
    size_t head;
    size_t tail;
} Ring;

static int ring_push(Ring *r, uint32_t v) {
    size_t next = (r->head + 1) % CAP;
    if (next == r->tail) return 0; /* BUG: only holds CAP-1 items, fails test_full */
    r->buf[r->head] = v;
    r->head = next;
    return 1;
}

static int ring_pop(Ring *r, uint32_t *out) {
    if (r->head == r->tail) return 0;
    *out = r->buf[r->tail];
    r->tail = (r->tail + 1) % CAP;
    return 1;
}

int main(void) {
    Ring r = {0};
    for (uint32_t i = 1; i <= CAP; i++) {
        assert(ring_push(&r, i * 10) == 1);
    }
    assert(ring_push(&r, 999) == 0);
    for (uint32_t i = 1; i <= CAP; i++) {
        uint32_t v = 0;
        assert(ring_pop(&r, &v) == 1 && v == i * 10);
    }
    uint32_t empty_v = 0;
    assert(ring_pop(&r, &empty_v) == 0);
    for (uint32_t round = 0; round < 32; round++) {
        assert(ring_push(&r, round) == 1);
        uint32_t got = 0;
        assert(ring_pop(&r, &got) == 1 && got == round);
    }
    printf("ALL_PASS\\n");
    return 0;
}
`,
      },
    ],
  },
  {
    id: "win-driver-seh-signed",
    title: "Windows x64 Kernel Driver (.sys) with SEH + Authenticode",
    difficulty: "hard",
    target: "windows-x64",
    binary_kind: "win-driver",
    flags: "-O -Wall",
    verify_mode: "build",
    prompt:
      "Load the `win-driver-ioctl` example (or write a Windows x64 `.sys` driver with `__try`/`__except` SEH around IOCTL buffer handling), enable self-signed Authenticode signing, build the PE32+ `.sys` binary, and inspect it with `playground_inspect_binary` to prove: (1) subsystem is `NATIVE`, (2) `.pdata` `RUNTIME_FUNCTION` table has SEH `EHANDLER`/`UHANDLER` entries, and (3) `authenticode.signed` is true.",
    verification: [
      "playground_compile_or_run(mode='build') succeeds with PE32+ .sys binary",
      "playground_inspect_binary reports subsystem=='NATIVE', seh.with_ehandler > 0, authenticode.signed == true",
    ],
  },
  {
    id: "asm-opt-linemap",
    title: "Optimize CRC32 / Popcount Hot Loop & Audit x86-64 Asm",
    difficulty: "medium",
    target: "linux-x64",
    binary_kind: "exe",
    flags: "-O -march=x86-64-v3 -Wall",
    verify_mode: "asm",
    prompt:
      "Implement a branchless 64-bit popcount & bit-reverse benchmark in C, verify exact results in `mode='run'`, then compile with `-O -march=x86-64-v3` in `mode='asm'` with `annotate_lines=true` and cite the exact x86-64 instructions emitted for each source line.",
    verification: [
      "mode='run' exits 0 with verified bit-count & reverse assertions",
      "mode='asm' with annotate_lines=true succeeds and maps C lines to x86-64 instructions",
    ],
  },
  {
    id: "multilang-c-zig-link",
    title: "Multi-File C + Zig Native ELF64 Link",
    difficulty: "medium",
    target: "linux-x64",
    binary_kind: "exe",
    flags: "-O -Wall",
    verify_mode: "build",
    prompt:
      "Create a multi-file project combining a Zig module (`math.zig` exporting `export fn dot4(a: [*]const i64, b: [*]const i64) i64`) and a C entry point (`main.c` declaring `extern int64_t dot4(const int64_t *, const int64_t *);`), verify it in `mode='run'`, then build an ELF64 PIE executable and verify sections & `PT_INTERP` via `playground_inspect_binary`.",
    verification: [
      "mode='run' exits 0 and prints the expected dot product",
      "mode='build' + playground_inspect_binary confirms ELF64 ET_DYN x86_64 with nx_stack=true",
    ],
  },
  {
    id: "macos-signed-dylib",
    title: "macOS AArch64 Signed Shared Library (.dylib)",
    difficulty: "medium",
    target: "macos-aarch64",
    binary_kind: "shared",
    flags: "-O -Wall",
    verify_mode: "build",
    prompt:
      "Load the `shared` starter for `macos-aarch64`, add an exported `uint64_t mix64(uint64_t x)` splitmix64 helper, configure self-signed Mach-O CMS code signing, build the `.dylib`, and verify via `playground_inspect_binary` that `filetype=='MH_DYLIB'`, `cpu=='ARM64'`, and `code_signature.mode=='cms-signed'`.",
    verification: [
      "mode='build' produces libplayground-macos-aarch64.dylib",
      "playground_inspect_binary reports format=='Mach-O 64', filetype=='MH_DYLIB', code_signature.mode=='cms-signed'",
    ],
  },
];
