#!/usr/bin/env python3
"""Build badc with its own Rust frontend until the program no longer changes.

    python3 scripts/rust_fixpoint.py --badc target/release/badc
    python3 scripts/rust_fixpoint.py --badc target/release/badc --tests

`--badc` names a badc with the Rust frontend that rustc has built. It compiles
the sources of badc, that program compiles the same sources, and so on until two
programs in a row are the same bytes, for which the script exits 0. Two stages do
if the first compiler was built from these sources, and three if it is older.
Cargo runs the build scripts and lists the crates (`badr_cargo.py`); no stage
uses rustc.

With `--tests` the last stage also compiles the library tests and the
integration tests, which run as `cargo test` runs them, against that stage.
`--only NAME` picks a test target, `lib` for the library.

Options after `--` go to badc. `--backend-threads=2` lowers the memory that a
stage needs.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import subprocess
import sys
import time
from pathlib import Path

import badr_cargo
import cargo_test

ROOT = Path(__file__).resolve().parents[1]
SUFFIX = ".exe" if os.name == "nt" else ""


def say(text: str) -> None:
    print(f"[rust_fixpoint] {text}", flush=True)


def request(options: argparse.Namespace, action: str, *more: str) -> argparse.Namespace:
    """The arguments of `badr_cargo.py` for one build."""
    args = [action, "--manifest-path", str(ROOT / "Cargo.toml"), "-p", "badc", "--profile", "release", "--locked"]
    args += ["--features", options.features, "--target-dir", str(options.work / "cargo")]
    args += ["--offline"] * options.offline
    return badr_cargo.arguments([*args, *more, "--", *options.badc_options])


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def timed(args: argparse.Namespace, record: dict, what: str) -> bool:
    begin = time.monotonic()
    code = badr_cargo.build(args, record)
    say(f"{what}: {'built' if code == 0 else f'rc={code}'} in {time.monotonic() - begin:.0f} s")
    return code == 0


def stages(options: argparse.Namespace) -> Path | None:
    """The last stage, if it is the same program as the one before."""
    record = badr_cargo.ask_cargo(request(options, "build", "--bin", "badc"))
    compiler, hashes = options.badc, []
    for number in range(1, options.stages + 1):
        # The programs have the same name, which a platform may write into them.
        out = options.work / f"stage{number}" / f"badc{SUFFIX}"
        out.parent.mkdir(parents=True, exist_ok=True)
        out.unlink(missing_ok=True)
        args = request(options, "build", "--bin", "badc", "--badc", str(compiler), "-o", str(out))
        if not timed(args, record, f"stage {number}"):
            return None
        hashes.append(digest(out))
        say(f"stage {number}: {out.stat().st_size} bytes, sha256 {hashes[-1]}")
        compiler = out
        if hashes[-2:-1] == hashes[-1:]:
            return compiler
    say(f"the last of {len(hashes)} stages differs from the one before")
    return None


def test_targets(graph: dict) -> list[str]:
    """The names of the test programs, `lib` for that of the library."""
    names = []
    for index in graph["roots"]:
        unit = graph["units"][index]
        if unit["mode"] == "test":
            kinds = set(unit["target"]["kind"])
            if "test" in kinds:
                names.append(unit["target"]["name"])
            elif kinds & badr_cargo.LIB_KINDS:
                names.append("lib")
    return names


def run_tests(options: argparse.Namespace, compiler: Path) -> list[str]:
    """Builds and runs the test programs, and returns the names of those that fail."""
    record = badr_cargo.ask_cargo(request(options, "test"))
    names = test_targets(record["graph"])
    unknown = [name for name in options.only if name not in names]
    if unknown:
        sys.exit(f"rust_fixpoint: no test target {', '.join(unknown)}, of: {', '.join(names)}")
    failed = []
    for name in options.only or names:
        program = options.work / "tests" / f"{name}{SUFFIX}"
        program.parent.mkdir(parents=True, exist_ok=True)
        picked = ["--lib"] if name == "lib" else ["--test", name]
        picked += ["--badc", str(compiler), "-o", str(program), "--exe", f"badc={compiler}"]
        args = request(options, "test", *picked)
        if not timed(args, record, f"tests of {name}"):
            failed.append(name)
            continue
        begin = time.monotonic()
        log = program.with_name(f"{name}.log")
        with log.open("wb") as out:
            os.environ["CARGO_MANIFEST_DIR"] = str(ROOT)
            code = cargo_test.run([str(program)], out)
        lines = log.read_text(errors="replace").splitlines()
        result = next((line for line in reversed(lines) if line.startswith("test result")), "no result")
        say(f"tests of {name}: rc={code} in {time.monotonic() - begin:.0f} s, {result}")
        if code != 0:
            failed.append(name)
            for line in lines:
                if line.endswith("FAILED") or line.startswith("cargo_test.py"):
                    say(f"  {line}")
    return failed


def self_test() -> None:
    def unit(kind: str, name: str, mode: str) -> dict:
        return {"mode": mode, "target": {"kind": [kind], "name": name}}

    units = [unit("lib", "badc", "test"), unit("test", "cli", "test"), unit("bin", "badc", "build")]
    assert test_targets({"units": units, "roots": [0, 1, 2]}) == ["lib", "cli"]
    options = argparse.Namespace(features="full", work=Path("w"), offline=True, badc_options=["-g"])
    args = request(options, "build", "--bin", "badc")
    assert (args.bin, args.features, args.badc_options) == ("badc", "full", ["-g"])
    flags = badr_cargo.selection(args)
    assert flags[-2:] == ["--locked", "--offline"] and "--profile" in flags


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return 0
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--badc", type=Path, required=True)
    parser.add_argument("--features", default="full rust")
    parser.add_argument("--stages", type=int, default=3, help="at most (default: 3)")
    parser.add_argument("--work", type=Path, default=ROOT / "target" / "rust-fixpoint")
    parser.add_argument("--offline", action="store_true", help="for Cargo")
    parser.add_argument("--tests", action="store_true")
    parser.add_argument("--only", action="append", default=[], metavar="NAME")
    argv = sys.argv[1:]
    split = argv.index("--") if "--" in argv else len(argv)
    options = parser.parse_args(argv[:split])
    options.badc_options = argv[split + 1 :]
    options.work, options.badc = options.work.resolve(), options.badc.resolve()
    os.chdir(ROOT)
    subprocess.run([str(options.badc), "--version"], check=True)
    compiler = stages(options)
    if compiler is None:
        return 1
    say(f"the program compiles itself to the same bytes: {compiler}")
    if not (options.tests or options.only):
        return 0
    failed = run_tests(options, compiler)
    say(f"failed: {', '.join(failed)}" if failed else "all tests pass")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
