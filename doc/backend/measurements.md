# Backend measurements

The comparison starts at `6f94966813` and ends at `7acc4311e9`. Both include the earlier fixes listed in the [architecture overview](README.md). These results isolate the subsequent implementation of the five designs. The [ARM64 follow-up](arm64-trials.md) measures later instruction selection changes separately.

## Generated code

Six of the eight Linux objects were byte-identical. This includes both targets for `h2o_vib` and `rk_implicit`, and the x64 builds of QuickJS and SQLite. Both changed ARM64 objects use more W-register destinations. Writing the low word also clears the high half and can save a separate move.

| ARM64 translation unit | Original text bytes | Final text bytes | Functions changed |
| --- | ---: | ---: | --- |
| QuickJS | 674,688 | 674,684 | `js_math_imul` uses a word multiply |
| SQLite | 972,724 | 972,716 | `sqlite3AlterBeginAddColumn` and `jsonbValidityCheck` each lose a move. `jsonAppendPathName` changes add width at the same size. |

The [separated-use regression](../../src/c5/tests/perf_codegen.rs) places five volatile stores between the producer and reader. Each function went from eight instructions to seven. The two sums use extended-register ADD, and the product uses a word multiply. A separate driver checked each function on 200,000 inputs, including the stored values. On x64, 48 executable checks of packed stores, loads and a shared assembly condition passed across both alignment policies.

| ARM64 dependent calls | Original ns/call | Final ns/call |
| --- | ---: | ---: |
| Signed index | 0.995 | 1.005 |
| Unsigned index | 1.013 | 1.070 |
| Masked multiply | 1.413 | 0.994 |
| Four-word update, identical bytes | 4.115 | 4.313 |

These are median process CPU times for nine rounds of three million calls after one warm-up. Each pair alternated order. The Linux leaf functions ran natively on Apple silicon from relocation-free text. The identical update also shows timing variation. The multiply had the clearest improvement. The two index results establish a size saving only.

The four-word update was byte-identical across all eight configurations. Default instruction counts stayed at 44 on Linux and Windows x64 and 32 on Linux ARM64. With seven fixed registers Linux x64 used 46 instructions and Windows x64 used 50. With the two-register test limit the counts were 47, 46 and 38 for Linux x64, Windows x64 and Linux ARM64. None spilled. All 1.6 million comparisons of the return and updated memory passed. The x64 functions ran under Rosetta.

## Work and retention

The x64 SQLite build still performed 2,726 allocations, 2,907 scratch rounds and 5,116 colorings. The latter include 1,202 density trials and 1,007 callee-save retries. Scratch rounds no longer clone the entire base constraint array. The twelve synthetic graphs compare fresh and reused storage, including stamp rollover.

For [operand diagnostics](counts.md), the first instrumented build at `c656487f5f` supplies the retention baseline. The measured x64 SQLite counts reached 262,088 raw and 262,088 live bytes after inlining, then 1,600,976 raw and 1,612,168 live bytes after vectorization. Releasing the function's tables after its last allocation reduced final retained capacity to zero for both translation units.

| x64 unit | Raw rows scanned | Live rows scanned | Rows copied | Retained bytes after allocation, before release |
| --- | ---: | ---: | ---: | ---: |
| QuickJS | 4,188,713 | 8,910,484 | 1,344,143 | 3,049,700 |
| SQLite | 5,687,108 | 9,620,610 | 1,914,348 | 3,250,408 |

The row counts were unchanged between those two diagnostic builds. Retained vector capacity and peak process memory measure different things. SQLite CSE accepted 3,446 proposals and declined 11,161. Its highest observed pressures were 50 integer values and three FP values. Pressure is measured before coloring.

## Compiler cost on a shared host

Both release builds used the same directory, Rust 1.100.0 and the features `full,codegen_test` on Apple silicon. The target column refers to the generated Linux object. The process counters describe the native compiler. Each invocation used `-O -c` with `BADC_TIME_PASSES=1` on the vendored implementation files. The harness checked each object against its first build in the same configuration.

The first comparison cycled through all six orders of the original, default and compacting builds, discarded the warm-up and retained five trials. The percentages below are medians of within-trial changes. CPU time includes user and system time. The last two columns come from a separate counter run using all three cyclic orders, one invocation at a time. The counters cover the entire process, including the front end.

| Target and unit | Wall | CPU | Peak RSS | Retired instructions | Cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| x64 QuickJS | +2.7% | +0.6% | −2.4% | −0.53% | −0.80% |
| x64 SQLite | +11.9% | +3.6% | −3.4% | −0.44% | −1.93% |
| ARM64 QuickJS | +0.7% | −0.3% | −0.9% | −0.26% | −0.73% |
| ARM64 SQLite | +1.8% | +2.0% | −5.7% | −0.34% | +0.01% |

A second x64 series alternated the two defaults in pairs, with one warm-up and five measured pairs. QuickJS used 0.59% fewer instructions and 1.74% fewer cycles. SQLite used 0.43% fewer instructions and 1.04% fewer cycles. Wall time fell 2.2% and 1.3% respectively. The sign of both elapsed-time comparisons changed between runs. Retired instructions fell in all 22 pairs across the two counter series. The small reduction in compiler work is reproducible here. Elapsed time is too variable for a general speed claim.

### Physical deletion experiment

The following deltas compare `BADC_COMPACT_DEAD=1` against the new default. Allocation and CPU are from the five measured trials and retired instructions from the three counter trials. Allocation time is elapsed time within the pass. The CPU column includes the cost of rebuilding the tape.

| Target and unit | Rows removed | Allocation | CPU | Retired instructions | Text bytes changed |
| --- | ---: | ---: | ---: | ---: | ---: |
| x64 QuickJS | 45,389 | −10.9% | −3.3% | −1.94% | −128 |
| x64 SQLite | 74,896 | −9.7% | −2.1% | −4.30% | −672 |
| ARM64 QuickJS | 46,922 | −7.2% | −1.9% | −1.85% | +8 |
| ARM64 SQLite | 76,911 | −9.4% | −5.1% | −3.75% | −92 |

All 12 pairs retired fewer instructions. Compaction still changes value IDs, some allocation choices and machine code. It remains opt-in pending broader execution and snapshot comparisons, especially on small functions where little work can be removed.

## Validation

* The library suite passed 6,170 tests with four ignored. All 19 scaling tests passed in a separate serial run. The minimal library check and Clippy with `-D warnings` passed.
* Regenerating SSA and assembly for 1,895 inputs matched all 1,865 applicable fixture groups. Thirty were skipped. Four ARM64 listings lost five instructions in total. Two SSA dumps changed only unplaced rows. A trial pressure rule added work in three x64 fixtures. Separating the hard preserved-register limit from the extra recomputation margin restored all three listings and SSA dumps.
* Both the default and opt-in paths passed 24 compilations with `--verify-ssa` and `BADC_VERIFY_ALLOC=1`. The sum with a dead recurrence matched a reference for lengths 0 through 4,096 on both targets. A second driver returned the live hash and sum and checked all 4,097 lengths in both modes.
