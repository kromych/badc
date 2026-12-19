#!/usr/bin/env python3
"""Interchange of sequential unformatted files between badc and gfortran.

A writer program puts `RECORDS` in a file, a record of each length from empty to
one of 280000 bytes, and a reader program reads them back: whole, in part, after
BACKSPACE, and to the end of the file. Each compiler builds both programs. Every
writer's file has to equal the image computed here, a 4-byte length in the host's
byte order before and after each record, and every reader has to print what
gfortran's reader prints of gfortran's file. Exit status: 0 when all agree, 1 when
one does not, 2 when gfortran or badc is missing. `--self-test` checks the image
and the programs and needs neither compiler.
"""

from __future__ import annotations

import argparse
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import tempfile

from fortran_format_diff import REPO

# The records as (Fortran output list, bytes of the record).
BIG = 70000
RECORDS = [
    ("1_4, 2_4", struct.pack("=ii", 1, 2)),
    ("-3_4", struct.pack("=i", -3)),
    ("", b""),
    ("'abcdefgh', 2.5d0", b"abcdefgh" + struct.pack("=d", 2.5)),
    ("-7_8, -0.125d0, 'x'", struct.pack("=qd", -7, -0.125) + b"x"),
    ("(k, k = 1, %d)" % BIG, struct.pack("=%di" % BIG, *range(1, BIG + 1))),
    ("5_4", struct.pack("=i", 5)),
]

READER_BODY = """
  rewind(u)
  read(u) i, j
  print '(a,2(1x,i0))', 'r1', i, j
  read(u) i
  print '(a,1x,i0)', 'r2', i
  read(u)
  read(u) c, x
  print '(a,1x,a,1x,i0)', 'r4', c, transfer(x, 0_8)
  read(u) i8, x, c1
  print '(a,2(1x,i0),1x,a)', 'r5', i8, transfer(x, 0_8), c1
  read(u) big
  print '(a,3(1x,i0))', 'r6', big(1), big(%d), big(%d)
  read(u) i
  print '(a,1x,i0)', 'r7', i
  read(u, iostat=ios) i
  print '(a,1x,i0)', 'eof', ios
  backspace(u)
  backspace(u)
  backspace(u)
  backspace(u)
  backspace(u)
  read(u) c
  print '(a,1x,a)', 'back', c
  rewind(u)
  read(u) i
  read(u) j
  print '(a,2(1x,i0))', 'part', i, j
  backspace(u)
  backspace(u)
  backspace(u)
  read(u) i, j
  print '(a,2(1x,i0))', 'start', i, j
""" % (BIG // 2, BIG)


def image() -> bytes:
    return b"".join(struct.pack("=i", len(r)) + r + struct.pack("=i", len(r)) for _, r in RECORDS)


def writer() -> str:
    lines = [f"  write(u) {items}" for items, _ in RECORDS]
    return "\n".join(
        ["program w", "  implicit none", "  integer :: u, k",
         "  open(newunit=u, file='rec.dat', status='replace', form='unformatted')"]
        + lines + ["  close(u)", "end program w", ""]
    )


def reader() -> str:
    decls = ["  integer :: u, i, j, ios", f"  integer :: big({BIG})", "  integer(8) :: i8",
             "  real(8) :: x", "  character(8) :: c", "  character(1) :: c1"]
    head = ["program r", "  implicit none"] + decls
    head.append("  open(newunit=u, file='rec.dat', status='old', form='unformatted')")
    return "\n".join(head) + READER_BODY + "  close(u)\nend program r\n"


def build(cmd: list[str]) -> str | None:
    r = subprocess.run(cmd, capture_output=True, text=True, errors="backslashreplace", timeout=600)
    return None if r.returncode == 0 else (r.stderr or r.stdout).strip() or f"rc={r.returncode}"


def run(args) -> int:
    gfortran = shutil.which(args.gfortran)
    badc = pathlib.Path(args.badc)
    if not gfortran or not badc.exists():
        print(f"missing: {'gfortran' if not gfortran else badc}", file=sys.stderr)
        return 2
    work = pathlib.Path(tempfile.mkdtemp(prefix="unfinterop-"))
    (work / "w.f90").write_text(writer())
    (work / "r.f90").write_text(reader())
    exes = {}
    for name, cc in (("gfortran", [gfortran]), ("badc", [str(badc)])):
        for prog in ("w", "r"):
            exe = work / f"{prog}_{name}"
            err = build(cc + ["-o", str(exe), str(work / f"{prog}.f90")])
            if err:
                print(f"{name} rejects {prog}.f90: {err.splitlines()[0]}")
                return 1
            exes[prog, name] = exe
    want, failures = image(), 0
    outputs = {}
    for wname in ("gfortran", "badc"):
        subprocess.run([str(exes["w", wname])], cwd=work, check=True, timeout=600)
        got = (work / "rec.dat").read_bytes()
        if got != want:
            failures += 1
            at = next((k for k in range(min(len(got), len(want))) if got[k] != want[k]), min(len(got), len(want)))
            print(f"{wname}'s file differs from the image at byte {at} ({len(got)} bytes, image {len(want)})")
        for rname in ("gfortran", "badc"):
            r = subprocess.run([str(exes["r", rname])], cwd=work, capture_output=True, text=True, timeout=600)
            outputs[wname, rname] = f"rc={r.returncode}\n{r.stdout}"
    ref = outputs["gfortran", "gfortran"]
    for key, out in outputs.items():
        if out != ref:
            failures += 1
            print(f"{key[1]} reading {key[0]}'s file:\n{out}gfortran reading its own:\n{ref}")
    print(f"{len(RECORDS)} records, {len(outputs)} reads, {failures} differ")
    shutil.rmtree(work, ignore_errors=True)
    return 1 if failures else 0


def self_test() -> int:
    img = image()
    pos, lens = 0, []
    while pos < len(img):
        (n,) = struct.unpack_from("=i", img, pos)
        assert struct.unpack_from("=i", img, pos + 4 + n) == (n,), "lengths differ"
        lens.append(n)
        pos += n + 8
    assert lens == [len(r) for _, r in RECORDS] and 0 in lens and max(lens) == 4 * BIG
    assert writer().count("write(u)") == len(RECORDS)
    assert reader().count("read(u") == READER_BODY.count("read(u")
    print("fortran_unformatted_interop self-test: ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--badc", default=str(REPO / "target/release/badc"))
    ap.add_argument("--gfortran", default=os.environ.get("GFORTRAN", "gfortran"))
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    return self_test() if args.self_test else run(args)


if __name__ == "__main__":
    sys.exit(main())
