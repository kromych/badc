---
name: pre-push-validation
description: badc's pre-push gate -- scripts/validate_local_boxes.py over the local validation boxes (Linux x86_64, Linux aarch64, Windows x64, Windows arm64) and the macOS host -- what each lane runs, how to invoke it from the host repo's box remotes, box capacity, and the traps that have produced wrong pass/fail conclusions. Use before any git push, when asked whether it is time to push, when validating commits on the boxes, and when reading a gate or lane result.
---

# Pre-push validation

CI may hang due to miscompiles and SIGSEGVs, and costs money. Be frugal: validate
locally, push about every 100 commits, never a small fix on its own (the release PR
runs CI on every push). Before any `git push`, the gate below must pass on all five
lanes. Configure the Git hooks with `./scripts/install_hooks.py`. The pre-push
hook checks each commit it pushes, in a temporary worktree unless the commit is
the checkout's unmodified HEAD.

CI and each lane use the checkout's `rust-toolchain.toml`. After a
toolchain change, follow the `local-boxes` update procedure. Check for
local overrides with `rustup show active-toolchain`. The pre-push hook
prints the compiler and Clippy versions it uses.

The script is the contract; this skill describes it and has to be updated with it.

## What the gate runs

There are local boxes available via ssh, plus the macOS host itself, which is a lane
(`--box NAME=macos`) rather than a driver only: macOS is the matrix's only Mach-O and
only SDK-libc target. `./scripts/validate_local_boxes.py` runs:

  * each step of a lane through `scripts/capped.py`, which stops it at 20 GiB of
    memory, swap included (twice the memory of a smaller box), or after one hour,
    with all processes that it started.
    A test never runs without these limits, by hand neither: the kernel of the
    host panicked when it ran out of memory. The last line of a step's output has
    the time and the peak. A container is not in the scope of the command that
    starts it; give it limits of its own (`docker run --memory 16g --memory-swap 16g`).
  * on both Windows lanes, `RUSTFLAGS=-D warnings` applies to the builds
    and tests, including the frontend CLI tests. This matches CI and catches
    warnings in code compiled only for Windows.
  * on the Linux lanes, `cargo fmt --check` over the crate and
    `playground/wasm`, `cargo clippy` with `--features full`,
    `cargo doc --document-private-items` with warnings denied (every
    documentation link names an item that exists), and
    `scripts/harness_self_tests.py`, the demo and script harnesses' own
    checks, as CI's `fmt + clippy` job runs them; and the same
    clippy and doc runs with the opt-in frontends' features, as CI's
    `frontends` job runs them on Linux (a broken link in a frontend's
    documentation passed every other local check and failed that job)
  * on the Linux lanes, `scripts/backend_layers.py` checks code generation
    alone and then with the backend, without the driver or any frontend.
    CI runs the same check in the `feature combos` job.
  * on the Linux lanes, `scripts/feature_combos.py`, as CI's `feature combos`
    job runs it: the default build, no features, no default features with
    every feature that turns on no `std` (the frontends, the targets, the
    optimizer, the assembler), each feature of Cargo.toml alone, the
    examples and all features, with warnings as errors, in
    `target/feature-combos`. The library-only rows are `cargo check`. Every
    other build of the gate is `full`, so an item only a slimmer
    configuration leaves unused passed all five lanes and failed that job,
    and a frontend that needed `std` passed both.
  * `cargo test`
  * `cargo test --release` over all test targets (release exercises the JIT + native
    fixture-parity paths that debug builds skip; the integration suites under
    `tests/` are part of the gate)
  * the same run again under the register-pressure caps
    (`BADC_MAX_GPR=2 BADC_MAX_FPR=2`, `--features "codegen_test full"`), as CI's
    pressure matrix does -- on the Linux lanes, the only ones CI's matrix covers --
    and once more as CI's scratch-first row runs it: caps of 4 with the x86-64
    scratch pair first in the bank (`BADC_X86_SCRATCH_FIRST=1`) and every
    allocation checked (`BADC_VERIFY_ALLOC=1`). Both runs hand each unit's
    per-function work to four threads (`BADC_POOL_THREADS=4`), as CI's
    pressure matrix and the csmith workflow's pressure leg do. A test that
    asserts on the registers or bytes of the default allocation runs inside
    `with_default_registers`, which neither setting reaches.
    Each of these suites runs through `scripts/cargo_test.py`, which fails a test
    binary that ends without reporting every test it announced: cargo judges a
    binary by its exit status alone. It builds with as many jobs as the host's
    memory holds (`memory_jobs`): one on the 7 GB box, where 8 jobs ran the
    debug build out of memory, and one per CPU on the others.
  * the opt-in language frontends (`modula2`, `hare`, `c3`, `zig`, `fortran`,
    outside `full`), as CI's `frontends` job runs them: badc built with `full`
    and all five into `target/frontends`, beside the `full` binary, and the
    frontends' unit tests and shared debugger and Wasm checks
    (`--lib -- m2:: hare:: c3:: zig:: fortran:: c5::tests::vm_debugger c5::tests::wasm::frontends_`) and
    CLI tests (`cli_modula2`, `cli_hare_smoke`, `cli_c3`, `cli_zig`,
    `cli_fortran`, `cli_wasm_frontends`, `cli_variadic_calls`) against it,
    on every lane; the Wasm runs in `cli_wasm_frontends` need node and
    report a skip on a lane without it. A lane that starts without node
    says so in the closing summary (`note: no node`): every test that runs a
    WebAssembly module skipped there. The frontend demos below run that
    binary through `run_demos.FRONTENDS`. Both Linux lanes repeat the
    frontend library tests in debug, as CI does on Linux x86-64 and
    the Release workflow does on every platform. Recursive
    walks of deep expressions can use more stack in a debug build.
    The macOS lane and its CI runner repeat all frontend CLI tests in
    debug too. The profiles, filters, and test lists for all three are
    in `scripts/frontend_checks.py`.
  * on the Linux and macOS lanes, `scripts/shape_fuzz.py --count 20`: 20 generated
    programs from each of its generators of what csmith does not emit (designated
    initializers that override one another, structure layout, structures and vectors
    passed between badc and the lane's own compiler, floating point, `__int128`, `switch`,
    variable-length arrays, lanes of vectors, ...), built by the lane's reference compiler and by
    badc at -O0 and -O, the outputs compared, and 20 of those programs with
    tokens cut, dropped and replaced, which badc has to end with a diagnostic
    or an object. On the Linux lanes 20 more go through the reference
    compiler's `-S` output, which badc assembles and links. It needs a C
    compiler on the lane.
  * the gating demos, enumerated in `GATING_DEMOS` in the script -- the
    frontends' demos (modula2, hare, zig, fortran, c3 and `c3/frontend_smoke`
    everywhere), openssl
    (Linux lanes, one configuration per box per run, below), sqlite3, lua,
    miniz, monocypher, stb, tweetnacl, quickjs, raylib, curl, libmill, libdill,
    coroutines, nasm, doom, qemu at -O0 and at -O, edk2, symcrypt
    (Linux lanes), bearssl, bzip2, kissfft, gui_hello, nt_loader, systeminformer (Windows
    lanes), kernel,
    tinycc, chibicc, uemacs, picocom, tcl. Each entry names the lane kinds it runs on, and `scripts/run_demos.py`
    runs the lane's set concurrently; `run_demos.py --lane linux|windows|macos`
    runs the gate's set for that kind. An entry `path@config` runs a smoke in a
    configuration the runner's `DEMO_ENV` and `DEMO_ARGS` define; the
    entries of one demo directory -- a smoke's configurations and the
    scripts beside it -- share its cache, so they run back to back in one
    slot, each with its own verdict. tcl, openssl, and qemu run what is timer-bound
    after the pool drains (the runner's `AFTER_POOL`): `tcl@untimed` and
    the box's `openssl@untimed` or `openssl@asm-untimed` in the pool, then its
    `openssl@timed` or `openssl@asm-timed`, `tcl@timed`, and the boots of qemu, one
    at a time, with the host to itself: the pool, every `cargo_test.py` suite and every
    `demos/linux/verify.py` kernel build hold `~/.badc-load.lock` shared, and
    the timed phase holds it exclusively (`scripts/host_load.py`), so another
    lane's load on the same machine waits for it, and it for that load. Its
    start line says how long it waited. `--demo-jobs` bounds how many run at a
    time, never which ones run; the runner prints its roster and its width,
    and `--dry-run` prints the schedule without running it.
  * the compile-throughput check over the QuickJS corpus the demos just
    fetched: `-O0` cost over `-O` cost, and the slowest unit over the
    next slowest one at `-O0` and at `-O`; and over a generated unit,
    the cost of 2N one-line functions over N, compiled with `-g` and
    linked, and of 2N functions holding an `asm` statement over N, which
    a per-function search or copy of a per-unit list moves and the
    corpus does not. The register allocator's colorings per allocation
    over the corpus at `-O` for linux-x64 (`BADC_ALLOC_STATS`) are a
    count beside them, the same on every box. The others are ratios
    taken within the run, so the lane's own speed cancels and one set of
    ceilings covers every box; CI's perf job runs the same check. The
    two costs of a ratio are taken back to back, and load that changes
    between them does not cancel (a VM lane read 1.57 to 3.40 for one
    ratio as its host's load rose), so the check holds the load lock
    exclusively.
  * on every lane, `scripts/thread_parity.py`: the QuickJS corpus compiled
    for every target at `-O0` and `-O` with `--backend-threads=1` and `=4`,
    failing on the first unit whose two objects differ; CI's perf job runs
    it on each of its hosts. It takes 36 s on the macOS host alone and 48 s
    beside a lane.
  * the snapshot-drift check on every Linux lane: regenerate
    `tests/snapshots/` and fail on drift, as CI's `snapshots clean` job does.
    It needs `llvm-objdump` -- the committed snapshots were disassembled with
    it and GNU objdump's text does not match -- and fails the step when it is
    absent rather than downgrading the check. The macOS host regenerates after
    every commit through the post-commit hook, so it carries no lane step.
    Skip with `--no-snapshots`.
  * the kernel step: `demos/linux/verify.py --linker badc --verify-ssa` over
    the pinned `defconfig` release, on each Linux lane -- compile, link and
    boot, every unit compiled under the SSA checks, so a pass that leaves
    malformed SSA fails its unit by name. The
    boots are the ones CI runs, four plus a displacement probe per distinct
    displacement. x86_64 cannot pin one, and its unpinned probe draws
    displacement 0 on one boot in 479; such a probe is repeated, up to three
    draws, and only a run with no displaced draw fails the coverage check
    (`demos/linux/kaslr.py`). The boots run under the box's own
    `qemu-system-<arch>`; nothing else is
    needed to reach them, since both machines take the emulator's `-kernel`
    loader and no firmware from elsewhere. Without them the step covers only
    what is decided at the vmlinux link, and an image that compiles and links
    clean and then prints nothing on the console has reached CI while this
    board was green on all five lanes. A box with no emulator for its own
    architecture keeps the compile + link cover and reports it as a note in
    the closing summary, so a lane that did not boot does not read as one
    that did. `--nested-kvm` adds one boot under the box's KVM in which the
    badc kernel runs the qemu demo's badc-built emulator on its own image,
    so its KVM runs a guest; off by default, and reported skipped where the
    box offers no nesting (the aarch64 box does not).

The macOS lane runs in the working tree with no transport, and runs the build,
the release test suite, the generated shapes and the POSIX demo set. It skips the kernel step (that
corpus is Linux-only), the pressure rerun, the clippy step and the harness
self-checks (CI runs them on Linux only, and the pre-push hook lints on this host
already).

Out of `GATING_DEMOS` by measurement, and covered by CI instead: `demos/yasm`
and `demos/python`; the script records the measurement behind each.

`demos/qemu` runs on the Linux lanes at the two levels CI's qemu job builds:
`qemu@O0-build` at -O0 and `qemu@O-build` at -O with every unit compiled under
`--verify-ssa`, which CI does not run. Each build self-links and runs. Once the
pool has drained, `qemu@O0-boot` and `qemu@O-boot` boot the published kernel
bundle to a shell and power off, one after the other with the host to
themselves, through the box's own UEFI firmware (the system OVMF or AAVMF, where
CI boots the `ovmf` lane's badc-built images); an entry fails on a box without
that firmware. Beside the pool the 16 processors of the -O0 emulator got about
8% of a CPU each, and twice the guest did not get past its delay loop. While the gate built -O0 alone and
booted nothing, an -O pass defect whose qemu-system-aarch64 faulted in CI's
boot passed all five lanes. Built with that commit's compiler, `qemu@O-build` now
fails at compile time naming the pass, the function and the value, and the same
build without the verifier faults in its boot. The builds share the demo's
cache, so they run in one slot. Builds and boots together take 67 s on the idle
aarch64 box and 85 s on the x86_64 one, against 24 s and 27 s for the -O0 build
alone.

`demos/openssl` runs on the Linux lanes, one configuration per box per run.
CI's openssl job builds the C implementations and the `--asm` build, each at -O0
and -O with OpenSSL's whole suite, on both architectures at every push; the gate
splits those four jobs over two consecutive runs. A front-end defect that
stopped the build reached CI while the board was green on all five lanes.
- `OPENSSL_ASSIGNMENTS` gives each architecture its configuration: one run has
  the x86_64 box build C and the aarch64 box `--asm`, the next the reverse. The
  lane picks its own by `uname -m`, passes it to `run_demos.py --openssl`, and
  the closing summary names it (`built: openssl c on x86_64, assignment 0`).
- The assignment the next run takes is in `badc-gate-openssl` in the
  repository's common git directory (`git rev-parse --git-common-dir`), shared
  by every worktree and held by no box; `--openssl-plan` prints it.
- A run hands the next run the other assignment once every Linux lane in it
  reached its demo phase, pass or fail. A lane that stopped earlier built no
  configuration, so the assignment stays and the next run builds it; advancing
  would leave those two jobs unbuilt for two more runs.
- `--openssl-assignment 0|1|repeat` runs that assignment, or the last one
  again, and leaves the state alone: the rerun of a run that failed in openssl.
- Each configuration is split as tcl is: the untimed entry builds and runs every
  recipe but the two that race a timer (`BADC_OPENSSL_TESTS=untimed`), in the
  pool; the timed entry runs those two over the same builds after the pool, with
  the host to itself.
- Alone, the C configuration takes 501 s on the x86_64 box and 457 s on the
  aarch64 one, `--asm` 243 s and 205 s, of which the timed recipes are 59, 60, 33
  and 36 s. In the demo phase (155 s on the x86_64 box and 131 s on the aarch64
  one without openssl), assignment 0 took 855 s and 253 s, assignment 1 338 s
  and 519 s, so the gate, which waits for its slowest lane, grows by about 12
  minutes with the x86_64 box building C and by about 3 with it building
  `--asm`. The x86_64 box has 6 cores and 12 threads, which the suite's 12 jobs
  and the pool oversubscribe; its 855 s include 80 s waiting for the load lock.

The first run in
a tree fetches the release (54 MB, sha256-verified) from the vendor-deps mirror,
which answers without a token, and extracts 148 MB beside it. Each build
directory takes 1.8 to 2.5 GB; the smoke removes one before building it and
again once its last suite passes, so a green run leaves about 200 MB under
`demos/openssl/.cache`, and a red one keeps the failing builds for their logs
until the next run replaces them.

`demos/kernel` runs both its architectures on the Linux lanes. Neither kernel
exits once it has printed -- preempt.c ends in a halt loop and kernel.c returns
to the firmware -- so the harness waited out a 60 s budget on every boot,
passing or not, and the ten boots cost 601 s on an idle box. Stopping the
emulator at the markers took the same ten to 61 s there, which is why the
smoke's `--arch` filter is not used on the lanes: it would drop four of the ten
boots to save about twenty seconds. That demo is the only cover for a
naked-function ISR and the context switch it performs, and a prologue
regression reached CI while the board was green on all five lanes without it.

The kernel step's corpus is `defconfig` on the pinned release -- the tree CI's
`kernel` job builds. The vendored minimal configs it once carried were removed:
they compiled a third to a half as many units and had passed while
defconfig-only regressions reached the branch. The package matrix takes each
distribution's own configuration instead, fetched sha256-verified from the
vendor mirror. The build costs 4.5-11 min per Linux lane and the boots 12 s
(aarch64, eight emulator starts) to 26 s (x86_64, five) on top of it, measured on
the boxes over an image that boots; an image that does not boot ends each boot at
the 90 s cap instead. `--no-kernel` skips the step; a push whose local run skipped
it has no kernel cover. The gate builds the kernel with `KCFLAGS=-Wno-error`
because x86-64 `defconfig` sets `CONFIG_WERROR=y` and the boxes' reference
compiler is newer than the release's.

## Checks that no lane runs

After a change to the Rust frontend, its library, or the optimizer, run two more
checks before the lanes start. They need the reference compiler from rustup, with
the `rust-src` and `rust-docs` components:

```sh
python3 scripts/rust_std_tests.py --badc <badc> --rustc "rustc +1.100.1" --sysroot <toolchain> tests
python3 scripts/rust_library.py --badc <badc> --rustc "rustc +1.100.1" --docs <toolchain>/share/doc/rust/html
```

The first runs the tests of std with badc's library, at `-O0` and `-O`. The second
compares the impls, signatures, and lifetimes of the library with those of std, so
it is a test of the type checker as well. They take three and two minutes on the
macOS host.
A type checker that accepted unmet bounds passed all five lanes, and only the second
check found it. An optimized `to_be_bytes` that returned zeros passed the unit tests,
and the first one found it.

## The lanes

| Lane | What it covers | Notes |
|---|---|---|
| Linux x86_64 box | ELF x86-64, CI's ubuntu-x64 lanes | its host cc does not default to PIE |
| Linux aarch64 box | ELF aarch64, CI's ubuntu-arm64 lanes | 7 GB RAM: one kernel build or test suite at a time |
| Windows x64 box | PE x64, CI's windows-latest lanes | OpenSSH runs cmd.exe |
| Windows arm64 box | PE arm64, CI's windows-11-arm lanes | a VM on the macOS host; its lane holds the host's load lock |
| macOS host | Mach-O arm64 and the SDK libc | runs in the working tree |

Each box is an ssh git remote of the host repo, named after its lane (`git remote
-v`); setting one up is the local-boxes skill. Run the gate through
`scripts/gate.sh` in this skill: it builds one `--box NAME=HOST:PATH:KIND` per box
remote (a drive-letter path marks Windows) plus `--box mac=macos`, and passes any
extra arguments (`--no-kernel`, `--nested-kvm`, a single lane's `--box`) through.

Writing the `--box` arguments by hand: single-quote each one. bash expands `~` after
`:` in a `name=...` word; the lane then fails at sync and the script rewrites the
remote's URL to the expanded path (restore it with `git remote set-url`).

Sync is by git: a lane pushes the gated commit to `refs/validate/lane` on the box
with `--no-verify` and checks it out detached, keeping ignored build outputs and
demo caches. Never `rsync --delete-excluded` from the Mac (its openrsync fails
against the boxes' rsync).

A lane that fails with OOM or `echo: write error` (the 7 GB box) is rerun alone with
only its `--box`, after the kernel log (`journalctl -k`) shows what held the memory.

## Locks a lane holds

- A Linux lane holds its box's `~/.badc-heavy.lock` and `~/.badc-kernel.lock`, the
  locks the queue agents take, from before the sync until the lane ends, fails or
  the run is stopped: a python3 holder on the box takes them in that order and exits
  when its stdin closes, so they also go when the driver or its ssh dies. A lane that
  waits prints `box locks: waiting for <lock>, held by pid N: <command>`, then `box
  locks: ... held after N s`. Lanes of one run on the same box take them in turn, and
  the run says so when it starts. A single-lane run takes them as the gate does.
- Every suite, demo pool and kernel build holds the running host's
  `~/.badc-load.lock` shared; `tcl@timed`, the box's openssl timed entry, the
  `scaling` tests and `compile_throughput.py` hold it exclusively
  (`scripts/host_load.py`).
- In a VM those holds lock only the VM's kernel. A lane whose remote sets `git config
  remote.<lane>.badcHostVm true` runs in a VM on the Mac: the driver holds the Mac's
  load lock shared for the lane, after the box's locks and before the sync, and the
  lane's ssh forwards a relay into the VM (`BADC_HOST_LOAD_RELAY`, a socket on Linux,
  a localhost TCP port on Windows). A step that holds the lock exclusively asks
  through it; the driver lets its shared hold go, takes the lock exclusively (`host
  load lock: exclusive for the step, after N s`) and goes back to shared when the
  step ends. The Mac lane's timed phases therefore wait for the VM lane to end or to
  reach its own, and the VM lane's for the Mac's suites.
- The order is the box's locks, then the Mac's load lock. A job that waits for a
  Linux VM's box lock while holding the Mac's (`loadheld.py` around `ssh ... flock`)
  deadlocks that VM's lane at its first exclusive step.
- Run the gate under no hold of the Mac's load lock (`BADC_LOAD_LOCK_HELD` unset):
  the lanes take it themselves, and under a caller's hold a VM lane takes none and
  its exclusive steps run beside the caller's load, as a nested exclusive request
  does.

## Traps that produced wrong conclusions

- `cargo build --release` without `--features full` does not rebuild the `badc`
  binary, so demos silently use a stale compiler. Bundled headers (libc/include)
  are compiled into the binary: an edit is invisible until that rebuild.
- The programs tests and the PE layout fixtures compile for the host target, so
  PE-only and Mach-O-only failures surface only on those hosts. Run such tests over
  explicit targets (`run_fixture_for`), and never push without the Windows lanes.
- A host cc that does not default to PIE needs `-fPIE` for objects linked into a
  PIE.
- The macOS lane runs in the working tree: do not edit, commit or rebase there
  while it runs.
- Run the Mac demos in the working tree, not in a copy under a longer path: tcl's
  smoke compares errorInfo text, which truncates file names over 150 characters.
- A test binary that ends early with status 0 reads as a pass to cargo; the gate
  catches it through `scripts/cargo_test.py`, an ad-hoc `cargo test` does not.
  Compare `running N tests` with the `test result:` line.
- A green gate needs the debug suite too: CI runs `cargo test --features full` on
  every platform, and `debug_assert!`s hold only there.
- In shell loops whose exit status matters use `/usr/bin/grep`; the Bash tool's
  `grep` is a wrapper that can miss.
- Stopping the gate on the Mac does not stop a lane's steps on its box: the
  shell running the lane script finishes its current step there. A new run
  started meanwhile used to check out over it and share its test files, caches
  and snapshot directory, which failed `programs::file_io`, the snapshot drift
  check and the tcl smoke with nothing wrong in the tree. Each lane now records
  its shell in `.gate-lane` (`scripts/lane_guard.py`), and the checkout, or the
  Mac lane's start, refuses a tree whose recorded shell still runs ("a previous
  gate run's lane is still running"): wait for it, or stop it on the box.

## After the push

Watch CI for the pushed SHA. Close each issue whose `Fixes: #N` commit is now on the
branch, with a "Fixed by <sha>" comment, unless it was closed when the commit landed.
