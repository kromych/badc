# ARM64 trials on a shared host

Two earlier decisions depended on time alone. Repeating the original programs with per-process counters gave a different reason to reject one change and suggested a better instruction sequence for the other. The two compiler changes are `efb3e2c458` and `78b98a352a`. The baseline for this follow-up is the compiler in [the five-design comparison](measurements.md) at `7acc4311e9`.

## SHA-512 rotates

In [crypto.c](../../tests/perf/crypto.c), folding a 64-bit rotate into a logical instruction removed nine of 203 instructions from the SHA-512 block routine, including two stack accesses. Six EORs took a rotated input. In the main round, two of those EORs read the previous result in sequence. Standalone rotates can execute independently.

The earlier elapsed medians were 158.24 and 164.67 ms. In the repeat, median paired elapsed time was unchanged at the timer's resolution. The executable retired 7.94% fewer instructions, but the process used more cycles in every pair, from 2.39% to 6.19% more, with a median of 3.80%. Each run returned the same checksum. A rebuild with the architecture changes produced exactly the same text as each original variant. BLAKE2b text stayed identical between the two builds. The compiler keeps separate rotates here. A future policy could distinguish independent consumers from chains.

## Four-word update

For a 32-bit unsigned state word `x`, the first step computes the following expression.

```c
((x & 0xfffffffeu) << 18) ^ (((x << 6) ^ x) >> 13)
```

Writing the shifted XOR into a W register truncates the result before the right shift. The right-hand side occupies 19 low bits. The original AND forces the left-hand side to leave those bits clear. BFXIL can overwrite them directly when the destination already holds the left-hand side.

```asm
lsl   w2, w1, #18
eor   w1, w1, w1, lsl #6
bfxil w2, w1, #13, #19
```

In the four-word example, three joins satisfy the register constraint. The fourth keeps its shifted XOR. The result uses 100 bytes, down from 128. With the two-register limit, it uses 132 bytes, down from 152. Neither configuration spilled before or after the change. The compiler checks the field widths, live readers, placements and observation of high bits in the [selector](../../src/c5/codegen/ssa/selection/aarch64.rs). The [shift pass](../../src/c5/codegen/passes/shifted_operand.rs) moves a word mask across an AND, OR or XOR only when the other input is the same zero-extended value.

### Runtime

These are medians of paired percentage changes against the 32-instruction function on Apple silicon. Each row uses 12 alternating pairs after one warm-up. Each timed invocation runs 40 million calls. The dependent test adds the running checksum into the next state. The throughput test cycles through 16 independent states. Linux ARM64 function bytes run natively in a Mach-O wrapper. Both entry points have 64-byte alignment. Retired instructions include the driver.

| ARM64 implementation | Instructions in function | Dependent retired | Dependent cycles | Independent retired | Independent cycles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Shifted EOR alone | 28 | −9.93% | +1.85% | −10.18% | −1.33% |
| EXTR trial | 24 | −19.82% | −0.29% | −20.39% | −12.81% |
| BFXIL trial with a final move | 25 | −17.38% | −6.43% | −17.84% | −15.93% |
| Compiler output with three BFXILs | 25 | −17.39% | −5.33% | −17.83% | −15.39% |

The EXTR and BFXIL trials were hand-assembled during a release build. The final comparison used compiler output with no concurrent build from this worktree. Cycles fell in all 24 measured pairs, by 4.51–5.97% for dependent calls and 9.00–20.88% for independent states. Elapsed time fell in only seven of twelve pairs in each workload. This measures an isolated function on one processor. It does not estimate a whole-kernel speedup.

## Benchmark drivers

[Packet filter](../../tests/perf/packet_filter.c) lost four instructions in `fill_stream`, which runs before the benchmark timer starts. [Compression](../../tests/perf/compress.c) lost two instructions in shifted additions. The native executable sizes below measure Mach-O text, including alignment. The Linux sizes measure ELF object text.

| Driver | Linux ARM64 bytes | macOS ARM64 bytes | Process cycles, median change and range | Benchmark timer, median change and range |
| --- | ---: | ---: | ---: | ---: |
| Packet filter | 996 → 980 | 1,392 → 1,376 | +0.76% (−5.38% to +9.02%) | +7.59% (−18.12% to +55.71%) |
| Compression | 25,964 → 25,956 | 26,852 → 26,836 | +0.56% (−1.15% to +1.57%) | −0.94% (−15.09% to +12.85%) |

Both native drivers passed their own checks and produced identical checksums in eight alternating pairs after a warm-up. Neither shows a consistent runtime improvement. The other 23 Linux ARM64 benchmark objects and the separate QuickJS and SQLite implementation objects matched byte for byte. All 25 drivers compiled with SSA and allocation verification. The QuickJS driver comparison covers its own translation unit.

## Compiler work

A separate series rotated three builds in order, one compiler process at a time. Across three trials of each ARM64 translation unit, the two new folds together changed the median paired instruction count by +0.032% on QuickJS and +0.004% on SQLite versus `7acc4311e9`. Cycle deltas ranged from −0.07% to +2.16% and −0.90% to +0.94% respectively. The gains measured above belong to the generated code. Against the pre-migration compiler at `6f94966813`, the final compiler still retired 0.37% fewer instructions for QuickJS and 0.23% fewer for SQLite, with all six pairs lower.

## Checks

* The emitted update matched Clang on one million inputs, including the returned value and all four stores. Register-limit and ABI checks covered 200,000 inputs in each of eight configurations in both default and compacting modes.
* A generated set of 496 expressions varied the shift, masking, overlap, arithmetic operator and observed width. In each register configuration, the selector used 90 BFXIL instructions. All 2,031,616 results and affected stores per configuration matched Clang.
* Five shifts followed by a word mask dropped from three to two instructions per function, including the return. Eleven positive and control functions passed 2.2 million comparisons per mode. Right shifts retain the X form because they can move bits down from the upper half.
* Five ARM64 snapshot listings lost 17 instructions. Twelve EORs, four ORRs and one ADD switched to W registers. Each replaced a full-width operation followed by a move to clear the upper half. No SSA or x64 listing changed in this follow-up.
* Regeneration matched all 1,865 applicable fixture groups out of 1,895. The final library run passed 6,174 tests with four ignored. The separate serial run passed 19 scaling tests. The minimal library build and Clippy with `-D warnings` passed.
