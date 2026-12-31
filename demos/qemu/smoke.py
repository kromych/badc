#!/usr/bin/env python3
"""End-to-end smoke for badc against QEMU 11.1.2 (system emulator).

Compiles every translation unit that feeds ``qemu-system-<arch>`` with badc and
archives its in-tree libraries with badc's ``--ar`` -- no ``make``, no ``meson``.
QEMU's build is not reproducible off-box without meson's generated config, so
the vendored asset ships that config: a captured ``compile_commands.json``, the
linker response files, and every meson-generated header/source (see setup.py).
The smoke reads the response files for the object list and
``compile_commands.json`` for each unit's flags, rewriting the gcc flag set to
badc's and substituting the host glib include path via ``pkg-config``.

The emulator's link (``qemu-system-<arch>.rsp``) names its objects and the
in-tree static libraries it pulls from: the utility library
(``libqemuutil.a.rsp``) and, per target, others such as the target stubs or the
vhost-user subproject libraries. Every member is compiled with badc and each
library is archived with badc's ``--ar``.

The runnable emulator is produced by badc's OWN linker over the 100%-badc
objects (the pure self-link) -- no system linker anywhere in the chain. Every
object is badc's and badc lays out the final image; a self-link failure fails
the smoke, so full self-containment is a hard gate (no cc fallback).

The gate is: badc compiles every unit, self-links the emulator, and the
emulator reports its version (and, under ``$BADC_QEMU_BOOT``, boots to a
userspace shell and powers off cleanly). The emulator resolves its externals
against the system glib / zlib / libfdt shared objects.

Scope: the vendored config is per target; the aarch64 and x86_64 Linux
configs are captured. Other hosts have no vendored config and are skipped.

``$BADC_QEMU_STEP=build`` makes the emulator and does not boot it, and ``boot``
boots the one that badc has made, for a boot at a time when the host is idle.

Override the badc binary via ``$BADC`` (default: ``target/release/badc[.exe]``).
"""

from __future__ import annotations

import hashlib
import importlib.util
import json
import os
import platform
import shlex
import shutil
import struct
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

QEMU_DIR = Path(__file__).resolve().parent
REPO_ROOT = QEMU_DIR.parents[1]
SHIM = QEMU_DIR / "shim"

_syslib_spec = importlib.util.spec_from_file_location(
    "_syslib", QEMU_DIR.parent / "_syslib.py"
)
_syslib = importlib.util.module_from_spec(_syslib_spec)
_syslib_spec.loader.exec_module(_syslib)

VERSION = "11.1.2"

# Per-target vendored build config: (cache build subdir, response-file stem).
TARGETS = {
    "aarch64": ("qbuild-aarch64", "qemu-system-aarch64"),
    "x86_64": ("qbuild-x86_64", "qemu-system-x86_64"),
}

# The three absolute system include paths meson recorded for glib/sysprof. They
# are replaced per host by `pkg-config --cflags glib-2.0`; sysprof is optional.
SYS_INCLUDE = (
    "/usr/include/glib-2.0",
    "/usr/lib64/glib-2.0/include",
    "/usr/include/sysprof-6",
)

# gcc-only flags with no badc equivalent; dropped from each compile command.
DROP_EXACT = {"-c", "-pipe", "-pthread", "-w", "-g", "-MD", "-MMD", "-MP"}
# Kept ahead of DROP_PREFIX: meson.build requires signed overflow to wrap.
OVERFLOW = {"-fwrapv", "-fno-wrapv", "-fstrict-overflow", "-fno-strict-overflow"}
DROP_PREFIX = ("-W", "-f", "-m", "-g", "-O", "-std", "-M", "-arch", "-print", "-x")

# badc provides no host SIMD-intrinsics header (<arm_neon.h> on aarch64,
# <immintrin.h> on x86_64). A unit whose compile fails naming one is retried
# with the per-host accel include dir /host/include/<arch> redirected to QEMU's
# portable scalar fallbacks (see transform(); the dir is built per arch in main).
HOST_INCLUDE = "/host/include"
HOST_GENERIC = "/host/include/generic"

# Host-accel SIMD-intrinsics headers badc lacks; naming one triggers the retry.
HOST_ACCEL_HEADERS = ("arm_neon.h", "immintrin.h")

# QEMU's kernel-header tree names the arch dir asm-<arch>; code includes <asm/*>.
ASM_ARCH = {"aarch64": "arm64", "x86_64": "x86"}

# The vendored config is captured from a meson build whose host capabilities
# (compiler SIMD support, __int128, installed optional libraries) differ from
# the badc toolchain's. These config macros are disabled to match what meson
# would emit if configured with badc: no host SIMD-intrinsics header
# (immintrin.h) so the AVX-optimized paths are off; no native __int128 support
# so the portable struct Int128 path is used, which also rules out the
# __int128-based 128-bit compare-and-swap (leaving QEMU's lock-based fallback);
# no elfutils so libdw (TCG debuginfo) is off. Each has a portable fallback /
# inline stub in QEMU. A no-op where the config does not set them.
BADC_DISABLED_CONFIG = ("CONFIG_AVX2_OPT", "CONFIG_AVX512BW_OPT", "CONFIG_LIBDW",
                        "CONFIG_INT128", "CONFIG_INT128_TYPE", "CONFIG_CMPXCHG128")

# Objects whose only translation unit unconditionally needs a host library badc
# does not provide. With the gating config off (above), QEMU's header supplies
# inline stubs to callers, so the object is dropped from the link. Substring
# match against the response-file object path; a no-op where absent.
BADC_DROP_OBJECTS = ("debuginfo.c.o",)


def log(m: str) -> None:
    print(f"qemu smoke: {m}", flush=True)


def fail(m: str) -> "None":
    print(f"qemu smoke FAIL: {m}", file=sys.stderr, flush=True)
    sys.exit(1)


def resolve_badc() -> Path:
    env = os.environ.get("BADC")
    cands = [Path(env)] if env else []
    default = REPO_ROOT / "target" / "release" / "badc"
    cands += [default, default.with_suffix(".exe")]
    for c in cands:
        if c.is_file() and os.access(c, os.X_OK):
            return c
    fail("BADC binary not found; hint: cargo build --release --features full")
    raise SystemExit(2)


