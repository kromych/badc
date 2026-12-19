#!/usr/bin/env python3
"""Check Hare's Darwin definitions against the SDK's C headers.

``check FILE...`` reads each Hare file's constants (``def NAME: type = value``)
and struct types (``type name = struct { ... }``), lays the structs out as
harec does, and compiles a C program that prints the C value of each constant
and the ``sizeof`` / ``offsetof`` of each struct and field, once with the host
cc and once with badc (``BADC``, or ``--badc``). Every value must equal the
Hare one; a name the headers do not define is a mismatch. Each libc binding
(``@symbol("name") fn``) the headers declare must take as many fixed
parameters as the C function, and be variadic when it is: Darwin's arm64 ABI
passes variadic arguments on the stack. Nor may the SDK mark it newer than
the macOS release badc's images require (``MACOS_MIN``).

``errno`` prints the ``def`` of every ``E*`` name ``<sys/errno.h>`` defines,
with the host cc's value, for ``rt/+darwin/errno.ha``; ``errno --module``
prints ``sys/+darwin/errno.ha``, with the C library's ``strerror`` text.

``port FILE`` prints FILE, another platform's Hare file, with the value of
each literal ``def`` replaced by the SDK's, written in the same radix, and
each type ``C_TYPES`` names defined as the SDK's C type, from clang's AST. A
``def`` the headers do not define is dropped and named on stderr.

``sys OPENBSD DARWIN`` writes the generated files of ``sys/+darwin``: the
types, socket and signal files ported from OpenBSD's, ``errno.ha``, and the
arm64 ``ucontext`` with its exception and thread states. ``sys --check`` requires DARWIN's files to be what it
would write, and checks the libc bindings of DARWIN's files as ``check`` does.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

# The headers `check`'s C program includes, which badc compiles as well.
CHECK_HEADERS = (
    "errno.h", "fcntl.h", "signal.h", "stddef.h", "stdio.h", "stdlib.h",
    "sys/mman.h", "sys/resource.h", "sys/time.h", "sys/types.h", "sys/wait.h",
    "unistd.h",
)

# The SDK headers the host's clang reads for `sys`'s values, types and libc
# functions.
HEADERS = (
    "dirent.h", "dlfcn.h", "errno.h", "fcntl.h", "limits.h", "netinet/in.h",
    "netinet/tcp.h", "poll.h", "sched.h", "signal.h", "stddef.h", "stdio.h",
    "stdlib.h", "sys/event.h", "sys/ioctl.h", "sys/mman.h", "sys/mount.h",
    "sys/param.h", "sys/resource.h", "sys/socket.h", "sys/stat.h",
    "sys/statvfs.h", "sys/sysctl.h", "sys/time.h", "sys/types.h", "sys/uio.h",
    "sys/un.h", "sys/ucontext.h", "sys/wait.h", "termios.h", "time.h", "unistd.h",
)

# The `minos` of the images badc links for macOS.
MACOS_MIN = "11.0"

# Size and alignment of Hare's scalar types on the 64-bit Darwin targets.
SCALARS = {
    "i8": 1, "u8": 1, "bool": 1, "i16": 2, "u16": 2, "i32": 4, "u32": 4,
    "int": 4, "uint": 4, "rune": 4, "f32": 4, "i64": 8, "u64": 8, "f64": 8,
    "size": 8, "uintptr": 8,
}

# The Hare types of `sys` that are the SDK's C types.
C_TYPES = {
    "time_t": "time_t", "clock_t": "clock_t", "clockid_t": "clockid_t",
    "suseconds_t": "suseconds_t", "dev_t": "dev_t", "ino_t": "ino_t",
    "nlink_t": "nlink_t", "id_t": "id_t", "pid_t": "pid_t", "uid_t": "uid_t",
    "gid_t": "gid_t", "off_t": "off_t", "blkcnt_t": "blkcnt_t",
    "blksize_t": "blksize_t", "nfds_t": "nfds_t", "mode_t": "mode_t",
    "sigset": "sigset_t", "rlim_t": "rlim_t", "socklen_t": "socklen_t",
    "sa_family_t": "sa_family_t",
    "rusage": "struct rusage", "timespec": "struct timespec",
    "timeval": "struct timeval", "st_flock": "struct flock",
    "dirent": "struct dirent", "pollfd": "struct pollfd", "iovec": "struct iovec",
    "itimerval": "struct itimerval", "stack_t": "stack_t", "stat": "struct stat",
    "winsize": "struct winsize", "termios": "struct termios",
    "rlimit": "struct rlimit", "kevent": "struct kevent", "fsid_t": "fsid_t",
    "in_addr": "struct in_addr", "sockaddr_in": "struct sockaddr_in",
    "in6_addr": "struct in6_addr", "sockaddr_in6": "struct sockaddr_in6",
    "sockaddr_un": "struct sockaddr_un", "msghdr": "struct msghdr",
    "cmsghdr": "struct cmsghdr", "ip_mreq": "struct ip_mreq",
    "ipv6_mreq": "struct ipv6_mreq", "fsstat": "struct statfs",
    "ucontext_t": "ucontext_t",
    "arm_exception_state64": "struct __darwin_arm_exception_state64",
    "arm_thread_state64": "struct __darwin_arm_thread_state64",
}

# The Hare enums of `sys` whose storage is the SDK's C type and whose
# members are the SDK's macros.
C_ENUMS = {"tcflag": "tcflag_t", "cc": "cc_t"}

# C's arithmetic types, and the typedefs Hare names, as Hare's.
C_SCALARS = {
    "size_t": "size", "__darwin_size_t": "size", "uintptr_t": "uintptr",
    "char": "u8", "signed char": "i8", "unsigned char": "u8", "short": "i16",
    "unsigned short": "u16", "int": "int", "unsigned int": "uint", "long": "i64",
    "unsigned long": "u64", "long long": "i64", "unsigned long long": "u64",
}


class CTypes:
    """The SDK's typedefs and records, from clang's JSON AST of `HEADERS`."""

    def __init__(self) -> None:
        source = "".join(f"#include <{h}>\n" for h in HEADERS)
        ast = subprocess.run(
            ["clang", "-x", "c", "-", "-fsyntax-only", "-Xclang", "-ast-dump=json"],
            input=source, capture_output=True, text=True, check=True).stdout
        self.typedefs: dict[str, str] = {}
        self.records: dict[str, dict] = {}
        # Each function's number of fixed parameters, and whether it is variadic.
        self.functions: dict[str, tuple[int, bool]] = {}
        for decl in json.loads(ast)["inner"]:
            if decl.get("kind") == "FunctionDecl":
                params = [p for p in decl.get("inner", []) if p.get("kind") == "ParmVarDecl"]
                self.functions[decl["name"]] = (len(params), bool(decl.get("variadic")))
            elif decl.get("kind") == "TypedefDecl":
                self.typedefs[decl["name"]] = decl["type"]["qualType"]
            elif decl.get("kind") == "RecordDecl" and decl.get("completeDefinition"):
                if "name" in decl:
                    self.records[f"{decl['tagUsed']} {decl['name']}"] = decl
        # A C type is the Hare type naming it, or naming the libc's own
        # typedef or record it stands for.
        self.hare = {self.typedefs[c]: h for h, c in reversed(C_TYPES.items())
                     if re.match(r"__darwin_|struct |union ", self.typedefs.get(c, ""))}
        self.hare.update({c: h for h, c in (C_TYPES | C_ENUMS).items()})

    def hare_type(self, c: str, defining: str = "") -> str:
        c = re.sub(r"\b(const|volatile)\s+", "", c).strip()
        if c in self.hare and self.hare[c] != defining:
            return self.hare[c]
        if m := re.fullmatch(r"(.+?)\s*\[(\d+)\]((?:\[\d+\])*)", c):
            return f"[{m.group(2)}]" + self.hare_type(m.group(1) + m.group(3))
        if c.endswith("*"):
            return "nullable *" + self.hare.get(c[:-1].strip(), "opaque")
        if c in C_SCALARS:
            return C_SCALARS[c]
        if c in self.typedefs:
            return self.hare_type(self.typedefs[c], defining)
        if c in self.records:
            return self.record(self.records[c])
        if c.startswith("enum "):
            return "int"
        raise ValueError(f"no Hare type for C `{c}`")

    def record(self, decl: dict) -> str:
        """A struct or union; a member of an unnamed record type is the
        record declared just before it, unnamed itself when it has no name."""
        fields, nested = [], None
        for f in decl["inner"]:
            if f.get("kind") == "RecordDecl":
                nested = f
            elif f.get("kind") == "FieldDecl":
                c = f["type"]["qualType"]
                ty = self.record(nested) if "(unnamed" in c or "(anonymous" in c else self.hare_type(c)
                ty = ty.replace("\n", "\n\t")
                fields.append(f"\t{f['name']}: {ty}," if f.get("name") else f"\t{ty},")
        return decl["tagUsed"] + " {\n" + "\n".join(fields) + "\n}"

    def definition(self, name: str) -> str:
        return f"export type {name} = {self.hare_type(C_TYPES[name], name)};"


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
    out = [f"#include <{h}>" for h in CHECK_HEADERS]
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


BINDING = re.compile(r'@symbol\("(\w+)"\)\s*fn\s+\w+\s*\(')


def hare_params(text: str, start: int) -> list[str]:
    """The parameters of the Hare parameter list that starts at `start`."""
    params, depth, begin = [], 1, start
    for i in range(start, len(text)):
        if text[i] in "([{":
            depth += 1
        elif text[i] in ")]}":
            depth -= 1
        if depth == 0 or (depth == 1 and text[i] == ","):
            params.append(text[begin:i].strip())
            begin = i + 1
        if depth == 0:
            break
    return [p for p in params if p]


def newer_than_min(names: list[str]) -> dict[str, str]:
    """The SDK's macOS release for each of `names` newer than `MACOS_MIN`."""
    source = "".join(f"#include <{h}>\n" for h in HEADERS)
    source += "void *refs[] = {" + ", ".join(f"(void *)&{n}" for n in names) + "};\n"
    r = subprocess.run(["clang", "-x", "c", "-", "-fsyntax-only", f"-mmacosx-version-min={MACOS_MIN}"],
                       input=source, capture_output=True, text=True, check=True)
    return dict(re.findall(r"'(\w+)' is only available on macOS ([\d.]+) or newer", r.stderr))


