#!/usr/bin/env python3
"""Unpack the pinned crates whose test suites `smoke.py` runs into ``demos/rust/src/``.

Each crate is the archive that crates.io publishes, checked against its sha256.
A copy in Cargo's own cache is used if there is one. The crates and the program
in `app/` are the members of one workspace, whose `Cargo.lock` is beside this
script: it pins what they depend on, and Cargo fetches that.

The manifests lose the dependencies that no test of the library needs (`drop`):
those for benchmarks and documentation tests, and those that only the build of
Rust's own standard library uses. Idempotent. Pass ``-v`` to log every step.
"""

from __future__ import annotations

import argparse
import hashlib
import re
import shutil
import sys
import tarfile
import tomllib
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

RUST_DIR = Path(__file__).resolve().parent
SRC_ROOT = RUST_DIR / "src"
CACHE = RUST_DIR / ".cache"


@dataclass(frozen=True)
class Crate:
    name: str
    version: str
    sha256: str
    # The integration tests that need more than the package has.
    skip: tuple[str, ...] = ()
    drop: tuple[str, ...] = ()

    @property
    def folder(self) -> Path:
        return SRC_ROOT / self.name

    @property
    def archive(self) -> str:
        return f"{self.name}-{self.version}.crate"

    @property
    def url(self) -> str:
        return f"https://static.crates.io/crates/{self.name}/{self.archive}"


STD = ("rustc-std-workspace-core", "rustc-std-workspace-alloc", "compiler_builtins", "core", "alloc")
CRATES: list[Crate] = [
    Crate("aho-corasick", "1.1.5", "c982642fa9e8606056828ee9a8505737230110bb1099153c79efe865c59d12ba",
          drop=("doc-comment",)),
    Crate("bytes", "1.12.2", "776dfebd015e2d8732c684a2c71003674ccb49457b539b9e82151ba38e96dd7c",
          drop=("serde_test", "extra-platforms")),
    Crate("csv", "1.4.0", "52cd9d68cf7efc6ddfaaee42e7288d3a99d613d4b50f76ce9827ae0c6e14f938",
          skip=("tests",)),
    Crate("hashbrown", "0.17.2", "735eaa21a6a5ffb2e84362faaeb90c05ba8e19797ca30428478cb6ea3a4921bc",
          drop=(*STD, "criterion", "serde_test")),
    Crate("indexmap", "2.15.0", "79f7d9f3c5adb32b20c91a75e49ba642d67cf8a0c3df7432e685f2bfefa14b78"),
    Crate("memchr", "2.8.4", "4566d79b1fa17cb1520b5ec00f8d8865b2121b8e2e27a6ebbac504f45d86eb36", drop=STD),
    Crate("num-bigint", "0.4.8", "c89e69e7e0f03bea5ef08013795c25018e101932225a656383bd384495ecc367"),
    Crate("rayon", "1.12.0", "fb39b166781f92d482534ef4b4b1b2568f42613b53e5b6c160e24cfbfa30926d",
          drop=("wasm_sync",)),
    Crate("regex-syntax", "0.8.12", "d902046e6a28a1e4c3cab97258a0ce11e994903f01c2d97a9447a0b3df85f4f6"),
    Crate("semver", "1.0.28", "8a7852d02fc848982e0c167ef163aaff9cd91dc640ba85e263cb1ce46fae51cd"),
    Crate("smallvec", "1.16.7", "a45c9b37f353e2af7d6d19bee9af91fb0c46dec0cdf92fa014e882ee916cb56b",
          drop=("malloc_size_of",)),
]


