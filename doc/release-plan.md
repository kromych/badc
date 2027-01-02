# Release priorities after 0.7.0

The milestones group the open issues by release. This page names what each
release is for and what remains to be tested and shipped.

## 0.7.1

* **Packages.** The release workflow makes [packages](packages.md) for apt, dnf,
  Homebrew, Chocolatey, and WinGet from the archives of a release, installs each of
  them, and publishes them where the repository has an account.
* **Compiler Explorer.** What it shows of a compilation is right for every
  language: `-S` names the source lines, an inlined body keeps its lines, and the
  object of a Rust library has the functions that other crates can use.
* **Loops.** More of them become vector loops under `-O`.
* **Build and tests.** CI tests the parts that a change concerns. A change to the
  code generator or the back end still runs every test.

## 0.7.2

[Milestone 0.7.2](https://github.com/kromych/badc/milestone/20) holds the
issues that 0.7.1 leaves open.

* **Generated code.** Prioritize [integer live-range splitting](https://github.com/kromych/badc/issues/364)
  and [shared scratch-register rules](https://github.com/kromych/badc/issues/2287).
  Report compile throughput, peak memory, code size, and run time separately.
* **Rust.** Checks of functions [on several threads, or from the
  cache](https://github.com/kromych/badc/issues/3675), vector functions on every
  instruction set that the processor has, the lints, and the unstable features
  that the frontend's [README](../src/rust/README.md) lists as missing.
* **Build and tests.** Record what the selection of tests in CI misses, as well as
  the time that it saves. Defer promoting prebuilt release archives until the
  release workflow can check the tested commit against the tag and verify the signed
  archives and checksums before publication.

## Later

Revisit the embedding API, a side-by-side source, SSA, assembly, and output
view, and a build record with the compiler version, options, and target for
playground downloads. These last two playground features are deferred
until the editor and download interfaces can preserve one build's inputs.
