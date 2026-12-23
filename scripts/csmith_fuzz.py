#!/usr/bin/env python3
"""Differential fuzzing of `badc` over `csmith`-generated translation units.

One case is one generated program: csmith emits it from a recorded seed, the
reference compiler and `badc -O0` / `badc -O` each build it, all three binaries
run, and the checksum the program prints is compared. csmith's contract is that
the program is free of undefined behavior, so any disagreement, crash or
compile failure is a defect in one of the compilers.

The oracle is the reference compiler (`clang`, else `gcc`, else `cc`), for
three reasons the trial in the tree's history measured: it separates "badc
aborted" from "the generated program is simply slow", it catches the case where
both badc configurations agree and are wrong, and its own success is the
cheapest gate on the programs that do not terminate. A case is skipped, not
reported, unless the reference compiles it unoptimised, exits 0 within a second
and prints a checksum. Before a runtime finding is filed the reference is
rebuilt at `-O2` and rerun: a program on which the reference disagrees with
itself is the reference's own affair and is dropped.

Without a reference compiler the two badc configurations are compared against
each other. That is a weaker oracle -- it cannot see a miscompile both
configurations share -- and the run says so in its summary.

Generation is bounded (`GENERATION_BOUNDS`). csmith's defaults reach 3939
lines, and neither the defaults nor any bound stops it emitting a program that
does not terminate: its loop control variables include globals that a callee
writes. The reference run, capped at `--reference-run-timeout`, is what drops
those, which is why it runs first.

Findings are deduplicated by signature (see `signature_of`) within the run and
against the comments already on the week's issue, so one defect is reported
once per week per architecture rather than once per case that reaches it.

`--reduce-minutes` spends that budget shrinking the findings the week's issue
does not hold yet, with `cvise` or `creduce` from PATH, else the in-tree
`c_reduce.py`. The interestingness test the harness writes keeps a compile
verdict's signature, and for a runtime verdict keeps the reference honest: it
must build under `-Werror` for the constructs a reduction likes to leave
undefined, run clean under the undefined-behavior and address sanitizers,
and compute the same checksum at `-O0`, at `-O2` and with automatic storage
pre-filled with a pattern and with zeros. A reduction that trades one
defect for another is refused by the same test.

`--publish` files them: the offending source, unreduced, becomes an asset of
the `fuzz-cases-v1` release, its reduction beside it when there is one, and a
comment naming both is appended to the issue `compiler fuzzing,
<Monday>...<Sunday>` for the run's ISO week, which is opened if it does not
exist. Without `--publish` nothing is written: the plan, the issue body and
every comment are printed instead.

Without csmith or its runtime headers the run exits 2, and 0 only under
`--skip-without-csmith`. Headers found loose in a system include directory
(Fedora's `csmith-devel` installs `csmith.h` in /usr/include) are copied into
the scratch tree and taken from there: `-I` on the system directory would put
its libc headers ahead of badc's bundled ones.

`--self-test` checks the pure parts (signatures, dedup, week arithmetic,
rendering, the `gh` argument vectors) and needs neither csmith nor badc. On
POSIX it also runs the rendered test's children: a timeout stops a child's
descendants, and a child left behind by a killed test stops at its CPU-time
limit. With csmith present it also asserts that a generation leaves the
repository untouched: csmith 2.3.0 writes `platform.info` into its working
directory, not beside its `-o` output, so every case runs in its own scratch
directory.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import contextlib
import dataclasses
import datetime as dt
import hashlib
import io
import json
import os
import platform
import random
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]

# The badc configurations under test. `--interp` is out: the trial measured the
# SSA interpreter at minutes per case on programs of this size.
CONFIGS = ("-O0", "-O")

# Every badc build checks the SSA form after each pass: a pass that breaks it
# stops the build naming itself, where the program's run may not show it.
BADC_FLAGS = ("--verify-ssa",)

# The reference builds the case twice: once to gate and answer, once to confirm
# a runtime finding. The gate is unoptimised because the question it settles is
# whether the program terminates at all, and an optimizer answers a different
# one: a csmith program whose loop never ends is side-effect free, so `clang
# -O2` deletes the loop and the binary exits at once while every honest build
# of it runs forever. One such program reached a `run-timeout` finding against
# an `-O2` gate here before this was measured.
REFERENCE_GATE = "-O0"
REFERENCE_CONFIRM = "-O2"
# The sanitizer a runtime finding's reference runs under before the finding
# is filed (`confirm`). Alignment stays off: csmith's programs take the
# addresses of packed members.
UBSAN = ("-fsanitize=undefined", "-fno-sanitize=alignment", "-fno-sanitize-recover=all")

# csmith bounds. Measured over 40 seeds on an aarch64 host: the defaults give
# 106 to 3160 lines (median 1461), these give 97 to 1465 (median 652), and the
# whole feature set -- bitfields, unions, packed structs, volatiles, jumps,
# safe-math wrappers, pointers -- is still generated. Floats stay off (csmith's
# default): badc contracts `a*b+c` at `-O` as C99 6.5p8 permits and clang -O2
# contracts too, so a float checksum compares two legal roundings and every
# such case would be a false finding.
GENERATION_BOUNDS = (
    "--max-funcs",
    "6",
    "--max-block-size",
    "4",
    "--max-block-depth",
    "3",
    "--max-expr-complexity",
    "6",
    "--max-array-dim",
    "2",
    "--max-array-len-per-dim",
    "6",
    "--max-struct-fields",
    "6",
    "--max-union-fields",
    "4",
    "--concise",
)


@dataclasses.dataclass(frozen=True)
class Leg:
    """What a run varies beyond the defaults above. A leg's name joins the
    signature of everything it finds, so the week's issue holds each leg's
    findings apart."""

    name: str = ""
    badc_flags: tuple[str, ...] = ()
    badc_env: tuple[tuple[str, str], ...] = ()
    csmith_flags: tuple[str, ...] = ()
    # How the badc the leg runs is built, where CI's usual build is not it.
    build: str = ""


LEGS = {
    "default": Leg(),
    # A cap far above the default 64 inlines callees whole that the default
    # leaves out of line, so the splice meets frames and returns the default
    # leg rarely builds: an aggregate-return lifetime defect showed only
    # there in a 27k-case local round.
    "inline-cap-4096": Leg("inline-cap-4096", badc_flags=("--inline-cap=4096",)),
    # Two registers per bank spill nearly every value, and the allocation
    # check stops a compile whose placement breaks an invariant, which a
    # checksum shows only when the clobbered value is read. The per-function
    # work runs on four threads.
    "pressure": Leg(
        "pressure",
        badc_env=(
            ("BADC_MAX_GPR", "2"),
            ("BADC_MAX_FPR", "2"),
            ("BADC_VERIFY_ALLOC", "1"),
            ("BADC_POOL_THREADS", "4"),
        ),
        build='cargo build --release --features "codegen_test full" --bin badc',
    ),
    # csmith 2.4.0's GNU C extensions, which 2.3.0 does not generate.
    "gnu": Leg("gnu", csmith_flags=("--int128", "--uint128", "--builtins", "--binary-constant")),
    # WebAssembly SIMD128: the vectorizer's loops and SLP groups.
    "simd128": Leg("simd128", badc_flags=("-msimd128",)),
}
# The leg this run is: `--leg`.
LEG = LEGS["default"]
# `--target`: the target badc builds for; empty for the host.
TARGET = ""
# For a WebAssembly TARGET and a clang that builds for it: badc's installed
# WASI headers and badc, which links the reference's object, so the reference
# has the target's data model.
WASM_REF: tuple[Path, Path] | None = None
# A module with a 64-bit memory and a 64-bit table, as wasm64 output declares
# them: limits flag 0x04 of the memory64 proposal, no maximum.
WASM64_PROBE = bytes([0, 0x61, 0x73, 0x6D, 1, 0, 0, 0, 4, 4, 1, 0x70, 4, 0, 5, 3, 1, 4, 0])


def node_runs_wasm64() -> bool:
    """Whether node validates WASM64_PROBE, so runs wasm64 output."""
    js = f"process.exit(WebAssembly.validate(new Uint8Array({list(WASM64_PROBE)})) ? 0 : 1)"
    return subprocess.run(["node", "-e", js], capture_output=True).returncode == 0


NODE_WASI_RUN_JS = (
    "const fs=require('node:fs');const {WASI}=require('node:wasi');"
    "const b=fs.readFileSync(process.argv[1]);"
    "if(!WebAssembly.validate(b)){new WebAssembly.Module(b);process.exit(2);}"
    "const m=new WebAssembly.Module(b);"
    "const w=new WASI({version:'preview1',returnOnExit:true,args:[process.argv[1]]});"
    "const i=new WebAssembly.Instance(m,w.getImportObject());"
    "process.exit((w.start(i)||0)&0xff);"
)
# `--keep`: case directories stay after their case. Otherwise each goes as
# its case ends, so scratch use stays at the cases in flight.
KEEP = False
# What a compile prints when the scratch storage, not the program, stopped
# it: ENOSPC and EDQUOT. Such a case is skipped, not a finding.
STORAGE_FULL = ("No space left on device", "Disk quota exceeded")

# The release used as the case store, and the label put on a weekly issue.
CASE_STORE_TAG = "fuzz-cases-v1"
ISSUE_LABEL = "robustness"

# Evidence kept in a comment. The rest stays in the run's JSON report.
EVIDENCE_LINES = 60
# A reduction this short is quoted in the comment as well as linked.
INLINE_REDUCTION_LINES = 60
# Repeat seeds listed per signature in the job summary; the report has all.
REPEAT_SEEDS_SHOWN = 5

CHECKSUM_RE = re.compile(r"checksum\s*=\s*([0-9A-Fa-f]+)")
PANIC_RE = re.compile(r"panicked at ([^\s:]+(?::\d+)+)\s*:?\s*\n?(.*)")
BACKTRACE_FRAME_RE = re.compile(r"^\s*\d+:\s+(\S.*)$")
DIAG_CODE_RE = re.compile(r"\[(B\d+)\]")
SIGNATURE_RE = re.compile(r"signature[^0-9a-f]{0,16}([0-9a-f]{12})\b")
ARCH_ALIASES = {"arm64": "aarch64", "amd64": "x86_64", "x64": "x86_64"}

# Verdicts that describe how the generated program behaved, rather than how it
# compiled: each is confirmed against the reference's other level before it is
# filed.
RUNTIME_VERDICTS = ("checksum-mismatch", "checksum-missing", "run-signal", "run-exit")


def host_arch() -> str:
    machine = platform.machine().lower()
    return ARCH_ALIASES.get(machine, machine)


# --------------------------------------------------------------------------
# tools


@dataclasses.dataclass(frozen=True)
class Csmith:
    binary: Path
    version: str
    include: Path
    # Set when `include` is a private copy of the headers found loose in a
    # system include directory: the directory and the files copied out of it.
    copied_from: Path | None = None
    headers: tuple[str, ...] = ()


@dataclasses.dataclass(frozen=True)
class Reference:
    binary: Path
    version: str

    @property
    def name(self) -> str:
        return self.binary.name


def first_line_of_version(
    binary: Path, fallback: str, cwd: str | None = None
) -> str:
    try:
        out = subprocess.run(
            [str(binary), "--version"], capture_output=True, text=True, cwd=cwd
        ).stdout
    except OSError:
        return fallback
    return out.strip().splitlines()[0] if out.strip() else fallback


def csmith_version(binary: Path) -> str:
    """Ask the generator its version from a scratch directory.

    csmith writes `platform.info` into its working directory on every
    invocation, `--version` and `--help` included, so asking it anything from
    the repository leaves that file in the tree.
    """
    with tempfile.TemporaryDirectory() as scratch:
        return first_line_of_version(binary, "csmith (version unknown)", scratch)


# The system include directories. csmith's headers can sit loose in one
# (Fedora's csmith-devel puts csmith.h in /usr/include), and naming one with
# -I would put the system libc headers ahead of badc's bundled ones.
SYSTEM_INCLUDE_ROOTS = (Path("/usr/include"), Path("/usr/local/include"))


def include_candidates(
    binary: Path, version: str, roots: tuple[Path, ...] = SYSTEM_INCLUDE_ROOTS
) -> list[Path]:
    """Where csmith's runtime headers sit, in probe order.

    Homebrew puts them under the cellar's `include/csmith-<v>`, Debian and
    Ubuntu in `libcsmith-dev` at `/usr/include/csmith`, Fedora loose in
    `/usr/include`, a source build under the prefix given to `configure`.
    """
    stamp = version.split()[-1] if version.split() else ""
    prefix = binary.resolve().parent.parent
    names = [f"csmith-{stamp}", "csmith"] if stamp else ["csmith"]
    shared = [prefix / "include", *roots]
    out = [root / name for root in shared for name in names]
    out.extend([prefix / "share" / n / "runtime" for n in names])
    return out + shared


def find_csmith(
    binary: str | None,
    include: str | None,
    roots: tuple[Path, ...] = SYSTEM_INCLUDE_ROOTS,
) -> Csmith | None:
    found = binary or shutil.which("csmith")
    if not found or not Path(found).exists():
        return None
    path = Path(found).resolve()
    version = csmith_version(path)
    named = include or os.environ.get("CSMITH_INCLUDE")
    probe = [Path(named)] if named else include_candidates(path, version, roots)
    for candidate in probe:
        if (candidate / "csmith.h").is_file():
            return Csmith(path, version, candidate)
    return None


def missing_csmith(explicit: str | None, include: str | None = None) -> str:
    """Say which half is missing: the generator or its runtime headers."""
    found = explicit or shutil.which("csmith")
    if not found or not Path(found).exists():
        return "csmith not found (Debian, Ubuntu and Fedora: the `csmith` package)"
    path = Path(found).resolve()
    named = include or os.environ.get("CSMITH_INCLUDE")
    probe = (
        [Path(named)] if named else include_candidates(path, csmith_version(path))
    )
    looked = ", ".join(str(p) for p in probe)
    return (
        f"{path} has no csmith.h beside it (Debian and Ubuntu: the "
        f"`libcsmith-dev` package, Fedora: `csmith-devel`; --csmith-include or "
        f"$CSMITH_INCLUDE names the directory). Looked in: {looked}"
    )


def runtime_headers(directory: Path) -> list[str]:
    """csmith.h and every header it reaches through quoted includes, as paths
    relative to `directory`. Includes under any condition count; one the
    directory lacks is left out."""
    todo = [n for n in ("csmith.h", "csmith_minimal.h") if (directory / n).is_file()]
    seen: list[str] = []
    while todo:
        name = todo.pop()
        if name in seen:
            continue
        seen.append(name)
        text = (directory / name).read_text(encoding="utf-8", errors="replace")
        for target in re.findall(r'^\s*#\s*include\s*"([^"]+)"', text, re.MULTILINE):
            for rel in (os.path.join(os.path.dirname(name), target), target):
                rel = os.path.normpath(rel)
                if (directory / rel).is_file():
                    todo.append(rel)
                    break
    return sorted(seen)


def private_headers(
    csmith: Csmith, work: Path, roots: tuple[Path, ...] = SYSTEM_INCLUDE_ROOTS
) -> Csmith:
    """`csmith` with headers found in a system include directory copied into
    `work`, which no other header shares; anywhere else, `csmith` itself."""
    if csmith.include.resolve() not in {root.resolve() for root in roots}:
        return csmith
    names = runtime_headers(csmith.include)
    for name in names:
        target = work / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(csmith.include / name, target)
    return dataclasses.replace(
        csmith, include=work, copied_from=csmith.include, headers=tuple(names)
    )


def find_badc(explicit: str | None) -> Path | None:
    """The compiler under test, as an absolute path: cases run elsewhere."""
    if explicit:
        return Path(explicit).resolve() if Path(explicit).exists() else None
    for candidate in (
        REPO_ROOT / "target" / "release" / "badc",
        REPO_ROOT / "target" / "debug" / "badc",
    ):
        if candidate.exists():
            return candidate.resolve()
    found = shutil.which("badc")
    return Path(found).resolve() if found else None


def find_reference(explicit: str | None) -> Reference | None:
    """The reference compiler, by the path PATH gives it, links unresolved:
    a ccache masquerade link dispatches on the name it is run by."""
    names = [explicit] if explicit else ["clang", "gcc", "cc"]
    for name in names:
        found = shutil.which(name) if name else None
        if not found:
            continue
        path = Path(found).absolute()
        return Reference(path, first_line_of_version(path, name))
    return None


def tool_version(binary: Path) -> str:
    return first_line_of_version(binary, str(binary))


# --------------------------------------------------------------------------
# one case


@dataclasses.dataclass
class Step:
    argv: list[str]
    status: int | None
    seconds: float
    stdout: str
    stderr: str
    timed_out: bool

    @property
    def ok(self) -> bool:
        return self.status == 0

    def command(self) -> str:
        return " ".join(self.argv)


@dataclasses.dataclass
class Finding:
    verdict: str
    config: str
    seed: int
    detail: str
    evidence: str
    key: str
    human: str
    source: Path
    lines: int
    confirmed: bool = True
    reduced: Path | None = None
    reduced_lines: int = 0
    reduce_note: str = ""


@dataclasses.dataclass
class CaseResult:
    seed: int
    lines: int
    seconds: float
    skip: str | None = None
    findings: list[Finding] = dataclasses.field(default_factory=list)
    steps: list[Step] = dataclasses.field(default_factory=list)


CPUS = os.cpu_count() or 1


def cpu_capped(argv: list[str], timeout: float, threads: int) -> list[str]:
    """`argv` limited to the CPU time `threads` cores give it within
    `timeout`, so a process that outlives whoever waits for it still
    stops. `ulimit -t` rather than `preexec_fn`, which is unsafe in a
    threaded parent. Outside POSIX, `argv` itself."""
    if os.name != "posix":
        return argv
    seconds = int(timeout * threads) + 1
    return ["/bin/sh", "-c", 'ulimit -t "$0" 2>/dev/null; exec "$@"', str(seconds), *argv]


def run_command(
    argv: list[str],
    cwd: Path,
    timeout: float,
    env: dict[str, str] | None = None,
    threads: int = CPUS,
) -> Step:
    started = time.monotonic()
    proc = subprocess.Popen(
        cpu_capped(argv, timeout, threads),
        cwd=str(cwd),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        errors="replace",
        env=env,
        start_new_session=os.name == "posix",
    )
    try:
        out, err = proc.communicate(timeout=timeout)
        return Step(argv, proc.returncode, time.monotonic() - started, out, err, False)
    except subprocess.TimeoutExpired:
        if os.name == "posix":
            with contextlib.suppress(ProcessLookupError):
                os.killpg(proc.pid, signal.SIGKILL)
        else:
            proc.kill()
        out, err = proc.communicate()
        return Step(argv, None, time.monotonic() - started, out, err, True)


def extract_checksum(text: str) -> str | None:
    found = CHECKSUM_RE.search(text)
    return found.group(1).upper() if found else None


def panic_site(text: str) -> tuple[str, str] | None:
    """The `file:line:col` and the message of a Rust panic, if one is there."""
    found = PANIC_RE.search(text)
    if not found:
        return None
    location = found.group(1)
    message = found.group(2).strip()
    if not message:
        tail = text[found.end() :].strip().splitlines()
        message = tail[0].strip() if tail else ""
    return location, message


def panic_frame(text: str) -> str | None:
    """The innermost `badc::` frame of a panic's backtrace, which names the
    defect more stably than the source line: an unrelated edit to the file
    moves the line and not the function."""
    for line in text.splitlines():
        found = BACKTRACE_FRAME_RE.match(line)
        if found and "badc::" in found.group(1):
            return " ".join(found.group(1).split())
    return None


def diagnostic_code(text: str) -> str | None:
    found = DIAG_CODE_RE.search(text)
    return found.group(1) if found else None


def first_error_line(text: str) -> str:
    """The diagnostic itself, which separates a rejection from an ICE."""
    for line in text.splitlines():
        if "error" in line:
            return line.strip()[:200]
    return ""


def internal_error_shape(text: str) -> str | None:
    """The message shape of an internal compiler error. Every one carries
    the same diagnostic code, so the code alone names no defect."""
    said = first_error_line(text)
    return normalize_message(said) if "[internal-error]" in said else None


def normalize_message(message: str) -> str:
    """Drop what varies between two hits of the same defect.

    Indices, lengths and addresses differ per case; the shape of the message
    does not. Paths are stripped to their file name for the same reason.
    """
    text = re.sub(r"0x[0-9a-fA-F]+", "0xN", message)
    text = re.sub(r"\bv\d+\b", "vN", text)
    text = re.sub(r"\b\d+\b", "N", text)
    # A quoted part varies with the case, except the pass an SSA check names.
    text = re.sub(
        r"(SSA check after )?[`'\"][^`'\"]*[`'\"]",
        lambda m: m.group(0) if m.group(1) else "S",
        text,
    )
    text = re.sub(r"\S*/([A-Za-z0-9_.+-]+\.(?:c|h|rs|o))", r"\1", text)
    return " ".join(text.split())[:200]


def signature_of(arch: str, parts: list[str], leg: str = "") -> tuple[str, str]:
    """The finding's key and its words. A leg other than the default leads
    them, so its findings file apart; the default leg's keep the form the
    weeks before the legs filed under."""
    human = " ".join([leg, *parts] if leg else parts)
    key = hashlib.sha256(f"{arch}|{human}".encode()).hexdigest()[:12]
    return key, human


def compile_argv(
    compiler: Path,
    config: str,
    include: Path,
    source: str,
    output: str,
    flags: tuple[str, ...] = (),
) -> list[str]:
    return [
        str(compiler),
        config,
        *flags,
        "-w",
        "-I",
        str(include),
        "-o",
        output,
        source,
    ]


@dataclasses.dataclass(frozen=True)
class Limits:
    generate: float
    compile: float
    run: float
    reference_run: float


def generate(csmith: Csmith, seed: int, workdir: Path, limits: Limits) -> Step:
    """Emit one program into `workdir`.

    The working directory is the case's own: csmith writes `platform.info` into
    it rather than beside the `-o` path, and a run from the repository root
    leaves that file behind.
    """
    argv = [
        str(csmith.binary),
        "--seed",
        str(seed),
        *GENERATION_BOUNDS,
        *LEG.csmith_flags,
        "-o",
        "case.c",
    ]
    return run_command(argv, workdir, limits.generate)


def target_builtin(text: str) -> bool:
    """Whether a generated program calls an x86 target builtin. csmith's
    `--builtins` include `__builtin_ia32_crc32qi`, and disabling their `x86`
    kind leaves no builtin at all in the output (csmith 2.4.0 at 0cdc710);
    clang accepts a call it does not emit and badc rejects every call.
    TODO: run these once badc takes the ia32 builtins."""
    return "__builtin_ia32_" in text


def run_case(
    seed: int,
    root: Path,
    csmith: Csmith,
    badc: Path,
    reference: Reference | None,
    limits: Limits,
    arch: str,
) -> CaseResult:
    workdir = root / f"case-{seed}"
    try:
        return run_case_in(seed, root, workdir, csmith, badc, reference, limits, arch)
    finally:
        if not KEEP:
            shutil.rmtree(workdir, ignore_errors=True)


def run_case_in(
    seed: int,
    root: Path,
    workdir: Path,
    csmith: Csmith,
    badc: Path,
    reference: Reference | None,
    limits: Limits,
    arch: str,
) -> CaseResult:
    started = time.monotonic()
    workdir.mkdir(parents=True, exist_ok=True)
    source = workdir / "case.c"
    steps: list[Step] = []

    step = generate(csmith, seed, workdir, limits)
    steps.append(step)
    if not step.ok or not source.is_file():
        return CaseResult(seed, 0, time.monotonic() - started, "generator failed", steps=steps)
    text = source.read_text(errors="replace")
    lines = len(text.splitlines())
    if target_builtin(text):
        return CaseResult(seed, lines, time.monotonic() - started, "x86 target builtin", steps=steps)

    expected: str | None = None
    if reference is not None:
        gate = build_and_run(
            reference.binary,
            REFERENCE_GATE,
            workdir,
            csmith.include,
            limits,
            limits.reference_run,
            tag=reference.name,
            wasm_ref=WASM_REF is not None,
        )
        steps.extend(gate.steps)
        if gate.checksum is None:
            reason = gate.skip or "printed no checksum"
            return CaseResult(
                seed,
                lines,
                time.monotonic() - started,
                f"reference {reason}",
                steps=steps,
            )
        expected = gate.checksum

    env = dict(os.environ, RUST_BACKTRACE="1", **dict(LEG.badc_env))
    target_flags = (f"--target={TARGET}",) if TARGET else ()
    outcomes = {}
    for config in CONFIGS:
        outcome = build_and_run(
            badc,
            config,
            workdir,
            csmith.include,
            limits,
            limits.run,
            env=env,
            flags=(*BADC_FLAGS, *LEG.badc_flags, *target_flags),
            wasm=TARGET.startswith("wasm"),
        )
        steps.extend(outcome.steps)
        outcomes[config] = outcome
    if any(o.skip == "scratch storage full" for o in outcomes.values()):
        return CaseResult(
            seed, lines, time.monotonic() - started, "scratch storage full", steps=steps
        )

    if expected is None:
        checksums = {c: o.checksum for c, o in outcomes.items() if o.checksum}
        if len(set(checksums.values())) == 1 and len(checksums) == len(CONFIGS):
            expected = next(iter(checksums.values()))

    findings = classify(seed, arch, outcomes, expected, source, lines)
    findings = [
        f
        for f in findings
        if confirm(f, reference, workdir, csmith, limits, expected, steps)
    ]
    findings = merge_by_signature(findings)
    for finding in findings:
        kept = root / "findings" / f"{finding.key}-seed-{seed}.c"
        kept.parent.mkdir(parents=True, exist_ok=True)
        if not kept.exists():
            shutil.copyfile(source, kept)
        finding.source = kept
    return CaseResult(seed, lines, time.monotonic() - started, None, findings, steps)


@dataclasses.dataclass
class Outcome:
    config: str
    compile_step: Step
    run_step: Step | None
    checksum: str | None
    skip: str | None
    steps: list[Step]


def build_and_run(
    compiler: Path,
    config: str,
    workdir: Path,
    include: Path,
    limits: Limits,
    run_timeout: float,
    env: dict[str, str] | None = None,
    tag: str = "badc",
    flags: tuple[str, ...] = (),
    wasm: bool = False,
    wasm_ref: bool = False,
) -> Outcome:
    if wasm_ref and WASM_REF is not None and not flags:
        hdr_inc, badc_bin = WASM_REF
        obj = f"case-{tag}{config}.o"
        binary = f"case-{tag}{config}.wasm"
        (workdir / obj).unlink(missing_ok=True)
        (workdir / binary).unlink(missing_ok=True)
        cc_argv = [
            str(compiler),
            f"--target={TARGET}",
            config,
            "-w",
            "-isystem",
            str(hdr_inc),
            "-I",
            str(include),
            "-c",
            "case.c",
            "-o",
            obj,
        ]
        built = run_command(cc_argv, workdir, limits.compile, env)
        if not built.ok or not (workdir / obj).exists():
            reason = "compile timed out" if built.timed_out else "compile failed"
            if storage_full(built):
                reason = "scratch storage full"
            return Outcome(config, built, None, None, reason, [built])
        link_argv = [
            str(badc_bin),
            f"--target={TARGET}",
            obj,
            "-o",
            binary,
        ]
        linked = run_command(link_argv, workdir, limits.compile, env)
        if not linked.ok or not (workdir / binary).exists():
            reason = "compile timed out" if linked.timed_out else "compile failed"
            return Outcome(config, linked, None, None, reason, [built, linked])
        run_argv = ["node", "--no-warnings", "-e", NODE_WASI_RUN_JS, binary]
        ran = run_command(run_argv, workdir, run_timeout, threads=1)
        checksum = extract_checksum(ran.stdout) if ran.ok else None
        skip = None if ran.ok else ("run timed out" if ran.timed_out else "run failed")
        return Outcome(config, linked, ran, checksum, skip, [built, linked, ran])

    # The output name carries the compiler as well as the level: the
    # reference's gate build and badc's are both at `-O0`, and one name for
    # both would leave a stale binary standing in for a build that produced
    # none.
    binary = f"case-{tag}{config}.wasm" if wasm else f"case-{tag}{config}"
    argv = compile_argv(compiler, config, include, "case.c", binary, flags)
    (workdir / binary).unlink(missing_ok=True)
    built = run_command(argv, workdir, limits.compile, env)
    if not built.ok or not (workdir / binary).exists():
        reason = "compile timed out" if built.timed_out else "compile failed"
        if storage_full(built):
            reason = "scratch storage full"
        return Outcome(config, built, None, None, reason, [built])
    run_argv = (
        ["node", "--no-warnings", "-e", NODE_WASI_RUN_JS, binary]
        if wasm
        else [f"./{binary}"]
    )
    ran = run_command(run_argv, workdir, run_timeout, threads=1)
    checksum = extract_checksum(ran.stdout) if ran.ok else None
    skip = None if ran.ok else ("run timed out" if ran.timed_out else "run failed")
    return Outcome(config, built, ran, checksum, skip, [built, ran])


def storage_full(step: Step) -> bool:
    """Whether `step` failed because the scratch storage is full."""
    text = step.stderr + step.stdout
    return not step.ok and any(e in text for e in STORAGE_FULL)


def classify(
    seed: int,
    arch: str,
    outcomes: dict[str, Outcome],
    expected: str | None,
    source: Path,
    lines: int,
) -> list[Finding]:
    """Every way a case can be a defect, with the signature each is keyed by."""
    findings: list[Finding] = []

    def record(
        verdict: str,
        config: str,
        parts: list[str],
        detail: str,
        step: Step | None = None,
    ) -> None:
        key, human = signature_of(arch, parts, LEG.name)
        findings.append(
            Finding(
                verdict,
                config,
                seed,
                detail,
                evidence_of(step) if step else "",
                key,
                human,
                source,
                lines,
            )
        )

    for config, outcome in outcomes.items():
        built = outcome.compile_step
        if built.timed_out:
            record(
                "compile-timeout",
                config,
                ["compile-timeout", config],
                f"did not finish compiling in {built.seconds:.0f}s",
                built,
            )
            continue
        if not built.ok:
            panic = panic_site(built.stderr)
            if panic:
                location, message = panic
                site = panic_frame(built.stderr) or location
                record(
                    "compile-panic",
                    config,
                    ["panic", site, normalize_message(message)],
                    f"panicked: {message}",
                    built,
                )
            else:
                text = built.stderr + built.stdout
                code = diagnostic_code(text) or "no-code"
                said = first_error_line(text) or f"exit {built.status}"
                shape = internal_error_shape(text)
                record(
                    "compile-error",
                    config,
                    ["compile-error", code, *([shape] if shape else [])],
                    f"rejected the program: {said}",
                    built,
                )
            continue

        ran = outcome.run_step
        assert ran is not None
        status = ran.status or 0
        if ran.timed_out:
            record(
                "run-timeout",
                config,
                ["run-timeout", config],
                f"the binary did not finish in {ran.seconds:.0f}s",
                ran,
            )
        elif status < 0:
            record(
                "run-signal",
                config,
                ["run-signal", str(-status), config],
                f"the binary died on signal {-status}",
                ran,
            )
        elif status != 0:
            record(
                "run-exit",
                config,
                ["run-exit", str(status), config],
                f"the binary exited {status}",
                ran,
            )
        elif outcome.checksum is None:
            record(
                "checksum-missing",
                config,
                ["checksum-missing", config],
                "the binary printed no checksum",
                ran,
            )

    if expected is not None:
        # One finding per set of configurations that disagree: that `-O` alone
        # is wrong and that both are wrong are different defects.
        wrong = sorted(
            c
            for c, o in outcomes.items()
            if o.checksum is not None and o.checksum != expected
        )
        if wrong:
            got = ", ".join(f"{c} = {outcomes[c].checksum}" for c in wrong)
            record(
                "checksum-mismatch",
                ",".join(wrong),
                ["checksum-mismatch", ",".join(wrong)],
                f"checksum {got}, expected {expected}",
            )
    return findings


def merge_by_signature(findings: list[Finding]) -> list[Finding]:
    """One entry per signature per case, naming every configuration that hit it.

    A front-end panic fires at `-O0` and at `-O`; that both reach it is triage
    information, and two comments for it are not.
    """
    merged: dict[str, Finding] = {}
    for finding in findings:
        first = merged.get(finding.key)
        if first is None:
            merged[finding.key] = finding
            continue
        configs = first.config.split(",") + finding.config.split(",")
        first.config = ",".join(dict.fromkeys(configs))
    return list(merged.values())


def evidence_of(step: Step) -> str:
    text = (step.stderr or "") + (step.stdout or "")
    kept = text.strip().splitlines()[:EVIDENCE_LINES]
    if len(text.strip().splitlines()) > EVIDENCE_LINES:
        kept.append(f"... [{len(text.splitlines()) - EVIDENCE_LINES} more lines]")
    return "\n".join(kept)


def confirm(
    finding: Finding,
    reference: Reference | None,
    workdir: Path,
    csmith: Csmith,
    limits: Limits,
    expected: str | None,
    steps: list[Step],
) -> bool:
    """Drop a runtime finding the reference cannot reproduce at `-O2`, or
    whose program the undefined-behavior sanitizer stops at `-O0`.

    A reference that disagrees with itself between the two levels is either
    optimizing a program csmith did not keep free of undefined behavior or
    wrong itself; either way the case says nothing about badc. Agreeing is
    not enough: csmith 2.4.0's builtins pass 0 to `__builtin_clz`, and both
    levels can compute the same answer from it. A sanitizer build that does
    not build confirms nothing either way and drops nothing.
    """
    if finding.verdict not in (*RUNTIME_VERDICTS, "run-timeout") or reference is None:
        return True
    for level, flags, tag, timeout in (
        (REFERENCE_CONFIRM, (), reference.name, limits.reference_run),
        (REFERENCE_GATE, UBSAN, f"{reference.name}-ubsan", limits.reference_run * 4),
    ):
        again = build_and_run(
            reference.binary,
            level,
            workdir,
            csmith.include,
            limits,
            timeout,
            tag=tag,
            flags=flags,
            wasm_ref=(WASM_REF is not None and not flags),
        )
        steps.extend(again.steps)
        what = f"{reference.name} {level}" + (" under UBSan" if flags else "")
        if flags and again.skip == "compile failed":
            finding.detail += f" (unconfirmed: {what} did not build)"
            continue
        if again.checksum is None:
            finding.detail += f" (dropped: {what} {again.skip})"
            return False
        if expected is not None and again.checksum != expected:
            finding.detail += (
                f" (dropped: {what} = {again.checksum}, {REFERENCE_GATE} = {expected})"
            )
            return False
    return True


# --------------------------------------------------------------------------
# reduction

REDUCERS = ("cvise", "creduce")

# The candidate must stay a program the reference has no license to
# compute differently: no missing return or uninitialized scalar, no
# implicit declaration, and nothing the sanitizers see. csmith's own
# programs take the address of packed members, so alignment stays off.
# `-fno-common`: Apple clang puts a tentative definition in common
# storage, which the address sanitizer does not instrument.
REFERENCE_GUARD = (
    "-Werror=return-type",
    "-Werror=uninitialized",
    "-Werror=implicit-function-declaration",
    "-Werror=implicit-int",
    "-Werror=int-conversion",
    "-Werror=incompatible-pointer-types",
    "-Werror=excess-initializers",
    "-fno-common",
    "-fsanitize=undefined,address",
    "-fno-sanitize=alignment",
    "-fno-sanitize-recover=all",
)

TEST_TEMPLATE = r"""#!/usr/bin/env python3
# Interestingness test written by csmith_fuzz.py for one finding. Exit 0
# while the candidate still shows the finding.
import os
import re
import signal
import subprocess
import sys

