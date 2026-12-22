#!/usr/bin/env python3
"""Run gcc's gm2 testsuite and libraries and ACK's Modula-2 library and
programs through badc's Modula-2 front end, and compare each file's verdict
with the files `expected/<host>.txt` lists.

The smoke first runs `setup.py`, which fetches the pinned sources into
`demos/modula2/src/` once per tree. The badc used is `$BADC`, else
`target/release/badc`; it needs the `modula2` feature. A failed fetch, or a
missing badc or feature, fails the smoke.

Each check counts the files that do what the suite expects of them:

  lib     a library implementation module compiles with `-c`, its
          definition modules found through `-I`;
  syntax  a program the suite expects to compile passes `-fsyntax-only`;
  refuse  a program the suite expects to be rejected is refused under
          `-Werror`;
  run     a program the suite expects to run exits 0 under `--jit` within
          `TIMEOUT` seconds, stdin closed, in a directory holding the data
          files its directory's `.exp` copies, and linked with the C files
          the `.exp` compiles.

A file's key is its check's name and its path under the check's directory.
A listed file that misses fails the smoke; a file that does and is not
listed is reported as newly passing; a host with no list fails the smoke.
`--record` writes the host's list from the run (`demos/_expected.py`).

    python3 demos/modula2/smoke.py [-j N] [-v] [--record]
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
import setup as m2_setup  # noqa: E402  demos/modula2/setup.py, beside this script

sys.path.insert(0, str(HERE.parent))
import _expected  # noqa: E402

REPO = HERE.parents[1]
SRC = HERE / "src"
GM2 = SRC / "gm2" / "gcc"
ACK = SRC / "ack"
TIMEOUT = 30

# (name, kind, dialect, directory, extra -I directories)
CHECKS = (
    ("gm2-libs-iso", "lib", "iso", "m2/gm2-libs-iso", ("m2/gm2-libs",)),
    ("gm2-libs-iso@gm2", "lib", "gm2-iso", "m2/gm2-libs-iso", ("m2/gm2-libs",)),
    ("gm2-libs", "lib", "pim", "m2/gm2-libs", ()),
    ("gm2-libs@gm2", "lib", "gm2-pim", "m2/gm2-libs", ()),
    ("pim/pass", "syntax", "gm2-pim", "testsuite/gm2/pim/pass", ()),
    ("iso/pass", "syntax", "gm2-iso", "testsuite/gm2/iso/pass", ()),
    ("cse/pass", "syntax", "gm2-pim", "testsuite/gm2/cse/pass", ()),
    ("dynamic/pass", "syntax", "gm2-pim", "testsuite/gm2/dynamic/pass", ()),
    ("extensions/pass", "syntax", "gm2-pim", "testsuite/gm2/extensions/pass", ()),
    ("complex/pass", "syntax", "gm2-iso", "testsuite/gm2/complex/pass", ()),
    ("pim/fail", "refuse", "gm2-pim", "testsuite/gm2/pim/fail", ()),
    ("iso/fail", "refuse", "gm2-iso", "testsuite/gm2/iso/fail", ()),
    ("pim/run/pass", "run", "gm2-pim", "testsuite/gm2/pim/run/pass", ()),
    ("iso/run/pass", "run", "gm2-iso", "testsuite/gm2/iso/run/pass", ()),
    ("isolib/run/pass", "run", "gm2-iso", "testsuite/gm2/isolib/run/pass", ()),
    ("sets/run/pass", "run", "gm2-iso", "testsuite/gm2/sets/run/pass", ()),
    ("complex/run/pass", "run", "gm2-iso", "testsuite/gm2/complex/run/pass", ()),
    ("extensions/run/pass", "run", "gm2-pim", "testsuite/gm2/extensions/run/pass", ()),
    ("run/pass", "run", "gm2-pim", "testsuite/gm2/run/pass", ()),
    ("ack/libm2", "lib", "pim", "@ack/lang/m2/libm2", ()),
    ("ack/test", "syntax", "pim", "@ack/lang/m2/test", ()),
)

# Keys not run, with the reason.
SKIP = {
    # TODO(#3165): settle the out-of-range IN rule against the texts.
    "iso/run/pass testsystem.mod": "its printer scans a SET OF [0..1023] past the last "
    "element, about 4e9 iterations under the documented out-of-range IN",
}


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


def exp_inputs(root: Path) -> tuple[list[Path], list[Path]]:
    """The data files the `.exp` scripts in `root` copy to the working
    directory and the C files they compile to link with each program."""
    data: list[Path] = []
    c_files: list[Path] = []
    for exp in sorted(root.glob("*.exp")):
        text = exp.read_text(errors="replace")
        data += [root / n for n in re.findall(r"exec cp \$srcdir/\$subdir/(\S+) \.", text)]
        c_files += [root / n for n in re.findall(r"target_compile \$srcdir/\$subdir/(\S+\.c)\s", text)]
    return data, c_files


def c_objects(badc: Path, c_files: list[Path], tmp: Path) -> list[Path]:
    """`c_files` compiled by badc; a file that fails is reported and left out."""
    objects = []
    for c in c_files:
        obj = tmp / f"{c.parent.name}-{c.stem}.o"
        r = subprocess.run([str(badc), "-c", str(c), "-o", str(obj)], capture_output=True)
        if r.returncode == 0:
            objects.append(obj)
        else:
            print(f"    C helper {c.relative_to(SRC)} does not compile (exit {r.returncode})")
    return objects


# A refuse check that only -Werror's raised warning refuses.
WERROR_ONLY = "refused only under -Werror"


def one(badc: Path, kind: str, dialect: str, path: Path, includes: list[Path],
        tmp: Path, data: list[Path], objects: list[Path]) -> tuple[bool, float, str]:
    """Whether `path` does what its suite expects, the time it took, and why not."""
    cmd = [str(badc), f"--m2-dialect={dialect}"]
    for d in [path.parent, *includes]:
        cmd += ["-I", str(d)]
    if kind == "lib":
        cmd += ["-c", str(path), "-o", str(tmp / f"{path.stem}-{os.getpid()}-{id(path)}.o")]
    elif kind == "run":
        cmd += ["--jit", str(path), *map(str, objects)]
    elif kind == "refuse":
        # gm2 16 compiles the fail tests storing a constant outside a subrange
        # with a warning and refuses them only under -Werror.
        cmd += ["-Werror", "-fsyntax-only", str(path)]
    else:
        cmd += ["-fsyntax-only", str(path)]
    # A program runs in a directory of its own: several write a data file of
    # the same name, and the pool runs them at once.
    cwd = Path(tempfile.mkdtemp(dir=tmp)) if kind == "run" else tmp
    if kind == "run":
        for f in data:
            shutil.copy(f, cwd)
    start = time.monotonic()
    try:
        r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True,
                           timeout=TIMEOUT, cwd=cwd)
    except subprocess.TimeoutExpired:
        return False, time.monotonic() - start, f"timed out after {TIMEOUT} s"
    took = time.monotonic() - start
    if kind == "refuse":
        if r.returncode != 0 and b"warnings treated as errors" in r.stderr:
            plain = subprocess.run([a for a in cmd if a != "-Werror"], stdin=subprocess.DEVNULL,
                                   capture_output=True, timeout=TIMEOUT, cwd=cwd)
            if plain.returncode == 0:
                return True, took, WERROR_ONLY
        return r.returncode != 0, took, "accepted"
    return r.returncode == 0, took, f"exit {r.returncode}"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("-j", "--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("-v", "--verbose", action="store_true", help="name each file that misses")
    ap.add_argument("--record", action="store_true", help="write the host's list of passing files")
    args = ap.parse_args()
    badc = badc_path()
    if not badc.is_file():
        print(f"modula2 smoke FAILED: no badc at {badc}")
        return 1
    m2_setup.main([])
    start = time.monotonic()
    verdicts = _expected.Verdicts()
    werror_only = []
    with tempfile.TemporaryDirectory(prefix="badc-m2-smoke-") as t:
        tmp = Path(t)
        if not has_modula2(badc, tmp):
            print(f"modula2 smoke FAILED: {badc} has no `modula2` feature")
            return 1
        with cf.ThreadPoolExecutor(max_workers=args.jobs) as pool:
            for name, kind, dialect, rel, incs in CHECKS:
                root = root_of(rel)
                files = sorted(root.glob("*.mod") if kind == "lib" else root.rglob("*.mod"))
                skipped = [f for f in files if f"{name} {f.relative_to(root).as_posix()}" in SKIP]
                files = [f for f in files if f not in skipped]
                if args.verbose:
                    for f in skipped:
                        print(f"    skip {f.relative_to(SRC)} "
                              f"({SKIP[f'{name} {f.relative_to(root).as_posix()}']})")
                includes = [root_of(i) for i in incs]
                data, c_files = exp_inputs(root) if kind == "run" else ([], [])
                objects = c_objects(badc, c_files, tmp)
                results = list(pool.map(
                    lambda f: one(badc, kind, dialect, f, includes, tmp, data, objects), files))
                for f, (ok, took, why) in zip(files, results):
                    key = f"{name} {f.relative_to(root).as_posix()}"
                    verdicts.add(key, ok, took, TIMEOUT, why)
                    if why == WERROR_ONLY:
                        werror_only.append(key)
                    if args.verbose and not ok:
                        print(f"    miss {f.relative_to(SRC)} ({why})")
                passed, total = verdicts.count(f"{name} ")
                print(f"{name:22} {kind:6} {dialect:8} {passed:4}/{total:<4}")
    print(f"modula2 smoke: {len(werror_only)} refuse keys {WERROR_ONLY}"
          f"{': ' if werror_only else ''}{', '.join(werror_only)}")
    ok = _expected.judge("modula2 smoke", HERE, verdicts, args.record)
    took = time.monotonic() - start
    print(f"modula2 smoke {'OK' if ok else 'FAILED'} ({took:.1f}s)")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
