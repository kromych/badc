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

## Invalidation and ownership

Index folding and effect-free call elimination use live demand. The old zero-reader walk kept cycles of phi edges alive and has been removed. Integer-only general-register lowering skips the mutable body walk when there is no floating-point work. The cache still relies on the instruction and block stamps for every actual write.

After a function's last allocation, lowering releases its two cached tables. Verification retains them until the post-allocation check has independently recomputed the matching revisions. Allocations own their discounted counts. A caller holding an earlier snapshot can still read it after the function drops its references.

## Measurement

Build with `full,codegen_test` and set `BADC_OPERAND_STATS=1`. Each `operands` record names the query or copy, the number of rows and the request site. Sum miss rows to measure walks and multiply copy rows by four for the logical bytes copied. A hit measures reuse even when the caller later requests a mutable copy.

The `operand-bytes` lines report raw and live capacity in bytes across the functions at each pass boundary, then for each emitted function. Shared allocations can occur in multiple function totals. These counters measure the references held by functions. Use process RSS for total memory. Run timings with diagnostics off.

The tests cover multiplicity, cloned functions, independent edits to instructions and terminators, floating-point policy changes, deliberate corruption of both cached tables, and zero edits in an integer body.
