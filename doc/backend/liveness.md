# Eliminate dead computations across loop back edges

## Problem and current fix

A loop computing both a sum and an unused hash can retain the entire hash recurrence. The phi reads the hash update and the update reads the phi. Waiting for either reference count to reach zero misses the cycle. A loop planner that requires each header phi to be a supported reduction then rejects the sum.

[Live-use counting](../../src/c5/codegen/ssa/operands.rs) now starts at terminators and instructions whose effects must execute. A live read increments the definition's count. Its first read schedules the operands of a pure operation or phi. Only the root scan visits the operands of an effectful operation, even when its result also has readers. Each live edge contributes once. The worklist handles cycles without recursion and takes linear time in instructions, operand edges and blocks.

[Loop planning](../../src/c5/codegen/passes/vectorize/loop_vec.rs) skips dead users and carries inactive header phis separately. Their original inputs dominate the new vector exit and supply a valid value there. This maintains one input per predecessor both with a guarded scalar tail and when all iterations run in the vector loop. Allocation discounts no-place phi inputs only for live phis.

## Demand and liveness

Keep *value demand* separate from register liveness at a program point. The first tells a consumer whether an instruction's operands are needed. The second establishes interference, including edge uses. Derive both decisions from the same operand semantics. Leave instruction IDs intact when an emitter may still consult an otherwise unused constant, address or shift. Never remove an observable operation solely because its result has no uses.

[Operand demand](../../src/c5/codegen/ssa/operands.rs) exposes `reads_operands` for a single instruction and `operands_read` for the entire function. Loop planning, interference construction and pressure estimation use this predicate. Index folding and effect-free call elimination use the corresponding live counts. A dead floating phi cannot discount the live use of a shared literal.

## Physical deletion before allocation

At `-O`, [compaction](../../src/c5/codegen/ssa/tape.rs) runs after final addressing rewrites and before allocation constructs fold plans. It skips functions shorter than 128 rows. In functions with fewer than 4,096 rows it also keeps blocks with fewer than four deletion candidates intact. At least one eighth of the function must remain removable after preserving structural references. A diagnostic build with `codegen_test` accepts `BADC_COMPACT_DEAD=0` to disable the pass or `BADC_COMPACT_DEAD=1` to bypass the size and density thresholds. The pass is timed as `ssa::tape::compact_dead` and participates in `--verify-ssa`.

Only unneeded binary arithmetic, negations and phis are candidates. Starting from the other rows and every live result, the pass follows all structural operands, including inline assembly address arguments that the encoder revisits after the runtime operand walk skips them. It maps old block boundaries to the remaining rows and renumbers operands, terminators, source positions, width marks and relocations together. The regression test removes 4,096 negations, keeps the PC-relative load and its relocation, and checks that a second run removes nothing.

The [compaction trials](next-results.md) show how small deletions can change the density order used in a spill retry. Compare spill traffic and saved registers alongside the compiler work saved during allocation and emission. Check the entire recurrence length range, including zero and vector tails, and retain the control that returns the hash. Timing a dead chain alone misses the added structural walk in functions with very little dead code.