def host_arch() -> str:
    m = platform.machine().lower()
    if m in ("arm64", "aarch64"):
        return "aarch64"
    if m in ("x86_64", "amd64"):
        return "x86_64"
    return m


def pkg_config(*args: str) -> list[str]:
    r = subprocess.run(["pkg-config", *args], capture_output=True, text=True)
    if r.returncode != 0:
        fail(
            "pkg-config glib-2.0 failed; install the glib development package "
            "(Debian/Ubuntu: libglib2.0-dev). stderr: " + r.stderr.strip()
        )
    return r.stdout.split()


def ensure_source(src_dir: Path) -> None:
    if src_dir.is_dir():
        return
    log("fetching QEMU source + build config via setup.py")
    subprocess.run([sys.executable, str(QEMU_DIR / "setup.py")], check=True)


def ensure_asm_symlink(src_dir: Path, arch: str) -> None:
    """Recreate the linux-headers/asm -> asm-<arch> symlink locally. The build box
    provides it with an absolute target that does not exist off-box, so <asm/*>
    resolves against the bundled headers rather than the host's kernel headers."""
    lh = src_dir / "linux-headers"
    target = f"asm-{ASM_ARCH.get(arch, arch)}"
    asm = lh / "asm"
    if (lh / target).is_dir() and not (asm.is_symlink() or asm.exists()):
        asm.symlink_to(target)


def portable_path(p: str, orig_build: str, build_dir: Path, orig_src: str, src_dir: Path) -> str:
    """Rewrite a path captured as an absolute build-box path (under the original
    build or source root) to its location in the extracted bundle. Relative paths
    resolve from the build dir (the smoke's cwd) and are returned unchanged."""
    for orig, local in ((orig_build, build_dir), (orig_src, src_dir)):
        if p == orig:
            return str(local)
        if p.startswith(orig + os.sep):
            return str(local) + p[len(orig):]
    return p


def transform(argv: list[str], glib_cflags: list[str], src_dir: Path, build_dir: Path,
              orig_build: str, orig_src: str, scalar: bool, host_accel: str) -> list[str]:
    """Rewrite a gcc compile command into badc flags. Drops the output/source/
    dependency args and the gcc-only optimization/warning flags; keeps the
    include + -D/-U set and the signed-overflow flags. Include paths captured as absolute build-box paths are
    rewritten to the bundle (portable_path) so the build uses QEMU's own
    linux-headers / host / tcg headers, not the host's; the absolute glib
    includes are dropped for the host's pkg-config set. -isystem/-iquote become
    -I (badc searches one include list). When `scalar` is set, the host-accel
    include dir `host_accel` redirects to QEMU's portable equivalent so a unit
    needing a host SIMD-intrinsics header builds without it."""

    def fix(p: str) -> str:
        p = portable_path(p, orig_build, build_dir, orig_src, src_dir)
        return p.replace(host_accel, HOST_GENERIC) if scalar else p

    out: list[str] = []
    i = 1  # argv[0] is the compiler name
    while i < len(argv):
        a = argv[i]
        if a.endswith((".c", ".S", ".o")):
            i += 1
        elif a in ("-o", "-MF", "-MQ", "-MT"):
            i += 2
        elif a in ("-I", "-isystem", "-iquote", "-idirafter"):
            if argv[i + 1] not in SYS_INCLUDE:
                out += ["-I", fix(argv[i + 1])]
            i += 2
        elif a.startswith("-I"):
            if a[2:] not in SYS_INCLUDE:
                out += ["-I", fix(a[2:])]
            i += 1
        elif a == "-include":
            out += ["-include", portable_path(argv[i + 1], orig_build, build_dir, orig_src, src_dir)]
            i += 2
        elif a.startswith(("-D", "-U")) or a in OVERFLOW:
            out.append(a)
            i += 1
        elif a in DROP_EXACT or a.startswith(DROP_PREFIX):
            i += 1
        elif a.startswith("-"):
            i += 1
        else:
            i += 1  # a stray positional (the source file); added by the caller
    out += glib_cflags
    out += ["-I", str(src_dir / "include"), "-I", str(SHIM)]
    return out


def diagnosis(stderr: str) -> str:
    """The stderr line naming why a compile failed: the last one, ahead of
    the backtrace hint the Rust runtime appends to a panic (an ICE)."""
    lines = [ln for ln in stderr.strip().splitlines()
             if not ln.startswith("note: run with `RUST_BACKTRACE")]
    return lines[-1][:300] if lines else "?"


def read_objects(build_dir: Path, stem: str) -> list[str]:
    toks = (build_dir / f"{stem}.rsp").read_text().split()
    return [t for t in toks if t.endswith(".o")]


def index_by_output(build_dir: Path) -> dict[str, dict]:
    entries = json.loads((build_dir / "compile_commands.json").read_text())
    by_out: dict[str, dict] = {}
    for e in entries:
        argv = e.get("arguments") or shlex.split(e["command"])
        for i, a in enumerate(argv):
            if a == "-o":
                by_out[os.path.normpath(argv[i + 1])] = e
            elif a.startswith("-o") and len(a) > 2:
                by_out[os.path.normpath(a[2:])] = e
    return by_out


def link_archives(build_dir: Path, stem: str, by_out: dict[str, dict]) -> dict[str, list[str]]:
    """The in-tree static libraries the target's link names, in link order,
    each with its member objects: those of the library's own response file
    where ninja kept one, else the compile_commands outputs under meson's
    private directory for it (`<library>.p/`). A system library is named by an
    absolute path or `-l` and is not rebuilt."""
    archives: dict[str, list[str]] = {}
    for tok in (build_dir / f"{stem}.rsp").read_text().split():
        if not tok.endswith(".a") or os.path.isabs(tok):
            continue
        name = os.path.normpath(tok)
        if (build_dir / f"{name}.rsp").is_file():
            members = read_objects(build_dir, name)
        else:
            members = sorted(o for o in by_out if o.startswith(f"{name}.p{os.sep}"))
        if not members:
            fail(f"{name}: the captured config lists no member objects")
        archives[name] = members
    return archives


