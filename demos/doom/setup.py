#!/usr/bin/env python3
"""Fetch doomgeneric and Freedoom from the badc vendor-deps mirror.

doomgeneric is pinned at commit e257a095 of `ozkl/doomgeneric`; the asset
is a `git archive` of that commit, named after its author date and short
sha. Freedoom is the 0.13.0 release zip, of which only `freedoom1.wad` is
used. ``_fetch`` verifies each pinned sha256 before extraction. The DOOM
units and headers land under ``demos/doom/.cache/doomgeneric/`` and the
IWAD at ``demos/doom/.cache/freedoom1.wad``. See
``scripts/vendor_deps/README.md`` for the auth model.

Idempotent: an extraction is redone only when its archive changed. Output
is suppressed unless something fails -- pass ``-v`` to see every step.
"""

from __future__ import annotations

import argparse
import shutil
import sys
import tarfile
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "scripts" / "vendor_deps"))
import _fetch  # noqa: E402

RELEASE_TAG = "vendor-deps-v1"

DOOMGENERIC_COMMIT = "e257a09527062bfb986b6e5e0780839b6cbd5b71"
DOOMGENERIC_ASSET = f"doomgeneric-20261011-{DOOMGENERIC_COMMIT[:8]}.tar.gz"
DOOMGENERIC_SHA256 = "b04fef5c8f6d781f99f019639db7b4909b23387824df314f282a6ace665ec0ec"
DOOMGENERIC_PREFIX = f"doomgeneric-{DOOMGENERIC_COMMIT[:8]}/doomgeneric/"

FREEDOOM_VERSION = "0.13.0"
FREEDOOM_ASSET = f"freedoom-{FREEDOOM_VERSION}-3f9b264f.zip"
FREEDOOM_SHA256 = "3f9b264f3e3ce503b4fb7f6bdcb1f419d93c7b546f4df3e874dd878db9688f59"
FREEDOOM_MEMBER = f"freedoom-{FREEDOOM_VERSION}/freedoom1.wad"

CACHE = Path(__file__).resolve().parent / ".cache"
SRC = CACHE / "doomgeneric"
WAD = CACHE / "freedoom1.wad"


def extract_sources(tar_path: Path) -> None:
    """The `.c` and `.h` files of the archive's `doomgeneric/` directory,
    flat under SRC."""
    tmp = SRC.with_name(SRC.name + ".tmp")
    if tmp.exists():
        shutil.rmtree(tmp)
    tmp.mkdir(parents=True)
    with tarfile.open(tar_path, "r:gz") as tf:
        for member in tf.getmembers():
            rel = member.name[len(DOOMGENERIC_PREFIX):]
            if (not member.isfile() or not member.name.startswith(DOOMGENERIC_PREFIX)
                    or "/" in rel or not rel.endswith((".c", ".h"))):
                continue
            src = tf.extractfile(member)
            assert src is not None
            with src, (tmp / rel).open("wb") as out:
                shutil.copyfileobj(src, out)
    if SRC.exists():
        shutil.rmtree(SRC)
    tmp.rename(SRC)


def extract_wad(zip_path: Path) -> None:
    tmp = WAD.with_name(WAD.name + ".tmp")
    with zipfile.ZipFile(zip_path) as zf, zf.open(FREEDOOM_MEMBER) as src, \
            tmp.open("wb") as out:
        shutil.copyfileobj(src, out)
    tmp.replace(WAD)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args(argv)

    def log(msg: str) -> None:
        if args.verbose:
            print(msg, file=sys.stderr)

    CACHE.mkdir(parents=True, exist_ok=True)
    for asset, sha, out, extract in (
        (DOOMGENERIC_ASSET, DOOMGENERIC_SHA256, SRC, extract_sources),
        (FREEDOOM_ASSET, FREEDOOM_SHA256, WAD, extract_wad),
    ):
        archive = CACHE / asset
        _fetch.fetch_and_verify(RELEASE_TAG, asset, archive, sha, log)
        # The stamp names the archive the extraction came from.
        stamp = CACHE / f"{out.name}.from"
        if out.exists() and stamp.is_file() and stamp.read_text() == sha:
            continue
        log(f"extracting {asset}")
        stamp.unlink(missing_ok=True)
        extract(archive)
        stamp.write_text(sha)
    for need in (SRC / "doomgeneric.c", SRC / "d_main.c", WAD):
        if not need.is_file():
            sys.exit(f"setup: expected {need} after extraction")
    log(f"done -- {SRC}, {WAD}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
