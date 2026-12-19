#!/usr/bin/env python3
"""Compile and run the upstream unit test suites of pure-Zig libraries with badc.

Each suite runs from its checkout's root, where `zig build test` runs it,
optimized and in ReleaseSafe: the suites are written for the safe modes
`zig build test` builds, and some read bytes that only those modes define.
The pinned sources are fetched and unpacked by setup.py's `install`; the
badc binary is `--badc`, else `$BADC`, else the repository's build.
"""

from __future__ import annotations

import argparse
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


@dataclass(frozen=True)
class LibSpec:
    name: str
    entry: str
    min_passed: int
    expected_total: int
    require_zero_rc: bool = True
    needs_zmath_options: bool = False
    check_interp_all_pass: bool = False


LIBRARIES: list[LibSpec] = [
    LibSpec("uuid-zig", "uuid-zig/src/main.zig", 18, 18),
    LibSpec("zig-toml", "zig-toml/src/root.zig", 81, 81),
    LibSpec("zig-string", "zig-string/zig-string-tests.zig", 10, 10),
    LibSpec("zmath", "zmath/src/root.zig", 78, 78, needs_zmath_options=True),
    LibSpec("mvzr", "mvzr/src/mvzr.zig", 31, 31),
    LibSpec("zig-args", "zig-args/args.zig", 15, 15),
    LibSpec("zig-clap", "zig-clap/clap.zig", 27, 27),
    # TODO(#2464): the bundled std.math calls the C library; the two
    # extractEulerAngles tests expect the exact values of Zig's own std.math,
    # which neither macOS's nor glibc's libm gives. All 70 pass under --interp.
    LibSpec("zalgebra", "zalgebra/src/main.zig", 68, 70, require_zero_rc=False, check_interp_all_pass=True),
]

SUMMARY_RE = re.compile(r"zig tests:\s+(\d+)/(\d+)\s+passed")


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
    verbose: bool,
) -> tuple[bool, str]:
    src = SRC_ROOT / spec.entry
    lib_root = SRC_ROOT / spec.entry.split("/")[0]
    if not src.is_file():
        return False, f"{spec.name}: missing {src} (run demos/zig/setup.py first)"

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
        return False, f"{spec.name}: compile timed out after {compile_timeout}s"

    ct = time.monotonic() - t0
    if comp.returncode != 0:
        first_err = "\n".join(comp.stderr.splitlines()[:12])
        return False, f"{spec.name}: compile failed ({ct:.2f}s):\n{first_err}"

    t1 = time.monotonic()
    try:
        run = subprocess.run(
            [str(out_bin)], cwd=lib_root, capture_output=True, text=True, timeout=run_timeout
        )
    except subprocess.TimeoutExpired:
        return False, f"{spec.name}: test binary timed out after {run_timeout}s"
    rt = time.monotonic() - t1

    m = SUMMARY_RE.search(run.stdout)
    if not m:
        return False, f"{spec.name}: missing test summary (rc={run.returncode}):\n{run.stdout[:500]}"
    passed, total = int(m.group(1)), int(m.group(2))
    if verbose:
        print(f"  {spec.name}: {passed}/{total} passed (compile {ct:.2f}s, run {rt:.2f}s, rc={run.returncode})")

    if total < spec.expected_total or passed < spec.min_passed:
        return (
            False,
            f"{spec.name}: passed {passed}/{total}, below floor {spec.min_passed}/{spec.expected_total}",
        )
    if spec.require_zero_rc and run.returncode != 0:
        return False, f"{spec.name}: expected rc=0, got rc={run.returncode}"

    if spec.check_interp_all_pass:
        try:
            vm = subprocess.run(
                [str(badc), "--zig-test", "--interp", *extra, str(src)],
                cwd=lib_root,
                capture_output=True,
                text=True,
                timeout=compile_timeout,
            )
        except subprocess.TimeoutExpired:
            return False, f"{spec.name}: --interp timed out after {compile_timeout}s"
        vm_m = SUMMARY_RE.search(vm.stdout)
        if not vm_m or vm.returncode != 0 or int(vm_m.group(1)) < spec.expected_total:
            return False, f"{spec.name}: --interp expected {spec.expected_total}/{spec.expected_total}, got rc={vm.returncode} {vm.stdout[-200:]}"

    return True, f"{spec.name}: {passed}/{total} passed (compile {ct:.2f}s, run {rt:.2f}s)"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--badc", help="Path to badc binary built with --features \"full zig\"")
    ap.add_argument("--filter", help="Run only libraries whose name contains this substring")
    ap.add_argument("--compile-timeout", type=int, default=45)
    ap.add_argument("--run-timeout", type=int, default=15)
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args(argv)

    badc = find_badc(args.badc)
    selected = [s for s in LIBRARIES if not args.filter or args.filter in s.name]
    if not selected:
        print(f"no libraries matched filter {args.filter!r}", file=sys.stderr)
        return 1

    pins = {p.name: p for p in zig_setup.LIBRARIES}
    SRC_ROOT.mkdir(parents=True, exist_ok=True)
    for spec in selected:
        zig_setup.install(pins[spec.name], SRC_ROOT / spec.name, print if args.verbose else lambda _m: None)

    ok_all = True
    failed: list[str] = []
    total_passed = 0
    total_tests = 0
    with tempfile.TemporaryDirectory(prefix="badc-zig-smoke-") as td:
        work = Path(td)
        zmath_opts = work / "zmath_options.zig"
        zmath_opts.write_text("pub const enable_cross_platform_determinism = true;\n", encoding="utf-8")

        for spec in selected:
            ok, msg = run_lib(
                badc,
                spec,
                work,
                zmath_opts,
                args.compile_timeout,
                args.run_timeout,
                args.verbose,
            )
            tag = "PASS" if ok else "FAIL"
            print(f"[{tag}] {msg}")
            m = re.search(r"(\d+)/(\d+) passed", msg)
            if m:
                total_passed += int(m.group(1))
                total_tests += int(m.group(2))
            if not ok:
                ok_all = False
                failed.append(spec.name)

    print(f"zig demo summary: {total_passed}/{total_tests} tests passed across {len(selected)} libraries")
    if failed:
        print(f"zig demo summary: failed: {', '.join(failed)}")
    return 0 if ok_all else 1


if __name__ == "__main__":
    raise SystemExit(main())
