# Reuse register-allocation data across retries

## Current boundary

[The allocator](../../src/c5/codegen/ssa/reg_alloc.rs) solves liveness, builds interference over individual values, and coalesces compatible classes. A scratch round applies additional exclusions. That round can try a different spill priority, withhold an expensive callee-saved register, or widen an assembly reservation. The graph is unchanged in each of these cases.

| Lifetime | Owner | State |
| --- | --- | --- |
| One SSA revision and target | `RoundInput` and `ColorPlan` | Interference, class membership, bank and hint data, widths, primary order and lazy density order |
| One scratch round | `RoundInput::keeping` | Scratch exclusions and mutable copies of constraints and assembly sites |
| One coloring attempt | `ColorWork` | Reusable placement buffer, holder list, spill and neighbor marks |
| A candidate that may win | `Coloring` | Owned places, spill count and save decisions |

The split above is implemented. Every attempt begins with empty placements. Stamps separate neighbor and spill marks across attempts and a wrap check clears both arrays. Density ordering is built only on the first spill. Both orders break ties by value ID. A graph, bank, membership, hint or cost change requires a new plan.

## Remaining implementation sequence

1. Extract the structures and colorer to `ssa/reg_alloc/color.rs`. Keep one test helper for coloring a synthetic graph. Require identical output with the same costs, including the winner when two orders tie.
2. Restrict retry inputs to a base constraint slice and explicit forbidden-register masks. Assert that retries leave membership, widths, hints and order untouched. For a sparse change, log only the affected roots and clear those entries when starting the next scratch round.
3. Profile the clones at the start of `keeping`. Move values consumed only by the winning allocation into finalization. Keep any data needed by the scratch-starvation check available on each candidate. Never let preparing a second candidate mutate the first one's placements or saves.
4. Compare scratch reuse against constructing fresh buffers for each attempt on generated graphs with spills, wide slots and loops. Force stamp rollover in a small test. Include returns-twice functions, tied assembly outputs, and the final fallback that excludes every value from the scratch pair.

## Measurements and acceptance

`BADC_ALLOC_STATS=1` reports separate scratch rounds and actual colorings. After a completed compilation, colorings must equal rounds plus density trials, callee-save retries and assembly retries. Maxima are per allocation. The [throughput script](../../scripts/compile_throughput.py) keeps the existing scratch-round ceiling and displays the actual coloring count for compilers that provide it.

For Linux x64 SQLite the measured 2,907 rounds expanded to 5,116 attempts. Membership is now prepared 2,726 times. The primary and density orders require 3,928 sorts in total. Future storage changes must preserve placement, save decisions, retry counts and object bytes on the comparison corpus. Measure allocation CPU time and peak memory independently. A lower number of allocations alone cannot establish a runtime gain.
