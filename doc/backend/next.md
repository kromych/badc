# Backend implementation plan after bb819fcf3d

The [implementation report](next-results.md) records what landed, the measured effects and the experiments that were dropped.

## Baseline to retain

On 14 December 2026 the Linux i7-8700 ran the x64 programs from f5ce700654
and bb819fcf3d and the reference programs from GCC 16.2.1 and Clang 23.1.5.
The harness used tests/perf/run.py flags, -O for badc, -O2 for the other
two, -DNDEBUG for all, no extra ISA options. Each comparison used the same
logical CPU within a round, serial execution at nice 15, one warm-up, then
alternating pairs or rotated triples. Ratios are medians of per-round
changes in user cycles or retired instructions. Positive costs more.

| Program | Cycles vs f5ce700654 | Retired vs f5ce700654 | Cycles vs GCC | Cycles vs Clang |
| --- | ---: | ---: | ---: | ---: |
| packet_filter | -4.20% | -3.70% | +18.30% | +17.98% |
| h2o_vib | identical text | identical text | +11.46% | +11.59% |
| h2o_rhf | -0.09% | 0.00% | +13.37% | +1.57% |
| spectral_norm | -14.26% | -49.93% | -1.02% | -2.55% |
| compress | +0.42% | +2.06% | -18.41% | -0.74% |
| sudoku | -2.35% | 0.00% | -20.23% | -12.05% |
| crypto | +0.02% | +0.03% | -60.65% | -21.15% |

All 25 drivers agreed on output. Fifteen retained identical executable
text. Each changed program ran 14 measured pairs. Each reference ran six
triples. Both packet_filter and h2o_vib lost every reference pair.
The [per-pair data](x64-pairs.csv) includes the two sibling busy percentages.
For example, SQLite compilation saved about 4.1% cycles in both quiet pairs
and changed by -0.01% and +0.22% in the two busy pairs. Keep mixed pairs
in the overall result. Use <=10% and >=90% for quiet and busy subsets.

For the compiler, the original to final comparison used five triples on
the same machine. QuickJS and SQLite retired 4.97% and 4.75% fewer
instructions, with cycles down 6.94% and 0.11%. From the architecture
baseline 6f94966813 alone, instructions rose 0.22% and 0.33% and cycles
rose 0.68% and 1.88%. Both x64 application objects kept the same text
through these architecture changes. The compiler used release builds with
full,codegen_test, -O -c --target=linux-x64 and BADC_TIME_PASSES=1.
Pass timers include preemption. The shared host reached a load of 65.

## Compiler work

1. In ssa/reg_alloc/color.rs allocate region maps only when saving around
   a region. Recycle the losing candidate's placements and saved bits for
   the next attempt. Clear state before reuse and never alias the winner.
   Test nested spans, retries, stamp wrap and exact placements. SQLite has
   5,116 colorings for 2,726 allocations, including 1,202 density and
   1,007 callee-save retries.
2. Keep target-specific scans out of other targets in ssa/selection.rs.
   Check both architectures and fixed-register configurations.
3. Use [the physical compaction experiment](measurements.md) before
   allocation when enough dead arithmetic survives. On the Apple silicon
   host targeting x64 it removed 45,389 and 74,896 rows, saving 10.9% and
   9.7% elapsed allocation time and 3.3% and 2.1% compiler CPU respectively.
   Measure small bodies separately. Preserve structural references, width
   marks, source positions and relocations. Check all snapshots and
   execution with and without compaction before adopting a default.

## Generated instructions

1. The first timed packet loop contains 26 x64 instructions at 0x782..0x7ee
   versus Clang's 22 at 0x401360..0x4013c9. Both references keep the
   mixing key outside the loop. Test invariant materialization with a
   register budget. Recognize a select of x and x+1 from a sole unsigned
   comparison. Use the carry flag directly, guard threshold wrap, preserve
   width and reject other flag consumers. Coalesce the hash update when
   its old value dies. Check both strides and both conditional outcomes.
2. In tests/perf/h2o_vib.c apply_H, mode 2 has ten independent scalar
   load/FMA/store groups. Mode 3 feeds ten FMAs to one accumulator.
   Vectorize independent destinations and overlap independent rows
   with the same order per sum. Include short trips and alias checks.
3. In passes/vectorize/target_ops.rs replace two half conversions, a
   shuffle and a join by VCVTDQ2PD ymm,xmm when available. Check signed
   extremes and lane order. The earlier spectral_norm gain cost 608 bytes.
4. Compression lost 32 text bytes but retired more instructions in all
   measured pairs. Compare loop padding enabled and disabled, count
   executed alignment instructions and test the cost of shorter pads.
   Retain the explicit branch-boundary option. A difference in section
   size alone cannot identify the cause.
5. Combine vector loads with their sole consuming arithmetic instruction
   and fold the byte index where legal. Check load width, alignment,
   address lifetime, volatile and atomic semantics, intervening effects
   and the fallback when a value has several readers. Compare object
   code for sums, dot products and elementwise array operations.

## Five broader changes

1. **Pressure-aware scheduling.** Extend ssa/pressure_order.rs with a
   bounded ready list for independent chains. Track dependencies and
   per-bank headroom, keep effect and fault boundaries, and reject orders
   increasing spills. The earlier avc_lookup hash study compared two
   schedules of the same 33 x64 instructions. LLVM-MCA estimated 10.04
   to 9.56 cycles on Skylake and 12.71 to 12.76 on Zen 3. Test native
   dependent and independent chains before making a target-wide rule.
2. **Affine loop transformations.** Recognize rectangular, constant-stride
   nests. Require independent writes and invariant bounds. Interchange
   dimensions to reach contiguous elements, tile the output range and
   unroll and jam adjacent rows within the register budget. Handle the
   remainder and zero trips. Keep the original for unknown dependences
   and preserve strict floating-point reduction order. Start with mode 2
   and mode 3 above. Compare the reference with odd dimensions too.
3. **Partial redundancy elimination.** Extend dominator CSE to joins where
   a pure integer expression is available on some incoming paths. Insert
   missing evaluations only on their edges and merge through a phi.
   Respect SSA marks, dominance and pressure. Skip speculative traps,
   memory, critical edges without a safe insertion point and loops with
   unknown availability. Test both paths and absence of duplicate work.
4. **Pressure-aware rematerialization.** Extend ssa/remat.rs beyond calls
   to expensive live ranges crossing a full register bank. Split near the
   next use only for cheap, self-contained constants and addresses. Preserve
   symbol identity. Exclude TLS resolver calls and recomputation in hotter
   loops. Measure stack traffic with default and restricted pools.
5. **Post-allocation peepholes.** Inspect actual assigned operands before
   emitting bytes. Remove redundant register copies, reloads of unchanged
   spill slots and repeated address setup where the source survives.
   Respect narrow writes, upper lanes, flags, aliases and scratch use.
   Clear facts at control-flow and effect boundaries. Test tied operands,
   assembly clobbers and joins. Compare instruction and spill counts.

## Validation and sequencing

Land independent changes with their evidence. Use release builds from
the same directory, compare the immediate parent and the retained baseline,
and report compiler work separately from generated-program cycles.
Exercise the SSA and allocation verifiers, tiny register pools, the library
and scaling suites, and scripts/snapshots.py. Inspect each changed listing
and record the reason. Keep rejected experiments and measured regressions
in the results so the next review can start from the evidence.
