#!/usr/bin/env python3
"""Clone the upstream Fortran libraries exercised by demos/fortran/smoke.py."""

import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "src")

REPOS = [
    ("lapack", "https://github.com/Reference-LAPACK/lapack.git"),
    ("minpack", "https://github.com/fortran-lang/minpack.git"),
    ("fftpack", "https://github.com/fortran-lang/fftpack.git"),
    ("quadpack", "https://github.com/jacobwilliams/quadpack.git"),
]


def main() -> int:
    os.makedirs(SRC, exist_ok=True)
    for name, url in REPOS:
        dest = os.path.join(SRC, name)
        if os.path.isdir(dest):
            print(f"[setup] {name}: already present at {dest}")
            continue
        print(f"[setup] cloning {name} from {url}...")
        subprocess.run(["git", "clone", "--depth", "1", url, dest], check=True)
    print("[setup] done.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