SRC = sys.argv[1] if len(sys.argv) > 1 else "candidate.c"
BADC = @badc@
REF = @ref@
INCLUDE = @include@
BADC_FLAGS = @badc_flags@
BADC_ENV = @badc_env@
VERDICT = @verdict@
CONFIGS = @configs@
SIGNATURE = @signature@
DETAIL = @detail@
COMPILE_TIMEOUT = @compile_timeout@
RUN_TIMEOUT = @run_timeout@
REF_RUN_TIMEOUT = @ref_run_timeout@
GUARD = @guard@
WASM_TARGET = @wasm_target@
NODE_WASI_RUN_JS = @node_wasi_run_js@
CHECKSUM_RE = re.compile(r"checksum\s*=\s*([0-9A-Fa-f]+)")
CPUS = os.cpu_count() or 1
POSIX = os.name == "posix"


def run(argv, timeout, threads=CPUS):
    # Each child leads its own process group, which a timeout kills whole,
    # and may use the CPU time `threads` cores give it within `timeout`, so
    # a child this test leaves behind when it is killed still stops.
    if POSIX:
        limit = str(int(timeout * threads) + 1)
        argv = ["/bin/sh", "-c", 'ulimit -t "$0" 2>/dev/null; exec "$@"', limit, *argv]
    proc = subprocess.Popen(
        argv,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        errors="replace",
        env=dict(os.environ, RUST_BACKTRACE="1", ASAN_OPTIONS="detect_leaks=0", **BADC_ENV),
        start_new_session=POSIX,
    )
    try:
        out, err = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(proc.pid, signal.SIGKILL) if POSIX else proc.kill()
        except ProcessLookupError:
            pass
        proc.communicate()
        return None, ""
    return proc.returncode, out + err


