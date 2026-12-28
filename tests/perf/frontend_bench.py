#!/usr/bin/env python3
"""Compare native Linux kernels compiled by badc and their upstream compilers."""

from __future__ import annotations

import argparse
import json
import math
import os
import platform
import random
import re
import shlex
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import run as perf

HERE = perf.PERF_DIR
BADC = Path(os.environ.get("BADC", perf.REPO_ROOT / "target/release/badc")).resolve()
SUFFIX = {"c": "c", "fortran": "f90", "modula2": "mod", "c3": "c3", "hare": "ha", "rust": "rs",
          "zig": "zig"}
REF = {"c": "gcc", "fortran": "gfortran", "modula2": "gm2", "c3": "c3c", "hare": "harec",
       "rust": "rustc", "zig": "zig"}
# Runtime argument, expected result and absolute tolerance. Integer results
# fit exactly in a double. The C programs also check their original results.
CASES = {
    "fib": (38, 39088169, 0),
    "qsort": (2000000, 2147484620, 0),
    "sieve": (30000000, 1857859, 0),
    "munchausen": (44000000, 3436, 0),
    "packet_filter": (4000, 0xc51d8025 + 24252000, 0),
    "nbody": (5000000, -0.169083134, 1e-9),
    "spectral_norm": (2000, 1.274224152, 1e-9),
    "mandelbrot": (2000, 0x364f690c, 0),
    "horner": (10000, 85376254.64, 0.85),
    "stencil": (400, 1399402.687868, 1e-6),
    "dgemm": (3, -42922.69940185547, 0),
    "rk_implicit": (600, 0.000233, 0.000002),
    "h2o_rhf": (8, -55.31836653736791, 1e-6),
    "h2o_vib": (6, 17347.341859729237, 1e-6),
    "fannkuch": (10, 73196, 0),
    "nqueens": (14, 457413, 0),
    "sudoku": (10, 0x4b803f60, 0),
    "binary_trees": (16, 14985902, 0),
    "blake2b": (3072, 0x30, 0),
    "adler32": (4096, 0xe030ccd4, 0),
    "crc32": (4096, 0x668bc80c, 0),
}


LIBRARIES = {
    "crypto": (1, 26225, 0),
    "compress": (2, 6512281, 0),
    "stb": (3, 341365, 0),
    "sqlite": (4, 891441688, 0),
    "sqlite_bench": (5, 145715, 0),
    "quickjs_bench": (6, 832040, 0),
}


def tool(name: str) -> str:
    return os.environ.get(name.upper(), name)


def source(lang: str, name: str) -> Path:
    if name in LIBRARIES:
        directory = HERE / ("frontends" if lang == "c" else lang)
        return directory / f"libraries.{SUFFIX[lang]}"
    directory = HERE if lang == "c" else HERE / lang
    if lang == "fortran" and name in ("stencil", "dgemm"):
        directory /= "loops"
    return directory / f"{name}.{SUFFIX[lang]}"


def command(args, cwd: Path) -> None:
    result = subprocess.run(args, cwd=cwd, capture_output=True, text=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f"{shlex.join(map(str, args))}\n{result.stdout}{result.stderr}")


def build_libraries(dest: Path) -> Path:
    demos = perf.REPO_ROOT / "demos"
    args = []
    for fixture in ("crypto.c", "compress.c", "sqlite.c", "stb.c", "quickjs_bench.c"):
        args.extend(perf.FIXTURE_FLAGS[fixture])
    sources = [demos / name / file for name, file in (("tweetnacl", "tweetnacl.c"),
               ("miniz", "miniz.c"), ("sqlite3", "sqlite3.c"))]
    lib = dest / "vendor.so"
    command([tool("gcc"), "-O3", "-march=native", "-ffp-contract=off", "-DNDEBUG",
             "-fPIC", "-shared", "-Wl,-z,defs", *args, *sources, HERE / "frontends/vendor.c",
             "-lm", "-lpthread", "-ldl", "-o", lib], dest)
    return lib


