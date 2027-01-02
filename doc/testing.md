# Testing

This page covers the test suites, the fixtures and snapshots, coverage,
fuzzing, the benchmarks, CI, and the checks to run before a push.

## Contents

* [Running the tests](#running-the-tests)
* [Suites](#suites)
* [Fixtures worth reading](#fixtures-worth-reading)
* [Snapshots](#snapshots)
* [Coverage](#coverage)
* [Fuzzing](#fuzzing)
  * [csmith](#csmith)
  * [Generated shapes](#generated-shapes)
  * [Reducing a case](#reducing-a-case)
  * [Assembler encodings](#assembler-encodings)
* [Benchmarks](#benchmarks)
  * [Building the compiler crates](#building-the-compiler-crates)
* [CI](#ci)
* [Before a push](#before-a-push)
  * [Git hooks](#git-hooks)
  * [The local gate](#the-local-gate)

## Running the tests

Rustup selects the compiler, Clippy, and rustfmt from
[`rust-toolchain.toml`](../rust-toolchain.toml) in a checkout. CI and release
jobs read the same file. Use `rustup show active-toolchain` to check for
a local override. The published crate omits the checkout's test fixtures,
reference measurements, and unit test sources.

The root package runs the unit tests for all three crates. It includes the
lower modules in its test harness so tests can inspect internal state while
compiling real source programs. The command-line tests link the same three
crates as a release driver. Run `python3 scripts/backend_layers.py` to check
each lower crate independently, with and without the full set of backends.

Use `cargo package --workspace --locked --all-features` to verify all three
release archives together, including dependencies at versions that have not
yet been published. Each compressed archive must fit within 10 MiB.
Update the three package versions and exact dependency requirements together.
Publish `badc_codegen` first, then `badc_backend`, then `badc`.

```sh
cargo test --features full
```

`--features full` builds the driver and includes the native and WebAssembly
backend tests. With the default features, `cargo test` skips the suites that
need the driver, linker, or image writers.

The [other languages](languages.md) have their own features. These commands
test the Zig driver, the Rust programs with their expected output, and the
WebAssembly output of the opt-in frontends.

```sh
cargo test --features "full zig" --test cli_zig
cargo test --release --features "full rust" --test rust_programs
cargo test --features "full modula2 hare c3 zig fortran rust" --test cli_wasm_frontends
```

[`scripts/frontend_checks.py`](../scripts/frontend_checks.py) runs the
same frontend suites in a checkout, on the validation hosts, and in the
workflows. `unit` selects the frontend, debugger, and WebAssembly library
tests. `cli` selects the integration tests. Both use the release profile.
The debug variants use the same test selections with assertions enabled.
`--group rust` and `--group others` select the tests of the Rust frontend and
those of all others.

```sh
python3 scripts/frontend_checks.py unit
python3 scripts/frontend_checks.py cli
python3 scripts/frontend_checks.py debug-unit
python3 scripts/frontend_checks.py debug-cli
```

The WebAssembly tests compile and link even without Node.js. They use Node.js
to run freestanding modules and WASI commands when the engine supports them.

`python3 scripts/cargo_test.py --features full` runs the `full` suites and also
fails a test binary that exits 0 before reporting every test it announced,
which `cargo test` lets pass. A test still running 30 minutes after libtest
names it as slow stops the run's process group and fails it, naming the test.
CI and the local gate run the tests this way.

A release build, `cargo test --release --features full`, runs the tests that a
debug build compiles and ignores as too slow there: calls with large
stack-argument areas, and the checks that the cost of a compilation grows
linearly with the size of its input. A debug build
checks the `debug_assert!` invariants and the register allocation of every
function it compiles (`check_allocation`), which a release build skips, so run
both. A release build with the `codegen_test` feature runs the allocation check
under `BADC_VERIFY_ALLOC=1`.

The fixture suites build and run their fixtures on one pool of worker threads
shared by every suite running at the same time. The pool has half as many
threads as the host has cores, at least min(cores, 4) and at most 8.
`BADC_TEST_JOBS=N` sets the size, for hosts with little memory per core.

The tests that run Windows images under Wine on Linux or macOS run only with
`BADC_RUN_WINE=1`. CI does not set it; its Windows runners run the images
directly.

## Suites

Unit tests sit beside the code, in `tests.rs` modules and `#[cfg(test)]`
blocks, and in `src/c5/tests/`, one module per subject. The main modules:

| module | what it checks |
|---|---|
| `lexer`, `parser` | tokens; the diagnostics for malformed source |
| `types` | type checking, diagnostic levels and diagnostic pragmas |
| `programs` | fixtures from `tests/fixtures/c/` run in the interpreter with pointer tracking on, checked by exit code |
| `intrinsics` | `argv`, environment variables and writes to the standard streams, in the interpreter |
| `pointer_tracking` | the interpreter's allocation checks |
| `native`, `native_elf`, `native_elf_x64`, `native_pe_x64`, `native_pe_arm64` | fixtures compiled for one target, run at `-O0` and at `-O`, and at both again the way an outsized function compiles -- values and phis spilled ahead of the register coloring, stack slots colored by spans (`fixture_parity_with_values_crowded_out`) -- checked by exit code |
| `jit` | the same fixtures through the in-process JIT |
| `linker`, `relocatable` | linking objects, and merging them with `-r` |
| `reloc_golden` | the bytes and relocations of each fixture's object, pinned by digest |
| `dwarf` | debug information, read back with `lldb` |
| `deferred` | the `deferred_*.c` fixtures, for behavior not yet right; those that fail are marked `#[ignore]`, and `cargo test -- --ignored` runs them |

A backend module runs only where its images can run: `native` and `dwarf` on
macOS, `native_elf` on Linux ARM64, `native_elf_x64` on Linux x86-64,
`native_pe_x64` on Windows x64, `native_pe_arm64` on Windows ARM64, and `jit`
on Linux, macOS ARM64, and Windows x64 and ARM64, where it runs the PE tables
less the fixtures `src/c5/tests/jit.rs` lists. The two PE modules also run under Wine with
`BADC_RUN_WINE=1`. The expected exit codes are in
`src/c5/tests/fixture_manifest.rs`, one row a fixture, which
`tests/cli_fixture_smoke.rs` includes as well; each was measured from gcc and
clang builds of the fixture, and a negative one is the signal that ends the
program. A row names the runners it stays off with a reason, and the runners
it has not been run on; `src/c5/tests/fixture_tables.rs` derives each
runner's table and pins how many rows each has not run.

The `tests/cli_*.rs` suites run the `badc` binary: fixtures built through the
driver, the assembler, the linker, `-M` dependency output, `-g` options and
DWARF, frame layout, and reproducible output.

## Fixtures worth reading

Each of these files under `tests/fixtures/c/` covers one feature that is hard
to get right:

* `c4.c`: the original c4 compiler, which badc compiles and which runs itself.
* `fma_numeric_kernels.c`: Horner polynomial evaluation, a dense matrix
  product, and a fourth-order Runge-Kutta step, checked within a tolerance at
  `-O`, where badc fuses multiply-adds, and at `-O0`, where it does not.
* `fma_contraction.c`: the `a*b+c`, `a*b-c`, and `c-a*b` contraction shapes,
  and C99 `fma` and `fmaf`.
* `aapcs64_variadic_host_abi.c`, `sysv_variadic_host_abi.c`: variadic calls
  under the AArch64 and x86-64 calling conventions.
* `setjmp_longjmp_roundtrip.c`: C99 7.13 non-local jumps out of a deep call
  chain. On Windows they go through msvcrt's `_setjmp` or `_setjmpex`.
* `struct_by_value_param.c`, `struct_by_value_return.c`: structures passed
  and returned by value.
* `bitfield_storage_unit.c`: C99 6.7.2.1 bit-field packing across storage
  units.

## Snapshots

`tests/snapshots/` holds three files per fixture: the SSA dump
(`ssa/<name>.ssa`) and the disassembly for linux-x64 and linux-aarch64
(`asm/<name>.x64.asm`, `asm/<name>.aarch64.asm`). A code generation change
shows up there as a diff to review. The script writes each address, and each
operand that follows the layout (a pc-relative displacement, a page offset),
as a token, and leaves out the no-ops that align the next function's entry,
so a diff shows only the instructions that changed.

```sh
python3 scripts/snapshots.py                  # regenerate every snapshot
python3 scripts/snapshots.py --only c4        # regenerate one fixture's
python3 scripts/snapshots.py --check          # regenerate, fail on any difference
python3 scripts/snapshots.py --budget         # the access ratios and the save ceiling
```

`--budget` reports the corpus's memory-access ratios and the callee-saved
saves in each function's prologue, and fails when the saves per function
exceed the architecture's ceiling (`SAVED_PER_FUNCTION`); `--check` ends with
the same test. A fixture with a `// snapshot-budget: exempt` line is left out.

The script prefers `llvm-objdump`, and the committed snapshots were written
with it; GNU objdump's text differs. The `post-commit` hook regenerates the
snapshots after each commit, and CI's `snapshots clean` job fails on any
difference.

`wat/` in the same directory has the WebAssembly text of a few fixtures. The library
test `wasm32_wat_golden_snapshots` compares it, and writes it with
`UPDATE_WAT_SNAPSHOTS=1`.

## Coverage

```sh
python3 scripts/coverage.py [--release] [--lcov FILE] [--html DIR] [--check PCT] [-- FILTER]
```

`scripts/coverage.py` builds and runs `cargo test --features full` with
rustc's `-C instrument-coverage` in `target/coverage`. It merges the profile
of every test process and of every `badc` the CLI suites start, and reports
line and function coverage over `src/`: a table per file, a table per
directory, and the twenty files with the most uncovered lines.
`src/c5/tests/` and the `tests.rs` modules are left out; a `#[cfg(test)]`
block counts with its file. `--check PCT` fails below a line-coverage floor,
and `--clean` deletes the profiles and the instrumented build. The tools come
from `rustup component add llvm-tools`.

## Fuzzing

Random programs are compared with the reference compiler of their language while
a change is written, and by daily jobs in CI. These compare csmith's programs at
`-O` with `-O0` and with the reference compilers, and the assembler's encodings
with clang's.

### csmith

```sh
python3 scripts/csmith_fuzz.py --minutes 5 --badc target/release/badc
```

`scripts/csmith_fuzz.py` generates C programs with csmith. It builds each
with a reference compiler (`clang`, else `gcc`, else `cc`), with `badc -O0`,
and with `badc -O`; runs the three binaries; and compares the checksums they
print. csmith's programs have no undefined behavior, so a disagreement, a
crash, or a failed build is a compiler defect. Every badc build runs with
`--verify-ssa`.

The reference compiler decides which cases count:

* A case is skipped unless the reference, without optimization, builds it,
  finishes within a second, and prints a checksum. Some csmith programs never
  terminate, and this drops them.
* A runtime finding is confirmed by rebuilding the case with the reference at
  `-O2`. A case on which the two reference builds disagree is dropped.
* Without a reference compiler, the two badc builds are compared with each
  other. That cannot catch a miscompile both share; the summary says which
  comparison ran.

Without csmith or its headers the script exits 2, or 0 under
`--skip-without-csmith`. Debian and Ubuntu package csmith as `csmith` and
`libcsmith-dev`, Fedora as `csmith` and `csmith-devel`. Fedora puts the
headers directly in `/usr/include`; the script copies them into its scratch
directory, so that badc's own C library headers stay ahead of the system's.

Findings are grouped by signature: the panic site and the shape of its
message, or the verdict and the build. Each badc run keeps its
`RUST_BACKTRACE=1` backtrace. Other options:

| option | effect |
|---|---|
| `--case <seed>` | rerun one case |
| `--leg <leg>` | `default`; `inline-cap-4096`, badc with `--inline-cap=4096`; `pressure`, two registers per bank, which needs a `codegen_test` build; `gnu`, csmith 2.4.0's GNU C extensions; `simd128`, WebAssembly's vectors |
| `--target <target>` | build for another target; a WebAssembly module runs under Node.js |
| `--reduce-minutes N` | spend up to N minutes shrinking new findings with `cvise` or `creduce` from `PATH`, else with `scripts/c_reduce.py` |
| `--publish` | file the findings; without it the script prints what it would file |

`.github/workflows/csmith-fuzz.yml` runs the legs for native code, five minutes
each, daily at 03:41 UTC on Linux x86-64 and then on Linux ARM64. Each new finding
becomes a comment on the issue `compiler fuzzing, <Monday>...<Sunday>` for
the ISO week, which the run opens if needed. The comment links the source,
kept as an asset of the `fuzz-cases-v1` release with its reduction beside it,
and names the csmith version, since a seed reproduces only with the same
generator. A run with no new signature files nothing; the job summary has the
counts either way.

### Generated shapes

```sh
python3 scripts/shape_fuzz.py --count 50 --keep shapes
```

csmith emits no designated initializer, no floating point, no `__int128`, no
variable-length array, no `switch`, and nothing that crosses a compiler
boundary. `scripts/shape_fuzz.py` has a generator for each: a program is a
function of the generator's name and a seed, the reference compiler and
`badc -O0` and `badc -O` build it, and what the three print is compared. The
`calls` generator builds a callee and a caller with each compiler in turn and
links every pairing with badc, and so does `vector_calls`, whose functions pass
vectors of 8 to 32 bytes next to numbers and structures. Where a generator
cannot rule out undefined behavior by construction, the reference build traps
on it and the program is skipped.

Fifteen generators aim at what an optimizer takes for granted. `offsets` makes
an `int` with each kind of operation, load, call, and parameter that leaves
other bits above the low word of its register, and uses it as the offset, the
start, or the bound of a loop over arrays. `lanes` writes and copies vectors by
lanes, often with writes that nothing reads. `alignment` puts packed structures
and objects of types with a lowered alignment at addresses that are no better
aligned than they ask for. Its programs also run in the interpreter with
`-mstrict-align`, which reports an access that is wider than that. `names` gives
a function further declarations with the same asm label, and calls it by each of
them. `counts` has loops over integers of each width, some of which leave the
range of the type at their last step. `arguments` has internal functions that
take pointers to read, test, or write what they lead to. `blocks` allocates heap
blocks of a constant size, most of which stay in their function. `copies` copies
structures that have no value yet, or only a part of one, and `filled` prints of
such copies what has a value on the path taken. `arms` has functions of each
scalar type whose arms end in calls of one another. `repeats` calls functions
again with equal arguments: some only give a value, others also write, print,
read what changes, or leave by `longjmp` on one path. `orders` tests
`(x > y) - (x < y)`, also of numbers without an order, and `memcmp` of a
constant size, at one byte that differs. `positions` walks over the elements of
an object that also has the positions of the walk, in loops with small counts
and checks that end in `longjmp`. `tables` has local objects with constant
initializers, some of which are written, or compared with those of the caller.
`truths` has comparisons of each scalar type that are conditions and numbers.

The `mutated` generator takes another generator's program and cuts it short
or drops, repeats, swaps and replaces tokens. Nothing is compared: `badc -c`
at `-O0` and `-O` has to end each with a diagnostic or an object, and a
panic, an internal compiler error, a signal or a timeout fails the seed.

The `assembly` generator hands another generator's program to the reference
compiler for its `-S` output (`-O1 -fPIE`; for clang also `-fno-addrsig
-falign-functions=16`, which keep it to directives GNU as has). The
reference assembles and links that file, `badc` assembles and links it, and
what the two programs print is compared. A statement `badc` refuses as
unsupported skips the seed; a link error or a different output fails it. It
runs on ELF hosts.

| option | effect |
|---|---|
| `--only <generator>` | run one generator; repeatable |
| `--seed N`, `--count N` | the first seed and the seeds per generator |
| `--cc <compiler>` | the reference; by default `clang`, else `gcc`, else `cc` |
| `--keep <dir>` | save the programs that differ |

The local gate runs 20 seeds of each on the Linux and macOS lanes, and the
daily fuzz workflow 200 from a seed that follows the run number.

### Rust programs

```sh
python3 scripts/rust_fuzz.py --badc target/release/badc --count 50 moves futures
```

`scripts/rust_fuzz.py` has the generators of Rust programs, by topics; `--help`
lists them. rustc builds each program, `badc -O0` and `badc -O` do the same, and
what the programs print is compared. For topics about rules, such as borrowing,
the tool compares which functions the two compilers reject. What rustc rejects is
left out of a program that is to run.

| option | effect |
|---|---|
| `<topic>...` | the topics to run; without one, all |
| `--start N`, `--count N` | the first seed and the seeds per topic |
| `--rustc <command>` | the reference; by default `BADC_RUST_REFERENCE`, else `rustc` |
| `--reduce` | leave out statements while the programs still differ |
| `--keep <dir>` | where the programs that differ are saved |

The differences that badc has on purpose are in the tool, each with its reason. badc's
borrow checker accepts some correct functions that rustc rejects; `--precise "rustc
+nightly -Zpolonius=next"` reports those that this one rejects, too. The local gate runs
five programs of each topic on the Linux and macOS lanes, and the daily fuzz workflow 20
from a seed that follows the run number.

### The Rust library

```sh
python3 scripts/rust_library.py --badc target/release/badc --rustc "rustc +1.100.1"
```

`scripts/rust_library.py` compares the interface of the bundled library with that of
std. `impls` makes a function for each impl in std's documentation, whose body needs
that impl as it is stated, and others that lack one of its bounds: badc has to
accept and to reject what rustc does. `traits` and `params` make tables of which
types have which traits, so that impls that std does not have show as well. Both
compilers only check the programs, so `--target` compares the library of another
system, for which the reference needs its std (`rustup target add`). `fields` reads
the sources of the library: a public field that the documentation does not have lets
a program break what the type promises. `unstable` imports the items that rustc has
only with a feature, which badc has to refuse as well, by the attribute
`#[unstable]`. `signatures` calls each function of std in a wrapper that has the
documented signature, and in others that lack a bound, a lifetime, or `unsafe` that
the function demands: a function that asks for less than that of std can make safe
code unsound. `variance` does the same for the lifetimes in the parameters of types.
The script needs the component `rust-docs`, and takes about five minutes. Run it
when the library or the version that it follows changes. The test
`the_whole_library_passes_the_checks_for_each_target` has every function of the
library checked, used or not.

### The tests and the examples of std

```sh
python3 scripts/rust_std_tests.py --badc target/release/badc --rustc "rustc +1.100.1"
```

`scripts/rust_std_tests.py` runs what std has to test itself with the bundled library.
`tests` makes a program of each file of the crates `alloctests` and `coretests`, which are
in the sources of std. Many of these tests need a nightly compiler, so an item with an error
is taken out, until the rest compiles. `examples` compiles the examples in std's
documentation that need no feature, and runs those that std runs. The tool reports a
test that fails, an example that does not do what the documentation says, and an item
that was taken out though std has what it lacks without a feature. `KNOWN` in the tool
has what fails for another reason than an error of badc. The script needs the components
`rust-src` and `rust-docs`, and takes about six minutes. Run it when the library changes.

### The bootstrap of rustc

```sh
python3 scripts/rustc_bootstrap.py --badc target/release/badc --llvm-config <path of llvm-config>
```

`scripts/rustc_bootstrap.py` compiles rustc 1.100.1 from its release archive with badc and
uses the result as the stage 0 compiler of rustc's own build, `x.py`. A second build starts
from the official rustc. Stages 2 and 3 of both must be the same bytes, and stage 3 the same as
stage 2. In this last comparison the script leaves out one thing. The crate `cc` puts a hash of
an object's directory before its name in a library, and the directory has the number of the stage.

It then runs rustc's tests in `tests/ui` with two compilers: stage 2 of the second build, and
the rustc that badc has compiled. Both are made of the same sources and have the same LLVM and
the same standard library, so each test whose result differs is an error of badc. The script
names these tests and fails. `x.py` tests a stage 0 compiler differently from one that it has
built, for example in the paths that it replaces in the output. So the tests that fail run again
with stage 2 of both builds in its place.

The steps are stages that `--stages` selects, and a run goes on after the last one that
passed. With another badc, only the stages that depend on it run again. The script needs the
toolchain 1.100.1 of rustup, and an LLVM from version 21 with its shared library, such as
Homebrew's `llvm@21`. With eight jobs on an Apple M1 Ultra, a whole run took 50 minutes,
5 GiB of memory, and 17 GB of disk space. `--jobs` and `--gib` limit it further.

### Large Rust applications

```sh
python3 scripts/rust_applications.py --badc target/release/badc --work <dir> --container <image>
```

`scripts/rust_applications.py` builds cloud-hypervisor, Firecracker, OpenVMM with its build tool
xflowey, and the editor Zed with badc, each at a pinned commit: the program at `-O0` and at `-O`,
and all test programs of the workspace at both levels. What the programs print for options such
as `--help` has to be what rustc's builds print. The script runs the tests and compares each with
the same test in rustc's build, since some need a network, a display, or privileges. A program
that an integration test runs is one that badc has built. Only the step that fetches sources and
the one that restores packages have a network. In the latter, the xflowey that badc has built
gets the packages that OpenVMM's build needs, and the files have to be those that rustc's xflowey
restores. Last, the script boots Linux with the three hypervisors under KVM, and a shell in the
guest computes a checksum. The step `windows` has OpenVMM boot Windows Server 2022, and runs only
when it is named, with a folder that has the image of 32 GB.

Results are kept in the folder for each compiler. So a run that was stopped goes on, and another
compiler repeats only what depends on it. The script needs Linux x86-64, rustc 1.101, and the
libraries that the applications link: on the machine, or in a docker image, which
`--dockerfile` describes. `--help` lists the steps, the limits for memory and time, and the files
that the script does not fetch. Run it before a release.

### Zig programs

```sh
python3 scripts/zig_fuzz.py --zig <zig 0.17.1> --badc target/release/badc --count 50 --keep cases
```

`scripts/zig_fuzz.py` has the generators of Zig programs, by topics; `--help`
lists them. A program is a list of functions, each of which returns the bytes
of its state. The official compiler and badc are compared by what every
function does at run time and at comptime, with badc at `-O0` and at `-O`, and
by which functions they reject. The interpreter runs the programs, too, with
`-mstrict-align`, which reports an access at an address that is less aligned
than the access states.

| option | effect |
|---|---|
| `<topic>...` | the topics to run; without one, all |
| `--start N`, `--count N` | the first seed and the seeds per topic |
| `--zig <path>` | the official Zig 0.17.1; by default `BADC_ZIG_REFERENCE`, else `zig` |
| `--reduce` | leave out functions and statements while the programs still differ |
| `--keep <dir>` | save the programs that differ |

badc compiles the programs with the reference's standard library. The archives
`zig-aarch64-macos-0.17.1.tar.xz`, `zig-aarch64-linux-0.17.1.tar.xz`, and
`zig-x86_64-linux-0.17.1.tar.xz` on the vendor-deps release hold the reference.
A difference that badc has on purpose is in the tool's list, with its issue.
The lanes of the local gate have no official Zig, so they run the tool's
self-test alone.

### Fortran programs

```sh
python3 scripts/fortran_fuzz.py --gfortran gfortran --badc target/release/badc --count 50 --keep cases
```

`scripts/fortran_fuzz.py` has the generators of Fortran programs, by topics; `--help`
lists them. A program is a list of subroutines, each of which sets its variables, changes
them, and prints them, and what it prints with gfortran and with badc at `-O0` and at `-O`
has to be the same. gfortran 16 stores some array expressions before it has read all of
their operands, so its program copies them first. The options are those of
`scripts/zig_fuzz.py`, with `--gfortran` (by default `BADC_GFORTRAN_REFERENCE`, else
`gfortran`) for the reference. The local gate runs the tool's self-test alone.

### Reducing a case

```sh
python3 scripts/c_reduce.py case.c -o small.c -- \
    badc -O0 -w -I /usr/include/csmith -o /dev/null {}
```

`scripts/c_reduce.py` deletes a brace-balanced region and keeps the deletion
while the command still fails the way it failed on the original. It repeats
until no deletion keeps the failure. `{}` stands for the candidate file.

For a wrong answer rather than a crash, make the command reject a candidate
with undefined behavior: a deleted `return` or initializer lets two compilers
disagree legitimately. Build the reference inside the command with
`-Werror=return-type -Werror=uninitialized` and treat its failure as
uninteresting. `cvise` and `creduce` reduce better where they are installed;
Homebrew packages `creduce` and `csmith` but not `cvise`.

### Assembler encodings

`.github/workflows/asm-fuzz.yml` runs daily on macOS. It compares badc's
x86-64 and AArch64 instruction encodings with the system assembler's.

## Benchmarks

`tests/perf/` holds twenty-seven C benchmark programs, each of which prints its
own run time. `tests/perf/run.py` builds each with every compiler it finds,
after one untimed compile per compiler, and runs each binary three times,
and up to nine while the runs spread by more than 3%. The runs stay on one
CPU: on Linux one of the highest `cpu_capacity` when the cores differ, else
the last one where a governor ramps the clock, and on Windows the last one.
It prints a Markdown table per program: the median run time, the binary
size, and the ratio to `badc -O`.
Every optimized leg, `badc -O` included, passes `-DNDEBUG`.

```sh
cargo build --release --features full     # run.py takes target/release/badc, or $BADC
python3 demos/tinycc/setup.py             # sources for the tcc rows
python3 tests/perf/run.py --only fib.c,qsort.c,sieve.c,munchausen.c
```

The compilers it looks for:

| compiler | where |
|---|---|
| `badc`, `badc -O` | `target/release/badc` or `$BADC` |
| `tcc` | POSIX hosts; built from `demos/tinycc/` by `tests/perf/build_tcc.sh` on first use, or `$TCC` |
| `clang`, `gcc` at `-O0`, `-O2`, and `-O2 -march=` badc's baseline | `PATH`, except on Windows; `gcc` is skipped when it reports clang's version |
| `cl` at `/Od`, `/O2`, and `/O2 /arch:` badc's baseline | Windows, from a Visual Studio developer environment |
| `ccc -O2` | Linux, after `python3 tests/perf/build_ccc.py`, or `$CCC` |

A compiler it does not find is skipped with an `info:` line. The other six
programs need sources that the demos fetch: run `python3 demos/<name>/setup.py`
for `tweetnacl`, `miniz`, `stb`, `sqlite3`, and `quickjs`. Binaries go to
`tests/perf/build/`, which git ignores. `--json PATH` also writes the run as
JSON. The script exits 1 if any build or run fails.

CI runs the benchmarks on Linux x86-64 and ARM64 and on Windows x64 and ARM64,
and publishes each run to
[badc-perf-data](https://github.com/kromych/badc-perf-data).
[badc.dev/performance](https://badc.dev/performance/) shows the latest runs
and compares any two. The CI job summary also carries the CPython and QuickJS
build comparisons from the Linux runners.

The page starts with the kernels in all seven languages against each
language's own compiler, which
[`tests/perf/frontend_bench.py`](../tests/perf/frontends/README.md) measures
on two Linux machines. Its data file is `.github/pages/performance/frontends.json`,
and `findings.json` beside it holds the causes of the differences.
`node .github/pages/check_performance.mjs` checks the page in a headless
Chromium-based browser.

### Fortran loops and their C counterparts

Two double-precision kernels exercise independent updates to adjacent
elements. The five-point stencil updates a 640 by 640 grid 400 times,
copying the interior back after each pass. DGEMM updates a contiguous
column of a 360 by 360 matrix, changing the input between products. Both
check weighted sums even with `-DNDEBUG`.

In the C versions the element index increases while a separate count of
remaining iterations decreases. This models how the Fortran frontend
lowers a counted `DO`. Testing only a loop that compares the element
index with the upper bound can miss a failure to vectorize this form.
The C table times three products to limit the cost of unoptimized runs.
Compile `tests/perf/dgemm.c` with `-DDGEMM_REPS=16` to match the Fortran driver.

```sh
cargo build --release --locked --features full,fortran
python3 tests/perf/run.py --only stencil.c,dgemm.c
python3 demos/fortran/setup.py
python3 tests/perf/fortran_bench.py
```

The last command requires `gfortran`. It runs the Fortran workloads
described in the [Fortran Discourse comparison](https://fortran-lang.discourse.group/t/badc-a-rust-compiler-with-a-fortran-frontend/11423)
with deterministic inputs. Each compiler builds DGEMM and its helpers
from the demo's pinned reference BLAS sources. The runner measures the
whole process, including initialization and checksum output. It discards
one warm-up per binary, shuffles the order for five rounds and reports
the median. A second gfortran build disables vectorization to help
separate the effect of SIMD from other loop optimizations. The Linux
x86-64 frontend job reports these times and fails on a build, execution
or checksum error. Times have no pass threshold.

To inspect the stencil without running it, use `-S` with either target.
The inner loop should have packed double operations such as `fmul` and
`fadd` on `.2d` lanes on AArch64, or `vmulpd` and `vaddpd` on x86-64.
Scalar instructions can still appear in the remainder and checksum loops.

```sh
target/release/badc -O -ffp-contract=off --target=linux-aarch64 -S tests/perf/fortran/stencil.f90 -o target/stencil-arm64.s
target/release/badc -O -ffp-contract=off --target=linux-x64 -S tests/perf/fortran/stencil.f90 -o target/stencil-x64.s
```

### Building the compiler crates

The table gives elapsed seconds for one run on a shared macOS ARM64 host
with Rust 1.101.0. Each row started with a fresh source and target directory.
The next two builds changed only a file timestamp, first `src/c5/ident.rs`
and then `src/badc_codegen/mod.rs`. The commands used the dev profile with
incremental compilation enabled.

| Layout | Clean | C frontend touched | Code generation touched |
|---|---:|---:|---:|
| One compiler crate | 84.19 | 10.34 | 9.15 |
| One compiler crate and one shared lower crate | 69.46 | 3.69 | 6.59 |
| Separate `badc_codegen` and `badc_backend` | 90.03 | 7.07 | 10.60 |

The last two layouts reuse the lower crates when a Rust module in the C
frontend changes. Other validation ran concurrently, so these times cannot
establish a speedup. To reproduce the layouts, start at `62ce20382d`, apply
`b4e093a9ec` and `6602bafe36` for the second row and add `bf81f89ed9` for
the third. Run this sequence in each fresh tree with dependencies cached.

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2 CARGO_NET_OFFLINE=true
time -p cargo build --locked --features full
touch src/c5/ident.rs
time -p cargo build --locked --features full
touch src/badc_codegen/mod.rs
time -p cargo build --locked --features full
```

The three release compilers produced identical output for all 1,894
snapshots generated on this host, with 31 fixtures skipped on each run.
The comparison used the same source locations and diagnostic carets in
all three sets. All 144 QuickJS objects were byte-identical across the
three builds. This covers the eight files and defines in
[`compile_throughput.py`](../scripts/compile_throughput.py), each compiled
with `--gnu -c` at the default optimization level and with `-O` for all
nine targets.

The four WebAssembly targets used `-Ilibc/include -D__EMSCRIPTEN__ -DNDEBUG`
for this object comparison. The freestanding targets also used `-D__wasi__`
to select the header declarations, and `quickjs.c` and `quickjs-libc.c`
used `-D__linux__` for their POSIX declarations. This checks object emission
only. It makes no claim about linking or running a POSIX application on
freestanding WebAssembly.

## CI

`.github/workflows/ci.yml` runs on every pull request and every push to
`master`. What it runs depends on what earlier runs that passed have tested,
which [`scripts/ci_plan.py`](../scripts/ci_plan.py) compares by content:

* A tree that a run already passed on is not tested again.
* When a run has passed on the same code generator and back end
  (`src/badc_codegen/`, `src/badc_backend/`, and `rust-toolchain.toml`), only
  the tests of what else changed run, on Linux x86-64: `test` and `snapshots
  clean` for C, the frontends' jobs for the other languages, and `feature
  combos`. A change of documentation runs `fmt + clippy` alone.
  The local gate covers the other systems before a push.
* The [packages](packages.md) are made and installed when something that they
  are made of has changed since a run that passed: `packaging/`, the scripts
  that make them, the examples, or the text of `--help`.
* Otherwise, and when the workflow is started by hand
  (`gh workflow run ci.yml --ref <branch>`), everything runs:

| job | runners | what it runs |
|---|---|---|
| `fmt + clippy` | Linux x86-64 | rustfmt, clippy with and without `full`, the documentation links (`cargo doc`), the scripts' self-tests, the ASCII-only check |
| `build badc` | all five, and `ubuntu-24.04` | the release binary that later jobs use |
| `test unit`, `test cli` | all five | the library's unit tests with the `--no-default-features` build, and all other test suites, in a debug build at optimization level 1 |
| `demos` | all five | SQLite, miniz, kissfft, bzip2, TweetNaCl, Monocypher, BearSSL, curl, raylib (Windows), QuickJS, Lua, chibicc, TinyCC, stb, Nuklear, gui_hello, nt_loader, SimpleVisor |
| `pressure` | Linux x86-64 and ARM64 | the library tests and twelve demos with the register allocator limited to N registers per bank, N in 2, 3, 5, 7, 8, 9 and 16, and on x86-64 N = 4 with the x86-64 scratch pair first in the bank and every allocation checked |
| `feature combos` | Linux x86-64 | Checks all feature combinations in `scripts/feature_combos.py`, code generation and backend builds without frontends, the all-features package builds and their compressed sizes against the 10 MiB upload limit, and the playground crate for `wasm32-unknown-unknown`. |
| `frontends`, `Rust frontend` | all five | The unit tests of the opt-in frontends, repeated in debug on Linux x86-64, with the shared debugger and WebAssembly checks. `frontends` also has the CLI tests of all but Rust, repeated in debug on macOS, and, on Linux x86-64, Clippy and the documentation checks. |
| `Rust programs` | all five | The Rust frontend's CLI tests, and a Rust program over popular crates and their suites. |
| `frontend suites` | Linux x86-64 and ARM64, macOS | The Modula-2 suites (on Windows a step of `frontends`), the Hare toolchain (Linux), the C3 compiler and suites, and the times of the Fortran loops (Linux x86-64). |
| `badx`, `packages` | all five | `badx` built for each system, the packages made with it, and each installed and checked on the systems it is for, by `.github/workflows/build-packages.yml` |
| `snapshots clean` | Linux x86-64 | `scripts/snapshots.py --check` |
| `perf comparison` | Linux x86-64 and ARM64, Windows x64 and ARM64 | the benchmarks, the compile-throughput check, and `scripts/thread_parity.py`, which compares the objects of one compiler thread with those of several |
| demo suites | per demo | Tcl, OpenSSL (C and assembly), SymCrypt, System Informer, libmill, libdill, coroutines, uemacs, picocom, GNU Screen, Vim, CPython, nasm, yasm, edk2 |
| `ovmf` | Linux x86-64 and ARM64 | OVMF and AAVMF firmware built with badc |
| `qemu` | Linux x86-64 and ARM64, at `-O0` and `-O` | QEMU built and linked by badc, booting Linux through that firmware |
| `kernel` | Linux x86-64 and ARM64 | a Linux `defconfig` kernel compiled and linked by badc and booted on the badc-built QEMU; see [the kernel page](linux-kernel.md) |

"All five" are `ubuntu-latest`, `ubuntu-24.04-arm`, `macos-latest`,
`windows-latest`, and `windows-11-arm`. The runners have no display, so the
GUI demos only build their programs. [`demos/`](../demos/) says what each
demo exercises.

The `tree verified by a pull request` job finds the earlier runs through three
artifacts that `fmt + clippy` uploads, named after the tree, the code
generator's sources, and those of the packages. A run that failed or that came
from a fork does not count. When a push to `master` has a tree that already
passed, `perf records of the verified tree` files that run's perf records under
the pushed commit.

`.github/workflows/zig-fixpoint.yml` runs `demos/zig/fixpoint.py` on Linux
x86-64 on demand and on a pull request labeled `zig-fixpoint`: Zig 0.17.1
bootstrapped through badc and through the system `cc` must build
byte-identical compilers. Its header gives the measured times and sizes.
`.github/workflows/rust-fixpoint.yml` runs `scripts/rust_fixpoint.py` on all five
runners, on demand and on a pull request labeled `rust-fixpoint`: badc compiled by
its own Rust frontend must reproduce itself, and then runs badc's tests.
`.github/workflows/packages.yml` does the same with the [packages](packages.md) of a
release, for each tag and on demand, and can publish them.

## Before a push

### Git hooks

`python3 scripts/install_hooks.py` links the hooks in `scripts/git-hooks/`
into `.git/hooks/`:

* `pre-push` rejects non-ASCII bytes, MAC addresses, and private IPv4 addresses
  in source files, and a tree with more functions over 500 lines than
  `scripts/long_functions.py` allows. It then runs
  `cargo fmt --check`, the check of `doc/diagnostics.md`
  (`scripts/diagnostics_doc.py`), clippy with `-D warnings` with and without
  `--features full`, for each other Rust target installed, and for the playground,
  `cargo doc --no-deps --features full --document-private-items` with
  warnings denied, `cargo build --no-default-features --lib`, and
  `cargo clippy --all-features --all-targets -- -D warnings`.
* `post-commit` regenerates the snapshots. If it reports differences, review
  them in the working tree and add them to the commit.

### The local gate

`scripts/validate_local_boxes.py` runs the pre-push checks on several
machines at once and fails if any of them fails. The project requires it to
pass before every push.

```sh
python3 scripts/validate_local_boxes.py \
    --box NAME=HOST:PATH:linux --box NAME=HOST:PATH:windows --box NAME=macos
```

`NAME=HOST:PATH:KIND` names a checkout reached over ssh, where `KIND` is
`linux` or `windows`. The script adds a git remote called `NAME`, pushes the
commit to it, and checks it out there. `NAME=macos` runs in the host's own
working tree; macOS is the only Mach-O target. By default the script gates
the committed `HEAD` and refuses a tree with uncommitted changes;
`--allow-dirty` gates the working tree instead.

| step | Linux | Windows | macOS |
|---|---|---|---|
| `cargo fmt --check`, `scripts/harness_self_tests.py`, as CI's `fmt + clippy` | yes | | |
| `cargo clippy --all-targets -- -D warnings`, and `cargo doc --no-deps --document-private-items` with `-D warnings`, each with `--features full` and with all frontends | yes | | |
| `scripts/feature_combos.py` and `scripts/backend_layers.py`, as in CI's `feature combos` | yes | | |
| release build, then `scripts/cargo_test.py` in release and in debug | yes | yes | yes |
| frontend build, unit tests, and CLI tests in release | yes | yes | yes |
| frontend unit tests in debug | yes | | |
| frontend CLI tests in debug | | | yes |
| `scripts/shape_fuzz.py --count 20` | yes | | yes |
| `scripts/rust_fuzz.py --count 5` with the release build of the frontends | yes | | yes |
| the library tests in release with `--features "codegen_test full"` under `BADC_MAX_GPR=2 BADC_MAX_FPR=2`, and under N = 4 with the x86-64 scratch pair first and every allocation checked, as CI's `pressure` jobs | yes | | |
| the gating demos, run concurrently by `scripts/run_demos.py` | yes | yes | yes |
| `scripts/compile_throughput.py --check`, `scripts/thread_parity.py` | yes | | yes |
| `scripts/snapshot_drift.py`, as CI's `snapshots clean`; needs `llvm-objdump` | yes | | |
| `demos/linux/verify.py --linker badc` over the pinned `defconfig` kernel: compile, link and boot | yes | | |

For each generated input pair, `scripts/compile_throughput.py` compares the
instructions that the compiler runs for twice the input with those for the
input, where `perf` or macOS counts them, and else the wall times. It reports
`peak RSS/input byte` alongside the ratio. Each number comes from
the compiler process for the fastest repetition at that input size.
It excludes the separate linker. Compare the same size on the same host
to spot memory regressions. The compiler's startup cost matters most on
small inputs, and allocators differ in how quickly they release pages.
Only the ratios have pass/fail thresholds.

The [C frontend memory study](https://github.com/kromych/badc/issues/3097)
measured a different quantity, the heap bytes still owned by a completed
C program when lowering starts. On macOS ARM64, a development build of
`b28614baf0` with `full,zig` and one compiler thread counted live bytes
requested from the system allocator. Dropping each field in a separate
parse-only run gave the following breakdown. Each pair of columns
compares the original with the change in `d72e179c01`, which releases
parser caches and trims spare capacity when each function ends.

| Selected allocations in bytes | QuickJS before | QuickJS after | SQLite before | SQLite after |
|---|---:|---:|---:|---:|
| Expressions and positions | 28,088,504 | 20,422,448 | 53,998,920 | 36,971,208 |
| Statements, declarations and positions | 6,186,372 | 4,322,512 | 9,145,744 | 6,494,624 |
| Parser depth, nesting and fold caches | 3,282,224 | 0 | 5,121,840 | 0 |
| Symbols | 10,747,944 | 10,747,944 | 21,496,040 | 21,496,040 |
| Other syntax tree maps | 3,480,936 | 3,480,936 | 4,099,832 | 4,099,832 |
| Whole program | 58,622,934 | 45,810,794 | 103,355,845 | 78,555,173 |

The input sizes were 2,020,354 and 9,582,521 bytes. In separate native
object builds the median peak RSS over three runs fell from 132.97 to
129.58 MiB for QuickJS and from 195.73 to 190.42 MiB for SQLite. Both
objects stayed byte-identical.

For a larger input, Zig 0.17.1's bootstrap generated a 228,108,481-byte
`zig2.c` for AArch64 Linux. The same allocation profiler, built at
optimization level 1 on macOS ARM64, measured a single-threaded
`-fsyntax-only` run with and without trimming. Repeating the runs in
reverse order gave identical allocation counts for each configuration.

| Retained bytes in `zig2.c` | Before | After |
|---|---:|---:|
| Expressions and positions | 2,094,573,336 | 1,443,821,928 |
| Statements, declarations and positions | 672,539,688 | 478,186,604 |
| Parser depth, nesting and fold caches | 196,835,984 | 0 |
| Variables | 402,707,656 | 402,707,656 |
| Symbols | 343,935,452 | 343,935,452 |
| Other syntax tree maps | 130,239,480 | 130,239,480 |
| Remaining fields | 146,255,339 | 146,255,339 |
| Whole program | 3,987,086,935 | 2,945,146,459 |

Trimming saved 1,041,940,476 bytes (26.13%), taking the retained heap
from 17.48 to 12.91 times the input size. This includes reserved capacity
whose pages may never become resident. Parse-only peak RSS ranged from
3,045 to 3,993 MiB before trimming and from 3,765 to 3,767 MiB after it.
Those runs do not establish a reduction in peak RSS. A separate release
build with `-j1 --target=linux-aarch64 -O -Istage1 -c` peaked at
8,596 MiB including code generation.

The gating demos are `GATING_DEMOS` in the script, with the reason for each.
At this commit they are OpenSSL on Linux, one configuration per
architecture alternating between runs (`OPENSSL_ASSIGNMENTS`), the
Modula-2, Hare, C3, Zig, Fortran, and Rust frontends' suites, Ghostty's terminal core,
Tcl, edk2, SymCrypt,
QEMU at `-O0` and at `-O`, BearSSL, SQLite, Lua, miniz, Monocypher, stb, TweetNaCl,
QuickJS, raylib, curl, libmill, libdill, coroutines, nasm, DOOM, bzip2, kissfft,
gui_hello, nt_loader, System Informer, the demo kernel, TinyCC, chibicc,
uemacs, and picocom; each runs on the
systems it supports. A machine without `qemu-system-<arch>` compiles and links
the kernel without booting it, and says so in its summary.

| option | effect |
|---|---|
| `--no-kernel` | skip the kernel step |
| `--no-snapshots` | skip the snapshot check |
| `--no-demos` | skip the demos |
| `--demo-jobs N` | run at most N demos at a time (default 4); every demo still runs |
| `--nested-kvm` | add a kernel boot under KVM in which the badc-built kernel runs a guest on the badc-built QEMU |
| `--openssl-assignment 0\|1\|repeat` | run that OpenSSL assignment, or the last one again, and leave the alternation state |
| `--openssl-plan` | print each architecture's next OpenSSL configuration and exit |

A push whose gate skipped a step has no coverage from that step.
