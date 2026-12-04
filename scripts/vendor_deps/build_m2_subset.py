#!/usr/bin/env python3
"""Pack the Modula-2 sources demos/modula2 runs through badc.

Two assets, each a reproducible tarball (members sorted, owners and times
zeroed) whose name carries the first 8 hex digits of its own sha256, the
pin demos/modula2/setup.py carries:

  gm2   From a gcc release tarball (`gcc-<version>.tar.xz`): the gm2
        testsuite (`gcc/testsuite/gm2`), the PIM and ISO libraries
        (`gcc/m2/gm2-libs`, `gcc/m2/gm2-libs-iso`) and the licenses
        (`COPYING3`, `COPYING.RUNTIME`). Output
        `gm2-suite-<version>-<sha8>.tar.gz`, prefix `gm2-subset/`.
  ack   From the GitHub archive of an Amsterdam Compiler Kit release tag:
        the Modula-2 library (`lang/m2/libm2`), its test programs
        (`lang/m2/test`), `examples/hilo.mod` and `Copyright`. Output
        `ack-m2-<version>-<sha8>.tar.gz`, prefix `ack-m2-subset/`.

    python3 scripts/vendor_deps/build_m2_subset.py gm2 \\
        --archive gcc-14.2.0.tar.xz --version 14.2.0 --out /tmp/m2
    python3 scripts/vendor_deps/build_m2_subset.py ack \\
        --archive release-6-0-pre-5.tar.gz --version 6.0pre5 --out /tmp/m2
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import sys
import tarfile
from pathlib import Path

GM2_DIRS = ("gcc/testsuite/gm2/", "gcc/m2/gm2-libs/", "gcc/m2/gm2-libs-iso/")
GM2_FILES = ("COPYING3", "COPYING.RUNTIME")
ACK_DIRS = ("lang/m2/libm2/", "lang/m2/test/")
ACK_FILES = ("Copyright", "examples/hilo.mod")

KINDS = {
    # kind: (directories, files, output prefix, asset stem, a file it must hold)
    "gm2": (GM2_DIRS, GM2_FILES, "gm2-subset", "gm2-suite", "gcc/m2/gm2-libs/StrLib.mod"),
    "ack": (ACK_DIRS, ACK_FILES, "ack-m2-subset", "ack-m2", "lang/m2/libm2/ArraySort.mod"),
}


def dir_entry(name: str) -> tarfile.TarInfo:
    ti = tarfile.TarInfo(name)
    ti.type = tarfile.DIRTYPE
    ti.mode = 0o755
    return ti


def pack(kind: str, archive: Path) -> bytes:
    dirs, singles, prefix, _, need = KINDS[kind]
    files: dict[str, bytes] = {}
    with tarfile.open(archive, "r:*") as tf:
        for m in tf.getmembers():
            rel = m.name.split("/", 1)[1] if "/" in m.name else ""
            if m.isreg() and (rel.startswith(dirs) or rel in singles):
                files[rel] = tf.extractfile(m).read()
    if need not in files:
        sys.exit(f"build_m2_subset: {archive} has no {need}")
    buf = io.BytesIO()
    seen: set[str] = set()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as out:
        for rel in sorted(files):
            parts = rel.split("/")
            for i in range(len(parts)):
                d = "/".join([prefix, *parts[:i]])
                if d not in seen:
                    seen.add(d)
                    out.addfile(dir_entry(d))
            ti = tarfile.TarInfo(f"{prefix}/{rel}")
            ti.size = len(files[rel])
            ti.mode = 0o644
            out.addfile(ti, io.BytesIO(files[rel]))
    gz = io.BytesIO()
    with gzip.GzipFile(fileobj=gz, mode="wb", mtime=0, filename="") as z:
        z.write(buf.getvalue())
    return gz.getvalue()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("kind", choices=sorted(KINDS))
    ap.add_argument("--archive", type=Path, required=True, help="the upstream archive")
    ap.add_argument("--version", required=True, help="the upstream version")
    ap.add_argument("--out", type=Path, required=True, help="output directory")
    args = ap.parse_args()
    data = pack(args.kind, args.archive)
    sha = hashlib.sha256(data).hexdigest()
    args.out.mkdir(parents=True, exist_ok=True)
    dst = args.out / f"{KINDS[args.kind][3]}-{args.version}-{sha[:8]}.tar.gz"
    dst.write_bytes(data)
    print(f"{dst}  sha256={sha}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
