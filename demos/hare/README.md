# Hare (harec + QBE + hare)

End-to-end build and self-hosting smoke for the [Hare](https://harelang.org/)
toolchain:

* **harec 0.26.3**: the C11 Hare bootstrap compiler (20 translation units,
  linked against `-lm`), which compiles `.ha` modules to QBE `.ssa` IR and
  `.td` typedefs.
* **QBE 1.3**: the C99 compiler backend (32 translation units, libc only),
  which lowers `.ssa` IR to native assembly for `amd64_sysv`, `arm64`,
  `arm64_apple`, `amd64_win`, and `rv64`.
* **hare 0.26.3**: the pure-Hare standard library and `hare` build driver
  (48 bootstrap modules plus runtime assembly).

## Running

```sh
python3 demos/hare/smoke.py
```

`setup.py` fetches all three pinned archives from the `vendor-deps-v1` release
into `demos/hare/.cache/` and verifies their SHA-256 digests before extracting.
It then applies `patches/`:

* `harec-mach-o.patch`: an `<arch>-darwin` target (`-a aarch64-darwin`), for
  which `harec` emits no ELF section names, puts the `@init`, `@fini` and
  `@test` tables in `__DATA,__hare_init`, `__hare_fini` and `__hare_test`,
  and writes ld64's `section$start$` / `section$end$` names without QBE's C
  underscore;
* `harec-darwin-rt.patch`: the Darwin test runtime (`rt/+darwin`, through
  libSystem after `rt/+openbsd`), `configs/darwin.mk`, and the platform
  makefiles naming their own `rt/initfini.ha` and link script;
* `qbe-apple-section.patch`: QBE writes an Apple `.section` name unquoted;
* `hare-darwin.patch`: the standard library's `darwin` platform, through
  libSystem after `+openbsd`; `rt` starts from the C library's `main` and
  bounds its tables by ld64's section names; the assembly takes Mach-O's
  spellings; `debug` finds the image through `argv[0]` and allocates
  Darwin's 32 KiB minimum signal stack; `net` and the pipes set
  `O_CLOEXEC` and `O_NONBLOCK` with `fcntl`, since Darwin's `socket`,
  `accept` and `pipe` take no flags; `unix::poll` calls `poll`, since
  Darwin has no `ppoll`;
  `time::chrono` reads zic's `leapseconds`, the leap second table macOS
  ships; `cmd/hare` builds for `Darwin` with QBE's Apple target and harec's
  `-darwin` target.

`patch -E` applies them, so a file a patch deletes is removed.

`darwin_abi.py check FILE...` compares the constants and struct layouts of
Hare files with the macOS SDK's headers, through a C program compiled by the
host cc and by badc, and each libc binding's parameters, variadism, and
availability with the C function's; `darwin_abi.py errno` generates
`rt/+darwin/errno.ha`. `darwin_abi.py sys` generates the types, sockets,
signals, errno, and `ucontext` with its thread and exception states of
`sys/+darwin` from OpenBSD's files and the SDK, and `sys --check` verifies
the patched tree against them.

## What the smoke checks

1. **Toolchain build**: compiles every translation unit of `harec` (20 units)
   and `qbe` (32 units) separately with `badc -c` and links both binaries with
   `badc`'s linker at `-O0` and `-O`, alongside a host-`cc` reference pair.
2. **Compiler and backend output parity** (all POSIX hosts, `-O0` and `-O`):
   * compiles QBE's 76 `test/*.ssa` files across `amd64_sysv`, `arm64`,
     `arm64_apple`, and `amd64_win` and requires byte-identical output against
     the reference;
   * runs `harec` -> `qbe` over `rt`, `testmod`, and all 39 `harec/tests/*.ha`
     files for both `x86_64` and `aarch64` and requires byte-identical `.ssa`,
     `.td`, and `.s` outputs against the reference;
   * checks `harec -D` (`fmemopen`), `-T` (`@test`), and semantic error
     diagnostics (`open_memstream`, `getline`, `errline`) against the reference.
3. **Self-hosted assembly and linking** (all POSIX hosts, for `linux-x64` and
   `linux-aarch64`):
   * assembles every emitted `.s` file and runtime assembly file with `badc -c`
     (using `badc --ld -r` where `AS` receives multiple `.s` files for one
     object) and links with `badc --ld --gc-sections -z noexecstack -T rt/hare.sc`;
   * builds all 39 `harec` test ELF binaries and bootstraps the 48-module
     `hare` 0.26.3 driver (`.bin/hare`), verifying valid ELF64 headers,
     non-zero `_start` entry points, non-executable `PT_GNU_STACK`, and no RWX
     `PT_LOAD` segments.
4. **Native execution on macOS** (`aarch64`): checks `rt/+darwin` against the
   SDK and runs `harec`'s 39-test suite for `aarch64-darwin`, with the
   `badc`-built `harec` and QBE at `-O0` and `-O`, assembled and linked by
   `badc`; checks `sys/+darwin` against the SDK; bootstraps `cmd/hare` with
   the `-O` pair and `badc` as `AS` and `LD`, rebuilds it twice, with
   distinct caches and outputs, to the same image, and runs a program with it.
5. **Native execution** (Linux `x86_64` and `aarch64`):
   * runs `harec`'s full 39-test suite (`./tests/run`) on the `badc`-assembled,
     `badc --ld`-linked binaries at both `-O0` and `-O` (including `rt::compile`
     subprocesses invoking the `badc`-built `harec`);
   * drives the `badc`-bootstrapped `.bin/hare` through `hare run` and the
     standard library's `hare test`, with `HAREC`, `QBE`, `AS`, and `LD` all
     backed by `badc`.

6. **badc's own Hare frontend** (`frontend.py`; the smoke runs it when badc
   has the `hare` feature, and it runs alone too, with no C toolchain):
   * compiles all 39 `harec` tests with `badc --hare` (no `harec`, no QBE) and
     links them with `badc --ld` for `linux-x64` and `linux-aarch64`; runs
     those of the host's architecture on Linux, and on macOS arm64 builds them
     for the host, through a C shim for the runtime, and runs them;
   * builds the 48-module `cmd/hare` driver module by module and with
     `badc --hare build`, for both architectures;
   * runs `badc --hare test` over each standard library module that holds
     `@test` functions: on Linux and on macOS arm64 each module's tests run
     under the runtime's test runner, 91 modules on Linux and 89 on macOS,
     where `linux::timerfd` does not exist and `os` has no tests; on macOS
     each module's test binary is also built for both Linux targets;
   * builds the standard library and `cmd/hare` with
     `-Wno-match-not-exhaustive`: 37 of their matches leave a type to the
     case-not-matched abort, which `harec` does not diagnose;
   * compares each count with the floor `FLOORS` records for the host and
     fails when one is below it. It prints a skip and exits 0 when an archive
     is not on the release or badc lacks the `hare` feature.

```sh
python3 demos/hare/frontend.py      # BADC names the compiler
```

See [`src/hare/README.md`](../../src/hare/README.md) for full documentation of
the `badc --hare` frontend.

POSIX only: upstream Hare targets POSIX systems and has no Darwin or Windows
runtime, which `patches/` adds for Darwin; on Windows the smoke prints a skip
and exits 0.
