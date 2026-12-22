#!/usr/bin/env python3
"""gcc's libgm2 helpers for the smoke's runs over gm2's own PIM library.

gm2's PIM library imports definition modules that libgm2 implements in C++
(`errno`, `termios`, `wrapc`, and others). They are C++ -- `extern "C"`,
unnamed parameters -- so a host C++ compiler builds the ones FORWARDED
reaches, with `libgm2/config.h` for configure's results. badc binds a
definition module that has no implementation module under each procedure's
bare name, where libgm2 defines `m2pim_<module>_<procedure>`; a generated
bridge forwards the procedures FORWARDED names, typed from their definition
modules, and defines the `M2RTS_RegisterModule` the helpers' constructors
call, whose initializers are empty. libgm2 implements a module of LACKING
only with a header the host lacks; there it is not forwarded, and
`lacking_reached` names the programs that import it.

    python3 demos/modula2/libgm2.py [--bridge]
"""

from __future__ import annotations

import concurrent.futures as cf
import os
import platform
import re
import shlex
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIBGM2 = HERE / "src" / "libgm2" / "libgm2"
GM2_LIBS = HERE / "src" / "gm2" / "gcc" / "m2" / "gm2-libs"
PREFIX = "m2pim"

# The procedures of libgm2's modules that the gm2-pim programs reach.
FORWARDED = (
    ("errno", "geterrno"),
    ("termios", "InitTermios"),
    ("termios", "KillTermios"),
    ("termios", "SetFlag"),
    ("termios", "tcsdrain"),
    ("termios", "tcsflush"),
    ("wrapc", "ReadOnly"),
    ("wrapc", "SeekEnd"),
    ("wrapc", "SeekSet"),
    ("wrapc", "WriteOnly"),
    ("wrapc", "isfinite"),
    ("wrapc", "isfinitef"),
    ("wrapc", "isfinitel"),
    ("wrapc", "isnanf"),
    ("wrapc", "isnanl"),
    ("wrapc", "signbit"),
    ("wrapc", "signbitf"),
    ("wrapc", "signbitl"),
    ("SysExceptions", "InitExceptionHandlers"),
    ("ldtoa", "ldtoa"),
)

# Modules libgm2 implements only with a header some hosts lack, by
# sys.platform; `libgm2/config.h` leaves the header out there too.
LACKING = {"win32": {"termios": "<termios.h>"}}

# C library functions `libm.def` names that a host spells otherwise:
# (sys.platform, name, C type, the host's name). badc's LONGREAL is a double,
# as macOS's long double is.
RENAMED = (
    ("darwin", "exp10", "double", "__exp10"),
    ("darwin", "exp10f", "float", "__exp10f"),
    ("darwin", "exp10l", "double", "__exp10"),
)

# (badc's C type, libgm2's): badc's BITSET has 64 elements and its LONGREAL
# is a double, where gm2's are C's unsigned int and long double.
SCALARS = {
    "INTEGER": ("int", "int"),
    "CARDINAL": ("unsigned", "unsigned"),
    "LONGINT": ("long long", "long long"),
    "LONGCARD": ("unsigned long long", "unsigned long long"),
    "BOOLEAN": ("bool", "bool"),
    "CHAR": ("char", "char"),
    "SHORTREAL": ("float", "float"),
    "REAL": ("double", "double"),
    "ADDRESS": ("void *", "void *"),
    "BITSET": ("unsigned long long", "unsigned"),
    "LONGREAL": ("double", "long double"),
}


class Unforwardable(Exception):
    pass


def _text(path: Path) -> str:
    """A module's source with its comments, which nest, removed."""
    text = path.read_text(errors="replace")
    while True:
        stripped = re.sub(r"\(\*(?:(?!\(\*|\*\)).)*\*\)", " ", text, flags=re.S)
        if stripped == text:
            return stripped
        text = stripped


def _definition(module: str) -> str:
    return _text(GM2_LIBS / f"{module}.def")


def lacking() -> dict[str, str]:
    """This host's LACKING modules, with the header each needs."""
    return LACKING.get(sys.platform, {})


def forwarded() -> tuple[tuple[str, str], ...]:
    """FORWARDED without this host's LACKING modules."""
    return tuple(f for f in FORWARDED if f[0] not in lacking())


