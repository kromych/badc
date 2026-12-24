#!/usr/bin/env python3
"""Check that the backend's thread count does not change its output.

The backend runs per-function work on the threads `--backend-threads`
lends it, and each result goes to its function's index, so the object a
unit lowers to is the same for every thread count. This compiles the
QuickJS units `demos/quickjs/setup.py` fetches for every target at `-O0`
and `-O`, on one thread and on `--threads`, and fails on the first unit
whose two objects differ.

usage: thread_parity.py [--badc PATH] [--threads N] [--targets T,...]
"""

import argparse
import subprocess
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
QJS = REPO_ROOT / "demos" / "quickjs"
UNITS = (
    "quickjs.c",
    "quickjs-libc.c",
    "cutils.c",
    "libregexp.c",
    "libunicode.c",
    "dtoa.c",
    "qjs.c",
    "qjsc.c",
)
DEFINES = ("-D_GNU_SOURCE", '-DCONFIG_VERSION="0"', "-DCONFIG_ALL_UNICODE")
TARGETS = ("linux-x64", "linux-aarch64", "macos-aarch64", "windows-x64", "windows-aarch64")
LEVELS = ("-O0", "-O")


def compile_unit(badc: Path, unit: Path, target: str, level: str, threads: int, out: Path) -> bytes:
    argv = [str(badc), "-q", f"--target={target}", level, f"--backend-threads={threads}",
            *DEFINES, "-c", str(unit), "-o", str(out)]
    done = subprocess.run(argv, cwd=QJS, capture_output=True, text=True, errors="replace")
    if done.returncode != 0:
        raise SystemExit(f"[parity] {' '.join(argv)} exited {done.returncode}:\n{done.stderr}")
    return out.read_bytes()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--badc", default=str(REPO_ROOT / "target" / "release" / "badc"))
    ap.add_argument("--threads", type=int, default=4, help="the thread count set against one")
    ap.add_argument("--targets", default=",".join(TARGETS))
    args = ap.parse_args()
    badc = Path(args.badc)
    if sys.platform == "win32" and not badc.suffix:
        badc = badc.with_suffix(".exe")
    if not badc.is_file():
        raise SystemExit(f"[parity] no compiler at {badc}")
    if args.threads < 2:
        raise SystemExit("[parity] --threads must be at least 2")
    units = [QJS / u for u in UNITS]
    missing = [str(u) for u in units if not u.is_file()]
    if missing:
        raise SystemExit(
            "[parity] missing sources: " + ", ".join(missing)
            + "\nrun `python3 demos/quickjs/setup.py` first"
        )
    compared = 0
    with tempfile.TemporaryDirectory() as tmp:
        one, many = Path(tmp) / "one.o", Path(tmp) / "many.o"
        for target in args.targets.split(","):
            for level in LEVELS:
                for unit in units:
                    a = compile_unit(badc, unit, target, level, 1, one)
                    b = compile_unit(badc, unit, target, level, args.threads, many)
                    if a != b:
                        print(f"[parity] {unit.name} {target} {level}: the object on "
                              f"{args.threads} threads differs from the one on one thread")
                        return 1
                    compared += 1
    print(f"[parity] {compared} objects identical on one thread and on {args.threads}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
