#!/usr/bin/env python3
"""Write `libc/header-targets.txt`, the measurement `src/c5/headers.rs` is
held against: `probe` rows one reference compiler's cells (the table's
legend), `merge` joins them. The Windows arm64 column is the x86-64 cell,
or clang's aarch64 resource-header cell where that differs from x86-64's
or the x86-64 cell is gcc's own header, unless that cell is `c`.

    probe --cc gcc --owner "rpm -qf --qf %{NAME}" --platform "glibc|kernel-headers|gcc" \
        --describe "$(ldd --version | head -1)"
    probe --cc /usr/bin/clang --describe "SDK MacOSX $(xcrun --show-sdk-version)"
    probe --cc gcc --owner "pacman -Qoq" --platform "mingw-w64-x86_64-(headers|crt|winpthreads|gcc)$" \
        --describe "$(pacman -Q mingw-w64-x86_64-headers mingw-w64-x86_64-crt | paste -sd' ')"
    probe --resource-only --cc "clang --target=aarch64-w64-mingw32"    (and x86_64)
    merge MAC LINUX_A64 LINUX_X64 WIN_X64 CLANG_X64 CLANG_A64
    --self-test
"""

from __future__ import annotations

import argparse
import os
import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
REGISTRY = REPO / "src" / "c5" / "headers.rs"
TABLE = REPO / "libc" / "header-targets.txt"
TARGETS = ["macos-aarch64", "linux-aarch64", "linux-x64", "windows-x64", "windows-arm64"]

# The feature-test macros that open every interface, and the headers a
# platform's other headers assume are already included.
FEATURES = "#define _GNU_SOURCE 1\n#define _XOPEN_SOURCE 700\n#define _DARWIN_C_SOURCE 1\n"
PREREQS = {
    "posix": ["sys/types.h", "sys/socket.h", "netinet/in.h", "stdint.h", "stddef.h"],
    "windows": ["winsock2.h", "windows.h"],
}


def is_clang(cc: list[str]) -> bool:
    """Whether the reference compiler is clang, whose -w also silences the
    warnings -Werror= names and which stops at 20 errors by default."""
    return "clang" in subprocess.run(cc + ["--version"], capture_output=True, text=True).stdout


def require_current_badc(badc: str) -> None:
    """Stop unless `badc` embeds this tree's headers, which the tables
    measure: a release build without the `full` feature leaves an older
    `target/release/badc` in place."""
    out = subprocess.run([badc, "--dump-headers"], capture_output=True, check=True).stdout
    parts = re.split(rb"^// ===== (.+) =====\n", out, flags=re.M)
    embedded = {n.decode(): t.rstrip(b"\n") for n, t in zip(parts[1::2], parts[2::2])}
    stale = [f.relative_to(root).as_posix()
             for root in (REPO / "libc" / "include", REPO / "libc" / "compiler" / "include")
             for f in sorted(root.rglob("*.h"))
             if embedded.get(f.relative_to(root).as_posix()) != f.read_bytes().rstrip(b"\n")]
    if stale:
        sys.exit(f"{badc} embeds other headers than libc/ has ({', '.join(stale[:4])}); "
                 "rebuild it: cargo build --release --features full")


def registry_names() -> list[str]:
    text = REGISTRY.read_text()
    start = text.index("static EMBEDDED_HEADERS")
    body = text[start : text.index("];", start)]
    return re.findall(r'header!\(\s*"([^"]+)"', body)


def run(cmd: list[str], src: str) -> subprocess.CompletedProcess:
    with tempfile.TemporaryDirectory() as tmp:
        path = os.path.join(tmp, "probe.c")
        with open(path, "w") as f:
            f.write(src)
        return subprocess.run(cmd + [path], capture_output=True, text=True)


def first_include(stderr: str, name: str) -> str | None:
    """The file `-H` reports for the unit's own `#include <name>`."""
    tail = os.path.normcase("/" + name)
    for line in stderr.splitlines():
        path = line[2:].strip()
        if line.startswith(". ") and os.path.normcase(path.replace("\\", "/")).endswith(tail):
            return path
    return None


