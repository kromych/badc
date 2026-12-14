# Share register-pressure estimates across optimization passes

## Problem and current fix

Forwarding a store into a later load removes memory traffic but can lengthen the stored value's live range. A fixed limit of eight live values let a four-word update spill with seven reserved x64 registers. The result cost more than retaining the reload.

## Shared analysis

[Pressure](../../src/c5/codegen/ssa/pressure.rs) uses the allocator's block liveness, including phi edge uses, and the same predicate for skipped operands. A reverse sweep records integer and FP live counts after each instruction, block peaks, call peaks and a separate call-presence bit. Even an empty bank at an indirect call needs a callee-saved register for the first extension across that call.

The common capacity comes from the target bank after fixed registers and pool limits. A function may reserve a frame base or the registers that naked code must preserve. The pressure limits cache the usual capacity for a translation unit and recompute it for exceptions. The allocation order, loop hoisting and loop vectorization also consult the function's reservations.

## Profitability rules

[Common-subexpression elimination](../../src/c5/codegen/passes/cse.rs) uses bounded backward regions. It combines exact endpoint spans with interior block summaries, including call pressure and loop depth. The walk stops after 24 interior blocks or an endpoint span longer than 256 instructions. In an interior block with zero original call pressure, prior extensions still count against the hard preserved-register limit. The estimate covers the whole block, so the gate omits the extra recomputation margin for those calls. A pass can query a region without changing the estimate. An accepted merge charges it once. The existing dominance and cost checks decide whether a recomputation pays for a longer range.

[Store forwarding](../../src/c5/codegen/passes/store_forward.rs) builds last reads lazily for a single return block without calls, assembly or phis. For an integer store 17 to 48 emitted instructions away, the peak includes the additional source from its previous last use up to the reload. The reload's own result already occupies a register. A direct redirect inherits its last use. A cast or extension reads the source at the rewrite and keeps its own output range.

Overlapping accepted intervals accumulate within a bank. Disjoint intervals reuse capacity. An already-live source costs nothing extra. The limit is the smaller of eight and the available integer registers less two staging registers, saturating at zero. Short forwards keep their earlier rule. The leaf path deliberately excludes cross-block forwarding at these longer distances.

## Diagnostics

With `full,codegen_test` and `BADC_PRESSURE_STATS=1`, `pressure peak` reports the original integer and FP peaks. The `cse` records show the leader, duplicate and decision. A `forward` record identifies the source, destination, limiting position, proposed integer peak and limit. The `allocation` record gives final spill slots and the allocator's loop-weighted traffic estimate, which includes copies and saves. Measure real memory instructions separately.

For the four-word update, test Linux and Windows x64 with the seven reservations r8, r9, r12 through r15 and rbx. Also test the default pools and a two-register cap on those targets and Linux ARM64. Validate the returned value and the four words of memory in each configuration.