def _imports(path: Path) -> set[str]:
    text = _text(path)
    found = set(re.findall(r"\bFROM\s+(\w+)\s+IMPORT\b", text))
    for group in re.findall(r"(?:^|;)\s*IMPORT\s+([\w\s,]+);", text):
        found.update(re.findall(r"\w+", group))
    return found


def lacking_reached(program: Path, dirs: list[Path]) -> list[str]:
    """The LACKING modules of this host that `program` imports, directly or
    through the definition and implementation modules found in `dirs`."""
    seen: set[str] = set()
    todo = sorted(_imports(program))
    while todo:
        m = todo.pop()
        if m in seen:
            continue
        seen.add(m)
        for d in dirs:
            for ext in (".def", ".mod"):
                if (d / f"{m}{ext}").is_file():
                    todo += sorted(_imports(d / f"{m}{ext}"))
    return sorted(seen & lacking().keys())


def _ctype(name: str, decls: dict[str, str], where: str) -> tuple[str, str]:
    if name in SCALARS:
        return SCALARS[name]
    body = decls.get(name)
    if body is None:
        raise Unforwardable(f"{where}: type {name} is not declared in its module")
    if body.startswith("("):
        n = len(body.strip("() ").split(","))
        return ("unsigned char" if n <= 256 else "unsigned short", "int")
    if body.startswith(("POINTER", "PROCEDURE")) or body == "ADDRESS":
        return ("void *", "void *")
    if re.fullmatch(r"\w+", body):
        return _ctype(body, decls, where)
    raise Unforwardable(f"{where}: type {name} = {body} has no C mapping")


def _forwarder(module: str, proc: str) -> str:
    text = _definition(module)
    decls = {m[1]: " ".join(m[2].split())
             for m in re.finditer(r"(?m)^\s*(\w+)\s*=\s*([^;]+);", text)}
    where = f"{module}.{proc}"
    head = re.search(rf"PROCEDURE\s+{proc}\s*(?:\(([^)]*)\))?\s*(?::\s*(\w+))?\s*;", text)
    if head is None:
        raise Unforwardable(f"{where}: no such procedure in {module}.def")
    params: list[tuple[str, str]] = []
    for group in filter(str.strip, (head[1] or "").split(";")):
        names, _, ty = group.partition(":")
        is_var = names.split()[0] == "VAR"
        if ty.split()[:2] == ["ARRAY", "OF"]:
            raise Unforwardable(f"{where}: open array parameters are not forwarded")
        ours, theirs = _ctype(ty.strip(), decls, where)
        if is_var and ours != theirs:
            raise Unforwardable(f"{where}: VAR {ty.strip()} differs in size")
        stars = " *" if is_var else ""
        for _ in names.replace("VAR", " ").split(","):
            params.append((ours + stars, theirs + stars))
    ret = _ctype(head[2], decls, where) if head[2] else ("void", "void")
    ours = ", ".join(f"{p[0]} a{i}" for i, p in enumerate(params)) or "void"
    theirs = ", ".join(p[1] for p in params) or "void"
    args = ", ".join(f"a{i}" for i in range(len(params)))
    target = f"{PREFIX}_{module}_{proc}"
    return (f"{ret[1]} {target}({theirs});\n"
            f"{ret[0]} {proc}({ours}) {{ return {target}({args}); }}\n")


def bridge() -> str:
    """The bridge's C++ source."""
    procs = [p for _, p in forwarded()]
    if len(set(procs)) != len(procs):
        raise Unforwardable("two forwarded procedures share a name")
    body = "".join(_forwarder(m, p) for m, p in forwarded())
    body += "".join(f"{t} {theirs}({t});\n{t} {name}({t} a0) {{ return {theirs}(a0); }}\n"
                    for host, name, t, theirs in RENAMED if host == sys.platform)
    hook = "void (*)(int, char **, char **)"
    return ("// Generated by demos/modula2/libgm2.py.\nextern \"C\" {\n" + body +
            f"void {PREFIX}_M2RTS_RegisterModule(const char *, const char *, {hook}, {hook},"
            " void (*)(void)) {}\n}\n")


