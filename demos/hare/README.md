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
4. **Native execution** (Linux `x86_64` and `aarch64`):
   * runs `harec`'s full 39-test suite (`./tests/run`) on the `badc`-assembled,
     `badc --ld`-linked binaries at both `-O0` and `-O` (including `rt::compile`
     subprocesses invoking the `badc`-built `harec`);
   * drives the `badc`-bootstrapped `.bin/hare` through `hare run` and the
     standard library's `hare test`, with `HAREC`, `QBE`, `AS`, and `LD` all
     backed by `badc`.

5. **Direct `badc --hare` frontend parity and native execution**:
   * compiles all 39 `harec` tests and the 48-module `cmd/hare` driver directly
     with `badc --hare` (bypassing `harec` and QBE) for both `linux-x64` and
     `linux-aarch64`, linking with `badc --ld`;
   * executes all 39 `harec` tests natively (including negative `rt::compile`
     diagnostics) and builds `cmd/hare` in one command via `badc --hare build`.

See [`src/hare/README.md`](../../src/hare/README.md) for full documentation of
the `badc --hare` frontend and results across notable Hare codebases.

POSIX only: upstream Hare targets POSIX systems (and has no Darwin or Windows
runtime); the smoke skips cleanly on Windows.