def build(lang: str, name: str, reference: bool, dest: Path, vendor: Path | None) -> Path:
    dest.mkdir(parents=True)
    exe = dest / "run"
    src = source(lang, name)
    obj = dest / "kernel.o"
    cc = tool("gcc")
    native = ["-march=native", "-ffp-contract=off"]
    compiler = [tool(REF[lang]), "-O3", *native] if reference else [BADC, "-O", *native]
    if lang == "c" and not vendor:
        command([*compiler, "-DNDEBUG", "-DPERF_PORTABLE", "-I", HERE, src, "-lm", "-o", exe], dest)
        return exe

    objects = [obj]
    flags = []
    libs = [vendor, "-lm"] if vendor else ["-lm"]
    if lang == "c":
        command([*compiler, "-I", src.parent, "-c", src, "-o", obj], dest)
    elif lang == "modula2":
        flags += ["-Dbench=Kernel_bench" if reference else "-Dbench=Kernel__bench"]
        opts = (["-fiso", "-fno-scaffold-dynamic", "-fno-exceptions", "-fno-soft-check-all"]
                if reference else ["--m2-no-checks", "--m2-dialect=gm2-iso"])
        command([*compiler, *opts, "-I", src.parent, "-c", src, "-o", obj], dest)
        if reference:
            # gm2 prefixes the imports from our foreign definition modules.
            libs += ["-lm2pim", "-lm2iso", "-lstdc++"]
            aliases = []
            for module in ("MathC", "Heap", "Vendor"):
                text = (src.parent / f"{module}.def").read_text()
                for proc in re.findall(r"PROCEDURE (\w+)", text):
                    aliases += ["--redefine-sym", f"{module}_{proc}={proc}"]
            command([tool("objcopy"), *aliases, obj], dest)
    elif lang == "fortran":
        extra = ["-fwrapv"] if reference else []
        command([*compiler, *extra, "-c", src, "-o", obj], dest)
        if reference:
            libs += ["-lgfortran"]
    elif lang == "rust" and reference:
        # A static library, as it holds the standard library too.
        obj = dest / "kernel.a"
        objects = [obj]
        command([tool("rustc"), "--edition", "2024", "--crate-type", "staticlib",
                 "-C", "opt-level=3", "-C", "target-cpu=native", "-C", "panic=abort",
                 src, "-o", obj], dest)
    elif not reference:
        extra = {"hare": [], "rust": [*native, "--rust-panic=abort"]}.get(lang, native)
        command([BADC, "-O", *extra, "-c", src, "-o", obj], dest)
    elif lang == "zig":
        command([tool("zig"), "build-obj", src, "-O", "ReleaseFast", "-mcpu=native",
                 "-lc", "-fllvm", "-fno-compiler-rt", f"-femit-bin={obj}"], dest)
    elif lang == "c3":
        cpu = ["--x86cpu=native"] if platform.machine() == "x86_64" else []
        command([tool("c3c"), "compile-only", "-O3", "-g0", "--use-stdlib=no",
                 "--fp-math=strict", *cpu, "--obj-out", dest, src], dest)
        objects = sorted(dest.glob("*.o"))
    elif lang == "hare":
        arch, target = {"x86_64": ("x86_64", "amd64_sysv"),
                        "aarch64": ("aarch64", "arm64")}[platform.machine()]
        command([tool("harec"), "-a", arch, "-o", "kernel.ssa", src], dest)
        command([tool("qbe"), "-t", target, "-o", "kernel.s", "kernel.ssa"], dest)
        command([cc, "-c", "kernel.s", "-o", obj], dest)
    if lang == "hare":
        flags += ["-DHARE"]
    command([cc, "-O2", "-no-pie", *flags, HERE / "frontends/driver.c", *objects, *libs, "-o", exe], dest)
    return exe


def sample(exe: Path, lang: str, name: str, calls: int) -> tuple[float, str]:
    arg, expected, tolerance = (LIBRARIES if name in LIBRARIES else CASES)[name]
    start = time.monotonic_ns()
    # GNU Modula-2 implements wide SET operations in the runtime. The
    # portable hash can take over a minute on a single core.
    timeout = 300 if name == "blake2b" else 60
    result = subprocess.run([exe, str(arg), str(calls)], text=True, capture_output=True, timeout=timeout)
    ms = (time.monotonic_ns() - start) / 1e6
    answer = result.stdout.strip()
    if result.returncode or not answer:
        raise RuntimeError(f"{exe} exited {result.returncode}\n{answer}\n{result.stderr}")
    if lang == "c" and name not in LIBRARIES:
        return ms, re.sub(r" in [\d.]+ ms", "", answer)
    if not math.isclose(float(answer), expected, rel_tol=0, abs_tol=tolerance):
        raise ValueError(f"{exe} returned {answer}, expected {expected} +/- {tolerance}")
    return ms / calls, answer


