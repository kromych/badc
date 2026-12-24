#!/usr/bin/env python3
"""Compare, byte for byte, the Zig 0.17.1 compiler built through badc with
the one built through a control C compiler. Linux only.

The source is the GitHub archive of Zig 0.17.1's tagged commit, mirrored on
the vendor-deps release and checked against its sha256. Each chain is Zig's
no-LLVM bootstrap in its own copy of it:
bootstrap.c builds zig1 from zig1.wasm, zig1 emits zig2.c and
compiler_rt.c, the chain's C compiler builds zig2, and zig2 builds stage3.
The control chain's C compiler is the system `cc`; the badc chain's is
`badc --gnu`.

The comparison builds then run one at a time in the control copy, each
under `taskset -c 0`. The compiler sizes its thread pool by the CPUs it may
run on, and with several threads their order of completion reaches the
output. Every build sees the same paths: ZIG_LIB_DIR, a cache directory
emptied before the build, and an install prefix renamed after it.

  control-stage4  the control chain's stage3 builds the compiler
  badc-stage4     the badc chain's stage3 builds the compiler
  badc-stage5     badc-stage4 builds the compiler

The script exits 0 when control-stage4, badc-stage4 and badc-stage5 are
identical. `--zig-fe` names a Zig compiler badc built from Zig's sources,
which takes the place of the badc chain's stage3; the script then exits 0
when control-stage4 and badc-stage5 are identical, as the name Zig gives
its `builtin` module's cache directory depends on the building compiler's
data layout (see `BUILTIN_DIR`). `--report` writes each step's exit
status and time and each build's size and sha256 as JSON, for a failed
run as well.
"""

from __future__ import annotations

import argparse
import filecmp
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tarfile
import time
from pathlib import Path

DEMO_DIR = Path(__file__).resolve().parent
ROOT = DEMO_DIR.parents[1]

ZIG_VERSION = "0.17.1"
ZIG_COMMIT = "be248cc1fdc3cc654f9ec8ba68514bcb93b204fe"
TARBALL = f"zig-{ZIG_VERSION}-{ZIG_COMMIT[:8]}.tar.gz"
TARBALL_SHA256 = "7b967c32bc38d13d8452049a6d2bc46573e372e82013b9bbe941d8c171d4cc8a"

# Why a stage a badc-built compiler builds may differ from the control.
# TODO(#3096): count badc-stage4 once Zig's hash leaves out addresses.
BUILTIN_DIR = (
    "Builtin.hash hashes the address of target.cpu.model into the name of the "
    "`builtin` module's cache directory, and the name reaches .debug_line_str"
)

REPORT: dict = {"zig": ZIG_VERSION, "source": TARBALL, "steps": [], "builds": [], "comparisons": []}

# bootstrap.c runs $CC as one program. The badc chain's is this wrapper:
# badc in GNU mode, which zig.h's thread-local storage needs.
CC_WRAPPER = """#!/bin/sh
exec {badc} --gnu "$@"
"""


def log(msg: str) -> None:
    print(msg, flush=True)


def run(argv: list[str], cwd: Path, env: dict[str, str] | None = None) -> tuple[int, float]:
    t0 = time.monotonic()
    with (cwd / "fixpoint.log").open("a") as out:
        out.write(f"== {' '.join(argv)}\n")
        out.flush()
        rc = subprocess.call(
            argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT
        )
        secs = time.monotonic() - t0
        out.write(f"== rc={rc} {secs:.0f} s\n")
    return rc, secs


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def source(work: Path, tarball: Path | None) -> Path:
    """The unpacked source tree, from `tarball` or from the vendor-deps release."""
    tree = work / f"zig-{ZIG_COMMIT}"
    if (tree / "build.zig").is_file():
        return tree
    if tarball is None:
        sys.path.insert(0, str(ROOT / "scripts" / "vendor_deps"))
        import _fetch

        tarball = work / TARBALL
        _fetch.fetch_and_verify("vendor-deps-v1", TARBALL, tarball, TARBALL_SHA256, log)
    elif sha256_of(tarball) != TARBALL_SHA256:
        sys.exit(f"fixpoint: {tarball} is not the {TARBALL} of sha256 {TARBALL_SHA256}")
    log(f"fixpoint: unpacking {tarball.name}")
    with tarfile.open(tarball, "r:gz") as tf:
        tf.extractall(work, filter="data")
    # The source release's bootstrap.c names the version without "-bootstrap";
    # a compiler writes its builder's version into the .comment of what it links.
    boot = tree / "bootstrap.c"
    tagged = f'"{ZIG_VERSION}-bootstrap"'
    if boot.read_text().count(tagged) != 1:
        sys.exit(f"fixpoint: {boot} does not name {tagged} once")
    boot.write_text(boot.read_text().replace(tagged, f'"{ZIG_VERSION}"'))
    return tree


