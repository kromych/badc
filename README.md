# `badc` ([performance](https://badc.dev/performance/), [playground](https://badc.dev/playground/))

[![CI](https://github.com/kromych/badc/actions/workflows/ci.yml/badge.svg)](https://github.com/kromych/badc/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/kromych/badc?sort=semver&display_name=tag)](https://github.com/kromych/badc/releases/latest)
[![crates.io](https://img.shields.io/crates/v/badc.svg)](https://crates.io/crates/badc)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE)
[![OS](https://img.shields.io/badge/OS-Linux%20%7C%20macOS%20%7C%20Windows-informational)](./doc/native-compilation.md)
[![Arch](https://img.shields.io/badge/arch-x86__64%20%7C%20ARM64%20%7C%20wasm32%20%7C%20wasm64-informational)](./doc/native-compilation.md)

> *If you wish to make an apple pie from scratch, you must first invent the
> universe.*
>
> -- Carl Sagan, [*Cosmos*](https://en.wikiquote.org/wiki/Carl_Sagan#Cosmos_(1980)) (1980), p. 218

`badc` is a set of compilers for C, C3, Fortran, Hare, Modula-2, Rust, and Zig. They
share one backend, which holds an SSA optimizer, code generators for x86-64,
ARM64, and WebAssembly, an assembler, a linker, an archiver, DWARF and PDB
writers, an in-process JIT, and an SSA interpreter. Each frontend lowers its
language straight to the SSA IR, with no C in between. An optimization, a
target, or a fix in the backend therefore reaches every language, and objects
from any of them link together.

C was the first frontend and is the most complete. It implements C17, supports
the older standards extensively and the newer ones well, has its own
preprocessor, and accepts the many GNU C, Clang, and MSVC extensions that
real-world software needs. The other languages are opt-in features (see
[Languages](#languages)).

From any host, `badc` builds native images for macOS on ARM64, Linux on ARM64
and x86-64, and Windows on ARM64 and x86-64, and WebAssembly modules,
freestanding or for WASI, with 32-bit or 64-bit memory.

CI runs about 120 jobs and 10,200 tests on every change to the code generator or
the back end, and the tests of the changed parts on any other. The tests run a
second time with the register allocator held to two registers per bank. Each test
program must give the same result in the interpreter and natively. The SSA and the
x86-64 and ARM64 assembly of every test fixture are kept as snapshots, so each
change shows its effect on the code as a diff.

Development goes along with [fuzzing](./doc/testing.md#fuzzing): a change to a
frontend or to the optimizer is tested with random programs of the constructs
that it concerns.

Each [driver](doc/languages.md) compiles C. Choose `badc` for C alone,
`badz` for Zig, `badh` for Hare, `badf` for Fortran, `badc3` for C3,
`badm2` for Modula-2, or `badr` for Rust. `badx` compiles all seven languages. The
project can also be used as a Rust library.

> * `badc` was bad when the project started, and the name stuck. The letters
>   can also read *Batteries-included, All-in-one, Dependency-free C*.
> * `--dump-ssa` prints each function's SSA IR and the register allocator's
>   placement of each value to stderr before lowering.
> * `--dump-records` prints the size, alignment and member offsets of each
>   tagged structure and union, and of each typedef naming one, as laid out
>   for `--target`.
> * On native targets, `-S` lists the instructions of the object `-c` would
>   write, with their offsets, bytes, and text, the block labels, and the
>   symbols the operands name. With `-g`, a comment names the source line of
>   the instructions that follow it. On WebAssembly targets it writes the module
>   in WebAssembly text format (WAT).

## Contents

* [Languages](#languages)
* [Demos](#demos)
* [Lineage](#lineage)
* [Documentation](#documentation)
* [Disclaimer](#disclaimer)

## Languages

| Language | Feature | Checked against |
|---|---|---|
| C17 ([conformance](./doc/std-conformance.md)) | always built | the test suite, daily csmith runs, and the demos below |
| [Modula-2](./src/m2/README.md): ISO/IEC 10514-1, PIM3/PIM4, gm2's extensions | `modula2` | gcc's gm2 test suite and libraries, and the Amsterdam Compiler Kit's Modula-2 library and test programs |
| [Hare](./src/hare/README.md) 0.26.3 | `hare` | harec's tests, the `hare` driver, and the standard library's tests |
| [C3](./src/c3/README.md) | `c3` | c3c's test suite, its unit tests, and the hosted `lib/std` modules |
| [Zig](./src/zig/README.md) 0.17.1 | `zig` | the Zig 0.17.1 compiler, [Zig's behavior tests](./demos/zig/README.md#zigs-behavior-suite), and eight Zig library suites. badc compiles the tests directly. The compiler badc builds from Zig's sources emits the official `zig2.c` byte for byte. Built from that `zig2.c`, the compiler compiles itself to a byte-identical fixed point. badc also compiles [Ghostty](./demos/ghostty/README.md) 1.4.0, whose terminal core and complete test suite pass on macOS. |
| [Fortran](./src/fortran/README.md) 90, FORTRAN 77 fixed form | `fortran` | Reference BLAS, a part of Reference LAPACK, MINPACK, FFTPACK, and QUADPACK, with their tests |
| [Rust](./src/rust/README.md), editions 2015 to 2024 | `rust` | the examples of the Rust Reference, rustc's UI tests, and [25 popular crates](./demos/rust/README.md). The rustc 1.100 that badc compiles compiles itself to a byte-identical fixed point. On the five native targets, badc compiled by its own Rust frontend reproduces itself byte for byte and passes badc's own tests, 7,800 to 8,000 on each. badc also compiles the Zed editor, Firecracker, cloud-hypervisor, and OpenVMM, and their tests; the three hypervisors boot Linux, and OpenVMM also boots Windows Server 2022. |

All seven languages share the optimizer (`-O`), the interpreter (`--interp`),
the JIT (`--jit`), and `-g` debug information. Each frontend compiles for
the five native targets and the four
[WebAssembly targets](./doc/native-compilation.md#webassembly-and-wasi).
Modula-2, C3, Zig, Fortran, and Rust sources share a command line with C and can
call C functions or be called from C under the C ABI. Hare modules compile
to objects that badc's linker links.
[Languages](./doc/languages.md) says how to enable and run each one, how they
mix with C, what is checked, and the limits.

The root of the repository has a small program in each language:
[`hello.c`](./hello.c), [`hello.mod`](./hello.mod), [`hello.ha`](./hello.ha),
[`hello.c3`](./hello.c3), [`hello.zig`](./hello.zig), [`hello.f90`](./hello.f90),
and [`hello.rs`](./hello.rs). Unpack `badx` for your system from the
[latest release](https://github.com/kromych/badc/releases/latest), or
[build it](./doc/getting-started.md#install). It is a single file that needs nothing
else, and it picks the frontend by the name of the source:

```sh
badx -O hello.rs -o hello && ./hello    # a native program
badx --jit hello.zig                    # run in the JIT
badx --interp hello.f90                 # run in the interpreter
badx -S hello.c3                        # list the instructions
```

The [playground](https://badc.dev/playground/) compiles and runs larger programs in the
browser: [N-queens in Zig](https://badc.dev/playground/#ex=nqueens&l=zig),
[a Sudoku solver in Hare](https://badc.dev/playground/#ex=sudoku&l=hare),
[the n-body problem in Fortran](https://badc.dev/playground/#ex=nbody&l=fortran),
[flocking birds in Modula-2](https://badc.dev/playground/#ex=gfx-2d-boids&l=modula2),
[a ray-marching shader in C3](https://badc.dev/playground/#ex=gfx-3d-shader&l=c3), and
[DOOM in Rust](https://badc.dev/playground/#ex=doom&l=rust). Most of them come in the
other languages, too.

## Demos

[`demos/`](./demos/) builds each project below with badc and runs it as a
smoke test. [`demos/README.md`](./demos/README.md) says what each one
exercises.

* _Language interpreters_: [Python](./demos/python/) 3.15 on all five
  targets, [Lua](./demos/lua/), [QuickJS](./demos/quickjs/),
  [Tcl](./demos/tcl/).
* _Languages other than C_: the [Modula-2](./demos/modula2/),
  [Hare](./demos/hare/), [C3](./demos/c3/), [Zig](./demos/zig/),
  [Fortran](./demos/fortran/), and [Rust](./demos/rust/) demos build and run
  real-world code and test suites through their frontends
  ([Languages](#languages)).
* _Systems software_: [SQLite](./demos/sqlite3/), [curl](./demos/curl/),
  [QEMU](./demos/qemu/). QEMU is over a thousand units per target, linked by
  badc's own linker. The badc-built `qemu-system-aarch64` and
  `qemu-system-x86_64` boot Linux through UEFI firmware to a shell under TCG.
* _Toolchains_: [chibicc](./demos/chibicc/), [TinyCC](./demos/tinycc/),
  [Hare](./demos/hare/) (`harec` 0.26.3 and QBE 1.3, assembling and linking
  Hare's test suite and driver with badc's own assembler and linker), and the
  [nasm](./demos/nasm/) and [yasm](./demos/yasm/) assemblers, each run against
  its own test suite.
* _Firmware and kernels_:
  * [edk2](./demos/edk2/): badc builds the OVMF and AAVMF UEFI firmware from
    source, and the CI boots run under that firmware.
  * [efi_hello](./demos/README.md#efi_hello): a single-source EFI
    application; `#pragma subsystem` selects its PE subsystem.
  * [kernel](./demos/kernel/): a freestanding preemptive multitasking kernel
    for both architectures, with timer interrupts and context switches.
  * [Linux](./demos/linux/): the Linux 7.2.9 kernel; see
    [the kernel page](./doc/linux-kernel.md).
* _Cryptography and compression_: [TweetNaCl](./demos/tweetnacl/),
  [Monocypher](./demos/monocypher/), [BearSSL](./demos/bearssl/),
  [miniz](./demos/miniz/), [bzip2](./demos/bzip2/),
  [OpenSSL](./demos/openssl/) with its `make test`, and
  [SymCrypt](./demos/symcrypt/) with its unit test, which the host's C++
  compiler builds against the badc-built library.
* _Graphics and math_: [stb](./demos/README.md#stb),
  [raylib](./demos/raylib/) with a Lode Runner game,
  [DOOM](./demos/doom/), which plays four recorded games frame for frame as the
  reference compiler's build does, [Nuklear](./demos/nuklear/),
  [kissfft](./demos/kissfft/), and the [GUI](./demos/gui_hello/) demos: one
  windowed program per OS family, each cross-compiled to every target. Nuklear's demo windows, rendered without a
  display, give the same frames under badc `-O0`, badc `-O`, and the host
  compiler.
* _Windows system code_: the [WDM](./demos/README.md#wdm_driver) kernel
  driver; [SimpleVisor](./demos/simplevisor/), an Intel VT-x hypervisor built
  as a native-subsystem driver; [nt_hello](./demos/README.md#nt_hello), an
  `IMAGE_SUBSYSTEM_NATIVE` program that runs on `ntdll` alone;
  [nt_loader](./demos/README.md#nt_loader), which starts one through
  `NtCreateUserProcess`; and [System Informer](./demos/systeminformer/), the
  system monitor, its PE viewer, and its kernel driver, built from the
  project's own CMake lists for both Windows targets and checked by phlib's
  self-test.
* _Coroutines_: [libmill](./demos/README.md#libmill-libdill-coroutines),
  [libdill](./demos/README.md#libmill-libdill-coroutines), and
  [coroutines](./demos/README.md#libmill-libdill-coroutines), whose context
  switches run through inline asm.
* _Editors and terminal tools_: [uemacs](./demos/uemacs/), MicroEMACS from
  Linus Torvalds's tree; [picocom](./demos/picocom/), a serial terminal
  emulator, tested between two pseudo-terminals;
  [GNU Screen](./demos/screen/), tested as both halves of its client/server
  pair; and [Vim](./demos/vim/), tested in ex mode and with keystrokes at a
  pseudo-terminal.

## Lineage

badc started as a Rust port of Robert Swierczek's
[c4](https://github.com/rswier/c4), a C compiler in four functions that accepts
only a subset of C. The dialect diverged enough to get its own name, **c5**, hence
the `c5` module and the `C5Error` type. It has since moved from a stack IR
through a three-operand IR to SSA with an optimizing backend, which the other
frontends now share.

The venerable c4 runs itself. Here is how to run the hello program under c4,
under c4, under c4 compiled by badc's JIT:

```sh
badc -O --jit tests/fixtures/c/c4.c tests/fixtures/c/c4.c tests/fixtures/c/c4.c \
    tests/fixtures/c/c4_selfhost_hello.c
```

```console
Hello 123
exit(0) cycle = 11
exit(0) cycle = 37229
exit(0) cycle = 11152710
```

## Documentation

* [What `badc` can do](./doc/what-badc-can-do.md): a short survey of the
  features.
* [Getting started](./doc/getting-started.md) covers installation, a first
  C program, calling a Zig function from JavaScript through WebAssembly,
  flags, debugging, and C as a script.
* [Native compilation](./doc/native-compilation.md): targets, the
  instruction-set baseline (x86-64-v3, the Apple M1's ARMv8.4-A), multiple
  translation units, the linker, headers and bindings, `#pragma` build flags,
  the JIT, optimizations.
* [Diagnostics](./doc/diagnostics.md): every warning and error with its code
  and name, and the `-W` options and pragmas that select them.
* [Standard conformance](./doc/std-conformance.md): implementation-defined
  choices, divergences from C17, and the C23, POSIX, GCC, and MSVC extensions
  badc implements.
* [The Linux kernel](./doc/linux-kernel.md): what badc compiles, links, and
  boots of the kernel, and how it is checked.
* [`--interp` and `--jit`](./doc/interpreter.md): running C without writing
  an image, and the interpreter's pointer checks.
* [Library and `no_std`](./doc/library-and-no-std.md): using badc from Rust.
* [Languages](./doc/languages.md): Modula-2, Hare, C3, Zig, Fortran and Rust --
  enabling, running, mixing with C, what is checked, and the limits.
  * [Modula-2 frontend](./src/m2/README.md): the opt-in ISO/IEC 10514-1 and
    PIM Modula-2 front end (`--features modula2`), its bundled library, and
    calls between Modula-2 and C.
  * [Hare frontend](./src/hare/README.md): the opt-in Hare 0.26.3 frontend
    (`--features hare`, `badc --hare`), its `build`/`run`/`test` driver for
    programs of many modules, and the Hare toolchain it builds.
  * [C3 frontend](./src/c3/README.md): the opt-in C3 frontend
    (`--features c3`), which compiles `.c3` and `.c3i` sources beside C.
  * [Zig frontend](./src/zig/README.md) covers compiling `.zig` sources
    with C, building `--zig-test` runners, and targeting WebAssembly.
  * [Fortran frontend](./src/fortran/README.md): the opt-in Fortran 90
    frontend (`--features fortran`), which compiles free- and fixed-form
    Fortran sources beside C with no Fortran runtime library.
  * [Rust frontend](./src/rust/README.md): the opt-in Rust frontend
    (`--features rust`), which checks types, lifetimes, and borrows, and
    bundles `core`, `alloc`, and `std`.
* [Testing](./doc/testing.md): the suites, fixtures, snapshots, fuzzing,
  benchmarks, and CI.
* [Tools](./doc/tools.md): the helper programs under `tools/` and `scripts/`.
* [Packages](./doc/packages.md): how the packages for package managers are made.
* [Performance](https://badc.dev/performance/): the speed of compiled programs beside
  that of the reference compilers, for seven languages, and CI's benchmark results.
* [Playground](https://badc.dev/playground/): badc compiled to WebAssembly,
  compiling, running, debugging and linking in the browser
  ([source](./playground/)).
* [Contributing](./CONTRIBUTING.md): what a pull request needs to be merged.

## Disclaimer

This is a personal educational and research project. Nobody sponsored or
suggested it. I am not responsible for how you use it or for what follows
from that use. See [LICENSE](./LICENSE) for the exact terms.