def compare(lang: str, name: str, binaries: dict[str, Path], trials: int, pin: int) -> dict:
    order = list(binaries)
    rng = random.Random(42)
    samples = {leg: [] for leg in order}
    calls = dict.fromkeys(order, 1)
    answers = {}
    allowed = os.sched_getaffinity(0)
    try:
        os.sched_setaffinity(0, {pin})
        for trial in range(trials + 1):
            rng.shuffle(order)
            for leg in order:
                ms, answer = sample(binaries[leg], lang, name, calls[leg])
                if answer != answers.setdefault(leg, answer):
                    raise ValueError(f"{leg} returned inconsistent answers")
                if trial:
                    samples[leg].append(ms)
                elif lang != "c" and name == "fib" and ms < 10:
                    # Amortize process startup for optimizers that fold the recursion.
                    calls[leg] = 256
    finally:
        os.sched_setaffinity(0, allowed)
    if lang == "c" and answers["badc"] != answers["reference"]:
        raise ValueError(f"C output mismatch: {answers}")
    medians = {leg: statistics.median(times) for leg, times in samples.items()}
    return dict(language=lang, kernel=name, calls=calls, answers=answers, samples_ms=samples,
                median_ms=medians, ratio=medians["badc"] / medians["reference"])


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--languages", nargs="+", choices=SUFFIX, default=list(SUFFIX))
    parser.add_argument("--libraries", action="store_true", help="run the six C library drivers")
    parser.add_argument("--only", nargs="+", choices=[*CASES, *LIBRARIES])
    parser.add_argument("--trials", type=int, default=5)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    if sys.platform != "linux" or platform.machine() not in ("x86_64", "aarch64"):
        parser.error("run on x86-64 or AArch64 Linux")
    allowed = os.sched_getaffinity(0)
    fastest = set(perf.fastest_cpus()) & allowed
    cpu = max(fastest or allowed) if args.cpu is None else args.cpu
    if cpu not in allowed:
        parser.error(f"CPU {cpu} not available")
    print(f"{platform.machine()} CPU {cpu}, median of {args.trials} runs after one warm-up")
    names = args.only or (list(LIBRARIES) if args.libraries else list(CASES))
    if any((name in LIBRARIES) != args.libraries for name in names):
        parser.error("run C library drivers separately with --libraries")
    with tempfile.TemporaryDirectory() as tmp:
        vendor = build_libraries(Path(tmp)) if args.libraries else None
        clock, spinner, restore = perf.hold_clock(cpu)
        try:
            print(clock, flush=True)
            print("language  kernel           compiler   badc ms    ref ms  badc/ref")
            return run(args, names, cpu, vendor, clock)
        finally:
            perf.release_clock(cpu, spinner, restore)


def run(args, names: list[str], cpu: int, vendor: Path | None, clock: str) -> int:
    rows, failures = [], []
    for lang in args.languages:
        with tempfile.TemporaryDirectory() as tmp:
            run_language(lang, Path(tmp), args.trials, names, cpu, vendor, rows, failures)
    if args.json:
        args.json.write_text(json.dumps(dict(arch=platform.machine(), cpu=cpu, clock=clock, results=rows,
                                            failures=failures), indent=2) + "\n")
    return int(bool(failures))


def run_language(lang, dest, trials, names, cpu, vendor, rows, failures):
    binaries = {}

    for name in names:
        try:
            if not vendor or not binaries:
                binaries = {leg: build(lang, name, leg == "reference", dest / name / leg, vendor)
                            for leg in ("badc", "reference")}
            row = compare(lang, name, binaries, trials, cpu)
            medians = row["median_ms"]
            print(f"{lang:<9} {name:<16} {REF[lang]:<9} {medians['badc']:8.5g}"
                  f" {medians['reference']:9.5g} {row['ratio']:9.4g}", flush=True)
            rows.append(row)
        except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired) as error:
            failures.append([lang, name, str(error)])
            print(f"FAIL {lang} {name}: {error}", file=sys.stderr, flush=True)


if __name__ == "__main__":
    sys.exit(main())
