# badc demos

These programs exercise badc's [C compiler](../doc/std-conformance.md) and
its opt-in frontends for [Modula-2](modula2/), [Hare](hare/), [C3](c3/),
[Zig](zig/), [Fortran](fortran/), and [Rust](rust/). The demos cover five native targets
across macOS (aarch64), Linux (x86_64 and aarch64), and Windows (x86_64
and aarch64). The C demos use the bundled `<sys/socket.h>`, `<sys/select.h>`,
`<pthread.h>`, and `<windows.h>` headers for platform bindings.

All seven languages also compile to [WebAssembly](../doc/native-compilation.md#webassembly-and-wasi).
The [Zig example](zig/README.md#compiling-zig-to-webassembly) builds a
WASI command from a single source file in the repository.

## Build flavors

The multi-source library demos (miniz, kissfft, bzip2, tweetnacl,
monocypher, bearssl) each build their smoke harness three different
ways at both `-O0` and `-O`:

1. **Amalgamation** -- one combined source file straight through `badc`. The
   single-TU path, the same shape `sqlite3.c + shell.c` already exercises.
2. **Translation units** -- `badc -c` on each `.c` file (emitting
   native ELF64 ET_REL `.o` files with machine code, `.symtab`,
   and `.rela.text` relocs), then `badc -o app *.o` to link them.
   Exercises the linker's cross-TU symbol resolution and the
   C99 6.2.2 internal / external linkage rules.
3. **Archive** -- `badc --ar -o libfoo.a *.c` to bundle the
   library into a SysV ar(5) archive with `/` symbol index, then
   `badc -o app main.c -L. -l foo` to pull members in by
   reference (gcc-style). Exercises the on-demand archive
   resolution path.

The flat single-source demos (`hello_server`, `coro_pool`,
`threads`) and stb's header-only smoke stay single-TU -- the
multi-TU paths are exercised by the library demos.

## hello_server.c

A `select(2)`-driven HTTP server that serves `Hello, World!` on
port 8080. Multiplexes up to 8 concurrent connections in a single
event loop -- no threads, no fork.

```sh
cargo run -- -O -o hello demos/hello_server.c
./hello                           # listens on 0.0.0.0:8080
curl http://localhost:8080/       # -> Hello, World!
```

The byte-level constants (AF_INET, SOL_SOCKET, ...) and the
libc/Winsock symbol bindings come from `<sys/socket.h>`. The
dialect-driven choices that don't fit in a header (the macOS
sin_len byte, the close vs closesocket spelling, the fcntl vs
ioctlsocket non-blocking dance) sit behind a few `#ifdef`s in
the source.

## coro_pool.c

User-mode cooperative coroutines on top of a Cilk-shape work-
stealing scheduler. Every task is a tiny state machine (an
iterative `fib(n)` here) that advances one step per tick; the
scheduler round-robins through two workers, and an idle worker
steals from the other's deque (FIFO own-pop, LIFO steal-pop).

The demo seeds *every* task on worker 0, so worker 1 has to steal
to make any progress. The output reports who finished what and
how many steals each worker performed.

```sh
cargo run -- -O -o coro demos/coro_pool.c
./coro
```

Pure user-mode -- no syscalls beyond `printf` / `malloc`, so it
works wherever the c5 dialect compiles.

## threads.c

OS-level threads (POSIX `pthread_create` / Win32 `CreateThread`)
sharing a task queue under a mutex. NUM_THREADS workers race to
claim NUM_TASKS items off a counter; each task computes a
recursive `fib(n)` so the work is heavy enough that all four
workers see action. Output reports which worker picked each task.

```sh
cargo run -- -O -o threads demos/threads.c
./threads
```

`arg` flows in through the codegen's host-ABI shuffling thunk:
when a c5 function's address is taken (here, `worker_main` passed
to `pthread_create` / `CreateThread`), the codegen emits a small
wrapper that copies the host's first int-arg register (rdi / x0 /
rcx) into the c5 stack slot the callee reads from. Each worker's
logical id rides through that channel; everything bigger (the
task queue, the result table) still goes through globals.

## sqlite3/

End-to-end of the upstream SQLite amalgamation. Pinned release,
fetched on demand by `demos/sqlite3/setup.py`; in-memory and
file-backed scenarios at both -O and noO. See
[`sqlite3/README.md`](./sqlite3/README.md).

## lua/

