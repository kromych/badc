# Backend follow-up results

The [plan](next.md) starts at `bb819fcf3d`. Its GCC and Clang comparisons
belong to that baseline. The trials below compare successive badc versions
against the same baseline. Negative changes indicate lower costs.

## Compiler

The [compiler measurements](next-compiler.csv) cover release builds with
`full,codegen_test` on Apple silicon targeting Linux x64. Each compiler
built the same two objects with `-O -c --target=linux-x64 --gnu`,
`BADC_TIME_PASSES=1` and the include paths and defines from
[the performance harness](../../tests/perf/run.py). QuickJS used
`-D_GNU_SOURCE -DCONFIG_VERSION='"0"' -DCONFIG_ALL_UNICODE`. SQLite used
`SQLITE_DEFINES`. The harness checked byte equality of each compiler's
repeated outputs. Each series alternated order, discarded pair zero and
took the median of the five within-pair percentage changes.

The host counters come from macOS `/usr/bin/time -l`. CPU and wall time
are seconds, RSS is MiB, and pass timers are elapsed milliseconds. Other
work on the host can stretch those pass timers. Retired instructions
include parsing and object writing as well as the backend.

| Series | Unit | Retired | Cycles | CPU | Allocation | RSS |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| compact | QuickJS | -2.24% | -2.23% | -2.75% | -7.77% | +1.40% |
| compact | SQLite | -4.23% | -3.61% | -3.87% | -8.65% | +0.88% |
| full | QuickJS | -2.44% | -2.00% | -1.93% | -6.31% | +0.97% |
| full | SQLite | -4.21% | -2.93% | -3.96% | -10.49% | +0.20% |
| selective | QuickJS | -0.73% | -0.90% | -0.96% | -1.66% | +2.49% |
| selective | SQLite | +0.05% | +0.65% | +0.59% | -0.14% | +2.11% |
| large | QuickJS | -0.91% | -0.72% | -1.25% | -2.82% | -3.53% |
| large | SQLite | -1.31% | +0.05% | -0.60% | -2.08% | +5.70% |

The compact series includes sparse save records, reuse of two coloring
buffers, the x64 CSINC bypass and the first compaction rule. The full
series adds the instruction and loop changes through `fdda4bc43d`. The
selective series requires four candidates in each affected block. The
large series drops that per-block restriction at 4,096 function rows.
The size and density checks still apply to the entire function.
The large-function rule at `13455e1303` is the retained version. It saves compiler
instructions on both inputs. SQLite cycles were effectively flat and
its peak RSS rose 5.70% in the paired comparison.

### Why the thresholds changed

The first rule compacted functions of at least 128 rows with at least
one sixteenth dead arithmetic or phis. In the first 25-program sweep
this shortened `stb` by 64 text bytes but added a saved register and a
copy to the noise function. Instructions rose 1.45% and cycles rose
2.77% in six pairs. SQLite and sqlite_bench retired 0.13% and 0.15% more
instructions. Cycles rose 2.09% and 2.15% in the sweep and fell 1.01%
and 0.23% in a second ten-pair run with busy siblings.

The density trial prices a live range partly by the distance between
instructions. Deleting even a few rows can change the spill decision.
The [final rule](liveness.md) requires one eighth of the function
after closure. Below 4,096 rows it preserves blocks with fewer than
four candidates. In the largest functions the accumulated cost of
isolated rows outweighs this benefit in the measured compiler runs.
Static assembly address inputs count as structural operands. A regression
test checks that retaining an isolated row also preserves its input from
another block.

| Function | Compaction off | Initial rule | Final rule |
| --- | ---: | ---: | ---: |
| sqlite3VdbeFindIndexKey | 24,750 | 54,095 | 24,750 |
| sqlite3Insert | 1,304 | 1,622 | 1,304 |
| balance_nonroot | 3,297 | 5,629 | 3,377 |
| sqlite3VdbeExec | 18,829 | 18,829 | 18,829 |
| chacha_block | 155 | 124 | 124 |

These are weighted spill traffic estimates from `BADC_PRESSURE_STATS=1`.
All three columns include the other backend changes. In `balance_nonroot`
the number of spill slots returned from 21 to 19. Its static stack
references still rose by eight relative to the baseline. The final rule
restores the exact baseline text of `stb`. SQLite text changed from
1,066,426 bytes to 1,067,226 with the first rule and 1,066,234 with the
final rule.

## Linux x64 execution

