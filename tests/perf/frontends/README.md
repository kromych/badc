# Comparing native frontends

Run from the repository root on x86-64 or AArch64 Linux. The default suite
compares the 21 self-contained C kernels in `tests/perf/` and their ports
in `fortran/`, `modula2/`, `hare/`, `c3/`, `rust/`, and `zig/`. The library suite
covers the six programs that depend on the demo sources. Neither command
publishes its results; [the performance page](#the-performance-page) says how
they get there.

```sh
cargo build --release --locked --features "full modula2 hare c3 zig fortran rust"
python3 tests/perf/frontend_bench.py --json target/native.json
python3 tests/perf/frontend_bench.py --languages fortran zig --only stencil dgemm
```

Set `BADC` to use a different all-frontend binary. Install GCC and binutils
for linking, plus the reference compilers for the languages you select.
Each tool can also be selected by its uppercase environment variable,
such as `GM2`, `HAREC`, or `QBE`.

| Source | Reference | Comparison |
| --- | --- | --- |
| C | gcc | Original programs, with portable checksum and hash loops even on x86-64 |
| Fortran | gfortran | Free form, signed wrap for integer recurrences |
| Modula-2 | gm2 | ISO dialect, checks disabled, C entry point |
| C3 | c3c | LLVM backend, strict floating point, no standard library |
| Hare | harec and qbe | C entry point with the bounds failure and array initialization helpers |
| Rust | rustc | Static library, a panic ends the program, bounds are checked |
| Zig | zig | ReleaseFast with LLVM |

The GNU drivers use `-O3 -march=native -ffp-contract=off`. C3 uses
`-O3` and selects the native x86 CPU on x86-64. Zig uses the native CPU,
and so does Rust, with `-C opt-level=3`.
The badc builds use `-O` and, where accepted, `-march=native -ffp-contract=off`.
The Fortran files in `fortran/loops/` match the C table, including the
three-product DGEMM. The separate `fortran_bench.py` still measures
sixteen products through reference BLAS.

Every port implements the computation in its own language. A small C driver
supplies a runtime argument and prints the result. The original C programs
keep their own checks and output. The runner checks the two C outputs
after removing their timers and validates the ports against the C results,
with absolute tolerances for floating point. The three integer vector
kernels use the portable algorithms and repetition counts on both hosts.

## Library workloads

```sh
for demo in tweetnacl miniz stb sqlite3 quickjs; do
    python3 "demos/$demo/setup.py"
done
python3 tests/perf/frontend_bench.py --libraries --json target/libraries.json
```

Each language's `libraries` source implements the six drivers. Both builds
link the same GCC-built shared object containing the C libraries and
`vendor.c` adapters. The SQL batch is shared with `sqlite_bench.c`.
These tests include time inside C libraries. In particular, QuickJS runs
the same JavaScript and SQLite executes the same SQL for every language.
Use the original C suite to compare compiler output for the libraries.

## Timing

The runner pins both executables to one CPU, preferring a high-capacity
core. Override it with `--cpu`. Like the C suite, the runner holds the clock
on a CPU with a ramping governor and releases it on exit. It reports how it
held the clock or why it left the setting alone.
After one warm-up it shuffles execution
order for five rounds (`--trials`) and reports the median process time
in milliseconds. For a port of Fibonacci that finishes in less than
10 ms during warm-up, it checks 256 calls per process and divides by 256.
A process that lost the CPU far more often than the others of its row
runs again.

Where the host lets `perf stat` count (`kernel.perf_event_paranoid` of 2
or less), each run also gives its instructions, cycles, branches, branch
misses, and L1 data cache load misses, all in user mode. Without counters
the runner says so and reports times only; it changes no system setting.
The last column names the measure that decides a row: the time while the
rounds of both programs stay within 5% of their medians, else the cycles
where those do, else the instructions.

The JSON holds every round of every program with all its measures, the
machine, and the compiler versions.

Read each row as a comparison of two builds of the same source. A ratio
above one means badc took longer. More instructions than the reference
mean a missed optimization; about as many instructions with more cycles
mean dependencies, memory, or branches, or that a loop starts at a less
favorable address. Startup, initialization, validation,
and runtime library costs are included, so small differences across
languages are hard to interpret. Build failures, timeouts, and incorrect
results fail the run. Timings have no pass threshold.

## Two builds of badc

```sh
BADC=target/release/badc python3 tests/perf/frontend_bench.py --baseline target/before/badc
```

`--baseline` takes another badc in place of the upstream compilers, so it
shows what a change to badc does to every kernel in every language, on a
host that has none of those compilers.

## The performance page

```sh
python3 tests/perf/frontend_bench.py --page .github/pages/performance/frontends.json \
    --add target/native-x64.json target/native-arm64.json
```

`--page` measures nothing. It adds the runs in the files of `--add` to the
data of [badc.dev/performance](https://badc.dev/performance/), where results
of one commit, suite, and architecture form one run. A run need not have
every language: the page shows the newest result of each kernel, language,
and host, and says which badc it is from. Publish only runs that had the
machine to themselves.