def bootstrap(work: Path, src: Path, name: str, cc: str) -> Path:
    """Runs the bootstrap in a fresh copy of `src` with `cc`; gives stage3's
    zig. Both Zig caches stay in the copy, so no chain takes another's."""
    tree = work / name
    shutil.rmtree(tree, ignore_errors=True)
    shutil.copytree(src, tree, symlinks=True)
    env = {
        **os.environ,
        "CC": cc,
        "ZIG_LOCAL_CACHE_DIR": str(tree / ".zig-cache"),
        "ZIG_GLOBAL_CACHE_DIR": str(tree / ".zig-global-cache"),
    }
    steps = [
        [cc, "-o", "bootstrap", "bootstrap.c"],
        ["./bootstrap"],
        ["./zig2", "build", "-p", "stage3", "-Dno-lib", f"-Dversion-string={ZIG_VERSION}"],
    ]
    for argv in steps:
        rc, secs = run(argv, tree, env)
        step = " ".join(argv[:2])
        REPORT["steps"].append({"chain": name, "step": step, "rc": rc, "seconds": round(secs)})
        log(f"fixpoint: {name}: {step} rc={rc} {secs:.0f} s")
        if rc != 0:
            sys.exit(f"fixpoint: {name} failed with rc={rc}; see {tree / 'fixpoint.log'}")
    return tree / "stage3" / "bin" / "zig"


def stage(work: Path, tree: Path, zig: Path, name: str) -> Path:
    """Builds the compiler in `tree` with `zig` on one CPU into `work/name`."""
    cache, prefix, dst = work / "cache", tree / "fixpoint-out", work / name
    for d in (cache, prefix, dst):
        shutil.rmtree(d, ignore_errors=True)
    env = {
        **os.environ,
        "ZIG_LIB_DIR": str(tree / "lib"),
        "ZIG_LOCAL_CACHE_DIR": str(cache / "local"),
        "ZIG_GLOBAL_CACHE_DIR": str(cache / "global"),
    }
    argv = ["taskset", "-c", "0", str(zig), "build", "-p", prefix.name, "-Dno-lib"]
    rc, secs = run([*argv, f"-Dversion-string={ZIG_VERSION}"], tree, env)
    build = {"name": name, "rc": rc, "seconds": round(secs)}
    REPORT["builds"].append(build)
    if rc != 0:
        sys.exit(f"fixpoint: {name} failed with rc={rc}; see {tree / 'fixpoint.log'}")
    prefix.rename(dst)
    out = dst / "bin" / "zig"
    build.update(bytes=out.stat().st_size, sha256=sha256_of(out))
    log(f"fixpoint: {name}: {secs:.0f} s, {build['bytes']} bytes, sha256 {build['sha256'][:16]}")
    return out


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--badc", type=Path, default=ROOT / "target" / "release" / "badc")
    ap.add_argument("--cc", default="cc", help="the control chain's C compiler")
    ap.add_argument("--work", type=Path, default=DEMO_DIR / "build_fixpoint")
    ap.add_argument("--tarball", type=Path, help=f"a local {TARBALL}")
    ap.add_argument("--control-stage3", type=Path, help="skip the control chain's bootstrap")
    ap.add_argument("--badc-stage3", type=Path, help="skip the badc chain's bootstrap")
    ap.add_argument("--zig-fe", type=Path, help="a Zig compiler badc built from Zig's sources")
    ap.add_argument("--report", type=Path, help="write the steps' and builds' results as JSON")
    args = ap.parse_args(argv)
    if sys.platform != "linux" or shutil.which("taskset") is None:
        sys.exit("fixpoint: needs Linux and taskset")
    t0 = time.monotonic()
    try:
        return compare(args)
    finally:
        if args.report:
            REPORT["seconds"] = round(time.monotonic() - t0)
            args.report.parent.mkdir(parents=True, exist_ok=True)
            args.report.write_text(json.dumps(REPORT, indent=2) + "\n")


def version(argv: list[str]) -> str:
    """The first line `argv` prints, empty when it cannot run."""
    try:
        out = subprocess.run(argv, capture_output=True, text=True, check=False).stdout
    except OSError:
        return ""
    return out.splitlines()[0] if out else ""


def compare(args: argparse.Namespace) -> int:
    REPORT["badc"] = version([str(args.badc), "--version"])
    REPORT["cc"] = version([args.cc, "--version"])
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    src = source(work, args.tarball and args.tarball.resolve())
    control = args.control_stage3 or bootstrap(work, src, "control", args.cc)
    if args.zig_fe:
        args.badc_stage3 = args.zig_fe
        REPORT["zig_fe"] = str(args.zig_fe.resolve())
    if args.badc_stage3 is None:
        wrapper = work / "badc-cc"
        wrapper.write_text(CC_WRAPPER.format(badc=args.badc.resolve()))
        wrapper.chmod(0o755)
    badc = args.badc_stage3 or bootstrap(work, src, "badc", str(wrapper))

    tree = work / "control"
    if not (tree / "build.zig").is_file():
        shutil.copytree(src, tree, symlinks=True)
    c4 = stage(work, tree, control.resolve(), "control-stage4")
    b4 = stage(work, tree, badc.resolve(), "badc-stage4")
    b5 = stage(work, tree, b4, "badc-stage5")
    shutil.rmtree(work / "cache", ignore_errors=True)
    same = True
    for a, b in [(c4, b4), (b4, b5)] + [(c4, b5)] * bool(args.zig_fe):
        eq = filecmp.cmp(a, b, shallow=False)
        counted = not args.zig_fe or (a, b) == (c4, b5)
        same &= eq or not counted
        names = {"a": a.parents[1].name, "b": b.parents[1].name}
        REPORT["comparisons"].append(names | {"identical": eq, "counted": counted})
        note = "" if counted else f", not counted: {BUILTIN_DIR}"
        log(f"fixpoint: {names['a']} {'==' if eq else '!='} {names['b']}{note}")
    return 0 if same else 1


if __name__ == "__main__":
    sys.exit(main())