def without(manifest: str, names: tuple[str, ...]) -> str:
    """The manifest without these dependencies, the features that name them, and the benchmarks.

    Cargo writes the manifests of published packages, so each dependency has a table of its own.
    """
    blocks = re.split(r"(?m)^(?=\[)", manifest)
    is_dropped = re.compile(
        r"\[(?:target\..*\.)?(?:dev-|build-)?dependencies\.\"?(?:%s)\"?\]|\[\[bench\]\]|\[profile\."
        % ("|".join(map(re.escape, names)) or "$^")
    )
    kept = [b for b in blocks if not is_dropped.match(b)]
    features = tomllib.loads(manifest).get("features", {})

    def is_gone(feature: str) -> bool:
        # `dep:name`, `name/feature`, `name?/feature`, or `name` where no feature has that name.
        name = re.split(r"[?/]", feature.removeprefix("dep:"))[0]
        return name in names and (feature != name or name not in features)

    gone = {name for name, parts in features.items() if any(map(is_gone, parts))}
    for i, block in enumerate(kept):
        if block.startswith("[features]"):
            entries = re.split(r'(?m)^(?=[\w"-]+ = )', block)
            kept[i] = "".join(e for e in entries if e.split(" = ")[0].strip('"') not in gone)
    text = "".join(kept)
    tomllib.loads(text)
    return text


def fetch(crate: Crate, log: Callable[[str], None]) -> Path:
    def is_right(path: Path) -> bool:
        return path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == crate.sha256

    own = CACHE / crate.archive
    cargo = (Path.home() / ".cargo" / "registry" / "cache").glob(f"*/{crate.archive}")
    for path in (own, *cargo):
        if is_right(path):
            return path
    CACHE.mkdir(parents=True, exist_ok=True)
    log(f"rust setup: fetching {crate.url}")
    with urllib.request.urlopen(crate.url, timeout=60) as answer:
        own.write_bytes(answer.read())
    if not is_right(own):
        own.unlink()
        sys.exit(f"rust setup: {crate.url} does not have the pinned sha256")
    return own


def install(crate: Crate, log: Callable[[str], None]) -> None:
    """Unpacks the crate unless its folder is complete. The stamp in it names what was unpacked."""
    stamp, want = crate.folder / ".unpacked", f"{crate.sha256} {' '.join(crate.drop)}\n"
    if stamp.is_file() and stamp.read_text() == want:
        return
    archive = fetch(crate, log)
    log(f"rust setup: unpacking {crate.archive}")
    shutil.rmtree(crate.folder, ignore_errors=True)
    temporary = SRC_ROOT / f".tmp-{crate.name}"
    shutil.rmtree(temporary, ignore_errors=True)
    temporary.mkdir(parents=True)
    with tarfile.open(archive, "r:gz") as tar:
        tar.extractall(temporary, filter="data")
    (temporary / f"{crate.name}-{crate.version}").rename(crate.folder)
    temporary.rmdir()
    manifest = crate.folder / "Cargo.toml"
    manifest.write_text(without(manifest.read_text(encoding="utf-8"), crate.drop), encoding="utf-8")
    (crate.folder / "Cargo.lock").unlink(missing_ok=True)
    stamp.write_text(want)


def workspace(log: Callable[[str], None]) -> Path:
    """The manifest of the workspace, with all crates in place."""
    SRC_ROOT.mkdir(parents=True, exist_ok=True)
    for crate in CRATES:
        install(crate, log)
    app = SRC_ROOT / "app"
    shutil.rmtree(app, ignore_errors=True)
    shutil.copytree(RUST_DIR / "app", app)
    members = ", ".join(f'"{name}"' for name in ["app", *(c.name for c in CRATES)])
    manifest = SRC_ROOT / "Cargo.toml"
    manifest.write_text(f'[workspace]\nresolver = "2"\nmembers = [{members}]\n')
    lock = RUST_DIR / "Cargo.lock"
    if lock.is_file():
        shutil.copyfile(lock, SRC_ROOT / "Cargo.lock")
    return manifest


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args(argv)
    manifest = workspace(print if args.verbose else lambda _: None)
    if args.verbose:
        print(f"rust setup: {len(CRATES)} crates and the program in {manifest}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
