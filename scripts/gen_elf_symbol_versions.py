#!/usr/bin/env python3
"""Regenerate `src/badc_backend/versions/elf-<arch>.txt`, the symbol-version manifest
the ELF writer stamps into `.gnu.version_r` and the export list a hosted
link resolves a name no bundled header binds against.

The manifest states the version requirement badc records for every name
the bundled headers bind to a Linux shared library, and for every name
the libraries `-lc` and `-lm` stand for export under a public glibc
version: libc.so.6, libm.so.6 and the dynamic linker, which GNU ld's
libc.so script adds, and libgcc_s for the unwinder. A program may declare such a function itself (C17
7.1.4p2), so a name no bundled header declares still links. An object
is marked `data` with its size and the alignment a copy of it takes. It
is committed data: the link reads it instead of a library on the build
machine, so the same command emits the same image on every host.

Two inputs decide an entry:

  * the version definitions a reference glibc carries for the symbol,
    read from a library on the machine running this script;
  * the ABI floor, the oldest glibc release the images are meant to load
    against.

A symbol takes the newest version at or below the floor -- the
definition a link against a sysroot holding that release would bind --
and, when the floor predates the symbol, the oldest version it has.
glibc never withdraws a version definition, so a recent reference
library still carries everything an older release defined and the two
inputs reproduce that release's default set. Version namespaces other
than `GLIBC_` (libgcc's `GCC_x.y`) carry no release ordering the floor
can be compared against; those take the reference library's default.

The floor cannot decide a symbol whose newer version implements a
different interface rather than the same one. Every symbol whose floor
pick and the library's current default are distinct implementations --
different addresses -- must be listed in `src/badc_backend/versions/minimums.txt`,
which states either the minimum version the bundled headers' interface
needs or that the two implement the same interface, and why. An
unreviewed one stops the run.

The names come from `badc --dump-bindings`, so the manifest and the
headers cannot drift apart on a preprocessing subtlety; a unit test
holds the two in step.

Run once per architecture on a machine of that architecture, against a
built badc:

    scripts/gen_elf_symbol_versions.py --arch x86_64
    scripts/gen_elf_symbol_versions.py --arch aarch64

`readelf` from binutils or llvm supplies the symbol table.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
HEADERS = REPO / "libc" / "include"

# The libraries whose every public export the manifest lists, by
# architecture: those GNU ld's libc.so and libm.so name.
EXPORTING = {
    "x86_64": ["libc.so.6", "libm.so.6", "ld-linux-x86-64.so.2"],
    "aarch64": ["libc.so.6", "libm.so.6", "ld-linux-aarch64.so.1"],
}
# gcc's driver ends a link with `--as-needed -lgcc_s`. What that library has
# for arithmetic is in badc's own runtime; the manifest lists the unwinder.
LIBGCC = "libgcc_s.so.1"
UNWINDER = re.compile(r"_Unwind_|__(de)?register_frame")

# Where a soname is looked for, ordered as the loader prefers.
LIB_DIRS = [
    "/lib/{arch}-linux-gnu",
    "/usr/lib/{arch}-linux-gnu",
    "/lib64",
    "/usr/lib64",
    "/lib",
    "/usr/lib",
]


def header_bindings(badc: str, arch: str) -> dict[str, set[str]]:
    """Map each soname to the symbols the bundled headers bind to it, as
    badc's own preprocessor resolves them for the target."""
    r = subprocess.run(
        [badc, "--dump-bindings", f"--target=linux-{'x64' if arch == 'x86_64' else arch}"], capture_output=True, text=True
    )
    if r.returncode != 0:
        sys.exit(f"{badc} --dump-bindings failed: {r.stderr.strip()}")
    out: dict[str, set[str]] = {}
    for line in r.stdout.splitlines():
        soname, symbol = line.split()
        out.setdefault(soname, set()).add(symbol)
    return out


def locate(soname: str, arch: str) -> str | None:
    for pattern in LIB_DIRS:
        path = os.path.join(pattern.format(arch=arch), soname)
        if os.path.exists(path):
            return path
    return None


def readelf(path: str, what: str = "-sDW") -> str:
    for tool in ("readelf", "llvm-readelf", "eu-readelf"):
        try:
            r = subprocess.run([tool, what, path], capture_output=True, text=True)
        except FileNotFoundError:
            continue
        if r.returncode == 0:
            return r.stdout
    sys.exit(f"no readelf could read {path}")


