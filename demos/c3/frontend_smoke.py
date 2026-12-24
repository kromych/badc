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

Each file, directory, test and module has a verdict, compared with the keys
`expected/<host>.txt` lists (`demos/_expected.py`): `suite <file>` (accepted
or refused as expected), `suite-lines <file>` (refused at every expected
line), `unit <directory>` (built, and its runner exits 0), `unit-test
<directory> <test>` and `std <module>`. A listed key that does not pass, or a
file that crashes badc, fails the run; an unlisted key that passes is
reported as newly passing, and a host kind with no list fails the run.
`--record` writes the host's list from the run. The script also fails when
the c3c archive cannot be fetched or badc was built without the `c3`
feature. Override the badc binary via `$BADC` (default:
`target/release/badc[.exe]`).

    python3 demos/c3/frontend_smoke.py [--record]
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

sys.path.insert(0, str(C3_DEMO.parent))
import _expected  # noqa: E402

SRC = smoke.SRC
EXE = smoke.EXE
SUITE_TIMEOUT = 300
UNIT_BUILD_TIMEOUT = 600
UNIT_RUN_TIMEOUT = 300


def log(msg: str) -> None:
    print(f"c3 frontend smoke: {msg}", flush=True)


def has_c3_frontend(badc: Path) -> bool:
    """Whether `badc` was built with the opt-in `c3` feature."""
    out = subprocess.run([str(badc), "--help"], capture_output=True, text=True, errors="replace")
    return "--c3-stdlib" in out.stdout + out.stderr


