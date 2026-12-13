#!/usr/bin/env python3
"""Repack NIST's FORTRAN 77 test suite, FCVS 2.1, for the Fortran demos.

NIST distributed the suite as `fcvs21.tar.Z`, a tar file compressed by
compress(1), which Python's tarfile does not read. This script decodes the
LZW stream itself and packs its 192 programs and 9 data files, unmodified,
into a reproducible tarball (members sorted, owners and times zeroed) with
an ATTRIBUTION giving the origin, the retrieval, the status of the work and
NIST's licensing statement. Output `fcvs-2.1-<sha8>.tar.gz`, prefix
`fcvs21/`, where `<sha8>` is the first 8 hex digits of its own sha256.

    curl -o fcvs21.tar.Z \\
        http://web.archive.org/web/20140908212831id_/http://www.itl.nist.gov/div897/ctg/suites/fcvs21.tar.Z
    python3 scripts/vendor_deps/build_fcvs.py --archive fcvs21.tar.Z \\
        --retrieved 2026-12-13 --out /tmp/fcvs
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import sys
import tarfile
import textwrap
from pathlib import Path

VERSION = "2.1"
ARCHIVE_SHA256 = "f3b75043df706b2d8f6af3bc0c57488103b51ce4cdaf28c35ded1acc9028905b"
ORIGIN = "http://www.itl.nist.gov/div897/ctg/suites/fcvs21.tar.Z"
CAPTURE = "http://web.archive.org/web/20140908212831id_/" + ORIGIN
PAGE = "http://www.itl.nist.gov/div897/ctg/fortran_form.htm"
PAGE_CAPTURE = "http://web.archive.org/web/20150408232949id_/" + PAGE
LICENSE_URL = "https://www.nist.gov/open/license"
# NIST's licensing statement for NIST-developed software, verbatim.
NIST_STATEMENT = (
    "NIST-developed software is provided by NIST as a public service. You "
    "may use, copy, and distribute copies of the software in any medium, "
    "provided that you keep intact this entire notice. You may improve, "
    "modify, and create derivative works of the software or any portion of "
    "the software, and you may copy and distribute such modifications or "
    "works. Modified works should carry a notice stating that you changed "
    "the software and should note the date and nature of any such change. "
    "Please explicitly acknowledge the National Institute of Standards and "
    "Technology as the source of the software.",
    "NIST-developed software is expressly provided \"AS IS.\" NIST MAKES NO "
    "WARRANTY OF ANY KIND, EXPRESS, IMPLIED, IN FACT, OR ARISING BY "
    "OPERATION OF LAW, INCLUDING, WITHOUT LIMITATION, THE IMPLIED WARRANTY "
    "OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, NON-INFRINGEMENT, "
    "AND DATA ACCURACY. NIST NEITHER REPRESENTS NOR WARRANTS THAT THE "
    "OPERATION OF THE SOFTWARE WILL BE UNINTERRUPTED OR ERROR-FREE, OR THAT "
    "ANY DEFECTS WILL BE CORRECTED. NIST DOES NOT WARRANT OR MAKE ANY "
    "REPRESENTATIONS REGARDING THE USE OF THE SOFTWARE OR THE RESULTS "
    "THEREOF, INCLUDING BUT NOT LIMITED TO THE CORRECTNESS, ACCURACY, "
    "RELIABILITY, OR USEFULNESS OF THE SOFTWARE.",
    "You are solely responsible for determining the appropriateness of "
    "using and distributing the software and you assume all risks "
    "associated with its use, including but not limited to the risks and "
    "costs of program errors, compliance with applicable laws, damage to or "
    "loss of data, programs or equipment, and the unavailability or "
    "interruption of operation. This software is not intended to be used in "
    "any situation where a failure could cause risk of injury or damage to "
    "property. The software developed by NIST employees is not subject to "
    "copyright protection within the United States.",
)


def unlzw(data: bytes) -> bytes:
    """Decode a compress(1) stream as ncompress reads it: codes of n_bits
    LSB first, read n_bits bytes at a time, a width change or a CLEAR
    (block mode, code 256) discarding the rest of the group."""
    if data[:2] != b"\x1f\x9d" or len(data) < 3:
        sys.exit("build_fcvs: not a compress(1) stream")
    maxbits, block = data[2] & 0x1F, bool(data[2] & 0x80)
    if not 9 <= maxbits <= 16:
        sys.exit(f"build_fcvs: unsupported code width {maxbits}")
    maxmaxcode = 1 << maxbits
    n_bits, maxcode = 9, (1 << 9) - 1
    free_ent = 257 if block else 256
    clear = False
    pos, group, offset, size = 3, 0, 0, 0
    table: list[bytes] = [bytes([i]) for i in range(256)] + [b""] * (maxmaxcode - 256)
    out = io.BytesIO()

    def getcode() -> int:
        nonlocal n_bits, maxcode, clear, pos, group, offset, size
        if clear or offset >= size or free_ent > maxcode:
            if free_ent > maxcode:
                n_bits += 1
                maxcode = maxmaxcode if n_bits == maxbits else (1 << n_bits) - 1
            if clear:
                n_bits, maxcode, clear = 9, (1 << 9) - 1, False
            chunk = data[pos:pos + n_bits]
            pos += len(chunk)
            if not chunk:
                return -1
            group, offset = int.from_bytes(chunk, "little"), 0
            size = len(chunk) * 8 - (n_bits - 1)
        code = (group >> offset) & ((1 << n_bits) - 1)
        offset += n_bits
        return code

    oldcode = getcode()
    if oldcode < 0:
        return b""
    out.write(table[oldcode])
    while (code := getcode()) >= 0:
        if code == 256 and block:
            clear, free_ent = True, 256
            if (code := getcode()) < 0:
                break
        if code > free_ent or (code == free_ent and free_ent >= maxmaxcode):
            sys.exit("build_fcvs: corrupt compress(1) stream")
        entry = table[oldcode] + table[oldcode][:1] if code == free_ent else table[code]
        out.write(entry)
        if free_ent < maxmaxcode:
            table[free_ent] = table[oldcode] + entry[:1]
            free_ent += 1
        oldcode = code
    return out.getvalue()


def attribution(retrieved: str, members: int) -> bytes:
    wrap = lambda p: textwrap.fill(p, 72, break_on_hyphens=False, break_long_words=False)
    head = f"""\
