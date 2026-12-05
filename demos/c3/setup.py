#!/usr/bin/env python3
"""Fetch the pinned c3c (C3 compiler) source archive from the vendor-deps mirror.

After this runs, ``demos/c3/src/`` holds the upstream C3 compiler source tree
(``src/``, ``dependencies/``, ``lib/``, ``resources/``, and ``test/``), ready
for ``demos/c3/smoke.py`` to build and test through badc.

Pulls from the ``kromych/badc`` GitHub release rather than github.com directly
to avoid network-flake noise in CI. ``_fetch`` verifies the pinned sha256
before extraction. See ``scripts/vendor_deps/README.md`` for the auth model.

Idempotent: safe to call before each smoke run. Pass ``-v`` to see every step.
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

VERSION = "20261130"
UPSTREAM_SHA = "119c67b02e88439d42c081fea62d40c727ca8265"
SRC_ASSET = f"c3c-{VERSION}-{UPSTREAM_SHA[:8]}.tar.gz"
SRC_SHA256 = "fc230edf52d85606bf32942416c1982b8d0ff1346b4eb4c8d6e0979c239b953a"
RELEASE_TAG = "vendor-deps-v1"
STAMP_VALUE = f"{VERSION}-{UPSTREAM_SHA[:8]}"

C3_DIR = Path(__file__).resolve().parent
SRC_ROOT = C3_DIR / "src"


def _extract(tar_path: Path, prefix: str, dst_root: Path) -> None:
    """Replace ``dst_root`` with the ``prefix/`` subtree of ``tar_path``."""
    if dst_root.exists():
        shutil.rmtree(dst_root)
    dst_root.mkdir(parents=True)
    symlinks: list[tuple[Path, str]] = []
    with tarfile.open(tar_path, "r:gz") as tf:
        for member in tf.getmembers():
            name = member.name
            if not name.startswith(prefix + "/"):
                continue
            rel = name[len(prefix) + 1 :]
            if not rel:
                continue
            target = dst_root / rel
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
            elif member.isreg():
                target.parent.mkdir(parents=True, exist_ok=True)
                with tf.extractfile(member) as fsrc, open(target, "wb") as fdst:
                    shutil.copyfileobj(fsrc, fdst)
                if sys.platform != "win32":
                    target.chmod(member.mode)
            elif member.issym():
                symlinks.append((target, member.linkname))
    for target, linkname in symlinks:
        target.parent.mkdir(parents=True, exist_ok=True)
        if target.exists() or target.is_symlink():
            target.unlink()
        try:
            target.symlink_to(linkname)
        except OSError:
            # Windows without Developer Mode may forbid symlinks; copy target
            # if it resolves inside dst_root.
            src_target = (target.parent / linkname).resolve()
            if src_target.is_file():
                shutil.copy2(src_target, target)
    (dst_root / ".badc-c3-stamp").write_text(STAMP_VALUE + "\n", encoding="utf-8")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args(argv)
    log = (lambda m: print(f"c3 setup: {m}")) if args.verbose else (lambda _m: None)

    stamp = SRC_ROOT / ".badc-c3-stamp"
    if stamp.is_file() and stamp.read_text(encoding="utf-8").strip() == STAMP_VALUE:
        log(f"c3c {STAMP_VALUE} already extracted at {SRC_ROOT}")
        return 0

    cache = C3_DIR / ".cache"
    cache.mkdir(exist_ok=True)
    src_tar = cache / SRC_ASSET
    _fetch.fetch_and_verify(RELEASE_TAG, SRC_ASSET, src_tar, SRC_SHA256, log)
    _extract(src_tar, f"c3c-{UPSTREAM_SHA}", SRC_ROOT)
    log(f"c3c {STAMP_VALUE} source ready at {SRC_ROOT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
