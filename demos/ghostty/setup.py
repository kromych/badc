#!/usr/bin/env python3
"""Fetch Ghostty 1.4.0 and what its terminal core is built from into ``demos/ghostty/src/``.

Ghostty is the GitHub archive of the release's tagged commit. The packages
are those its ``build.zig.zon`` files name, as the GitHub archives of their
repositories, and the Zig standard library is that of Zig 0.17.1, the version
the release is built with. Each is checked against its sha256 before it is
unpacked; the vendor-deps release serves them, and GitHub while it lacks one.
Idempotent: a tree unpacked from the pinned archive is kept. Pass ``-v`` to log
every step.
"""

from __future__ import annotations

import argparse
import shutil
import sys
import tarfile
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

DEMO_DIR = Path(__file__).resolve().parent
SRC_ROOT = DEMO_DIR / "src"
CACHE = DEMO_DIR / ".cache"
sys.path.insert(0, str(DEMO_DIR.parents[1] / "scripts" / "vendor_deps"))
import _fetch  # noqa: E402

RELEASE_TAG = "vendor-deps-v1"
GHOSTTY_COMMIT = "83fb95624b0439ee660c2679b43b38c8b63769cd"
ZIG_COMMIT = "be248cc1fdc3cc654f9ec8ba68514bcb93b204fe"


@dataclass(frozen=True)
class Pin:
    name: str  # the directory under src/
    asset: str  # the archive's name on the vendor-deps release
    url: str
    sha256: str
    members: tuple[str, ...] = ()  # the directories needed, all when empty


PINS: list[Pin] = [
    Pin("ghostty", "ghostty-1.4.0-83fb9562.tar.gz",
        f"https://github.com/ghostty-org/ghostty/archive/{GHOSTTY_COMMIT}.tar.gz",
        "7759929eadaddf602d6fd5ad6b3403d854b91b7083975cd984bb525bc8275187"),
    Pin("zig", "zig-0.17.1-be248cc1.tar.gz",
        f"https://github.com/ziglang/zig/archive/{ZIG_COMMIT}.tar.gz",
        "7b967c32bc38d13d8452049a6d2bc46573e372e82013b9bbe941d8c171d4cc8a",
        ("lib/std", "lib/compiler")),
    Pin("uucode", "ghostty-uucode-0.2.0-ea621497.tar.gz",
        "https://github.com/jacobsandlund/uucode/archive/ea62149739404a73c202b48a33bf6dd2af4bd9b0.tar.gz",
        "f37c4071a217853450d084cb9c12b6d4b68f887eb9cb42fe77a84f86056eacbf"),
    Pin("wuffs", "ghostty-wuffs-7411f488.tar.gz",
        "https://github.com/google/wuffs-mirror-release-c/archive/7411f488fe2e2c205c3d3b3d28638b7356522930.tar.gz",
        "b997ca9d2d46ceb0047480fe9ee2aecb9a01a9664d450d7e1d087de2f102b468"),
    Pin("pixels", "ghostty-pixels-d843c271.tar.gz",
        "https://github.com/make-github-pseudonymous-again/pixels/archive/d843c2714d32e15b48b8d7eeb480295af537f877.tar.gz",
        "55e83b16d091082502bf149bf457f31f42092c5982650e3ffbae7b48871bf11a"),
]


def install(pin: Pin, log: Callable[[str], None]) -> None:
    """Unpack `pin`'s archive into `src/<name>` unless it is there. The stamp
    beside it names the archive's sha256 once the tree is complete."""
    dst = SRC_ROOT / pin.name
    stamp = SRC_ROOT / f".{pin.name}.sha256"
    if dst.is_dir() and stamp.is_file() and stamp.read_text().strip() == pin.sha256:
        log(f"ghostty setup: {pin.name} is there")
        return
    CACHE.mkdir(parents=True, exist_ok=True)
    archive = CACHE / pin.asset
    _fetch.fetch_and_verify(RELEASE_TAG, pin.asset, archive, pin.sha256, log, fallback_url=pin.url)
    stamp.unlink(missing_ok=True)
    tmp = SRC_ROOT / f".tmp-{pin.name}"
    shutil.rmtree(tmp, ignore_errors=True)
    tmp.mkdir(parents=True)
    log(f"ghostty setup: unpacking {pin.asset}")
    with tarfile.open(archive, "r:gz") as tf:
        tf.extractall(tmp, members=wanted(tf, pin.members), filter="data")
    # An archive holds one directory, or the files themselves.
    entries = [p for p in tmp.iterdir() if p.name != "pax_global_header"]
    top = entries[0] if len(entries) == 1 and entries[0].is_dir() else tmp
    shutil.rmtree(dst, ignore_errors=True)
    top.rename(dst)
    shutil.rmtree(tmp, ignore_errors=True)
    stamp.write_text(pin.sha256 + "\n")


def wanted(tf: tarfile.TarFile, dirs: tuple[str, ...]):
    """The members under `dirs` of the archive's one directory."""
    for m in tf:
        inner = m.name.partition("/")[2]
        if not dirs or any(inner == d or inner.startswith(d + "/") for d in dirs):
            yield m


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args(argv)

    def log(msg: str) -> None:
        if args.verbose:
            print(msg)

    SRC_ROOT.mkdir(parents=True, exist_ok=True)
    for pin in PINS:
        install(pin, log)
    log(f"ghostty setup: {len(PINS)} trees ready under {SRC_ROOT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
