# Languages

Besides C, badc compiles Modula-2, Hare, C3, Zig, Fortran and Rust. Each frontend
lowers its language straight onto badc's SSA IR (`Program`), with no C
intermediate, so a program in any of them takes the same path as a C program:
the optimizer (`-O`, `--verify-ssa`), the interpreter (`--interp`), the JIT
(`--jit`), the assembler and linker, `-g` debug information, the five native
targets (`linux-x64`, `linux-aarch64`, `macos-aarch64`, `windows-x64`,
`windows-aarch64`), [those of CorgOS and UEFI](./native-compilation.md), and the
WebAssembly targets (`wasm32`, `wasm32-wasi`, `wasm64`, `wasm64-wasi`). `--jit`
runs no WebAssembly target, and `--interp` runs none of `wasm32` and
`wasm32-wasi`.

Each frontend is an opt-in Cargo feature that is part of neither `default` nor
`full`. The release drivers select their frontends at build time. Renaming a
driver leaves its languages unchanged. A driver given a file it cannot
compile names the driver that supports it. Each frontend but Rust also builds
as a library under `--no-default-features` (`no_std + alloc`).

| Driver | Languages | Cargo features |
| --- | --- | --- |
| `badc` | C | `full` |
| `badz` | C and Zig | `full zig` |
| `badh` | C and Hare | `full hare` |
| `badf` | C and Fortran | `full fortran` |
| `badc3` | C and C3 | `full c3` |
| `badm2` | C and Modula-2 | `full modula2` |
| `badr` | C and Rust | `full rust` |
| `badx` | All seven | `full modula2 hare c3 zig fortran rust` |

| | Modula-2 | Hare | C3 | Zig | Fortran | Rust |
|---|---|---|---|---|---|---|
| Feature | `modula2` | `hare` | `c3` | `zig` | `fortran` | `rust` |
| Language | ISO/IEC 10514-1 (default), PIM3/PIM4, and gm2's extensions to either | Hare 0.26.3 | C3, checked against the c3c tree of 2026-11-30 | Zig 0.17.1 | Fortran 90, FORTRAN 77 fixed form, and parts of Fortran 2003 and 2008 | Rust, by the Reference; the behavior of rustc 1.100 where that is silent |
| Sources | `.mod` `.m2` `.mi`, definition modules `.def` `.md` | `.ha` | `.c3` `.c3i` | `.zig` | `.f90` `.f95` `.f03` `.f08` `.f` `.for` `.f77` `.ftn`; the uppercase extensions are preprocessed | `.rs` |
| Selected by | the extension, or `-x modula2` / `-x modula2-pim` | the extension, `--hare`, or invocation as `harec` | the extension, or `-x c3` / `-x c3i` | the extension, or `-x zig` | the extension, or `-x fortran` / `-x f90` / `-x f77` | the extension, or `-x rust` |
| Library | 58 bundled ISO and PIM modules, loaded on demand | Hare's own standard library, found through `-L` or `HAREPATH` | a bundled `std::*` subset, or c3c's `lib/std` through `--c3-stdlib` | a bundled `std` subset and a `builtin` generated for the target, or a `std` tree through `--zig-std` | the intrinsic modules `ISO_FORTRAN_ENV`, `ISO_C_BINDING` and `IEEE_ARITHMETIC`; I/O and intrinsics lower onto the C library | bundled `core`, `alloc` and `std` |
| Reference | [src/m2/README.md](../src/m2/README.md) | [src/hare/README.md](../src/hare/README.md) | [src/c3/README.md](../src/c3/README.md) | [src/zig/README.md](../src/zig/README.md) | [src/fortran/README.md](../src/fortran/README.md) | [src/rust/README.md](../src/rust/README.md) |

## Building

```sh
cargo build --release --features "full modula2 hare c3 zig fortran rust"
```

A library user names the features it needs, as in
`badc = { version = "0.7.1", features = ["full", "modula2"] }`.

## Running

The driver picks the frontend per input file, so the usual options apply, as here to
the programs in the root of the repository:

```sh
badc -O hello.mod -o hello && ./hello          # native executable
badc --jit hello.c3                            # run in the host JIT
badc --interp hello.ha                         # run in the interpreter
badc -O --target=windows-x64 hello.mod -o hello.exe
badc -O --target=wasm32-wasi hello.zig -o hello.wasm
```

