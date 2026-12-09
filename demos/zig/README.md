# Zig library demos

`demos/zig/` compiles and runs the upstream unit test suites of nine pure-Zig
libraries through `badc --zig-test -O --verify-ssa`, with no C intermediate and
no `zig` compiler. Each suite runs from its checkout's root, as `zig build test`
runs it.

## Setup and run

```sh
cargo build --release --features "full zig"
python3 demos/zig/setup.py -v
python3 demos/zig/smoke.py -v
```

`setup.py` unpacks each library into `demos/zig/src/` (gitignored) from the
GitHub archive of its pinned commit, mirrored on the vendor-deps release and
checked against its sha256; `bootstrap_zig.py` takes Zig's source the same
way. `smoke.py` compiles each library with `-O --verify-ssa` and fails if any
library drops below its pass floor.

## Libraries tested

| Library | Scope | Native `-O --verify-ssa` | Notes |
|---|---|---|---|
| `uuid-zig` | RFC 9562 UUID v4/v5/v7, SHA-1, parsing, formatting | 17/17 | 100% pass |
| `zig-toml` | Full TOML parser, reflection deserializer, serializer | 49/49 | 100% pass |
| `zig-string` | UTF-8 string manipulation, `std.Io.Writer` drain vtable | 10/10 | 100% pass |
| `zmath` | SIMD `@Vector` linear algebra, matrices, quaternions | 78/78 | 100% pass (`--zig-dep=zmath_options=...`) |
| `mvzr` | Comptime + runtime regular expression engine | 31/31 | 100% pass |
| `zig-args` | CLI argument parser with verbs, `comptimePrint`, help formatter | 15/15 | 100% pass |
| `zig-clap` | Comptime `@Struct`/`@Tuple` CLI parser, streaming & UTF-8 help | 27/27 | 100% pass |
| `zalgebra` | Vectors, matrices, quaternions, generic containers | 68/70 (70/70 `--interp`) | the bundled `std.math` calls the C library, and macOS's libm does not give the exact values the two `extractEulerAngles` tests expect |
| `zig-datetime` | Calendars, timezones, ISO/RFC formatting, DST | 59/60 | `get-eastern-island-dst-data` expects April first; `getEASSTData` returns the September start first, the rule `get-chile-dst-data` expects of `getCLSTData` |

## Self-hosting Zig 0.15.2 across all five targets (fixed-point validation)

`bootstrap_zig.py` builds the upstream Zig 0.15.2 compiler (zero LLVM, full
`dev = .full` feature set) with `badc -O` across all five `badc` targets
(`macos-aarch64`, `linux-aarch64`, `linux-x64`, `windows-x64`, `windows-arm64`)
using no external C or Zig compiler, then runs Stage 2 -> Stage 3 -> Stage 4 to
verify a bit-for-bit fixed point:

```sh
python3 demos/zig/bootstrap_zig.py
```

Stages:
1. **Stage 0/1**: `badc -O` compiles `stage1/wasm2c.c` -> `zig-wasm2c`,
   translates `stage1/zig1.wasm` into `zig1.c` (240 MB), and builds `zig1`.
2. **Stage 2**: `zig1` emits `compiler_rt` + `zig` C sources for all five
   targets; `badc -O` compiles and links all five standalone executables.
3. **Stage 3**: The `badc`-built Stage 2 host `zig` compiler compiles Zig 0.15.2
   again for all five targets; `badc -O` compiles and links all five Stage 3
   executables.
4. **Stage 4**: The Stage 3 host `zig` compiler compiles Zig 0.15.2 a third time
   for all five targets; `badc -O` compiles and links all five Stage 4
   executables and checks SHA-256 bit-for-bit equality against Stage 3 across
   all 25 artifacts (`compiler_rt.c`, `zig.c`, `compiler_rt.o`, `zig.o`, and
   standalone executable for every target).

Two upstream Zig 0.15.2 C-backend UB bugs are patched idempotently before Stage
2 (`src/codegen/c/Type.zig` lines 2322/2371 calling `orderAgainstZero` on
aggregate sentinels, which hits `unreachable` under both `badc` and Clang
`-fsanitize=unreachable`, and `AlignAs` `packed struct(u12)` leaving 4
uninitialized upper bits in C `uint16_t` when hashed in `free_locals_map`).

Verified fixed-point artifacts (Stage 3 == Stage 4, `-OReleaseSmall -fsingle-threaded`):

| Target | Format | `compiler_rt.c` | `zig.c` | Executable | Stage 3 == Stage 4 |
|---|---|---|---|---|---|
| `macos-aarch64` | Mach-O 64-bit arm64 | 1,076,980 B (`b0684e866d6a`) | 269,249,420 B (`4d8efd95c27d`) | 33,139,056 B (`fb5f85e2d663`) | Bit-identical |
| `linux-aarch64` | ELF 64-bit PIE aarch64 | 1,080,839 B (`b67636ac98e1`) | 269,500,554 B (`4ba829544a3d`) | 36,566,280 B (`3771cec1296e`) | Bit-identical |
| `linux-x64` | ELF 64-bit PIE x86-64 | 1,076,521 B (`8e2632aa3d21`) | 269,493,415 B (`ba5eded13413`) | 42,566,600 B (`962d25615375`) | Bit-identical |
| `windows-x64` | PE32+ console x86-64 | 1,079,208 B (`37e0544ed03d`) | 275,661,019 B (`9eda08c22c61`) | 40,082,511 B (`cb35a9805829`) | Bit-identical |
| `windows-arm64` | PE32+ console AArch64 | 1,078,814 B (`a1c7eaec5f3e`) | 275,707,248 B (`b95126faaff7`) | 32,154,232 B (`b7b174e8cf6c`) | Bit-identical |
