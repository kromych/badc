# `--interp` and `--jit`

Both modes run a program without writing an image, and both exit with the
program's status. `--jit` compiles for the host in memory and calls `main`.
`--interp` compiles for the target and runs the SSA IR in badc's interpreter,
which checks how the program uses pointers. Every argument after the input
goes to the program, except that under `--jit` the object and archive files right
after it are inputs linked with it; `--` ends badc's arguments. Of shared
libraries both modes take the C library alone, but a `--jit` run with a Modula-2
source also takes others. `--jit` defines
`__BADC_JIT__` and `--interp` `__BADC_INTERP__`, both to 1.

```sh
$ badc --interp hello.c; echo "status $?"
Hello 123
status 0
```

## `--jit`

The JIT runs on Linux x86-64 and ARM64, macOS ARM64, and Windows x64 and
ARM64. It runs host code only: `--jit` with another `--target` is an error.
Library calls go to the host's C library, as from a native image. `-O`
applies as it does to an image. `__dso_handle`, the Itanium C++ ABI's image
handle, is the host executable's Mach-O header on macOS and the runtime's
object on Linux, as a native link defines it; the interpreter takes the
runtime's object on both. A unified-log call (`<os/log.h>`) under the JIT
is logged, but its format is in no image file, so `log show` prints
`<compose failure>` for it.

The JIT refuses three constructs, each with B4001 `unsupported`:

* a structured exception handling region (`__try`) on Windows;
* a `wmain`, `WinMain`, or `wWinMain` entry, which takes other arguments than
  `main`;
* a TLS callback in a `.CRT$XL*` section.

## `--interp`

`--interp` compiles for `--target`, by default the host, with that target's
type sizes, predefined macros, and headers. Any host can interpret a C program
for any target, and one in another language for any but `wasm32` and
`wasm32-wasi`.

The interpreter keeps the program's data, an 8 MiB stack, and the heap in one
byte-addressed memory. Code is outside that memory. A function pointer
contains a tag and the function's entry index, which respects the alignment
requested by a C function attribute or Zig's `align(N)`. Loading or storing
anywhere in the first 4096 bytes or through a function pointer is an error.
The interpreter also rejects calls through integers that do not represent
function pointers.

```c
int (*fp)(void) = (int (*)(void))42;
fp();   /* error: runtime: vm_ssa: CallIndirect: target raw=0x000000000000002a is not a code pointer */
```

The program ends as a native one does: a return from `main` or `exit` gives
its status and calls the functions `atexit` registered, latest first, and
the destructors, in the target's order (`constructor`, `destructor` in
[std-conformance.md](std-conformance.md)); `_Exit` gives its status and calls
neither, and `abort()`
gives 134, what a shell reports for a process `SIGABRT` ends, or 3 on a
Windows target. Reaching `__builtin_trap()`,
`__builtin_unreachable()`, or a check under `-fsanitize-trap` stops it with an
error saying the program trapped.

On `wasm32`, `wasm64`, and their WASI targets, the interpreter resolves
`__heap_base` just past the stack. `__builtin_wasm_memory_size(0)` counts
64 KiB pages. `__builtin_wasm_memory_grow(0, n)` adds `n` zero-filled pages
and returns the old count. If the new size would exceed the VM memory
limit or allocation fails, it returns `(size_t)-1` and leaves memory intact.

### Pointer tracking

`--track-pointers` checks every heap access and every `free`:

| program does | report |
|---|---|
| reads or writes a freed allocation | `use-after-free`, with the allocation's id |
| reads or writes outside every live allocation | `out-of-bounds` |
| frees an allocation twice | `double free`, with the allocation's id |
| frees a pointer `malloc` did not return | `free of unknown pointer` |

The program stops at the first report. Native images and `--jit` make none of
these checks.

### Alignment check

`-mstrict-align` has the interpreter report a load, a store, or a copy at an
address that is less aligned than the access relies on, as `misaligned access`
with its size. With this option a native image reaches an object that is less
aligned than its type, such as a member of a packed structure, in parts that
its place is aligned for, so a report means either an error of badc or a
pointer that the program has converted to a type with a higher alignment.

`--trace` prints each SSA instruction the interpreter executes to stderr, one
line each: the function, the block, the value number, and the instruction
(`main b0 v1 Imm(0)`). The program's own output stays on stdout.

### Library

The interpreter has its own C library. It provides `malloc`, `calloc`,
`realloc`, `posix_memalign`, `free`, `memcpy`, `memmove`, `memset`, `memcmp`, `printf`,
`fprintf`, `fputs`, `puts`, `fputc`, `putc`, `putchar`, `fwrite`, `fflush`,
`fileno`, `stdin`, `stdout`, `stderr`, `tmpfile`, `open`, `read`, `write`,
`pread`, `pwrite`, `lseek`, `ftruncate`, Linux's `copy_file_range`, `close`,
`mkstemp`, `mkostemp`, `stat`, `fstat`, `lstat`, msvcrt's
`_fileno`, `_read`, `_write`, `_lseek`, `_lseeki64`, and `_chsize_s`, `getenv`, `setenv`,
`_putenv_s`, `exit`, `_Exit`, `atexit`, and the `dlopen` family. A program
may take the address of a function the interpreter provides, also of one it
declares itself rather than through the header. Calls that
badc compiles to instructions, such as `sqrt`, `fabs`, `floor`, and `labs`,
also work.