The shared Core i7-8700 ran one worker at nice 15 in a private temporary
directory. The harness selected an available logical CPU by sampling its
load and its sibling's load, then pinned each member of a round to that
CPU. It rotated triples and reversed odd rounds. The [raw results](next-programs.csv)
include warm-up round zero, CPU, sibling utilization, load, user cycles,
retired instructions, CPU milliseconds and driver output. Programs used
`-O -DNDEBUG -q --target=linux-x64` and the per-driver performance harness
flags. Each trial checked output excluding elapsed time before recording
the counters. Percentages use the median of within-round ratios, excluding
round zero. Keep mixed rounds in the overall result.

All 25 programs matched their baseline outputs. The
[text comparison](next-text.csv) covers the complete set. The table
lists only the programs whose text changed. Text bytes are differences.
Wins count pairs with fewer cycles out of six. Quiet and busy count pairs
with sibling utilization at most 10% or at least 90% in both runs,
respectively. The logical CPU was the same within each pair. A displayed
0.00% means the median rounded to zero.

| Program | Text bytes | Retired | Cycles | Wins | Quiet | Busy |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| blake2b | -32 | 0.00% | -0.42% | 5 | 0 | 6 |
| compress | -32 | 0.00% | +0.05% | 3 | 0 | 6 |
| crypto | -32 | 0.00% | -1.90% | 4 | 0 | 6 |
| h2o_vib | -64 | -1.66% | -2.54% | 6 | 0 | 6 |
| horner | 0 | 0.00% | -0.81% | 6 | 0 | 6 |
| packet_filter | -16 | -11.53% | -11.36% | 6 | 0 | 6 |
| spectral_norm | -32 | -13.31% | -15.91% | 6 | 0 | 6 |
| quickjs_bench | -32 | 0.00% | -0.28% | 4 | 0 | 6 |
| sqlite | -192 | +0.13% | +3.34% | 2 | 0 | 6 |
| sqlite_bench | -192 | +0.08% | -4.23% | 5 | 1 | 2 |

The final comparison repeated the two SQLite drivers in nine rotated
triples, with all siblings busy. Compared with the baseline, the
selective rule changed cycles by -0.29% for sqlite and +2.46% for
sqlite_bench. The retained rule changed cycles by +1.47% and +0.34%.
It retired 0.13% and 0.08% more instructions respectively. The sqlite
insert workload lost eight of nine pairs. The two retained runs disagree
on sqlite_bench cycles. The large-function rule keeps the measured
compiler savings at the cost of this SQLite execution regression.

Three SQLite functions changed instruction count between the selective
and retained builds. The bytecode interpreter sqlite3VdbeExec lost nine
static instructions, sqlite3_str_vappendf lost 16 and yy_reduce lost one.
The first place to investigate is the dynamic distribution of the
interpreter's opcodes and branches. Static counts alone do not explain
the increase in executed instructions.

### Which change mattered

* In packet_filter, consuming unsigned comparisons with ADC or SBB
  removed three increment instructions. Retired instructions fell 2.56%.
  Keeping the shared unsigned mixing constant outside both loops brought
  the cumulative decrease to 6.41%. Coalescing the intermediate XOR with
  its accumulator removed one copy per iteration for both strides and
  brought it to 11.53%.
* In h2o_vib, proving the frame and static arrays disjoint let the compiler
  pack ten independent updates as two groups of four and one pair. The
  first variant retired 0.92% fewer instructions. Sharing inputs across
  two ordered row contractions brought the decrease to 1.06%. Folding
  vector memory operands and indexes brought it to 1.66%.
* In spectral_norm, VCVTDQ2PD reads a single 16-byte source for four
  double results. The integer-to-float path handles eight signed lanes.
  Retired instructions fell 13.31%. All six early rounds had busy siblings
  (at least 90%) and cycles fell 15.98%. All nine focused rounds had quiet
  siblings (at most 10%) and cycles fell 0.45%. The two groups differ in
  contention and compiler revision. Keep them separate.
* In compress, disabling branch boundary padding reduced instructions by
  3.95% but increased cycles by 5.84% across six pairs. Capping the
  existing pads at four or eight bytes cost 5.82% and 0.64% more cycles.
  Both caps lost eight of eight compress pairs and won eight of eight
  packet_filter pairs. The default and explicit switch remain unchanged.

### Reading the series

| Series | Variants |
| --- | --- |
| steps | base, carry through `0199d03e42`, alias through the frame proof, rows through `c606d6082e`, and rows with boundary padding disabled |
| focused | base, rows, vec through `8b1bb444e0` and gap through `fdda4bc43d` |
| padding | gap as control, cap4 and cap8 as temporary variants |
| sweep | original is base, final is the full build before the threshold revision |
| isolate | base, plain with compaction off, recent equivalent to gap, and two scheduling probes |
| protected | original is base, final is the selective build |
| retained | original is base, final is the large build |
| sqlite_compare | base, protected with the selective rule and retained with the large rule |