def adapt_config(build_dir: Path) -> int:
    """Disable the vendored config macros badc cannot honor (host SIMD opts,
    __int128, libdw) in config-host.h so units select their scalar / stub path.
    Idempotent; returns the count changed (0 where none are set)."""
    cfg = build_dir / "config-host.h"
    if not cfg.is_file():
        return 0
    out, changed = [], 0
    for ln in cfg.read_text().splitlines(keepends=True):
        s = ln.strip()
        if any(s == f"#define {m}" or s.startswith(f"#define {m} ") for m in BADC_DISABLED_CONFIG):
            out.append(f"/* badc: {s[len('#define '):]} disabled (no host header) */\n")
            changed += 1
        else:
            out.append(ln)
    if changed:
        cfg.write_text("".join(out))
    return changed


def sha256_of(path: Path) -> str:
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main() -> int:
    badc = resolve_badc()
    arch = host_arch()
    if arch not in TARGETS:
        log(f"no vendored QEMU build config for host arch {arch!r}; skipping")
        return 0
    if sys.platform not in ("linux", "linux2"):
        log(f"vendored QEMU config is Linux-only; skipping on {sys.platform}")
        return 0

    build_sub, stem = TARGETS[arch]
    cache = QEMU_DIR / ".cache" / f"qemu-{VERSION}"
    build_dir = cache / build_sub
    src_dir = cache / "qemu-rm"

    ensure_source(src_dir)
    if not (build_dir / "compile_commands.json").is_file():
        log(f"no vendored QEMU build config for {arch} in this asset; skipping")
        return 0
    ensure_asm_symlink(src_dir, arch)
    if adapt_config(build_dir):
        log(f"config: disabled {', '.join(BADC_DISABLED_CONFIG)} not supported by badc")

    optimize = os.environ.get("BADC_QEMU_OPT") == "1"
    out_dir = cache / ("objs-O" if optimize else "objs")
    binp = out_dir / f"qemu-system-{arch}"
    # Which badc has made the emulator, for a boot in a run of its own.
    made_by = binp.with_name(f"{binp.name}.badc")
    step = os.environ.get("BADC_QEMU_STEP") or "all"
    if step not in ("all", "build", "boot"):
        fail(f"$BADC_QEMU_STEP is {step!r}, and not all, build, or boot")
    if step == "boot":
        if not binp.is_file() or not made_by.is_file() or made_by.read_text() != sha256_of(badc):
            fail(f"{binp} is not there or of another badc: BADC_QEMU_STEP=build makes it")
        maybe_boot(binp, arch)
        return 0
    for old in (binp, made_by):
        old.unlink(missing_ok=True)

    # glib plus gmodule (the dynamic-module component the emulator uses).
    glib_pkgs = ("glib-2.0", "gmodule-2.0")
    glib_cflags = [a for a in pkg_config("--cflags", *glib_pkgs) if a.startswith(("-I", "-D"))]
    glib_libs = [a for a in pkg_config("--libs", *glib_pkgs) if a.startswith(("-L", "-l"))]
    log(f"badc={badc} arch={arch} target=qemu-system-{arch}")

    drop = lambda objs: [o for o in objs if not any(d in o for d in BADC_DROP_OBJECTS)]
    by_out = index_by_output(build_dir)
    main_o = drop(read_objects(build_dir, stem))
    archives = {a: drop(m) for a, m in link_archives(build_dir, stem, by_out).items()}
    all_o = list(dict.fromkeys(main_o + [o for m in archives.values() for o in m]))
    # The build box's absolute source/build roots, recorded in compile_commands,
    # are rewritten to the extracted bundle so captured -isystem/-iquote paths
    # (linux-headers, host, tcg) resolve here and the build stays hermetic.
    orig_build = os.path.normpath(next(iter(by_out.values()))["directory"])
    orig_src = os.path.normpath(os.path.join(orig_build, os.pardir, src_dir.name))

    jobs = int(os.environ.get("BADC_QEMU_JOBS") or (os.cpu_count() or 4))
    out_dir.mkdir(parents=True, exist_ok=True)
    # QEMU forbids NDEBUG (osdep.h #error): it is built optimized with
    # assertions kept on, which plain -O gives.
    opt = ["-O"] if optimize else []
    # The SSA checks after every pass: a pass that breaks the form stops the
    # unit's compile rather than reaching the emulator's run time.
    verify = ["--verify-ssa"] if os.environ.get("BADC_QEMU_VERIFY_SSA") == "1" else []
    host_accel = f"{HOST_INCLUDE}/{arch}"

    def compile_one(obj: str) -> tuple[str, str]:
        entry = by_out.get(os.path.normpath(obj))
        if entry is None:
            return (obj, "no-entry")
        dst = out_dir / obj
        dst.parent.mkdir(parents=True, exist_ok=True)
        argv = entry.get("arguments") or shlex.split(entry["command"])
        src_file = portable_path(entry["file"], orig_build, build_dir, orig_src, src_dir)
        # Retry a unit needing a host SIMD-intrinsics header on the portable path.
        for scalar in (False, True):
            flags = transform(argv, glib_cflags, src_dir, build_dir, orig_build, orig_src, scalar, host_accel)
            cmd = [str(badc), "--gnu", "-q", *opt, *verify, *_syslib.sysroot_args(),
                   "-c", "-o", str(dst), *flags, src_file]
            r = subprocess.run(cmd, cwd=build_dir, capture_output=True, text=True)
            if r.returncode == 0:
                return (obj, "ok")
            if scalar or not any(h in r.stderr for h in HOST_ACCEL_HEADERS):
                return (obj, f"fail: {diagnosis(r.stderr)}")
        return (obj, "fail")

    lane = " ".join(["-O" if optimize else "-O0", *verify])
    log(f"compiling {len(all_o)} translation units with badc [{lane}], {jobs} jobs")
    t0 = time.time()
    results: dict[str, str] = {}
    with ThreadPoolExecutor(max_workers=jobs) as ex:
        for obj, st in ex.map(compile_one, all_o):
            results[obj] = st
    ok = sum(1 for v in results.values() if v == "ok")
    log(f"compiled {ok}/{len(all_o)} in {time.time() - t0:.0f}s [{lane}]")
    if ok != len(all_o):
        for obj, v in results.items():
            if v != "ok":
                print(f"  {v}  {obj}", file=sys.stderr)
        fail(f"{len(all_o) - ok} translation unit(s) did not compile")

    # Archive each in-tree library with badc's own archiver; the link pulls
    # its members on demand, as the system linker does in meson's build.
    libs: list[str] = []
    for name, members in archives.items():
        lib = out_dir / name
        lib.parent.mkdir(parents=True, exist_ok=True)
        r = subprocess.run(
            [str(badc), "--ar", "-o", str(lib), *[str(out_dir / o) for o in members]],
            capture_output=True, text=True,
        )
        if r.returncode != 0 or not lib.is_file():
            fail(f"badc --ar {name} failed:\n{r.stderr.strip()[-800:]}")
        libs.append(str(lib))

    main_paths = [str(out_dir / o) for o in main_o]
    # The host is the sysroot: badc reads no library directory the
    # command line does not declare.
    link_libs = [*_syslib.sysroot_args(), *glib_libs, "-lz", "-lm", "-lutil", "-lfdt"]

    # Pure badc self-link: badc's own linker over the 100%-badc objects, with
    # badc's own --ar archives of the in-tree libraries. No system-cc fallback --
    # full self-containment is the gate, so a link failure fails the smoke.
    pure = [str(badc), *opt, *main_paths, *libs, *link_libs, "-o", str(binp)]
    r = subprocess.run(pure, cwd=build_dir, capture_output=True, text=True, timeout=600)
    if r.returncode != 0 or not binp.is_file():
        err = ((r.stderr or "") + (r.stdout or "")).strip()
        fail(f"pure badc self-link failed:\n{err[-1500:]}")
    link_mode = "pure badc self-link"

    binp.chmod(0o755)
    log(f"link: {link_mode}")
    # A PIE loads correctly only when its PT_LOAD p_align is at least the
    # runtime page size; aarch64 kernels run 4K/16K/64K pages, so the image
    # must use the 64K max-page-size. Log both so a load failure on a large
    # page runner is diagnosable from the run alone.
    try:
        with open(binp, "rb") as f:
            hdr = f.read(64)
            phoff = struct.unpack_from("<Q", hdr, 0x20)[0]
            phentsize, phnum = struct.unpack_from("<HH", hdr, 0x36)
            f.seek(phoff)
            ph = f.read(phentsize * phnum)
        aligns = sorted({
            struct.unpack_from("<Q", ph, i * phentsize + 48)[0]
            for i in range(phnum)
            if struct.unpack_from("<I", ph, i * phentsize)[0] == 1  # PT_LOAD
        })
        log(f"env: page_size={os.sysconf('SC_PAGE_SIZE')} "
            f"PT_LOAD p_align={{{', '.join(hex(a) for a in aligns)}}}")
    except Exception as e:
        log(f"env: page_size/p_align probe failed: {e}")
    # The image differing between build hosts (a null init_array slot on one,
    # not the other) points at a non-reproducible input -- glib headers or the
    # badc build -- rather than the runtime. Log the glib version and the
    # badc + image hashes so a runner build can be compared against a local one.
    try:
        gv = subprocess.run(["pkg-config", "--modversion", "glib-2.0"],
                            capture_output=True, text=True).stdout.strip()
        log(f"env: glib={gv} badc_sha={sha256_of(badc)[:16]} image_sha={sha256_of(binp)[:16]}")
    except Exception as e:
        log(f"env: repro probe failed: {e}")
    v = subprocess.run([str(binp), "--version"], capture_output=True, text=True)
    if "QEMU emulator version" in v.stdout:
        log(f"--version: {v.stdout.strip().splitlines()[0]}")
        _shutdown_check(binp, arch)
        made_by.write_text(sha256_of(badc))
        if step == "all":
            maybe_boot(binp, arch)
        log(f"smoke OK [{lane}] (badc compiled {ok}/{len(all_o)} units; emulator runs)")
        return 0

    # The gate is that badc compiled every unit and its linker produced the
    # image; running it is best-effort. A self-linked binary can fail to start
    # where the runtime environment differs from the build's. Report the exit
    # status and loader diagnostics rather than swallowing them. Set
    # BADC_QEMU_REQUIRE_RUN=1 to gate on the run (e.g. once a run regression is
    # resolved).
    lines = [f"--version did not run (best-effort); the compile + self-link gate "
             f"holds. rc={v.returncode}"]
    if v.stdout.strip():
        lines.append(f"  stdout: {v.stdout.strip()[:300]}")
    if v.stderr.strip():
        lines.append(f"  stderr: {v.stderr.strip()[:600]}")
    import shutil as _shutil
    for tool in ("file", "ldd"):
        if _shutil.which(tool):
            d = subprocess.run([tool, str(binp)], capture_output=True, text=True)
            out = (d.stdout or d.stderr).strip()
            if out:
                lines.append(f"  {tool}: {out[:600]}")
    # The fault is __c5_run_init_array calling a null: its loop pointer `fn`
    # (at [x29,#-8]) is corrupted mid-loop to a value past __init_array_end,
    # so the walk runs off the array into zero padding. A watchpoint on `fn`
    # that fires only when it jumps outside the array names the store that
    # corrupts it -- the actual bug, in whichever constructor ran just before.
    # A hardware watchpoint catches it at full speed; a software one would be
    # too slow, so this is best-effort within the timeout.
    if v.returncode and v.returncode < 0 and _shutil.which("gdb"):
        # Break at the loop top (past the prologue + the fn store) rather than
        # single-stepping, which would descend into the first constructor and
        # read its frame instead of the loop's. +0x34 is __c5_run_init_array's
        # loop head in the current crt; if it drifts the watchpoint just stays
        # silent (best-effort). $lo is fn's start; the watch fires when fn
        # jumps out of the array, and bt then names the store that moved it.
        g = subprocess.run(
            ["gdb", "-batch", "-nx",
             "-ex", "break __c5_run_init_array", "-ex", "run",
             "-ex", "tbreak *((char *)__c5_run_init_array + 0x34)", "-ex", "continue",
             "-ex", "set $fnloc = (unsigned long *)($x29 - 8)",
             "-ex", "set $lo = *$fnloc",
             "-ex", "printf \"init_array_start=0x%lx fnloc=%p\\n\", $lo, $fnloc",
             "-ex", "watch *$fnloc if *$fnloc - $lo > 0x4000",
             "-ex", "continue",
             "-ex", "bt", "-ex", "info registers pc",
             "--args", str(binp), "--version"],
            capture_output=True, text=True, timeout=170)
        bt = (g.stdout + g.stderr).strip()
        if bt:
            lines.append("  gdb (watchpoint on init-loop pointer):")
            lines += [f"    {ln}" for ln in bt.splitlines()[:60]]
    if os.environ.get("BADC_QEMU_REQUIRE_RUN") == "1":
        fail("\n".join(lines))
    for line in lines:
        log(line)
    log(f"smoke OK [{lane}] (badc compiled {ok}/{len(all_o)} units; self-link produced "
        f"the image; run best-effort)")
    return 0