def build(cc, flags, out):
    # `-w` silences the guard's `-Werror=` diagnostics too, so only the
    # compiler under test builds quietly.
    own = [*BADC_FLAGS, "-w"] if cc == BADC else []
    return run([cc, *flags, *own, "-I", INCLUDE, "-o", out, SRC], COMPILE_TIMEOUT)


def checksum(out, timeout, wasm=False):
    argv = ["node", "--no-warnings", "-e", NODE_WASI_RUN_JS, out] if wasm else ["./" + out]
    status, text = run(argv, timeout, threads=1)
    if status is None:
        return None, None
    found = CHECKSUM_RE.search(text)
    return status, (found.group(1).upper() if found else None)


def reference():
    if REF is None:
        return None
    status, _ = build(REF, ["-O0", *GUARD], "ref0")
    if status != 0:
        sys.exit(1)
    status, want = checksum("ref0", REF_RUN_TIMEOUT)
    if status != 0 or want is None:
        sys.exit(1)
    others = (
        (["-O2"], "ref2"),
        (["-O0", "-ftrivial-auto-var-init=pattern"], "ref3"),
        (["-O0", "-ftrivial-auto-var-init=zero"], "ref4"),
    )
    for flags, out in others:
        status, _ = build(REF, [*flags, *GUARD], out)
        if status != 0:
            sys.exit(1)
        status, again = checksum(out, REF_RUN_TIMEOUT)
        if status != 0 or again != want:
            sys.exit(1)
    return want


