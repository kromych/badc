#!/usr/bin/env python3
"""badc's own C3 frontend (`--features "full c3"`) over the c3c archive's suites.

`smoke.py` builds the C3 compiler, which is C, with badc; this script runs
badc's C3 frontend over the same pinned c3c source tree:

  1. `test/test_suite`: each `.c3` / `.c3t` file is split as c3c's test
     runner splits it (`// #file:` parts, `// #expect:` outputs dropped,
     header directives removed) and checked with
     `badc -fsyntax-only --c3-stdlib lib/std`. A file without `#error`
     directives must be accepted; one with them must be refused, and is
     counted again when the diagnostics name every expected line. Targets
     badc has no backend for keep their architecture (x64 -> linux-x64,
     aarch64 -> linux-aarch64); riscv, wasm, emscripten and 32-bit x86
     files are skipped, as are `#skip` files.
  2. `test/unit`: the files of each directory under `regression` and
     `stdlib` are built together with `badc --c3-test --c3-stdlib lib/std`
     and the test runner is run (`stdlib/net`, which needs the network, is
     left out).
  3. `lib/std`: every hosted module (not `_nolibc`) is imported by a stub
     `main` and built and linked.

Each count has a floor for the host in `FLOORS`; the script exits nonzero
when a count falls below its floor or a file crashes badc, and when the c3c
archive cannot be fetched or badc was built without the `c3` feature.
Override the badc binary via `$BADC` (default: `target/release/badc[.exe]`).
"""

from __future__ import annotations

import concurrent.futures
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

C3_DEMO = Path(__file__).resolve().parent
sys.path.insert(0, str(C3_DEMO))
import smoke  # noqa: E402

SRC = smoke.SRC
EXE = smoke.EXE

_SUITE = {"suite_accept": 1041, "suite_refuse": 739, "suite_refuse_lines": 618}
# TODO(#2878): on Windows what a C3 program writes to the standard streams is lost:
# lib/std takes them from ucrtbase.dll's `__acrt_iob_func` and writes with
# msvcrt.dll's `fwrite`. The Windows lanes measure no unit test or module yet.
_NO_WINDOWS_LINK = {"unit_dirs": 0, "unit_tests": 0, "std_modules": 0}

# The counts measured on each host kind at the pinned c3c commit. A host
# kind without an entry takes the lowest floor of each count.
FLOORS: dict[str, dict[str, int]] = {
    "macos-aarch64": {**_SUITE, "unit_dirs": 21, "unit_tests": 2226, "std_modules": 160},
    "linux-x64": {**_SUITE, "unit_dirs": 21, "unit_tests": 2214, "std_modules": 160},
    "linux-aarch64": {**_SUITE, "unit_dirs": 21, "unit_tests": 2214, "std_modules": 160},
    "windows-x64": {**_SUITE, **_NO_WINDOWS_LINK},
    "windows-arm64": {**_SUITE, **_NO_WINDOWS_LINK},
}


def log(msg: str) -> None:
    print(f"c3 frontend smoke: {msg}", flush=True)


def has_c3_frontend(badc: Path) -> bool:
    """Whether `badc` was built with the opt-in `c3` feature."""
    out = subprocess.run([str(badc), "--help"], capture_output=True, text=True, errors="replace")
    return "--c3-stdlib" in out.stdout + out.stderr


def run(cmd: list[str], cwd: Path | None = None, timeout: int = 300) -> tuple[int | None, str]:
    try:
        p = subprocess.run(
            cmd, cwd=cwd, capture_output=True, text=True, errors="replace", timeout=timeout
        )
        return p.returncode, p.stdout + p.stderr
    except subprocess.TimeoutExpired:
        return None, "timeout"