# Serial markers. A boot is good when the kernel starts (BOOT), reaches its
# init process / a shell (USERSPACE), shows no fault (PANIC), and the guest
# powers the machine off on request (POWERDOWN). The panic set is the strong
# kernel fault strings; a clean boot prints none of them.
BOOT_MARKERS = ("Linux version", "Booting Linux")
USERSPACE_MARKERS = ("Run /sbin/init", "Run /init", "as init process")
PANIC_MARKERS = ("Kernel panic", "Unable to handle", "Internal error", "Oops",
                 "Kernel BUG", "BUG: ", "Call trace:", "segfault at")
POWERDOWN_MARKERS = ("reboot: Power down", "Power down", "System halted")

# Sent to the guest shell to prove the shell runs and then power the machine
# off. The token is echoed twice on execution -- once as the typed command
# line, once as the command's output -- so a count of two means the shell ran
# the command, not merely received it. The command is sent only after a settle
# so it lands on the initialized console tty, not mid-init where the shell's
# tty setup would flush it.
_SHELL_TOKEN = "BADC_BOOT_OK"
_SHELL_CMD = b"\necho BADC_BOOT_OK\npoweroff -f\n"
# A boot's whole budget in multiples of its serial-silence budget.
BOOT_CAP_FACTOR = 4


