#!/usr/bin/env python3
"""Fetch the Modula-2 sources demos/modula2/smoke.py runs through badc.

Four subsets packed by scripts/vendor_deps/build_m2_subset.py and mirrored
on the vendor-deps release: gcc 14.2.0's gm2 testsuite with its PIM and ISO
libraries, the Amsterdam Compiler Kit 6.0pre5's Modula-2 library and test
programs, gcc 16.2.0's Modula-2 to C translator mc with the parser
generator and library modules it is built from, and gcc 14.2.0's gm2
run-time library libgm2. After this runs, `demos/modula2/src/gm2/`,
`demos/modula2/src/ack/`, `demos/modula2/src/mc/` and
`demos/modula2/src/libgm2/` hold them. `_fetch` checks each pinned sha256
before extraction.

Idempotent: safe to call before each smoke run. Pass `-v` to see every step.
"""

from __future__ import annotations

import argparse
import shutil
import sys
import tarfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "scripts" / "vendor_deps"))
import _fetch  # noqa: E402

RELEASE_TAG = "vendor-deps-v1"
# (asset, sha256, prefix inside the tarball, directory under src/)
ASSETS = (
    (
        "gm2-suite-14.2.0-4a6cc447.tar.gz",
        "4a6cc44707f61ba1a1cffa3350dd627146478cb6efca5e49d8c24f2d79ab6957",
        "gm2-subset",
        "gm2",
    ),
    (
        "ack-m2-6.0pre5-1b6ad9c6.tar.gz",
        "1b6ad9c611a4d2fb2516b532326fd65585e1e4656db2f121ece4d1f6a35100fd",
        "ack-m2-subset",
        "ack",
    ),
    (
        "gm2-mc-16.2.0-bbc78dd9.tar.gz",
        "bbc78dd9a682cfcdcf04c549e735a6a77b8e3b6c0b68020a371adced72e06ebd",
        "gm2-mc-subset",
        "mc",
    ),
    (
        "gm2-libgm2-14.2.0-256a5536.tar.gz",
        "256a5536f9defd512bd2bc4815b8b903c4acd4b9054ccc97d3a58859667b1a8b",
        "gm2-libgm2-subset",
        "libgm2",
    ),
)

M2_DIR = Path(__file__).resolve().parent
SRC_ROOT = M2_DIR / "src"


def _extract(tar_path: Path, prefix: str, dst_root: Path) -> None:
    if dst_root.exists():
        shutil.rmtree(dst_root)
    dst_root.mkdir(parents=True)
    with tarfile.open(tar_path, "r:gz") as tf:
        for member in tf.getmembers():
            name = member.name
            if not name.startswith(prefix + "/"):
                continue
            rel = name[len(prefix) + 1 :]
            target = dst_root / rel
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
            elif member.isreg():
                target.parent.mkdir(parents=True, exist_ok=True)
                with tf.extractfile(member) as fsrc, open(target, "wb") as fdst:
                    shutil.copyfileobj(fsrc, fdst)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args(argv)
    log = (lambda m: print(f"modula2 setup: {m}")) if args.verbose else (lambda _m: None)
    cache = M2_DIR / ".cache"
    cache.mkdir(exist_ok=True)
    for asset, sha, prefix, sub in ASSETS:
        tar = cache / asset
        _fetch.fetch_and_verify(RELEASE_TAG, asset, tar, sha, log)
        stamp = SRC_ROOT / sub / ".asset"
        if not stamp.is_file() or stamp.read_text() != asset:
            _extract(tar, prefix, SRC_ROOT / sub)
            stamp.write_text(asset)
        log(f"{asset} ready at {SRC_ROOT / sub}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
