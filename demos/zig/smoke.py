#!/usr/bin/env python3
"""Compile and run the upstream unit test suites of pure-Zig libraries with badc.

Each suite runs from its checkout's root, where `zig build test` runs it,
optimized and in ReleaseSafe: the suites are written for the safe modes
`zig build test` builds, and some read bytes that only those modes define.
The pinned sources are fetched and unpacked by setup.py's `install`; the
badc binary is `--badc`, else `$BADC`, else the repository's build.

Each test's `[PASS]` line is a verdict, keyed `<library> "<test>"`, and
`<library>@interp "<test>"` for a library also run under `--interp`; the key
`<library>` is its test binary building, printing its summary and exiting 0.
They are compared with the keys `expected/<host>.txt` lists
(`demos/_expected.py`): a listed key that does not pass fails the run, an
unlisted one that passes is reported as newly passing, and a host with no
list fails the run. `--record` writes the host's list from the run.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

ZIG_DIR = Path(__file__).resolve().parent
REPO_ROOT = ZIG_DIR.parents[1]
SRC_ROOT = ZIG_DIR / "src"

import setup as zig_setup  # noqa: E402  demos/zig/setup.py, beside this script

sys.path.insert(0, str(ZIG_DIR.parent))
import _expected  # noqa: E402


@dataclass(frozen=True)
class LibSpec:
    name: str
    entry: str
    needs_zmath_options: bool = False
    interp: bool = False


LIBRARIES: list[LibSpec] = [
    LibSpec("uuid-zig", "uuid-zig/src/main.zig"),
    LibSpec("zig-toml", "zig-toml/src/root.zig"),
    LibSpec("zig-string", "zig-string/zig-string-tests.zig"),
    LibSpec("zmath", "zmath/src/root.zig", needs_zmath_options=True),
    LibSpec("mvzr", "mvzr/src/mvzr.zig"),
    LibSpec("zig-args", "zig-args/args.zig"),
    LibSpec("zig-clap", "zig-clap/clap.zig"),
    # TODO(#2464): the bundled std.math calls the C library; the two
    # extractEulerAngles tests expect the exact values of Zig's own std.math,
    # which neither macOS's nor glibc's libm gives. All 70 pass under --interp.
    LibSpec("zalgebra", "zalgebra/src/main.zig", interp=True),
]

SUMMARY_RE = re.compile(r"zig tests:\s+(\d+)/(\d+)\s+passed")
TEST_RE = re.compile(r"^\[(PASS|FAIL|SKIP)\] (.+?)(?: \(error code \d+\))?$", re.MULTILINE)


def add_tests(verdicts: _expected.Verdicts, suite: str, output: str) -> None:
    """One verdict per `[PASS]`, `[FAIL]` or `[SKIP]` line, the test's name
    quoted as a JSON string; a name that repeats is numbered."""
    seen: dict[str, int] = {}
    for status, name in TEST_RE.findall(output.replace("\r\n", "\n")):
        seen[name] = seen.get(name, 0) + 1
        key = f"{suite} {json.dumps(name)}" + (f" #{seen[name]}" if seen[name] > 1 else "")
        verdicts.add(key, status == "PASS", note=status.lower())


def find_badc(explicit: str | None) -> Path:
    if explicit or os.environ.get("BADC"):
        return Path(explicit or os.environ["BADC"]).resolve()
    exe = ".exe" if os.name == "nt" else ""
    for rel in ("target/release/badc", "target/debug/badc"):
        cand = REPO_ROOT / f"{rel}{exe}"
        if cand.is_file():
            return cand
    raise FileNotFoundError(
        "badc binary not found; build with `cargo build --features \"full zig\"` or pass --badc"
    )


def run_lib(
    badc: Path,
    spec: LibSpec,
    work_dir: Path,
    zmath_opts: Path,
    compile_timeout: int,
    run_timeout: int,
    verdicts: _expected.Verdicts,
) -> str:
    """Builds and runs the library's tests into `verdicts`; returns what to print."""
    src = SRC_ROOT / spec.entry
    lib_root = SRC_ROOT / spec.entry.split("/")[0]
    if not src.is_file():
        verdicts.add(spec.name, False, note="missing source")
        return f"{spec.name}: missing {src} (run demos/zig/setup.py first)"

    exe = ".exe" if os.name == "nt" else ""
    out_bin = work_dir / f"test_{spec.name.replace('-', '_')}{exe}"
    extra: list[str] = []
    if spec.needs_zmath_options:
        extra.append(f"--zig-dep=zmath_options={zmath_opts}")

    t0 = time.monotonic()
    try:
        comp = subprocess.run(
            [str(badc), "--zig-test", "-O", "--zig-mode", "release-safe", "--verify-ssa", *extra,
             str(src), "-o", str(out_bin)],
            capture_output=True,
            text=True,
            timeout=compile_timeout,
        )
    except subprocess.TimeoutExpired:
        verdicts.add(spec.name, False, note="compile timed out")
        return f"{spec.name}: compile timed out after {compile_timeout}s"

    ct = time.monotonic() - t0
    verdicts.timed(f"{spec.name} compile", ct, compile_timeout)
    if comp.returncode != 0:
        verdicts.add(spec.name, False, note="compile failed")
        first_err = "\n".join(comp.stderr.splitlines()[:12])
        return f"{spec.name}: compile failed ({ct:.2f}s):\n{first_err}"

    t1 = time.monotonic()
    try:
        run = subprocess.run(
            [str(out_bin)], cwd=lib_root, capture_output=True, encoding="utf-8", errors="replace",
            timeout=run_timeout,
        )
    except subprocess.TimeoutExpired as e:
        partial = e.stdout.decode("utf-8", "replace") if isinstance(e.stdout, bytes) else e.stdout or ""
        add_tests(verdicts, spec.name, partial)
        verdicts.add(spec.name, False, note="timed out")
        return f"{spec.name}: test binary timed out after {run_timeout}s"
    rt = time.monotonic() - t1
    verdicts.timed(f"{spec.name} run", rt, run_timeout)
    add_tests(verdicts, spec.name, run.stdout)
    m = SUMMARY_RE.search(run.stdout)
    verdicts.add(spec.name, bool(m) and run.returncode == 0,
                 note=f"exit {run.returncode}" if m else f"no summary, exit {run.returncode}")
    msg = f"{spec.name}: {m.group(1)}/{m.group(2)} passed" if m else f"{spec.name}: no test summary"
    msg += f" (compile {ct:.2f}s, run {rt:.2f}s, rc={run.returncode})"

    if spec.interp:
        t2 = time.monotonic()
        try:
            vm = subprocess.run(
                [str(badc), "--zig-test", "--interp", *extra, str(src)],
                cwd=lib_root,
                capture_output=True,
                encoding="utf-8",
                errors="replace",
                timeout=compile_timeout,
            )
        except subprocess.TimeoutExpired:
            return msg + f"; --interp timed out after {compile_timeout}s"
        verdicts.timed(f"{spec.name}@interp", time.monotonic() - t2, compile_timeout)
        add_tests(verdicts, f"{spec.name}@interp", vm.stdout)
        vm_m = SUMMARY_RE.search(vm.stdout)
        msg += f"; --interp {vm_m.group(1)}/{vm_m.group(2)} passed" if vm_m else "; --interp: no test summary"
    return msg