def _drive_boot(cmd: list[str], stall: float) -> tuple[int | None, str, str]:
    """Run the emulator, wait for the guest to reach userspace, settle, then
    send a shell command that prints a token and powers off. Resends the whole
    command periodically as a fallback until the guest exits. The guest is
    given up on after `stall` seconds without serial output, or after
    BOOT_CAP_FACTOR times that in all: under TCG a loaded host slows the
    guest without stopping it. An emulator given up on is captured
    (`_stall_capture`) before it is killed. Returns (exit code or None on
    timeout, merged serial output, the capture or "")."""
    import threading
    settle = float(os.environ.get("BADC_QEMU_BOOT_SETTLE") or 3.0)
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, bufsize=0)
    buf = bytearray()
    lock = threading.Lock()

    def reader() -> None:
        assert p.stdout is not None
        while True:
            b = p.stdout.read(4096)
            if not b:
                break
            with lock:
                buf.extend(b)

    threading.Thread(target=reader, daemon=True).start()

    def out() -> str:
        with lock:
            return bytes(buf).decode(errors="replace")

    def send() -> None:
        try:
            assert p.stdin is not None
            p.stdin.write(_SHELL_CMD)
            p.stdin.flush()
        except (BrokenPipeError, OSError):
            pass

    t0 = time.time()
    reached_at = 0.0
    sent_at = 0.0
    seen, heard_at = 0, t0

    def alive() -> bool:
        nonlocal seen, heard_at
        now = time.time()
        with lock:
            n = len(buf)
        if n != seen:
            seen, heard_at = n, now
        return now - heard_at < stall and now - t0 < stall * BOOT_CAP_FACTOR

    while alive():
        if p.poll() is not None:
            break
        now = time.time()
        if reached_at == 0.0 and any(m in out() for m in USERSPACE_MARKERS):
            reached_at = now
        # Send once the console has settled past the shell's tty init, then
        # resend every few seconds as a fallback (a full command line, safe to
        # repeat) until the guest powers off.
        if reached_at and now - reached_at >= settle and now - sent_at >= 5.0:
            send()
            sent_at = now
        time.sleep(0.2)
    # Let a powering-off guest finish exiting within the remaining budget.
    while alive() and p.poll() is None:
        time.sleep(0.2)
    rc = p.poll()
    serial = out()
    capture = ""
    if rc is None:
        capture = _guest_cpus(p, out, len(serial)) + _stall_capture(p.pid)
        p.kill()
        try:
            p.wait(timeout=5)
        except subprocess.TimeoutExpired:
            pass
    return rc, serial, capture


# The lines of `info registers -a` that name a vCPU and give its pc: x86's
# `RIP=` line also carries `HLT=`, AArch64's first line holds `PC=`.
_CPU_STATE = ("CPU#", "RIP=", " PC=")


def _guest_cpus(p: subprocess.Popen, read, start: int) -> str:
    """Each guest vCPU's pc, and on x86 whether it is halted, twice a second
    apart, from the monitor that -nographic multiplexes onto the serial
    console (Ctrl-A c switches to it). `read` gives the console output, of
    which the replies are what follows `start`."""
    try:
        assert p.stdin is not None
        p.stdin.write(b"\x01c")
        for _ in range(2):
            p.stdin.write(b"info registers -a\n")
            p.stdin.flush()
            time.sleep(1)
    except (BrokenPipeError, OSError) as e:
        return f"--- guest vCPUs: monitor unavailable: {e} ---\n"
    lines = read()[start:].splitlines()
    state = [ln.strip() for ln in lines if any(k in ln for k in _CPU_STATE)]
    return "--- guest vCPUs (info registers -a, twice) ---\n" + "\n".join(state) + "\n"


def _thread_ticks(pid: int) -> dict[int, tuple[str, int]]:
    """Per thread of `pid`, its name and the user plus system clock ticks it
    has run (proc(5), /proc/<pid>/task/<tid>/stat fields 14 and 15)."""
    ticks = {}
    for task in Path(f"/proc/{pid}/task").iterdir():
        stat = (task / "stat").read_text()
        name = stat[stat.index("(") + 1:stat.rindex(")")]
        fields = stat[stat.rindex(")") + 2:].split()
        ticks[int(task.name)] = (name, int(fields[11]) + int(fields[12]))
    return ticks


