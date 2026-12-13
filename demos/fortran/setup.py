#!/usr/bin/env python3
"""Clone the upstream Fortran libraries exercised by demos/fortran/smoke.py,
and fetch NIST's FORTRAN 77 test suite FCVS 2.1 into `src/fcvs/`, repacked by
scripts/vendor_deps/build_fcvs.py and mirrored on the vendor-deps release with
a pinned sha256."""

import os
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "src")
sys.path.insert(0, str(Path(HERE).parents[1] / "scripts" / "vendor_deps"))
import _fetch  # noqa: E402

RELEASE_TAG = "vendor-deps-v1"
FCVS_ASSET = "fcvs-2.1-3dde0db8.tar.gz"
FCVS_SHA256 = "3dde0db857b3ca5dab7b7c6704cd0ffb4f664f769263115ac8a3d5b757557a46"
FCVS_PREFIX = "fcvs21/"

REPOS = [
    ("lapack", "https://github.com/Reference-LAPACK/lapack.git"),
    ("minpack", "https://github.com/fortran-lang/minpack.git"),
    ("fftpack", "https://github.com/fortran-lang/fftpack.git"),
    ("quadpack", "https://github.com/jacobwilliams/quadpack.git"),
]


def fetch_fcvs() -> None:
    cache = Path(HERE) / ".cache"
    cache.mkdir(exist_ok=True)
    tar = cache / FCVS_ASSET
    _fetch.fetch_and_verify(RELEASE_TAG, FCVS_ASSET, tar, FCVS_SHA256,
                            lambda m: print(f"[setup] {m}"))
    dest = Path(SRC) / "fcvs"
    stamp = dest / ".asset"
    if stamp.is_file() and stamp.read_text() == FCVS_ASSET:
        return
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    with tarfile.open(tar, "r:gz") as tf:
        for m in tf.getmembers():
            if m.isreg() and m.name.startswith(FCVS_PREFIX):
                with tf.extractfile(m) as fsrc, open(dest / m.name[len(FCVS_PREFIX):], "wb") as fdst:
                    shutil.copyfileobj(fsrc, fdst)
    stamp.write_text(FCVS_ASSET)
    print(f"[setup] fcvs: {FCVS_ASSET} ready at {dest}")


def main() -> int:
    os.makedirs(SRC, exist_ok=True)
    for name, url in REPOS:
        dest = os.path.join(SRC, name)
        if os.path.isdir(dest):
            print(f"[setup] {name}: already present at {dest}")
            continue
        print(f"[setup] cloning {name} from {url}...")
        subprocess.run(["git", "clone", "--depth", "1", url, dest], check=True)
    fetch_fcvs()
    print("[setup] done.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
