#!/usr/bin/env python3
"""Run gcc's gm2 testsuite and libraries and ACK's Modula-2 library and
programs through badc's Modula-2 front end, and fail on a count below its floor.

`setup.py` fetches the sources into `demos/modula2/src/`. The badc used is
`$BADC`, else `target/release/badc`; it needs the `modula2` feature. Without
the sources or the feature the smoke prints a skip and exits 0.

Each check counts the files that do what the suite expects of them:

  lib     a library implementation module compiles with `-c`, its
          definition modules found through `-I`;
  syntax  a program the suite expects to compile passes `-fsyntax-only`;
  refuse  a program the suite expects to be rejected is refused;
  run     a program the suite expects to run exits 0 under `--jit` within
          `TIMEOUT` seconds, stdin closed.

Every count is printed as passed/total beside its floor, the count measured
when the floor was set; a count below its floor fails the smoke.

    python3 demos/modula2/setup.py && python3 demos/modula2/smoke.py [-j N] [-v]
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
SRC = HERE / "src"
GM2 = SRC / "gm2" / "gcc"
ACK = SRC / "ack"
TIMEOUT = 30

# (name, kind, dialect, directory, extra -I directories, floor)
CHECKS = (
    ("gm2-libs-iso", "lib", "iso", "m2/gm2-libs-iso", ("m2/gm2-libs",), 19),
    ("gm2-libs-iso gm2", "lib", "gm2-iso", "m2/gm2-libs-iso", ("m2/gm2-libs",), 28),
    ("gm2-libs", "lib", "pim", "m2/gm2-libs", (), 19),
    ("gm2-libs gm2", "lib", "gm2-pim", "m2/gm2-libs", (), 19),
    ("pim/pass", "syntax", "gm2-pim", "testsuite/gm2/pim/pass", (), 448),
    ("iso/pass", "syntax", "gm2-iso", "testsuite/gm2/iso/pass", (), 56),
    ("cse/pass", "syntax", "gm2-pim", "testsuite/gm2/cse/pass", (), 50),
    ("dynamic/pass", "syntax", "gm2-pim", "testsuite/gm2/dynamic/pass", (), 87),
    ("extensions/pass", "syntax", "gm2-pim", "testsuite/gm2/extensions/pass", (), 6),
    ("complex/pass", "syntax", "gm2-iso", "testsuite/gm2/complex/pass", (), 15),
    ("pim/fail", "refuse", "gm2-pim", "testsuite/gm2/pim/fail", (), 76),
    ("iso/fail", "refuse", "gm2-iso", "testsuite/gm2/iso/fail", (), 33),
    ("pim/run/pass", "run", "gm2-pim", "testsuite/gm2/pim/run/pass", (), 101),
    ("iso/run/pass", "run", "gm2-iso", "testsuite/gm2/iso/run/pass", (), 54),
    ("isolib/run/pass", "run", "gm2-iso", "testsuite/gm2/isolib/run/pass", (), 25),
    ("sets/run/pass", "run", "gm2-iso", "testsuite/gm2/sets/run/pass", (), 34),
    ("complex/run/pass", "run", "gm2-iso", "testsuite/gm2/complex/run/pass", (), 3),
    ("extensions/run/pass", "run", "gm2-pim", "testsuite/gm2/extensions/run/pass", (), 16),
    ("run/pass", "run", "gm2-pim", "testsuite/gm2/run/pass", (), 18),
    ("ack libm2", "lib", "pim", "@ack/lang/m2/libm2", (), 5),
    ("ack programs", "syntax", "pim", "@ack/lang/m2/test", (), 5),
)


def root_of(rel: str) -> Path:
    return ACK / rel[len("@ack/"):] if rel.startswith("@ack/") else GM2 / rel


def badc_path() -> Path:
    env = os.environ.get("BADC")
    if env:
        return Path(env)
    exe = ".exe" if os.name == "nt" else ""
    return REPO / "target" / "release" / f"badc{exe}"


def has_modula2(badc: Path, tmp: Path) -> bool:
    probe = tmp / "Probe.mod"
    probe.write_text("MODULE Probe; END Probe.\n")
    r = subprocess.run([str(badc), "-fsyntax-only", str(probe)], capture_output=True)
    return r.returncode == 0


def one(badc: Path, kind: str, dialect: str, path: Path, includes: list[Path], tmp: Path) -> bool:
    cmd = [str(badc), f"--m2-dialect={dialect}"]
    for d in [path.parent, *includes]:
        cmd += ["-I", str(d)]
    if kind == "lib":
        cmd += ["-c", str(path), "-o", str(tmp / f"{path.stem}-{os.getpid()}-{id(path)}.o")]
    elif kind == "run":
        cmd += ["--jit", str(path)]
    else:
        cmd += ["-fsyntax-only", str(path)]
    # A program runs in a directory of its own: several write a data file of
    # the same name, and the pool runs them at once.
    cwd = Path(tempfile.mkdtemp(dir=tmp)) if kind == "run" else tmp
    try:
        r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True,
                           timeout=TIMEOUT, cwd=cwd)
    except subprocess.TimeoutExpired:
        return False
    return (r.returncode != 0) if kind == "refuse" else (r.returncode == 0)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("-j", "--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("-v", "--verbose", action="store_true", help="name each file that misses")
    args = ap.parse_args()
    badc = badc_path()
    if not GM2.is_dir() or not ACK.is_dir():
        print("modula2 smoke skipped: run demos/modula2/setup.py for the sources")
        return 0
    if not badc.is_file():
        print(f"modula2 smoke skipped: no badc at {badc}")
        return 0
    start = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="badc-m2-smoke-") as t:
        tmp = Path(t)
        if not has_modula2(badc, tmp):
            print("modula2 smoke skipped: badc has no `modula2` feature")
            return 0
        below = []
        with cf.ThreadPoolExecutor(max_workers=args.jobs) as pool:
            for name, kind, dialect, rel, incs, floor in CHECKS:
                files = sorted(root_of(rel).glob("*.mod"))
                if kind != "lib":
                    files = sorted(root_of(rel).rglob("*.mod"))
                includes = [root_of(i) for i in incs]
                results = list(pool.map(
                    lambda f: one(badc, kind, dialect, f, includes, tmp), files))
                passed = sum(results)
                mark = "ok" if passed >= floor else "BELOW FLOOR"
                print(f"{name:22} {kind:6} {dialect:8} {passed:4}/{len(files):<4} floor {floor:4}  {mark}")
                if args.verbose:
                    for f, ok in zip(files, results):
                        if not ok:
                            print(f"    miss {f.relative_to(SRC)}")
                if passed < floor:
                    below.append(name)
    took = time.monotonic() - start
    if below:
        print(f"modula2 smoke FAILED ({took:.1f}s): below floor: {', '.join(below)}")
        return 1
    print(f"modula2 smoke OK ({took:.1f}s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