FCVS {VERSION}, the FORTRAN 77 Compiler Validation System (FORTRAN78 test suite)

Origin:    {ORIGIN}
           listed on {PAGE}
           as "fcvs21.tar.Z , ( 1423KB, 9/27/99 )"
Retrieved: {retrieved}, from the Wayback Machine capture
           {CAPTURE}
           captured 2014-09-08 21:28:31 GMT; the original's Last-Modified
           was Mon, 27 Sep 1999 14:32:26 GMT
Archive:   fcvs21.tar.Z, 1423425 bytes, sha256
           {ARCHIVE_SHA256}
Version:   {VERSION}
Contents:  the archive's {members} files, unmodified, at their archive paths;
           repacked from compress(1) to gzip

Status: the NIST page above, as captured at
{PAGE_CAPTURE},
states: "The FORTRAN78 test suite is a product of the NIST Information
Technology Laboratory (ITL)." It is a work of the United States
Government, not subject to copyright protection in the United States
(17 U.S.C. 105).

NIST's licensing statement for NIST-developed software, quoted from
{LICENSE_URL} (retrieved {retrieved}):

"""
    return (head + "\n\n".join(wrap(p) for p in NIST_STATEMENT) + "\n").encode("ascii")


def pack(archive: Path, retrieved: str) -> bytes:
    raw = archive.read_bytes()
    if hashlib.sha256(raw).hexdigest() != ARCHIVE_SHA256:
        sys.exit(f"build_fcvs: {archive} is not the fcvs21.tar.Z this script describes")
    files: dict[str, bytes] = {}
    with tarfile.open(fileobj=io.BytesIO(unlzw(raw)), mode="r:") as tf:
        for m in tf.getmembers():
            if m.isreg():
                files[m.name] = tf.extractfile(m).read()
    if "FM001.FOR" not in files:
        sys.exit(f"build_fcvs: {archive} has no FM001.FOR")
    files["ATTRIBUTION"] = attribution(retrieved, len(files))
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w", format=tarfile.PAX_FORMAT) as out:
        top = tarfile.TarInfo("fcvs21")
        top.type, top.mode = tarfile.DIRTYPE, 0o755
        out.addfile(top)
        for name in sorted(files):
            ti = tarfile.TarInfo(f"fcvs21/{name}")
            ti.size, ti.mode = len(files[name]), 0o644
            out.addfile(ti, io.BytesIO(files[name]))
    gz = io.BytesIO()
    with gzip.GzipFile(fileobj=gz, mode="wb", mtime=0, filename="") as z:
        z.write(buf.getvalue())
    return gz.getvalue()


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--archive", type=Path, required=True, help="fcvs21.tar.Z")
    ap.add_argument("--retrieved", required=True, help="the retrieval date, YYYY-MM-DD")
    ap.add_argument("--out", type=Path, required=True, help="output directory")
    args = ap.parse_args()
    data = pack(args.archive, args.retrieved)
    sha = hashlib.sha256(data).hexdigest()
    args.out.mkdir(parents=True, exist_ok=True)
    dst = args.out / f"fcvs-{VERSION}-{sha[:8]}.tar.gz"
    dst.write_bytes(data)
    print(f"{dst}  sha256={sha}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