def library_versions(
    path: str,
) -> tuple[
    dict[str, dict[str, str]], dict[str, str], dict[str, dict[str, tuple[int, int]]]
]:
    """`(symbol -> {version: address}, symbol -> default version, object ->
    (size, alignment))` for one library. The address separates a
    compatibility definition that is a second name for the current one
    from a distinct implementation. An object's alignment is the one GNU ld
    gives a copy of it, which the link reads off a library image too: the
    defining section's, lowered until the object's offset in it is a
    multiple."""
    versions: dict[str, dict[str, str]] = {}
    default: dict[str, str] = {}
    objects: dict[str, dict[str, tuple[int, int]]] = {}
    sections: dict[int, tuple[int, int]] = {}
    for line in readelf(path, "-SW").splitlines():
        m = re.match(r"\s*\[\s*(\d+)\]\s+\S+\s+\S+\s+([0-9a-f]+)\s", line)
        if m:
            sections[int(m.group(1))] = (int(m.group(2), 16), int(line.split()[-1]))
    for line in readelf(path).splitlines():
        fields = line.split()
        if len(fields) < 8 or not fields[0].endswith(":"):
            continue
        if fields[6] in ("UND", "ABS") or fields[3] == "TLS":
            continue
        token = fields[7]
        if "@@" in token:
            name, version = token.split("@@", 1)
            default[name] = version
        elif "@" in token:
            name, version = token.split("@", 1)
        else:
            continue
        versions.setdefault(name, {})[version] = fields[1]
        if fields[3] == "OBJECT":
            value = int(fields[1], 16)
            base, align = sections[int(fields[6])]
            align = max(align, 1)
            while (value - base) % align:
                align //= 2
            size = int(fields[2], 0) if fields[2].startswith("0x") else int(fields[2])
            objects.setdefault(name, {})[version] = (size, max(align, 1))
    return versions, default, objects


def public(versions: dict[str, str]) -> bool:
    """Whether a symbol has a version a program may bind: a numbered glibc
    release, not `GLIBC_PRIVATE`."""
    return any(release(v) is not None for v in versions)


GLIBC = re.compile(r"^GLIBC_(\d+(?:\.\d+)*)$")


def release(version: str) -> tuple[int, ...] | None:
    m = GLIBC.match(version)
    return tuple(int(p) for p in m.group(1).split(".")) if m else None


MINIMUMS = REPO / "src" / "badc_backend" / "versions" / "minimums.txt"


def read_minimums() -> dict[tuple[str, str], tuple[str | None, str]]:
    """`(soname, symbol) -> (minimum version or None, reason)` from
    `src/badc_backend/versions/minimums.txt`. A `[version]` or `[-]` head opens a
    section and states its reason, continued on indented lines; the
    rows under it are `<soname> <symbol>` at column zero."""
    out: dict[tuple[str, str], tuple[str | None, str]] = {}
    minimum: str | None = None
    reason: list[str] = []
    for raw in MINIMUMS.read_text().splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("["):
            head, close, rest = line[1:].partition("]")
            if not close:
                sys.exit(f"{MINIMUMS}: malformed section `{line}`")
            minimum = None if head == "-" else head
            if minimum is not None and not GLIBC.match(minimum):
                sys.exit(f"{MINIMUMS}: `{minimum}` is not a glibc version")
            reason = [rest.strip()] if rest.strip() else []
            continue
        if raw[:1].isspace():
            if not reason:
                sys.exit(f"{MINIMUMS}: `{line}` continues no reason")
            reason.append(line)
            continue
        fields = line.split()
        if len(fields) != 2:
            sys.exit(f"{MINIMUMS}: malformed row `{line}`")
        if not reason:
            sys.exit(f"{MINIMUMS}: `{line}` is under no section")
        out[(fields[0], fields[1])] = (minimum, " ".join(reason))
    return out


def required(
    versions: dict[str, str], default: str | None, floor: tuple[int, ...]
) -> str | None:
    """The version to require, per the floor rule in the module header."""
    releases = {v: release(v) for v in versions}
    numbered = {v: r for v, r in releases.items() if r is not None}
    if not numbered:
        return default
    at_or_below = [v for v, r in numbered.items() if r <= floor]
    if at_or_below:
        return max(at_or_below, key=lambda v: numbered[v])
    return min(numbered, key=lambda v: numbered[v])


