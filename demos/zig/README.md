# Zig library demos

`demos/zig/` compiles and runs the upstream unit test suites of eight pure-Zig
libraries through `badc --zig-test -O --zig-mode=release-safe --verify-ssa`, with
no C intermediate and no `zig` compiler. Each suite runs from its checkout's root,
as `zig build test` runs it.

## Setup and run

```sh
cargo build --release --features "full zig"
python3 demos/zig/setup.py -v
python3 demos/zig/smoke.py -v
```

`setup.py` unpacks each library into `demos/zig/src/` (gitignored) from the
GitHub archive of its pinned commit, mirrored on the vendor-deps release and
checked against its sha256; `bootstrap_zig.py` takes Zig's source the same
way. `smoke.py` compiles each library with these options and fails if a test
`expected/<host>.txt` lists does not pass, or a listed library's test binary
does not exit 0, or when the host has no list; a test that passes and is
not listed is printed as newly passing. `smoke.py --record` writes the host's
list.

## Compiling Zig to WebAssembly

The build above includes both the Zig frontend and the WebAssembly backend.
From the repository root, compile the playground's [N-queens example](https://badc.dev/playground/?engine=wasm#ex=nqueens&l=zig)
without fetching any of the libraries below.

```sh
target/release/badc -O --target=wasm32-wasi playground/examples/nqueens/zig/main.zig -o queens.wasm
```