The [playground](https://badc.dev/playground/) compiles, runs and links them
in the browser, with the libraries the frontends bundle.

Each frontend adds options of its own:

* Modula-2: `--m2-dialect=iso|pim|gm2-iso|gm2-pim` selects the dialect,
  `--m2-checks` / `--m2-no-checks` turns the runtime checks on (the default)
  or off, and `--m2-no-stdlib` drops the bundled library. A failed check
  reports through the C library, or traps in a `--freestanding`, driver,
  native or EFI image, which has none.
* Hare: `badc --hare build`, `run` and `test` build a program as `hare build`,
  `run` and `test` do, resolving its modules from `-L` directories and
  `HAREPATH` under build tags (`-T`); `badc --hare` alone is a
  `harec`-compatible single-module compiler, which links an executable, or
  with `-c` writes an object and, with `-t`, the module's typedefs (`.td`).
* C3: `--c3-test` synthesizes a runner for the `@test` functions,
  `--c3-project` and `--c3-target` build a target of a `project.json`, and
  `--c3-lib` attaches a `.c3l` library.
* Zig: `--zig-test` builds a runner for the `test` declarations, which
  `--zig-test-filter` selects by name, `--zig-dep=<name>=<path>` binds
  `@import("<name>")` in the root module or in the last
  `--zig-module=<name>=<path>`, as each Zig module has its own imports,
  and a `.h` `<path>` binds the C header's translation, which
  `--zig-translate-c` prints; `--zig-std=<dir>` replaces the bundled `std`,
  `--zig-no-stdlib` leaves it out, and `--zig-mode` sets the build mode
  `@import("builtin").mode` reports; a release mode implies `-O` unless an
  `-O` option names the level.
* Fortran: `-ffree-form`, `-ffixed-form` and `--fortran-form=free|fixed`
  override the source form, `-ffixed-line-length-<N|none>` sets the
  fixed-form line width, `-fdefault-real-8` and `-fdefault-integer-8` widen
  the default kinds (`-fdefault-double-8` keeps `DOUBLE PRECISION` at 8
  bytes), `-fimplicit-none` turns implicit typing off, `-cpp` / `-nocpp`
  turn the preprocessor on or off, and `-J <dir>` / `-I <dir>` set where
  `.mod` files are written and searched.
* Rust: `--extern <name>=<file>` names another crate by the file of its root, and
  `--extern-crate-name`, `--extern-edition`, `--extern-cfg`, `--extern-env`, and
  `--extern-deps` what a build tool says of it. `--extern-link` names a native library that is
  linked if the program uses the crate, and `--extern-search` a folder where the libraries of that
  crate are. `--edition` and `--cfg` are for the crate itself; the
  target features and `--rust-panic` are for all crates.
  A program for Linux is linked with `--gc-sections`, as by rustc; `--no-gc-sections` keeps what
  nothing reaches.
  `--rust-test` builds a runner for the `#[test]` functions,
  `--rust-panic=<unwind|abort>` says what a panic does, and
  `--rust-debug-assertions` and `--rust-no-debug-assertions` set
  `debug_assertions` with the overflow checks, which `-O` turns off.
  `--rust-no-checks` leaves out the checks of bounds and divisions.
  `-c` and `-S` compile a crate without `main` as a library, whose object has the `pub`
  functions that other crates can use.
  `RUST_BACKTRACE=1` in the environment of a program has a panic show the calls that led to
  it, with their files and lines if the program was compiled with `-g`.

## Mixing with C

Modula-2, C3, Zig, Fortran and Rust sources share a command line with C sources,
objects and libraries, and call and are called from C under the target's C
ABI:

```sh
badc -O helper.c CBridge.def Main.mod -o app   # Modula-2 calls C
badc -O c_main.c M2Lib.def M2Lib.mod -o app    # C calls Modula-2
badc -O --verify-ssa app.c3 helper.c -o app
badc -O --verify-ssa app.zig helper.c -o app
badc -O driver.c lib.f90 -o app                # C calls Fortran
badc -O main.rs helper.c -o app                # Rust calls C, or C calls Rust
```

A Modula-2 `DEFINITION MODULE FOR "C"` or `FOREIGN MODULE` declares C
functions, and a procedure declared `PROCEDURE ["C"]` takes its identifier as
its C name; a C3 function binds to C through `extern` and `@cname`. A C3
`@link` attribute and a Modula-2 `<* LINK "name" *>` pragma request libraries,
which resolve as `-l` does. Hare modules compile to relocatable objects
(`badc -c mod.ha -o mod.o`) that badc's linker links.

A C library function that a Modula-2, C3, Zig, Fortran or Rust program declares,
or that the frontend calls for it, binds as in a C program that declares it
without including its header (C17 7.1.4p2): to the library and symbol the
bundled headers bind it to for the target, which
`src/badc_codegen/bindings/<target>.txt` records and `badc --dump-c-library` prints. A
name the headers bind to no part of the C library is an external reference,
which the link resolves from badc's own C library where it defines the
function: on Windows, the C99 `printf` family and `fflush` and `fclose`.

## What is checked

The frontend unit tests include shared debugger and WebAssembly checks.

```sh
cargo test --features "full modula2 hare c3 zig fortran rust" --lib -- \
    m2:: hare:: c3:: zig:: fortran:: rust:: c5::tests::vm_debugger c5::tests::wasm::frontends_
```

The CLI tests cover each language (`tests/cli_modula2.rs`,
`tests/cli_hare_smoke.rs`, `tests/cli_c3.rs`, `tests/cli_zig.rs`,
`tests/cli_fortran.rs`, `tests/cli_rust.rs`, and `tests/rust_programs.rs`) and the WebAssembly targets
(`tests/cli_wasm_frontends.rs`). `tests/cli_hello.rs` runs the small programs in the root
of the repository in every way. Each frontend also runs upstream code.
The Modula-2, Hare, C3, Zig, and Rust demos check the expected results in
`demos/<language>/expected/<host>.txt`. The Fortran demo expects every
test to pass.

* [demos/modula2](../demos/modula2/): gcc 14.2.0's gm2 testsuite, its PIM and
  ISO libraries (`gm2-libs`, `gm2-libs-iso`), and the Amsterdam Compiler Kit's
  Modula-2 library and test programs.
* [demos/hare](../demos/hare/): `harec` and QBE built by badc from C, harec's
  tests and the `hare` driver compiled by `badc --hare`, and the standard
  library's tests run through `badc --hare test`.
* [demos/c3](../demos/c3/): c3c's `test/test_suite` (each file accepted or
  refused as the suite expects), its `test/unit` tests, and the hosted
  `lib/std` modules.
