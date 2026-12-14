# Reuse register-allocation data across retries

## Current boundary

[The allocator](../../src/c5/codegen/ssa/reg_alloc.rs) solves liveness, builds interference over individual values, and coalesces compatible classes. A scratch round applies additional exclusions. That round can try a different spill priority, withhold an expensive callee-saved register, or widen an assembly reservation. The graph is unchanged in each of these cases.

| Lifetime | Owner | State |
| --- | --- | --- |
| One SSA revision and target | `RoundInput` and `ColorPlan` | Interference, class membership, bank and hint data, widths, primary order and lazy density order |
| One scratch round | `RoundInput::keeping` | Accumulated scratch exclusions, per-root overrides and copy-on-write assembly sites |
| One coloring attempt | `ColorWork` | Reusable placement buffer, holder list, spill and neighbor marks |
| A candidate that may win | `Coloring` | Owned places, spill count and save decisions |

The split above is implemented. Every attempt begins with empty placements. Stamps separate neighbor and spill marks across attempts and a wrap check clears both arrays. Density ordering is built only on the first spill. Both orders break ties by value ID. A graph, bank, membership, hint or cost change requires a new plan.

## Retry boundaries

[The colorer](../../src/c5/codegen/ssa/reg_alloc/color.rs) borrows the base constraints. `RetryMasks` adds exclusions for touched roots and two bank-wide masks. Reset clears only the touched entries and the two masks. Assembly retries can grow the exclusions without changing the graph. A different spill order uses the same class membership and hint data. Rebuilding any of those inputs requires a new plan.

`RoundTables` owns the fold data, floating constants, widths and last uses. Each scratch check can inspect them on the allocation it is checking. A rejected allocation gives the tables back before the next round. The winning allocation alone takes the block weights and test hints. Coloring candidates still own their placements and saves independently.

The rollover test compares fresh and reused storage on twelve generated graphs, including spill slots of different widths and exclusions on slot sharing. For a retry policy change, also exercise tied assembly operands, returns-twice functions, and the scratch-pair fallback.

## Measurements and acceptance

`BADC_ALLOC_STATS=1` reports separate scratch rounds and actual colorings. After a completed compilation, colorings must equal rounds plus density trials, callee-save retries and assembly retries. Maxima are per allocation. The [throughput script](../../scripts/compile_throughput.py) keeps the existing scratch-round ceiling and displays the actual coloring count for compilers that provide it.

For Linux x64 SQLite the measured 2,907 rounds expanded to 5,116 attempts. Membership is now prepared 2,726 times. The primary and density orders require 3,928 sorts in total. Future storage changes must preserve placement, save decisions, retry counts and object bytes on the comparison corpus. Measure allocation CPU time and peak memory independently. A lower number of allocations alone cannot establish a runtime gain.