def main():
    if VERDICT in ("compile-panic", "compile-error", "compile-timeout"):
        for config in CONFIGS:
            status, text = build(BADC, [config], "out" + config)
            if VERDICT == "compile-timeout":
                if status is not None:
                    sys.exit(1)
            elif status is None or status == 0 or not re.search(SIGNATURE, text):
                sys.exit(1)
        sys.exit(0)
    expected = reference()
    for config in ("-O0", "-O"):
        out_bin = ("out" + config + ".wasm") if WASM_TARGET else ("out" + config)
        status, _ = build(BADC, [config], out_bin)
        if status != 0:
            sys.exit(1)
        status, got = checksum(out_bin, RUN_TIMEOUT, wasm=WASM_TARGET)
        if config not in CONFIGS:
            # The other configuration keeps behaving: the finding names
            # exactly the configurations that are wrong.
            if status != 0 or got is None or (expected is not None and got != expected):
                sys.exit(1)
        elif VERDICT == "checksum-mismatch":
            if status != 0 or got is None or got == expected:
                sys.exit(1)
        elif VERDICT == "run-signal":
            if status is None or status >= 0 or -status != int(DETAIL):
                sys.exit(1)
        elif VERDICT == "run-exit":
            if status is None or status != int(DETAIL):
                sys.exit(1)
        elif VERDICT == "run-timeout":
            if status is not None:
                sys.exit(1)
        elif VERDICT == "checksum-missing":
            if status != 0 or got is not None:
                sys.exit(1)
    sys.exit(0)


if __name__ == "__main__":
    main()