Base always denotes `bb819fcf3d`. In the scheduling probes, a non-inlined
function computes `((a*179 ^ b)*307) + ((c*151 ^ d)*463) + ((d*659 ^ a)*557)`
with unsigned 64-bit arithmetic. The caller sums 35 million calls with
arguments `(k, k+5, k+4, k+3)`. The dependent variant substitutes the sum
so far for the second argument. The isolated probes ran nine pairs each.
Instructions were unchanged and cycles fell 0.84% for dependent calls and
1.26% for independent calls. The independent variant won eight pairs.
The dependent variant won all nine.

## Allocator throughput

* [Region saves](../../src/c5/codegen/ssa/reg_alloc/color.rs) use a sparse
  ordered map. With 10,000 unsaved nodes the allocator avoids 10,000
  empty maps. The containment test covers 12,000 lookups.
* Reuse the rejected coloring's placement and save arrays. The test with
  12 attempts avoids 22 allocations and compares every result with a fresh
  allocation, including stamp wrap.
* Skip the AArch64 CSINC scan and its bitmap on x64. The baseline SQLite
  compilation performed 2,907 scratch rounds.

## Scope of the five changes

1. [Scheduling](../../src/c5/codegen/ssa/pressure_order.rs) considers up to
   16 adjacent integer instructions. It respects dependencies, memory and
   flags, requires a shorter modeled schedule and rejects increases in
   either bank's peak. This estimate cannot guarantee a spill-free result.
2. [Affine loop transformation](../../src/c5/codegen/passes/vectorize/rows.rs)
   interchanges already unrolled columns with a tile of two adjacent
   rows. It preserves FMA order per row. It handles one eligible contraction
   per function, 4 to 32 columns and even row counts from 2 to 1,024.
   Odd, empty and potentially aliasing cases keep the original loop.
   General polyhedral dependence analysis remains outside this pass.
3. [Partial redundancy elimination](../../src/c5/codegen/passes/cse.rs)
   considers the first eligible integer operation of an acyclic join.
   It scans at most 32 instructions on direct incoming jumps, inserts
   missing work only on the corresponding path and checks pressure.
4. [Rematerialization](../../src/c5/codegen/ssa/remat.rs) reuses positions
   where the integer bank was full. It splits cheap local constants and
   addresses near their next use. Resolver calls and hotter loop copies
   remain excluded.
5. [Machine copy tracking](../../src/c5/codegen/ssa/code_buf.rs) reuses transitive whole-register equality and
   unchanged spill contents across unrelated moves. The x64 emitter can
   replace zero-displacement LEA with a copy and fold a sole adjacent
   vector load when address lifetime, alignment and access semantics permit.

## Validation

* The library suite passed 6,204 tests with four ignored. The 19 scaling
  tests also passed serially. The isolated test tree kept temporary files
  inside the worktree. Fixtures that use macOS IPC, process priority
  and LLDB ran with host access. Clippy passed with warnings denied for
  `full,codegen_test` library and test targets. The library built with
  default features disabled.
* All 84 optimized compilations with `--verify-ssa` and
  `BADC_VERIFY_ALLOC=1` passed. These covered seven drivers
  (packet_filter, h2o_vib, spectral_norm, compress, crypto, sudoku and
  h2o_rhf), Linux x64 and AArch64, default and five-register banks
  (`BADC_MAX_GPR=5 BADC_MAX_FPR=5`), and default, disabled and forced
  compaction.
* The i7 ran the signed conversion extremes, 13 unsigned input cases with
  a wrapping counter, vector lengths from zero through 65 and a scalar
  contraction reference for lengths zero through 12. These complement the
  row pass unit tests for matching and rejected shapes.
* Regeneration covered 1,865 fixtures, with 30 skipped by the generator.
  Both snapshot budgets passed. Against `bb819fcf3d`, 69 SSA files and
  37 assembly listings changed. The [listing deltas](next-assembly.csv)
  use the instruction, memory, save and frame counts from
  [snapshots.py](../../scripts/snapshots.py). Frame changes are bytes.
  Zero-count deltas can still mean different register assignments,
  operation ordering or addressing modes.

| Target | Changed listings | Instructions | Memory accesses | Prologue saves | Frame bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| x64 | 30 | -345 | -30 | -1 | -32 |
| AArch64 | 7 | +29 | -28 | 0 | 0 |

The x64 AVX floating, AVX2 permutation and GNU vector arithmetic listings
shed 92, 66 and 88 instructions. Two x64 functions each lost 16 bytes
of frame space. The three AArch64 seeded NEON listings added 58 static
instructions in total. Their guarded loops carry the random number state
in a register and write it back at exit. The other four AArch64 listings
offset 29 of those instructions. The static counts do not establish an
ARM64 runtime speedup.
