# Tools

Helper programs for working on badc. None of them is part of the compiler or
needed to build it.

## `tools/`

| path | what it does |
|---|---|
| `gen_isa.py` | generates the x86-64 encoder tables from asmjit's `isa_x86.json`: the general-purpose and system forms in `src/badc_codegen/x86_64/isa_x86_table.rs`, the SSE, AVX and opmask forms in `isa_x86_simd_table.rs` (`--simd-out`), and the AVX-512 forms in `isa_x86_evex_table.rs` (`--evex-out`) |
| `gen_isa_a64.py` | generates the AArch64 encoder table `src/badc_codegen/aarch64/isa_a64_table.rs` from asmjit's `isa_aarch64.json` |
| `gen_sysreg_a64.py` | generates the AArch64 system-register and system-operation tables by disassembling every selector with a reference assembler |
| `scaling_probe.py` | measures how compile time grows with input size, one generated input shape at a time |
| `core-walker.py` | names the frames of a Linux x86-64 core dump when a debugger cannot |
| `diff_vorbis/` | traces `stb_vorbis.c` built by clang and by badc and diffs the traces, to find the first function whose behavior differs |
| `probe_asm_units/` | passes each preprocessed `.S` unit through badc's file-scope `asm` path and ranks the first diagnostics |

The generated tables are checked in, so the generators run only when a table
changes.

`core-walker.py` walks the saved-`rbp` chain of a core dump and reports each
saved return address as a file offset in the original non-PIE binary, whose
load base it takes as `0x400000`:

* with no option, it walks the `rbp` chain;
* `--dump-around-rbp` prints the sixteen 8-byte slots around `rbp`;
* `--scan-stack` ignores the chain and resolves every 8-byte slot above `rsp`
  that looks like a code address, which finds return addresses when stack
  corruption has broken the chain;
* `--list-segments` lists each `PT_LOAD` segment with its address range.

`probe_asm_units/` measures the assembler alone, with no code model and no
dependency output. [The kernel page](linux-kernel.md) has the build's own
figures.

## `scripts/`

The scripts used most:

| script | what it does |
|---|---|
| `cargo_test.py` | runs `cargo test`, fails a test binary that stops before reporting every test, and stops the run, naming the test, when one is still running 30 minutes after libtest reports it as slow |
| `backend_layers.py` | checks that `badc_codegen` compiles on its own and `badc_backend` compiles with it, with no frontend or driver |
| `snapshots.py` | regenerates `tests/snapshots/`; `--check` fails on any difference |
| `coverage.py` | line and function coverage of `src/` under the test suite |
| `csmith_fuzz.py`, `c_reduce.py` | differential fuzzing with csmith, and reduction of a failing case |
| `shape_fuzz.py`, `rust_fuzz.py`, `zig_fuzz.py`, `fortran_fuzz.py` | random programs in C, Rust, Zig, and Fortran, by the constructs that they are about, compared with a reference compiler |
| `badr_cargo.py` | builds and tests the packages of a Cargo project with the Rust frontend |
| `rust_fixpoint.py` | builds badc with its own Rust frontend until the result reproduces itself, and runs badc's tests with it |
| `rustc_bootstrap.py` | compiles rustc with badc, bootstraps rustc from the result and from the official rustc, and compares the stages and the results of rustc's UI tests |
| `rust_applications.py` | builds Zed, Firecracker, cloud-hypervisor, and OpenVMM with their tests, compares the results with those of rustc's builds, and boots guests with the hypervisors |
| `rust_library.py` | compares the bundled Rust library with rustc's |
| `run_demos.py` | runs demo smoke tests concurrently |
| `compile_throughput.py` | checks compile-time ratios against ceilings and reports peak compiler memory per source byte on generated inputs |
| `diagnostics_doc.py` | writes [diagnostics](diagnostics.md) from the diagnostic catalog |
| `packages.py`, `package_share.py` | make the [packages](packages.md) of a release for package managers, with the manual page and the examples |
| `install_hooks.py`, `validate_local_boxes.py` | the git hooks and the pre-push gate |
| `perf_publish.py` | files a benchmark run in the data repository the performance page reads |

[Testing](testing.md) describes how they fit together.