def run_behavior(badc: Path, args: argparse.Namespace) -> int:
    """Run Zig's own test runner with the matching upstream standard library."""
    tree = args.behavior.resolve()
    root = tree / "test" / "behavior.zig"
    std = tree / "lib" / "std"
    if not root.is_file() or not (std / "std.zig").is_file():
        print(f"expected test/behavior.zig and lib/std/std.zig in {tree}", file=sys.stderr)
        return 1
    with tempfile.TemporaryDirectory(prefix="badc-zig-behavior-") as td:
        exe = Path(td) / ("behavior.exe" if os.name == "nt" else "behavior")
        cmd = [str(badc), "--zig-test", f"--zig-std={std}", str(root), "-o", str(exe)]
        try:
            if subprocess.run(cmd, timeout=args.compile_timeout).returncode:
                return 1
            run = subprocess.run([str(exe)], cwd=tree, capture_output=True, encoding="utf-8",
                                 errors="replace", timeout=args.run_timeout)
        except subprocess.TimeoutExpired as e:
            print(f"{e.cmd[0]} timed out after {e.timeout}s", file=sys.stderr)
            return 1

    log = run.stderr
    if args.verbose or run.returncode:
        sys.stderr.write(log)
    summary = re.search(r"^(?:All (\d+) tests passed|(\d+) passed; (\d+) skipped; 0 failed)\.$",
                        log, re.MULTILINE)
    if run.returncode or not summary:
        print(f"behavior: test runner failed or no summary (exit {run.returncode})", file=sys.stderr)
        return 1
    passed = int(summary[1] or summary[2])
    skipped = int(summary[3] or 0)
    tests = re.findall(r"^(\d+)/(\d+) (.+?)\.\.\.(OK|SKIP)$", log, re.MULTILINE)
    if (not passed or len(tests) != passed + skipped
            or sum(t[3] == "OK" for t in tests) != passed
            or any(int(i) != n or int(total) != len(tests)
                   for n, (i, total, _, _) in enumerate(tests, 1))):
        print("behavior: missing or inconsistent test results", file=sys.stderr)
        return 1

    files: set[str] = set()
    for _, _, name, status in tests:
        if status == "OK":
            parts = name.split(".")
            if parts[0] == "behavior" and len(parts) >= 2:
                path = root.parent / "behavior" / (parts[1] + ".zig")
                files.add(path.relative_to(root.parent).as_posix() if path.is_file() else root.name)
    if not files:
        print("behavior: no passing tests identified by file", file=sys.stderr)
        return 1
    print(f"behavior: {passed} passed, {skipped} skipped across {len(files)} passing files")
    verdicts = _expected.Verdicts()
    for path in sorted(files):
        verdicts.add(f"behavior {path}", True)
    ok = _expected.judge("zig behavior", ZIG_DIR, verdicts, args.record,
                         scope=lambda key: key.startswith("behavior "))
    return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--badc", help="Path to badc binary built with --features \"full zig\"")
    suites = ap.add_mutually_exclusive_group()
    suites.add_argument("--filter", help="Run only libraries whose name contains this substring")
    suites.add_argument("--behavior", type=Path, metavar="ZIG_TREE",
                        help="Run test/behavior.zig from the Zig 0.17.1 source tree")
    ap.add_argument("--compile-timeout", type=int, default=45)
    ap.add_argument("--run-timeout", type=int, default=15)
    ap.add_argument("-v", "--verbose", action="store_true")
    ap.add_argument("--record", action="store_true", help="write the host's list of passing tests")
    args = ap.parse_args(argv)

    badc = find_badc(args.badc)
    if args.behavior:
        return run_behavior(badc, args)
    selected = [s for s in LIBRARIES if not args.filter or args.filter in s.name]
    if not selected:
        print(f"no libraries matched filter {args.filter!r}", file=sys.stderr)
        return 1

    pins = {p.name: p for p in zig_setup.LIBRARIES}
    SRC_ROOT.mkdir(parents=True, exist_ok=True)
    for spec in selected:
        zig_setup.install(pins[spec.name], SRC_ROOT / spec.name, print if args.verbose else lambda _m: None)

    verdicts = _expected.Verdicts()
    with tempfile.TemporaryDirectory(prefix="badc-zig-smoke-") as td:
        work = Path(td)
        zmath_opts = work / "zmath_options.zig"
        zmath_opts.write_text("pub const enable_cross_platform_determinism = true;\n", encoding="utf-8")
        for spec in selected:
            print(run_lib(badc, spec, work, zmath_opts, args.compile_timeout, args.run_timeout, verdicts))

    names = {s.name for s in selected}
    passed = sum(ok for k, ok in verdicts.passed.items() if " " in k and "@" not in k.split(" ")[0])
    total = sum(1 for k in verdicts.passed if " " in k and "@" not in k.split(" ")[0])
    print(f"zig demo summary: {passed}/{total} tests passed across {len(selected)} libraries")
    ok = _expected.judge("zig demo", ZIG_DIR, verdicts, args.record,
                         scope=lambda k: k.split(" ")[0].split("@")[0] in names)
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