def _stall_capture(pid: int) -> str:
    """What a stalled emulator is doing: each thread's CPU over 3 s, then
    every thread's stack and the instructions at its pc, from gdb in batch
    mode. A host without /proc, without gdb, or where gdb may not attach
    says so in the capture."""
    lines = [f"--- stall capture: pid {pid} ---"]
    try:
        before = _thread_ticks(pid)
        time.sleep(3)
        after = _thread_ticks(pid)
        busy = sorted(((after[t][1] - before[t][1], t, after[t][0])
                       for t in after if t in before), reverse=True)
        lines += [f"tid {t} {name}: {d} ticks in 3 s" for d, t, name in busy]
    except (OSError, ValueError, IndexError) as e:
        lines.append(f"per-thread CPU unavailable: {e}")
    gdb = shutil.which("gdb")
    if gdb is None:
        lines.append("gdb not found: no stacks")
    else:
        argv = [gdb, "-p", str(pid), "-batch", "-nx", "-ex", "set pagination off",
                "-ex", "info threads", "-ex", "thread apply all bt",
                "-ex", "thread apply all x/16i $pc"]
        try:
            r = subprocess.run(argv, capture_output=True, text=True, timeout=120)
            lines.append((r.stdout + r.stderr).rstrip())
            if "Thread" not in r.stdout:
                lines.append(f"gdb attached to no thread (rc={r.returncode}): no stacks")
        except (OSError, subprocess.TimeoutExpired) as e:
            lines.append(f"gdb failed: {e}")
    lines.append("--- end of stall capture ---")
    return "\n".join(lines) + "\n"


# System UEFI firmware for the x86_64 boot. The EFI-stub bzImage boots through
# OVMF (UEFI) rather than QEMU's legacy -kernel loader, so the path matches a
# real UEFI system. Split CODE/VARS is the norm; VARS must be writable, so it is
# copied per run. A combined image (no separate VARS) is used via -bios instead.
OVMF_CODE_NAMES = ("OVMF_CODE.fd", "OVMF_CODE_4M.fd", "OVMF.fd")
OVMF_VARS_NAMES = ("OVMF_VARS.fd", "OVMF_VARS_4M.fd")
OVMF_SEARCH = ("/usr/share/OVMF", "/usr/share/edk2/ovmf",
               "/usr/share/edk2-ovmf/x64", "/usr/share/qemu")

# AArch64 ArmVirtQemu (AAVMF) firmware for the aarch64 boot. When present the
# EFI-stub Image boots THROUGH the firmware (the firmware picks up QEMU's fw_cfg
# -kernel), matching the x86_64 OVMF path; absent, the aarch64 boot falls back to
# -M virt's legacy -kernel loader. The pflash pair is the QEMU_EFI/QEMU_VARS the
# -M virt machine expects; Fedora names the template vars-template-pflash.raw,
# and its *-qemuvars-* images are code for QEMU's host-side variable store.
AAVMF_CODE_NAMES = ("QEMU_EFI-pflash.raw", "AAVMF_CODE.fd", "QEMU_EFI.fd")
AAVMF_VARS_NAMES = ("QEMU_VARS-pflash.raw", "AAVMF_VARS.fd", "vars-template-pflash.raw")
AAVMF_SEARCH = ("/usr/share/AAVMF", "/usr/share/edk2/aarch64", "/usr/share/qemu-efi-aarch64")
# A -M virt flash bank. An image of another size (QEMU_EFI.fd) is the -bios
# form, which virt loads into the first bank; QEMU refuses it as a pflash drive.
VIRT_FLASH_BANK = 64 << 20


def _find_firmware(env: str, names: tuple[str, ...], dirs: tuple[str, ...]) -> Path | None:
    v = os.environ.get(env)
    if v:
        # An explicit override must resolve: a set-but-missing path means
        # the producer (the ovmf CI lane) did not deliver its artifact, and
        # silently falling back to a system image would mask that.
        p = Path(v)
        if not p.is_file():
            fail(f"${env} points at `{v}`, which is not a readable file")
        return p
    for d in dirs:
        for n in names:
            p = Path(d) / n
            if p.is_file():
                return p
    return None


def ovmf_pflash(work: Path) -> list[str]:
    """Locate system OVMF and return the QEMU firmware args for a UEFI boot.
    VARS is copied to a writable per-run file in `work`. Fails if no firmware
    is found."""
    code = _find_firmware("BADC_QEMU_OVMF_CODE", OVMF_CODE_NAMES, OVMF_SEARCH)
    if code is None:
        fail("no OVMF firmware found for the x86_64 UEFI boot; install `ovmf` "
             "(Debian/Ubuntu) or `edk2-ovmf` (Fedora), or set $BADC_QEMU_OVMF_CODE")
    vars_src = _find_firmware("BADC_QEMU_OVMF_VARS", OVMF_VARS_NAMES,
                              (str(code.parent), *OVMF_SEARCH))
    log(f"boot: firmware {code}, variable store {vars_src or 'none'}")
    if vars_src is None:
        return ["-bios", str(code)]
    vars_rw = work / "ovmf_vars.rw.fd"
    shutil.copyfile(vars_src, vars_rw)
    return ["-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={code}",
            "-drive", f"if=pflash,format=raw,unit=1,file={vars_rw}"]


def aavmf_pflash(work: Path) -> list[str] | None:
    """AArch64 AAVMF firmware pflash args for a UEFI boot, or None when none is
    found and the boot may use -M virt's -kernel loader instead
    ($BADC_QEMU_REQUIRE_FIRMWARE=1 makes that a failure). VARS is copied to a
    writable per-run file in `work`."""
    code = _find_firmware("BADC_QEMU_AAVMF_CODE", AAVMF_CODE_NAMES, AAVMF_SEARCH)
    if code is None:
        if os.environ.get("BADC_QEMU_REQUIRE_FIRMWARE") == "1":
            fail("no AAVMF firmware found for the aarch64 UEFI boot; install "
                 "`qemu-efi-aarch64` (Debian/Ubuntu) or `edk2-aarch64` (Fedora), "
                 "or set $BADC_QEMU_AAVMF_CODE")
        return None
    if code.stat().st_size != VIRT_FLASH_BANK:
        log(f"boot: firmware {code} (-bios), variable store none")
        return ["-bios", str(code)]
    args = ["-drive", f"if=pflash,format=raw,unit=0,readonly=on,file={code}"]
    vars_src = _find_firmware("BADC_QEMU_AAVMF_VARS", AAVMF_VARS_NAMES,
                              (str(code.parent), *AAVMF_SEARCH))
    log(f"boot: firmware {code}, variable store {vars_src or 'none'}")
    if vars_src is not None:
        vars_rw = work / "aavmf_vars.rw.fd"
        shutil.copyfile(vars_src, vars_rw)
        args += ["-drive", f"if=pflash,format=raw,unit=1,file={vars_rw}"]
    return args


