#!/usr/bin/env python3
"""Fetch the pinned pure-Zig libraries into ``demos/zig/src/``.

Each library is the GitHub archive of a pinned commit, mirrored on the
vendor-deps release and checked against its sha256 before it is unpacked
into ``src/<name>``, so ``demos/zig/smoke.py`` reproduces exact pass counts
across runs. Idempotent: a tree unpacked from the pinned archive is kept.
Pass ``-v`` to log every step.
"""

from __future__ import annotations

import argparse
import shutil
import sys
import tarfile
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

ZIG_DIR = Path(__file__).resolve().parent
SRC_ROOT = ZIG_DIR / "src"
CACHE = ZIG_DIR / ".cache"
sys.path.insert(0, str(ZIG_DIR.parents[1] / "scripts" / "vendor_deps"))
import _fetch  # noqa: E402

RELEASE_TAG = "vendor-deps-v1"


@dataclass(frozen=True)
class Pin:
    name: str
    repo: str  # GitHub owner/name
    sha: str  # upstream commit
    version: str  # the commit's author date, or the release it tags
    sha256: str  # of the archive

    @property
    def asset(self) -> str:
        return f"{self.name}-{self.version}-{self.sha[:8]}.tar.gz"

    @property
    def url(self) -> str:
        return f"https://github.com/{self.repo}/archive/{self.sha}.tar.gz"


LIBRARIES: list[Pin] = [
    Pin("uuid-zig", "r4gus/uuid-zig", "e9baee2dfd30f6b73ceb501294ed406cd5ade40a", "20261020",
        "1ed9f4bb5fd3e84ec501f84ca1feefcebf2241546f91f5c11ec882724b953361"),
    Pin("zig-toml", "sam701/zig-toml", "9a208ed4793f7eed243194aa8e189265dd9e8f74", "20261203",
        "782f817a9dec24ae5c6fa1d15a48d80ad2beaa86b8d45baa7439a2b6c98d6c31"),
    Pin("zig-string", "JakubSzark/zig-string", "dd08a9de08da371831797b06d330e14d2338a416", "20260624",
        "5c08844b625e33aabfc96460a5ceb8401803a3cd200c748dc90b5468122bb500"),
    Pin("zmath", "zig-gamedev/zmath", "43250209495cfb8a1a8d56c2977c563139c6eafe", "20261021",
        "0f84e1144232f60d08746f0ae6349da3e7903be9358a20046b33508985d8f044"),
    Pin("mvzr", "mnemnion/mvzr", "7fa5930dc069b9294e686b1c96cca0aad3247f5a", "20261125",
        "2e8bf2d4c7a79cefe8cc31371b911bac95dee759f812b6492183e4dfd8d93739"),
    Pin("zig-args", "ikskuh/zig-args", "ad3c89ecdb2979b8b5d52b43b78e79bf51293235", "20260708",
        "73286a88ef92ab75a236cec0afad42c5a35b9027dc5f6166b8e5d0e94d317910"),
    Pin("zig-clap", "Hejsil/zig-clap", "d7b9b5727f2ad156144a889141b14bbfc45de687", "20261110",
        "7af80d2d52e9205031d15a297ffa9fb837c87349178784d00d5e13fd6842dfd3"),
    Pin("zalgebra", "kooparse/zalgebra", "b5ebfef29a76fffdf1bc5424ac4c9f49fe323df2", "20261014",
        "5c1707d08067ffc95e23baa3e64b12022d13bbd818e553a5c535241579c836ec"),
    Pin("zig-datetime", "frmdstryr/zig-datetime", "f0533643245419b5b967679365ab8d56a472c40e", "20260309",
        "b7089fb35064edae8dbeac22f4311c443c9b2019c5ff712ff3b3908973a36cb8"),
]


def install(pin: Pin, dst: Path, log: Callable[[str], None]) -> None:
    """Unpack `pin`'s archive into `dst` unless `dst` already holds it. The
    stamp beside `dst` names the archive's sha256 once the tree is complete."""
    stamp = dst.parent / f".{dst.name}.sha256"
    if dst.is_dir() and stamp.is_file() and stamp.read_text().strip() == pin.sha256:
        log(f"zig setup: {pin.name} already at {pin.sha[:10]}")
        return
    CACHE.mkdir(parents=True, exist_ok=True)
    archive = CACHE / pin.asset
    _fetch.fetch_and_verify(RELEASE_TAG, pin.asset, archive, pin.sha256, log, fallback_url=pin.url)
    stamp.unlink(missing_ok=True)
    tmp = dst.parent / f".tmp-{dst.name}"
    shutil.rmtree(tmp, ignore_errors=True)
    tmp.mkdir(parents=True)
    log(f"zig setup: unpacking {pin.asset}")
    with tarfile.open(archive, "r:gz") as tf:
        tf.extractall(tmp, filter="data")
    top = tmp / f"{pin.repo.split('/')[1]}-{pin.sha}"
    if not top.is_dir():
        sys.exit(f"zig setup: {pin.asset} holds no {top.name}/")
    shutil.rmtree(dst, ignore_errors=True)
    top.rename(dst)
    shutil.rmtree(tmp)
    stamp.write_text(pin.sha256 + "\n")


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args(argv)

    def log(msg: str) -> None:
        if args.verbose:
            print(msg)

    SRC_ROOT.mkdir(parents=True, exist_ok=True)
    for pin in LIBRARIES:
        install(pin, SRC_ROOT / pin.name, log)
    log(f"zig setup: all {len(LIBRARIES)} libraries ready under {SRC_ROOT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