"""


def find_reducer(named: str | None) -> tuple[str, list[str]] | None:
    """The reducer: `cvise` or `creduce` from PATH, else the in-tree
    `c_reduce.py`; `none` turns reduction off."""
    if named == "none":
        return None
    names = [named] if named and named != "auto" else list(REDUCERS)
    for name in names:
        if name == "c_reduce":
            break
        found = shutil.which(name)
        if found:
            return name, [found]
    return "c_reduce", [sys.executable, str(REPO_ROOT / "scripts" / "c_reduce.py")]


# What each placeholder of `normalize_message` stands for, in the order a
# pattern takes them back.
PLACEHOLDERS = (
    ("0xN", "0x[0-9a-fA-F]+"),
    ("vN", r"v\d+"),
    ("N", r"\d+"),
    ("S", "[`'\"][^`'\"]*[`'\"]"),
)


def message_pattern(shape: str) -> str:
    """The pattern matching every message `normalize_message` turns into
    `shape`."""
    pattern = re.escape(shape)
    for placeholder, stands_for in PLACEHOLDERS:
        pattern = re.sub(rf"\b{placeholder}\b", lambda _, p=stands_for: p, pattern)
    return pattern


def signature_regex(finding: Finding) -> str:
    """What a compile verdict's output must keep matching: the panic site
    and message shape, or the diagnostic code."""
    if finding.verdict == "compile-panic":
        site = panic_site(finding.evidence)
        location, message = site if site else ("", "")
        frame = panic_frame(finding.evidence)
        wanted = [re.escape(frame) if frame else re.escape(location)]
        shape = normalize_message(message)
        if shape:
            wanted.append(message_pattern(shape))
        # Each part anywhere in the output: the message precedes the
        # backtrace that names the frame.
        return "".join(rf"(?=[\s\S]*{part})" for part in wanted)
    shape = internal_error_shape(finding.evidence)
    if shape:
        return message_pattern(shape)
    code = diagnostic_code(finding.evidence)
    return re.escape(f"[{code}]") if code else "error"


def render_test(
    finding: Finding,
    badc: Path,
    reference: Reference | None,
    include: Path,
    limits: Limits,
) -> str:
    detail = ""
    found = re.search(r"signal (\d+)|exited (\d+)", finding.detail)
    if found:
        detail = found.group(1) or found.group(2)
    target_flags = [f"--target={TARGET}"] if TARGET else []
    values = {
        "badc": repr(str(badc)),
        "ref": repr(str(reference.binary) if reference else None),
        "include": repr(str(include)),
        "badc_flags": repr([*BADC_FLAGS, *LEG.badc_flags, *target_flags]),
        "badc_env": repr(dict(LEG.badc_env)),
        "verdict": repr(finding.verdict),
        "configs": repr(finding.config.split(",")),
        "signature": repr(signature_regex(finding)),
        "detail": repr(detail),
        "compile_timeout": repr(limits.compile),
        "run_timeout": repr(limits.run),
        "ref_run_timeout": repr(max(limits.reference_run, 2.0)),
        "guard": repr(list(REFERENCE_GUARD)),
        "wasm_target": repr(TARGET.startswith("wasm")),
        "node_wasi_run_js": repr(NODE_WASI_RUN_JS),
    }
    text = TEST_TEMPLATE
    for name, value in values.items():
        text = text.replace(f"@{name}@", value)
    return text


def stopped_early(ran: Step) -> bool:
    """Whether a reducer exited with an error inside its budget."""
    return not ran.timed_out and ran.status != 0


def run_reducer(
    name: str,
    argv: list[str],
    work: Path,
    test: Path,
    per_test: float,
    seconds: float,
    jobs: int,
) -> tuple[Step, Path]:
    """Run the reducer over `work/candidate.c`; the run and where its output is."""
    if name == "c_reduce":
        command = [
            *argv,
            "candidate.c",
            "-o",
            "reduced.c",
            "--expect-status",
            "0",
            "--expect",
            "",
            "--timeout",
            str(per_test),
            "--",
            sys.executable,
            str(test),
            "{}",
        ]
        return run_command(command, work, seconds), work / "reduced.c"
    command = [*argv, "--n", str(jobs), "--timeout", str(int(per_test)), "test.sh", "candidate.c"]
    return run_command(command, work, seconds), work / "candidate.c"


def reduce_finding(
    finding: Finding,
    reducer: tuple[str, list[str]],
    badc: Path,
    reference: Reference | None,
    include: Path,
    limits: Limits,
    seconds: float,
    jobs: int,
) -> None:
    """Shrink `finding.source` for at most `seconds`, keeping the result only
    when the test still holds on it and it is smaller."""
    work = finding.source.parent / f"reduce-{finding.key}-{finding.seed}"
    work.mkdir(parents=True, exist_ok=True)
    candidate = work / "candidate.c"
    shutil.copyfile(finding.source, candidate)
    test = work / "test.py"
    test.write_text(render_test(finding, badc, reference, include, limits), encoding="utf-8")
    wrapper = work / "test.sh"
    wrapper.write_text(
        f"#!/bin/sh\nexec {shlex.quote(sys.executable)} {shlex.quote(str(test))} \"$@\"\n",
        encoding="utf-8",
    )
    wrapper.chmod(0o755)
    per_test = limits.compile * 2 + limits.run * 2 + 60.0
    holds = run_command([sys.executable, str(test)], work, per_test)
    if not holds.ok:
        finding.reduce_note = "the interestingness test does not hold on the case"
        return
    name, argv = reducer
    ran, result = run_reducer(name, argv, work, test, per_test, seconds, jobs)
    if name != "c_reduce" and stopped_early(ran):
        # It did not run to its end, so what it left is not a reduction: the
        # in-tree reducer takes the rest of the budget over the case as it was.
        shutil.copyfile(finding.source, candidate)
        failed = f"{name} exit {ran.status}"
        name, argv = find_reducer("c_reduce")
        left = max(seconds - ran.seconds, 0.0)
        ran, result = run_reducer(name, argv, work, test, per_test, left, jobs)
        name = f"{name} ({failed})"
    if not result.is_file():
        finding.reduce_note = f"{name} left no output ({'timed out' if ran.timed_out else 'exit ' + str(ran.status)})"
        return
    again = run_command([sys.executable, str(test), str(result)], work, per_test)
    if not again.ok:
        finding.reduce_note = f"{name}'s output no longer shows the finding"
        return
    lines = len(result.read_text(errors="replace").splitlines())
    if lines >= finding.lines:
        finding.reduce_note = f"{name} took nothing off in {ran.seconds:.0f}s"
        return
    dest = finding.source.with_name(finding.source.stem + ".reduced.c")
    shutil.copyfile(result, dest)
    finding.reduced = dest
    finding.reduced_lines = lines
    finding.reduce_note = f"{name}, {ran.seconds:.0f}s" + (" (budget spent)" if ran.timed_out else "")


def reduce_findings(
    findings: list[Finding],
    reducer: tuple[str, list[str]],
    badc: Path,
    reference: Reference | None,
    include: Path,
    limits: Limits,
    minutes: float,
    jobs: int,
) -> None:
    """Spend `minutes` across `findings`, the compile verdicts first: they
    reduce in seconds and their reductions are the ones read most."""
    deadline = time.monotonic() + minutes * 60.0
    order = sorted(findings, key=lambda f: (not f.verdict.startswith("compile-"), f.lines))
    for finding in order:
        remaining = deadline - time.monotonic()
        if remaining < 30.0:
            finding.reduce_note = "no budget left"
            continue
        reduce_finding(finding, reducer, badc, reference, include, limits, remaining, jobs)
        print(
            f"reduce {finding.key}: {finding.lines} -> {finding.reduced_lines or finding.lines}"
            f" lines ({finding.reduce_note})",
            flush=True,
        )


# --------------------------------------------------------------------------
# the run


@dataclasses.dataclass
class Run:
    arch: str
    started: dt.datetime
    csmith: str
    badc: str
    reference: str
    reference_name: str
    bounds: str
    cases: int = 0
    skipped: dict[str, int] = dataclasses.field(default_factory=dict)
    findings: list[Finding] = dataclasses.field(default_factory=list)
    repeats: dict[str, int] = dataclasses.field(default_factory=dict)
    repeat_seeds: dict[str, list[int]] = dataclasses.field(default_factory=dict)
    seconds: float = 0.0
    lines: list[int] = dataclasses.field(default_factory=list)
    leg: Leg = dataclasses.field(default_factory=Leg)


def fuzz(
    run: Run,
    root: Path,
    csmith: Csmith,
    badc: Path,
    reference: Reference | None,
    limits: Limits,
    minutes: float,
    max_cases: int,
    jobs: int,
    rng: random.Random,
    seeds: list[int] | None = None,
) -> None:
    queue = list(seeds or [])
    deadline = time.monotonic() + minutes * 60.0
    seen: dict[str, Finding] = {}
    started = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
        pending: set[concurrent.futures.Future[CaseResult]] = set()
        while True:
            while (
                len(pending) < jobs
                and (queue if seeds else time.monotonic() < deadline)
                and (max_cases == 0 or run.cases + len(pending) < max_cases)
            ):
                seed = queue.pop(0) if seeds else rng.randrange(1, 2**31 - 1)
                pending.add(
                    pool.submit(
                        run_case, seed, root, csmith, badc, reference, limits, run.arch
                    )
                )
            if not pending:
                break
            done, pending = concurrent.futures.wait(
                pending, return_when=concurrent.futures.FIRST_COMPLETED
            )
            for future in done:
                try:
                    result = future.result()
                except Exception as error:  # one broken case, not the run
                    run.cases += 1
                    reason = f"harness error: {type(error).__name__}: {error}"
                    run.skipped[reason] = run.skipped.get(reason, 0) + 1
                    continue
                run.cases += 1
                run.lines.append(result.lines)
                if result.skip:
                    run.skipped[result.skip] = run.skipped.get(result.skip, 0) + 1
                for finding in result.findings:
                    if finding.key in seen:
                        run.repeats[finding.key] = run.repeats.get(finding.key, 0) + 1
                        run.repeat_seeds.setdefault(finding.key, []).append(finding.seed)
                        continue
                    seen[finding.key] = finding
                    run.findings.append(finding)
                    print(
                        f"finding {finding.key} {finding.verdict}"
                        f" seed {finding.seed}: {finding.detail}",
                        flush=True,
                    )
    run.seconds = time.monotonic() - started


# --------------------------------------------------------------------------
# reporting


def weekly_window(day: dt.date) -> tuple[dt.date, dt.date]:
    monday = day - dt.timedelta(days=day.weekday())
    return monday, monday + dt.timedelta(days=6)


def weekly_title(day: dt.date) -> str:
    start, end = weekly_window(day)
    return f"compiler fuzzing, {start.isoformat()}...{end.isoformat()}"


def weekly_issue_body(day: dt.date, run: Run) -> str:
    start, end = weekly_window(day)
    iso = day.isocalendar()
    return "\n".join(
        [
            f"Findings from the daily `csmith-fuzz` workflow for ISO week "
            f"{iso.year}-W{iso.week:02d} (UTC {start.isoformat()} through "
            f"{end.isoformat()}).",
            "",
            "One comment per distinct finding. The signature in a comment is "
            "what deduplicates: a case that reaches a signature already on this "
            "issue is counted in the job summary and not commented again, so "
            "the issue holds one entry per defect per architecture rather than "
            "one per case.",
            "",
            f"Each comment links the offending translation unit, kept unreduced "
            f"as an asset of the `{CASE_STORE_TAG}` release. A seed reproduces "
            f"only against the same generator, so every comment names its "
            f"csmith version.",
            "",
            "A comment links the reduction beside the case when the run's "
            "budget produced one, quoting it when it is short.",
            "",
            "Harness: `scripts/csmith_fuzz.py`. Reducers: `cvise`, `creduce`, "
            "`scripts/c_reduce.py`.",
        ]
    )


def asset_name(day: dt.date, arch: str, key: str, seed: int) -> str:
    iso = day.isocalendar()
    return f"{iso.year}-W{iso.week:02d}-{arch}-{key}-seed-{seed}.c"


def reduced_asset_name(day: dt.date, arch: str, key: str, seed: int) -> str:
    return asset_name(day, arch, key, seed)[: -len(".c")] + ".reduced.c"


def asset_url(repo: str, name: str) -> str:
    return f"https://github.com/{repo}/releases/download/{CASE_STORE_TAG}/{name}"


def repro_commands(run: Run, finding: Finding, csmith: Csmith | None) -> str:
    """Generate the case and build it the way the finding was reached.

    A compile-time verdict needs the compile alone; a verdict about what the
    program did needs the runs and the reference's answer beside them.
    """
    leg = run.leg
    bounds = " ".join([*GENERATION_BOUNDS, *leg.csmith_flags])
    include = str(csmith.include) if csmith else "$CSMITH_INCLUDE"
    runtime = not finding.verdict.startswith("compile-")
    lines = [f"# badc: {leg.build}"] if leg.build else []
    if csmith and csmith.copied_from:
        # The run's copy is gone with its scratch tree; the system directory
        # itself would put its libc headers ahead of badc's.
        include = "csmith-include"
        lines.append(
            f"mkdir -p {include} && (cd {csmith.copied_from} &&"
            f" tar cf - {' '.join(csmith.headers)}) | tar xf - -C {include}"
        )
    lines.append(f"csmith --seed {finding.seed} {bounds} -o case.c")
    if runtime and run.reference_name:
        lines.append(
            f'{run.reference_name} {REFERENCE_GATE} -w -I "{include}"'
            " -o case-ref case.c && ./case-ref"
        )
    env = "".join(f"{k}={v} " for k, v in leg.badc_env)
    flags = " ".join([*BADC_FLAGS, *leg.badc_flags])
    for config in finding.config.split(","):
        build = f'{env}badc {config} {flags} -w -I "{include}" -o case{config} case.c'
        lines.append(f"{build} && ./case{config}" if runtime else build)
    return "\n".join(lines)


def finding_comment(
    run: Run,
    finding: Finding,
    day: dt.date,
    repo: str,
    where: str,
    csmith: Csmith | None,
) -> str:
    url = asset_url(repo, asset_name(day, run.arch, finding.key, finding.seed))
    configs = ", ".join(f"`{c}`" for c in finding.config.split(","))
    leg = f", leg `{run.leg.name}`" if run.leg.name else ""
    rows = [
        ("verdict", f"`{finding.verdict}`"),
        ("configuration", f"badc {configs}{leg}"),
        ("architecture", f"`{run.arch}`"),
        ("run", where),
        ("compiler", f"`{run.badc}`"),
        ("generator", f"`{run.csmith}`"),
        ("reference", f"`{run.reference}`"),
        ("seed", f"`{finding.seed}`"),
        ("case", f"[{finding.lines} lines, unreduced]({url})"),
    ]
    if finding.reduced is not None:
        small = asset_url(repo, reduced_asset_name(day, run.arch, finding.key, finding.seed))
        rows.append(("reduced", f"[{finding.reduced_lines} lines]({small}), {finding.reduce_note}"))
    elif finding.reduce_note:
        rows.append(("reduced", f"no: {finding.reduce_note}"))
    rows.append(("signature", f"`{finding.key}`"))
    table = ["| | |", "|---|---|"]
    table += [f"| {name} | {value} |" for name, value in rows]
    title = finding.config.replace(",", ", ") + (f" ({run.leg.name})" if run.leg.name else "")
    out = [f"## badc {title}: {finding.detail}"]
    out += ["", *table, "", "Reproduce:", "", "```sh"]
    out += [repro_commands(run, finding, csmith), "```"]
    if finding.reduced is not None and finding.reduced_lines <= INLINE_REDUCTION_LINES:
        out += ["", f"<details><summary>the reduction, {finding.reduced_lines} lines</summary>", ""]
        out += ["```c", finding.reduced.read_text(errors="replace").rstrip(), "```", "", "</details>"]
    if finding.evidence:
        out += ["", "Compiler output, `RUST_BACKTRACE=1`:", "", "```", finding.evidence, "```"]
    out += [
        "",
        f"signature: {finding.key} ({finding.human})",
    ]
    return "\n".join(out)


def summary_markdown(run: Run, publishing: str) -> str:
    median = sorted(run.lines)[len(run.lines) // 2] if run.lines else 0
    rows = [
        ("architecture", run.arch),
        ("leg", run.leg.name or "default"),
        ("cases", str(run.cases)),
        ("wall clock", f"{run.seconds:.0f}s"),
        ("cases per minute", f"{run.cases / max(run.seconds / 60.0, 1e-9):.0f}"),
        ("median lines", str(median)),
        ("findings (distinct)", str(len(run.findings))),
        ("repeats", str(sum(run.repeats.values()))),
        ("skipped", str(sum(run.skipped.values()))),
        ("generator", run.csmith),
        ("compiler", run.badc),
        ("reference", run.reference),
        ("bounds", f"`{run.bounds}`"),
        ("reporting", publishing),
    ]
    out = ["## csmith fuzzing", "", "| | |", "|---|---|"]
    out += [f"| {name} | {value} |" for name, value in rows]
    if run.skipped:
        out += ["", "Skipped:", ""]
        out += [f"* {count} x {reason}" for reason, count in sorted(run.skipped.items())]
    if run.findings:
        out += [
            "",
            "| signature | verdict | configuration | seed | reduced | repeats (seeds) |",
            "|---|---|---|---|---|---|",
        ]
        for finding in run.findings:
            seeds = run.repeat_seeds.get(finding.key, [])
            shown = ", ".join(str(s) for s in seeds[:REPEAT_SEEDS_SHOWN])
            if len(seeds) > REPEAT_SEEDS_SHOWN:
                shown += ", ..."
            reduced = f"{finding.reduced_lines} lines" if finding.reduced else "-"
            out.append(
                f"| `{finding.key}` | {finding.verdict} | `{finding.config}` |"
                f" {finding.seed} | {reduced} | {run.repeats.get(finding.key, 0)}"
                f"{' (' + shown + ')' if shown else ''} |"
            )
    else:
        out += ["", "No findings."]
    return "\n".join(out) + "\n"


def report_json(run: Run, day: dt.date, repo: str) -> str:
    return json.dumps(
        {
            "arch": run.arch,
            "leg": run.leg.name or "default",
            "started": run.started.isoformat(),
            "week": weekly_title(day),
            "cases": run.cases,
            "seconds": round(run.seconds, 1),
            "median_lines": sorted(run.lines)[len(run.lines) // 2] if run.lines else 0,
            "csmith": run.csmith,
            "badc": run.badc,
            "reference": run.reference,
            "bounds": run.bounds,
            "skipped": run.skipped,
            "repeats": run.repeats,
            "repeat_seeds": run.repeat_seeds,
            "findings": [
                {
                    "signature": f.key,
                    "human": f.human,
                    "verdict": f.verdict,
                    "config": f.config,
                    "seed": f.seed,
                    "detail": f.detail,
                    "lines": f.lines,
                    "asset": asset_name(day, run.arch, f.key, f.seed),
                    "reduced_lines": f.reduced_lines,
                    "reduced_asset": (
                        reduced_asset_name(day, run.arch, f.key, f.seed) if f.reduced else None
                    ),
                    "reduction": f.reduce_note,
                    "evidence": f.evidence,
                }
                for f in run.findings
            ],
        },
        indent=2,
    )


# --------------------------------------------------------------------------
# publishing


class Gh:
    """`gh` invocations. Reads run either way; writes only with `--publish`."""

    def __init__(self, repo: str, publish: bool) -> None:
        self.repo = repo
        self.publish = publish
        self.binary = shutil.which("gh")
        self.planned: list[str] = []

    @property
    def available(self) -> bool:
        return self.binary is not None

    def read(self, argv: list[str]) -> str | None:
        if not self.available:
            return None
        full = [self.binary or "gh", *argv, "--repo", self.repo]
        done = subprocess.run(full, capture_output=True, text=True)
        return done.stdout if done.returncode == 0 else None

    def write(self, argv: list[str], stdin: str | None = None) -> str:
        full = ["gh", *argv, "--repo", self.repo]
        self.planned.append(" ".join(full))
        if not self.publish:
            print(f"would run: {' '.join(full)}")
            if stdin:
                print("--- body ---")
                print(stdin)
                print("--- end body ---")
            return ""
        done = subprocess.run(
            [self.binary or "gh", *argv, "--repo", self.repo],
            input=stdin,
            capture_output=True,
            text=True,
        )
        if done.returncode != 0:
            raise RuntimeError(f"{' '.join(full)}: {done.stderr.strip()}")
        return done.stdout.strip()


def open_weekly_issue(gh: Gh, title: str) -> int | None:
    raw = gh.read(["issue", "list", "--state", "open", "--limit", "100", "--json", "number,title"])
    if raw is None:
        return None
    for entry in json.loads(raw):
        if entry["title"] == title:
            return int(entry["number"])
    return None


def known_signatures(bodies: list[str]) -> set[str]:
    return {found for body in bodies for found in SIGNATURE_RE.findall(body)}


def issue_signatures(gh: Gh, number: int) -> set[str]:
    raw = gh.read(["issue", "view", str(number), "--json", "body,comments"])
    if raw is None:
        return set()
    data = json.loads(raw)
    bodies = [data.get("body") or ""]
    bodies += [c.get("body") or "" for c in data.get("comments", [])]
    return known_signatures(bodies)


def ensure_case_store(gh: Gh) -> None:
    if gh.read(["release", "view", CASE_STORE_TAG]) is not None:
        return
    notes = (
        "Unreduced csmith translation units that made `badc` crash, reject a "
        "valid program or compute the wrong answer. Uploaded by "
        "`scripts/csmith_fuzz.py`; each case is linked from a weekly "
        "`compiler fuzzing, ...` issue."
    )
    gh.write(
        [
            "release",
            "create",
            CASE_STORE_TAG,
            "--title",
            "csmith cases",
            "--notes",
            notes,
            "--latest=false",
        ]
    )


def publish(
    run: Run, gh: Gh, day: dt.date, where: str, csmith: Csmith | None, cases: Path
) -> int:
    title = weekly_title(day)
    number = open_weekly_issue(gh, title)
    already = issue_signatures(gh, number) if number is not None else set()
    fresh = [f for f in run.findings if f.key not in already]
    for finding in run.findings:
        if finding.key in already:
            run.repeats[finding.key] = run.repeats.get(finding.key, 0) + 1
    if not fresh:
        print(f"no new signatures for {title}; nothing to file")
        return 0

    ensure_case_store(gh)
    target = str(number)
    if number is None:
        out = gh.write(
            ["issue", "create", "--title", title, "--label", ISSUE_LABEL,
             "--body-file", "-"],
            stdin=weekly_issue_body(day, run),
        )
        target = out.rstrip("/").rsplit("/", 1)[-1] if out else "<new issue>"
        print(f"weekly issue: {out or title + ' (would be opened)'}")

    for finding in fresh:
        name = asset_name(day, run.arch, finding.key, finding.seed)
        staged = cases / name
        if finding.source.exists() and not staged.exists():
            staged.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(finding.source, staged)
        gh.write(["release", "upload", CASE_STORE_TAG, str(staged), "--clobber"])
        if finding.reduced is not None:
            small = cases / reduced_asset_name(day, run.arch, finding.key, finding.seed)
            if not small.exists():
                shutil.copyfile(finding.reduced, small)
            gh.write(["release", "upload", CASE_STORE_TAG, str(small), "--clobber"])
        gh.write(
            ["issue", "comment", target, "--body-file", "-"],
            stdin=finding_comment(run, finding, day, gh.repo, where, csmith),
        )
    return len(fresh)


def detect_repo(explicit: str | None) -> str:
    if explicit:
        return explicit
    env = os.environ.get("GITHUB_REPOSITORY")
    if env:
        return env
    url = subprocess.run(
        ["git", "-C", str(REPO_ROOT), "remote", "get-url", "origin"],
        capture_output=True,
        text=True,
    ).stdout.strip()
    match = re.search(r"[:/]([^/:]+/[^/]+?)(?:\.git)?$", url)
    return match.group(1) if match else "kromych/badc"


def run_location() -> str:
    run_id = os.environ.get("GITHUB_RUN_ID")
    if run_id:
        server = os.environ.get("GITHUB_SERVER_URL", "https://github.com")
        repo = os.environ.get("GITHUB_REPOSITORY", "")
        runner = os.environ.get("RUNNER_OS", "")
        image = os.environ.get("ImageOS", "")
        label = f" ({runner} {image})".rstrip() if runner or image else ""
        return f"[{run_id}]({server}/{repo}/actions/runs/{run_id}){label}"
    return f"local run on {platform.node()}"


# --------------------------------------------------------------------------
# self-test


def exits_within(pid: int, seconds: float) -> bool:
    """Whether process `pid` is gone within `seconds`."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            os.kill(pid, 0)
        except ProcessLookupError:
            return True
        time.sleep(0.05)
    return False


