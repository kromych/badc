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

The pre-push gate runs it on each of its five lanes: Linux x86_64 and
aarch64, macOS arm64, and Windows x64 and arm64.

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
  `-darwin` target;
* `hare-windows.patch`, over the Darwin patch: the standard library's
  `windows` platform, for `badc --hare` (QBE has no Windows target), through
  the C runtime (`msvcrt.dll`), `kernel32` and `bcrypt`. `rt` starts from
  the C library's `main` and bounds its tables by `__start_` / `__stop_`
  names, its assembly emitting each table's section empty; `sys/+windows`
  binds the C runtime's descriptor calls, the paths in UTF-16 through the
  wide variants; `os` opens with `O_BINARY` and, unless `NOCLOEXEC`,
  `O_NOINHERIT`, lists directories with `_wfindfirst64`, and gives `/` as
  the separator; `os::exec` starts commands with `CreateProcessW`, quoting
  the arguments as the C runtime parses them and looking names up in
  `PATH` with `PATHEXT`, and has no `fork` and no signals; `io::lock`
  calls `LockFileEx`; `crypto::random` calls `BCryptGenRandom`, its
  `hare.ini` naming `-lbcrypt`; `debug::image` reads an image into memory,
  as there is no `mmap`, and `self` returns `errors::unsupported`, a
  Windows image being PE (TODO(#3021)); the test runner catches no access
  violation (TODO(#3020)); `crypto::aes`'s AES-NI entries take the Win64
  convention and run ni.s's SysV bodies; `time::chrono` reads
  `leap-seconds.list` from the directory `TZDIR` names, else, like
  `time::date`, from `C:/ProgramData/zoneinfo`, as Windows ships no IANA
  time zone database; the sockets are Winsock's, each held by a C runtime
  descriptor, created without `WSA_FLAG_OVERLAPPED` so that the C runtime's
  `ReadFile` and `WriteFile` work on it, through `windows::winsock`, which
  links `ws2_32` only into
  the programs that use it and has `sys::close` release sockets with
  `closesocket`; `unix::poll` calls `WSAPoll`, which takes sockets only;
  `net::unix::socketpair` connects two TCP sockets over the loopback
  interface, as CPython does on Windows; `unix::resolvconf` takes the DNS
  servers and suffixes of the adapters that are up from
  `GetAdaptersAddresses`, in its order, less the `fec0:0:0:ffff::/64`
  servers Windows reports for an adapter with no IPv6 DNS server.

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
     those of the host's architecture on Linux, and on macOS arm64 and on
     Windows builds them for the host, through a C shim for the runtime, and
     runs them;
   * builds the 48-module `cmd/hare` driver module by module and with
     `badc --hare build`, for both architectures;
   * runs `badc --hare test` over each standard library module that holds
     `@test` functions: on Linux, on macOS arm64 and on Windows each module's
     tests run under the runtime's test runner, 91 modules on Linux, 89 on
     macOS, where `linux::timerfd` does not exist and `os` has no tests, and
     84 on Windows, less the modules below; on macOS each module's test
     binary is also built for both Linux targets;
   * builds and runs a program over the socket modules, whose `@test`
     functions open no socket: TCP over loopback with `poll` and a
     half-close, a UDP datagram, and a `socketpair`;
   * builds the standard library and `cmd/hare` with
     `-Wno-match-not-exhaustive`: 37 of their matches leave a type to the
     case-not-matched abort, which `harec` does not diagnose;
   * compares each test's, module's and program's verdict with
     `expected/<host>.txt`, the sorted keys of those that pass on the host,
     and fails when a listed one does not pass; one that passes and is not
     listed is printed as newly passing, and a host without a list fails.
     `--record` writes the host's list. An archive not on the
     release, or a badc without the `hare` feature, fails it.

```sh
python3 demos/hare/frontend.py      # BADC names the compiler
```

See [`src/hare/README.md`](../../src/hare/README.md) for full documentation of
the `badc --hare` frontend.

Upstream Hare targets POSIX systems; `patches/` adds Darwin and Windows. On
Windows the smoke runs `frontend.py` only, as QBE has no Windows target:
harec's 39 tests through a C shim whose `rt::compile` writes the source to a
file and compiles it with `badc --hare -c` through `_spawnv`, and the
standard library's test modules, less `unix::passwd`, `unix::signal` and
`wordexp`, which are POSIX interfaces, and `net::unix`, whose tests pass
descriptors with `SCM_RIGHTS`, which Windows' `AF_UNIX` does not carry; the
smoke names each skipped module with its reason. `os::exec`'s tests run an
`env` the smoke builds with badc, as Git for Windows' `env`, an msys2
program, adds `TERM` and `HOME` to an environment without them; Windows on
Arm adds `PROCESSOR_ARCHITECTURE` to the environment of each process it
creates, which the port's `clearenv` test accepts. `time::chrono`'s tests read
[`tzdata/leap-seconds.list`](tzdata/leap-seconds.list) through `TZDIR`:
IANA's list from tzdata release 2026f, public domain, expiring 28 June
2027.
