#!/usr/bin/env python3
"""Compile and run a program over popular crates, and the test suites of some of them, with badc.

`app/` is the program: it computes measurements with rayon, sends them over TCP
with tokio as JSON that flate2 has compressed, and sums them up. It uses 25
crates, five of which are procedural macros or need some. badc compiles it at
`-O0` and `-O`, and what it prints must be the text in `app/expected.txt`, which
rustc's build prints too.

The suites are those that the crates pinned in `setup.py` publish, compiled at
`-O`. `scripts/badr_cargo.py` asks Cargo what belongs to each program.

Each test is a verdict, keyed `<crate> <program> "<test>"`, and so is each
build of the program; `expected/<host>.txt` lists those that pass
(`demos/_expected.py`). `--record` writes the host's list from the run, and
`--record-output` the expected text from rustc's build.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

RUST_DIR = Path(__file__).resolve().parent
REPO_ROOT = RUST_DIR.parents[1]
WORK = RUST_DIR / "build"
EXPECTED = RUST_DIR / "app" / "expected.txt"
EXE = ".exe" if os.name == "nt" else ""
# Flags such as `-D warnings` are for badc's own sources. Cargo takes the crates here for members
# of the workspace, whose lints it does not cap.
CARGO_ENV = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")}

import setup as rust_setup  # noqa: E402  demos/rust/setup.py, beside this script

sys.path.insert(0, str(RUST_DIR.parent))
import _expected  # noqa: E402

BADR_CARGO = REPO_ROOT / "scripts" / "badr_cargo.py"
TEST_RE = re.compile(r"^test (.+?)(?: - should panic)? \.\.\. (ok|FAILED|ignored)", re.MULTILINE)

# The programs of each crate: its unit tests (`lib`), and files of its `tests/`.
SUITES: list[tuple[str, tuple[str, ...]]] = [
    ("aho-corasick", ("lib",)),
    ("bytes", ("lib", "test_bytes")),
    ("csv", ("lib",)),
    ("hashbrown", ("lib", "set")),
    ("indexmap", ("lib", "quick")),
    ("memchr", ("lib",)),
    ("num-bigint", ("lib", "bigint", "biguint")),
    ("rayon", ("lib",)),
    ("regex-syntax", ("lib",)),
    ("semver", ("test_version", "test_version_req")),
    ("smallvec", ("lib",)),
]

# What the program is asked to do.
CALLS: list[list[str]] = [
    ["report"],
    ["report", "--form", "csv", "--readings", "300"],
    ["report", "--form", "json", "--readings", "100", "--without", "frozen,estimated"],
    ["report", "-r", "5000"],
    ["check", "[2026-02-28 23:30:00] Z\u00fcrich: 4,5 \u00b0C",
     "[2026-02-30T10:00:00] \u6771\u4eac: 1", "?", "[2026-02-28 23:30:00] Kyiv: -300"],
    ["report", "--help"],
    ["report", "--readings", "0"],
    ["--config", "missing.toml", "report"],
]


@dataclass
class Result:
    text: str
    tests: list[tuple[str, bool, str]] = field(default_factory=list)
    times: list[tuple[str, float, float]] = field(default_factory=list)


@dataclass(frozen=True)
class Tools:
    badc: Path
    manifest: Path
    build_limit: float
    run_limit: float

    def build(self, action: str, target: list[str], out: Path, options: list[str]) -> str | None:
        """Builds a target with badc. Returns what went wrong."""
        command = [
            sys.executable, str(BADR_CARGO), action, "--badc", str(self.badc),
            "--manifest-path", str(self.manifest), "--target-dir", str(WORK / "cargo"), "--locked",
            *target, "-o", str(out), "--", *options,
        ]
        try:
            built = subprocess.run(command, capture_output=True, encoding="utf-8", errors="replace",
                                   timeout=self.build_limit, env=CARGO_ENV)
        except subprocess.TimeoutExpired:
            return f"the build took longer than {self.build_limit:g} s"
        if built.returncode == 0:
            return None
        lines = (built.stderr + built.stdout).splitlines()
        errors = [line for line in lines if "error" in line or "panicked" in line]
        return "\n".join((errors or lines)[-8:]) or f"exit {built.returncode}"

    def run(self, command: list[str]) -> tuple[int | None, str]:
        """The exit code, or none if the program had to be stopped, and all that it prints."""
        try:
            ran = subprocess.run(command, cwd=WORK, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                 stderr=subprocess.STDOUT, encoding="utf-8", errors="replace",
                                 timeout=self.run_limit)
        except subprocess.TimeoutExpired as e:
            text = e.stdout or b""
            return None, text.decode("utf-8", "replace") if isinstance(text, bytes) else text
        return ran.returncode, ran.stdout


def outputs(tools: Tools, program: Path) -> str:
    parts = []
    for call in CALLS:
        code, text = tools.run([str(program), *call])
        text = text.replace("\r\n", "\n").replace("stations.exe", "stations")
        # The system words why a file is missing.
        text = re.sub(r"(missing\.toml): .*", r"\1", text)
        parts.append(f"$ stations {' '.join(call)}\n{text}exit {code}\n")
    return "\n".join(parts)


def first_difference(got: str, want: str) -> str:
    pairs = zip([*got.splitlines(), "<end>"], [*want.splitlines(), "<end>"])
    for number, (a, b) in enumerate(pairs, 1):
        if a != b:
            return f"line {number} is {a!r}, not {b!r}"
    return "the ends of the lines"


def app(tools: Tools, level: str) -> Result:
    folder = WORK / f"app{level}"
    folder.mkdir(parents=True, exist_ok=True)
    program = folder / f"stations{EXE}"
    key, start = f"stations {level}", time.monotonic()
    wrong = tools.build("build", ["-p", "stations", "--bin", "stations"], program, [level, "--verify-ssa"])
    took = time.monotonic() - start
    if wrong is None:
        got, want = outputs(tools, program), EXPECTED.read_text(encoding="utf-8")
        wrong = None if got == want else first_difference(got, want)
    text = f"{key}: {'the expected text' if wrong is None else wrong} (build {took:.1f} s)"
    return Result(text, [(key, wrong is None, "")], [(f"{key} build", took, tools.build_limit)])


def suite(tools: Tools, crate: str, name: str) -> Result:
    label = f"{crate} {name}"
    program = WORK / f"{crate}-{name}{EXE}"
    start = time.monotonic()
    target = ["--lib"] if name == "lib" else ["--test", name]
    wrong = tools.build("test", ["-p", crate, *target], program, ["-O", "--verify-ssa"])
    built = time.monotonic()
    if wrong is not None:
        return Result(f"{label}: not built: {wrong}", [(label, False, "not built")])
    code, text = tools.run([str(program), "--test-threads=4"])
    ran = time.monotonic()
    tests = [(f"{label} {json.dumps(test)}", how == "ok", how) for test, how in TEST_RE.findall(text)]
    tests = [t for t in tests if t[2] != "ignored"]
    passed = sum(ok for _, ok, _ in tests)
    result = Result(f"{label}: {passed}/{len(tests)} passed (build {built - start:.1f} s, run {ran - built:.1f} s)", tests)
    result.tests.append((label, code == 0 and bool(tests), f"exit {code}"))
    result.times = [(f"{label} build", built - start, tools.build_limit), (f"{label} run", ran - built, tools.run_limit)]
    return result


def find_badc(explicit: str | None) -> Path:
    if explicit or os.environ.get("BADC"):
        return Path(explicit or os.environ["BADC"]).resolve()
    for profile in ("release", "debug"):
        candidate = REPO_ROOT / "target" / profile / f"badc{EXE}"
        if candidate.is_file():
            return candidate
    sys.exit('badc not found; build it with `cargo build --release --features "full rust"`, or pass --badc')


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--badc", help='the compiler, built with --features "full rust"')
    parser.add_argument("--filter", default="", help="only what has this text in its name")
    parser.add_argument("--jobs", type=int, default=max(1, min(4, (os.cpu_count() or 2) // 2)))
    parser.add_argument("--build-limit", type=float, default=600)
    parser.add_argument("--run-limit", type=float, default=120)
    parser.add_argument("--record", action="store_true", help="write the host's list of passing tests")
    parser.add_argument("--record-output", action="store_true", help="write what rustc's build of the program prints")
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args()
    manifest = rust_setup.workspace(print if args.verbose else lambda _: None)
    WORK.mkdir(exist_ok=True)
    cargo = ["cargo", "--locked", "--manifest-path", str(manifest), "--target-dir", str(WORK / "cargo")]
    if args.record_output:
        subprocess.run([*cargo[:1], "build", *cargo[1:], "-p", "stations"], check=True, env=CARGO_ENV)
        tools = Tools(Path(), manifest, args.build_limit, args.run_limit)
        text = outputs(tools, WORK / "cargo" / "debug" / f"stations{EXE}")
        EXPECTED.write_text(text, encoding="utf-8", newline="\n")
        return 0
    tools = Tools(find_badc(args.badc), manifest, args.build_limit, args.run_limit)
    work = [(f"stations {level}", app, (level,)) for level in ("-O0", "-O")]
    work += [(f"{crate} {name}", suite, (crate, name)) for crate, names in SUITES for name in names]
    work = [w for w in work if args.filter in w[0]]
    if not work:
        sys.exit(f"nothing has {args.filter!r} in its name")
    verdicts = _expected.Verdicts()
    with ThreadPoolExecutor(args.jobs) as pool:
        for result in pool.map(lambda w: w[1](tools, *w[2]), work):
            print(result.text, flush=True)
            for key, ok, note in result.tests:
                verdicts.add(key, ok, note=note if not ok else "")
            for label, seconds, limit in result.times:
                verdicts.timed(label, seconds, limit)
    selected = {w[0] for w in work}
    in_scope = lambda key: " ".join(key.split(" ")[:2]) in selected  # noqa: E731
    return 0 if _expected.judge("rust demo", RUST_DIR, verdicts, args.record, scope=in_scope) else 1


if __name__ == "__main__":
    sys.exit(main())