def first_error(stderr: str) -> str:
    lines = [line.strip() for line in stderr.splitlines() if "error" in line]
    return lines[0] if lines else ""


def lacks_a_header(stderr: str) -> bool:
    """Whether a unit's first error is an include file not found (clang's
    and gcc's wording)."""
    missing = r"fatal error: ('[^']+' file not found|.+: No such file or directory)$"
    return bool(re.search(missing, first_error(stderr)))


def probe(args: argparse.Namespace) -> int:
    cc = shlex.split(args.cc)
    if args.resource_only:
        cc += ["-ffreestanding", "-nostdlibinc"]
    names = registry_names()
    src = "".join(f"#if __has_include(<{n}>)\nHAS {i}\n#endif\n" for i, n in enumerate(names))
    pre = run(cc + ["-E", "-P"], src)
    if pre.returncode != 0:
        sys.stderr.write(pre.stderr)
        return 1
    found = {int(m) for m in re.findall(r"^HAS (\d+)$", pre.stdout, re.M)}
    windows = re.search(r"^#define _WIN32 ", run(cc + ["-E", "-dM"], "").stdout, re.M)
    lead = FEATURES + "".join(f"#include <{p}>\n" for p in PREREQS["windows" if windows else "posix"])
    syntax = cc + ["-fsyntax-only", "-w", "-H", "-x", "c"]
    version = subprocess.run(cc + ["--version"], capture_output=True, text=True).stdout
    print(f"# {version.splitlines()[0]}" + (f", {args.describe}" if args.describe else ""))
    for i, name in enumerate(names):
        if i not in found:
            print(f"{name}\t-\t-")
            continue
        alone = run(syntax, f"#include <{name}>\n")
        path = first_include(alone.stderr, name)
        owner = "?" if args.owner else "-"
        if args.owner and path:
            q = subprocess.run(shlex.split(args.owner) + [path], capture_output=True, text=True)
            owner = q.stdout.strip() or "?"
        if alone.returncode == 0:
            cell = "y"
        elif args.resource_only and lacks_a_header(alone.stderr):
            # The C library, which a resource-only probe leaves out.
            cell = "c"
            sys.stderr.write(f"{name}: {cell}: {first_error(alone.stderr)}\n")
        else:
            after = run(syntax, f"{lead}#include <{name}>\n")
            cell = "p" if after.returncode == 0 else "f"
            sys.stderr.write(f"{name}: {cell}: {first_error(alone.stderr)}\n")
        if args.platform and not re.match(args.platform, owner):
            cell = "o"
        print(f"{name}\t{cell}\t{owner}")
    return 0


def read_probe(path: str) -> tuple[str, dict[str, tuple[str, str]]]:
    lines = Path(path).read_text().splitlines()
    rows = {}
    for line in lines[1:]:
        name, cell, owner = line.split("\t")
        rows[name] = (cell, owner)
    return lines[0].lstrip("# "), rows


def windows_arm64_cell(x64: tuple[str, str], clang_x64: str, clang_a64: str) -> str:
    """The windows-arm64 cell of a header whose windows-x64 cell and owner
    are `x64`: mingw-w64's header tree serves every architecture, so its
    cell carries over unless clang's resource headers differ between the
    two; the compiler's own headers are the x86-64 compiler's, and arm64
    takes the cell of its own compiler's resource headers, unless those
    fail only for the C library (`c`), which the x86-64 cell measured."""
    cell, owner = x64
    if clang_a64 == "c":
        return cell
    if owner.endswith("-gcc") or clang_x64 != clang_a64:
        return clang_a64
    return cell