def check_test_children(test_text: str, check) -> None:
    """The rendered test's `run` on real processes: a timeout stops the
    child's descendants, and a child that outlives a killed test stops at
    its CPU-time limit."""
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        rendered: dict[str, object] = {"__name__": "rendered"}
        exec(compile(test_text, "test.py", "exec"), rendered)
        run = rendered["run"]
        assert callable(run)
        sleeper = work / "sleeper.pid"
        status, _ = run(["/bin/sh", "-c", f"sleep 60 & echo $! > {sleeper}; wait"], 1)
        check("a child past its timeout is stopped", status, None)
        check(
            "the timeout stops the child's descendants",
            sleeper.is_file() and exits_within(int(sleeper.read_text()), 5.0),
            True,
        )
        test = work / "test.py"
        test.write_text(test_text, encoding="utf-8")
        spinner = work / "spinner.pid"
        spin = f"import os\nopen({str(spinner)!r}, 'w').write(str(os.getpid()))\nwhile True: pass"
        # The test runs the spinner under a 2 s timeout, 3 s of CPU time,
        # and is killed before the timeout can stop it.
        holder = subprocess.Popen(
            [
                sys.executable,
                "-c",
                f"import runpy\nrunpy.run_path({str(test)!r}, run_name='held')['run']"
                f"([{sys.executable!r}, '-c', {spin!r}], 2, 1)",
            ]
        )
        deadline = time.monotonic() + 10.0
        while time.monotonic() < deadline and not (spinner.is_file() and spinner.read_text()):
            time.sleep(0.05)
        holder.kill()
        holder.wait()
        check(
            "a child outliving its test stops at its CPU-time limit",
            spinner.is_file() and exits_within(int(spinner.read_text()), 20.0),
            True,
        )


