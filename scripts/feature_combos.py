#!/usr/bin/env python3
"""Build the crate in every feature configuration a consumer can select:
the default, no features, each feature of Cargo.toml alone on top of the
default, the examples, and all features. Warnings are errors. CI's
`feature combos` job runs this, and so do the local gate's Linux lanes:
every other local build is `full` or `--all-features`, where an item only
a slimmer build leaves unused is still used.

    python3 scripts/feature_combos.py [--list] [--self-test]

The rows are read from Cargo.toml, so a new feature has one. A `--lib`
row is checked, not built: nothing links it, and sixteen debug builds
took 15 GB. The builds go to their own target directory, with no debug
info and no incremental cache: their flags differ from the tree's other
builds, which would otherwise be rebuilt after them.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import time
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]


def features(manifest: str) -> list[str]:
    """The features of a Cargo.toml, in file order, without `default` and
    the features `default` turns on: every row builds on the default."""
    names: list[str] = []
    default: list[str] = []
    table = ""
    entry = ""
    for line in manifest.splitlines():
        header = re.match(r"\[([^\]]+)\]\s*$", line)
        if header:
            table = header.group(1)
            continue
        if table != "features":
            continue
        start = re.match(r"([A-Za-z0-9_-]+)\s*=", line)
        if start:
            entry = start.group(1)
            if entry != "default":
                names.append(entry)
        if entry == "default":
            default += re.findall(r'"([^"]+)"', line)
    return [n for n in names if n not in default]


def rows(manifest: str) -> list[tuple[str, list[str]]]:
    """Each configuration's name and its cargo command."""
    alone = [(f, ["check", "--lib", "--features", f]) for f in features(manifest)]
    return [
        ("default", ["build"]),
        ("no default features", ["check", "--no-default-features", "--lib"]),
        *alone,
        ("examples", ["build", "--examples"]),
        ("all features", ["build", "--all-features"]),
    ]


def self_test() -> int:
    sample = (
        '[package]\nname = "x"\n[features]\n# default = ["no"]\n'
        'default = ["std"]\nstd = []\nlinker = ["emit", "headers"]\n'
        'full = [\n    "linker",\n    "emit",\n]\nemit = ["std"]\nheaders = []\n'
        '[dependencies]\nhashbrown = { version = "1", features = ["raw"] }\n'
    )
    got = features(sample)
    want = ["linker", "full", "emit", "headers"]
    if got != want:
        print(f"feature_combos self-test: {got} != {want}", file=sys.stderr)
        return 1
    names = [name for name, _ in rows(sample)]
    if names[:2] != ["default", "no default features"] or names[-1] != "all features":
        print(f"feature_combos self-test: rows {names}", file=sys.stderr)
        return 1
    real = features((REPO_ROOT / "Cargo.toml").read_text())
    if "linker" not in real or "std" in real or "default" in real:
        print(f"feature_combos self-test: Cargo.toml rows {real}", file=sys.stderr)
        return 1
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--list", action="store_true", help="print the rows and exit")
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    plan = rows((REPO_ROOT / "Cargo.toml").read_text())
    if args.list:
        for name, cargo_args in plan:
            print(f"{name}: cargo {' '.join(cargo_args)} --locked")
        return 0
    env = dict(os.environ)
    env.setdefault("RUSTFLAGS", "-D warnings")
    env.setdefault("CARGO_TARGET_DIR", str(REPO_ROOT / "target" / "feature-combos"))
    env.setdefault("CARGO_PROFILE_DEV_DEBUG", "0")
    # One build per configuration: the incremental cache took 2.9 GB.
    env.setdefault("CARGO_INCREMENTAL", "0")
    failed = []
    for name, cargo_args in plan:
        start = time.monotonic()
        cmd = ["cargo", *cargo_args, "--locked", "--quiet"]
        rc = subprocess.run(cmd, cwd=REPO_ROOT, env=env).returncode
        verdict = "ok" if rc == 0 else f"FAILED (rc={rc})"
        print(f"feature combos: {name}: {verdict} in {time.monotonic() - start:.0f}s", flush=True)
        if rc != 0:
            failed.append(name)
    for name in failed:
        print(f"feature combos failed: {name}", file=sys.stderr)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
