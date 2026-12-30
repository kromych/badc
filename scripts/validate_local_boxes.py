#!/usr/bin/env python3
"""Run the pre-push validation suite on a caller-specified set of
remote boxes in parallel and bail on the first lane that goes red.
The point is to catch lane-specific regressions before paying the
GitHub Actions runtime cost: each remote box runs the release-mode
test suite over every target -- the library plus the integration
suites under `tests/` -- and the gating demos CI exercises, so a
green run here is a solid proxy for a green run in the cloud.
Building and running the integration targets adds ~1.5 min to a lane
with a warm release build (measured on an idle linux-x64 box).

Each lane:
  0. On a Linux box, hold the box's `~/.badc-heavy.lock` and
     `~/.badc-kernel.lock`, the locks its queue agents take, from before
     the sync until the lane ends, fails or the run is stopped; a lane
     waiting for them says who holds them and how long it waited. A lane
     whose remote sets `remote.<lane>.badcHostVm` runs in a VM on this
     host: it also holds this host's load lock (`host_load.py`) shared, and
     exclusively while one of its steps holds the VM's lock exclusively.
  1. Push the commit to the git remote named after the lane and check it
     out on the box, leaving `target/` and the vendored demo caches to
     the remote side,
     which builds + fetches its own. The macOS lane is the host itself
     and runs in the working tree, so it has no sync.
     Each of the steps that follow has 20 GiB of memory, or twice that of
     a small box, and one hour at most (`scripts/capped.py`).
  2. Build release with `cargo build --release --locked`.
  3. Run `cargo test --release` (all test targets), then `cargo test`, the
     debug build CI's test jobs run on every platform: `debug_assert!`
     invariants exist only there. Each runs through `scripts/cargo_test.py`,
     which also fails a test binary that ends before reporting every test
     it announced.
  4. On Linux lanes, rerun the lib suite under the register-pressure caps
     (`BADC_MAX_GPR=2 BADC_MAX_FPR=2`, `--lib --features "codegen_test full"`),
     the same scope as CI's pressure matrix, which runs on Linux only. The
     reruns hand every unit's per-function work to four threads
     (`BADC_POOL_THREADS=4`).
  5. Run the gating demos (`GATING_DEMOS` below) through
     `scripts/run_demos.py`, which runs them concurrently; every demo the
     lane's kind selects runs, `--demo-jobs` bounds only how many at once.
     A Linux lane builds the OpenSSL configuration the run's
     `OPENSSL_ASSIGNMENTS` entry gives its architecture; consecutive runs
     alternate the entries (`--openssl-plan`, `--openssl-assignment`).
  6. Check the compile-throughput counters over the QuickJS corpus the
     demos just fetched, as CI's perf job does, and that the corpus lowers
     to the same objects on one backend thread and on four
     (`scripts/thread_parity.py`); the Windows lanes run the latter only.
  7. On Linux lanes, regenerate `tests/snapshots/` and fail on drift, as
     CI's `snapshots clean` job does. Skip with `--no-snapshots`.
  8. On Linux lanes, compile, link and boot the pinned `defconfig` kernel
     with badc -- CI's kernel corpus -- under the box's own emulator, the
     same four boots plus displacement probes CI runs. A box without that
     emulator keeps the compile + link cover and says so in its summary
     line. Skip with `--no-kernel`. `--nested-kvm` adds one boot under the
     box's KVM in which the badc kernel runs a guest of its own on the qemu
     demo's badc-built emulator; off by default, and skipped where the box
     offers no nesting.

Usage (one `--box` flag per lane):

    python3 scripts/validate_local_boxes.py \\
        --box xps=xps-8930.local:~/src/compilers/badc/:linux \\
        --box krom2=krom2.local:~/src/compilers/badc/:linux \\
        --box win=kromyrzen.local:R:/src/compilers/badc/:windows \\
        --box mac=macos

The `name` segment is the prefix that gets printed on every output
line so parallel lane output stays attributable. A remote lane is
`name=host:path:kind` with `kind` `linux` or `windows`; the sync + test
commands switch accordingly. `name=macos` is the host lane: macOS is the
only Mach-O and SDK-libc target in the matrix and needs no transport to
reach.

A non-zero exit means at least one lane failed.
"""

from __future__ import annotations

import argparse
import contextlib
import os
import secrets
import shlex
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Iterator

import frontend_checks
import host_load

REPO_ROOT = Path(__file__).resolve().parents[1]


def kernel_release() -> str:
    """The pinned release, from the script that fetches it. The kernel
    scripts are siblings rather than a package, so their directory is on the
    path only for the import (`setup` is a common name). Imported on use:
    they need fcntl, and run_demos.py reads the roster here on Windows too."""
    sys.path.insert(0, str(REPO_ROOT / "demos" / "linux"))
    try:
        import setup as linux_setup
    finally:
        sys.path.pop(0)
    return linux_setup.DEFCONFIG_KERNEL[0]

# Lane kinds a demo runs on. Not every off-platform demo skips with a
# zero status -- demos/chibicc exits 2 on Windows -- so the kinds are
# named rather than left to the demo.
ALL = frozenset({"linux", "windows", "macos"})
POSIX = frozenset({"linux", "macos"})
LINUX = frozenset({"linux"})
MACOS = frozenset({"macos"})
WINDOWS = frozenset({"windows"})

# Demos to run at a time per lane. Several drive their own thread pool
# (demos/qemu takes cpu_count), so the width trades lane wall clock
# against oversubscription rather than scaling with core count.
DEMO_JOBS = 4

# Longest first: the phase ends when the last long demo does, so one
# that starts late after the pool drains extends the phase by its whole
# duration. The four leading slots are the measured long poles; the two
# configurations of qemu share one (run_demos.slots).
GATING_DEMOS = (
    # OpenSSL's own suite (`make test`, every recipe) over libcrypto, libssl
    # and the programs badc compiled and linked, at -O0 and -O, in CI's two
    # configurations: the C implementations, and with --asm the perlasm
    # modules badc assembled behind the CPU-feature dispatch. A front-end
    # defect that stopped this build reached CI while the board was green on
    # all five lanes. A Linux lane runs one configuration, the one its
    # architecture has in the run's OPENSSL_ASSIGNMENTS entry; its
    # timer-bound recipes run after the pool (run_demos.AFTER_POOL). Alone,
    # the C configuration takes 501 s on the x86_64 box and 457 s on the
    # aarch64 one, --asm 243 s and 205 s; the demo phase, 155 s and 131 s
    # without openssl, took 855 s and 253 s under assignment 0 and 338 s and
    # 519 s under assignment 1.
    ("demos/openssl/smoke.py@untimed", LINUX),
    ("demos/openssl/smoke.py@asm-untimed", LINUX),
    ("demos/openssl/smoke.py@timed", LINUX),
    ("demos/openssl/smoke.py@asm-timed", LINUX),
    # badc's own Modula-2, Hare, C3, Zig, Fortran, and Rust frontends, through the binary
    # the lane builds with them (run_demos.FRONTENDS): gcc's gm2 testsuite
    # and ACK's Modula-2 sources everywhere; `badc --hare` over harec's tests
    # and the Hare standard library's everywhere, and the Hare toolchain built
    # with badc on the POSIX lanes, as QBE has no Windows target, 111 to 482 s
    # a lane; C3's compiler built from C, 58 s and 92 s on the Windows lanes,
    # and the C3 frontend over C3's test suite, unit tests and standard
    # library, 542 s and 752 s there, everywhere; the unit tests of eight Zig
    # libraries everywhere, 6 to 12 s a lane; Reference BLAS and LAPACK,
    # MINPACK, FFTPACK and QUADPACK built at -O with --verify-ssa, with their
    # own tests, everywhere, 21 to 50 s a lane; a Rust program over 25 popular
    # crates, and the test suites of eleven, everywhere.
    ("demos/modula2/smoke.py", ALL),
    ("demos/hare/smoke.py", ALL),
    ("demos/c3/smoke.py", ALL),
    ("demos/c3/frontend_smoke.py", ALL),
    ("demos/zig/smoke.py", ALL),
    ("demos/fortran/smoke.py", ALL),
    ("demos/rust/smoke.py", ALL),
    # Ghostty's terminal core with its C library, built at -O with
    # --verify-ssa in Debug mode, and its 3752 unit tests.
    ("demos/ghostty/smoke.py", MACOS),
    # The only demo that drives ./configure + make and replays the
    # Makefile's own compile lines through badc, and the only one
    # running an upstream suite (tests/all.tcl) against a zero-failure
    # baseline. The longest demo in the roster, so it sets the floor.
    # Its timer-bound tests run after the pool (run_demos.AFTER_POOL).
    ("demos/tcl/smoke.py@untimed", POSIX),
    ("demos/tcl/smoke.py@timed", POSIX),
    # PE32+ EFI applications for both Windows targets, --freestanding,
    # badc's own linker, no GenFw: the EFIAPI ABI surface and the
    # subsystem-10 header, which no hosted demo reaches. Boots the
    # images where QEMU and firmware are installed.
    ("demos/edk2/smoke.py", ALL),
    # A library's own CMake with badc as the C compiler, the only demo
    # where a build system identifies badc and probes its ABI, and its C++
    # unit test linked against the badc-built library: every algorithm's
    # known answers, on aarch64 over badc-assembled assembly. 267 s on the
    # x86_64 box and 279 s on the aarch64 one, inside the phase openssl
    # sets. Needs cmake and a C++ compiler.
    ("demos/symcrypt/smoke.py", LINUX),
    # The widest corpus in the tree (1722 units on aarch64, 1518 on
    # x86_64) and the only pure self-link -- badc's own linker over
    # 100%-badc objects, no system linker. The two levels CI's qemu job
    # builds, back to back in one slot (run_demos.DEMO_ENV): -O0, and -O
    # with --verify-ssa on every unit. After the pool each emulator boots the
    # published kernel bundle to a shell through the box's UEFI firmware and
    # powers off, with the host to itself: beside the pool the guest of the
    # -O0 one did not get past its delay loop, twice in the x86_64 lane. An
    # -O emulator that compiled, linked and ran faulted in that boot on CI
    # while this board, building -O0 alone and booting nothing, was green
    # on all five lanes; --verify-ssa names that pass defect at compile
    # time. Builds and boots take 67 s on the idle aarch64 box and 85 s on
    # the x86_64 one, against 24 s and 27 s for the -O0 build alone. Needs pkg-config, the glib, zlib and libfdt
    # development packages, and OVMF (x86_64) or AAVMF (aarch64).
    ("demos/qemu/smoke.py@O0-build", LINUX),
    ("demos/qemu/smoke.py@O-build", LINUX),
    ("demos/qemu/smoke.py@O0-boot", LINUX),
    ("demos/qemu/smoke.py@O-boot", LINUX),
    # The whole upstream src/ tree five ways, deliberately not
    # amalgamated: BearSSL reuses `static` names across files, so this
    # is the internal-linkage and cross-TU exercise. Runs 17 KAT suites.
    ("demos/bearssl/smoke.py", ALL),
    ("demos/sqlite3/smoke.py", ALL),
    ("demos/lua/smoke.py", ALL),
    ("demos/miniz/smoke.py", ALL),
    ("demos/monocypher/smoke.py", ALL),
    ("demos/stb/smoke.py", ALL),
    ("demos/tweetnacl/smoke.py", ALL),
    ("demos/quickjs/smoke.py", ALL),
    ("demos/raylib/smoke.py", ALL),
    ("demos/curl/smoke.py", ALL),
    # Cooperative-concurrency demos gate the inline-asm context switch
    # (sp move + setjmp/longjmp); POSIX-gated, they skip cleanly on
    # Windows and off x86-64.
    ("demos/libmill/smoke.py", ALL),
    ("demos/libdill/smoke.py", ALL),
    ("demos/coroutines/smoke.py", ALL),
    # A badc-built assembler runs its own golden suite, so a wrong value
    # in compiled code surfaces as a runtime failure rather than a bad
    # object. Every other demo here compiled clean while this caught a
    # stale-value miscompile, so it gates too.
    ("demos/nasm/smoke.py", ALL),
    # DOOM built by badc at -O0 and -O and by the lane's reference compiler
    # (cc, cl on Windows) at -O0 and -O2, each playing Freedoom's four
    # attract-mode demos headless, 24200 frames at 320x200; the first frame
    # whose hash differs from the reference's fails it, written from both
    # images. 24 to 67 s a lane, of which the badc runs take 7 to 29 s.
    ("demos/doom/smoke.py", ALL),
    # The only demo feeding badc an amalgamation on stdin (`badc -`)
    # with #line markers driving DWARF file attribution.
    ("demos/bzip2/smoke.py", ALL),
    # libm calls and their FP return register, compound-assign int->FP
    # conversion, and a JIT dlopen of libm.
    ("demos/kissfft/smoke.py", ALL),
    # Links system GUI libraries -- user32/gdi32, libX11.so.6, libobjc +
    # AppKit -- for all five targets from any host, plus #pragma
    # subsystem and #pragma entrypoint. The only cover for linking a
    # non-libc system library on a target that is not the host.
    ("demos/gui_hello/smoke.py", ALL),
    # PE subsystem bytes (CUI and NATIVE) and the ntdll HANDLE-returning
    # bindings, where a 64-bit return truncation would show.
    ("demos/nt_loader/smoke.py", ALL),
    # A Windows GUI program of 456 C units built against the SDK's and MSVC's
    # headers, linked with cl C++ objects, MASM / armasm objects, rc
    # resources and the static VC runtime, at -O0 and -O, and phlib's
    # self-test run. An x86-64 flag-reuse miscompile that formatted 1234 as
    # "1234" at -O was caught only here while the board was green.
    # 135 s on the x64 box and 217 s on the arm64 one.
    ("demos/systeminformer/smoke.py", WINDOWS),
    # Fourteen boots of PE32+ EFI kernels under QEMU/OVMF, both arches at
    # -O0 and -O: the only cover for a naked-function ISR and the context
    # switch it performs. A prologue change that used the caller's register
    # home area -- which a thread entered by `iretq` never gets -- stopped
    # the scheduler here while every other demo stayed green. 51-52 s a lane
    # for the fourteen boots on an idle box: the emulator stops at the
    # markers, so only a boot that never prints them spends its budget.
    ("demos/kernel/smoke.py", LINUX),
    # A self-hosting compiler's TU set across x86_64/aarch64 and
    # ELF/Mach-O/PE; locks in bitfield storage units (6.7.2.1p11),
    # <inttypes.h> PRI/SCN, and the Win64 16-byte-aligned jmp_buf.
    ("demos/tinycc/smoke.py", ALL),
    # POSIX libc surface no other demo here spells (fork/execvp/waitpid,
    # glob, dirname, open_memstream, strtold) and file-scope compound
    # literals. Exits 2 on Windows.
    ("demos/chibicc/smoke.py", POSIX),
    # A termios + termcap editor: the only demo linked against the
    # system terminfo library and the only one run interactively, under
    # a pty, through its startup-file language and raw keystrokes, with
    # a host-cc build as the reference. The terminal layer is POSIX-only
    # upstream.
    ("demos/uemacs/smoke.py", POSIX),
    # The only demo over the termios speed accessors, where the pinned
    # glibc symbol version and the Bnnn codes <termios.h> states are one
    # decision: a mismatch is EINVAL out of cfsetospeed before the
    # program does anything, and it reached CI green on all five lanes.
    # Driven over a pty pair standing in for the serial port, against a
    # host-cc reference. 5 s on the x86_64 box.
    ("demos/picocom/smoke.py", POSIX),
)

