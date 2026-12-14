#!/usr/bin/env python3
"""Pack the upstream Fortran libraries demos/fortran/smoke.py builds.

Each library is fetched at its pinned commit and packed unmodified, as
`git archive` gives it, under a top directory of its name, less the paths
EXCLUDE names. An ATTRIBUTION at the top names each origin, commit, license
file and license, and the retrieval date; it is also written beside the
tarball as `<stem>.ATTRIBUTION`, for the release asset of that name. The tarball is reproducible
(members sorted, owners and times zeroed). Output
`fortran-libs-<YYYYMMDD>-<sha8>.tar.gz`, where `<sha8>` is the first 8 hex
digits of its own sha256, the pin demos/fortran/setup.py carries.

    python3 scripts/vendor_deps/build_fortran_libs.py --retrieved 2026-12-13 --out /tmp/flibs
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import subprocess
import tarfile
import tempfile
from pathlib import Path

# Name, origin, commit, license file, license.
LIBS = [
    ("lapack", "https://github.com/Reference-LAPACK/lapack",
     "dd5ca4f203c0f1c479ebf6b7d73f018f75843c7a", "LICENSE", "modified BSD"),
    ("minpack", "https://github.com/fortran-lang/minpack",
     "c0b5aea9fcd2b83865af921a7a7e881904f8d3c2", "LICENSE.txt", "MIT"),
    ("fftpack", "https://github.com/fortran-lang/fftpack",
     "0fffe7c05a918363a7cc12ae138a695afd115f36", "LICENSE", "MIT"),
    ("quadpack", "https://github.com/jacobwilliams/quadpack",
     "ab42d50794280a8e7996f2ee4cda1f8753dfde5b", "LICENSE", "BSD-3-Clause"),
]
# MINPACK's docs/ holds a 10 MB scan of its 1980 user guide, which no build reads.
EXCLUDE = {"minpack": ("docs/",)}


def archive(name: str, origin: str, commit: str, work: Path) -> dict[str, tuple[int, bytes]]:
    repo = work / name
    subprocess.run(["git", "init", "-q", str(repo)], check=True)
    subprocess.run(["git", "-C", str(repo), "fetch", "-q", "--depth", "1", origin, commit],
                   check=True)
    tar = subprocess.run(["git", "-C", str(repo), "archive", "--format=tar", commit],
                         check=True, capture_output=True).stdout
    files = {}
    with tarfile.open(fileobj=io.BytesIO(tar)) as tf:
        for m in tf.getmembers():
            if m.isreg() and not m.name.startswith(EXCLUDE.get(name, ())):
                files[f"{name}/{m.name}"] = (m.mode & 0o755, tf.extractfile(m).read())
    return files


def attribution(retrieved: str) -> bytes:
    text = ("Upstream Fortran libraries built by badc's demos/fortran/smoke.py, each\n"
            "at the commit below, unmodified and at its upstream paths, with its\n"
            "license text in its own directory.\n\n"
            f"Retrieved: {retrieved}\n")
    for name, origin, commit, lic_file, lic in LIBS:
        text += (f"\n{name}/\n  Origin:  {origin}\n  Commit:  {commit}\n"
                 f"  License: {lic}, {name}/{lic_file}\n")
        for path in EXCLUDE.get(name, ()):
            text += f"  Omitted: {path}\n"
    return text.encode()


def pack(files: dict[str, tuple[int, bytes]]) -> bytes:
    buf = io.BytesIO()
    seen: set[str] = set()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as out:
        for rel in sorted(files):
            parts = rel.split("/")
            for i in range(1, len(parts)):
                d = "/".join(parts[:i])
                if d not in seen:
                    seen.add(d)
                    ti = tarfile.TarInfo(d)
                    ti.type, ti.mode = tarfile.DIRTYPE, 0o755
                    out.addfile(ti)
            mode, data = files[rel]
            ti = tarfile.TarInfo(rel)
            ti.size, ti.mode = len(data), mode | 0o644
            out.addfile(ti, io.BytesIO(data))
    gz = io.BytesIO()
    with gzip.GzipFile(fileobj=gz, mode="wb", mtime=0, filename="") as z:
        z.write(buf.getvalue())
    return gz.getvalue()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--retrieved", required=True, help="the retrieval date, YYYY-MM-DD")
    ap.add_argument("--out", type=Path, required=True, help="output directory")
    args = ap.parse_args()
    note = attribution(args.retrieved)
    files = {"ATTRIBUTION": (0o644, note)}
    with tempfile.TemporaryDirectory(prefix="fortran-libs-") as work:
        for name, origin, commit, lic_file, _ in LIBS:
            got = archive(name, origin, commit, Path(work))
            if f"{name}/{lic_file}" not in got:
                raise SystemExit(f"build_fortran_libs: {name} has no {lic_file}")
            files.update(got)
    data = pack(files)
    sha = hashlib.sha256(data).hexdigest()
    args.out.mkdir(parents=True, exist_ok=True)
    dst = args.out / f"fortran-libs-{args.retrieved.replace('-', '')}-{sha[:8]}.tar.gz"
    dst.write_bytes(data)
    dst.with_name(dst.name.removesuffix(".tar.gz") + ".ATTRIBUTION").write_bytes(note)
    print(f"{dst}  sha256={sha}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