def prototypes(files: list[Path]) -> int:
    functions = CTypes().functions
    checked = bad = 0
    bound: list[tuple[Path, str]] = []
    for f in files:
        text = strip_comments(f.read_text())
        for m in BINDING.finditer(text):
            if m.group(1) not in functions:
                continue
            params = hare_params(text, m.end())
            variadic = bool(params) and params[-1] == "..."
            hare = (len(params) - variadic, variadic)
            checked += 1
            bound.append((f, m.group(1)))
            if hare != functions[m.group(1)]:
                c = functions[m.group(1)]
                print(f"darwin_abi: {f}: {m.group(1)} takes {hare[0]} parameters"
                      f"{' and ...' * hare[1]}, C {c[0]}{' and ...' * c[1]}")
                bad += 1
    newer = newer_than_min(sorted({name for _, name in bound}))
    for f, name in bound:
        if name in newer:
            print(f"darwin_abi: {f}: {name} needs macOS {newer[name]}, badc's images {MACOS_MIN}")
            bad += 1
    print(f"darwin_abi: {checked} libc bindings checked, {bad} mismatches")
    return bad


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
    bad += prototypes(files)
    return 1 if bad else 0


LITERAL_DEF = re.compile(
    r"^(\s*(?:export\s+)?def\s+(\w+)\s*:\s*\w+\s*=\s*)(-?)(0x[0-9a-fA-F_]+|0o[0-7_]+|\d[\d_]*)(\s*;.*)$")