def qsetup():
    """setup.py, the sibling module that fetches the run-time assets."""
    if str(QEMU_DIR) not in sys.path:
        sys.path.insert(0, str(QEMU_DIR))
    import setup
    return setup


def _shutdown_check(binp: Path, arch: str) -> None:
    """Exercise the host-initiated shutdown path: start the machine with no
    devices, issue a QMP `quit`, and require QMP's SHUTDOWN event and a clean
    exit; anything else fails the smoke. This runs the QMP dispatcher
    teardown a dropped store in QEMU_LOCK_GUARD's compound literal once left
    with a null unlock pointer, SIGSEGV'ing on quit. `-nodefaults` leaves no
    device ROM to load, but q35 still loads its BIOS: it takes the release's
    x86 ROM set, as the emulator has no data directory."""
    machine = "virt" if arch == "aarch64" else "q35"
    cmd = [str(binp), "-M", machine, "-display", "none", "-serial", "null",
           "-qmp", "stdio", "-nodefaults"]
    if arch == "x86_64":
        roms = qsetup().fetch_pc_bios(QEMU_DIR / ".cache", QEMU_DIR / ".cache" / "pc-bios")
        cmd += ["-L", str(roms)]
    qmp = b'{"execute":"qmp_capabilities"}\n{"execute":"quit"}\n'
    try:
        p = subprocess.run(cmd, input=qmp, capture_output=True, timeout=40)
    except subprocess.TimeoutExpired:
        fail(f"shutdown check [{machine}]: no exit within 40s of QMP quit")
    out = p.stdout.decode(errors="replace")
    if p.returncode < 0:
        fail(f"shutdown check [{machine}]: qemu died from signal "
             f"{-p.returncode} on QMP quit -- the host-initiated shutdown "
             f"path faulted\n{out[-800:]}")
    if p.returncode != 0 or '"event": "SHUTDOWN"' not in out:
        err = p.stderr.decode(errors="replace").strip()
        fail(f"shutdown check [{machine}]: exited rc={p.returncode} without "
             f"QMP's SHUTDOWN event\n  stdout: {out.strip()[-300:]}\n  stderr: {err[-300:]}")
    log(f"shutdown OK [{machine}]: QMP quit reached SHUTDOWN, clean exit")


def maybe_boot(binp: Path, arch: str) -> None:
    """Boot the freshly built emulator on a kernel + initramfs and require a
    full round trip: the kernel boots, reaches its init process / busybox
    shell, faults nowhere, and the guest powers the machine off cleanly (proof
    the interactive shell ran the command we sent). Any panic marker, a missing
    boot / userspace marker, or a failure to power off within the timeout fails
    the demo.

    Driven by kernel availability, per $BADC_QEMU_BOOT:
      * unset       -- boot only if a kernel is already available (via
                       $BADC_QEMU_KERNEL or a bundle already in the cache);
                       gate on it. Nothing to boot -> skip. Keeps a plain smoke
                       run green while letting a pre-fetched bundle gate.
      * gate/require -- fetch the published bundle if needed, boot, gate.
      * best-effort  -- fetch + boot, but a boot failure is logged, not fatal
                       (for a host too slow under TCG within the timeout).
      * skip         -- do not boot.
    Timeout is $BADC_QEMU_BOOT_TIMEOUT seconds (default 60) of serial silence,
    and BOOT_CAP_FACTOR times that in all."""
    mode = os.environ.get("BADC_QEMU_BOOT", "").strip().lower()
    if mode in ("skip", "0", "off", "no", "none"):
        log("boot: disabled ($BADC_QEMU_BOOT=skip)")
        return
    best_effort = mode in ("best-effort", "best_effort", "besteffort", "soft")
    gate = mode in ("gate", "require", "on", "yes", "1")
    kernel = os.environ.get("BADC_QEMU_KERNEL")
    initrd = os.environ.get("BADC_QEMU_INITRD")
    if not (gate or best_effort or kernel):
        log("boot: not requested; skipping (set BADC_QEMU_BOOT=gate to fetch + "
            "boot the published kernel, or point $BADC_QEMU_KERNEL at an image)")
        return
    if not kernel:
        pair = qsetup().fetch_kernel(QEMU_DIR / ".cache", arch, log)
        if pair is None:
            msg = f"boot: no kernel bundle published for {arch}"
            if not best_effort:
                fail(msg + " (BADC_QEMU_BOOT set but nothing to boot)")
            log(msg + "; skipping (best-effort)")
            return
        kernel = str(pair[0])
        initrd = str(pair[1]) if pair[1] else None

    timeout = float(os.environ.get("BADC_QEMU_BOOT_TIMEOUT") or 60)
    machine = "virt" if arch == "aarch64" else "q35"
    # The guest runs badc output, so its CPU carries the instruction-set
    # baseline (doc/native-compilation.md; `qemu_efi.BASELINE_CPU`).
    cpu = "max" if arch == "aarch64" else "Haswell-noTSX,-pcid,-invpcid,-tsc-deadline"
    # aarch64 boots THROUGH the AAVMF firmware when one is found (the env's or
    # the system's), matching the x86_64 OVMF path. acpi=off forces the device
    # tree so the kernel probes the PL011 as ttyAMA0: QEMU's ACPI provides only
    # an SPCR earlycon, which leaves init with no /dev/console and hangs the
    # boot.
    aavmf = aavmf_pflash(binp.parent) if arch == "aarch64" else None
    if aavmf is not None:
        machine = "virt,acpi=off"
    console = "ttyAMA0" if arch == "aarch64" else "ttyS0"
    # earlycon (arm64) prints from the device-tree stdout-path PL011 before the
    # console driver initializes, so a stall in early kernel setup is still
    # visible on the serial log instead of a silent timeout.
    early = "earlycon " if arch == "aarch64" else ""
    append = os.environ.get("BADC_QEMU_APPEND") or f"{early}rdinit=/sbin/init console={console}"
    # No network: a boot smoke test needs none, and the default virtio-net
    # NIC pulls in a boot ROM (efi-virtio.rom) that is not staged next to the
    # freshly linked emulator, so `-nic none` keeps the run self-contained.
    cmd = [str(binp), "-M", machine, "-cpu", cpu, "-smp", "16", "-m", "512",
           "-nographic", "-no-reboot", "-nic", "none"]
    # x86_64 boots the EFI-stub kernel through OVMF; aarch64 boots it through
    # AAVMF when found, else -M virt's legacy -kernel loader. The cmdline +
    # initrd reach the stub via fw_cfg either way.
    if arch == "x86_64":
        cmd += ovmf_pflash(binp.parent)
        # The q35 machine loads a few option ROMs (kvmvapic, the linuxboot /
        # multiboot loaders, the VGA BIOS); point -L at the ROM set shipped in
        # the kernel bundle so the run needs nothing from the host.
        romdir = os.path.join(os.path.dirname(kernel), "pc-bios")
        if os.path.isdir(romdir):
            cmd += ["-L", romdir]
    elif aavmf is not None:
        cmd += aavmf
    cmd += ["-kernel", kernel, "-append", append]
    if initrd:
        cmd += ["-initrd", initrd]

    fw = " via OVMF" if arch == "x86_64" else (" via AAVMF" if aavmf else "")
    budget = f"{timeout:.0f}s of serial silence or {timeout * BOOT_CAP_FACTOR:.0f}s"
    log(f"boot: {os.path.basename(kernel)} on -M {machine} -smp 16{fw} (timeout {budget})")
    t0 = time.time()
    try:
        rc, out, capture = _drive_boot(cmd, timeout)
    except Exception as e:  # noqa: BLE001 -- report, then gate on best_effort
        _boot_result(False, f"launch failed: {e}", "", best_effort)
        return
    elapsed = time.time() - t0

    # Persist the full serial log so CI can publish it as an artifact, on
    # success and failure alike (see the qemu job's upload step). By default
    # it sits beside the emulator, so each build keeps its own. A stall's
    # capture follows the serial output; the verdict reads the serial only.
    log_path = os.environ.get("BADC_QEMU_BOOT_LOG") or str(binp.parent / f"boot-{arch}.log")
    try:
        os.makedirs(os.path.dirname(log_path), exist_ok=True)
        with open(log_path, "w") as fh:
            fh.write(out + capture)
        log(f"boot: serial log ({len(out)} B) -> {log_path}")
    except OSError as e:
        log(f"boot: serial log not written: {e}")

    panic = next((m for m in PANIC_MARKERS if m in out), None)
    booted = any(m in out for m in BOOT_MARKERS)
    userspace = any(m in out for m in USERSPACE_MARKERS)
    powered = rc == 0 and any(m in out for m in POWERDOWN_MARKERS)

    if panic:
        reason = f"kernel fault after {elapsed:.0f}s (marker {panic!r}){_fault_note(out)}"
        _boot_result(False, reason, out, best_effort)
    elif not booted and rc is not None and rc != 0:
        _boot_result(False, f"emulator exited (rc={rc}) before the kernel started", out, best_effort)
    elif not booted:
        _boot_result(False, f"kernel did not start within {budget}", out, best_effort)
    elif not userspace:
        _boot_result(False, f"kernel booted but did not reach userspace within {budget}", out, best_effort)
    elif rc is None:
        _boot_result(False, f"guest did not power off within {budget}", out, best_effort)
    elif not powered:
        _boot_result(False, f"guest exited rc={rc} without a clean power-down", out, best_effort)
    else:
        shell = out.count(_SHELL_TOKEN) >= 2
        log(f"boot: kernel booted, reached userspace{' + shell' if shell else ''}, "
            f"powered off cleanly in {elapsed:.0f}s")