def self_test() -> int:
    cases = [
        # mingw-w64's header, the same on both architectures.
        ((("p", "mingw-w64-x86_64-headers"), "-", "-"), "p"),
        # gcc's x86 extension header, reached through x86-64's winnt.h.
        ((("p", "mingw-w64-x86_64-gcc"), "f", "f"), "f"),
        # gcc's x86 umbrella, which clang's aarch64 copy refuses.
        ((("y", "mingw-w64-x86_64-gcc"), "y", "f"), "f"),
        # A clang resource header only the aarch64 copy compiles.
        ((("-", "-"), "f", "y"), "y"),
        # gcc's header over the C library, which the resource probes lack.
        ((("y", "mingw-w64-x86_64-gcc"), "c", "c"), "y"),
    ]
    for args, want in cases:
        got = windows_arm64_cell(*args)
        if got != want:
            print(f"measure_header_targets self-test: {args} -> {got}, want {want}",
                  file=sys.stderr)
            return 1
    errors = {
        "x.h:13:10: fatal error: 'stdlib.h' file not found\n": True,
        "x.h:13:10: fatal error: math.h: No such file or directory\n": True,
        'x.h:11:2: error: "Never use <x.h> directly"\nfatal error: \'y.h\' file not found\n': False,
    }
    for stderr, want in errors.items():
        if lacks_a_header(stderr) != want:
            print(f"measure_header_targets self-test: {stderr!r} -> {not want}", file=sys.stderr)
            return 1
    return 0


def merge(args: argparse.Namespace) -> int:
    (mac, la64, lx64, wx64, rx64, ra64) = (read_probe(p) for p in args.probes)
    cols = [mac, la64, lx64, wx64]
    names = registry_names()
    for name in names:
        cell, owner = wx64[1][name]
        if owner.endswith("-gcc") and rx64[1][name][0] == "-":
            sys.exit(f"{name}: gcc's own header on windows-x64, absent from clang's")
    lines = [
        "# Which bundled headers each target's reference toolchain ships, written",
        "# by scripts/measure_header_targets.py. src/c5/headers.rs holds every",
        "# registry entry's target set against this table.",
        "#",
        "# y  found by `__has_include`; `#include` alone compiles",
        "# p  found; compiles after the feature-test macros and base headers",
        "# f  found; does not compile (an architecture `#error`)",
        "# o  found in a package outside the C library, SDK and compiler",
        "# -  not found",
        "#",
    ]
    for target, (desc, _) in zip(TARGETS, cols):
        lines.append(f"# {target}: {desc.strip()}")
    lines.append(f"# {TARGETS[4]}: the {TARGETS[3]} cell (mingw-w64 installs one header tree for")
    lines.append(f"#   every architecture), or the cell of {ra64[0]}'s resource headers for")
    lines.append("#   aarch64-w64-mingw32 where it differs from x86_64-w64-mingw32's or the")
    lines.append(f"#   {TARGETS[3]} cell is gcc's own header, unless it fails only for want")
    lines.append("#   of the C library")
    lines += ["#", "# name\t" + "\t".join(TARGETS)]
    for name in names:
        cells = [col[1][name][0] for col in cols]
        cells.append(windows_arm64_cell(wx64[1][name], rx64[1][name][0], ra64[1][name][0]))
        lines.append(name + "\t" + "\t".join(cells))
    TABLE.write_text("\n".join(lines) + "\n")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--self-test", action="store_true")
    sub = ap.add_subparsers(dest="cmd")
    p = sub.add_parser("probe")
    p.add_argument("--cc", required=True, help="the reference compiler command")
    p.add_argument("--resource-only", action="store_true",
                   help="the compiler's own headers only; `c` marks one that fails only for "
                   "want of the C library")
    p.add_argument("--owner", help="a command printing the package that owns a file")
    p.add_argument("--platform", help="a regex matching the packages of the platform")
    p.add_argument("--describe", help="text appended to the compiler's version line")
    m = sub.add_parser("merge")
    m.add_argument("probes", nargs=6, help="the probes, in the order of the example")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if args.cmd is None:
        ap.error("a command is required")
    return probe(args) if args.cmd == "probe" else merge(args)


if __name__ == "__main__":
    sys.exit(main())