def sdk_values(names: list[str]) -> dict[str, int]:
    """The value of each of `names` the SDK's headers define, by the host cc."""
    body = [f"#include <{h}>" for h in HEADERS] + ["int main(void) {"]
    for n in names:
        body += [f"#ifdef {n}", f'    printf("{n} %lld\\n", (long long)({n}));', "#endif"]
    body += ["    return 0;", "}"]
    with tempfile.TemporaryDirectory() as tmp:
        src, exe = Path(tmp) / "values.c", Path(tmp) / "values"
        src.write_text("\n".join(body) + "\n")
        subprocess.run([os.environ.get("CC", "cc"), str(src), "-o", str(exe)], check=True)
        out = subprocess.run([str(exe)], capture_output=True, text=True, check=True).stdout
    return {n: int(v) for n, v in (line.split() for line in out.splitlines())}


def in_radix(value: int, like: str) -> str:
    sign, mag = ("-" if value < 0 else ""), abs(value)
    if like.startswith("0x"):
        digits = f"{mag:x}"
        return sign + "0x" + (digits.upper() if any(c in "ABCDEF" for c in like) else digits)
    if like.startswith("0o"):
        return f"{sign}0o{mag:o}"
    return f"{sign}{mag}"


TYPE_DEF = re.compile(r"^export type (\w+) = ")
ENUM_DEF = re.compile(r"^(export type (\w+) = enum )\w+( \{)$")
MEMBER = re.compile(r"^(\t(\w+) = )(-?)(0x[0-9a-fA-F_]+|0o[0-7_]+|\d[\d_]*)(,.*)$")


