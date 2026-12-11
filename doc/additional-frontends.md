# Additional frontends

Besides C, badc compiles Modula-2, Hare, C3 and Fortran 90. Each frontend
lowers its language straight onto badc's SSA IR (`Program`), with no C
intermediate, so a program in any of them takes the same path as a C program:
the optimizer (`-O`, `--verify-ssa`), the interpreter (`--interp`), the JIT
(`--jit`), the assembler and linker, `-g` debug information, and the five native
targets (`linux-x64`, `linux-aarch64`, `macos-aarch64`, `windows-x64`,
`windows-aarch64`).

Each frontend is an opt-in Cargo feature that is part of neither `default` nor
`full`. Without it, its source files are unrecognized inputs and its options
unknown. A release ships two binaries per target: `badc` (`full`) and `badc-x`
(`full modula2 hare c3`). Each also builds as a library under `--no-default-features`
(`no_std + alloc`).

| | Modula-2 | Hare | C3 | Fortran |
|---|---|---|---|---|
| Feature | `modula2` | `hare` | `c3` | `fortran` |
| Language | ISO/IEC 10514-1 (default), PIM3/PIM4, and gm2's extensions to either | Hare 0.26.3 | C3, checked against the c3c tree of 2026-11-30 | ISO Fortran 90, F77 fixed-form, and F2003/F2008 subsets |
| Sources | `.mod` `.m2` `.mi`, definition modules `.def` `.md` | `.ha` | `.c3` `.c3i` | `.f90` `.f95` `.f03` `.f08` `.f` `.for` `.f77` `.ftn` (uppercase runs CPP) |
| Selected by | the extension, or `-x modula2` / `-x modula2-pim` | the extension, `--hare`, or invocation as `harec` | the extension, or `-x c3` / `-x c3i` | the extension, or `-x fortran` / `-x f90` / `-x f77` |
| Library | 58 bundled ISO and PIM modules, loaded on demand | Hare's own standard library, found through `-L` or `HAREPATH` | a bundled `std::*` subset, or c3c's `lib/std` through `--c3-stdlib` | intrinsic modules (`ISO_FORTRAN_ENV`, `ISO_C_BINDING`, `IEEE_ARITHMETIC`) + `libc`/`libm` |
| Reference | [src/m2/README.md](../src/m2/README.md) | [src/hare/README.md](../src/hare/README.md) | [src/c3/README.md](../src/c3/README.md) | [src/fortran/README.md](../src/fortran/README.md) |

## Building

```sh
cargo build --release --features "full modula2 hare c3 fortran"
```

A library user names the features it needs, as in
`badc = { version = "0.5.2", features = ["full", "modula2"] }`.

## Running

The driver picks the frontend per input file, so the usual options apply:

```sh
badc -O hello.mod -o hello && ./hello          # native executable
badc --jit hello.c3                            # run in the host JIT
badc --interp hello.ha                         # run in the interpreter
badc -O --target=windows-x64 hello.mod -o hello.exe
```

