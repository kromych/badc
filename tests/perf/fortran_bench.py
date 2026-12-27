#!/usr/bin/env python3
"""Time Fortran DO loops and reference BLAS alongside gfortran.

Build badc with --features full,fortran and run demos/fortran/setup.py
first. Set BADC to use another Fortran-enabled binary. The drivers check
their results and print a checksum. Time the whole process, including I/O.
"""

import os
import random
import shutil
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import run as perf


TRIALS = 5


def measure(name: str, binaries: dict[str, Path], pin: int | None) -> tuple[dict[str, list[float]], str]:
    rng = random.Random(42)
    samples = {leg: [] for leg in binaries}
    checksum = ""
    order = list(binaries)
    for trial in range(TRIALS + 1):
        rng.shuffle(order)
        for leg in order:
            start = time.monotonic_ns()
            result = perf.run_pinned([str(binaries[leg])], pin)
            elapsed = (time.monotonic_ns() - start) / 1e6
            if result.returncode:
                raise SystemExit(f"{name} ({leg}) exited {result.returncode}\n"
                                 f"{result.stdout}{result.stderr}")
            value = result.stdout.strip()
            if not value or (checksum and value != checksum):
                raise SystemExit(f"{name} ({leg}) checksum {value!r}, expected {checksum!r}")
            checksum = value
            if trial:  # One untimed warm-up per binary.
                samples[leg].append(elapsed)
    return samples, checksum


def main() -> None:
    badc = Path(os.environ.get("BADC", perf.REPO_ROOT / "target/release/badc")).resolve()
    gfortran = shutil.which("gfortran")
    if not badc.is_file() or not gfortran:
        raise SystemExit("Need badc with --features full,fortran and gfortran on PATH")
    blas = perf.REPO_ROOT / "demos/fortran/src/lapack/BLAS/SRC"
    if not (blas / "dgemm.f").is_file():
        raise SystemExit("Run python3 demos/fortran/setup.py to fetch reference BLAS")

    flags = ["-march=native", "-ffp-contract=off"]
    compilers = {
        "badc -O": [str(badc), "-O", *flags],
        "gfortran -O3": [gfortran, "-O3", *flags],
        "gfortran -O3 -fno-tree-vectorize": [gfortran, "-O3", *flags, "-fno-tree-vectorize"],
    }
    pin = max(os.sched_getaffinity(0)) if hasattr(os, "sched_getaffinity") else None
    print("## Fortran kernels")
    print()
    print(f"{perf.program_version(str(badc))} and {perf.program_version(gfortran)}")
    print()
    print(f"Median of {TRIALS} whole-process times with `-march=native -ffp-contract=off`.")
    print()
    for name in ("stencil", "dgemm"):
        sources = [perf.PERF_DIR / "fortran" / f"{name}.f90"]
        if name == "dgemm":
            # Compile the sources with each driver. The demo's pinned
            # XERBLA delegates to the handler in xerbla_blas.f90.
            sources.extend(blas / f for f in ("dgemm.f", "lsame.f", "xerbla.f", "xerbla_blas.f90"))
        with tempfile.TemporaryDirectory() as tmp:
            # Isolate the Fortran module files as well as the executables.
            binaries = {}
            compile_ms = {}
            for index, (leg, cmd) in enumerate(compilers.items()):
                build = Path(tmp) / str(index)
                build.mkdir()
                exe = build / (name + perf.EXE)
                start = time.monotonic_ns()
                subprocess.run([*cmd, *sources, "-o", exe], cwd=build, check=True)
                compile_ms[leg] = (time.monotonic_ns() - start) / 1e6
                binaries[leg] = exe

            samples, checksum = measure(name, binaries, pin)
            rows = [
                perf.Result(leg, name, binaries[leg].stat().st_size, statistics.median(times),
                            compile_ms[leg], perf.spread(times), len(times))
                for leg, times in samples.items()
            ]
            print(perf.render_table([name], rows, list(compilers)))
            print(f"Checksum `{checksum}`")
            print()


if __name__ == "__main__":
    main()
