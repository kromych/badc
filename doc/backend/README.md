# Backend architecture

These five components cover the path from optimized SSA to native instructions. File links point to the code that owns each decision.

| Order | Design | Shared decision | First check |
| --- | --- | --- | --- |
| 1 | [Target instruction selection](selection.md) | Which instructions a lowering emits and which flags survive | Packed accesses across a comparison |
| 2 | [Operand counts](counts.md) | Which body revision and which kind of read a caller needs | Mutate an instruction and a terminator independently |
| 3 | [Dead computations](liveness.md) | Which results reach an observable operation | Unused arithmetic recurrence beside a vector sum |
| 4 | [Register pressure](pressure.md) | How much a rewrite extends a live range in each register bank | Forwarding with reserved registers |
| 5 | [Coloring retries](coloring.md) | What can be reused while constraints tighten | Deterministic placement across scratch retries |

Operand demand feeds pressure and interference. Coloring can retry under tighter constraints without rebuilding those analyses. Selection uses the same target options in speculative allocations and final lowering. Optimized builds compact sufficiently sparse instruction lists before allocation. [Dead computations](liveness.md) describes the thresholds and diagnostic controls.

See [measurements and validation](measurements.md) for the complete comparison against the pre-migration compiler.

## Starting points

Each row compares the fix with its parent. The counts describe the measured examples. Use them to reproduce the original problem before changing the algorithm.

| Fix | What to reproduce | Where to start |
| --- | --- | --- |
| `0a33be9d7b` | With strict alignment, 12 of 24 packed x64 checks failed before the guard and all passed after it. | [`x64_split_memory_access_ends_a_flag_window`](../../src/c5/tests/perf_codegen.rs) |
| `391ffe1ec8` | A 4,096-word sum containing an unused hash took 4,183 ns before and 636 ns after on ARM64. | [`an_unused_recurrence_does_not_block_a_vector_sum`](../../src/c5/tests/perf_codegen.rs) |
| `05208d3c26` | Reserving seven Linux x64 registers reduced the available headroom. The fix removed the one spill slot and cut the update from 51 to 46 instructions. | [`a_long_store_forward_needs_register_headroom`](../../src/c5/codegen/passes/store_forward.rs) |
| `7227b08c62` | In x64 SQLite, 5,116 colorings now share 2,726 preparations of the class tables. | [`allocation_rounds`](../../scripts/compile_throughput.py) and `BADC_ALLOC_STATS=1` |
| `bbad8577d3` | In x64 SQLite, the raw operand walk visited 6,998,793 instruction rows, down from 8,315,877. | [`raw_and_live_counts_share_only_their_own_revision`](../../src/c5/codegen/ssa/operands.rs) |

## Validation for each change

1. Build both revisions with the same release profile and `full,codegen_test`. Compile the same sources with the same target, ABI, optimization level, feature flags and reserved registers. Keep a compiler from the previous step for comparison.
2. Run the relevant library tests, then the full suite with the scaling tests serialized. Check changed programs with `BADC_VERIFY_ALLOC=1` and `--verify-ssa`. Regenerate the SSA, Linux x64 and Linux ARM64 fixtures with [snapshots.py](../../scripts/snapshots.py) and inspect each difference. A valid graph alone cannot catch stale condition codes.
3. For a refactor, compare object bytes for the QuickJS and SQLite implementation files plus `h2o_vib` and `rk_implicit` from [tests/perf](../../tests/perf). For a code-quality change, run the changed functions against an independent reference and report the altered instruction sequence, spills and runtime.
4. Measure compile cost separately from generated-code cost. Warm both builds, alternate order, and record medians, dispersion, peak resident memory and work counts. Keep instrumented counts separate from timings. Report native and translated execution separately.
5. Land each migration independently. If results regress, revert the affected consumer or profitability rule while retaining the correctness checks and evidence.

See the [follow-up plan and original x64 comparisons](next.md) and the [implementation results and paired measurements](next-results.md).
