# Release priorities after 0.6.0

The [0.6.1 planning issue](https://github.com/kromych/badc/issues/3404)
groups work by release. The implementation issues below track what remains
to be tested and shipped.

## 0.6.1

* **Validation.** Use the toolchain in `rust-toolchain.toml` and the shared
  build and test profiles in [frontend_checks.py](../scripts/frontend_checks.py).
  Test and register-pressure failures stop the rest of the pipeline. Keep
  the [five-platform release gate](testing.md#the-local-gate).
* **Frontend correctness.** Check each operation with both known operands
  and runtime inputs. Keep type checking, constant values and side effects
  consistent within [Zig](https://github.com/kromych/badc/issues/3113),
  [C3](https://github.com/kromych/badc/issues/3158) and
  [Modula-2](https://github.com/kromych/badc/issues/3132). Include
  [invalid constant operands](https://github.com/kromych/badc/issues/3106)
  in the paired cases.
* **WebAssembly and the playground.** Measure both first and repeated builds
  with [precompiled runtimes](https://github.com/kromych/badc/issues/3061),
  including the compressed download size. Keep [large edits](https://github.com/kromych/badc/issues/3384)
  across reloads and shares. For [Wasm debugging](https://github.com/kromych/badc/issues/3385),
  compare frame output and cost with breakpoints disarmed, then verify a
  stopped frame's locals. Retain the interpreter for memory diagnostics.
* **Compiler boundaries.** Use [#3178](https://github.com/kromych/badc/issues/3178)
  to track the dependency direction from each frontend through the backend
  to code generation. Check the public API, emitted objects, and clean and
  incremental build times when changing Cargo boundaries.

## Follow-up work

* **0.6.2.** Review the packaging and build costs of the compiler crates.
  Pilot change-based test selection alongside the full gate and record
  missed failures as well as time saved. Defer promoting prebuilt release
  archives until the release workflow can check the tested commit against
  the tag and verify the signed archives and checksums before publication.
* **0.7.0 planning.** Prioritize [integer live-range splitting](https://github.com/kromych/badc/issues/364)
  and [shared scratch-register rules](https://github.com/kromych/badc/issues/2287).
  Report compile throughput, peak memory, code size and run time separately.
  Revisit the embedding API, a side-by-side source, SSA, assembly and output
  view, and a build record with the compiler version, options and target for
  playground downloads. These last two playground features are deferred
  until the editor and download interfaces can preserve one build's inputs.
