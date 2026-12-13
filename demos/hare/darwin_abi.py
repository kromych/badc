#!/usr/bin/env python3
"""Check Hare's Darwin definitions against the SDK's C headers.

``check FILE...`` reads each Hare file's constants (``def NAME: type = value``)
and struct types (``type name = struct { ... }``), lays the structs out as
harec does, and compiles a C program that prints the C value of each constant
and the ``sizeof`` / ``offsetof`` of each struct and field, once with the host
cc and once with badc (``BADC``, or ``--badc``). Every value must equal the
Hare one; a name the headers do not define is a mismatch.

``errno`` prints the ``def`` of every ``E*`` name ``<sys/errno.h>`` defines,
with the host cc's value, for ``rt/+darwin/errno.ha``.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HEADERS = (
    "errno.h", "fcntl.h", "signal.h", "stddef.h", "stdio.h", "stdlib.h",
    "sys/mman.h", "sys/resource.h", "sys/time.h", "sys/types.h", "sys/wait.h",
    "unistd.h",
)

# Size and alignment of Hare's scalar types on the 64-bit Darwin targets.
SCALARS = {
    "i8": 1, "u8": 1, "bool": 1, "i16": 2, "u16": 2, "i32": 4, "u32": 4,
    "int": 4, "uint": 4, "rune": 4, "f32": 4, "i64": 8, "u64": 8, "f64": 8,
    "size": 8, "uintptr": 8,
}

DEF = re.compile(r"^(?:export\s+)?def\s+(\w+)\s*:\s*\w+\s*=\s*([^;]+);", re.M)
ALIAS = re.compile(r"^(?:export\s+)?type\s+(\w+)\s*=\s*([\w\[\]*]+)\s*;", re.M)
STRUCT = re.compile(r"^(?:export\s+)?type\s+(\w+)\s*=\s*struct\s*\{(.*?)\};", re.M | re.S)


def strip_comments(text: str) -> str:
    return re.sub(r"//[^\n]*", "", text)


def int_value(text: str, known: dict[str, int]) -> int:
    text = text.strip()
    if text in known:
        return known[text]
    text = text.replace("_", "")
    if text.startswith("0o"):
        return int(text[2:], 8)
    return int(text, 0)


class Layout:
    def __init__(self) -> None:
        self.aliases: dict[str, str] = {}
        self.structs: dict[str, list[tuple[str, str]]] = {}

    def size_align(self, ty: str) -> tuple[int, int]:
        ty = ty.strip()
        if ty.startswith("*") or ty.startswith("nullable"):
            return 8, 8
        m = re.fullmatch(r"\[(\d+)\](.+)", ty)
        if m:
            size, align = self.size_align(m.group(2))
            return int(m.group(1)) * size, align
        if ty in SCALARS:
            return SCALARS[ty], SCALARS[ty]
        if ty in self.aliases:
            return self.size_align(self.aliases[ty])
        if ty in self.structs:
            return self.struct_layout(ty)[1:]
        raise ValueError(f"no layout for Hare type `{ty}`")

    def struct_layout(self, name: str) -> tuple[list[tuple[str, int]], int, int]:
        offset, widest, fields = 0, 1, []
        for field, ty in self.structs[name]:
            size, align = self.size_align(ty)
            offset = -(-offset // align) * align
            fields.append((field, offset))
            offset += size
            widest = max(widest, align)
        return fields, -(-offset // widest) * widest, widest


def read_hare(files: list[Path]) -> tuple[dict[str, int], Layout]:
    consts: dict[str, int] = {}
    layout = Layout()
    for f in files:
        text = strip_comments(f.read_text())
        for name, ty in ALIAS.findall(text):
            layout.aliases[name] = ty
        for name, body in STRUCT.findall(text):
            fields = [p.split(":", 1) for p in body.split(",") if p.strip()]
            layout.structs[name] = [(n.strip(), t.strip()) for n, t in fields]
        for name, value in DEF.findall(text):
            consts[name] = int_value(value, consts)
    return consts, layout


def expected_lines(consts: dict[str, int], layout: Layout) -> list[str]:
    lines = [f"{name} {value}" for name, value in consts.items()]
    for name, ty in layout.aliases.items():
        lines.append(f"sizeof({name}) {layout.size_align(ty)[0]}")
    for name in layout.structs:
        fields, size, _ = layout.struct_layout(name)
        lines.append(f"sizeof(struct {name}) {size}")
        lines += [f"offsetof(struct {name}, {f}) {off}" for f, off in fields]
    return lines


def c_program(consts: dict[str, int], layout: Layout) -> str:
    out = [f"#include <{h}>" for h in HEADERS]
    out.append('#define P(x) printf("%s %lld\\n", #x, (long long)(x))')
    out.append("int main(void) {")
    for name in consts:
        out += [f"#ifdef {name}", f"    P({name});", "#else",
                f'    printf("{name} undefined\\n");', "#endif"]
    out += [f"    P(sizeof({name}));" for name in layout.aliases]
    for name in layout.structs:
        out.append(f"    P(sizeof(struct {name}));")
        out += [f"    P(offsetof(struct {name}, {f}));" for f, _ in layout.structs[name]]
    out += ["    return 0;", "}"]
    return "\n".join(out) + "\n"


def run_c(cc: list[str], source: Path, work: Path, label: str) -> list[str]:
    exe = work / f"abi-{label}"
    r = subprocess.run([*cc, str(source), "-o", str(exe)], capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"darwin_abi: {label} failed to compile the check:\n{r.stderr}")
    return subprocess.run([str(exe)], capture_output=True, text=True, check=True).stdout.splitlines()


def check(files: list[Path], badc: str) -> int:
    consts, layout = read_hare(files)
    want = expected_lines(consts, layout)
    bad = 0
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        source = work / "abi.c"
        source.write_text(c_program(consts, layout))
        for label, cc in (("cc", [os.environ.get("CC", "cc")]), ("badc", [badc, "-q"])):
            got = run_c(cc, source, work, label)
            for w, g in zip(want, got, strict=True):
                if w != g:
                    print(f"darwin_abi: {label}: Hare `{w}`, C `{g}`")
                    bad += 1
    print(f"darwin_abi: {len(want)} values checked in {len(files)} files, {bad} mismatches")
    return 1 if bad else 0


def errno_defs() -> int:
    sdk = subprocess.run(["xcrun", "--show-sdk-path"], capture_output=True, text=True,
                         check=True).stdout.strip()
    header = Path(sdk) / "usr/include/sys/errno.h"
    names = list(dict.fromkeys(re.findall(r"^#define\s+(E[A-Z0-9]+)\s", header.read_text(), re.M)))
    body = ["#include <errno.h>", "#include <stdio.h>", "int main(void) {"]
    for n in names:
        body += [f"#ifdef {n}", f'    printf("export def {n}: int = %d;\\n", {n});', "#endif"]
    body += ["    return 0;", "}"]
    with tempfile.TemporaryDirectory() as tmp:
        src, exe = Path(tmp) / "errno.c", Path(tmp) / "errno"
        src.write_text("\n".join(body) + "\n")
        subprocess.run([os.environ.get("CC", "cc"), str(src), "-o", str(exe)], check=True)
        sys.stdout.write(subprocess.run([str(exe)], capture_output=True, text=True,
                                        check=True).stdout)
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("check")
    c.add_argument("--badc", default=os.environ.get("BADC", "badc"))
    c.add_argument("files", nargs="+", type=Path)
    sub.add_parser("errno")
    args = ap.parse_args()
    if args.cmd == "errno":
        return errno_defs()
    return check(args.files, args.badc)


if __name__ == "__main__":
    sys.exit(main())
