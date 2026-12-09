#!/usr/bin/env python3
"""Fetch the pinned pure-Zig libraries into ``demos/zig/src/``.

Each repository is cloned/fetched at a pinned commit SHA so ``demos/zig/smoke.py``
reproduces exact pass counts across runs. Idempotent: already-pinned checkouts
are skipped. Pass ``-v`` to log every step.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

ZIG_DIR = Path(__file__).resolve().parent
SRC_ROOT = ZIG_DIR / "src"

LIBRARIES: list[tuple[str, str, str]] = [
    ("uuid-zig", "https://github.com/r4gus/uuid-zig.git", "e9baee2dfd30f6b73ceb501294ed406cd5ade40a"),
    ("zig-toml", "https://github.com/sam701/zig-toml.git", "9a208ed4793f7eed243194aa8e189265dd9e8f74"),
    ("zig-string", "https://github.com/JakubSzark/zig-string.git", "dd08a9de08da371831797b06d330e14d2338a416"),
    ("zmath", "https://github.com/zig-gamedev/zmath.git", "43250209495cfb8a1a8d56c2977c563139c6eafe"),
    ("mvzr", "https://github.com/mnemnion/mvzr.git", "7fa5930dc069b9294e686b1c96cca0aad3247f5a"),
    ("zig-args", "https://github.com/ikskuh/zig-args.git", "ad3c89ecdb2979b8b5d52b43b78e79bf51293235"),
    ("zig-clap", "https://github.com/Hejsil/zig-clap.git", "d7b9b5727f2ad156144a889141b14bbfc45de687"),
    ("zalgebra", "https://github.com/kooparse/zalgebra.git", "b5ebfef29a76fffdf1bc5424ac4c9f49fe323df2"),
    ("zig-datetime", "https://github.com/frmdstryr/zig-datetime.git", "f0533643245419b5b967679365ab8d56a472c40e"),
]


def _run(cmd: list[str], cwd: Path | None = None, timeout: int = 120) -> str:
    res = subprocess.run(
        cmd,
        cwd=str(cwd) if cwd else None,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    if res.returncode != 0:
        raise RuntimeError(f"command failed ({res.returncode}): {' '.join(cmd)}\n{res.stderr}")
    return res.stdout.strip()


def fetch_repo(name: str, url: str, sha: str, verbose: bool) -> None:
    dst = SRC_ROOT / name
    if (dst / ".git").exists():
        try:
            cur = _run(["git", "rev-parse", "HEAD"], cwd=dst, timeout=15)
            if cur == sha:
                if verbose:
                    print(f"zig setup: {name} already at {sha[:10]}")
                return
        except RuntimeError:
            pass
    else:
        dst.mkdir(parents=True, exist_ok=True)
        _run(["git", "init", "-q"], cwd=dst, timeout=30)
        _run(["git", "remote", "add", "origin", url], cwd=dst, timeout=15)

    if verbose:
        print(f"zig setup: fetching {name} @ {sha[:10]}")
    _run(["git", "fetch", "--depth", "1", "origin", sha], cwd=dst, timeout=120)
    _run(["git", "checkout", "-q", "--detach", sha], cwd=dst, timeout=30)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args(argv)

    SRC_ROOT.mkdir(parents=True, exist_ok=True)
    for name, url, sha in LIBRARIES:
        fetch_repo(name, url, sha, args.verbose)
    if args.verbose:
        print(f"zig setup: all {len(LIBRARIES)} libraries ready under {SRC_ROOT}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