The [playground](https://badc.dev/playground/) compiles, runs and links the
three in the browser, with the libraries the frontends bundle.

Each frontend adds options of its own:

* Modula-2: `--m2-dialect=iso|pim|gm2-iso|gm2-pim` selects the dialect,
  `--m2-checks` / `--m2-no-checks` turns the runtime checks on (the default)
  or off, and `--m2-no-stdlib` drops the bundled library. A failed check
  reports through the C library, or traps in a `--freestanding`, driver,
  native or EFI image, which has none.
* Hare: `badc --hare build`, `run` and `test` build a program as `hare build`,
  `run` and `test` do, resolving its modules from `-L` directories and
  `HAREPATH` under build tags (`-T`); `badc --hare` alone is a
  `harec`-compatible single-module compiler that writes an object and the
  module's typedefs (`.td`).
* C3: `--c3-test` synthesizes a runner for the `@test` functions,
  `--c3-project` and `--c3-target` build a target of a `project.json`, and
  `--c3-lib` attaches a `.c3l` library.
* Fortran: `-ffree-form` / `-ffixed-form` / `--fortran-form=free|fixed`
  select source form, `-ffixed-line-length-<N|none>` sets fixed-form line
  width, `-fdefault-real-8` / `-fdefault-integer-8` promote default kinds
  (`-fdefault-double-8` keeps `DOUBLE PRECISION` at 8 bytes), `-fimplicit-none`
  disables implicit typing, `-cpp` / `-nocpp` control preprocessing, and
  `-J <dir>` / `-I <dir>` set `.mod` output and search paths.

## Mixing with C

Modula-2, C3 and Fortran sources share a command line with C sources, objects
and libraries, and call and are called from C under the target's C ABI:

```sh
badc -O helper.c CBridge.def Main.mod -o app   # Modula-2 calls C
badc -O c_main.c M2Lib.def M2Lib.mod -o app    # C calls Modula-2
badc -O --verify-ssa app.c3 helper.c -o app
badc -O driver.c lib.f90 -o app                # C calls Fortran (gfortran ABI / BIND(C))
```

A Modula-2 `DEFINITION MODULE FOR "C"` or `FOREIGN MODULE` declares C
functions, and a procedure declared `PROCEDURE ["C"]` takes its identifier as
its C name; a C3 function binds to C through `extern` and `@cname`. A C3
`@link` attribute and a Modula-2 `<* LINK "name" *>` pragma request libraries,
which resolve as `-l` does. Hare modules compile to relocatable objects
(`badc -c mod.ha -o mod.o`) that badc's linker links.

## What is checked

Each frontend has its unit tests
(`cargo test --features "full modula2 hare c3 fortran" --lib -- m2:: hare:: c3:: fortran::`)
and CLI tests (`tests/cli_modula2.rs`, `tests/cli_hare_smoke.rs`,
`tests/cli_c3.rs`, `tests/cli_fortran.rs`), and a demo that runs a body of
upstream code through it and fails when a count drops below its floor:

* [demos/modula2](../demos/modula2/): gcc 14.2.0's gm2 testsuite, its PIM and
  ISO libraries (`gm2-libs`, `gm2-libs-iso`), and the Amsterdam Compiler Kit's
  Modula-2 library and test programs.
* [demos/hare](../demos/hare/): `harec` and QBE built by badc from C, harec's
  tests and the `hare` driver compiled by `badc --hare`, and the standard
  library's tests run through `badc --hare test`.
* [demos/c3](../demos/c3/): c3c's `test/test_suite` (each file accepted or
  refused as the suite expects), its `test/unit` tests, and the hosted
  `lib/std` modules.
* [demos/fortran](../demos/fortran/): Reference BLAS (169 files + all 12 Netlib
  test suites), Reference LAPACK core (80 files + 6 linear-algebra drivers and
  mixed C interop), MINPACK (library + all 5 examples and 6 test suites),
  FFTPACK (59 files including F2008 submodules), and QUADPACK (double and
  single precision libraries and 82-case test suites).

CI's `frontends` job builds with all three features on Linux, macOS and
Windows and runs the unit and CLI tests there, the Modula-2 demo on all three,
the Hare demo on Linux, and the C3 demos on Linux and macOS. The pre-push gate
runs the same on the local boxes. The demos fetch the upstream sources from
the vendor-deps mirror.

## Limits

* Modula-2: generic modules and the object-oriented extensions (ISO/IEC
  10514-2 and 10514-3) are not implemented; `IOTRANSFER` and `LISTEN` are
  cooperative; a few gm2 extensions are missing.
* Hare: Hare's standard library targets Linux, so a program that uses it
  targets Linux, natively or cross-compiled; a standalone Hare program runs on
  all five targets.
* C3: on Windows, a program that imports `lib/std` does not link yet; on
  macOS, such a program stops under `--interp` and `--jit`.
* Fortran: object-oriented F2003 (`CLASS`, `EXTENDS`, type-bound procedures),
  coarrays, `NAMELIST` I/O, quad-precision `REAL(16)`, and per-line `-g` DWARF
  tables are not implemented.

Each README lists its frontend's limits in full.