# Out of the roster, measured on the boxes rather than assumed:
#   demos/yasm     Red on both Linux boxes before badc is at fault: its
#                  host-cc reference build hits the boxes' gcc defaulting
#                  to -std=c23, where yasm's own
#                  `enum boolean { false = FALSE, ... }` is a syntax
#                  error. badc's yasm builds and runs on both.
#   demos/python   POSIX-only, and red on the aarch64 box in its host
#                  reference build: CPython's own checksharedmods step
#                  faults in sysconfig before badc compiles anything.
#                  The dynamic export of a BSS global, which this entry
#                  used to name as the blocker, is implemented in
#                  synth_build.rs; whether anything else blocks the demo
#                  cannot be told until the host build runs.


# The kernel step's corpus is the pinned `defconfig` release setup.py fetches,
# which is the tree CI's `kernel` job builds -- the only kernel corpus there
# is. setup.py reduces the directory to that release and names the tree, so a
# release a previous pin left here is neither built nor selectable. One tree
# per box, so setup.py and verify.py hold it exclusively (demos/linux/ktree.py)
# and a second run on the box is refused rather than cleaning under the first.
KERNEL_CACHE = "~/.cache/badc-kernel-gate"

# Per-architecture unit floors, the same values as the `kernel` job's matrix in
# .github/workflows/ci.yml. A count below the floor means units dropped out of
# the build. Update both together.
KERNEL_FLOORS = {"aarch64": 4250, "x86_64": 2920}

# Seconds a single boot may take before it is abandoned, the same cap CI's
# kernel job passes. It bounds the phase when the image does not boot at all:
# an image that boots reaches the marker and ends the emulator well inside it.
KERNEL_BOOT_TIMEOUT = 90

# The OpenSSL configuration each Linux box's architecture builds, by gate
# run: one run takes an entry, the next the other, so two consecutive runs
# cover CI's four (architecture, configuration) jobs. The entry the next run
# takes is kept on the host, in the repository's common git directory, so
# every worktree's runs share it and no box holds it.
OPENSSL_ASSIGNMENTS = ({"x86_64": "c", "aarch64": "asm"}, {"x86_64": "asm", "aarch64": "c"})
OPENSSL_STATE = "badc-gate-openssl"


@dataclass
class Box:
    name: str
    host: str
    remote_path: str
    kind: str  # "linux" | "windows" | "macos"
    host_vm: bool = False  # a VM on this host: `remote.<name>.badcHostVm`

    @property
    def short(self) -> str:
        return self.name


def parse_box(spec: str) -> Box:
    """Parse a `--box name=host:path:kind` spec, or `--box name=macos`
    for the host lane, which has no transport. The `path` may contain
    colons (e.g. Windows `R:/src/compilers/badc/`); split on `:` from
    the left for `name` and `host`, then from the right for `kind`."""
    if "=" not in spec:
        raise argparse.ArgumentTypeError(
            f"`--box` expects `name=host:path:kind` or `name=macos`, got {spec!r}"
        )
    name, rest = spec.split("=", 1)
    if ":" not in rest:
        if rest.strip().lower() != "macos":
            raise argparse.ArgumentTypeError(
                f"`--box {name}=...` body must be `host:path:kind`, or `macos` "
                f"for the host lane, got {rest!r}"
            )
        if sys.platform != "darwin":
            raise argparse.ArgumentTypeError(
                f"`--box {name}=macos` runs on the host, which is "
                f"{sys.platform!r}, not macOS"
            )
        return Box(name=name, host="", remote_path=str(REPO_ROOT), kind="macos")
    host, rest = rest.split(":", 1)
    if ":" not in rest:
        raise argparse.ArgumentTypeError(
            f"`--box {name}=...` body needs a `:kind` suffix, got {rest!r}"
        )
    path, kind = rest.rsplit(":", 1)
    kind = kind.strip().lower()
    if kind == "macos":
        raise argparse.ArgumentTypeError(
            f"`--box {name}=...` macos is the host lane and takes no host or "
            f"path; write `--box {name}=macos`"
        )
    if kind not in ("linux", "windows"):
        raise argparse.ArgumentTypeError(
            f"`--box {name}=...` kind must be `linux` or `windows`, got {kind!r}"
        )
    return Box(name=name, host=host, remote_path=path, kind=kind)


# The step a lane was last seen entering, per lane, so the closing
# summary can name what failed instead of only its exit code. POSIX
# lanes report from `step()` on failure; Windows lanes announce each
# step as they enter it, and the chain stops at the one that failed.
LANE_STEP: dict[str, str] = {}
STEP_MARK = "--- lane step"

# What a lane covered less of than this script describes -- a step that found
# no emulator, say. Announced by the lane and repeated in the closing summary,
# because a green board is read there and not in the middle of a lane's log.
LANE_NOTES: dict[str, list[str]] = {}
NOTE_MARK = "--- lane note"

NODE_NOTE = f"{NOTE_MARK} no node: the tests that run WebAssembly modules skip"
# Where a Windows box keeps node, off the account's PATH.
WINDOWS_NODE = r"R:\tools\node-v*-win-*"

# What a lane built that a green line does not otherwise state -- the kernel
# release, which used to be whichever tree the cache happened to hold first.
LANE_CORPUS: dict[str, list[str]] = {}
CORPUS_MARK = "--- lane corpus"