# OpenBSD's `sys` declarations with no Darwin counterpart.
OPENBSD_ONLY = {"nullpromise", "ptmget", "fid", "fhandle", "mount_info", "PATH_PTMDEV"}

# Darwin's own `sys` constants, each group with its comment, appended to
# types.ha with the SDK's values.
DARWIN_DEFS = (
    ("Darwin's clocks without a counterpart on the other platforms.",
     (("CLOCK_MONOTONIC_RAW", "clockid_t"), ("CLOCK_UPTIME_RAW", "clockid_t"))),
    ("The number of CPUs available to the process.", (("HW_AVAILCPU", "int"),)),
)

DECL = re.compile(r"^export (?:type|def) (\w+)\b")


def drop_decls(lines: list[str], names: set[str]) -> list[str]:
    """`lines` without the declarations of `names`, each with its comment."""
    out: list[str] = []
    closing = None
    for line in lines:
        if closing is not None:
            closing = None if line == closing else closing
            continue
        if (d := DECL.match(line)) and d.group(1) in names:
            while out and out[-1].startswith("//"):
                out.pop()
            if not line.endswith(";"):
                closing = "};"
            continue
        out.append(line)
    return out


def single_blanks(lines: list[str]) -> list[str]:
    return [line for i, line in enumerate(lines) if line or not i or lines[i - 1]]


def port(file: Path) -> str:
    """FILE with the SDK's values and types; what the SDK lacks is named on stderr."""
    lines = drop_decls(file.read_text().splitlines(), OPENBSD_ONLY)
    names = [m.group(2) for line in lines if (m := LITERAL_DEF.match(line) or MEMBER.match(line))]
    values = sdk_values(names)
    ctypes, skipping, enum, out = CTypes(), False, False, []

    def value_line(m: re.Match) -> None:
        if m.group(2) in values:
            out.append(m.group(1) + in_radix(values[m.group(2)], m.group(4)) + m.group(5))
        else:
            print(f"darwin_abi: the SDK does not define {m.group(2)}", file=sys.stderr)

    for line in lines:
        if skipping:
            skipping = line != "};"
            continue
        if (e := ENUM_DEF.match(line)) and e.group(2) in C_ENUMS:
            storage = ctypes.hare_type(C_ENUMS[e.group(2)], e.group(2))
            out.append(e.group(1) + storage + e.group(3))
            enum = True
            continue
        if enum:
            enum = line != "};"
            if m := MEMBER.match(line):
                value_line(m)
            else:
                out.append(line)
            continue
        if (t := TYPE_DEF.match(line)) and t.group(1) in C_TYPES:
            out.append(ctypes.definition(t.group(1)))
            skipping = not line.endswith(";")
            continue
        if m := LITERAL_DEF.match(line):
            value_line(m)
        else:
            out.append(line)
    return "\n".join(single_blanks(out)) + "\n"


def darwin_defs() -> str:
    values = sdk_values([n for _, defs in DARWIN_DEFS for n, _ in defs])
    out = []
    for comment, defs in DARWIN_DEFS:
        out += ["", f"// {comment}"]
        out += [f"export def {n}: {ty} = {values[n]};" for n, ty in defs]
    return "\n".join(out) + "\n"


