#!/usr/bin/env python3
"""Fetch harec, QBE, and the Hare standard library from the vendor-deps mirror.

Pins:
  - harec 0.26.3 (C11 bootstrap compiler, 39-test suite, minimal runtime)
  - qbe 1.3 (C99 compiler backend, 76-test SSA suite)
  - hare 0.26.3 (Hare standard library and build driver)

Each asset is verified against its pinned sha256 before extraction into
``demos/hare/.cache/``, and the patches under ``patches/`` are applied to it:
harec emits Mach-O sections for an ``<arch>-darwin`` target and carries a
Darwin test runtime, QBE writes an Apple section name unquoted, and the
standard library and ``cmd/hare`` gain a ``darwin`` platform. Exits with
status ``MISSING_ASSET`` when the release does not carry an asset yet; the
smoke reports that as a skip.
"""

from __future__ import annotations

import argparse
import hashlib
import shutil
import subprocess
import sys
import tarfile
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO_ROOT / "scripts" / "vendor_deps"))
import _fetch  # noqa: E402

RELEASE_TAG = "vendor-deps-v1"
MISSING_ASSET = 3
PATCHES = Path(__file__).resolve().parent / "patches"


@dataclass(frozen=True)
class Archive:
    name: str
    version: str
    ext: str
    sha256: str
    src_dirname: str
    markers: tuple[str, ...]
    patches: tuple[str, ...] = ()

    @property
    def asset(self) -> str:
        return f"{self.name}-{self.version}-{self.sha256[:8]}{self.ext}"


HAREC = Archive(
    name="harec",
    version="0.26.3",
    ext=".tar.gz",
    sha256="524473dd26b27dd9b0ce895d4658d3969ffd646ae7fbc0164b36d6cbe5b5a94e",
    src_dirname="harec-0.26.3",
    markers=("Makefile", "src/main.c", "rt/hare.sc", "tests/run"),
    patches=("harec-mach-o.patch", "harec-darwin-rt.patch"),
)
QBE = Archive(
    name="qbe",
    version="1.3",
    ext=".tar.xz",
    sha256="d587905d620dc5e1d2bfa7c2cc642b9b837aa89a3188c6e37b53d756cf66e320",
    src_dirname="qbe-1.3",
    markers=("Makefile", "main.c", "amd64/emit.c", "arm64/emit.c"),
    patches=("qbe-apple-section.patch",),
)
HARE = Archive(
    name="hare",
    version="0.26.3",
    ext=".tar.gz",
    sha256="dcf1d7153df834715fd9a18cfc5fabf2eb2076db9c46833668d57f2622f8eb19",
    src_dirname="hare-0.26.3",
    markers=("Makefile", "makefiles/linux.x86_64.mk", "makefiles/linux.aarch64.mk"),
    patches=("hare-darwin.patch", "hare-windows.patch"),
)
ARCHIVES = (HAREC, QBE, HARE)


def asset_is_published(asset: str) -> bool:
    if _fetch._token():
        return _fetch._api_asset_url(RELEASE_TAG, asset, required=False) is not None
    url = f"https://github.com/{_fetch.REPO}/releases/download/{RELEASE_TAG}/{asset}"
    try:
        with _fetch._urlopen_retry(
            lambda: urllib.request.urlopen(urllib.request.Request(url, method="HEAD"))
        ):
            return True
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return False
        raise


def patch_stamp(arc: Archive) -> str:
    """The digest of the patches `arc` takes, which its extracted tree records."""
    h = hashlib.sha256()
    for name in arc.patches:
        h.update((PATCHES / name).read_bytes())
    return h.hexdigest()


def patch_tool() -> str:
    """`patch` on PATH, else the one Git for Windows ships beside git."""
    found = shutil.which("patch")
    git = shutil.which("git")
    if found is None and git is not None:
        bundled = Path(git).resolve().parent.parent / "usr" / "bin" / "patch.exe"
        if bundled.is_file():
            found = str(bundled)
    if found is None:
        sys.exit("setup: no `patch` on PATH or beside Git for Windows")
    return found


def apply_patches(src: Path, arc: Archive, log) -> None:
    tool = patch_tool()
    for name in arc.patches:
        r = subprocess.run(
            [tool, "-s", "-N", "-E", "-p1", "-d", str(src), "-i", str(PATCHES / name)],
            capture_output=True, text=True,
        )
        if r.returncode != 0:
            sys.exit(f"setup: {name} does not apply to {src}:\n{r.stdout}{r.stderr}")
        log(f"patched {name}")
    (src / ".badc-patches").write_text(patch_stamp(arc))


def ensure_one(cache: Path, arc: Archive, log) -> int:
    tar_path = cache / arc.asset
    cached = tar_path.is_file() and _fetch.sha256_of(tar_path) == arc.sha256
    if not cached and not asset_is_published(arc.asset):
        print(
            f"setup: asset {arc.asset} is not on release {RELEASE_TAG} of {_fetch.REPO}",
            file=sys.stderr,
        )
        return MISSING_ASSET
    _fetch.fetch_and_verify(RELEASE_TAG, arc.asset, tar_path, arc.sha256, log)

    src = cache / arc.src_dirname
    stamp = src / ".badc-patches"
    patched = not arc.patches or (stamp.is_file() and stamp.read_text() == patch_stamp(arc))
    if cached and patched and all((src / m).is_file() for m in arc.markers):
        log(f"cached -- {src}")
        return 0
    if src.exists():
        shutil.rmtree(src)
    log(f"extracting {arc.asset}")
    with tarfile.open(tar_path, "r:*") as tf:
        tf.extractall(cache)
    for m in arc.markers:
        if not (src / m).is_file():
            sys.exit(f"setup: expected {src}/{m} after extraction")
    apply_patches(src, arc, log)
    log(f"done -- {src}")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args(argv)

    def log(msg: str) -> None:
        if args.verbose:
            print(msg, file=sys.stderr)

    cache = Path(__file__).resolve().parent / ".cache"
    cache.mkdir(parents=True, exist_ok=True)
    for arc in ARCHIVES:
        rc = ensure_one(cache, arc, log)
        if rc != 0:
            return rc
    return 0


if __name__ == "__main__":
    sys.exit(main())
