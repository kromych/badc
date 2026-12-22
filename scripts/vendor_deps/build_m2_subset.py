#!/usr/bin/env python3
"""Pack the Modula-2 sources demos/modula2 runs through badc.

Each kind is one asset, each a reproducible tarball (members sorted, owners and times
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
  mc    From a gcc release tarball: gm2's Modula-2 to C translator mc
        (`gcc/m2/mc`), the C++ translation gcc ships of it
        (`gcc/m2/mc-boot`), the C runtimes of the definition-only modules
        (`gcc/m2/mc-boot-ch`, `gcc/m2/gm2-libs-ch`), the parser generator
        ppg that turns mc's `.bnf` grammars into modules, the modules of
        `gcc/m2/gm2-libs`, `gcc/m2/gm2-libs-iso` and `gcc/m2/gm2-compiler`
        that mc and ppg import, directly or through each other, their
        initialization orders (`gcc/m2/init`), the licenses and an
        ATTRIBUTION naming `--url` and `--retrieved`. Output
        `gm2-mc-<version>-<sha8>.tar.gz`, prefix `gm2-mc-subset/`.
  libgm2  From a gcc release tarball: gm2's run-time library (`libgm2`),
        whose C and C++ files implement the definition modules for C that
        gm2-libs and gm2-libs-iso import, the licenses and an ATTRIBUTION.
        Output `gm2-libgm2-<version>-<sha8>.tar.gz`, prefix
        `gm2-libgm2-subset/`.

    python3 scripts/vendor_deps/build_m2_subset.py gm2 \\
        --archive gcc-14.2.0.tar.xz --version 14.2.0 --out /tmp/m2
    python3 scripts/vendor_deps/build_m2_subset.py ack \\
        --archive release-6-0-pre-5.tar.gz --version 6.0pre5 --out /tmp/m2
    python3 scripts/vendor_deps/build_m2_subset.py mc \\
        --archive gcc-16.2.0.tar.xz --version 16.2.0 --out /tmp/m2 \\
        --url https://ftp.gnu.org/gnu/gcc/gcc-16.2.0/gcc-16.2.0.tar.xz \\
        --retrieved 2026-12-13
    python3 scripts/vendor_deps/build_m2_subset.py libgm2 \\
        --archive gcc-14.2.0.tar.xz --version 14.2.0 --out /tmp/m2 \\
        --url https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/gcc-14.2.0.tar.xz \\
        --retrieved 2026-12-22
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import re
import sys
import tarfile
from pathlib import Path

GM2_DIRS = ("gcc/testsuite/gm2/", "gcc/m2/gm2-libs/", "gcc/m2/gm2-libs-iso/")
GM2_FILES = ("COPYING3", "COPYING.RUNTIME")
ACK_DIRS = ("lang/m2/libm2/", "lang/m2/test/")
ACK_FILES = ("Copyright", "examples/hilo.mod")

MC_DIRS = ("gcc/m2/mc/", "gcc/m2/mc-boot/", "gcc/m2/mc-boot-ch/", "gcc/m2/gm2-libs-ch/")
MC_FILES = ("COPYING3", "COPYING.RUNTIME", "gcc/m2/init/mcinit", "gcc/m2/init/ppginit")
# The modules each program imports are looked up along its search path, as
# gcc's maintainer rules pass it with -I.
MC_ROOTS = (
    ("gcc/m2/mc/", ("gcc/m2/mc/", "gcc/m2/gm2-libs/", "gcc/m2/gm2-libs-iso/")),
    ("gcc/m2/gm2-compiler/ppg.mod",
     ("gcc/m2/gm2-compiler/", "gcc/m2/gm2-libs/", "gcc/m2/gm2-libs-iso/")),
)

KINDS = {
    # kind: (directories, files, output prefix, asset stem, a file it must hold)
    "gm2": (GM2_DIRS, GM2_FILES, "gm2-subset", "gm2-suite", "gcc/m2/gm2-libs/StrLib.mod"),
    "ack": (ACK_DIRS, ACK_FILES, "ack-m2-subset", "ack-m2", "lang/m2/libm2/ArraySort.mod"),
    "mc": (MC_DIRS, MC_FILES, "gm2-mc-subset", "gm2-mc", "gcc/m2/mc/top.mod"),
    "libgm2": (("libgm2/",), GM2_FILES, "gm2-libgm2-subset", "gm2-libgm2",
               "libgm2/libm2pim/wrapc.cc"),
}
# The kinds whose archive carries an ATTRIBUTION, and its license line.
ATTRIBUTED = {
    "mc": "GPL-3.0-or-later (COPYING3); the gm2 libraries carry the GCC "
          "Runtime Library Exception 3.1 (COPYING.RUNTIME).",
    "libgm2": "GPL-3.0-or-later (COPYING3) with the GCC Runtime Library "
              "Exception 3.1 (COPYING.RUNTIME).",
}


def imported_modules(text: str) -> set[str]:
    """The modules a Modula-2 source names in its FROM and IMPORT lists."""
    out, depth, i = [], 0, 0
    while i < len(text):
        two = text[i:i + 2]
        if two == "(*":
            depth, i = depth + 1, i + 2
        elif two == "*)" and depth:
            depth, i = depth - 1, i + 2
        else:
            if not depth:
                out.append(text[i])
            i += 1
    code = "".join(out)
    names = set(re.findall(r"\bFROM\s+(\w+)\s+IMPORT\b", code))
    code = re.sub(r"\bFROM\s+\w+\s+IMPORT\b[^;]*;", " ", code)
    for group in re.findall(r"\bIMPORT\b([^;]*);", code):
        names |= set(re.findall(r"\w+", group))
    return names


def make_list(makefile: str, var: str) -> list[str]:
    """The words of a `VAR = a b \\` assignment in a gcc Make fragment."""
    m = re.search(rf"^{re.escape(var)}\s*=((?:[^\n]*\\\n)*[^\n]*)", makefile, re.M)
    return m.group(1).replace("\\\n", " ").split() if m else []


def import_closure(files: dict[str, bytes]) -> set[str]:
    """The .def and .mod files of every module MC_ROOTS reach, and of the
    library modules gcc's Make-lang.in translates into mc-boot (MC-LIB-DEFS,
    MC-LIB-MODS), with what they import."""
    make = files.get("gcc/m2/Make-lang.in", b"").decode("latin-1")
    lib = [f"gcc/m2/gm2-libs/{f}" for v in ("MC-LIB-DEFS", "MC-LIB-MODS")
           for f in make_list(make, v)]
    if not lib:
        sys.exit("build_m2_subset: gcc/m2/Make-lang.in lists no MC-LIB-DEFS")
    picked: set[str] = set()
    for root, path in MC_ROOTS:
        queue = [f for f in files if f.startswith(root) and f.endswith((".def", ".mod", ".bnf"))]
        if root == "gcc/m2/mc/":
            queue += [f for f in lib if f in files]
        seen: set[str] = set()
        while queue:
            src = queue.pop()
            if src in seen:
                continue
            seen.add(src)
            picked.add(src)
            for mod in imported_modules(files[src].decode("latin-1")):
                for d in path:
                    hits = [f"{d}{mod}{ext}" for ext in (".def", ".mod") if f"{d}{mod}{ext}" in files]
                    if hits:
                        queue += [h for h in hits if h not in seen]
                        break
    return picked


def attribution(kind: str, version: str, url: str, retrieved: str) -> bytes:
    return (f"{KINDS[kind][3]} {version}\n\n"
            f"Origin:    {url}\n"
            f"Retrieved: {retrieved}\n"
            f"Version:   {version}\n"
            f"License:   {ATTRIBUTED[kind]}\n\n"
            "A subset of the files of the upstream archive, unmodified, at their\n"
            "upstream paths; the license texts are included beside them.\n").encode()


def dir_entry(name: str) -> tarfile.TarInfo:
    ti = tarfile.TarInfo(name)
    ti.type = tarfile.DIRTYPE
    ti.mode = 0o755
    return ti


def pack(kind: str, archive: Path, extra: dict[str, bytes]) -> bytes:
    dirs, singles, prefix, _, need = KINDS[kind]
    files: dict[str, bytes] = {}
    with tarfile.open(archive, "r:*") as tf:
        for m in tf.getmembers():
            rel = m.name.split("/", 1)[1] if "/" in m.name else ""
            if m.isreg() and (rel.startswith(dirs) or rel in singles
                              or (kind == "mc" and rel.startswith("gcc/m2/"))):
                files[rel] = tf.extractfile(m).read()
    if need not in files:
        sys.exit(f"build_m2_subset: {archive} has no {need}")
    if kind == "mc":
        keep = import_closure(files)
        files = {f: b for f, b in files.items()
                 if f in keep or f.startswith(dirs) or f in singles}
    files.update(extra)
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
    ap.add_argument("--url", help="where the upstream archive was retrieved from")
    ap.add_argument("--retrieved", help="the retrieval date, YYYY-MM-DD")
    args = ap.parse_args()
    extra = {}
    if args.kind in ATTRIBUTED:
        if not (args.url and args.retrieved):
            ap.error(f"{args.kind} needs --url and --retrieved for its ATTRIBUTION")
        extra["ATTRIBUTION"] = attribution(args.kind, args.version, args.url, args.retrieved)
    data = pack(args.kind, args.archive, extra)
    sha = hashlib.sha256(data).hexdigest()
    args.out.mkdir(parents=True, exist_ok=True)
    dst = args.out / f"{KINDS[args.kind][3]}-{args.version}-{sha[:8]}.tar.gz"
    dst.write_bytes(data)
    print(f"{dst}  sha256={sha}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