def split_test(path: Path) -> tuple[list[dict], dict]:
    """The input files of a suite test and its settings, as c3c's runner reads them."""
    default_name = path.stem + ".c3"
    cur = {"name": default_name, "lines": [], "errors": [], "output": False}
    files = [cur]
    opts = {"target": None, "safe": None, "skip": False, "opt": []}
    for raw in path.read_text(encoding="utf-8", errors="replace").split("\n"):
        line = raw.rstrip("\r")
        if line.startswith("// #") or line.startswith("/* #"):
            if "#skip" in line:
                opts["skip"] = True
                continue
            key, _, val = line[4:].strip().partition(":")
            key, val = key.strip(), val.strip()
            if cur["output"] and key not in ("file", "expect"):
                continue
            if key == "error":
                cur["errors"].append(len(cur["lines"]) + 1)
            elif key == "target":
                opts["target"] = val
            elif key == "safe":
                opts["safe"] = val == "yes"
            elif key == "opt":
                opts["opt"].append(val)
            elif key in ("file", "expect"):
                cur = {"name": val, "lines": [], "errors": [], "output": key == "expect"}
                files.append(cur)
            continue
        if cur["output"]:
            continue
        if re.search(r"// #error:", line):
            cur["errors"].append(len(cur["lines"]) + 1)
        cur["lines"].append(line)
    inputs = [
        f
        for f in files
        if not f["output"] and (f["lines"] or f["name"] != default_name or path.suffix == ".c3")
    ]
    return inputs, opts


def badc_target(t: str | None) -> str | None:
    """The badc target a suite test's `#target` maps to; "" for one to skip."""
    if not t:
        return None
    if any(a in t for a in ("riscv", "wasm", "emscripten")) or t.endswith("-x86"):
        return ""
    direct = {
        "linux-x64": "linux-x64",
        "linux-aarch64": "linux-aarch64",
        "macos-aarch64": "macos-aarch64",
        "windows-x64": "windows-x64",
        "mingw-x64": "windows-x64",
        "windows-aarch64": "windows-arm64",
    }
    return direct.get(t) or ("linux-aarch64" if "aarch64" in t else "linux-x64")


def feature_opts(opt: list[str]) -> list[str]:
    """The `-D NAME` and `-U NAME` pairs of a test's `#opt` lines, which set
    and remove features; badc's driver has no counterpart for the rest."""
    out = []
    for flag, name in zip(opt, opt[1:]):
        if flag in ("-D", "-U"):
            out.append(flag + name)
    return out


def suite_one(badc: Path, std: str, path: Path) -> str:
    inputs, opts = split_test(path)
    target = badc_target(opts["target"])
    if opts["skip"] or target == "":
        return "skip"
    expected = sum(len(f["errors"]) for f in inputs)
    with tempfile.TemporaryDirectory(prefix="c3fs-") as d:
        names = []
        for f in inputs:
            p = Path(d) / f["name"]
            p.parent.mkdir(parents=True, exist_ok=True)
            with open(p, "w", encoding="utf-8", newline="\n") as out:
                out.write("\n".join(f["lines"]) + "\n")
            if p.suffix in (".c3", ".c3i"):
                names.append(f["name"])
        cmd = [str(badc), "-fsyntax-only", "--c3-stdlib", std]
        if target:
            cmd.append("--target=" + target)
        if opts["safe"] is False:
            cmd.append("--c3-no-checks")
        cmd += feature_opts(opts["opt"])
        rc, out = run(cmd + names, cwd=Path(d))
    if rc is None or rc < 0 or rc > 1:
        return "crash"
    if not expected:
        return "accept" if rc == 0 else "accept-fail"
    if rc == 0:
        return "refuse-fail"
    at_lines = all(
        re.search(r"%s:%d:" % (re.escape(f["name"]), ln), out)
        for f in inputs
        for ln in f["errors"]
    )
    return "refuse-line" if at_lines else "refuse"


def unit_dir(badc: Path, std: str, files: list[Path], tmp: Path) -> tuple[str, int, int]:
    exe = tmp / ("u_" + "_".join(files[0].parent.parts[-2:]) + EXE)
    rc, out = run([str(badc), "--c3-test", "--c3-stdlib", std, *map(str, files), "-o", str(exe)], timeout=600)
    if rc != 0:
        return "build-fail", 0, 0
    rc, out = run([str(exe)], cwd=files[0].parent, timeout=300)
    m = re.search(r"c3 test: (\d+) passed, (\d+) failed", out)
    passed, failed = (int(m.group(1)), int(m.group(2))) if m else (0, 0)
    return ("pass" if rc == 0 else "run-fail"), passed, failed


def std_modules(std: Path) -> list[str]:
    """The hosted library's modules; examples inside `<* *>` docs are not."""
    mods = set()
    for f in std.rglob("*.c3"):
        if "_nolibc" in f.relative_to(std).parts:
            continue
        text = re.sub(r"<\*.*?\*>", "", f.read_text(encoding="utf-8", errors="replace"), flags=re.S)
        for line in text.split("\n"):
            m = re.match(r"module\s+([a-z_][a-z0-9_]*(?:::[a-z_][a-z0-9_]*)*)\s*(@[^;]*)?;", line)
            if m:
                mods.add(m.group(1))
    return sorted(mods)