def needs_review(
    versions: dict[str, str], chosen: str | None, default: str | None
) -> bool:
    """Whether the floor's pick and the library's current default are
    distinct implementations. Two names for one address cannot differ in
    behavior; two addresses can, and which one the bundled headers
    describe is not something the floor decides."""
    if chosen is None or default is None or chosen == default:
        return False
    return versions.get(chosen) != versions.get(default)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--arch", required=True, choices=("x86_64", "aarch64"))
    ap.add_argument("--floor", default="2.17", help="oldest glibc release to bind against")
    ap.add_argument("--out", default=None)
    ap.add_argument("--badc", default=str(REPO / "target" / "release" / "badc"))
    args = ap.parse_args()
    floor = tuple(int(p) for p in args.floor.split("."))

    bindings = header_bindings(args.badc, args.arch)
    reference = subprocess.run(
        ["sh", "-c", "ldd --version 2>/dev/null | head -1"], capture_output=True, text=True
    ).stdout.strip()

    minimums = read_minimums()
    unreviewed: list[str] = []
    body: list[str] = []
    exporting = EXPORTING[args.arch]
    for soname in sorted({*bindings, *exporting, LIBGCC}):
        path = locate(soname, args.arch)
        if path is None:
            sys.exit(f"{soname}: not found for {args.arch}")
        versions, default, objects = library_versions(path)
        bound = bindings.get(soname, set())
        exported = {n for n, v in versions.items() if public(v)} if soname in exporting else set()
        if soname == LIBGCC:
            exported = {n for n in versions if UNWINDER.match(n)}
        body.append(f"[{soname}]")
        width = max(len(s) for s in bound | exported)
        for symbol in sorted(bound | exported):
            raised = False
            if symbol in versions:
                # A version the reference library defines, chosen by the
                # floor rule, then by the review where it recorded one.
                version = required(versions[symbol], default.get(symbol), floor)
                reviewed = minimums.get((soname, symbol))
                if reviewed is None and needs_review(
                    versions[symbol], version, default.get(symbol)
                ):
                    unreviewed.append(f"{soname} {symbol}")
                minimum, reason = reviewed or (None, "")
                if minimum is not None:
                    if minimum not in versions[symbol]:
                        sys.exit(f"{soname}: {symbol} has no {minimum} to raise to")
                    # A namespace with no release ordering sorts
                    # below any recorded glibc minimum.
                    raised = release(minimum) > (release(version) or ())
                    if raised:
                        version = minimum
                        print(f"{soname}: {symbol} raised to {minimum}: {reason}")
            else:
                # Not exported by the reference library, so the floor rule
                # has nothing to apply; the manifest records no requirement
                # rather than one this library cannot be checked against.
                version = None
            entry = f"{symbol:<{width}} {version or '-'}"
            shape = objects.get(symbol, {}).get(version or "")
            if shape is not None:
                entry += f" data {shape[0]} {shape[1]}"
            if raised:
                entry += "  # minimum from src/badc_backend/versions/minimums.txt"
            body.append(entry)
        body.append("")
    if unreviewed:
        sys.exit(
            "src/badc_backend/versions/minimums.txt states nothing for a symbol whose "
            "floor pick is a different implementation from the library's "
            "current default:\n  " + "\n  ".join(unreviewed)
        )

    text = [
        f"# ELF symbol-version manifest for {args.arch}, generated by",
        "# scripts/gen_elf_symbol_versions.py. Committed data: the link reads",
        "# this instead of a shared object on the build machine.",
        "#",
        f"# ABI floor: glibc {args.floor}. Each symbol takes the newest version",
        "# at or below the floor, else the oldest version it has, unless",
        "# src/badc_backend/versions/minimums.txt raises it -- which it does only where",
        "# the older definition implements a different interface, and says so.",
        f"# Reference library: {reference or 'unknown'}.",
        "#",
        "# `[soname]` opens a library; each line under it names a symbol the",
        "# bundled headers bind to it or the library exports under a public",
        "# glibc version, or libgcc_s for the unwinder, and the version the",
        "# image requires. `data SIZE",
        "# ALIGN` marks an object with the size and alignment a copy of it",
        "# takes. `-` is a symbol the reference library does not export, which",
        "# the floor rule cannot answer for: no requirement is recorded, so a",
        "# link that resolves the name elsewhere is not held to this library's",
        "# ABI. Every binding and every public export is listed, which is what",
        "# holds the manifest, the headers and the library in step.",
        "",
    ] + body
    out = Path(args.out) if args.out else REPO / "src" / "badc_backend" / "versions" / f"elf-{args.arch}.txt"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(text).rstrip("\n") + "\n")
    print(f"{out}: {sum(1 for l in body if l and not l.startswith('['))} symbols")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