def stream(prefix: str, cmd: list[str], stdin_text: str | None = None) -> int:
    """Run `cmd`, prefixing every output line with `prefix` so
    parallel lane outputs stay attributable. `stdin_text` is written and
    the pipe closed before the output is read: it carries whatever holds
    the token -- the whole step script on the POSIX lanes, the token line
    alone on the Windows ones -- so that neither this process's command
    line nor the remote shell's exposes it to the process list. Both are
    well under the 64K pipe buffer, so the write completes without the
    reader running."""
    proc = subprocess.Popen(
        cmd,
        stdin=subprocess.PIPE if stdin_text is not None else None,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        errors="replace",
        bufsize=1,
    )
    if stdin_text is not None:
        assert proc.stdin is not None
        proc.stdin.write(stdin_text)
        proc.stdin.close()
    assert proc.stdout is not None
    for line in proc.stdout:
        if line.startswith(STEP_MARK):
            LANE_STEP[prefix] = line.strip()
        elif line.startswith(NOTE_MARK):
            LANE_NOTES.setdefault(prefix, []).append(
                line[len(NOTE_MARK) :].strip()
            )
        elif line.startswith(CORPUS_MARK):
            LANE_CORPUS.setdefault(prefix, []).append(
                line[len(CORPUS_MARK) :].strip()
            )
        sys.stdout.write(f"[{prefix}] {line}")
        sys.stdout.flush()
    return proc.wait()


# The commit every Linux lane checks out; `main` sets it once.
SYNC_COMMIT = ""


