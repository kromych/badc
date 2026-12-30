# Release priorities after 0.6.1

The milestones group the open issues by release. This page names what each
release is for and what remains to be tested and shipped.

## 0.7.0

* **Rust.** The seventh language. The [Rust frontend](../src/rust/README.md)
  checks types, lifetimes, and borrows, brings its own `core`, `alloc`, and
  `std`, and has the driver `badr`. Before the release, badc compiled by
  itself reaches a fixed point and passes its tests on the five native targets
  ([rust_fixpoint.py](../scripts/rust_fixpoint.py)).
* **Targets.** [CorgOS and UEFI](native-compilation.md), for all languages
  that can do without a C library.
* **Correctness.** Every open issue of critical or high severity is fixed.
  Keep the [five-platform release gate](testing.md#the-local-gate).

## 0.7.1

[Milestone 0.7.1](https://github.com/kromych/badc/milestone/19) holds the
issues that 0.7.0 leaves open.

* **Generated code.** Prioritize [integer live-range splitting](https://github.com/kromych/badc/issues/364)
  and [shared scratch-register rules](https://github.com/kromych/badc/issues/2287).
  Report compile throughput, peak memory, code size, and run time separately.
* **Rust.** Checks of functions [on several threads, or from the
  cache](https://github.com/kromych/badc/issues/3675), vector functions on every
  instruction set that the processor has, the lints, and the unstable features
  that the frontend's [README](../src/rust/README.md) lists as missing.
* **Build and tests.** Review the packaging and build costs of the compiler
  crates. Pilot change-based test selection alongside the full gate and record
  missed failures as well as time saved. Defer promoting prebuilt release
  archives until the release workflow can check the tested commit against
  the tag and verify the signed archives and checksums before publication.

## Later

Revisit the embedding API, a side-by-side source, SSA, assembly, and output
view, and a build record with the compiler version, options, and target for
playground downloads. These last two playground features are deferred
until the editor and download interfaces can preserve one build's inputs.