The resulting WASI Preview 1 command uses the bundled C library to print
the number of solutions for each board size from 1 to 10. The release
binaries with the Zig frontend are `badz` and `badx`. See [WebAssembly and WASI](../../doc/native-compilation.md#webassembly-and-wasi)
for the 64-bit and freestanding targets.

## Libraries tested

| Library | Scope | Native `-O --verify-ssa` | Notes |
|---|---|---|---|
| `uuid-zig` | RFC 9562 UUID v4/v5/v7, SHA-1, parsing, formatting | 18/18 | 100% pass |
| `zig-toml` | Full TOML parser, reflection deserializer, serializer | 81/81 | 100% pass |
| `zig-string` | UTF-8 string manipulation, `std.Io.Writer` drain vtable | 10/10 | 100% pass |
| `zmath` | SIMD `@Vector` linear algebra, matrices, quaternions | 78/78 | 100% pass (`--zig-dep=zmath_options=...`) |
| `mvzr` | Comptime + runtime regular expression engine | 31/31 | 100% pass |
| `zig-args` | CLI argument parser with verbs, `comptimePrint`, help formatter | 15/15 | 100% pass |
| `zig-clap` | Comptime `@Struct`/`@Tuple` CLI parser, streaming & UTF-8 help | 27/27 | 100% pass |
| `zalgebra` | Vectors, matrices, quaternions, generic containers | 68/70 (70/70 `--interp`) | the bundled `std.math` calls the C library, and macOS's libm does not give the exact values the two `extractEulerAngles` tests expect |

## Zig's behavior suite

To run the tests with badc's Zig frontend, point the smoke at an unpacked
Zig 0.17.1 source tree containing both `test/behavior.zig` and `lib/std`.

```sh
python3 demos/zig/smoke.py --behavior /path/to/zig-0.17.1 --compile-timeout 300
```

This compiles `test/behavior.zig` with `badc --zig-test`, the tree's
standard library, and its test runner. A compile error, a failing test, or
an incomplete test report fails the run. After a successful run, `--record`
updates the host's `behavior` entries for source files with passing tests.
The library entries are independent.

On macOS arm64, badc runs all 2,116 tests in Zig 0.17.1's
`test/behavior.zig`. In the default mode, 2,094 pass and 22 skip.
The manifest lists 112 files with passing tests. With `-O --verify-ssa`,
2,092 pass and 24 skip. Two tests of `undefined` require Debug or
ReleaseSafe. Both runs finish with zero failures.

For comparison, the official Zig 0.17.1 compiler on the same host runs
the same 2,116 tests, with 2,083 passes and 33 skips. The 11 additional
passes under badc come from backend-specific skips in `cast.zig`,
`field_parent_ptr.zig`, `switch.zig`, and `var_args.zig`.

## Values of control flow against Zig 0.17.1

`result_location.py` compiles 6270 cases: each construct with branches
(`if`, `switch`, a labeled block, a loop, `catch`, `orelse`, and nestings)
with each arm value in each result position, from a discarded value to a
typed `const`, a returned value, and an argument. It compares whether a
case compiles, its first error, and the values it prints with Zig's
results, which `result_location.json` holds with a list of the cases where
badc is known to differ, now empty. A difference that is not listed fails the
run, and so does a listed case that agrees with Zig; `--update` rewrites the
list.

```sh
python3 demos/zig/result_location.py --badc target/release/badc
```

## Self-hosting Zig 0.15.2 across five native targets (fixed-point validation)

`bootstrap_zig.py` builds the upstream Zig 0.15.2 compiler (zero LLVM, full
`dev = .full` feature set) with `badc -O` across all five native targets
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

Verified fixed-point artifacts (Stage 3 == Stage 4) with badc 0.5.3 and
`-OReleaseSmall -fsingle-threaded`. The executables differ with each version of
badc:

| Target | Format | `compiler_rt.c` | `zig.c` | Executable | Stage 3 == Stage 4 |
|---|---|---|---|---|---|
| `macos-aarch64` | Mach-O 64-bit arm64 | 1,076,980 B (`b0684e866d6a`) | 269,249,420 B (`4d8efd95c27d`) | 33,139,056 B (`fb5f85e2d663`) | Bit-identical |
| `linux-aarch64` | ELF 64-bit PIE aarch64 | 1,080,839 B (`b67636ac98e1`) | 269,500,554 B (`4ba829544a3d`) | 36,566,280 B (`3771cec1296e`) | Bit-identical |
| `linux-x64` | ELF 64-bit PIE x86-64 | 1,076,521 B (`8e2632aa3d21`) | 269,493,415 B (`ba5eded13413`) | 42,566,600 B (`962d25615375`) | Bit-identical |
| `windows-x64` | PE32+ console x86-64 | 1,079,208 B (`37e0544ed03d`) | 275,661,019 B (`9eda08c22c61`) | 40,082,511 B (`cb35a9805829`) | Bit-identical |
| `windows-arm64` | PE32+ console AArch64 | 1,078,814 B (`a1c7eaec5f3e`) | 275,707,248 B (`b95126faaff7`) | 32,154,232 B (`b7b174e8cf6c`) | Bit-identical |


## Zig 0.17.1 through badc: a byte-identical compiler (Linux)

`fixpoint.py` runs Zig 0.17.1's no-LLVM bootstrap twice, from the GitHub
archive of Zig 0.17.1's tagged commit on the vendor-deps release (sha256
checked): once with the system `cc` as the C compiler (the control chain)
and once with badc (the badc chain). The archive differs from the
`zig-0.17.1.tar.xz` source release by the repository's own files and by
the version `bootstrap.c` builds `zig2` with, `0.17.1-bootstrap` rather
than `0.17.1`. A Zig compiler writes its builder's version into the
`.comment` section of what it links, so `fixpoint.py` writes the release's
version into `bootstrap.c`; otherwise stage4 and stage5 differ there. In
each chain, `bootstrap.c` builds `zig1` from `zig1.wasm`, `zig1` emits
`zig2.c` and `compiler_rt.c`, the C compiler builds `zig2`, and `zig2`
builds stage3. Each chain keeps its Zig caches in its own copy of the source,
so neither reuses the other's artifacts.

```sh
cargo build --release --features full
python3 demos/zig/fixpoint.py --report report.json  # or --tarball <archive>
```

It needs Linux with `taskset`, a system `cc`, the archive (downloaded and
checked unless `--tarball` names a copy), about 11 GB of
memory, and about an hour; the measured run below left 5.7 GB in its work
directory, `demos/zig/build_fixpoint` unless `--work` names another. No
gate or smoke run starts it; `.github/workflows/zig-fixpoint.yml` runs it
on a GitHub runner on demand. `--report` writes each step's exit status
and time and each build's size and sha256 as JSON.

The comparison builds then run one at a time in the control chain's copy,
each with the same paths: `ZIG_LIB_DIR`, a cache directory emptied before
the build, and an install prefix renamed after it. Each runs under
`taskset -c 0`: the compiler sizes its thread pool by the CPUs it may run
on, and with several threads the order in which they finish reaches the
output, so two builds from the same compiler and paths differ.