def sdk_errnos() -> list[tuple[str, int, str]]:
    """Each `E*` name `<sys/errno.h>` defines, its value and its strerror."""
    sdk = subprocess.run(["xcrun", "--show-sdk-path"], capture_output=True, text=True,
                         check=True).stdout.strip()
    header = Path(sdk) / "usr/include/sys/errno.h"
    names = list(dict.fromkeys(re.findall(r"^#define\s+(E[A-Z0-9]+)\s", header.read_text(), re.M)))
    body = ["#include <errno.h>", "#include <stdio.h>", "#include <string.h>", "int main(void) {"]
    for n in names:
        body += [f"#ifdef {n}", f'    printf("{n} %d %s\\n", {n}, strerror({n}));', "#endif"]
    body += ["    return 0;", "}"]
    with tempfile.TemporaryDirectory() as tmp:
        src, exe = Path(tmp) / "errno.c", Path(tmp) / "errno"
        src.write_text("\n".join(body) + "\n")
        subprocess.run([os.environ.get("CC", "cc"), str(src), "-o", str(exe)], check=True)
        out = subprocess.run([str(exe)], capture_output=True, text=True, check=True).stdout
    return [(n, int(v), text) for n, v, text in (line.split(" ", 2) for line in out.splitlines())]


def errno_defs(module: bool) -> str:
    """The `def` of each errno, typed `int`; with `module`, `sys`'s errno.ha:
    the `errno` type, `strerror`, `errname`, and the `def`s typed `errno`."""
    errnos = sdk_errnos()
    if not module:
        return "".join(f"export def {n}: int = {v};\n" for n, v, _ in errnos)
    first: dict[int, tuple[str, str]] = {}
    for n, v, text in errnos:
        first.setdefault(v, (n, text))
    out = [LICENSE, "// Represents an error returned from the Darwin kernel.",
           "export type errno = !int;", ""]
    for doc, fn, field in (
            ("Obtains a human-friendly reading of an [[errno]] (e.g. \"Operation not\n// permitted\").",
             "strerror", 1),
            ("Gets the programmer-friendly name for an [[errno]] (e.g. EPERM).", "errname", 0)):
        out += [f"// {doc}", f"export fn {fn}(err: errno) str = {{", "\tswitch (err) {"]
        for n, text in first.values():
            out += [f"\tcase {n} =>", f"\t\treturn \"{(n, text)[field]}\";"]
        out += ["\tcase =>", "\t\treturn unknown_errno(err);", "\t};", "};", ""]
    for n, v, _ in errnos:
        alias = first[v][0]
        out.append(f"export def {n}: errno = {v if alias == n else alias};")
    return "\n".join(out) + "\n"


LICENSE = "// SPDX-License-Identifier: MPL-2.0\n// (c) Hare authors <https://harelang.org>\n"


def sys_files(openbsd: Path) -> dict[str, str]:
    """The generated files of `sys/+darwin`, by name, from OpenBSD's `sys`;
    `+aarch64.ha` has the machine state `ucontext_t.uc_mcontext` begins with."""
    ctypes = CTypes()
    return {
        "types.ha": port(openbsd / "types.ha") + darwin_defs(),
        "socket.ha": port(openbsd / "socket.ha"),
        "signal.ha": port(openbsd / "signal.ha"),
        "errno.ha": errno_defs(module=True),
        "+aarch64.ha": LICENSE + "\n" + "\n\n".join(
            ctypes.definition(t)
            for t in ("ucontext_t", "arm_exception_state64", "arm_thread_state64")
        ) + "\n",
    }


def write_sys(openbsd: Path, darwin: Path, check_only: bool) -> int:
    stale = 0
    for name, text in sys_files(openbsd).items():
        path = darwin / name
        if not check_only:
            path.write_text(text)
        elif not path.is_file() or path.read_text() != text:
            print(f"darwin_abi: {path} is not what the SDK generates")
            stale += 1
    if check_only:
        stale += prototypes(sorted(darwin.glob("*.ha")))
    return 1 if stale else 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("check")
    c.add_argument("--badc", default=os.environ.get("BADC", "badc"))
    c.add_argument("files", nargs="+", type=Path)
    e = sub.add_parser("errno")
    e.add_argument("--module", action="store_true")
    p = sub.add_parser("port")
    p.add_argument("file", type=Path)
    g = sub.add_parser("sys")
    g.add_argument("--check", action="store_true")
    g.add_argument("openbsd", type=Path)
    g.add_argument("darwin", type=Path)
    args = ap.parse_args()
    if args.cmd == "errno":
        sys.stdout.write(errno_defs(args.module))
        return 0
    if args.cmd == "port":
        sys.stdout.write(port(args.file))
        return 0
    if args.cmd == "sys":
        return write_sys(args.openbsd, args.darwin, args.check)
    return check(args.files, args.badc)


if __name__ == "__main__":
    sys.exit(main())
