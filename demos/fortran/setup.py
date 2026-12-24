#!/usr/bin/env python3
"""Fetch the upstream Fortran libraries demos/fortran/smoke.py builds into
`src/`, packed at pinned commits by scripts/vendor_deps/build_fortran_libs.py,
and NIST's FORTRAN 77 test suite FCVS 2.1 into `src/fcvs/`, repacked by
scripts/vendor_deps/build_fcvs.py. Both are mirrored on the vendor-deps
release with a pinned sha256."""

import os
import shutil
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

LIBS_ASSET = "fortran-libs-20261213-d1dbc854.tar.gz"
LIBS_SHA256 = "d1dbc85464018efbef7cc5efdf02541c6e7898ec25f5172d8cccbfa5967d1746"
LIBS = ("lapack", "minpack", "fftpack", "quadpack")


def fetch_libs() -> None:
    cache = Path(HERE) / ".cache"
    cache.mkdir(exist_ok=True)
    tar = cache / LIBS_ASSET
    _fetch.fetch_and_verify(RELEASE_TAG, LIBS_ASSET, tar, LIBS_SHA256,
                            lambda m: print(f"[setup] {m}"))
    src = Path(SRC)
    stamp = src / ".libs-asset"
    if stamp.is_file() and stamp.read_text() == LIBS_ASSET:
        return
    for name in LIBS:
        shutil.rmtree(src / name, ignore_errors=True)
    with tarfile.open(tar, "r:gz") as tf:
        for m in tf.getmembers():
            if m.isreg() and m.name.split("/", 1)[0] in LIBS:
                dst = src / m.name
                dst.parent.mkdir(parents=True, exist_ok=True)
                with tf.extractfile(m) as fsrc, open(dst, "wb") as fdst:
                    shutil.copyfileobj(fsrc, fdst)
    stamp.write_text(LIBS_ASSET)
    print(f"[setup] {', '.join(LIBS)}: {LIBS_ASSET} ready at {src}")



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
    fetch_libs()
    fetch_fcvs()
    print("[setup] done.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