def self_test() -> int:
    global LEG
    failures: list[str] = []

    def check(name: str, got: object, want: object) -> None:
        if got != want:
            failures.append(f"{name}: got {got!r}, want {want!r}")

    with tempfile.TemporaryDirectory() as scratch:
        report = Path(scratch) / "runs" / "today" / "report.json"
        check("an output directory is made", output_problem([str(report), None]), None)
        check("before the run", report.parent.is_dir(), True)
        blocker = Path(scratch) / "file"
        blocker.write_text("", encoding="utf-8")
        check(
            "an output under a file is refused",
            output_problem([str(blocker / "report.json")]) is not None,
            True,
        )
    check(
        "weekly title mid-week",
        weekly_title(dt.date(2026, 9, 17)),
        "compiler fuzzing, 2026-09-14...2026-09-20",
    )
    check(
        "weekly title on the Monday",
        weekly_title(dt.date(2026, 9, 14)),
        "compiler fuzzing, 2026-09-14...2026-09-20",
    )
    check(
        "weekly title on the Sunday",
        weekly_title(dt.date(2026, 9, 20)),
        "compiler fuzzing, 2026-09-14...2026-09-20",
    )
    check(
        "weekly title across new year",
        weekly_title(dt.date(2027, 1, 1)),
        "compiler fuzzing, 2026-12-28...2027-01-03",
    )
    check(
        "asset name",
        asset_name(dt.date(2026, 9, 17), "x86_64", "0123456789ab", 42),
        "2026-W38-x86_64-0123456789ab-seed-42.c",
    )

    panic = (
        "thread 'main' panicked at src/c5/front/init.rs:812:37:\n"
        "index out of bounds: the len is 3 but the index is 7\n"
        "stack backtrace:\n   0: rust_begin_unwind\n"
    )

    def panic_key(text: str) -> str:
        location, message = panic_site(text) or ("", "")
        return signature_of("x86_64", ["panic", location, normalize_message(message)])[0]

    def panic_key_text(text: str) -> str:
        location, message = panic_site(text) or ("", "")
        return signature_of("x86_64", ["panic", location, normalize_message(message)])[1]

    site = panic_site(panic)
    check("panic location", site[0] if site else None, "src/c5/front/init.rs:812:37")
    check(
        "panic message",
        normalize_message(site[1]) if site else None,
        "index out of bounds: the len is N but the index is N",
    )
    other = panic.replace("len is 3 but the index is 7", "len is 9 but the index is 11")
    check("one defect keeps one signature", panic_key(other), panic_key(panic))
    moved = panic.replace("init.rs:812:37", "init.rs:913:5")
    check(
        "a different site is a different signature",
        panic_key(moved) != panic_key(panic),
        True,
    )
    check(
        "architecture separates signatures",
        signature_of("aarch64", ["run-timeout", "-O"])[0]
        != signature_of("x86_64", ["run-timeout", "-O"])[0],
        True,
    )
    check(
        "the default leg keeps the signatures filed before legs",
        signature_of("x86_64", ["checksum-mismatch", "-O"], LEGS["default"].name)[0],
        hashlib.sha256(b"x86_64|checksum-mismatch -O").hexdigest()[:12],
    )
    check(
        "a leg files apart",
        len({signature_of("x86_64", ["checksum-mismatch", "-O"], LEGS[n].name)[0] for n in LEGS}),
        len(LEGS),
    )
    check(
        "a leg's signature names it",
        signature_of("x86_64", ["checksum-mismatch", "-O"], "pressure")[1],
        "pressure checksum-mismatch -O",
    )
    check("an x86 target builtin is seen", target_builtin("x = __builtin_ia32_crc32qi(a, b);"), True)
    check("a generic builtin is not", target_builtin("x = __builtin_clz(a);"), False)
    check("no panic", panic_site("error: bad expression [B2020]"), None)
    traced = (
        panic
        + "   1: core::panicking::panic_fmt\n"
        + "   2: core::panicking::panic_bounds_check\n"
        + "   3: <badc::c5::compiler::Compiler>::fill_member_value_t\n"
        + "   4: <badc::c5::compiler::Compiler>::fill_struct_fields_t\n"
    )
    check(
        "the innermost badc frame names the panic",
        panic_frame(traced),
        "<badc::c5::compiler::Compiler>::fill_member_value_t",
    )
    check("no backtrace, no frame", panic_frame(panic), None)
    if os.name == "posix":
        with tempfile.TemporaryDirectory() as tmp:
            dispatcher = Path(tmp) / "ccache"
            dispatcher.write_text('#!/bin/sh\necho "$(basename "$0") 1.0"\n', encoding="utf-8")
            dispatcher.chmod(0o755)
            (Path(tmp) / "clang").symlink_to(dispatcher)
            found = find_reference(str(Path(tmp) / "clang"))
            check(
                "the reference runs by its own name, not its link's target",
                (found.name, found.version) if found else None,
                ("clang", "clang 1.0"),
            )
    check("the reducer can be turned off", find_reducer("none"), None)
    check("the in-tree reducer is the fallback", find_reducer("c_reduce")[0], "c_reduce")
    ended = [Step([], status, 1.0, "", "", timed_out) for status, timed_out in ((0, False), (1, False), (None, True))]
    check(
        "a reducer that exits with an error inside its budget did not reduce",
        [stopped_early(step) for step in ended],
        [False, True, False],
    )
    check(
        "diagnostic code",
        diagnostic_code("case.c:7: error: bad expression: got `;` [B2020] [syntax]"),
        "B2020",
    )
    check("checksum", extract_checksum("...\nchecksum = 5c574cdb\n"), "5C574CDB")
    check("no checksum", extract_checksum("checksum ="), None)

    key, human = signature_of("x86_64", ["panic", "src/c5/front/init.rs:812:37", "boom"])
    run = Run(
        arch="x86_64",
        started=dt.datetime(2026, 9, 17, 3, 41),
        csmith="csmith 2.3.0",
        badc="badc 0.4.4",
        reference="clang 21.0.0",
        reference_name="clang",
        bounds=" ".join(GENERATION_BOUNDS),
    )
    finding = Finding(
        "compile-panic",
        "-O0",
        4177298122,
        "panicked: index out of bounds",
        "thread 'main' panicked at src/c5/front/init.rs:812:37:",
        key,
        human,
        Path("case.c"),
        652,
    )
    run.findings.append(finding)
    comment = finding_comment(
        run, finding, dt.date(2026, 9, 17), "kromych/badc", "local", None
    )
    check("comment carries its signature", known_signatures([comment]), {key})
    finding.evidence = traced
    check(
        "a panic's test keeps its frame and message shape",
        re.search(signature_regex(finding), traced) is not None,
        True,
    )
    test_text = render_test(
        finding, Path("/usr/bin/badc"), None, Path("/usr/include/csmith"), Limits(30, 60, 10, 1)
    )
    check("the test names the verdict", "VERDICT = 'compile-panic'" in test_text, True)
    check("the test carries no placeholder", "@" in test_text.split("CHECKSUM_RE")[0], False)
    rendered: dict[str, object] = {"__name__": "rendered"}
    exec(compile(test_text, "test.py", "exec"), rendered)
    rendered["run"] = lambda argv, timeout: (argv, "")
    build = rendered["build"]
    assert callable(build)
    check("the reference build keeps its guard", "-w" in build("clang", ["-O0"], "ref0")[0], False)
    check("the guard sanitizes tentative definitions", "-fno-common" in rendered["GUARD"], True)
    check("badc builds quietly", "-w" in build("/usr/bin/badc", ["-O0"], "out")[0], True)
    check(
        "badc builds check the SSA form",
        "--verify-ssa" in build("/usr/bin/badc", ["-O0"], "out")[0],
        True,
    )
    check("the reference builds as it is", "--verify-ssa" in build("clang", ["-O0"], "ref0")[0], False)
    ssa_check = (
        "thread '<unnamed>' (7) panicked at src/badc_codegen/ssa/verify.rs:24:13:\n"
        "ICE: SSA check after `passes::copy_elide::run`: `func_34`: v213 reads v236, "
        "defined later in block 8\n"
    )
    check("an SSA check keeps its pass", "passes::copy_elide::run" in panic_key_text(ssa_check), True)
    check(
        "one broken rule of one pass is one signature",
        panic_key(ssa_check),
        panic_key(ssa_check.replace("func_34`: v213 reads v236", "func_2`: v14 reads v16")),
    )
    check(
        "another pass is another signature",
        panic_key(ssa_check) != panic_key(ssa_check.replace("copy_elide", "sroa")),
        True,
    )
    for name, text in (
        ("an SSA check", ssa_check),
        ("a quoting message", panic.replace(
            "index out of bounds: the len is 3 but the index is 7",
            "called `Option::unwrap()` on a `None` value",
        )),
    ):
        finding.evidence = text
        check(
            f"the test for {name} matches the panic it came from",
            re.search(signature_regex(finding), text) is not None,
            True,
        )
    finding.evidence = traced
    if os.name == "posix":
        check_test_children(test_text, check)
    with tempfile.TemporaryDirectory() as tmp:
        kept = Path(tmp) / "case.c"
        kept.write_text("int main(void) { return 0; }\n", encoding="utf-8")
        finding.source = kept
        finding.reduced = kept
        finding.reduced_lines = 1
        finding.reduce_note = "cvise, 3s"
        quoted = finding_comment(run, finding, dt.date(2026, 9, 17), "kromych/badc", "local", None)
        check("a short reduction is quoted", "int main(void) { return 0; }" in quoted, True)
        check(
            "the reduction is linked",
            reduced_asset_name(dt.date(2026, 9, 17), "x86_64", key, 4177298122) in quoted,
            True,
        )
        finding.reduced = None
        finding.reduced_lines = 0
    check("comment links the case", asset_url("kromych/badc", asset_name(dt.date(2026, 9, 17), "x86_64", key, 4177298122)) in comment, True)
    check("comment names the seed", "4177298122" in comment, True)
    # A leg's comment says which leg, and its reproduction builds and runs
    # badc the way the leg did.
    pressure = dataclasses.replace(run, leg=LEGS["pressure"])
    runtime = dataclasses.replace(finding, verdict="checksum-mismatch", config="-O")
    repro = repro_commands(pressure, runtime, None)
    check("a leg's reproduction names its build", LEGS["pressure"].build in repro, True)
    check(
        "a leg's reproduction runs badc with its environment and flags",
        "BADC_MAX_GPR=2 BADC_MAX_FPR=2 BADC_VERIFY_ALLOC=1 BADC_POOL_THREADS=4 badc -O --verify-ssa -w"
        in repro,
        True,
    )
    check(
        "a leg's comment names the leg",
        "leg `pressure`" in finding_comment(pressure, runtime, dt.date(2026, 9, 17), "kromych/badc", "local", None),
        True,
    )
    gnu = repro_commands(dataclasses.replace(run, leg=LEGS["gnu"]), runtime, None)
    check("a leg's reproduction generates with its options", "--int128 --uint128 --builtins" in gnu, True)
    check("the default leg's reproduction is as before", "badc: " in repro_commands(run, runtime, None), False)
    saved = LEG
    try:
        LEG = LEGS["pressure"]
        leg_test = render_test(finding, Path("/usr/bin/badc"), None, Path("/usr/include/csmith"), Limits(30, 60, 10, 1))
        LEG = LEGS["inline-cap-4096"]
        cap_test = render_test(finding, Path("/usr/bin/badc"), None, Path("/usr/include/csmith"), Limits(30, 60, 10, 1))
    finally:
        LEG = saved
    check("a leg's test carries its environment", "'BADC_VERIFY_ALLOC': '1'" in leg_test, True)
    check("a leg's test carries its flags", "'--inline-cap=4096'" in cap_test, True)
    if os.name == "posix":
        with tempfile.TemporaryDirectory() as tmp:
            old = Path(tmp) / "csmith"
            old.write_text("#!/bin/sh\necho '  --builtins | --no-builtins: builtins'\n", encoding="utf-8")
            old.chmod(0o755)
            check(
                "a generator without a leg's options is named",
                generator_lacks(Csmith(old, "csmith 2.3.0", Path(tmp)), LEGS["gnu"].csmith_flags),
                ["--int128", "--uint128", "--binary-constant"],
            )
    check("summary lists the finding", key in summary_markdown(run, "dry run"), True)
    check(
        "dedup reads a signature out of prose",
        known_signatures(["nothing here", f"| signature | `{key}` |"]),
        {key},
    )
    check("dedup ignores hex that is not a signature", known_signatures(["0x00007fff1234abcd"]), set())
    json.loads(report_json(run, dt.date(2026, 9, 17), "kromych/badc"))

    gh = Gh("kromych/badc", publish=False)
    gh.write(["issue", "comment", "7", "--body-file", "-"], stdin="body")
    check(
        "gh argv names the repository and reads the body from stdin",
        gh.planned[-1],
        "gh issue comment 7 --body-file - --repo kromych/badc",
    )
    check("dry run holds no token", "token" not in " ".join(gh.planned).lower(), True)

    class StubGh(Gh):
        def read(self, argv: list[str]) -> str | None:
            if argv[:2] == ["issue", "list"]:
                return json.dumps(
                    [
                        {"number": 12, "title": "compiler fuzzing, 2026-09-07...2026-09-13"},
                        {"number": 34, "title": weekly_title(dt.date(2026, 9, 17))},
                    ]
                )
            return json.dumps({"body": "", "comments": [{"body": f"signature: {key}"}]})

    stub = StubGh("kromych/badc", publish=False)
    check("the week's issue is found by title", open_weekly_issue(stub, weekly_title(dt.date(2026, 9, 17))), 34)
    check(
        "another week's issue is not",
        open_weekly_issue(stub, weekly_title(dt.date(2026, 9, 24))),
        None,
    )
    check("a signature already on the issue is known", issue_signatures(stub, 34), {key})

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        headers = root / "include" / "csmith-2.3.0"
        headers.mkdir(parents=True)
        (headers / "csmith.h").write_text("")
        (root / "bin").mkdir()
        binary = root / "bin" / "csmith"
        binary.write_text("#!/bin/sh\necho 'csmith 2.3.0'\n")
        binary.chmod(0o755)
        check(
            "include probe finds the versioned directory",
            headers in include_candidates(binary, "csmith 2.3.0"),
            True,
        )
        found = find_csmith(str(binary), None)
        check("csmith is taken with its headers", found.include if found else None, headers)

        # Fedora: csmith-devel installs the runtime loose in /usr/include,
        # beside libc, including a header csmith.h reaches from nothing.
        system = root / "usr" / "include"
        (system / "windows").mkdir(parents=True)
        (system / "csmith.h").write_text('#include <stdio.h>\n#include "random_inc.h"\n')
        (system / "random_inc.h").write_text(
            '#if defined(_MSC_VER)\n#include "windows/stdint.h"\n#endif\n'
            '#include "wrapper.h"\n#include "safe_math.h"\n'
        )
        for name in ("safe_math.h", "windows/stdint.h", "stdio.h", "safe_abbrev.h"):
            (system / name).write_text("")
        loose = find_csmith(str(binary), str(system), (system,))
        check(
            "a system directory named on the command line is copied too",
            loose and private_headers(loose, root / "work3", (system,)).copied_from,
            system,
        )
        probed = find_csmith(str(binary), None, (system,))
        check("a csmith directory comes ahead of a loose csmith.h", probed and probed.include, headers)
        (headers / "csmith.h").unlink()
        probed = find_csmith(str(binary), None, (system,))
        check("with no versioned directory it falls back to the loose one", probed and probed.include, system)
        if probed:
            private = private_headers(probed, root / "work" / "csmith-include", (system,))
            check("-I names the private copy", private.include, root / "work" / "csmith-include")
            check(
                "the copy holds csmith.h and what it reaches",
                sorted(p.relative_to(private.include).as_posix() for p in private.include.rglob("*.h")),
                ["csmith.h", "random_inc.h", "safe_math.h", "windows/stdint.h"],
            )
            check("the copy names its source", private.copied_from, system)
            repro = repro_commands(run, runtime, private)
            check("the reproduction copies the headers out", f"(cd {system} && tar cf -" in repro, True)
            check("the reproduction builds against the copy", '-I "csmith-include"' in repro, True)
            check("the reproduction never puts the system directory on -I", f'-I "{system}' in repro, False)
        # Debian and Ubuntu: libcsmith-dev installs them in a directory of their own.
        ubuntu = root / "ubuntu" / "usr" / "include"
        (ubuntu / "csmith").mkdir(parents=True)
        (ubuntu / "csmith" / "csmith.h").write_text("")
        (ubuntu / "stdio.h").write_text("")
        own = find_csmith(str(binary), None, (ubuntu,))
        check("a csmith directory of its own is found", own and own.include, ubuntu / "csmith")
        if own:
            check("and taken as it is", private_headers(own, root / "work2", (ubuntu,)), own)

        # A run that cannot find csmith or its headers fails unless asked to skip.
        (root / "empty").mkdir()
        saved = LEG
        try:
            for argv, want in (
                (["--csmith", str(root / "absent")], 2),
                (["--csmith", str(binary), "--csmith-include", str(root / "empty")], 2),
                (["--csmith", str(root / "absent"), "--skip-without-csmith"], 0),
            ):
                quiet = io.StringIO()
                with contextlib.redirect_stdout(quiet), contextlib.redirect_stderr(quiet):
                    status = main(argv)
                check(f"exit status of {' '.join(argv[2:]) or 'a missing generator'}", status, want)
        finally:
            LEG = saved

    outcomes = {
        "-O0": Outcome("-O0", Step([], 0, 0.1, "", "", False), Step([], 0, 0.1, "checksum = AA\n", "", False), "AA", None, []),
        "-O": Outcome("-O", Step([], 0, 0.1, "", "", False), Step([], 0, 0.1, "checksum = BB\n", "", False), "BB", None, []),
    }
    verdicts = [f.verdict for f in classify(1, "x86_64", outcomes, "AA", Path("case.c"), 10)]
    check("a wrong checksum is one finding", verdicts, ["checksum-mismatch"])
    outcomes["-O"] = Outcome(
        "-O",
        Step([], None, 60.0, "", "", True),
        None,
        None,
        "compile timed out",
        [],
    )
    verdicts = [f.verdict for f in classify(1, "x86_64", outcomes, "AA", Path("case.c"), 10)]
    check("a compile timeout is a finding", verdicts, ["compile-timeout"])
    outcomes["-O"] = Outcome(
        "-O",
        Step([], 101, 0.1, "", "case.c:7: error: x [B2020] [syntax]", False),
        None,
        None,
        "compile failed",
        [],
    )
    findings = classify(1, "x86_64", outcomes, "AA", Path("case.c"), 10)
    check("a rejected program is a finding", [f.verdict for f in findings], ["compile-error"])
    full = "badc: error: failed to write case-badc-O: Disk quota exceeded (os error 122)"
    check("a full scratch is not the compiler's", storage_full(Step([], 1, 0.1, "", full, False)), True)
    check("a diagnostic is the compiler's", storage_full(outcomes["-O"].compile_step), False)
    check("its signature names the diagnostic", "B2020" in findings[0].human, True)
    check("its detail quotes the diagnostic", "error: x" in findings[0].detail, True)
    ice = "badc: error: internal compiler error: ELF: data fixup: low-12 offset 0x2b not aligned to load/store size 8 [B9001] [internal-error]"
    other = "case.c:3: error: internal compiler error: unexpected token [B9001] [internal-error]"
    signatures = []
    for said in (ice, ice.replace("0x2b", "0x4"), other):
        outcomes["-O"] = Outcome(
            "-O", Step([], 101, 0.1, "", said, False), None, None, "compile failed", []
        )
        found = classify(1, "x86_64", outcomes, "AA", Path("case.c"), 10)[0]
        found.evidence = said
        signatures.append((found.key, signature_regex(found)))
    check("an internal error's signature keeps its message shape", signatures[0][0], signatures[1][0])
    check("another internal error is another signature", signatures[0][0] != signatures[2][0], True)
    check("a reduction keeps the internal error's message", bool(re.search(signatures[0][1], ice.replace("0x2b", "0x10"))), True)
    check("a reduction does not take another internal error", bool(re.search(signatures[0][1], other)), False)
    outcomes["-O"] = Outcome(
        "-O",
        Step([], 0, 0.1, "", "", False),
        Step([], -11, 0.1, "", "", False),
        None,
        None,
        [],
    )
    check(
        "a signal is a finding",
        [f.verdict for f in classify(1, "x86_64", outcomes, "AA", Path("case.c"), 10)],
        ["run-signal"],
    )

    failures.extend(generator_stays_out_of_the_tree())

    for failure in failures:
        print(f"FAIL {failure}")
    print(f"csmith_fuzz self-test: {'FAILED' if failures else 'ok'}")
    return 1 if failures else 0