def run(cmd: list[str], cwd: Path | None = None, timeout: int = 300) -> tuple[int | None, str]:
    try:
        p = subprocess.run(
            cmd, cwd=cwd, capture_output=True, encoding="utf-8", errors="replace", timeout=timeout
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


def suite_one(badc: Path, std: str, path: Path) -> tuple[str, bool, float]:
    """The file's verdict, whether it expects errors, and the check's time."""
    inputs, opts = split_test(path)
    target = badc_target(opts["target"])
    expected = sum(len(f["errors"]) for f in inputs)
    if opts["skip"] or target == "":
        return "skip", bool(expected), 0.0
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
        start = time.monotonic()
        rc, out = run(cmd + names, cwd=Path(d), timeout=SUITE_TIMEOUT)
        took = time.monotonic() - start
    if rc is None or rc < 0 or rc > 1:
        return "crash", bool(expected), took
    if not expected:
        return ("accept" if rc == 0 else "accept-fail"), False, took
    if rc == 0:
        return "refuse-fail", True, took
    at_lines = all(
        re.search(r"%s:%d:" % (re.escape(f["name"]), ln), out)
        for f in inputs
        for ln in f["errors"]
    )
    return ("refuse-line" if at_lines else "refuse"), True, took


class UnitDir:
    """A `test/unit` directory's build and run: its verdict, the runner's
    `PASS` and `FAIL` lines by test, and the two steps' times."""

    def __init__(self) -> None:
        self.verdict = "build-fail"
        self.tests: dict[str, bool] = {}
        self.failed = 0
        self.times = (0.0, 0.0)


def unit_dir(badc: Path, std: str, files: list[Path], tmp: Path) -> UnitDir:
    u = UnitDir()
    exe = tmp / ("u_" + "_".join(files[0].parent.parts[-2:]) + EXE)
    start = time.monotonic()
    rc, out = run([str(badc), "--c3-test", "--c3-stdlib", std, *map(str, files), "-o", str(exe)],
                  timeout=UNIT_BUILD_TIMEOUT)
    built = time.monotonic()
    u.times = (built - start, 0.0)
    if rc != 0:
        return u
    rc, out = run([str(exe)], cwd=files[0].parent, timeout=UNIT_RUN_TIMEOUT)
    u.times = (built - start, time.monotonic() - built)
    # A test that prints without a newline leaves its text before the line.
    for status, name in re.findall(r"(?m)(PASS|FAIL) (\S+)\r?$", out):
        n = sum(1 for t in u.tests if t == name or t.startswith(name + " #"))
        u.tests[name if n == 0 else f"{name} #{n + 1}"] = status == "PASS"
    m = re.search(r"c3 test: (\d+) passed, (\d+) failed", out)
    u.failed = int(m.group(2)) if m else 0
    u.verdict = "pass" if rc == 0 else "run-fail"
    return u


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


def std_one(badc: Path, std: str, mod: str, tmp: Path) -> tuple[bool, float]:
    src = tmp / ("m_" + mod.replace("::", "_") + ".c3")
    with open(src, "w", encoding="utf-8", newline="\n") as out:
        out.write(f"import {mod};\nfn int main() => 0;\n")
    start = time.monotonic()
    rc, _ = run([str(badc), "--c3-stdlib", std, str(src), "-o", str(src.with_suffix(EXE))],
                timeout=SUITE_TIMEOUT)
    return rc == 0, time.monotonic() - start


def main() -> int:
    record = sys.argv[1:] == ["--record"]
    if sys.argv[1:] and not record:
        print(__doc__, file=sys.stderr)
        return 2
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
    verdicts = _expected.Verdicts()
    start = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(jobs) as ex, tempfile.TemporaryDirectory(
        prefix="badc-c3-frontend-"
    ) as tmp_dir:
        tmp = Path(tmp_dir)
        suite = SRC / "test" / "test_suite"
        files = sorted(p for p in suite.rglob("*") if p.suffix in (".c3", ".c3t"))
        results = list(ex.map(lambda p: suite_one(badc, std, p), files))
        for p, (kind, errors, took) in zip(files, results):
            if kind == "skip":
                continue
            rel = p.relative_to(suite).as_posix()
            verdicts.add(f"suite {rel}", kind in ("accept", "refuse", "refuse-line"),
                         took, SUITE_TIMEOUT, kind)
            if errors:
                verdicts.add(f"suite-lines {rel}", kind == "refuse-line", note=kind)
        kinds = [r[0] for r in results]
        tally = {k: kinds.count(k) for k in set(kinds)}
        crashes = [p.relative_to(suite).as_posix() for p, r in zip(files, results) if r[0] == "crash"]
        accepted, refused = tally.get("accept", 0), tally.get("refuse", 0) + tally.get("refuse-line", 0)
        log(
            f"test_suite: {len(files)} files, {tally.get('skip', 0)} skipped; "
            f"accepted {accepted}/{accepted + tally.get('accept-fail', 0)}, refused "
            f"{refused}/{refused + tally.get('refuse-fail', 0)} ({tally.get('refuse-line', 0)} at "
            f"every expected line), {len(crashes)} crashes"
        )
        unit = SRC / "test" / "unit"
        groups: dict[Path, list[Path]] = {}
        for sub in ("regression", "stdlib"):
            for p in sorted((unit / sub).rglob("*.c3")):
                if "net" not in p.relative_to(unit).parts:
                    groups.setdefault(p.parent, []).append(p)
        units = list(ex.map(lambda g: unit_dir(badc, std, g, tmp), groups.values()))
        for d, u in zip(groups, units):
            rel = d.relative_to(unit).as_posix()
            verdicts.add(f"unit {rel}", u.verdict == "pass", note=u.verdict)
            verdicts.timed(f"unit {rel} build", u.times[0], UNIT_BUILD_TIMEOUT)
            verdicts.timed(f"unit {rel} run", u.times[1], UNIT_RUN_TIMEOUT)
            for name, ok in u.tests.items():
                verdicts.add(f"unit-test {rel} {name}", ok)
        log(
            f"test/unit: {verdicts.count('unit ')[0]}/{len(groups)} directories build and pass, "
            f"{verdicts.count('unit-test ')[0]} tests passed, {sum(u.failed for u in units)} failed"
        )
        mods = std_modules(Path(std))
        for mod, (ok, took) in zip(mods, ex.map(lambda m: std_one(badc, std, m, tmp), mods)):
            verdicts.add(f"std {mod}", ok, took, SUITE_TIMEOUT)
        log(f"lib/std: {verdicts.count('std ')[0]}/{len(mods)} modules import, build and link")
    log(f"{host}: {time.monotonic() - start:.0f}s")
    ok = _expected.judge("c3 frontend smoke", C3_DEMO, verdicts, record, target=host)
    for rel in crashes:
        print(f"c3 frontend smoke FAIL: {rel} crashed badc", file=sys.stderr, flush=True)
    if not ok or crashes:
        print("c3 frontend smoke FAIL", file=sys.stderr, flush=True)
        return 1
    log("PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
