# Target instruction selection and flag effects

## Problem and current fix

The x64 emitter can lower a packed store to byte stores interleaved with shifts. A packed load can use shifts and ORs. A comparison followed by either sequence and a branch must preserve the boolean across those arithmetic instructions. The old code treated every load and store as preserving flags. In the failing store, comparing 1 with 0 and then storing 0 made the branch behave as if the operands were equal.

## Ownership and timing

[Selection](../../src/c5/codegen/ssa/selection.rs) receives a context carrying the target, fixed registers and native options. Loop hoisting and live-range splitting pass that same context into speculative allocations. The test-only allocation helper defaults to conservative alignment. The target still supplies the ABI and the architecture's baseline ISA.

The planner runs against a coloring. An encoding that redirects a read must either account for it before liveness or prove that the original physical value survives. The allocator owns scratch exclusions and register assignments. Selection records flag sources, the widths of sign extensions, conditional increments and the operand pairs for bitwise complements. The emitter reads these decisions from the chosen allocation.

## Flag windows

[The x64 matcher](../../src/c5/codegen/ssa/selection/x86_64.rs) classifies integer and floating-point comparisons, in-place masks, memory comparisons and assembly conditions. It rejects a full-width load test for a low-word reader. A selected instruction can preserve flags, define the condition for a specific SSA value or clobber them. A single-bit ARM64 branch tests a register directly.

The branch and select scans require every reader to be accounted for. A shared assembly result may cross one unconditional edge with a unique predecessor and no phi moves. A zero-valued floating-point phi income can force an integer XOR at the branch, so it blocks x64 fusion. The packed-access decision uses the strict-alignment policy and the same access unit as [memory emission](../../src/c5/codegen/x86_64/emit/mem.rs). Split stores and loads conservatively end a window. A relaxed move can keep it open.

[The machine-code tests](../../src/c5/tests/perf_codegen.rs) decode both policies, check the save and retest around split accesses and inspect the instructions between the flag producer and branch in three relaxed cases. The shared assembly case covers a conditional move followed by a branch. The checks cover these generated sequences, without assuming that SSA verification can validate machine flags.

## ARM64 in-place arithmetic

[The ARM64 planner](../../src/c5/codegen/ssa/selection/aarch64.rs) records same-block producer and consumer IDs from the original live counts, before allocating discounts to folded operands. It resolves the sparse candidates when preparing the winner for emission, using the actual placements, remaining readers and high-bit observation.

* An extended index and its input must share a register. The only live sum must read the full result and accept the index shift.
* A word arithmetic result and its mask must share a register. No other use can observe the producer's upper half. The lowering must support a word write and the mask must have no separate flag-setting job.

The producer and consumer consult the same entry. Failure leaves ordinary materialization in place. A test places the reader eight IDs after the producer, twice the range of the former search. Other cases cover a second reader, incompatible placement and a fused mask.

### Word shifts and bit-field insertion

A shifted-register ADD, SUB, AND, ORR or EOR can absorb the final word mask if its left shift is between one and 31. Right shifts may move bits across the word boundary. They keep the full input width.

For two disjoint fields, the selector can replace a mask, left shift and shifted OR, XOR or ADD with a shift and BFXIL. The right operand must have a clear upper word. The left mask must leave exactly the bits supplied by the right shift clear in the result. The mask and shift have one live reader each. Both intermediates and the final result must use the same general-purpose register in the same block. A reader that needs the high word disables the fold.

The selector records all three decisions together. It shifts at the original mask, skips the superseded left shift and inserts the field at the original join. Neither input is needed beyond its original last use. See the [ARM64 measurements](arm64-trials.md) for the dependency and throughput checks.