End-to-end of the upstream Lua 5.5.1 interpreter. Pinned release, fetched on
demand by `demos/lua/setup.py`; builds the interpreter with badc at both -O and
noO and runs a curated subset of the upstream test suite (`bitwise`, `calls`,
`closure`, `constructs`, `coroutine`, `cstack`, `errors`, `events`, `goto`,
`literals`, `locals`, `math`, `nextvar`, `pm`, `sort`, `strings`, `tpack`,
`utf8`, `vararg`) against each lane. See [`lua/README.md`](./lua/README.md).

## miniz/

End-to-end of the upstream [miniz](https://github.com/richgel999/miniz)
deflate / inflate / CRC32 / Adler32 amalgamation. Smaller and
integer-heavier than sqlite -- the second non-trivial demo. See
[`miniz/README.md`](./miniz/README.md).

## kissfft/

End-to-end of the upstream [KISS FFT](https://github.com/mborgerding/kissfft)
amalgamation. First real FP exerciser: impulse FFT, forward+inverse
round-trip, real-only `kiss_fftr` against a sine wave, all at -O
and noO. See [`kissfft/README.md`](./kissfft/README.md).

## bzip2/

End-to-end of the upstream [bzip2](https://sourceware.org/bzip2/)
1.0.8 library. Integer + bit-twiddle heavy (BWT, MTF, RLE, Huffman);
exercises a different code shape from miniz's deflate.
See [`bzip2/README.md`](./bzip2/README.md).

## libmill/, libdill/, coroutines/

Cooperative-concurrency libraries whose context switches stress the
inline-asm surface: [libmill](https://github.com/sustrik/libmill)
(Go-style CSP coroutines + channels),
[libdill](https://github.com/sustrik/libdill) (structured
concurrency), and [tsoding/coroutines](https://github.com/tsoding/coroutines)
(hand-written SysV asm in naked functions). Pinned upstream commits,
fetched by each demo's `setup.py`; each smoke builds the library with
badc at -O0 and -O and runs the upstream tests (spawn / yield /
channel rendezvous; exact-output examples for coroutines). On x86-64,
libmill / libdill run their upstream asm setjmp/longjmp context
switches; other architectures use sigsetjmp. Both pair with a
one-instruction asm sp move (see each setup.py for the badc-motivated
patches); coroutines compiles unpatched but runs only on linux-x86_64
by upstream design.

## uemacs/

MicroEMACS ([torvalds/uemacs](https://github.com/torvalds/uemacs)), a
termios + termcap editor: the 35 translation units of the upstream
Makefile compiled with badc under its own defines and linked by badc's
linker against the system terminfo library, at -O0 and -O. The smoke
drives each binary under a pseudo-terminal (`TERM=vt100`, 24x80) through
the editor's startup-file language and through raw keystrokes, and checks
the files it writes against the expected text and against a host-`cc`
build of the same tree. POSIX only. See
[`uemacs/README.md`](./uemacs/README.md).

## picocom/

[picocom](https://github.com/npat-efault/picocom) 3.1, a serial terminal
emulator: the 7 translation units of the upstream Makefile compiled with
badc under its own defines and linked by badc's linker, at -O0 and -O.
Nothing beyond libc is linked -- the terminal layer is termios plus the
modem-line ioctls. The smoke gives each binary a pty pair standing in for
the serial port and a second pty for its own terminal, sends a line each
way through it, and ends the session with `C-a C-x`. POSIX only. See
[`picocom/README.md`](./picocom/README.md).

## screen/

[GNU Screen](https://www.gnu.org/software/screen/) 5.0.2, the terminal
multiplexer: `./configure` + `make` generate the derived sources and the
host-`cc` reference, then the compile line for each of the 38 units is
taken out of `make -n` and replayed through `badc -c`, and badc's linker
produces `screen` against the system terminfo and crypt libraries, at
-O0 and -O. The smoke runs each binary as both halves of its own
client/server pair -- a detached session driven over the session socket
with `stuff`, `hardcopy` and `quit`, and an attached session under a
pseudo-terminal -- and compares the window text and the terminal output
with the reference build's. Linux only: upstream 5.0.2 does not compile
on macOS with any compiler. See [`screen/README.md`](./screen/README.md).

## vim/

[Vim](https://www.vim.org/) 9.2.1226, the largest hosted program in the
demo set: `./configure` with every embedded interpreter and the GUI off,
then `make`, generate the derived sources and the host-`cc` reference,
and the compile line of each of the 137 objects the link consumed is
replayed through `badc -c`. badc's linker produces the editor against
the same libraries, at -O0 and -O. The smoke runs each binary in ex mode
from a script and again under a pseudo-terminal from keystrokes, and
checks the file each run writes and the terminal output against the
reference build's. Linux only: the macOS build reaches SDK headers
badc's own set does not carry. See [`vim/README.md`](./vim/README.md).

## nuklear/

[Nuklear](https://github.com/Immediate-Mode-UI/Nuklear) 4.13.3, the
single-header immediate-mode GUI library, which has no unit tests: the
smoke checks what upstream's CI checks with badc as the compiler (the header
regenerated from `src/`, each `src/*.c` compiled on its own, the X11 demo
built), then drives the upstream demo windows for 90 frames of scripted
input through the rawfb software renderer and `nk_convert`, and requires
every frame's digests to agree between badc -O0, badc -O and the host
compiler on each native target. See [`nuklear/README.md`](./nuklear/README.md).

## openssl/

[OpenSSL](https://openssl-library.org/) 4.1.0: Configure with a badc target,
`make`, and OpenSSL's own `make test` over every recipe at -O0 and -O.
Waits on header gaps the build reaches; see
[`openssl/README.md`](./openssl/README.md).

## symcrypt/

Microsoft's [SymCrypt](https://github.com/microsoft/SymCrypt) 103.13.0
through its own CMake with badc as the C compiler, checked by its C++ unit
test against the badc-built library, with SymCrypt's own assembly
(GNU syntax on aarch64, Intel syntax on x86_64). See [`symcrypt/README.md`](./symcrypt/README.md).

## gui_hello/

Three "show a window with a label" demos -- Win32 (using the
new `#pragma subsystem(windows)` + `#pragma entrypoint(WinMain)`),
Linux X11, macOS Cocoa via raw `objc_msgSend`. The demos cross-compile
for all five native targets. CI only builds the demos because its runners
have no display server. See
[`gui_hello/README.md`](./gui_hello/README.md).

## raylib/

badc compiles raylib 6.2 (RGFW desktop backend) from source and
links a small game (Lode Runner) into a standalone binary. The
pure game-logic self-test runs through badc on any host; the full
standalone build links on macOS, Linux and Windows and renders a
frame on macOS and, under Xvfb, on Linux.
See [`raylib/README.md`](./raylib/README.md).

## stb/

badc builds `smoke_main.c` -- the curated `stb_*.h` set with their
`STB_*_IMPLEMENTATION` macros, plus `stb_vorbis.c`, as one translation unit --
at both -O and noO, runs it, and pins each scenario's stdout: `sprintf`,
`perlin`, `image`, `jpg`, `bmp`, `ds`, `rect_pack`, `c_lexer`,
`connected_components`, `divide`, `dxt`, `easy_font`, `hexwave`, `leakcheck`,
`truetype`, `herringbone_wang`, `vorbis`, `voxel_render`, `textedit` and
`include`.

## curl/

badc compiles the curl 8.23.0 library (HTTP + `file://` + WebSocket,
threaded resolver, IPv6, no external dependencies) and builds it as a
static archive, a shared library, and an executable linked against
each, plus a flavor that binds a badc-compiled client to the
platform's installed libcurl to check the frontend matches the OS ABI.
HTTPS is provided by badc-compiled Mbed TLS (`USE_MBEDTLS`); the smoke
drives HTTP / HTTPS / `file://` transfers against a hermetic loopback
server, so it needs no external network. See
[`curl/README.md`](./curl/README.md).

## nasm/

Builds the NASM 3.02 assembler (92 translation units) with badc and
runs NASM's own `travis/nasm-t.py` golden suite against it: each fixture
is assembled with the produced `nasm` and its object bytes, listings, and
diagnostics are compared to committed goldens, so a codegen defect surfaces
as a byte mismatch and no reference build is needed.
Runs on all five native targets, Windows included, with no `make` or
`./configure`. See [`nasm/README.md`](./nasm/README.md).

## doom/

Builds DOOM (doomgeneric, 79 translation units) with a headless platform
layer, with badc at -O0 and -O and with the reference compiler (`cc`, or
`cl` on Windows) at -O0 and -O2, and plays Freedoom's four attract-mode
demos in each, 24200 frames at 320x200. A simulated clock and an arena at a
fixed address for the game's allocations make every frame reproducible, and
the smoke fails at the first frame whose hash differs from the reference's,
naming its demo, map and gametic. See [`doom/README.md`](./doom/README.md).

## yasm/

Builds the yasm 1.3.0 modular assembler -- a core library plus pluggable
arch / parser / preprocessor / object-format modules -- with badc from a
frozen per-target config. The build first derives several C sources,
including the x86 instruction tables whose Python generator runs under the
badc-built CPython: a badc-built interpreter emits the tables a badc-built
assembler is then compiled from. See [`yasm/README.md`](./yasm/README.md).

## hare/

Builds the [Hare](https://harelang.org/) toolchain -- `harec` 0.26.3 (20 C11
units) and QBE 1.3 (32 C99 units) -- with badc at -O0 and -O, checks
byte-identical compiler and backend output against a host-`cc` reference over
QBE's 76-test suite and harec's 39-test suite, self-assembles and self-links
all 39 harec test binaries and the 48-module `hare` 0.26.3 driver through
`badc -c` and `badc --ld --gc-sections -z noexecstack -T rt/hare.sc` for both
x86-64 and AArch64, and on Linux executes harec's full 39-test suite plus
`hare run` and the standard library's `hare test`. `badc --hare` builds
harec's tests and the standard library's test modules and runs them natively
on Linux, macOS and Windows, the latter two through the ports in `patches/`;
Windows, where QBE has no target, runs only these. See
[`hare/README.md`](./hare/README.md).

## qemu/

Builds the [QEMU](https://www.qemu.org/) 11.1.2 system emulator with badc --
well over a thousand translation units per target (device models, the TCG code
generator, the block layer, the QAPI-generated marshallers, the character /
network back ends), the widest single exercise of the C front end and object
emitter in the demo set. badc compiles every unit, archives the in-tree
libraries with `--ar`, and self-links the emulator with its own linker -- no
system linker in the chain. Both self-compiled, self-linked `qemu-system-aarch64`
and `qemu-system-x86_64` boot a Linux kernel plus a busybox initramfs to an
interactive userspace shell and power off cleanly under TCG (aarch64 loads a raw
`Image` on -M virt; x86_64 boots an EFI-stub `bzImage` through OVMF). The
vendored build config (no meson / make / configure) is per target; both the
aarch64 and x86_64 Linux configs are captured in-repo.
See [`qemu/README.md`](./qemu/README.md).

## efi_hello/

UEFI application that prints "Hello, EFI!" through
`SystemTable->ConOut->OutputString`. Subsystem =
`IMAGE_SUBSYSTEM_EFI_APPLICATION (10)`; the firmware loader
invokes `efi_main(EFI_HANDLE, EFI_SYSTEM_TABLE *)` directly,
with no CRT shim and no msvcrt import. Build-only in CI;
running needs a UEFI shell (TianoCore's UEFI Shell, OVMF under
qemu, or a real machine's firmware shell).

## edk2/

Builds a UEFI application from real TianoCore EDK II MdePkg sources with
badc, for X64 and AArch64, and boots each under OVMF/QEMU in CI. badc
compiles the MdePkg library closure and links a PE32+ EFI application with
its own linker -- no external `ld`/`lld`, no `GenFw` -- that the firmware
loads and runs; the app formats through EDK II's `UnicodeSPrint` and writes
to `ConOut`, so a correct boot exercises the whole closure end to end. See
[`edk2/README.md`](./edk2/README.md).

## kernel/

Freestanding UEFI "kernels" badc compiles for x86_64 and AArch64, booted under
QEMU through the UEFI firmware badc built (OVMF on x86_64, ArmVirtQemu/AAVMF on
aarch64). `kernel.c` is a live end-to-end test of badc's inline assembly on the
boot path (`cpuid` + a table-encoder `bswap` on x86_64, `mrs` on AArch64,
raw-byte templates on both). `preempt.c` is a preemptive multitasking kernel: it
installs its own timer interrupt and context-switches three threads on every
tick through a `__attribute__((naked))` interrupt service routine, on both
x86_64 (8259 PIC + 8254 PIT + IDT) and AArch64 (GICv2 + virtual generic timer +
EL1 vector table). Built with `-DKERNEL_SEH`, `kernel.c` runs a `__try` scope
whose `__finally` blocks run under the image's own language handler. Every
image must have an empty import directory. The build is the hard gate; each
target also boots where QEMU and the firmware are present. See [`kernel/README.md`](./kernel/README.md).

## nt_hello/

NT-native usermode skeleton. Subsystem =
`IMAGE_SUBSYSTEM_NATIVE (1)`, entry = `NtProcessStartup`, calls
`ntdll!NtTerminateProcess` to exit. Same image shape as
`smss.exe` / `autochk.exe` / boot-time `chkdsk.exe`. Build-only
in CI; runs on Windows via the `BootExecute` registry value or
during smss/csrss bringup.

## wdm_driver/

Windows kernel-mode driver skeleton. Subsystem =
`IMAGE_SUBSYSTEM_NATIVE (1)` via `#pragma subsystem(driver)`,
entry = `DriverEntry(PDRIVER_OBJECT, PUNICODE_STRING)`,
registers a `DRIVER_UNLOAD` callback so the service is
stoppable via `sc stop`. Build-only; loading needs admin and
test-signing on the target. Same compiler plumbing as
`nt_hello`, except that a driver's resident sections are not
paged and it takes the C runtime from `ntoskrnl.exe`, where
`nt_hello` takes it from `ntdll.dll`.

## simplevisor/

[SimpleVisor](https://github.com/ionescu007/SimpleVisor), an Intel VT-x
hypervisor, built from its upstream sources into a `windows-x64`
native-subsystem `.sys` whose image and ntoskrnl imports the smoke checks;
a user-mode harness runs its descriptor and MSR decode logic. The driver is
never loaded. See [`simplevisor/README.md`](./simplevisor/README.md).

## systeminformer/

[System Informer](https://github.com/winsiderss/systeminformer)
4.0.26241.138 built from its own CMake lists for windows-x64 and
windows-arm64: badc compiles its C against the Windows SDK and MSVC headers
and links the programs, the SDK's and MSVC's tools build the rest. The smoke
runs phlib's self-test and starts System Informer and its PE viewer, at -O0
and -O. See [`systeminformer/README.md`](./systeminformer/README.md).

## nt_loader/

Launches user-mode NT-native programs (e.g. `nt_hello`) through a transacted
`SEC_IMAGE` section and waits up to two seconds on a named event the child
signals. Builds in both UNICODE (`wmain`, `__wgetmainargs`) and ANSI (`main`,
`__getmainargs`) modes from the same source; `#define USE_UNICODE` selects.

## modula2/

Runs gcc 14.2.0's gm2 testsuite and its `gm2-libs` and `gm2-libs-iso`
libraries, and the Amsterdam Compiler Kit 6.0pre5's Modula-2 library and test
programs, through badc's opt-in Modula-2 front end (`--features modula2`):
library implementation modules compiled with `-c` in the ISO, PIM and gm2
dialects, the testsuite's programs checked with `-fsyntax-only`, its rejected
programs refused, and its run programs run under `--jit`. A file listed in
`modula2/expected/<host>.txt` that misses fails the smoke. See
[`modula2/README.md`](./modula2/README.md).

## c3/

The [C3](https://c3-lang.org/) compiler `c3c`, its no-LLVM C-backend build
of 107 C translation units including `miniz` and `xz-embedded`, compiled and
linked by badc at `-O0` and `-O --verify-ssa` on all five native targets.
`smoke.py` runs `c3c utest`, compares the C both builds emit for the
upstream `test/unit` corpus, and compiles, links and runs the emitted C3
unit suite with badc. `frontend_smoke.py` runs badc's C3 frontend
(`--features c3`) over the same tree: the `test/test_suite` files checked
with `-fsyntax-only`, the `test/unit` directories built and run, and the
hosted `lib/std` modules built and linked, each file, test and module against
the list of those expected to pass on the host. See [`c3/README.md`](./c3/README.md).

## zig/

The Zig frontend (`--features "full zig"`) compiles the tests of eight
pure-Zig libraries with `--zig-test`. The smoke runs the test binaries and
checks their results against `zig/expected/<host>.txt`. With
`--behavior /path/to/zig-0.17.1`, the smoke compiles Zig's own
`test/behavior.zig` directly and checks the passing files against the
same manifest. See [`zig/README.md`](./zig/README.md) for both suites
and the builds of the Zig compiler itself.

## ghostty/

The terminal core of [Ghostty](https://github.com/ghostty-org/ghostty) 1.4.0,
a terminal emulator in Zig. The Zig frontend builds and runs the generators of
its Unicode tables, compiles its C library, and builds the core with its C
interface; the smoke runs its 3752 unit tests in Debug mode and compares them
by source file with `ghostty/expected/<host>.txt`. See
[`ghostty/README.md`](./ghostty/README.md).

## fortran/

Five Fortran libraries through the Fortran frontend (`--features fortran`), each
archived with `badc --ar`: Reference BLAS with its twelve test programs, a part
of Reference LAPACK, MINPACK, FFTPACK, and QUADPACK with their tests, all with
`-O --verify-ssa` and without another Fortran compiler or `libgfortran`. A C
program calls into the first two. See [`fortran/README.md`](./fortran/README.md).

## rust/

A program over 24 popular crates (among them `tokio`, `serde_json`, `rayon`,
`regex`, and `clap`) through the Rust frontend (`--features rust`) at `-O0` and
`-O`, whose output has to be that of rustc's build, and the test suites of eleven
crates at `-O`, checked against `rust/expected/<host>.txt`. See
[`rust/README.md`](./rust/README.md).
