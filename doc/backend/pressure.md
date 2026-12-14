# Share register-pressure estimates across optimization passes

## Problem and current fix

Forwarding a store into a later load removes memory traffic but can lengthen the stored value's live range. A fixed limit of eight live values let a four-word update spill with seven reserved x64 registers. The result cost more than retaining the reload.

[Store forwarding](../../src/c5/codegen/passes/store_forward.rs) now gets the integer capacity from [the same bank computation as CSE](../../src/c5/codegen/ssa/pipeline.rs). The long-distance rule covers integer store origins 17 to 48 emitted instructions away in a single leaf block. Its limit is the smaller of eight and the available integer registers less two staging registers, saturating at zero. It checks that the rewrite is legal before charging it. Short forwards keep their old rule. Counting all operand types against this limit and charging disjoint ranges together can reject profitable cases.

## Proposed interface

Extract the existing [CSE pressure analysis](../../src/c5/codegen/passes/cse.rs) into `ssa/pressure.rs`. A query takes a source value, its proposed last use, a register bank and the extra temporaries needed by the selected form. It returns the incremental peak per bank, whether the extension crosses a call or a hotter loop, and the limiting point. Each pass owns its profitability rule. The shared service owns capacity, liveness and the effects of accepted edits.

Calculate capacity from the actual target and fixed-register mask. Apply the test pool limits, ABI preservation rules and function-specific register availability. Treat values outside the supported banks conservatively. Do not assume a register that holds an ABI argument or an implicit operand is always free. Separate registers permanently withheld by the target from transient scratch demand to avoid counting a reservation twice.

## Implementation sequence

1. Extract the existing CSE counters, preserving its decisions. Record the original peak, rejected extensions and spill traffic after allocation in diagnostic builds. Cross-check peaks on small graphs against the allocator's liveness.
2. Add a single-block query for store forwarding. Compute last reads lazily. Charge only the interval between the existing last use and the new one. A value live throughout needs no additional register. Update the estimate only after accepting a redirect or replacement instruction. Overlapping extensions accumulate and disjoint ones can reuse a register.
3. Compare the new estimate with the current conservative rule on both targets before enabling it. Include independent integer and FP pressure, a call between store and load, reserved registers, indirect calls and a bitcast requiring another bank. Keep the current distance limits while changing the estimate.
4. Evaluate a block-level summary for cross-block CSE queries. Restrict any initial extension to a single-entry path. Retain the conservative decision at unknown joins, back edges or inline assembly until their constraints are modeled. Avoid a full liveness reconstruction for each candidate.

**Acceptance.** Preserve the default four-word update at 44 x64 and 32 ARM64 instructions without spills. Reserving r8, r9, r12–r15 and rbx must keep the Linux and Windows x64 examples spill-free. Compare instructions, callee saves, stack traffic, frame size and dependent-call timing. Reject a faster heuristic if it causes the original constrained case to spill.