A lookup by name gives a function the interpreter provides the address `&f`
gives, which is the same in every unit, and a call through it runs the
function. `dlsym` looks under any handle, and for another name gives the
host's address, which a call cannot run. On Windows `GetModuleHandle` and
`LoadLibrary` give kernel32.dll, kernelbase.dll, ntdll.dll, msvcrt.dll, and
ucrtbase.dll, and `GetProcAddress` finds the function in any of them. No
other module loads, as the interpreter runs no DLL's code, and
`GetProcAddress` takes no ordinal. As in a PE image, `&f` in data, and in
code where `f` is not declared dllimport, is the image's import thunk, which
differs from the DLL's address that `GetProcAddress`, `dlsym`, and a
dllimport `&f` give.

The interpreter computes `<math.h>` functions (C17 7.12) in software on
every host. Binary32 and binary64 use badc's port of the `libm` crate
0.2.16 (`src/math`). The `l` variants use the target's `long double`
format. On x87 and binary128 targets the transcendental functions use
extra precision internally. Their last bit can differ from the platform
library's. The `sqrt`, `fma`, `rint`, `nearbyint`, `lrint`, and `llrint`
families round in the current direction. A domain error raises invalid,
a pole raises divide-by-zero, and an overflow raises overflow, as
`MATH_ERREXCEPT` specifies.

The `<string.h>` functions are there: `strlen`, `strnlen`, `strcmp`,
`strncmp`, `strcoll`, `strxfrm`, `strcpy`, `strncpy`, `stpcpy`, `stpncpy`,
`strcat`, `strncat`, `strchr`, `strrchr`, `strchrnul`, `memchr`, `memrchr`,
`strstr`, `strcasestr`, `memmem`, `strspn`, `strcspn`, `strpbrk`, `strdup`,
`strndup`, `strtok`, `strtok_r`, `strsep`, `strlcpy`, `strlcat`, `mempcpy`,
`memccpy`, and `explicit_bzero`, with `strcasecmp`, `strncasecmp`,
`bzero`, `bcopy`, `bcmp`, `index`, and `rindex` from `<strings.h>` and the
msvcrt spellings `_strdup`, `_stricmp`, and `_strnicmp`. So are the
`<ctype.h>` classification functions and `tolower` and `toupper`, in the
"C" locale. A comparison returns what the target's C library returns: the
byte difference from glibc and Apple's libc, -1 or 1 from msvcrt's
`strcmp`. A true classification is glibc's table bit, 1 on macOS, and
msvcrt's `_ctype` bits on Windows.

