#!/usr/bin/env python3
"""Pack netlib's FORTRAN 77 to C translator, f2c, and its run-time
library, libf2c, for the Fortran demos.

netlib distributes the translator as `src.tgz` and the library as
`libf2c.zip`, whose files sit at the archive's root. This script checks
both archives and netlib's README against the sha256s it records and packs
their files, unmodified, into a reproducible tarball (members sorted,
owners and times zeroed) under `f2c/src/` and `f2c/libf2c/`, with an
ATTRIBUTION giving the origin, the retrieval, the versions and the
license notice. Output `f2c-<version>-<sha8>.tar.gz`, where `<sha8>` is
the first 8 hex digits of its own sha256.

    for f in src.tgz libf2c.zip README; do
        curl -LO https://www.netlib.org/f2c/$f
    done
    python3 scripts/vendor_deps/build_f2c.py --dir . --retrieved 2026-12-13 --out /tmp/f2c
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import re
import sys
import tarfile
import zipfile
from pathlib import Path

ORIGIN = "https://www.netlib.org/f2c/"
# Each input: its size, its Last-Modified as netlib served it, and sha256.
INPUTS = {
    "src.tgz": (238319, "Mon, 03 Mar 2025 22:21:59 GMT",
                "b2824a6f7b75ffe0193ce9ba55463191a7af7c2ffe10e371e372451e2b527e09"),
    "libf2c.zip": (130671, "Wed, 31 Jan 2024 01:28:31 GMT",
                   "cc84253b47b5c036aa1d529332a6c218a39ff71c76974296262b03776f822695"),
    "README": (8656, "Tue, 28 Sep 2021 22:23:17 GMT",
               "2f195bf16199b3d3a8edafdf4916fbb29ce2daaedcb9002657185072ce00b6c8"),
}


def version(files: dict[str, bytes], name: str, pattern: str) -> str:
    m = re.search(pattern.encode(), files[name])
    if not m:
        sys.exit(f"build_f2c: no version in {name}")
    return m.group(1).decode()


def attribution(retrieved: str, files: dict[str, bytes], counts: tuple[int, int]) -> bytes:
    f2c = version(files, "src/version.c", r"F2C_version\[\] = \"(\d+)\"")
    f77 = version(files, "libf2c/f77vers.c", r"LIBF77 VERSION \(f2c\) (\d+)")
    i77 = version(files, "libf2c/i77vers.c", r"LIBI77 VERSION \(f2c\) \S+ (\d+)")
    inputs = "\n".join(f"           {n}, {size} bytes, Last-Modified {lm},\n"
                       f"           sha256 {sha}" for n, (size, lm, sha) in INPUTS.items())
    head = f"""\
f2c {f2c}, the FORTRAN 77 to C translator, and libf2c, its run-time library

Origin:    {ORIGIN}src.tgz
           {ORIGIN}libf2c.zip
           {ORIGIN}README
Retrieved: {retrieved}, from netlib, which redirects to https://netlib.org/f2c/
Archives:
{inputs}
Version:   f2c {f2c} (src/version.c); libf2c's LIBF77 {f77} (f77vers.c)
           and LIBI77 {i77} (i77vers.c)
Contents:  the {counts[0]} files of src.tgz at their archive paths under src/,
           and the {counts[1]} files of libf2c.zip under libf2c/, unmodified;
           netlib's README is src/README, byte for byte

License: src/Notice and libf2c/Notice, identical, read:

"""
    return head.encode("ascii") + files["src/Notice"]


def pack(directory: Path, retrieved: str) -> tuple[str, bytes]:
    raw = {}
    for name, (size, _, sha) in INPUTS.items():
        raw[name] = (directory / name).read_bytes()
        if len(raw[name]) != size or hashlib.sha256(raw[name]).hexdigest() != sha:
            sys.exit(f"build_f2c: {directory / name} is not the {name} this script describes")
    files: dict[str, bytes] = {}
    with tarfile.open(fileobj=io.BytesIO(raw["src.tgz"]), mode="r:gz") as tf:
        for m in tf.getmembers():
            if m.isreg():
                files[m.name] = tf.extractfile(m).read()
            elif not m.isdir():
                sys.exit(f"build_f2c: src.tgz member {m.name} is not a file or directory")
    src = len(files)
    with zipfile.ZipFile(io.BytesIO(raw["libf2c.zip"])) as zf:
        for info in zf.infolist():
            if not info.is_dir():
                files[f"libf2c/{info.filename}"] = zf.read(info)
    if files.get("src/README") != raw["README"]:
        sys.exit("build_f2c: netlib's README differs from src/README")
    if files.get("src/Notice") != files.get("libf2c/Notice"):
        sys.exit("build_f2c: src/Notice and libf2c/Notice differ")
    ver = version(files, "src/version.c", r"F2C_version\[\] = \"(\d+)\"")
    files["ATTRIBUTION"] = attribution(retrieved, files, (src, len(files) - src))
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as out:
        dirs = sorted({"f2c"} | {f"f2c/{n.rsplit('/', 1)[0]}" for n in files if "/" in n})
        for d in dirs:
            ti = tarfile.TarInfo(d)
            ti.type, ti.mode = tarfile.DIRTYPE, 0o755
            out.addfile(ti)
        for name in sorted(files):
            ti = tarfile.TarInfo(f"f2c/{name}")
            ti.size, ti.mode = len(files[name]), 0o644
            out.addfile(ti, io.BytesIO(files[name]))
    gz = io.BytesIO()
    with gzip.GzipFile(fileobj=gz, mode="wb", mtime=0, filename="") as z:
        z.write(buf.getvalue())
    return ver, gz.getvalue()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dir", type=Path, required=True,
                    help="the directory holding src.tgz, libf2c.zip and README")
    ap.add_argument("--retrieved", required=True, help="the retrieval date, YYYY-MM-DD")
    ap.add_argument("--out", type=Path, required=True, help="output directory")
    args = ap.parse_args()
    ver, data = pack(args.dir, args.retrieved)
    sha = hashlib.sha256(data).hexdigest()
    args.out.mkdir(parents=True, exist_ok=True)
    dst = args.out / f"f2c-{ver}-{sha[:8]}.tar.gz"
    dst.write_bytes(data)
    print(f"{dst}  sha256={sha}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