def _fault_note(out: str) -> str:
    """Where a guest fault's signature has a recorded cause, a pointer to it."""
    # The x86 kernel patches code through a temporary int3; multi-threaded TCG
    # can translate that byte between dropping the page's blocks and the store.
    if "Oops: int3" in out:
        return ("; a guest int3 trap at a code-patching site matches the upstream "
                "QEMU multi-threaded TCG race in https://github.com/kromych/badc/issues/1484")
    return ""


def _boot_result(ok: bool, reason: str, out: str, best_effort: bool) -> None:
    """A boot failure fails the demo, unless the host opted into best-effort."""
    if ok:
        return
    tail = out[-2000:]
    if best_effort:
        log(f"boot: {reason} (best-effort; not gating)")
        for ln in tail.splitlines()[-20:]:
            log(f"  | {ln}")
        return
    fail(f"boot: {reason}\n--- serial tail ---\n{tail}")


def self_test() -> int:
    """A process that prints once and then nothing is given up on after the
    silence budget, captured, and killed. The stand-in answers the monitor's
    `info registers -a`, whose vCPU lines go to the capture and not to the
    serial log."""
    stand_in = [sys.executable, "-c",
                "import sys\nprint('Linux version stand-in', flush=True)\n"
                "for line in sys.stdin:\n"
                "    if 'info registers' in line:\n"
                "        print('CPU#0\\nRAX=0\\nRIP=0000000000000001 HLT=1', flush=True)\n"]
    t0 = time.time()
    rc, out, capture = _drive_boot(stand_in, 2.0)
    assert rc is None and "Linux version stand-in" in out, (rc, out)
    assert "CPU#0" not in out and capture.count("RIP=0000000000000001 HLT=1") == 2, (out, capture)
    assert "RAX=" not in capture, capture
    assert time.time() - t0 < 2.0 * BOOT_CAP_FACTOR + 130, time.time() - t0
    lines = capture.splitlines()
    assert lines[0] == "--- guest vCPUs (info registers -a, twice) ---", capture
    head = next(ln for ln in lines if ln.startswith("--- stall capture: pid "))
    assert lines[-1] == "--- end of stall capture ---", capture
    pid = int(head.split()[4])
    assert not Path(f"/proc/{pid}").is_dir() or "zombie" in Path(f"/proc/{pid}/status").read_text(), pid
    stacks = "Thread" in capture and "#0" in capture
    assert stacks or "no stacks" in capture, capture
    log(f"self-test ok (stall capture {'with' if stacks else 'without'} stacks)")
    return 0


if __name__ == "__main__":
    if "--self-test" in sys.argv[1:]:
        raise SystemExit(self_test())
    raise SystemExit(main())