def writes_platform_info(csmith: Csmith) -> bool:
    with tempfile.TemporaryDirectory() as scratch:
        subprocess.run([str(csmith.binary), "--version"], capture_output=True, cwd=scratch)
        return (Path(scratch) / "platform.info").is_file()


def generator_stays_out_of_the_tree() -> list[str]:
    """csmith 2.3.0 writes `platform.info` into its working directory.

    Every invocation does it, `--version` and `--help` included, so the check
    covers discovery as well as generation: both run from the repository root
    here, and neither may leave that file in the tree. csmith 2.4.0 writes
    none, and then only the tree's side of the check applies.
    """
    stray = REPO_ROOT / "platform.info"
    before = stray.exists()
    problems: list[str] = []
    here = os.getcwd()
    try:
        os.chdir(REPO_ROOT)
        csmith = find_csmith(None, None)
        if stray.exists() and not before:
            problems.append(f"finding the generator left {stray} in the repository")
            stray.unlink()
    finally:
        os.chdir(here)
    if csmith is None:
        print("csmith absent: the generator checks need it, skipping that part")
        return problems
    with tempfile.TemporaryDirectory() as tmp:
        workdir = Path(tmp)
        limits = Limits(generate=30.0, compile=60.0, run=20.0, reference_run=2.0)
        step = generate(csmith, 1, workdir, limits)
        if not step.ok:
            problems.append(f"generation failed: {step.stderr.strip()[:200]}")
        if not (workdir / "case.c").is_file():
            problems.append("the generated source is not in the scratch directory")
        if stray.exists() and not before:
            problems.append(f"the generator left {stray} in the repository")
        if not (workdir / "platform.info").is_file() and writes_platform_info(csmith):
            problems.append("platform.info did not land in the scratch directory")
    if Path(tmp).exists():
        problems.append("the scratch directory outlived the run")
    return problems


# --------------------------------------------------------------------------


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--minutes", type=float, default=5.0, help="fuzzing budget")
    parser.add_argument("--cases", type=int, default=0, help="case cap, 0 for none")
    parser.add_argument("--jobs", type=int, default=0, help="cases in flight")
    parser.add_argument("--seed", type=int, default=0, help="seed the seed stream")
    parser.add_argument(
        "--case",
        type=int,
        action="append",
        default=[],
        help="run this csmith seed and stop; repeatable",
    )
    parser.add_argument("--badc", help="path to the compiler under test")
    parser.add_argument("--csmith", help="path to the generator")
    parser.add_argument("--csmith-include", help="directory holding csmith.h")
    parser.add_argument("--reference", help="reference compiler, or 'none'")
    parser.add_argument("--repo", help="owner/name for gh")
    parser.add_argument("--publish", action="store_true", help="file what was found")
    parser.add_argument("--report", help="write the run's JSON report here")
    parser.add_argument("--summary", help="write the job summary here")
    parser.add_argument("--out-dir", help="keep the offending sources here")
    parser.add_argument("--keep", action="store_true", help="keep the scratch tree")
    parser.add_argument("--fail-on-findings", action="store_true")
    parser.add_argument(
        "--skip-without-csmith",
        action="store_true",
        help="exit 0 when csmith or its headers are missing (default: exit 2)",
    )
    parser.add_argument("--compile-timeout", type=float, default=60.0)
    parser.add_argument("--run-timeout", type=float, default=10.0)
    # Over 120 bounded programs on an aarch64 host, every one that terminates
    # under `clang -O0` runs in under 5 ms and 12.5% do not terminate at all. A
    # one second cap clears the slowest measured case by 200x and is what the
    # budget spends on each non-terminating program.
    parser.add_argument("--reference-run-timeout", type=float, default=1.0)
    parser.add_argument("--generate-timeout", type=float, default=30.0)
    parser.add_argument(
        "--reduce-minutes",
        type=float,
        default=0.0,
        help="budget for reducing the findings the week's issue lacks (0: off)",
    )
    parser.add_argument(
        "--reducer",
        default="auto",
        help="cvise, creduce, c_reduce or none (default: the first on PATH)",
    )
    parser.add_argument(
        "--leg",
        choices=sorted(LEGS),
        default="default",
        help="what the run varies (LEGS); its findings file apart",
    )
    parser.add_argument(
        "--target",
        default="",
        help="the target badc builds for, such as wasm32-wasi; a Wasm module runs under node's WASI",
    )
    parser.add_argument("--self-test", action="store_true")
    return parser.parse_args(argv)


def headers_problem(badc: Path, csmith: Csmith, work: Path) -> str | None:
    """Why `#include "csmith.h"` does not preprocess under the run's include
    directory, or None. A header missing there would fail every case at the
    reference's compile, which skips the case, and the run would be empty."""
    probe = work / "csmith-probe.c"
    probe.write_text('#include "csmith.h"\n', encoding="utf-8")
    target_flags = [f"--target={TARGET}"] if TARGET else []
    done = subprocess.run(
        [str(badc), *target_flags, "-E", "-I", str(csmith.include), str(probe)],
        capture_output=True,
        text=True,
        cwd=work,
    )
    if done.returncode == 0:
        return None
    tail = (done.stderr or done.stdout).strip().splitlines()[-3:]
    return f"csmith.h does not preprocess with -I {csmith.include}: {' | '.join(tail)}"


def generator_lacks(csmith: Csmith, flags: tuple[str, ...]) -> list[str]:
    """The options among `flags` the generator's help does not list: an
    option csmith does not know fails every generation, and the run would
    report nothing for it."""
    with tempfile.TemporaryDirectory() as scratch:
        text = subprocess.run(
            [str(csmith.binary), "--help"], capture_output=True, text=True, cwd=scratch
        ).stdout
    return [f for f in flags if f not in text]


def output_problem(paths: list[str | None]) -> str | None:
    """Create the directories of the files a run writes when it ends, so
    that a run cannot spend its budget and then fail to record it; why one
    cannot be created, or None."""
    for path in filter(None, paths):
        try:
            Path(path).parent.mkdir(parents=True, exist_ok=True)
        except OSError as error:
            return f"cannot create the directory of {path}: {error}"
    return None


def setup_wasm_ref(badc: Path, reference: Reference | None, root: Path) -> tuple[Path, Path] | None:
    """badc's installed WASI headers and badc, when TARGET is WebAssembly and
    the reference builds objects for it; otherwise None."""
    if not TARGET.startswith("wasm") or reference is None:
        return None
    hdr_root = root / "wasi-headers"
    inst = subprocess.run([str(badc), "--install", str(hdr_root)], capture_output=True, text=True)
    if inst.returncode != 0:
        return None
    inc = hdr_root / "include"
    probe_c = root / "wasm-ref-probe.c"
    probe_o = root / "wasm-ref-probe.o"
    probe_c.write_text("#include <stdio.h>\nint main(int argc, char **argv) { (void)argv; return argc - 1; }\n", encoding="utf-8")
    chk = subprocess.run(
        [str(reference.binary), f"--target={TARGET}", "-O0", "-w", "-isystem", str(inc), "-c", str(probe_c), "-o", str(probe_o)],
        capture_output=True,
        text=True,
    )
    if chk.returncode != 0 or not probe_o.is_file():
        return None
    return (inc, badc)


def main(argv: list[str] | None = None) -> int:
    global LEG, KEEP, TARGET, WASM_REF
    args = parse_args(argv)
    if args.self_test:
        return self_test()
    LEG = LEGS[args.leg]
    KEEP = args.keep
    TARGET = args.target
    if TARGET.startswith("wasm") and shutil.which("node") is None:
        print("error: node not found; required for --target=wasm*", file=sys.stderr)
        return 2
    if TARGET.startswith("wasm64") and not node_runs_wasm64():
        print("error: node rejects 64-bit memories or tables; required for --target=wasm64*",
              file=sys.stderr)
        return 2
    problem = output_problem([args.report, args.summary])
    if problem:
        print(f"error: {problem}", file=sys.stderr)
        return 2

    csmith = find_csmith(args.csmith, args.csmith_include)
    if csmith is None:
        # A run whose acceptance is "no findings" passes when it ran nothing,
        # so a missing generator fails it unless the caller asked to skip.
        message = missing_csmith(args.csmith, args.csmith_include)
        if args.skip_without_csmith:
            print(f"{message}: skipping (--skip-without-csmith)")
            return 0
        print(f"error: {message}", file=sys.stderr)
        return 2
    lacking = generator_lacks(csmith, LEG.csmith_flags)
    if lacking:
        print(
            f"error: {csmith.version} has no {' '.join(lacking)}, which leg"
            f" {args.leg} generates with",
            file=sys.stderr,
        )
        return 2
    badc = find_badc(args.badc)
    if badc is None:
        print("error: badc not found; build it or pass --badc", file=sys.stderr)
        return 2
    reference = None if args.reference == "none" else find_reference(args.reference)

    day = dt.datetime.now(dt.timezone.utc).date()
    target_flags = [f"--target={TARGET}"] if TARGET else []
    run = Run(
        arch=TARGET or host_arch(),
        started=dt.datetime.now(dt.timezone.utc),
        csmith=csmith.version,
        badc=" ".join(
            [
                *(f"{k}={v}" for k, v in LEG.badc_env),
                tool_version(badc),
                *BADC_FLAGS,
                *LEG.badc_flags,
                *target_flags,
            ]
        ),
        reference=(
            f"{reference.version} at {REFERENCE_GATE}"
            if reference
            else "none (badc -O0 vs -O only)"
        ),
        reference_name=reference.name if reference else "",
        bounds=" ".join([*GENERATION_BOUNDS, *LEG.csmith_flags]),
        leg=LEG,
    )
    limits = Limits(
        generate=args.generate_timeout,
        compile=args.compile_timeout,
        run=args.run_timeout,
        reference_run=args.reference_run_timeout,
    )
    jobs = args.jobs or min(4, os.cpu_count() or 1)
    rng = random.Random(args.seed) if args.seed else random.SystemRandom()

    root = Path(tempfile.mkdtemp(prefix="badc-csmith-"))
    try:
        WASM_REF = setup_wasm_ref(badc, reference, root)
        csmith = private_headers(csmith, root / "csmith-include")
        problem = headers_problem(badc, csmith, root)
        if problem:
            print(f"error: {problem}", file=sys.stderr)
            return 2
        copied = f", copied from {csmith.copied_from}" if csmith.copied_from else ""
        print(f"{run.csmith}, headers {csmith.include}{copied}")
        print(f"badc: {badc} ({run.badc})")
        print(f"reference: {run.reference}")
        budget = f"{len(args.case)} named seed(s)" if args.case else f"{args.minutes} min"
        print(f"{budget}, {jobs} cases in flight, arch {run.arch}, leg {args.leg}")
        fuzz(
            run,
            root,
            csmith,
            badc,
            reference,
            limits,
            args.minutes,
            args.cases,
            jobs,
            rng,
            args.case or None,
        )
        cases = Path(args.out_dir) if args.out_dir else root / "store"
        repo = detect_repo(args.repo)
        gh = Gh(repo, args.publish)
        filed = 0
        reducer = find_reducer(args.reducer) if args.reduce_minutes > 0 else None
        if run.findings and reducer is not None:
            number = open_weekly_issue(gh, weekly_title(day))
            already = issue_signatures(gh, number) if number is not None else set()
            fresh = [f for f in run.findings if f.key not in already]
            reduce_findings(
                fresh, reducer, badc, reference, csmith.include, limits, args.reduce_minutes, jobs
            )
        if run.findings:
            if not gh.available and args.publish:
                print("error: gh not found; cannot file findings", file=sys.stderr)
                return 2
            try:
                filed = publish(run, gh, day, run_location(), csmith, cases)
            except RuntimeError as error:
                # The findings are in the summary and the report either way;
                # what failed is the filing, and it has to be visible.
                print(f"error: {error}", file=sys.stderr)
                print(summary_markdown(run, "not filed"))
                return 2
        mode = "filed" if args.publish else "dry run"
        summary = summary_markdown(run, f"{mode}, {filed} new signature(s)")
        print(summary)
        step_summary = args.summary or os.environ.get("GITHUB_STEP_SUMMARY")
        if step_summary:
            with open(step_summary, "a", encoding="utf-8") as handle:
                handle.write(summary)
        if args.report:
            Path(args.report).write_text(report_json(run, day, repo), encoding="utf-8")
    finally:
        if args.keep:
            print(f"scratch tree kept at {root}")
        else:
            shutil.rmtree(root, ignore_errors=True)
    return 1 if (args.fail_on_findings and run.findings) else 0


if __name__ == "__main__":
    sys.exit(main())