* [demos/zig](../demos/zig/): the test suites of eight pure-Zig libraries
  (`uuid-zig`, `zig-toml`, `zig-string`, `zmath`, `mvzr`, `zig-args`,
  `zig-clap`, `zalgebra`) under
  `badc --zig-test -O --zig-mode=release-safe --verify-ssa`.
* [demos/ghostty](../demos/ghostty/): the terminal core of Ghostty 1.4.0 with its
  unit tests, in Zig and C.
* [demos/fortran](../demos/fortran/): Reference BLAS with the Netlib BLAS
  tests, a part of Reference LAPACK with its drivers and a C caller, MINPACK,
  FFTPACK and QUADPACK with their examples and tests, built into archives
  with `badc --ar` under `-O --verify-ssa`.
* [demos/rust](../demos/rust/): a program over 25 popular crates, compiled at `-O0`
  and `-O`, and the test suites of eleven crates.

CI's `frontends` job builds with all six features on Linux, macOS and
Windows and runs the unit and CLI tests there, the Modula-2 demo on all three,
the Hare demo on Linux, and the C3 demos on Linux and macOS. The job `Rust frontend`
runs the tests and the demo of Rust on all three. The pre-push gate
runs the same on the local boxes, and the Hare, Zig and Fortran demos on every
lane.
All these demos fetch the upstream sources from the vendor-deps mirror.

For Rust, `tests/rust/<topic>.txt` holds programs with the output or the errors that
rustc gives them. [`scripts/rust_fixpoint.py`](../scripts/rust_fixpoint.py) builds badc
with its own Rust frontend until two stages are the same bytes, and runs badc's tests
compiled that way with `--tests`.

## Limits

* Modula-2: generic modules and the object-oriented extensions (ISO/IEC
  10514-2 and 10514-3) are not implemented; `IOTRANSFER` and `LISTEN` are
  cooperative; a few gm2 extensions are missing.
* Hare: upstream's standard library targets Linux and the BSDs; a program
  that uses it targets macOS and Windows with the ports in
  `demos/hare/patches` applied, where Windows leaves out `unix::passwd`,
  `unix::signal` and `wordexp` and `net::unix` passes no descriptors; a
  standalone Hare program runs on all five native targets and the
  WebAssembly targets.
* C3: on Windows, a program that imports `lib/std` does not link yet; on
  macOS, such a program stops under `--interp` and `--jit`.
* Zig: the bundled `std` is a subset.
* Fortran: the object-oriented features of Fortran 2003 (`EXTENDS`, `CLASS`,
  type-bound procedures), parameterized derived types and coarrays are not
  implemented; `REAL(16)` and `INTEGER(16)` are not supported.
* Rust: few of the lints, and only some of the unstable features. For WebAssembly, a
  panic ends the program, and `std` has no threads, processes, and sockets.

Each README lists its frontend's limits in full.
