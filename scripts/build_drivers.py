#!/usr/bin/env python3
"""Build the release drivers. Each invocation of Cargo selects its own frontends."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import subprocess

from frontend_checks import FEATURES

DRIVERS = {
    "badc": "full",
    "badz": "full zig",
    "badh": "full hare",
    "badf": "full fortran",
    "badc3": "full c3",
    "badm2": "full modula2",
    "badr": "full rust",
    "badx": FEATURES,
}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("drivers", nargs="*", help="default: " + " ".join(DRIVERS))
    parser.add_argument("--target")
    parser.add_argument("--target-dir", type=Path, default=Path("target/drivers"))
    parser.add_argument("--out", type=Path, default=Path("out"))
    parser.add_argument("--profile", choices=["dev", "release", "dist"], default="release")
    parser.add_argument("--sets", type=Path, help="directory containing runtime-sets and runtime-sets-x")
    args = parser.parse_args()
    names = args.drivers or list(DRIVERS)
    for name in names:
        if name not in DRIVERS:
            parser.error(f"unknown driver {name!r}")
    args.out.mkdir(parents=True, exist_ok=True)
    if args.sets:
        # Only the badc with all frontends writes the parsed library of Rust.
        for image in (args.sets / "runtime-sets-x").glob("*/*.img"):
            shutil.copy2(image, args.sets / "runtime-sets" / image.parent.name)
    target = ["--target", args.target] if args.target else []
    windows = "windows" in args.target if args.target else os.name == "nt"
    suffix = ".exe" if windows else ""
    profile_dir = "debug" if args.profile == "dev" else args.profile
    binary = args.target_dir / (args.target or "") / profile_dir / ("badc" + suffix)
    for name in names:
        features = DRIVERS[name]
        env = os.environ.copy()
        if args.sets:
            # Fortran is the only optional frontend with additional runtime units.
            pool = "runtime-sets-x" if "fortran" in features.split() else "runtime-sets"
            env["BADC_RUNTIME_SETS"] = str((args.sets / pool).resolve())
        subprocess.run([
            "cargo", "build", "--locked", "--bin", "badc", "--features", features,
            "--profile", args.profile, "--target-dir", args.target_dir, *target,
        ], env=env, check=True)
        driver = args.out / (name + suffix)
        shutil.copy2(binary, driver)
        if args.sets:
            subprocess.run([driver.resolve(), "--verify-runtime-sets"], check=True)


if __name__ == "__main__":
    main()