The numeric conversions `atoi`, `atol`, `atoll`, `atof`, `strtol`,
`strtoul`, `strtoll`, `strtoull`, `strtoimax`, `strtoumax`, `strtod`,
`strtof`, and `strtold`, and `abs`, `labs`, `llabs`, and `imaxabs`, convert
as the target's C library does. `long` is 32 bits on Windows, where `atoi`
clamps to `int`. A decimal or hexadecimal subject rounds correctly to the
type in the current rounding direction, `strtold` to the target's `long
double`: x87 extended on linux-x64, binary128 on linux-aarch64 and
WebAssembly, and `double` elsewhere. Out of range, `errno` is `ERANGE`.
A base outside 0 and 2 to 36 sets `EINVAL`, as does a string without a
number on macOS.

The formatted output functions share one engine: `printf`, `fprintf`,
`dprintf`, `sprintf`, `snprintf`, `asprintf`, and their `va_list` forms,
and msvcrt's `_snprintf`, `_vsnprintf`, and `_vscprintf`. The `%Lf`, `%Le`,
and `%Lg` conversions round the exact decimal expansion of the target's
`long double` in the current direction. For example, `%.30Lg` prints
`1.0L / 3` as `0.333333333333333333342368351437` on linux-x64 and
`0.333333333333333333333333333333` on linux-aarch64 and WebAssembly.
For `1.5L`, `%La` writes `0xcp-3` on linux-x64, `0x1.8p+0` on the AArch64
targets, and `0x1.8000000000000p+0` on Windows. `%p` writes a null pointer as
`(nil)` on Linux, `0x0` on macOS, and `0000000000000000` on Windows.

`sscanf`, `scanf`, `fscanf`, and their `va_list` forms read every C99
conversion and length modifier, field widths, `*`, `%[`, and `%n`, and
return the count of assignments, or `EOF` when the input ends before the
first. A floating field converts as `strtod` does, `%Lf` storing the
target's `long double`. A field that only begins a number, such as `100e`
before `rgs`, is backed up to the number on macOS and Windows; glibc
converts the number and leaves the rest read. The interpreter's only
locale is "C": `setlocale` answers it for `""`, `"C"`, and `"POSIX"` and
fails for any other name, and `localeconv` describes it.

`fopen` opens a host file in any C99 mode, and `fdopen` a descriptor, through
which the output functions write and `fgetc`, `getc`, `getchar`, `ungetc`,
`fgets`, `fread`, `fscanf`, `getline`, and `getdelim` read; `feof`, `ferror`,
`clearerr`, `fseek`, `fseeko`, `ftell`, `ftello`, `rewind`, and `fclose` work on
it as on the standard streams. Output is unbuffered, whatever `setvbuf` and
`setbuf` ask for. A failed `fopen` sets `errno`
from the host's error. A true `feof` or `ferror` is 1, or msvcrt's flag bit
on Windows. A write error sets the stream's error indicator and `errno`,
and the output function returns `EOF`, a short count, or a negative value;
the next `fflush`, `fclose`, `fseek`, or `rewind` of the stream sets `errno`
for it too, as a buffered stream reports the failed write of its output
there: `fflush` and `fclose` return `EOF`, and outside Windows `fseek`
returns -1 and neither seeks. Output to a stream not opened for it fails at
once with `EBADF`. `fflush` delivers the host's line-buffered standard
output.

`mkdir`, `rename`, `remove`, `unlink`, and `rmdir` use the interpreter's
`Host`. The command-line host works on real files and directories. A host
without filesystem support returns a read-only filesystem error to the
program. On POSIX targets `remove` can also delete an empty directory.

On Windows a descriptor and its streams are in the Microsoft C runtime's
text mode, as the standard streams start: a write puts a carriage return
before each new-line, and a read takes a carriage return and new-line pair
as a new-line and ends at a CTRL+Z in a file or pipe. A file `fopen` opens
with `b` in its mode or `_open` with `_O_BINARY`, `tmpfile`'s and
`mkstemp`'s files, and a descriptor `_setmode` puts in `_O_BINARY` are in
binary mode. `_setmode` takes no Unicode mode.

`qsort` and `bsearch`, and msvcrt's `qsort_s` and `bsearch_s`, call the
program's comparison function. `qsort` is glibc's merge sort on Linux and
Windows, which keeps equal elements in order, and Apple's quicksort on
macOS. `bsearch` probes in the order of the target's C library, which
decides which of several equal elements it finds.

`rand` draws the target's C library's sequence: glibc's additive
generator, Apple's minimal standard generator, msvcrt's 15-bit linear
congruential one, each from seed 1 until `srand`. `time` reads the host's
calendar time, and `clock` the time since the run began in the target's
`CLOCKS_PER_SEC`: 1000 on Windows, 1000000 elsewhere. `clock_gettime`
gives the calendar time for a realtime clock and the time since the run
began for a monotonic or CPU-time one, by the target's clock ids, and
`clock_getres` a microsecond for each. `strerror`, `strerror_r`, and `perror`
give the library's messages.

`setjmp` and `longjmp` work as C99 7.13 has them. A program has one thread and
gets no signal: `pthread_create` fails with `EAGAIN`, and `signal` takes only
`SIG_DFL` and `SIG_IGN`. `isatty` finds no terminal, and `sysconf` knows the page
size and the number of processors, which is one. For Windows programs there are
also the functions of kernel32.dll that open and write files, and that ask for
the process, the thread, the time, and the environment.

Any other library call stops the program when it is reached:

```console
error: runtime: vm_ssa: library call `system` is not implemented under --interp
```

Among the calls not implemented are `system`, `mktime`,
`localtime`, `strftime`, `raise`, and `sigaction`.

### Other limits

* Inline asm runs for x86-64 and AArch64 instructions on general registers,
  and AArch64's `fmov` on the scalar floating-point registers. A memory
  operand (`m`) is its object: on x86-64 its register holds the object's
  value, read before the template runs and, for an output the template
  names, stored after it; on AArch64 the register holds the object's
  address, through which the loads and stores of one general register or a
  pair run. AArch64 templates set and test the condition flags and branch
  to their own labels; a store-exclusive always succeeds, as no other
  thread runs; `mrs` reads a fixed CTR_EL0, and cache maintenance by
  address does nothing.
  An address the template spells itself on x86-64, `asm goto`, vector
  registers, condition-flag outputs, a branch out of the template, and the
  other system registers are refused at the `asm` statement, except that the
  fences, `stmxcsr`, `ldmxcsr`, `fnstcw`, `fldcw`, `fxsave`, and `fxrstor`
  run and a cache flush, write-back, or prefetch does nothing. `div` and
  `idiv` divide rdx:rax, and a divide error stops the program. A control
  word that unmasks an exception, sets DAZ or FZ, changes the x87
  precision, or rounds apart from the other unit's is refused when it is
  loaded.
* A structured exception handling region (`__try`) is refused with B4001
  `unsupported`.
* `__builtin_sponentry()` and a read of the stack pointer register give the
  base of the function's frame in the interpreter's memory, which grows up,
  and not the address its stack arguments start at.

The `programs` test suite runs its fixtures in the interpreter with pointer
tracking on. The native backends are checked against exit codes measured
with gcc and clang, not against the interpreter; see [testing](testing.md).
