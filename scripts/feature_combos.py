#!/usr/bin/env python3
"""Build the crate in every feature configuration a consumer can select:
the default, no features, no default features with every feature that
turns on no `std`, each feature of Cargo.toml alone on top of the default,
the per-language drivers, the examples, and all features. Warnings are errors. CI's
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

from build_drivers import DRIVERS

REPO_ROOT = Path(__file__).resolve().parents[1]


def feature_lists(manifest: str) -> dict[str, list[str]]:
    """Each feature of a Cargo.toml, in file order, and the entries of its list."""
    lists: dict[str, list[str]] = {}
    table = ""
    entry = ""
    for line in manifest.splitlines():
        line = line.split("#", 1)[0]
        header = re.match(r"\[([^\]]+)\]\s*$", line)
        if header:
            table = header.group(1)
            continue
        if table != "features":
            continue
        start = re.match(r"([A-Za-z0-9_-]+)\s*=", line)
        if start:
            entry = start.group(1)
            lists[entry] = []
        if entry:
            lists[entry] += re.findall(r'"([^"]+)"', line)
    return lists


def features(manifest: str) -> list[str]:
    """The features of a Cargo.toml, in file order, without `default` and
    the features `default` turns on: every row builds on the default."""
    lists = feature_lists(manifest)
    default = lists.get("default", [])
    return [n for n in lists if n != "default" and n not in default]


def std_free(manifest: str) -> list[str]:
    """The features that turn on no `std`: their lists, and those lists'
    features in turn, name only features of the manifest, none `std`."""
    lists = feature_lists(manifest)

    def free(name: str) -> bool:
        # The lower crates mirror our feature graph. An edge such as
        # badc_codegen/headers forwards the current feature to that crate.
        if name.startswith(("badc_codegen/", "badc_backend/")):
            return name.split("/", 1)[1] != "std"
        return name != "std" and name in lists and all(free(d) for d in lists[name])

    return [n for n in features(manifest) if free(n)]


def rows(manifest: str) -> list[tuple[str, list[str]]]:
    """Each configuration's name and its cargo command."""
    available = features(manifest)
    alone = [(f, ["check", "--lib", "--features", f]) for f in available]
    # Each binary includes the C driver. The isolated library checks above
    # omit CLI dispatch and the all-frontend build omits absent-language paths.
    drivers = [
        (name, ["check", "--bin", "badc", "--features", ",".join(selected.split())])
        for name, selected in DRIVERS.items()
        if name not in ("badc", "badx") and set(selected.split()).issubset(available)
    ]
    bare = ["check", "--no-default-features", "--lib"]
    free = std_free(manifest)
    return [
        ("default", ["build"]),
        ("no default features", bare),
        *([("no std, every other feature", [*bare, "--features", ",".join(free)])] if free else []),
        *alone,
        *drivers,
        ("examples", ["build", "--examples"]),
        ("all features", ["build", "--all-features"]),
    ]


def self_test() -> int:
    sample = (
        '[package]\nname = "x"\n[features]\n# default = ["no"]\n'
        'default = ["std"]\nstd = []\nlinker = ["emit", "headers"]\n'
        'full = [\n    "linker",\n    "emit",\n]\nemit = ["std"]\nheaders = ["badc_codegen/headers"]\n'
        '[dependencies]\nhashbrown = { version = "1", features = ["raw"] }\n'
    )
    got = features(sample)
    want = ["linker", "full", "emit", "headers"]
    if got != want:
        print(f"feature_combos self-test: {got} != {want}", file=sys.stderr)
        return 1
    if std_free(sample) != ["headers"]:
        print(f"feature_combos self-test: std-free {std_free(sample)}", file=sys.stderr)
        return 1
    names = [name for name, _ in rows(sample)]
    first = ["default", "no default features", "no std, every other feature"]
    if names[:3] != first or names[-1] != "all features":
        print(f"feature_combos self-test: rows {names}", file=sys.stderr)
        return 1
    manifest = (REPO_ROOT / "Cargo.toml").read_text()
    real = features(manifest)
    plan = dict(rows(manifest))
    for name, selected in DRIVERS.items():
        expected = ["check", "--bin", "badc", "--features", ",".join(selected.split())]
        if name not in ("badc", "badx") and plan.get(name) != expected:
            print(f"feature_combos self-test: missing driver {name}", file=sys.stderr)
            return 1
    if "linker" not in real or "std" in real or "default" in real:
        print(f"feature_combos self-test: Cargo.toml rows {real}", file=sys.stderr)
        return 1
    free = std_free(manifest)
    if "zig" not in free or "linker" in free or "codegen_test" in free:
        print(f"feature_combos self-test: Cargo.toml std-free {free}", file=sys.stderr)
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
