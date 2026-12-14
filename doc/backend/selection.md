# Target instruction selection and flag effects

## Problem and current fix

The x64 emitter can lower a packed store to byte stores interleaved with shifts. A packed load can use shifts and ORs. A comparison followed by either sequence and a branch must preserve the boolean across those arithmetic instructions. The old code treated every load and store as preserving flags. In the failing store, comparing 1 with 0 and then storing 0 made the branch behave as if the operands were equal.

[The allocator](../../src/c5/codegen/ssa/reg_alloc.rs) now ends a flag window at an x64 load or store with a nonzero alignment bound. This covers ordinary branches, selects, a shared inline-assembly condition and [flag_steps](../../src/c5/codegen/ssa/emit_common.rs). It also excludes some packed accesses that lower to a single move when strict alignment is disabled.

## Proposed interface

Move `SelectionPlan` and the matching routines out of the allocator into `ssa/selection.rs`, with a target-specific module for each ISA. Supply target, ABI, strict alignment, CPU features and reserved registers from the lowering context to every allocation path, including speculative allocation in LICM and range splitting.

Resolve a candidate in two stages. Before coloring, record its SSA inputs, required widths, implicit register uses and any constraints on operand placement. After coloring, choose the legal encoding and record both producer and consumer sites in the plan. A failed match retains the ordinary materialized value. An encoding that changes which operands are read must expose those reads before liveness or request a fresh allocation.

Represent flag effects as preservation, definition of a particular condition, or clobber. Unknown sequences clobber. For a shared condition, account for each read, edge move, scratch sequence and intervening emitted instruction. Stop at a join unless the predecessor and edge are proven unique and safe. Derive the classification of a split memory operation from the same access decomposition used by [the x64 emitter](../../src/c5/codegen/x86_64/emit/mem.rs). In checking builds, compare the declared effects with the effects of the emitted instructions.

## Implementation sequence

1. Extract the existing flag-window logic without changing decisions. Add a test matrix for comparisons, load tests, assembly flag outputs, multiple selects, conditional branches, and phi moves that materialize zero.
2. Thread the target options through all allocation attempts. Use the shared memory-access decision for strict and relaxed alignment. Keep the conservative guard for unclassified cases.
3. Move the x64 condition matches into the new module. Keep per-attempt decisions separate from immutable candidates. Emitters consume the chosen form and verify the condition producer is still valid.
4. Migrate ARM64 [extended index](../../src/c5/codegen/aarch64/emit/inst.rs) and [word mask](../../src/c5/codegen/aarch64/emit/arith.rs) folds one at a time. Record the sole live user during analysis. Replace the four-ID lookahead only after checking widths, other folded users and physical placement.

**Acceptance.** Run the alignment cases from `x64_split_memory_access_ends_a_flag_window` with both policies and verify returned values and memory. Ordinary aligned moves retain fusion. Every folded producer has a consuming encoding, and no intervening clobber reaches a flag read. Require byte identity for extraction commits. Measure any newly enabled folding separately.
