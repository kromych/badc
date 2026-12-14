# Share operand counts by SSA revision

## Which count does a pass need?

| Question | Query | Invalidation |
| --- | --- | --- |
| Can a rewrite change a definition with another reader? | `operand_reads` | Instruction or block mutation |
| Will any emitted instruction need this value? | `compute_use_counts` | Instruction or block mutation, or a change to floating-point environment access |
| Which reads remain after selecting encodings and edge moves? | Private counts owned by the current allocation | A different selection or allocation attempt |

The first two queries use [the lowering operand walk](../../src/c5/codegen/ssa/operands.rs). This walk intentionally excludes metadata such as the type descriptor of a variadic argument. A transformation rewriting all syntactic references still needs the IR operand visitor. Raw and live counts can differ for a dead reader of a shared definition. A live count of one cannot justify rewriting a definition in place if the rewrite must preserve other structural references.

## Current design

`HeldCounts` belongs to a function and holds at most one raw and one live table. The [stamped vectors](../../src/c5/ir/stamped.rs) invalidate on mutable access. Each query shares an immutable `Arc<Vec<u32>>` with the caller. A function clone can share the data until either copy changes its body. Holding a result across an edit remains safe, but that result describes the old body. The next query must read the new revision.

Branch simplification and phi-input adjustment use copy-on-write for their local decrements. Allocation takes ownership of a mutable copy before discounting encoded operands. Parameter protection reads the raw table directly. SSA verification recomputes both tables independently when their keys match. The cache has no global map or cross-function eviction policy.

## Remaining implementation sequence

1. Classify every count consumer using the table above. Document the special contract of `live_reads`, which removes unused pure readers while retaining phi edges. Require a dead-cycle and shared-literal test before migrating either of its callers. Keep a distinct query if the caller needs those structural uses.
2. Record lookups, hits, rows scanned on misses, and bytes copied at the sites that request mutable data. Attribute them to the requesting pass in a diagnostic build. A cache hit that shares a vector still costs a reference-count operation.
3. Measure retained memory at the end of inlining, after loop optimization and after each function is emitted. If large single-use raw tables raise peak memory, release them after their last consumer or keep only the live table across stages. Check retained references in reachability analysis as well as the table on the function.
4. Avoid speculative invalidation by checking whether an edit changes the value before taking mutable access in hot no-op passes. Keep the existing stamp mechanism as the authority. A pass that mutates instructions, terminators or the floating-point policy must never reuse a result under an invalid key.

**Acceptance.** Tests exercise cloned callers, reader multiplicity, independent instruction and terminator edits, and a floating-point policy change. In checking builds, deliberately insert a stale table and require the verifier to reject it. Compare object bytes on both targets. Report scan and clone reductions alongside wall time, CPU time and peak memory. Limit retention if memory cost outweighs the saved work.