def git_out(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", *args], cwd=REPO_ROOT, capture_output=True, text=True)


def lane_commit() -> str:
    """HEAD, or when tracked files differ from it, a commit of those changes
    that no ref names (`git stash create`): what `--allow-dirty` gates."""
    return git_out("stash", "create").stdout.strip() or git_out("rev-parse", "HEAD").stdout.strip()


def openssl_state() -> Path:
    return REPO_ROOT / git_out("rev-parse", "--git-common-dir").stdout.strip() / OPENSSL_STATE


def openssl_next(state: Path) -> int | None:
    """The OPENSSL_ASSIGNMENTS index the next run takes; None before any run
    has advanced it."""
    try:
        return int(state.read_text().split()[1]) % len(OPENSSL_ASSIGNMENTS)
    except (OSError, IndexError, ValueError):
        return None


def openssl_advance(state: Path, ran: int) -> int:
    nxt = (ran + 1) % len(OPENSSL_ASSIGNMENTS)
    tmp = state.with_name(state.name + ".tmp")
    tmp.write_text(f"next {nxt}\n")
    tmp.replace(state)
    return nxt


def openssl_advances(linux: list[str], corpus: dict[str, list[str]], override: bool) -> bool:
    """A run moves to the other assignment once every Linux lane in it reached
    the demo phase and so built its configuration, pass or fail. A lane that
    stopped earlier built none, and the run's assignment stays for the next
    one; an override leaves the state alone."""
    return (not override and bool(linux) and
            all(any(c.startswith("openssl ") for c in corpus.get(lane, ())) for lane in linux))


def openssl_select(assignment: int) -> list[str]:
    """Steps that set `$ossl` to the box architecture's configuration and name
    it in the closing summary."""
    arms = " ".join(f"{arch}) ossl={cfg};;" for arch, cfg in OPENSSL_ASSIGNMENTS[assignment].items())
    return [
        f"case $(uname -m) in {arms} *) ossl=c;; esac",
        f'echo "{CORPUS_MARK} openssl $ossl on $(uname -m), assignment {assignment}"',
    ]


def box_remote(box: Box) -> bool:
    """Point the git remote named after the lane at the box's tree over ssh,
    adding it on first use. A remote of that name on another host is refused
    rather than repointed, so a lane cannot take over `origin`."""
    url = f"{box.host}:{box.remote_path}"
    got = git_out("remote", "get-url", box.name)
    current = got.stdout.strip()
    if got.returncode != 0:
        ok = git_out("remote", "add", box.name, url).returncode == 0
    elif current == url:
        ok = True
    elif not current.startswith(f"{box.host}:"):
        sys.stderr.write(
            f"[{box.short}] git remote `{box.name}` points at {current}, not "
            f"{box.host}; give the lane another name\n"
        )
        return False
    else:
        ok = git_out("remote", "set-url", box.name, url).returncode == 0
    return ok and all(
        git_out("config", f"remote.{box.name}.{key}", value).returncode == 0
        for key, value in pack_commands(box)
    )


def pack_commands(box: Box) -> list[tuple[str, str]]:
    """The remote pack commands a box needs. Windows OpenSSH runs a command
    under cmd.exe, which keeps the single quotes git puts around the
    repository path; PowerShell removes them."""
    if box.kind != "windows":
        return []
    return [
        (key, f"powershell -NoProfile -Command git {cmd}")
        for key, cmd in (("uploadpack", "upload-pack"), ("receivepack", "receive-pack"))
    ]


def box_prepare_command(box: Box) -> str:
    """Make the box's tree a git repository; an existing directory becomes one."""
    if box.kind == "windows":
        # The tree gets the line endings of CI's checkouts: Git for Windows
        # converts them. One with others is checked out anew, without its index.
        path = box.remote_path.replace("/", "\\")
        convert = "(git config --local core.autocrlf | findstr true >NUL || del /q .git\\index 2>NUL & git config core.autocrlf true)"
        return f'cmd /c "mkdir {path} 2>NUL & cd /d {path} && git init -q && {convert}"'
    return f"mkdir -p {box.remote_path} && cd {box.remote_path} && {{ test -d .git || git init -q; }}"


def box_checkout_command(box: Box, commit: str) -> str:
    """Tracked files become the commit's and untracked leftovers go; ignored
    build outputs and demo caches stay, so a lane builds incrementally. A tree
    a previous run's lane still runs in is left alone (scripts/lane_guard.py);
    a tree from before the guard has none to run."""
    if box.kind == "windows":
        path = box.remote_path.replace("/", "\\")
        guard = r"(if exist scripts\lane_guard.py python scripts\lane_guard.py check)"
        # Other attributes can mean other line endings for files that stay the same.
        renew = (f"(git diff --quiet HEAD {commit} -- .gitattributes 2>NUL"
                 r" || del /q .git\index 2>NUL || ver >NUL)")
        return (
            f'cmd /c "cd /d {path} && {guard} && {renew} && '
            f'git checkout -q -f --detach {commit} && git clean -ffdq"'
        )
    guard = "{ ! test -f scripts/lane_guard.py || python3 scripts/lane_guard.py check; }"
    return (
        f"cd {box.remote_path} && {guard} && "
        f"git checkout -q -f --detach {commit} && git clean -ffdq"
    )


def sync_git(box: Box, github_token: str) -> int:
    commit = SYNC_COMMIT or lane_commit()
    rc = stream(box.short, ["ssh", box.host, box_prepare_command(box)])
    # `--no-verify`: the pre-push hook guards pushes to the shared remote,
    # and the lane runs its checks itself; parallel lanes would each rerun
    # it against the same build directory.
    if rc == 0:
        rc = stream(
            box.short,
            ["git", "-C", str(REPO_ROOT), "push", "-q", "-f", "--no-verify", box.name,
             f"{commit}:refs/validate/lane"],
        )
    if rc == 0:
        rc = stream(box.short, ["ssh", box.host, box_checkout_command(box, commit)])
    return rc


# Each step's output is captured to a file rather than piped through
# `tail`: a green step is worth three lines and the checks that its tests
# skipped, which another machine may run, but a red one has to arrive
# whole. Truncating uniformly discarded exactly the part that names the
# failure -- cargo prints `failures:`, the test name and `test result:
# FAILED` before the final `error:` line, so a tail of the merged stream
# kept the error and dropped what it referred to.
FAIL_TAIL_LINES = 120

# Each step has limits for memory and time (scripts/capped.py).
STEP_FN = (
    "step() { "
    'log=$(mktemp); if python3 scripts/capped.py -- "$@" > "$log" 2>&1; then '
    'grep -a "^cargo_test.py: " "$log" || true; '
    'grep -av "^cargo_test.py: " "$log" | tail -3; rm -f "$log"; '
    'else rc=$?; echo "--- lane step FAILED (rc=$rc): $*"; '
    f'tail -{FAIL_TAIL_LINES} "$log"; rm -f "$log"; exit $rc; fi; '
    "}"
)


WINDOWS_CAPPED = r"python scripts\capped.py -- "


def frontend_commands(python: str, *, debug_lib: bool = False) -> list[str]:
    """Keep the binary for the frontend demos separate from the full build."""
    import run_demos

    steps = ["build", "unit", "cli"]
    if debug_lib:
        steps.append("debug-unit")
    return [
        f"{python} scripts/frontend_checks.py {step} --target-dir {run_demos.FRONTENDS_TARGET}"
        for step in steps
    ]


def frontend_debug_cli(python: str) -> str:
    import run_demos

    return f"{python} scripts/frontend_checks.py debug-cli --target-dir {run_demos.FRONTENDS_TARGET}"


def kernel_steps(nested: bool = False) -> list[str]:
    """Compile, link and boot the pinned defconfig kernel with badc.

    The architecture is the box's own: setup.py and verify.py both default to
    the host. The link decides one set of failures -- a unit badc cannot
    compile, one that fell back, a link badc could not make, an undefined
    reference, a unit count below the floor -- and whether the image runs is
    another, which has failed CI with this board green on every lane. So the
    boots run here too, the four CI runs plus its displacement probes, under
    the box's own `qemu-system-<arch>`; both machines take the emulator's
    `-kernel` loader and no firmware from elsewhere. Without that emulator the
    step keeps the compile and the link and records a lane note. setup.py is
    idempotent: it re-verifies the cached tarball's sha256 and reconfigures,
    so only the first run on a box pays the download.

    `nested` adds verify.py's nested boot: under the box's KVM, the badc
    kernel runs the qemu demo's badc-built emulator on its own image, so the
    KVM it was built with runs a guest. The emulator is the demo phase's
    product, found under its cache; x86_64 fetches the demo's ROM set for
    it as CI's kernel job does. verify.py reports the boot skipped where the
    box has no /dev/kvm or its emulator or CPU model offers no nesting."""
    floors = " ".join(f"{a}) floor={n};;" for a, n in KERNEL_FLOORS.items())
    initramfs = f"{KERNEL_CACHE}/initramfs.cpio.gz"
    steps = [
        f"step python3 demos/linux/setup.py --cache {KERNEL_CACHE}",
        # setup.py names the tree from its own pin. Globbing the cache took
        # directory order instead, so a box still holding a superseded
        # release gated on that one and reported success.
        f"ktree=$(python3 demos/linux/setup.py --cache {KERNEL_CACHE} "
        f'--print-tree) || {{ echo "{STEP_MARK} FAILED (rc=$?): resolve the '
        f'pinned kernel tree"; exit 1; }}',
        f'echo "{CORPUS_MARK} kernel $(basename "$ktree") defconfig"',
        f"case $(uname -m) in {floors} *) floor=0;; esac",
        'emu=$(command -v "qemu-system-$(uname -m)" || true)',
        # The boot arguments as positional parameters: `--qemu-args` carries a
        # space and would not survive an unquoted expansion of a plain string.
        f'if [ -n "$emu" ]; then '
        f"step python3 demos/linux/initramfs.py -o {initramfs}; "
        f'set -- --initramfs {initramfs} --qemu "$emu" --qemu-args "-nic none" '
        f"--boot-timeout {KERNEL_BOOT_TIMEOUT}; "
        f'else echo "{NOTE_MARK} kernel step did not boot: no '
        f'qemu-system-$(uname -m) on this box; compile and link only"; '
        f"set -- --no-boot; fi",
    ]
    if nested:
        # The demo phase's -O0 emulator, the build CI's kernel job takes,
        # and on x86_64 the ROM set it reads, fetched as that job fetches
        # it; both ride on the boot arguments.
        steps += [
            'gemu=$(find demos/qemu/.cache -path "*/objs/qemu-system-$(uname -m)" '
            "-type f | sort | head -1)",
            "test -n \"$gemu\" || { echo \"--- no badc-built emulator under "
            "demos/qemu/.cache; the nested boot carries the qemu demo's\"; exit 1; }",
            'if [ -n "$emu" ]; then set -- "$@" --nested-kvm --guest-qemu "$gemu"; fi',
            f"case $(uname -m) in x86_64) step python3 demos/qemu/setup.py "
            f"--pc-bios {KERNEL_CACHE}/pc-bios; "
            f'set -- "$@" --guest-firmware {KERNEL_CACHE}/pc-bios;; esac',
        ]
    return steps + [
        # The boxes' reference compiler is not the one the pinned release was
        # released against; its warnings are not this step's subject, same as
        # in CI.
        "step env KCFLAGS=-Wno-error python3 demos/linux/verify.py "
        '--kernel-dir "$ktree" --linker badc --verify-ssa '
        f'--expect-units "$floor" --workdir {KERNEL_CACHE}/verify-out "$@"',
    ]


def demo_command(box: Box, jobs: int, runner: str, openssl: str = "") -> str:
    """The whole demo phase as one command.

    The demos are independent processes with per-demo cache directories, so
    `run_demos.py` runs them in a pool instead of a serial `&&` chain. It
    prints its roster and pool width; `jobs` bounds concurrency only.
    `openssl` names the OpenSSL configuration the lane keeps."""
    demos = " ".join(d for d, kinds in GATING_DEMOS if box.kind in kinds)
    keep = f" --openssl {openssl}" if openssl else ""
    return f"{runner} scripts/run_demos.py --jobs {jobs}{keep} {demos}"


def posix_steps(
    box: Box, kernel: bool, demos: bool, snapshots: bool, jobs: int,
    nested: bool = False, openssl: int = 0,
) -> list[str]:
    """The step list both POSIX lane kinds run. The Linux-only steps are
    the ones CI runs on Linux only, plus the kernel corpus."""
    steps = []
    if box.kind == "linux":
        # Lint here, not only in the pre-push hook. Code behind
        # `cfg(target_os = "linux")` is not compiled on the macOS host the
        # hook runs on, so clippy cannot see it there at all -- a lint in a
        # Linux-gated path passes every local check and fails in CI. Debug
        # profile, matching the `fmt + clippy` job. The same job's
        # documentation links: Linux-gated items are documented only here.
        # CI's `frontends` job lints and documents the opt-in frontends,
        # which `full` leaves out, on Linux as well.
        # The formatting of the commit under test, as CI's `fmt + clippy`
        # and `feature combos` jobs check it; the pre-push hook checks only
        # the commits it pushes.
        steps.append("step cargo fmt --all -- --check")
        steps.append("step cargo fmt --check --manifest-path playground/wasm/Cargo.toml")
        for features in ("full", frontend_checks.FEATURES):
            steps.append(f'step cargo clippy --all-targets --features "{features}" -- -D warnings')
            steps.append(
                'step env "RUSTDOCFLAGS=-D warnings -A rustdoc::private_intra_doc_links" '
                f'cargo doc --no-deps --features "{features}" --document-private-items'
            )
        # The harness self-checks of the same CI job.
        steps.append("step python3 scripts/harness_self_tests.py")
        # CI's `feature combos` job: every other build here is `full`, where
        # an item only a slimmer configuration leaves unused is still used.
        steps.append("step python3 scripts/feature_combos.py")
        steps.append("step python3 scripts/backend_layers.py")
    # cargo passes a test binary that exits 0 before its last test, which a
    # test running C code in-process can make it do; cargo_test.py fails it.
    steps += [
        "step cargo build --release --locked --features full",
        "step python3 scripts/cargo_test.py --release --features full",
        *(f"step {cmd}" for cmd in frontend_commands("python3", debug_lib=box.kind == "linux")),
        # CI's test jobs build debug on every platform, and a
        # `debug_assert!` holds only there: a violated invariant passes the
        # release run and fails CI (c13fed07f reached CI that way).
        "step python3 scripts/cargo_test.py --features full",
        # Generated programs of the constructs csmith does not emit, against
        # the lane's own compiler: 200 programs, under two minutes.
        "step python3 scripts/shape_fuzz.py --count 20",
        # Random Rust programs of each topic, against the lane's rustc.
        "step python3 scripts/rust_fuzz.py --badc target/frontends/release/badc --count 5",
    ]
    if box.kind == "macos":
        steps.append(f"step {frontend_debug_cli('python3')}")
    if box.kind == "linux":
        # CI additionally runs the suite under register-pressure caps
        # (BADC_MAX_GPR / BADC_MAX_FPR over several N); N=2 is the value
        # that has caught spill-interaction bugs the default banks hide.
        # The capped rerun keeps CI's --lib scope: the caps reach every
        # badc the tests spawn, and an integration fixture asserting an
        # optimization-strength property does not hold under a 2-register
        # bank. CI's pressure matrix is Linux-only, so this lane is too.
        steps.append(
            "step env BADC_MAX_GPR=2 BADC_MAX_FPR=2 BADC_POOL_THREADS=4 python3 scripts/cargo_test.py "
            '--release --lib --features "codegen_test full"'
        )
        # CI's scratch-first row: the x86-64 scratch pair first in a bank of
        # four, every allocation checked. The suite lowers x86-64 code on
        # either architecture's lane.
        steps.append(
            "step env BADC_MAX_GPR=4 BADC_MAX_FPR=4 BADC_X86_SCRATCH_FIRST=1 BADC_VERIFY_ALLOC=1 "
            "BADC_POOL_THREADS=4 "
            'python3 scripts/cargo_test.py --release --lib --features "codegen_test full"'
        )
    if demos:
        linux = box.kind == "linux"
        steps += openssl_select(openssl) if linux else []
        steps.append("step " + demo_command(box, jobs, "python3", "$ossl" if linux else ""))
        # After the demos, which fetch the QuickJS corpus the counters
        # measure. Both are ratios taken within the run, so the lane's
        # own speed cancels and one set of ceilings covers every box;
        # CI's perf job runs the same check.
        steps.append("step python3 scripts/compile_throughput.py --check")
        steps.append("step python3 scripts/thread_parity.py")
    # The macOS host regenerates snapshots after every commit through the
    # post-commit hook, so the drift check adds cover on the Linux lanes
    # only. The kernel corpus is Linux-only.
    if snapshots and box.kind == "linux":
        steps.append("step python3 scripts/snapshot_drift.py")
    # Last: the most expensive step, so the cheaper ones report first.
    if kernel and box.kind == "linux":
        steps += kernel_steps(nested)
    return steps


def posix_script(
    box: Box, github_token: str, kernel: bool, demos: bool, snapshots: bool,
    jobs: int, nested: bool = False, openssl: int = 0, relay: HostLoad | None = None,
) -> str:
    """The step script both POSIX lane kinds run, read by `bash -s` from
    stdin. A `--box` path usually starts with `~`, which expands only
    unquoted; the host lane's path is REPO_ROOT and is quoted. `relay` is
    the socket through which a VM lane's exclusive holders ask the host."""
    path = shlex.quote(box.remote_path) if box.kind == "macos" else box.remote_path
    return (
        f"cd {path} && python3 scripts/lane_guard.py hold && {relay_export(relay)}"
        f"export GITHUB_TOKEN={shlex.quote(github_token)} && "
        f'{{ command -v node >/dev/null || echo "{NODE_NOTE}"; }} && '
        f"{STEP_FN}; "
        + " && ".join(posix_steps(box, kernel, demos, snapshots, jobs, nested, openssl))
        + " && python3 scripts/lane_guard.py release"
    )


def windows_inner(box: Box, demos: bool, jobs: int, relay: HostLoad | None = None) -> str:
    """The Windows lane's `cmd /c` chain, which carries no secret: the
    token arrives on stdin and `set /p` reads it into the environment
    before the chain starts.

    The two token statements are joined with `&` rather than `&&` -- an
    empty token, from a failed `gh auth token`, makes `set /p` report
    failure, and that must not abort the run. The clear ahead of it keeps
    that case from inheriting a value the box already had. Everything
    after is `&&`-chained, so the first failing step ends the lane with
    its own status. `exit /b` is not used anywhere in the chain: it ends
    the whole `cmd /c` rather than one step."""
    # cmd's path separator is the backslash; forward slashes from a
    # caller-supplied --box arg work for some commands but not for
    # `cd /d`, which silently returns success without changing the cwd.
    remote_path = box.remote_path.replace("/", "\\")
    named = [
        ("cargo build", "cargo build --release --locked --features full"),
        ("cargo test", "python scripts/cargo_test.py --release --features full"),
        ("cargo test (debug)", "python scripts/cargo_test.py --features full"),
        *(("frontends", cmd) for cmd in frontend_commands("python")),
    ]
    if demos:
        named.append(("demo phase", demo_command(box, jobs, "python")))
        # The Windows demo set skips the QuickJS smoke before it fetches the
        # corpus, so the step fetches it, as CI's perf job does.
        named.append(("thread parity",
                      "python demos\\quickjs\\setup.py && "
                      f"{WINDOWS_CAPPED}python scripts\\thread_parity.py"))
    # cmd has no `step()` equivalent, so each step announces itself as the
    # chain reaches it, and the last announcement names the step that failed.
    parts = [
        f"cd /d {remote_path}",
        'set "RUSTFLAGS=-D warnings"',
        r"python scripts\lane_guard.py hold",
        # Parenthesized: a `for` takes the rest of the line as its body.
        f'(for /d %d in ({WINDOWS_NODE}) do @set "PATH=%d;%PATH%")',
        f"(node --version >NUL 2>NUL || echo {NODE_NOTE})",
    ]
    if relay:
        parts.append(f"set {host_load.RELAY}={relay.remote}")
    for label, cmd in named:
        parts.append(f"echo {STEP_MARK} {label}")
        parts.append(WINDOWS_CAPPED + cmd)
    parts.append(r"python scripts\lane_guard.py release")
    return "set GITHUB_TOKEN= & set /p GITHUB_TOKEN= & " + " && ".join(parts)


def lane_invocation(
    box: Box, github_token: str, kernel: bool, demos: bool, snapshots: bool,
    jobs: int, nested: bool = False, openssl: int = 0, relay: HostLoad | None = None,
) -> tuple[list[str], str]:
    """The argv and the stdin text for a lane's test phase. The token is
    only ever in the stdin half: a command line is readable from the
    process list by any local user, on the driver host and on the box
    alike."""
    if box.kind == "windows":
        # The chain is quoted whole so the ssh-side cmd /c treats it as one
        # cmd context. Unquoted, only the first `&&` chunk runs under the
        # inner cd and the rest run in the login cwd, where there is no
        # Cargo.toml.
        return (
            [*ssh_argv(box, relay), f'cmd /c "{windows_inner(box, demos, jobs, relay)}"'],
            github_token + "\n",
        )
    script = posix_script(box, github_token, kernel, demos, snapshots, jobs, nested, openssl, relay)
    if box.kind == "macos":
        return ["bash", "-s"], script
    return [*ssh_argv(box, relay), "bash -s"], script


BOX_LOCKS = ("~/.badc-heavy.lock", "~/.badc-kernel.lock")

# Run on the box by python3, which every Linux box has (flock(1) is missing
# on the Mac, where the self-test runs it). It takes the locks its arguments
# name in order, prints LOCKED, and exits once its stdin closes: at the end
# of the lane, or when the driver or its ssh dies.
BOX_LOCK_HOLDER = r'''
import fcntl, os, sys, threading, time
def holders(path):
    try:
        st = os.stat(path)
        key = "%02x:%02x:%d" % (os.major(st.st_dev), os.minor(st.st_dev), st.st_ino)
        with open("/proc/locks") as f:
            pids = [l.split()[4] for l in f if "->" not in l and l.split()[5] == key]
    except (OSError, IndexError):
        return ""
    def cmd(pid):
        try:
            with open(f"/proc/{pid}/cmdline", "rb") as f:
                return f.read().replace(b"\0", b" ").decode(errors="replace").strip()[:160]
        except OSError:
            return "?"
    return "".join(f", held by pid {p}: {cmd(p)}" for p in pids)
threading.Thread(target=lambda: (sys.stdin.read(), os._exit(0)), daemon=True).start()
start = time.time()
for name in sys.argv[1:]:
    path = os.path.expanduser(name)
    fd = os.open(path, os.O_RDONLY | os.O_CREAT, 0o664)
    try:
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print(f"waiting for {name}{holders(path)}", flush=True)
        fcntl.flock(fd, fcntl.LOCK_EX)
print(f"LOCKED {time.time() - start:.0f}", flush=True)
threading.Event().wait()
'''


def box_lock_command(names: tuple[str, ...]) -> str:
    return " ".join(["python3 -c", shlex.quote(BOX_LOCK_HOLDER), *map(shlex.quote, names)])


@contextlib.contextmanager
def box_locks(box: Box, argv: list[str] | None = None, names: tuple[str, ...] = BOX_LOCKS) -> Iterator[bool]:
    """Hold a Linux box's locks `names` for the block; yields whether they
    were taken. The lanes of one run that share a box take them in turn."""
    if box.kind != "linux":
        yield True
        return
    proc = subprocess.Popen(
        argv or ["ssh", box.host, box_lock_command(names)],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )
    assert proc.stdin is not None and proc.stdout is not None
    taken = False
    try:
        for line in proc.stdout:
            if line.startswith("LOCKED"):
                taken = True
                sys.stdout.write(f"[{box.short}] box locks: {' and '.join(names)} held "
                                 f"after {line.split()[1]} s\n")
                break
            sys.stdout.write(f"[{box.short}] box locks: {line}")
        if not taken:
            sys.stdout.write(f"[{box.short}] box locks: not taken, the holder ended ({proc.wait()})\n")
        sys.stdout.flush()
        yield taken
    finally:
        proc.stdin.close()
        try:
            proc.wait(timeout=30)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait()
        if taken:
            sys.stdout.write(f"[{box.short}] box locks: released\n")
            sys.stdout.flush()


class HostLoad:
    """This host's load lock for a lane in a VM on it, whose steps lock only
    the VM's: shared for the lane, and exclusive while a step asks through
    the relay the lane's ssh forwards to `remote` (host_load.RELAY). The
    exclusive grant lets the shared hold go before it waits, so neither
    another lane's exclusive waiter nor this one waits on this lane's hold.
    Under a caller's hold of the lock it takes none, as host_load.held does."""

    def __init__(self, prefix: str, host: str = "", directory: Path | None = None, kind: str = "linux"):
        self.prefix, self.host = prefix, host
        self.hold = host_load.Hold(directory)
        home = str(Path.home())
        marked = host_load.held_directories(os.environ.get(host_load.HELD, ""), home)
        self.outer = self.hold.where in marked
        self.tmp = tempfile.mkdtemp(prefix="badc-relay-")
        self.local = os.path.join(self.tmp, "s")
        # Windows' cmd chain reaches it on a TCP port below its dynamic range.
        self.remote = (f"127.0.0.1:{20000 + secrets.randbelow(20000)}" if kind == "windows"
                       else f"/tmp/badc-host-load-{secrets.token_hex(8)}.sock")
        self.server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.server.bind(self.local)
        self.server.listen()
        self.mutex = threading.Lock()
        self.closed = False

    def log(self, text: str) -> None:
        sys.stdout.write(f"[{self.prefix}] host load lock: {text}\n")
        sys.stdout.flush()

    def take(self, exclusive: bool) -> str:
        if self.outer:
            return "under the caller's hold, not alone"
        return f"after {self.hold.take(exclusive):.0f} s"

    def __enter__(self) -> HostLoad:
        self.log(f"shared, {self.take(False)}")
        threading.Thread(target=self.serve, daemon=True).start()
        return self

    def serve(self) -> None:
        while True:
            try:
                conn, _ = self.server.accept()
            except OSError:
                return
            threading.Thread(target=self.grant, args=(conn,), daemon=True).start()

    def grant(self, conn: socket.socket) -> None:
        with conn, self.mutex:
            if conn.makefile("rb").readline() != b"exclusive\n" or self.closed:
                return
            self.log("a step asks for it exclusively; waiting for its other holders")
            self.log(f"exclusive for the step, {self.take(True)}")
            try:
                conn.sendall(host_load.GRANTED)
                while conn.recv(64):
                    pass
            except OSError:
                pass
            if self.closed:
                self.hold.release()
            else:
                self.log(f"shared again, {self.take(False)}")

    def __exit__(self, *exc: object) -> None:
        self.closed = True
        with contextlib.suppress(OSError):
            self.server.shutdown(socket.SHUT_RDWR)
        self.server.close()
        # A grant still in progress lets the hold go itself when it ends.
        if self.mutex.acquire(blocking=False):
            self.hold.release()
            self.mutex.release()
        shutil.rmtree(self.tmp, ignore_errors=True)
        if self.host and self.remote.startswith("/"):
            subprocess.run(["ssh", self.host, f"rm -f {self.remote}"],
                           stdin=subprocess.DEVNULL, capture_output=True)


class LocksNotTaken(Exception):
    pass


@contextlib.contextmanager
def box_holds(
    box: Box, names: tuple[str, ...] = BOX_LOCKS, lock_argv: list[str] | None = None,
    directory: Path | None = None,
) -> Iterator[HostLoad | None]:
    """The box's locks, then, for a VM on this host, this host's load lock
    (HostLoad), yielded. Every holder of both keeps this order: a VM lane
    waits for this host's lock exclusively while it holds its box's, so one
    who waits for a box's lock under a hold of this host's deadlocks it."""
    with box_locks(box, lock_argv, names) as locked:
        if not locked:
            raise LocksNotTaken(box.short)
        if not box.host_vm:
            yield None
            return
        with HostLoad(box.short, box.host, directory, box.kind) as relay:
            yield relay


def ssh_argv(box: Box, relay: HostLoad | None) -> list[str]:
    """ssh to the box, forwarding the relay's socket into it."""
    forward = ["-o", "ExitOnForwardFailure=yes", "-R", f"{relay.remote}:{relay.local}"] if relay else []
    return ["ssh", *forward, box.host]


def relay_export(relay: HostLoad | None) -> str:
    return f"export {host_load.RELAY}={shlex.quote(relay.remote)} && " if relay else ""


def sync_none(box: Box, github_token: str) -> int:
    """The host lane runs in the working tree; nothing to ship, but not
    into a tree a previous run's lane still runs in."""
    busy = subprocess.run(
        [sys.executable, "scripts/lane_guard.py", "check"],
        cwd=REPO_ROOT, capture_output=True, text=True,
    )
    for line in busy.stdout.splitlines():
        sys.stdout.write(f"[{box.short}] {line}\n")
    return busy.returncode


def run_box(
    box: Box, github_token: str, kernel: bool, demos: bool, snapshots: bool,
    jobs: int, nested: bool = False, openssl: int = 0,
) -> int:
    try:
        with box_holds(box) as relay:
            return run_lane(box, github_token, kernel, demos, snapshots, jobs, nested, openssl, relay)
    except LocksNotTaken:
        sys.stdout.write(f"[{box.short}] FAIL: the box locks were not taken\n")
        return 1


def run_lane(
    box: Box, github_token: str, kernel: bool, demos: bool, snapshots: bool,
    jobs: int, nested: bool, openssl: int, relay: HostLoad | None,
) -> int:
    sync = sync_none if box.kind == "macos" else sync_git
    rc = sync(box, github_token)
    if rc != 0:
        sys.stdout.write(f"[{box.short}] SYNC FAILED ({rc})\n")
        return rc
    start = time.time()
    argv, stdin_text = lane_invocation(
        box, github_token, kernel, demos, snapshots, jobs, nested, openssl, relay
    )
    rc = stream(box.short, argv, stdin_text=stdin_text)
    sys.stdout.write(f"[{box.short}] lane wall clock {time.time() - start:.0f}s\n")
    sys.stdout.write(f"[{box.short}] {'OK' if rc == 0 else f'FAIL ({rc})'}\n")
    return rc


def self_test() -> int:
    """Check the properties a lane has to hold: the token reaches the box
    without ever entering a command line, the step script parses, a failing
    step still fails the lane and is still named in the summary, and the
    kernel step boots what it built or says it did not."""
    token = "canary-Tok3n-VALUE"
    boxes = [
        Box("lin", "h", "~/src/compilers/badc/", "linux"),
        Box("win", "h", "R:/src/compilers/badc/", "windows"),
        Box("mac", "", str(REPO_ROOT), "macos"),
    ]
    for box in boxes:
        for demos, nested in ((False, False), (True, False), (True, True)):
            argv, stdin_text = lane_invocation(
                box, token, True, demos, True, DEMO_JOBS, nested
            )
            assert not any(token in a for a in argv), f"{box.kind}: token in {argv}"
            assert token in stdin_text, f"{box.kind}: token not delivered"
            # The POSIX lanes' script is a single `&&` chain carrying compound
            # commands and nested quoting, and it is read by a shell an hour
            # into a remote run. Parse it here instead.
            if box.kind != "windows":
                parse = subprocess.run(
                    ["bash", "-n"], input=stdin_text, text=True,
                    capture_output=True,
                )
                assert parse.returncode == 0, f"{box.kind}: {parse.stderr}"

    # The kernel step boots by default; only the no-emulator branch may say
    # --no-boot, and that branch has to announce itself as a lane note.
    kernel = kernel_steps()
    verify = [s for s in kernel if "verify.py" in s]
    assert len(verify) == 1 and "--no-boot" not in verify[0], verify
    assert "--initramfs" in " ".join(kernel), kernel
    skip = [s for s in kernel if "--no-boot" in s]
    assert len(skip) == 1 and NOTE_MARK in skip[0], skip
    # The nested boot is opt-in: its flag, the demo's emulator and the ROM
    # set ride on the boot arguments, ahead of the same verify.py step.
    assert not any("--nested-kvm" in s or "--guest-qemu" in s for s in kernel)
    nested = kernel_steps(nested=True)
    assert nested[-1] == kernel[-1] and nested[: len(kernel) - 1] == kernel[:-1]
    extra = " ".join(nested[len(kernel) - 1 : -1])
    for flag in ("--nested-kvm", "--guest-qemu", "--pc-bios", "--guest-firmware"):
        assert flag in extra, (flag, extra)
    # The nested boot takes the -O0 emulator, as CI's kernel job does; the
    # demo phase leaves an -O one beside it.
    assert '-path "*/objs/qemu-system-' in extra, extra

    # The qemu demo runs at -O0 and -O on the Linux lanes, both booted
    # through the box's firmware after the pool, and the -O one is built under
    # --verify-ssa.
    # The runner holds a smoke's configurations in one slot: they share its
    # cache. Every entry names a smoke and every configuration is defined.
    import run_demos

    roster = [d for d, kinds in GATING_DEMOS if "linux" in kinds]
    qemu = [d for d in roster if run_demos.script(d) == run_demos.QEMU]
    steps = [(level, step) for step in ("build", "boot") for level in ("O0", "O")]
    assert qemu == [f"{run_demos.QEMU}@{level}-{step}" for level, step in steps], qemu
    for d, (level, step) in zip(qemu, steps):
        env, opt = run_demos.DEMO_ENV[d], "1" if level == "O" else "0"
        assert env["BADC_QEMU_STEP"] == step, env
        assert env["BADC_QEMU_BOOT"] == "gate" and env["BADC_QEMU_REQUIRE_FIRMWARE"] == "1", env
        assert env["BADC_QEMU_OPT"] == env["BADC_QEMU_VERIFY_SSA"] == opt, env
    for d, _ in GATING_DEMOS:
        assert (REPO_ROOT / run_demos.script(d)).is_file(), d
        assert "@" not in d or d in run_demos.DEMO_ENV, d
    slots = run_demos.slots(roster)
    after = [d for d in roster if d in run_demos.AFTER_POOL]
    openssl = "demos/openssl/smoke.py"
    timed = [f"{openssl}@timed", f"{openssl}@asm-timed", "demos/tcl/smoke.py@timed"]
    assert sorted(after) == sorted([*timed, *qemu[2:]]), after
    # OpenSSL runs on the Linux lanes in CI's two configurations, C and
    # --asm, each split as tcl is; the untimed builds share one slot, first.
    assert slots[0] == [f"{openssl}@untimed", f"{openssl}@asm-untimed"], slots
    for c in ("", "asm-"):
        for t in ("untimed", "timed"):
            e = f"{openssl}@{c}{t}"
            assert run_demos.DEMO_ENV[e] == {"BADC_OPENSSL_TESTS": t}, e
            assert run_demos.command(e)[2:] == (["--asm"] if c else []), e
    for box in boxes[1:]:
        assert openssl not in demo_command(box, DEMO_JOBS, "python3"), box.kind
    # A frontend demo runs the badc the lane builds with the frontends.
    for d in ("demos/modula2/smoke.py", "demos/hare/smoke.py", "demos/c3/frontend_smoke.py",
              "demos/zig/smoke.py", "demos/fortran/smoke.py", "demos/rust/smoke.py",
              "demos/ghostty/smoke.py"):
        assert run_demos.DEMO_ENV[d].items() >= run_demos.FRONTENDS.items(), d
    # Every lane builds the libgm2 helpers the Modula-2 smoke links.
    assert run_demos.DEMO_ENV["demos/modula2/smoke.py"]["BADC_M2_REQUIRE_LIBGM2"] == "1"
    linux = posix_steps(boxes[0], False, False, False, 1)
    mac = posix_steps(boxes[2], False, False, False, 1)
    for step in ("build", "unit", "cli", "debug-unit"):
        cmd = f"step python3 scripts/frontend_checks.py {step} --target-dir target/frontends"
        assert cmd in linux, cmd
        assert (cmd in mac) == (step != "debug-unit"), cmd
    debug_cli = f"step {frontend_debug_cli('python3')}"
    assert debug_cli in mac and debug_cli not in linux
    win = windows_inner(boxes[1], True, DEMO_JOBS)
    assert "--target-dir target/frontends" in win
    assert win.index('set "RUSTFLAGS=-D warnings"') < win.index("cargo build")
    # `run_demos.py --lane KIND` schedules this roster, `--openssl` one
    # configuration of it.
    for kind, keep in (("linux", "both"), ("linux", "asm"), ("linux", "c"), ("windows", "both"),
                       ("macos", "both")):
        dry = subprocess.run(
            [sys.executable, str(REPO_ROOT / "scripts" / "run_demos.py"), "--lane", kind,
             "--openssl", keep, "--dry-run"],
            capture_output=True, text=True,
        )
        assert dry.returncode == 0, dry.stderr
        for cfg, timed in (("c", "openssl@timed"), ("asm", "openssl@asm-timed")):
            ran = f"alone, the load lock exclusive: {timed}\n" in dry.stdout
            assert ran == (kind == "linux" and keep in (cfg, "both")), (kind, keep, cfg)
    # Each run gives each architecture one configuration, the other run the
    # other: two runs cover CI's four openssl jobs. The Linux lane picks its
    # own by `uname -m` and names it in the closing summary.
    assert {(a, m[a]) for m in OPENSSL_ASSIGNMENTS for a in m} == {
        (a, c) for a in ("x86_64", "aarch64") for c in ("c", "asm")
    }
    for n, m in enumerate(OPENSSL_ASSIGNMENTS):
        steps = posix_steps(boxes[0], True, True, True, DEMO_JOBS, False, n)
        demo = [s for s in steps if "run_demos.py" in s]
        assert len(demo) == 1 and " --openssl $ossl " in demo[0], demo
        assert steps.index(demo[0]) == steps.index(openssl_select(n)[1]) + 1, steps
        for arch, cfg in m.items():
            pick = subprocess.run(
                ["bash", "-c", f"uname() {{ echo {arch}; }}; " + " && ".join(openssl_select(n))],
                capture_output=True, text=True,
            )
            assert pick.stdout == f"{CORPUS_MARK} openssl {cfg} on {arch}, assignment {n}\n", pick
    # The state advances only when every Linux lane reached its demo phase,
    # and never under an override; it lives in the common git directory.
    reached = {"lin": ["openssl c on x86_64, assignment 0"], "arm": ["openssl asm on aarch64, assignment 0"]}
    assert openssl_advances(["lin", "arm"], reached, False)
    assert not openssl_advances(["lin", "arm"], reached, True)
    assert not openssl_advances(["lin", "arm"], {"lin": reached["lin"]}, False)
    assert not openssl_advances([], reached, False)
    common = Path(git_out("rev-parse", "--git-common-dir").stdout.strip())
    assert openssl_state() == REPO_ROOT / common / OPENSSL_STATE
    with tempfile.TemporaryDirectory() as tmp:
        state = Path(tmp) / OPENSSL_STATE
        assert openssl_next(state) is None
        assert openssl_advance(state, 0) == 1 and openssl_next(state) == 1
        assert openssl_advance(state, 1) == 0 and openssl_next(state) == 0
    # The timer-bound entries start after this pool and another lane's.
    assert run_demos.self_test() == 0
    assert qemu[:2] in slots and sum(map(len, slots)) + len(after) == len(roster), slots
    # A slot is one demo directory's entries, which share its cache.
    assert all(len({Path(run_demos.script(e)).parent for e in s}) == 1 for s in slots), slots
    assert ["demos/c3/smoke.py", "demos/c3/frontend_smoke.py"] in slots, slots
    assert " ".join(qemu) in demo_command(boxes[0], DEMO_JOBS, "python3")

    # The tree the step builds comes from setup.py's pin, not from a glob of
    # the cache: two boxes holding different releases gated on different
    # corpora and both reported success. The release it resolved reaches the
    # closing summary, so a green lane states what it covered.
    assert not any("find" in s and "linux-*" in s for s in kernel), kernel
    resolve = [s for s in kernel if "--print-tree" in s]
    assert len(resolve) == 1 and resolve[0].startswith("ktree=$("), kernel
    assert "--print-tree) || {" in resolve[0], resolve
    assert any(s.startswith(f'echo "{CORPUS_MARK} kernel ') for s in kernel), kernel
    assert kernel_release()

    # Every lane's tests run through scripts/cargo_test.py, which fails a
    # binary that ends before reporting the tests it announced.
    for box in boxes[0], boxes[2]:
        for step in posix_steps(box, True, True, True, DEMO_JOBS):
            assert "cargo test" not in step, step
    assert "cargo test --" not in windows_inner(boxes[1], True, DEMO_JOBS)
    win = Box("win", "h", "R:/src/compilers/badc/", "windows")
    inner = windows_inner(win, True, DEMO_JOBS)
    assert inner.startswith("set GITHUB_TOKEN= & set /p GITHUB_TOKEN= & ")
    assert "cd /d R:\\src\\compilers\\badc" in inner
    # Every step announces itself, and the commands between announcements
    # are `&&`-joined so the first failure ends the chain. `exit /b` would
    # end the whole `cmd /c` at the step that used it.
    assert "exit /b" not in inner
    for label in ("cargo build", "cargo test", "demo phase"):
        assert f" && echo {STEP_MARK} {label} && " in f" && {inner} && ", label
    assert "run_demos.py" in inner
    assert "run_demos.py" not in windows_inner(win, False, DEMO_JOBS)
    # Every step has its limits.
    for part in inner.split(f" && echo {STEP_MARK} ")[1:]:
        assert part.split(" && ", 1)[1].startswith(WINDOWS_CAPPED), part
    assert "capped.py -- \"$@\"" in STEP_FN
    node = inner.index(WINDOWS_NODE)
    assert node < inner.index(STEP_MARK) and f"|| echo {NODE_NOTE})" in inner
    assert NODE_NOTE in posix_script(boxes[0], token, True, True, True, DEMO_JOBS)

    # A failing step has to leave the lane red with the failing step's own
    # status, and to leave its announcement in LANE_STEP for the summary. A
    # note has to reach LANE_NOTES without being taken for a step.
    LANE_STEP.pop("selftest", None)
    LANE_NOTES.pop("selftest", None)
    rc = stream(
        "selftest",
        ["bash", "-s"],
        stdin_text=f"echo '{STEP_MARK} cargo build'\necho '{NOTE_MARK} no emulator'\n"
        f"echo '{STEP_MARK} cargo test'\nexit 3\n",
    )
    assert rc == 3, f"a failing step must fail the lane, got {rc}"
    assert LANE_STEP.get("selftest") == f"{STEP_MARK} cargo test", LANE_STEP
    assert LANE_NOTES.get("selftest") == ["no emulator"], LANE_NOTES
    # A Linux lane checks out the commit being gated, detached, and keeps
    # ignored build outputs; both box-side commands parse.
    lin = Box("lin", "h", "~/src/compilers/badc/", "linux")
    commit = lane_commit()
    assert len(commit) == 40 and all(c in "0123456789abcdef" for c in commit), commit
    checkout = box_checkout_command(lin, commit)
    assert f"--detach {commit}" in checkout and " -x" not in checkout, checkout
    assert '"--no-verify"' in Path(__file__).read_text().split("def sync_git", 1)[1].split("\ndef ", 1)[0]
    for cmd in (box_prepare_command(lin), checkout):
        assert subprocess.run(["bash", "-n"], input=cmd, text=True).returncode == 0, cmd
    # A Windows lane runs the same steps under cmd.exe, and the pack commands
    # behind PowerShell.
    assert box_checkout_command(win, commit) == (
        f'cmd /c "cd /d R:\\src\\compilers\\badc\\ && '
        r'(if exist scripts\lane_guard.py python scripts\lane_guard.py check) && '
        f'(git diff --quiet HEAD {commit} -- .gitattributes 2>NUL'
        r' || del /q .git\index 2>NUL || ver >NUL) && '
        f'git checkout -q -f --detach {commit} && git clean -ffdq"'
    ), box_checkout_command(win, commit)
    # Neither kind checks out over a tree a previous run's lane still runs
    # in: the guard reports the recorded lane shell busy until it ends.
    assert "lane_guard.py check" in checkout.split("git checkout", 1)[0], checkout
    guard = str(Path(__file__).with_name("lane_guard.py"))
    with tempfile.TemporaryDirectory() as tree:
        lane = subprocess.Popen(
            ["bash", "-c", f"{shlex.quote(sys.executable)} {shlex.quote(guard)} hold && exec sleep 60"],
            cwd=tree,
        )
        while not (Path(tree) / ".gate-lane").exists():
            time.sleep(0.05)
        check = [sys.executable, guard, "check"]
        busy = subprocess.run(check, cwd=tree, capture_output=True).returncode
        lane.kill()
        lane.wait()
        free = subprocess.run(check, cwd=tree, capture_output=True).returncode
        assert (busy, free) == (75, 0), (busy, free)
    prepare = box_prepare_command(win)
    assert "git init -q && (" in prepare and "git config core.autocrlf true)" in prepare, prepare
    assert [k for k, _ in pack_commands(win)] == ["uploadpack", "receivepack"] and not pack_commands(lin)
    if host_load.fcntl is not None:
        self_test_box_locks(lin)
        self_test_host_load(token)
    print("[validate_local_boxes] self-test OK")
    return 0


def probe(directory: str, name: str, exclusive: bool) -> bool:
    """Whether a lock in `directory` is free for one more holder in the mode."""
    with open(os.path.join(directory, name), "a") as f:
        try:
            host_load.fcntl.flock(f, (host_load.fcntl.LOCK_EX if exclusive else host_load.fcntl.LOCK_SH)
                                  | host_load.fcntl.LOCK_NB)
            return True
        except BlockingIOError:
            return False


def holder_argv(home: str) -> list[str]:
    return ["env", f"HOME={home}", sys.executable, "-c", BOX_LOCK_HOLDER, *BOX_LOCKS]


def self_test_box_locks(lin: Box) -> None:
    """The holder waits for a held lock and says so, holds both until its
    stdin closes, and goes when it closes during the wait as well."""
    import io

    names = [Path(n).name for n in BOX_LOCKS]
    with tempfile.TemporaryDirectory() as home:
        argv = holder_argv(home)
        with open(os.path.join(home, names[0]), "a") as other:
            host_load.fcntl.flock(other, host_load.fcntl.LOCK_EX)
            gone = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
            assert gone.stdout.readline().startswith(f"waiting for {BOX_LOCKS[0]}")
            gone.stdin.close()
            assert gone.wait(timeout=10) == 0
            holder = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
            waiting = holder.stdout.readline()
            assert waiting.startswith(f"waiting for {BOX_LOCKS[0]}"), waiting
            if Path("/proc/locks").exists():
                assert f", held by pid {os.getpid()}: " in waiting, waiting
        assert holder.stdout.readline().startswith("LOCKED "), "no LOCKED line"
        assert not any(probe(home, n, True) for n in names)
        holder.stdin.close()
        holder.wait(timeout=10)
        assert all(probe(home, n, True) for n in names)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            with box_locks(lin, argv) as taken:
                assert taken and not any(probe(home, n, True) for n in names)
        assert all(probe(home, n, True) for n in names)
        lines = out.getvalue().splitlines()
        assert lines[0].startswith(f"[lin] box locks: {' and '.join(BOX_LOCKS)} held after "), lines
        assert lines[-1] == "[lin] box locks: released", lines


def self_test_host_load(token: str) -> None:
    """A VM lane's exclusive step waits for an exclusive holder on the host
    that queued while the lane held the host's lock shared, then holds it
    exclusively itself; the lane is shared again afterwards. The ssh session
    forwards the relay socket and the script names it."""
    import io

    lock = ".badc-load.lock"
    scripts = str(Path(__file__).resolve().parent)
    env = {k: v for k, v in os.environ.items() if k not in (host_load.HELD, host_load.RELAY)}
    with tempfile.TemporaryDirectory() as host, tempfile.TemporaryDirectory() as vm:
        def phase(directory: str, relay: str = "") -> subprocess.Popen:
            code = (f"import sys, time, pathlib; sys.path.insert(0, {scripts!r}); import host_load\n"
                    f"with host_load.held(True, pathlib.Path({directory!r})):\n"
                    "    print(time.time(), flush=True); time.sleep(0.3); print(time.time(), flush=True)\n")
            return subprocess.Popen([sys.executable, "-c", code], stdout=subprocess.PIPE, text=True,
                                    env={**env, **({host_load.RELAY: relay} if relay else {})})

        out = io.StringIO()
        with contextlib.redirect_stdout(out), HostLoad("vm", directory=Path(host)) as relay:
            assert probe(host, lock, False) and not probe(host, lock, True)
            mac = phase(host)
            time.sleep(0.5)
            assert mac.poll() is None, "an exclusive holder ran beside the lane's shared hold"
            step = phase(vm, relay.local)
            mac_times, step_times = (
                [float(t) for t in p.communicate(timeout=20)[0].splitlines() if t.replace(".", "", 1).isdigit()]
                for p in (mac, step)
            )
            assert mac.returncode == step.returncode == 0
            assert mac_times[1] <= step_times[0], (mac_times, step_times)
            deadline = time.time() + 10
            while "shared again" not in out.getvalue() and time.time() < deadline:
                time.sleep(0.05)
            assert probe(host, lock, False) and not probe(host, lock, True), out.getvalue()
        assert probe(host, lock, True)
        assert "exclusive for the step, after " in out.getvalue(), out.getvalue()

        # A job that waits for the box's locks while the lane holds them
        # holds none of the host's, so the lane's exclusive step proceeds.
        with tempfile.TemporaryDirectory() as home:
            vmbox = Box("vm", "", "~/src/compilers/badc/", "linux", host_vm=True)
            entered, done = threading.Event(), threading.Event()

            def job() -> None:
                with box_holds(vmbox, lock_argv=holder_argv(home), directory=Path(host)):
                    entered.set()
                done.set()

            with contextlib.redirect_stdout(io.StringIO()):
                with box_holds(vmbox, lock_argv=holder_argv(home), directory=Path(host)) as relay:
                    threading.Thread(target=job, daemon=True).start()
                    time.sleep(0.5)
                    assert not entered.is_set()
                    step = phase(vm, relay.local)
                    step.communicate(timeout=20)
                    assert step.returncode == 0
                assert done.wait(20) and entered.is_set()
            assert probe(host, lock, True)

        box = Box("vm", "h", "~/src/compilers/badc/", "linux", host_vm=True)
        with contextlib.redirect_stdout(io.StringIO()), HostLoad("vm", directory=Path(host)) as relay:
            argv, script = lane_invocation(box, token, True, True, True, DEMO_JOBS, False, 0, relay)
        assert argv[:5] == ["ssh", "-o", "ExitOnForwardFailure=yes", "-R", f"{relay.remote}:{relay.local}"], argv
        assert not any(token in a for a in argv)
        assert f"export {host_load.RELAY}={relay.remote} && " in script, script
        assert subprocess.run(["bash", "-n"], input=script, text=True).returncode == 0

        # A Windows lane reaches the relay on a TCP port, and its chain sets
        # the address with the separator's space, which host_load strips.
        wbox = Box("winvm", "h", "R:/src/compilers/badc", "windows", host_vm=True)
        out = io.StringIO()
        with contextlib.redirect_stdout(out), HostLoad("winvm", directory=Path(host), kind="windows") as relay:
            argv, _ = lane_invocation(wbox, token, True, True, True, DEMO_JOBS, False, 0, relay)
            assert argv[:5] == ["ssh", "-o", "ExitOnForwardFailure=yes", "-R", f"{relay.remote}:{relay.local}"], argv
            assert f" && set {host_load.RELAY}={relay.remote} && " in argv[-1], argv[-1]
            listener = socket.create_server(("127.0.0.1", 0))
            threading.Thread(target=forward, args=(listener, relay.local), daemon=True).start()
            code = (f"import sys; sys.path.insert(0, {scripts!r}); import host_load; host_load.fcntl = None\n"
                    "with host_load.held(True):\n    print('in', flush=True); sys.stdin.readline()\n")
            step = subprocess.Popen(
                [sys.executable, "-c", code], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                env={**env, host_load.RELAY: f"127.0.0.1:{listener.getsockname()[1]} "},
            )
            while (line := step.stdout.readline()) not in ("in\n", ""):
                pass
            assert line == "in\n" and not probe(host, lock, False), out.getvalue()
            step.communicate("\n", timeout=20)
            deadline = time.time() + 10
            while "shared again" not in out.getvalue() and time.time() < deadline:
                time.sleep(0.05)
            assert step.returncode == 0 and probe(host, lock, False) and not probe(host, lock, True)
            listener.close()
    plain = lane_invocation(Box("lin", "h", "~/src/compilers/badc/", "linux"), token, True, True, True, DEMO_JOBS)
    assert "-R" not in plain[0] and host_load.RELAY not in plain[1]


def forward(listener: socket.socket, target: str) -> None:
    """Carry one TCP connection to the Unix socket `target`, as ssh -R does."""
    conn, _ = listener.accept()
    up = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    up.connect(target)

    def pipe(a: socket.socket, b: socket.socket) -> None:
        with contextlib.suppress(OSError):
            while data := a.recv(4096):
                b.sendall(data)
            b.shutdown(socket.SHUT_WR)

    threading.Thread(target=pipe, args=(up, conn), daemon=True).start()
    pipe(conn, up)


def main() -> int:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument(
        "--box",
        action="append",
        type=parse_box,
        default=[],
        metavar="NAME=HOST:PATH:KIND",
        help="add one lane; repeat for additional lanes. `NAME=macos` is "
        "the host lane and takes no host or path",
    )
    p.add_argument(
        "--self-test",
        action="store_true",
        help="check the lane transports -- no token on any command line, a "
        "failing step still red and still named -- and exit; no lane runs",
    )
    p.add_argument(
        "--no-kernel",
        action="store_true",
        help="skip the defconfig kernel step -- compile, link and boot -- on "
        "Linux lanes",
    )
    p.add_argument(
        "--nested-kvm",
        action="store_true",
        help="add verify.py's nested boot to the kernel step: under the "
        "box's KVM, the badc kernel runs a guest of its own on the box's "
        "emulator; skipped where the box offers no nesting",
    )
    p.add_argument(
        "--no-snapshots",
        action="store_true",
        help="skip the snapshot-drift check on the Linux lanes",
    )
    p.add_argument(
        "--demo-jobs",
        type=int,
        default=DEMO_JOBS,
        help=f"demos to run at a time per lane (default {DEMO_JOBS}); bounds "
        "concurrency only, never which demos run",
    )
    p.add_argument(
        "--no-demos",
        action="store_true",
        help="skip the gating demos on every lane; with --no-kernel this "
        "leaves sync + release build + the full test suite (+ the pressure "
        "rerun on Linux), the quick check for intermediate merges -- the "
        "full gate stays required before a push",
    )
    p.add_argument(
        "--allow-dirty",
        action="store_true",
        help="gate uncommitted changes to tracked files: Linux lanes check "
        "out a commit of them that no ref names, the host lane runs in the "
        "working tree; off by default, so what is gated is the commit that "
        "will be pushed",
    )
    p.add_argument(
        "--openssl-assignment",
        choices=("0", "1", "repeat"),
        help="run this OPENSSL_ASSIGNMENTS entry, or `repeat` the one the "
        "last run that advanced the state took, and leave the state alone: "
        "the rerun of a failed run",
    )
    p.add_argument(
        "--openssl-plan",
        action="store_true",
        help="print the OpenSSL configuration each architecture's Linux lane "
        "builds in the next run, and exit",
    )
    args = p.parse_args()
    if args.self_test:
        return self_test()
    state = openssl_state()
    nxt = openssl_next(state)
    override = args.openssl_assignment is not None
    if args.openssl_assignment == "repeat":
        if nxt is None:
            print(f"--openssl-assignment repeat: no run has advanced {state}", file=sys.stderr)
            return 2
        assignment = (nxt - 1) % len(OPENSSL_ASSIGNMENTS)
    else:
        assignment = int(args.openssl_assignment or nxt or 0)
    plan = ", ".join(f"{arch} builds {cfg}" for arch, cfg in OPENSSL_ASSIGNMENTS[assignment].items())
    if args.openssl_plan:
        print(f"openssl assignment {assignment}: {plan}")
        return 0
    selected: list[Box] = args.box
    if not selected:
        print("no boxes selected", file=sys.stderr)
        return 2

    # The sync ships the working tree, not HEAD. An uncommitted edit -- a
    # half-finished change, or an agent writing to the shared checkout --
    # is therefore what gets gated, and the result does not describe the
    # commit being pushed. Seen once: an in-progress change reached all
    # four lanes and failed every one on a test that HEAD passes.
    if not args.allow_dirty:
        dirty = subprocess.run(
            ["git", "status", "--porcelain"],
            cwd=REPO_ROOT,
            capture_output=True,
            text=True,
        ).stdout.strip()
        if dirty:
            print(
                "working tree is dirty; the sync would gate these instead of "
                "HEAD:\n" + dirty + "\ncommit, stash, or pass --allow-dirty",
                file=sys.stderr,
            )
            return 2

    if any(b.kind == "linux" for b in selected):
        if args.no_kernel:
            print("kernel step: SKIPPED (--no-kernel); the defconfig corpus is "
                  "where CI's kernel gate finds regressions that compile and "
                  "link clean, boot or not")
        else:
            print(f"kernel step: {kernel_release()} defconfig, compile + link "
                  "+ boot; adds "
                  "4.5-11 min per Linux lane for the build (measured on an idle "
                  "box and on one shared with five other jobs) and 12 s "
                  "(aarch64, 8 emulator starts) to 26 s (x86_64, 5) for the "
                  "boots, an image that does not boot ending each at the "
                  f"{KERNEL_BOOT_TIMEOUT} s cap instead. Lanes run in parallel, "
                  "so the gate grows by the slowest lane, not the sum. First "
                  "run on a box also downloads the release (~150 MB). A box "
                  "with no qemu-system-<arch> keeps the compile + link and "
                  "says so. Skip with --no-kernel.")
            if args.nested_kvm:
                print("nested KVM boot: ON (--nested-kvm); one more boot per "
                      "Linux lane, under the box's KVM, whose initramfs "
                      "carries the qemu demo's badc-built emulator with its "
                      "libraries and ROM set, this build's KVM modules and "
                      "the kernel image (about 32 MB compressed), and in "
                      "which the badc kernel boots the marker initramfs under "
                      "its own KVM: 6 s of boot on the x86_64 box plus the "
                      "seconds the image takes to write. On x86_64 the build "
                      "makes KVM as modules, which defconfig leaves out, so "
                      "arch/x86/kvm joins the corpus. Needs the demo phase's "
                      "emulator. Skipped, not passed, where the box has no "
                      "/dev/kvm or its emulator offers no nesting, which the "
                      "aarch64 box's does not.")

    if any(b.kind == "linux" for b in selected):
        if args.no_snapshots:
            print("snapshot-drift check: SKIPPED (--no-snapshots)")
        else:
            print("snapshot-drift check: every Linux lane regenerates "
                  "tests/snapshots/ and fails on drift, as CI's `snapshots "
                  "clean` job does. Needs llvm-objdump. Skip with "
                  "--no-snapshots.")
        if not args.no_demos:
            how = "named by --openssl-assignment" if override else f"from {state}"
            print(f"openssl: assignment {assignment} ({how}): {plan}; a run in "
                  "which every Linux lane reaches its demo phase hands the "
                  "next run the other assignment.")

    # Remotes first and one at a time: lanes run in parallel, and two
    # `git remote add` calls race for the repository's config lock.
    for box in selected:
        if box.kind != "macos" and not box_remote(box):
            return 2
        if box.kind != "macos":
            vm = git_out("config", "--type=bool", "--get", f"remote.{box.name}.badcHostVm")
            box.host_vm = vm.stdout.strip() == "true"
            if box.host_vm:
                print(f"{box.name}: a VM on this host (remote.{box.name}.badcHostVm); the lane "
                      "holds this host's load lock shared, and exclusively while a step "
                      "holds the VM's exclusively")
    for host in {b.host for b in selected if b.kind == "linux"}:
        sharing = [b.name for b in selected if b.kind == "linux" and b.host == host]
        if len(sharing) > 1:
            print(f"lanes {', '.join(sharing)} run on {host}: they take its box locks in turn")
    global SYNC_COMMIT
    SYNC_COMMIT = lane_commit()

    github_token = ""
    try:
        github_token = subprocess.run(
            ["gh", "auth", "token"], capture_output=True, text=True, check=True
        ).stdout.strip()
    except (FileNotFoundError, subprocess.CalledProcessError):
        sys.stdout.write(
            "warning: `gh auth token` failed; vendored-demo setup.py fetches will 404 on the private mirror\n"
        )

    results: dict[str, int] = {}

    def worker(box: Box) -> None:
        results[box.short] = run_box(
            box,
            github_token,
            not args.no_kernel,
            not args.no_demos,
            not args.no_snapshots,
            args.demo_jobs,
            args.nested_kvm,
            assignment,
        )

    threads = [threading.Thread(target=worker, args=(b,)) for b in selected]
    for t in threads:
        t.start()
    for t in threads:
        t.join()

    linux = [b.short for b in selected if b.kind == "linux"]
    if linux and not args.no_demos:
        if openssl_advances(linux, LANE_CORPUS, override):
            print(f"openssl: assignment {assignment} ran; the next run takes "
                  f"{openssl_advance(state, assignment)}")
        else:
            why = ("--openssl-assignment leaves the state" if override else
                   "a Linux lane stopped before its demo phase")
            print(f"openssl: the next run takes assignment {nxt or 0}; {why}")

    print()
    for box in selected:
        rc = results.get(box.short, -1)
        marker = "OK" if rc == 0 else f"FAIL ({rc})"
        where = "" if rc == 0 else LANE_STEP.get(box.short, "")
        # Strip the marker prefix: the summary column supplies the context.
        if where.startswith(STEP_MARK):
            where = where[len(STEP_MARK) :].strip()
        print(f"  {box.short:<6} {marker}{'  ' + where if where else ''}")
        for corpus in LANE_CORPUS.get(box.short, ()):
            print(f"  {'':<6} built: {corpus}")
        for note in LANE_NOTES.get(box.short, ()):
            print(f"  {'':<6} note: {note}")
    return 0 if all(rc == 0 for rc in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