def std_one(badc: Path, std: str, mod: str, tmp: Path) -> bool:
    src = tmp / ("m_" + mod.replace("::", "_") + ".c3")
    with open(src, "w", encoding="utf-8", newline="\n") as out:
        out.write(f"import {mod};\nfn int main() => 0;\n")
    rc, _ = run([str(badc), "--c3-stdlib", std, str(src), "-o", str(src.with_suffix(EXE))])
    return rc == 0


def floors_for(host: str) -> dict[str, int]:
    if FLOORS.get(host):
        return FLOORS[host]
    keys = {k for f in FLOORS.values() for k in f}
    return {k: min(f[k] for f in FLOORS.values() if k in f) for k in keys}


def main() -> int:
    badc = smoke.resolve_badc()
    if not has_c3_frontend(badc):
        missing = f"{badc} has no `c3` feature (cargo build --release --features \"full c3\")"
    else:
        try:
            smoke.ensure_source()
            missing = ""
        except (subprocess.CalledProcessError, OSError) as e:
            missing = f"the pinned c3c archive is not available ({e})"
    if missing:
        print(f"c3 frontend smoke FAIL: {missing}", file=sys.stderr, flush=True)
        return 1
    host = smoke.host_target()
    std = str(SRC / "lib" / "std")
    jobs = os.cpu_count() or 4
    counts: dict[str, int] = {}
    start = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(jobs) as ex, tempfile.TemporaryDirectory(
        prefix="badc-c3-frontend-"
    ) as tmp_dir:
        tmp = Path(tmp_dir)
        files = sorted(
            p for p in (SRC / "test" / "test_suite").rglob("*") if p.suffix in (".c3", ".c3t")
        )
        kinds = list(ex.map(lambda p: suite_one(badc, std, p), files))
        tally = {k: kinds.count(k) for k in set(kinds)}
        counts["suite_accept"] = tally.get("accept", 0)
        counts["suite_refuse"] = tally.get("refuse", 0) + tally.get("refuse-line", 0)
        counts["suite_refuse_lines"] = tally.get("refuse-line", 0)
        crashes = tally.get("crash", 0)
        accept_total = counts["suite_accept"] + tally.get("accept-fail", 0)
        refuse_total = counts["suite_refuse"] + tally.get("refuse-fail", 0)
        log(
            f"test_suite: {len(files)} files, {tally.get('skip', 0)} skipped; "
            f"accepted {counts['suite_accept']}/{accept_total}, refused "
            f"{counts['suite_refuse']}/{refuse_total} ({counts['suite_refuse_lines']} at "
            f"every expected line), {crashes} crashes"
        )
        groups: dict[Path, list[Path]] = {}
        for sub in ("regression", "stdlib"):
            for p in sorted((SRC / "test" / "unit" / sub).rglob("*.c3")):
                if "net" not in p.relative_to(SRC / "test" / "unit").parts:
                    groups.setdefault(p.parent, []).append(p)
        results = list(ex.map(lambda g: unit_dir(badc, std, g, tmp), groups.values()))
        counts["unit_dirs"] = sum(1 for r in results if r[0] == "pass")
        counts["unit_tests"] = sum(r[1] for r in results)
        log(
            f"test/unit: {counts['unit_dirs']}/{len(groups)} directories build and pass, "
            f"{counts['unit_tests']} tests passed, {sum(r[2] for r in results)} failed"
        )
        mods = std_modules(Path(std))
        built = list(ex.map(lambda m: std_one(badc, std, m, tmp), mods))
        counts["std_modules"] = sum(built)
        log(f"lib/std: {counts['std_modules']}/{len(mods)} modules import, build and link")
    log(f"{host}: {time.monotonic() - start:.0f}s")
    floors = floors_for(host)
    low = [f"{k} {counts[k]} < {v}" for k, v in sorted(floors.items()) if counts.get(k, 0) < v]
    if crashes:
        low.append(f"{crashes} test_suite files crashed badc")
    if low:
        print("c3 frontend smoke FAIL: " + "; ".join(low), file=sys.stderr, flush=True)
        return 1
    log("PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
