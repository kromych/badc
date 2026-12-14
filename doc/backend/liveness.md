# Eliminate dead computations across loop back edges

## Problem and current fix

A loop computing both a sum and an unused hash can retain the entire hash recurrence. The phi reads the hash update and the update reads the phi. Waiting for either reference count to reach zero misses the cycle. A loop planner that requires each header phi to be a supported reduction then rejects the sum.

[Live-use counting](../../src/c5/codegen/ssa/operands.rs) now starts at terminators and instructions whose effects must execute. A live read increments the definition's count. Its first read schedules the operands of a pure operation or phi. Only the root scan visits the operands of an effectful operation, even when its result also has readers. Each live edge contributes once. The worklist handles cycles without recursion and takes linear time in instructions, operand edges and blocks.

[Loop planning](../../src/c5/codegen/passes/vectorize/loop_vec.rs) skips dead users and carries inactive header phis separately. Their original inputs dominate the new vector exit and supply a valid value there. This maintains one input per predecessor both with a guarded scalar tail and when all iterations run in the vector loop. Allocation discounts no-place phi inputs only for live phis.

## Proposed boundary

Keep *value demand* separate from register liveness at a program point. The first tells a consumer whether an instruction's operands are needed. The second establishes interference, including edge uses. Derive both decisions from the same operand semantics. Leave instruction IDs intact when an emitter may still consult an otherwise unused constant, address or shift. Never remove an observable operation solely because its result has no uses.

## Implementation sequence

1. Give consumers a named query for whether an instruction reads its operands. Use it in loop planning, interference construction and pressure estimation. Audit `live_reads` in index folding and effect-free call elimination separately because it currently retains reads through phis.
2. Test roots covering volatile loads, effectful calls, inline assembly, atomic operations and floating-point environment access. Test a live and a dead recurrence sharing a load. Include a dead floating phi and a live ordinary use of the same literal.
3. Evaluate physical deletion only after the final consumer of folded SSA metadata. Use [tape rebuilding](../../src/c5/codegen/ssa/tape.rs) to remap operand IDs, source positions and relocations. Start with an opt-in experiment on long chains of dead arithmetic. Keep logical elimination if rebuilding costs more than later walks save.
4. Compare the existing guarded and fixed-trip vector tests with lengths around zero, the vector width and the scalar tail. Return the recurrence in a control variant and require every update to remain observable.

**Acceptance.** Both targets vectorize the independent sum and compute reference results. Doubling an alternating phi and arithmetic chain should approximately double work. Reject a change that drops a volatile read, changes a floating-point exception, or leaves a stale edge after pruning.