def sources() -> list[Path]:
    """The libgm2 files `forwarded()` reaches, with the modules they import."""
    todo = sorted({m for m, _ in forwarded()})
    seen: list[str] = []
    while todo:
        m = todo.pop()
        if m in seen:
            continue
        seen.append(m)
        text = (LIBGM2 / f"lib{PREFIX}" / f"{m}.cc").read_text(errors="replace")
        todo += re.findall(r"(?m)^[^#\n]*\bIMPORT\s*\(\s*(\w+)\s*,", text)
    return [LIBGM2 / f"lib{PREFIX}" / f"{m}.cc" for m in sorted(seen)]


def compiler() -> tuple[list[str], dict[str, str] | None] | None:
    """The C++ compiler and its environment: `$CXX`, else `c++`, `clang++` or
    `g++`; on Windows cl, with the MSVC tools and SDK `_win_kits` finds, whose
    objects follow the ABI badc links with."""
    if os.environ.get("CXX"):
        return shlex.split(os.environ["CXX"]), None
    if os.name != "nt":
        found = next(filter(None, map(shutil.which, ("c++", "clang++", "g++"))), None)
        return ([found], None) if found else None
    sys.path.insert(0, str(HERE.parent))
    import _win_kits

    target = "windows-arm64" if platform.machine().upper() == "ARM64" else "windows-x64"
    kits, vc = _win_kits.sdk_dirs(target), _win_kits.msvc_tools(target)
    if kits is None or vc is None:
        return None
    arch = _win_kits.ARCH[target]
    cl = vc / "bin" / ("Hostarm64" if arch == "arm64" else "Hostx64") / arch / "cl.exe"
    env = {k: v for k, v in os.environ.items() if k not in ("INCLUDE", "CL", "_CL_")}
    env["INCLUDE"] = ";".join(map(str, [vc / "include", *kits[1]]))
    return [str(cl)], env


def _command(cxx: list[str], src: Path, obj: Path) -> list[str]:
    inc = [HERE / "libgm2", LIBGM2 / "libm2iso"]
    if Path(cxx[0]).stem.lower() in ("clang-cl", "cl"):
        return cxx + ["/nologo", "/c", "/TP", "/EHs-c-", "/GR-", "/GS-", "/Zl", "/w",
                      *[f"/I{d}" for d in inc], str(src), f"/Fo{obj}"]
    # The JIT links the helpers into a shared image.
    return cxx + ["-std=c++11", "-fPIC", "-fno-exceptions", "-fno-rtti", "-w",
                  *[f"-I{d}" for d in inc], "-c", str(src), "-o", str(obj)]


def build(tmp: Path, jobs: int) -> tuple[list[Path], str]:
    """The helpers' and the bridge's objects, or none and the reason."""
    found = compiler()
    if found is None:
        return [], "not built: no C++ compiler"
    cxx, env = found
    (tmp / "libgm2-bridge.cc").write_text(bridge())
    srcs = [*sources(), tmp / "libgm2-bridge.cc"]
    objs = [tmp / f"libgm2-{s.stem}.o" for s in srcs]
    if shutil.which(cxx[0]) is None:
        return [], f"not built: no C++ compiler at {cxx[0]}"
    with cf.ThreadPoolExecutor(max_workers=jobs) as pool:
        runs = list(pool.map(lambda so: subprocess.run(
            _command(cxx, *so), capture_output=True, text=True, env=env), zip(srcs, objs)))
    for s, r in zip(srcs, runs):
        if r.returncode != 0:
            why = (r.stdout + r.stderr).strip()[:300]
            return [], f"not built: {Path(cxx[0]).name} fails on {s.name}: {why}"
    return objs, f"built with {Path(cxx[0]).name}"


def unresolved(stderr: str) -> list[str]:
    """The symbols a link reports undefined that a gm2-libs definition module
    without an implementation module declares, as `module.procedure`: the
    procedures the helpers, the bridge, or the host's C library leave out."""
    names = set(re.findall(r"undefined reference to `([^`']+)[`']", stderr))
    out = []
    for d in sorted(GM2_LIBS.glob("*.def")) if names else []:
        if not (GM2_LIBS / f"{d.stem}.mod").is_file():
            text = _text(d)
            out += [f"{d.stem}.{n}" for n in sorted(names)
                    if re.search(rf"PROCEDURE\s+{re.escape(n)}\b", text)]
    return out


if __name__ == "__main__":
    if sys.argv[1:] == ["--bridge"]:
        print(bridge(), end="")
    else:
        print((compiler() or (["no C++ compiler"], None))[0][0])
