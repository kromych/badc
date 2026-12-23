# c3 demo

Builds the [C3](https://c3-lang.org/) compiler (`c3c` 0.8.7, commit
`90de6bba`) in its no-LLVM C-backend configuration with
badc and runs its compiler self-tests and C3 standard-library/language unit
suite through a full `badc -> c3c -> badc` pipeline.

`c3c` with `-DLLVM_AVAILABLE=0` is 107 C11 translation units (104 compiler
and utility sources plus bundled `miniz` and `xz-embedded`), zero C++, zero
LLVM/LLD. It exercises badc on a modern systems compiler: virtual-memory
arenas, 128-bit integer arithmetic, recursive-descent parsing, generics and
compile-time evaluation, multi-target ABI lowering, and C code generation.

## Run

```sh
cargo build --release --features full          # build badc
python3 demos/c3/setup.py                      # fetch the pinned c3c source
python3 demos/c3/smoke.py                      # build with badc + test
cargo build --release --features "full c3"     # badc with its C3 frontend
python3 demos/c3/frontend_smoke.py             # the C3 frontend over the suites
```

## How it builds (no CMake, no host cc)

`smoke.py` generates the three build-time headers (`git_hash.h`,
`docs_template.h`, `c_runtime_header.h`) in Python, compiles the 107
canonical translation units directly with `badc -c`, and self-links `c3c`
with badc's own linker. On POSIX targets it passes `-fgnuc-version=7.0.0`
so `PACK(...)` expands to `__attribute__((__packed__))`; on Windows targets
it passes `--msvc` so `c3c` builds against its native Win32 UTF-16 `wmain`
and file-I/O paths (plus `--stack=8388608`).

## What the smoke checks

For both `-O0` and `-O --verify-ssa`, `smoke.py`:

1. Compiles all 107 `c3c` translation units and self-links `c3c`.
2. Verifies `c3c --version` and runs `c3c utest` (upstream compiler internal
   tests for `i128`, arenas, JSON, and strings).
3. Runs `c3c compile-only --testing --no-obj --backend=c` over the non-network upstream
   `test/unit/` corpus (~360 C3 sources emitting ~440-455 C files) and
   asserts byte-for-byte parity between the `-O0` and `-O` `c3c` builds
   across every emitted `.c` and `.h` file (normalizing only the single
   compile-time `$$TIME` literal in `std.math.random.c`).
4. Compiles every emitted C unit test file with badc (`-O0` in the `-O0`
   lane, `-O --verify-ssa` in the `-O` lane), self-links the C3 test runner
   against host system libraries, and executes all ~2,100+ upstream C3 unit
   tests with zero failures.
5. Compiles, links, and runs a standalone C3 `main()` program exercising
   generics, `List`, `quicksort`, `int128`, and `std::math::exp10` through
   the same `badc -> c3c -> badc` pipeline.

## Measured results

All five targets build `c3c` cleanly without patching upstream sources, pass
`c3c utest`, emit byte-identical C across `-O0` and `-O --verify-ssa`, and pass
every non-network C3 standard-library/language unit test:

| Target | `c3c` build (`-O0` / `-O`) | Emitted C parity | Unit tests (`-O0` / `-O`) |
| --- | --- | --- | --- |
| macOS aarch64 | 0.8s / 2.3s | 448/448 identical | 2,170/2,170 (25.4s / 6.2s) |
| Linux x64 | 0.9s / 3.6s | 448/448 identical | 2,163/2,163 (20.3s / 3.0s) |
| Linux aarch64 | 0.6s / 2.5s | 446/446 identical | 2,158/2,158 (20.8s / 3.6s) |
| Windows x64 | 1.8s / 4.4s | 444/444 identical | 2,149/2,149 (20.2s / 4.3s) |
| Windows arm64 | 2.8s / 7.9s | 442/442 identical | 2,127/2,127 (34.0s / 5.0s) |

## badc's C3 frontend over the same tree

`frontend_smoke.py` runs badc's own C3 frontend (the `c3` feature) over the
pinned tree: every `test/test_suite` file checked with `-fsyntax-only` (one
without `#error` directives must be accepted, one with them refused), each
`test/unit` directory built with `--c3-test` and run, and every hosted
`lib/std` module imported, built and linked, all with `--c3-stdlib lib/std`.
Each file, directory, test and module has a verdict, compared with
`expected/<host>.txt`, the sorted keys of those that pass on the host:
`suite <file>`, `suite-lines <file>` (refused at every expected line), `unit
<directory>`, `unit-test <directory> <test>` and `std <module>`. A listed key
that does not pass, or a test file that crashes badc, fails it, as does a badc
without the `c3` feature or an archive that cannot be fetched; a key that
passes and is not listed is printed as newly passing, and a host kind
without a list fails it. `python3 demos/c3/frontend_smoke.py --record`
writes the host's list.

| Host | Accepted | Refused (at every line) | `test/unit` | `lib/std` | Wall |
| --- | --- | --- | --- | --- | --- |
| macOS aarch64 | 1,044/1,045 | 739/745 (618) | 21/21 dirs, 2,226 tests | 160/160 | 170s |
| Linux x64 | 1,044/1,045 | 739/745 (618) | 21/21 dirs, 2,214 tests | 160/160 | 572s |
| Linux aarch64 | 1,044/1,045 | 739/745 (618) | 21/21 dirs, 2,214 tests | 160/160 | 265s |
| Windows x64 | 1,044/1,045 | 739/745 (618) | 21/21 dirs, 2,200 tests | 160/160 | 542s |
| Windows arm64 | 1,044/1,045 | 739/745 (618) | 21/21 dirs, 2,183 tests | 160/160 | 752s |

`test_suite` targets badc has no backend for keep their architecture
(macos-x64 is checked as linux-x64); riscv, wasm and 32-bit x86 files are
skipped.

`extern_names.py --c3c <c3c>` records the external names and `cname`
strings c3c gives a table of declarations in
`tests/fixtures/c3/extern_names.txt`, which badc's tests check without c3c.

## Requirements

`python3` and badc. No CMake, no `make`, no LLVM, no host C compiler.
