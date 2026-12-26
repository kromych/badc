#!/usr/bin/env python3
"""Check that the lower crates build independently of every frontend."""

import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main() -> None:
    for package in ("badc_codegen", "badc_backend"):
        for features in (["--no-default-features"], ["--features", "full"]):
            subprocess.run(
                ["cargo", "check", "--locked", "--lib", "-p", package, *features],
                cwd=ROOT,
                check=True,
            )

    # An independent consumer can enable more features on a lower
    # crate. Cargo unifies those features without changing the driver.
    for features in (
        "native-emit,badc_backend/full",
        "badc_backend/linker,badc_codegen/full",
        "native-emit,target-wasm,badc_codegen/full",
    ):
        subprocess.run(
            ["cargo", "check", "--locked", "--lib", "-p", "badc",
             "--no-default-features", "--features", features],
            cwd=ROOT,
            check=True,
        )


if __name__ == "__main__":
    main()
