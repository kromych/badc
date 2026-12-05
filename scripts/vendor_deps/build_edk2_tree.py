#!/usr/bin/env python3
"""Pack an edk2-stable tag's tree with the submodules its firmware builds read.

`demos/edk2/build_ovmf.py` and `build_badc_selfhost.py` build OVMF and AAVMF
from this tree. The input is a checkout of the tag with `SUBMODULES`
initialized:

    git clone --depth 1 --branch edk2-stable202508 \\
        https://github.com/tianocore/edk2.git edk2
    git -C edk2 submodule update --init --depth 1 <each of SUBMODULES>
    python3 scripts/vendor_deps/build_edk2_tree.py --tree edk2 \\
        --version 202508 --out /tmp/edk2

The output is `edk2-tree-<YYYYMM>-<sha8>.tar.xz`, sha8 the first 8 hex digits
of its own sha256. Left out are `.git` and, in the submodules, the tests,
fuzzers, documentation, programs and non-C bindings, which no firmware build
reads. The archive is reproducible: members sorted, owners and times zeroed,
a file's mode 0755 when it is executable and 0644 otherwise.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import lzma
import os
import sys
import tarfile
from pathlib import Path

PREFIX = "edk2"
SUBMODULES = {
    "CryptoPkg/Library/OpensslLib/openssl": ("test", "fuzz", "doc", "demos"),
    "CryptoPkg/Library/MbedTlsLib/mbedtls": ("tests", "docs", "programs"),
    "MdeModulePkg/Library/BrotliCustomDecompressLib/brotli": (
        "tests", "js", "java", "research", "csharp", "go", "python", "docs", "scripts",
    ),
    "BaseTools/Source/C/BrotliCompress/brotli": (
        "tests", "js", "java", "research", "csharp", "go", "python", "docs", "scripts",
    ),
    "MdePkg/Library/MipiSysTLib/mipisyst": (),
    "MdePkg/Library/BaseFdtLib/libfdt": (),
    "SecurityPkg/DeviceSecurity/SpdmLib/libspdm": ("doc", "unit_test"),
}
SKIPPED = {f"{sub}/{d}" for sub, dirs in SUBMODULES.items() for d in dirs}


def members(tree: Path) -> list[str]:
    """The tree's paths, relative and sorted, without `.git` or `SKIPPED`."""
    out = []
    for root, dirs, files in os.walk(tree):
        rel = Path(root).relative_to(tree).as_posix()
        rel = "" if rel == "." else rel
        dirs[:] = [
            d for d in dirs if d != ".git" and f"{rel}/{d}".lstrip("/") not in SKIPPED
        ]
        for name in dirs + [f for f in files if f != ".git"]:
            out.append(f"{rel}/{name}".lstrip("/"))
    return sorted(out)


def entry(name: str, path: Path) -> tarfile.TarInfo:
    ti = tarfile.TarInfo(f"{PREFIX}/{name}")
    ti.uid = ti.gid = 0
    ti.uname = ti.gname = ""
    ti.mtime = 0
    if path.is_symlink():
        ti.type = tarfile.SYMTYPE
        ti.linkname = os.readlink(path)
        ti.mode = 0o777
    elif path.is_dir():
        ti.type = tarfile.DIRTYPE
        ti.mode = 0o755
    else:
        ti.size = path.stat().st_size
        ti.mode = 0o755 if os.access(path, os.X_OK) else 0o644
    return ti


def pack(tree: Path) -> bytes:
    for sub in SUBMODULES:
        if not any((tree / sub).iterdir()):
            sys.exit(f"submodule {sub} is not initialized in {tree}")
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as out:
        for name in members(tree):
            path = tree / name
            ti = entry(name, path)
            if ti.isfile():
                with path.open("rb") as f:
                    out.addfile(ti, f)
            else:
                out.addfile(ti)
    return lzma.compress(buf.getvalue(), format=lzma.FORMAT_XZ, preset=6)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--tree", type=Path, required=True,
                    help="a checkout of the edk2-stable tag with SUBMODULES initialized")
    ap.add_argument("--version", required=True, help="the tag's YYYYMM")
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    data = pack(args.tree)
    sha = hashlib.sha256(data).hexdigest()
    args.out.mkdir(parents=True, exist_ok=True)
    dst = args.out / f"edk2-tree-{args.version}-{sha[:8]}.tar.xz"
    dst.write_bytes(data)
    print(f"{dst} {len(data)} bytes sha256 {sha}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