| Build | Built by |
|---|---|
| `control-stage4` | the control chain's stage3 |
| `badc-stage4` | the badc chain's stage3 |
| `badc-stage5` | `badc-stage4` |

The script exits 0 when the three are identical. `badc` compiles every C
file of its chain; the system `cc` links `zig2`, as badc's own link leaves
`ptrace` undefined.

Measured on Linux x86-64 (12 CPUs, gcc 16.2.1) with badc 0.6.0, one run of
`fixpoint.py` took 58:27, and its largest process peaked at 10.7 GB
resident:

| Step | Control chain | badc chain |
|---|---|---|
| `./bootstrap` | 486 s | 425 s |
| `zig2` | 22,441,064 bytes | 38,544,328 bytes |
| `zig2 build`, stage3 | 112 s | 180 s |

| Build | Time, one CPU | Bytes | sha256 |
|---|---|---|---|
| `control-stage4` | 765 s | 547,677,506 | `0016abd4e59d74e10935f6d6e187336916d1c321b4f209258789390a1c4dff8e` |
| `badc-stage4` | 764 s | 547,677,506 | `0016abd4e59d74e10935f6d6e187336916d1c321b4f209258789390a1c4dff8e` |
| `badc-stage5` | 765 s | 547,677,506 | `0016abd4e59d74e10935f6d6e187336916d1c321b4f209258789390a1c4dff8e` |

With the default thread count and the same paths, two builds of stage4
from the control chain's stage3 took 9:09 and 9:08 and differ (548,025,666
and 548,021,570 bytes).

## Zig 0.17.1 built from its Zig sources by badc

badc's Zig frontend compiles the Zig 0.17.1 compiler from `src/main.zig`
of the source release, with the `config.zig` that `bootstrap.c` writes (no
LLVM, `dev = .core`) and the stack size Zig's `build.zig` gives the
compiler:

```sh
cargo build --release --features "full zig"
badc -g --zig-std=lib/std --zig-dep=build_options=config.zig \
  --zig-mode=release-small src/main.zig -o zig-fe -lc \
  -L"$SDK/usr/lib" -lSystem -Wl,-stack_size,0x2e00000
```

A release `--zig-mode` implies `-O`. Measured on macOS arm64 (Apple M1
Ultra, 64 GB, Apple clang 21.0.0) with badc 0.6.0, the build took 84 s,
peaked at 7.8 GB resident, and reported no errors; with `-O0` it takes 51 s
and 4.7 GB, and the compiler it builds runs 5.3x slower. `zig-fe` emits
`hello.zig` as C in 1.4 s of user time, the official Zig 0.17.1 in 0.6 s.
Run with `-ofmt=c -j1`, the two emit byte-identical C for:

| Input | Command |
|---|---|
| `hello.zig` | `build-exe hello.zig -ofmt=c` |
| `test/behavior.zig` | `test test/behavior.zig -ofmt=c --test-no-exec` |
| `zig2.c`, as `bootstrap.c` builds it | `build-exe -ofmt=c -lc -OReleaseSmall --name zig2 -target x86_64-linux --dep build_options -Mroot=src/main.zig -Mbuild_options=config.zig` |

Compiled with `cc -std=c11 -I lib` and linked with `lib/compiler_rt.zig`
emitted as C, the behavior tests report 2083 passed, 33 skipped, and 0
failed.

On Linux this builds a `zig-fe` that `fixpoint.py --zig-fe zig-fe` puts
in place of the badc chain's stage3:

```sh
badc --zig-std=lib/std --zig-dep=build_options=config.zig \
  --zig-mode=release-small src/main.zig -o zig-fe --sysroot=/ -lc
```

The script then requires `control-stage4` and `badc-stage5` to be
identical and reports `badc-stage4` without counting it. Zig names its
`builtin` module's cache directory by a hash that covers the address of
the target's CPU model, so a compiler with another data layout writes
another name into `.debug_line_str`; `badc-stage4`'s builder is such a
compiler, while `badc-stage5`'s has Zig's own layout.
