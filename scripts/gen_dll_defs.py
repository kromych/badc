#!/usr/bin/env python3
"""Write the module-definition files badc bundles for the Windows system DLLs
from copies of the DLLs: `src/badc_backend/linker/dlls/<dll>.def` with the exports both
machines have, and `dlls/x64/<dll>.def` or `dlls/arm64/<dll>.def` with those
only one has, where there are any.

Each file names the DLL in `LIBRARY` and lists the exported names, sorted; an
export whose address lies in a section that is not executable is marked
`DATA`, which is the rule badc's linker applies to a DLL it reads (a forwarder
counts as a function). Exports by ordinal alone have no name to import and
are left out; ordinals, which differ between Windows builds, are not
recorded.

The inputs are the System32 images of one Windows x64 and one Windows arm64
machine, copied into X64_DIR and ARM64_DIR, and the Windows build each was
taken from:

    scp 'host:C:/Windows/System32/user32.dll' X64_DIR/

or, in place of an image, the listing `--list` prints on that machine, saved
as `<dll>.txt`:

    ssh host python scripts/gen_dll_defs.py --list C:/Windows/System32/msvcrt.dll > X64_DIR/msvcrt.dll.txt

Usage: gen_dll_defs.py X64_DIR X64_BUILD ARM64_DIR ARM64_BUILD OUT_DIR
       gen_dll_defs.py --list DLL
"""

from __future__ import annotations

import struct
import sys
from pathlib import Path

MACHINES = {0x8664: "x64", 0xAA64: "arm64"}


def exports(path: Path) -> tuple[str, list[tuple[str, bool]]]:
    """The machine label and (name, data) per named export of a PE32+ DLL."""
    b = path.read_bytes()
    pe = struct.unpack_from("<I", b, 0x3C)[0]
    if b[:2] != b"MZ" or b[pe : pe + 4] != b"PE\0\0":
        raise SystemExit(f"{path}: not a PE image")
    machine, nsect = struct.unpack_from("<HH", b, pe + 4)
    opt_size = struct.unpack_from("<H", b, pe + 20)[0]
    opt = pe + 24
    if machine not in MACHINES or struct.unpack_from("<H", b, opt)[0] != 0x20B:
        raise SystemExit(f"{path}: not a PE32+ x64 or arm64 image")
    sections = []
    for i in range(nsect):
        s = opt + opt_size + i * 40
        vsize, rva, _, raw = struct.unpack_from("<IIII", b, s + 8)
        flags = struct.unpack_from("<I", b, s + 36)[0]
        sections.append((rva, vsize, raw, flags & 0x2000_0000 != 0))

    def section(rva: int):
        return next((s for s in sections if s[0] <= rva < s[0] + s[1]), None)

    def at(rva: int) -> int:
        s = section(rva)
        if s is None:
            raise SystemExit(f"{path}: RVA {rva:#x} outside every section")
        return s[2] + rva - s[0]

    def cstr(rva: int) -> str:
        o = at(rva)
        return b[o : b.index(b"\0", o)].decode("ascii")

    dir_rva, dir_size = struct.unpack_from("<II", b, opt + 112)
    if dir_rva == 0:
        return MACHINES[machine], []
    d = at(dir_rva)
    count, funcs, names, ords = struct.unpack_from("<IIII", b, d + 24)
    funcs, names, ords = at(funcs), at(names), at(ords)
    out = []
    for i in range(count):
        name = cstr(struct.unpack_from("<I", b, names + 4 * i)[0])
        index = struct.unpack_from("<H", b, ords + 2 * i)[0]
        rva = struct.unpack_from("<I", b, funcs + 4 * index)[0]
        forwarder = dir_rva <= rva < dir_rva + dir_size
        s = section(rva)
        out.append((name, not forwarder and s is not None and not s[3]))
    return MACHINES[machine], out


def listing(path: Path) -> tuple[str, list[tuple[str, bool]]]:
    """What `exports` gives, from the listing `--list` printed."""
    head, *body = path.read_text().splitlines()
    names = [(r.split()[0], r.endswith(" DATA")) for r in body if r.strip()]
    return head.removeprefix("; machine ").strip(), names


def rows(path: Path, label: str) -> set[str]:
    machine, names = listing(path) if path.suffix == ".txt" else exports(path)
    if machine != label:
        raise SystemExit(f"{path}: a {machine} image in the {label} directory")
    return {f"{n} DATA" if data else n for n, data in names}


def write(path: Path, dll: str, what: str, rows: set[str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    body = "".join(f"    {r}\n" for r in sorted(rows, key=lambda r: r.split()[0]))
    path.write_text(f'; {what} (scripts/gen_dll_defs.py).\nLIBRARY "{dll}"\nEXPORTS\n{body}')


def main() -> int:
    if len(sys.argv) == 3 and sys.argv[1] == "--list":
        machine, names = exports(Path(sys.argv[2]))
        print(f"; machine {machine}")
        print("".join(f"{n} DATA\n" if data else f"{n}\n" for n, data in sorted(names)), end="")
        return 0
    if len(sys.argv) != 6:
        print(__doc__, file=sys.stderr)
        return 2
    x64_dir, x64_build, arm_dir, arm_build, out = sys.argv[1:]
    x64 = {p.name.lower().removesuffix(".txt"): p for p in Path(x64_dir).iterdir()}
    arm = {p.name.lower().removesuffix(".txt"): p for p in Path(arm_dir).iterdir()}
    if x64.keys() != arm.keys():
        raise SystemExit(f"the directories hold different DLLs: {sorted(x64.keys() ^ arm.keys())}")
    builds = f"Windows {x64_build} x64 and {arm_build} arm64"
    for dll in sorted(x64):
        a, b = rows(x64[dll], "x64"), rows(arm[dll], "arm64")
        stem = dll.rsplit(".", 1)[0]
        write(Path(out) / f"{stem}.def", dll, f"The exports of {dll} on {builds}", a & b)
        for label, own in (("x64", a - b), ("arm64", b - a)):
            if own:
                what = f"The exports of {dll} on {builds} that only {label} has"
                write(Path(out) / label / f"{stem}.def", dll, what, own)
    return 0


if __name__ == "__main__":
    sys.exit(main())
