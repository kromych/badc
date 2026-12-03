#!/usr/bin/env python3
"""Build harec and QBE with badc and run the self-hosted Hare toolchain smoke.

Pipeline:
  - ``setup.py`` fetches harec 0.26.3, QBE 1.3, and hare 0.26.3 under ``.cache/``.
  - ``badc`` builds both ``harec`` (20 C11 units, ``-lm``) and ``qbe`` (32 C99
    units) at ``-O0`` and ``-O``; the host ``cc`` builds a reference pair.
  - Compiler and backend output parity (every POSIX host, both ``-O0`` and ``-O``):
      * QBE's 76 ``test/*.ssa`` files across ``amd64_sysv``, ``arm64``,
        ``arm64_apple``, and ``amd64_win`` match the reference byte for byte;
      * ``harec -> qbe`` over ``rt``, ``testmod``, and all 39 ``harec/tests/*.ha``
        files produces byte-identical ``.ssa``, ``.td``, and ``.s`` outputs for
        both ``x86_64`` and ``aarch64``;
      * ``harec -D`` (``fmemopen``), ``-T`` (``@test``), and type-check error
        diagnostics (``open_memstream`` + ``errline``/``getline``) match the
        reference.
  - Self-hosted assembly and linking via ``badc`` (every POSIX host, for both
    ``linux-x64`` and ``linux-aarch64``):
      * ``badc -c`` (with ``badc --ld -r`` for multi-file ``AS`` invocations)
        and ``badc --ld --gc-sections -z noexecstack -T rt/hare.sc`` build all
        39 ``harec`` test ELF binaries and bootstrap the 48-module ``hare``
        0.26.3 driver (``.bin/hare``), checking ELF64 headers, entry points,
        non-executable stack, and absence of RWX load segments.
  - Native execution on Linux (``x86_64`` and ``aarch64``):
      * runs ``harec``'s full 39-test suite (``./tests/run``) for both ``-O0``
        and ``-O`` builds (which also invokes ``./.bin/harec`` via
        ``rt::compile`` across negative/diagnostic cases);
      * runs the ``badc``-bootstrapped ``.bin/hare`` driver end to end via
        ``hare run`` and ``hare test`` over the Hare standard library, using
        the ``badc``-built ``harec`` and ``qbe`` plus ``badc`` as ``AS`` and
        ``LD``.

  - Direct `badc --hare` frontend parity (no C `harec`, no QBE):
      * on every POSIX host, for both ``linux-x64`` and ``linux-aarch64`` at
        ``-O --verify-ssa``, ``badc --hare`` compiles and ``badc --ld`` links
        all 39 ``harec`` tests and the 48-module ``cmd/hare`` driver into
        verified ELF64 binaries;
      * on Linux hosts (and macOS arm64 via ``--target=macos-aarch64``),
        natively executes all 39 ``badc --hare``-built ``harec`` tests,
        including every negative ``rt::compile(...)`` diagnostic check.

POSIX only: upstream Hare and harec target POSIX hosts (Linux / *BSD runtime;
macOS builds and verifies compiler parity and cross-target self-hosting).
Override the badc binary via ``BADC`` (default: ``target/release/badc``).
"""

from __future__ import annotations

import importlib.util
import os
import platform
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from collections import deque
from pathlib import Path

HARE_DIR = Path(__file__).resolve().parent
REPO_ROOT = HARE_DIR.parent.parent
CACHE = HARE_DIR / ".cache"

_tu_spec = importlib.util.spec_from_file_location(
    "_tu_build", HARE_DIR.parent / "_tu_build.py"
)
_tu_build = importlib.util.module_from_spec(_tu_spec)
_tu_spec.loader.exec_module(_tu_build)

_setup_spec = importlib.util.spec_from_file_location(
    "hare_setup", HARE_DIR / "setup.py"
)
_setup = importlib.util.module_from_spec(_setup_spec)
_setup_spec.loader.exec_module(_setup)

HAREC_SRC = CACHE / _setup.HAREC.src_dirname
QBE_SRC = CACHE / _setup.QBE.src_dirname
HARE_SRC = CACHE / _setup.HARE.src_dirname

HAREC_UNITS = (
    "check", "emit", "eval", "expr", "gen", "genutil", "identifier",
    "lex", "main", "mod", "parse", "qbe", "qinstr", "qtype", "scope",
    "type_store", "typedef", "types", "utf8", "util",
)
QBE_SRCS = (
    "main.c", "util.c", "parse.c", "abi.c", "cfg.c", "mem.c", "ssa.c",
    "alias.c", "load.c", "copy.c", "fold.c", "gvn.c", "gcm.c", "simpl.c",
    "ifopt.c", "live.c", "spill.c", "rega.c", "emit.c",
    "amd64/targ.c", "amd64/sysv.c", "amd64/isel.c", "amd64/emit.c", "amd64/winabi.c",
    "arm64/targ.c", "arm64/abi.c", "arm64/isel.c", "arm64/emit.c",
    "rv64/targ.c", "rv64/abi.c", "rv64/isel.c", "rv64/emit.c",
)

TARGET_SPECS = (
    ("x86_64", "amd64_sysv", "linux-x64", 62),
    ("aarch64", "arm64", "linux-aarch64", 183),
)

BAD_AS_WRAPPER = """#!/usr/bin/env python3
import os, subprocess, sys, tempfile
from pathlib import Path
badc = os.environ["BADC"]
target = os.environ["BADC_AS_TARGET"]
out = None
srcs = []
it = iter(sys.argv[1:])
for a in it:
    if a == "-o":
        out = next(it)
    elif a.startswith("-o") and len(a) > 2:
        out = a[2:]
    elif a.startswith("-"):
        pass
    else:
        srcs.append(a)
if len(srcs) == 1:
    subprocess.run([badc, "-q", f"--target={target}", "-c", "-o", out, srcs[0]], check=True)
else:
    with tempfile.TemporaryDirectory() as td:
        objs = []
        for i, s in enumerate(srcs):
            o = str(Path(td) / f"part{i}.o")
            subprocess.run([badc, "-q", f"--target={target}", "-c", "-o", o, s], check=True)
            objs.append(o)
        subprocess.run([badc, "--ld", "-r", "-o", out, *objs], check=True)
"""

BAD_LD_WRAPPER = """#!/usr/bin/env python3
import os, subprocess, sys
subprocess.run([os.environ["BADC"], "--ld", *sys.argv[1:]], check=True)
"""


def resolve_badc() -> Path:
    env = os.environ.get("BADC")
    if env:
        return Path(env)
    p = REPO_ROOT / "target" / "release" / "badc"
    if not p.is_file():
        sys.exit(
            f"smoke: badc not built at {p} -- run `cargo build --release --features full`"
        )
    return p


def fail(step: str, detail: str = "") -> None:
    tail = f"\n{detail[-1500:]}" if detail else ""
    print(f"smoke FAIL: {step}{tail}", file=sys.stderr)
    sys.exit(1)


def host_qbe_deftgt() -> str:
    machine = platform.machine().lower()
    is_arm64 = machine in ("arm64", "aarch64")
    if sys.platform == "darwin":
        return "T_arm64_apple" if is_arm64 else "T_amd64_apple"
    return "T_arm64" if is_arm64 else "T_amd64_sysv"


def host_hare_arch() -> str:
    machine = platform.machine().lower()
    if machine in ("arm64", "aarch64"):
        return "aarch64"
    if machine in ("x86_64", "amd64"):
        return "x86_64"
    return machine


def write_wrappers(work: Path) -> tuple[Path, Path]:
    as_wrap = work / "badc_as.py"
    as_wrap.write_text(BAD_AS_WRAPPER)
    as_wrap.chmod(0o755)
    ld_wrap = work / "badc_ld.py"
    ld_wrap.write_text(BAD_LD_WRAPPER)
    ld_wrap.chmod(0o755)
    return as_wrap, ld_wrap


def build_toolchain_badc(
    badc: Path, work: Path, qbe_cfg: Path, optimize: bool
) -> tuple[Path, Path]:
    label = "O" if optimize else "O0"
    harec_bin = work / f"harec.badc-{label}"
    qbe_bin = work / f"qbe.badc-{label}"
    harec_obj = work / f"obj-harec-{label}"
    qbe_obj = work / f"obj-qbe-{label}"
    harec_obj.mkdir(parents=True, exist_ok=True)
    qbe_obj.mkdir(parents=True, exist_ok=True)
    _tu_build.build_tu_separate(
        badc,
        [HAREC_SRC / "src" / f"{u}.c" for u in HAREC_UNITS],
        harec_bin,
        optimize=optimize,
        defines=(
            "_XOPEN_SOURCE=700",
            f'VERSION="{_setup.HAREC.version}"',
            f'DEFAULT_TARGET="{host_hare_arch()}"',
        ),
        include_paths=(HAREC_SRC / "include",),
        link_args=("-lm",),
        work_dir=harec_obj,
    )
    _tu_build.build_tu_separate(
        badc,
        [QBE_SRC / s for s in QBE_SRCS],
        qbe_bin,
        optimize=optimize,
        include_paths=(qbe_cfg, QBE_SRC),
        work_dir=qbe_obj,
    )
    return harec_bin, qbe_bin


def build_toolchain_ref(cc: str, work: Path, qbe_cfg: Path) -> tuple[Path, Path]:
    harec_bin = work / "harec.ref"
    qbe_bin = work / "qbe.ref"
    subprocess.run(
        [
            cc, "-O2", "-std=c11", "-w",
            "-D_XOPEN_SOURCE=700",
            f'-DVERSION="{_setup.HAREC.version}"',
            f'-DDEFAULT_TARGET="{host_hare_arch()}"',
            "-I", str(HAREC_SRC / "include"),
            *[str(HAREC_SRC / "src" / f"{u}.c") for u in HAREC_UNITS],
            "-lm", "-o", str(harec_bin),
        ],
        check=True,
    )
    subprocess.run(
        [
            cc, "-O2", "-std=c99", "-w",
            "-I", str(qbe_cfg), "-I", str(QBE_SRC),
            *[str(QBE_SRC / s) for s in QBE_SRCS],
            "-o", str(qbe_bin),
        ],
        check=True,
    )
    return harec_bin, qbe_bin


def check_qbe_suite_parity(toolchains: dict[str, tuple[Path, Path]]) -> int:
    tests = sorted((QBE_SRC / "test").glob("*.ssa"))
    ref_q = toolchains["ref"][1]
    for qtgt in ("amd64_sysv", "arm64", "arm64_apple", "amd64_win"):
        ref_out = {}
        for t in tests:
            r = subprocess.run([str(ref_q), "-t", qtgt, str(t)], capture_output=True)
            ref_out[t.name] = (r.returncode, r.stdout, r.stderr)
        for label in ("badc-O0", "badc-O"):
            qb = toolchains[label][1]
            for t in tests:
                r = subprocess.run([str(qb), "-t", qtgt, str(t)], capture_output=True)
                if (r.returncode, r.stdout, r.stderr) != ref_out[t.name]:
                    fail(f"[{label}] qbe -t {qtgt} mismatch on {t.name}")
    return len(tests)


def rt_ha_sources(arch: str) -> list[str]:
    return [
        "rt/abort.ha", "rt/compile.ha", "rt/cstrings.ha", "rt/ensure.ha",
        "rt/initfini.ha", "rt/memcpy.ha", "rt/memmove.ha", "rt/memset.ha",
        "rt/strcmp.ha", "rt/+linux/errno.ha", "rt/+linux/syscalls.ha",
        "rt/+linux/start.ha", "rt/malloc.ha",
        f"rt/+linux/syscallno+{arch}.ha", "rt/+linux/segmalloc.ha",
    ]


def check_harec_qbe_parity(
    toolchains: dict[str, tuple[Path, Path]], work: Path
) -> int:
    tests_ha = sorted((HAREC_SRC / "tests").glob("*.ha"))
    for arch, qbe_tgt, _, _ in TARGET_SPECS:
        rt_files = [str(HAREC_SRC / p) for p in rt_ha_sources(arch)]
        tm_files = [
            str(HAREC_SRC / "testmod/measurement.ha"),
            str(HAREC_SRC / "testmod/testmod.ha"),
        ]
        outputs: dict[str, dict[str, bytes]] = {}
        for label, (hb, qb) in toolchains.items():
            od = work / f"parity-{arch}-{label}"
            od.mkdir()
            rt_td = od / "rt.td"
            tm_td = od / "testmod.td"
            env = {**os.environ, "HARE_TD_rt": str(rt_td), "HARE_TD_testmod": str(tm_td)}
            items = [
                ("rt", ["-t", str(rt_td), "-N", "rt", *rt_files]),
                ("testmod", ["-t", str(tm_td), "-N", "testmod", *tm_files]),
                *[(t.stem, [str(t)]) for t in tests_ha],
            ]
            art: dict[str, bytes] = {}
            for name, args in items:
                ssa = od / f"{name}.ssa"
                sfile = od / f"{name}.s"
                r1 = subprocess.run(
                    [str(hb), "-a", arch, "-o", str(ssa), *args],
                    env=env, capture_output=True, text=True,
                )
                if r1.returncode != 0:
                    fail(f"[{label} {arch}] harec {name}", r1.stderr)
                r2 = subprocess.run(
                    [str(qb), "-t", qbe_tgt, "-o", str(sfile), str(ssa)],
                    capture_output=True, text=True,
                )
                if r2.returncode != 0:
                    fail(f"[{label} {arch}] qbe {name}", r2.stderr)
                art[f"{name}.ssa"] = ssa.read_bytes()
                art[f"{name}.s"] = sfile.read_bytes()
            art["rt.td"] = rt_td.read_bytes()
            art["testmod.td"] = tm_td.read_bytes()
            outputs[label] = art
        for label in ("badc-O0", "badc-O"):
            for k, expected in outputs["ref"].items():
                if outputs[label].get(k) != expected:
                    fail(f"[{label} {arch}] harec/qbe output differs on {k}")

    # Exercise -D (fmemopen), -T (@test), and semantic error path (open_memstream + errline).
    bad_ha = work / "diag_bad.ha"
    bad_ha.write_text('export fn main() void = {\n\tlet x: int = "wrong";\n};\n')
    def_ha = work / "diag_def.ha"
    def_ha.write_text(
        "def FOO: int = 1;\n"
        "@test fn t() void = { assert(FOO == 42); };\n"
        "export fn main() void = { assert(FOO == 42); };\n"
    )
    rt_td = work / "parity-x86_64-ref" / "rt.td"
    env = {**os.environ, "HARE_TD_rt": str(rt_td), "NO_COLOR": "1"}
    res_err = {}
    res_def = {}
    for label, (hb, _) in toolchains.items():
        re_ = subprocess.run(
            [str(hb), "-a", "x86_64", "-o", os.devnull, str(bad_ha)],
            env=env, capture_output=True, text=True,
        )
        res_err[label] = (re_.returncode, re_.stderr)
        ssa = work / f"def-{label}.ssa"
        rd = subprocess.run(
            [str(hb), "-a", "x86_64", "-T", "-DFOO:int=42", "-o", str(ssa), str(def_ha)],
            env=env, capture_output=True, text=True,
        )
        res_def[label] = (rd.returncode, ssa.read_bytes() if ssa.exists() else b"", rd.stderr)
    if res_err["ref"][0] != 4:
        fail("harec check-error reference did not exit 4", res_err["ref"][1])
    for label in ("badc-O0", "badc-O"):
        if res_err[label] != res_err["ref"]:
            fail(f"[{label}] harec diagnostic path differs from reference")
        if res_def[label] != res_def["ref"]:
            fail(f"[{label}] harec -D/-T output differs from reference")
    return len(tests_ha)


def check_elf(path: Path, expect_machine: int) -> None:
    b = path.read_bytes()
    if b[:4] != b"\x7fELF":
        fail(f"{path.name}: not an ELF file")
    e_type, e_machine = struct.unpack_from("<HH", b, 16)
    e_entry, e_phoff = struct.unpack_from("<QQ", b, 24)
    e_phentsize, e_phnum = struct.unpack_from("<HH", b, 54)
    if e_type != 2 or e_machine != expect_machine or e_entry == 0:
        fail(
            f"{path.name}: bad ELF header (type={e_type}, machine={e_machine}, entry={e_entry:#x})"
        )
    has_load = False
    for i in range(e_phnum):
        p_type, p_flags = struct.unpack_from("<II", b, e_phoff + i * e_phentsize)
        if p_type == 1:
            has_load = True
            if (p_flags & 3) == 3:
                fail(f"{path.name}: RWX PT_LOAD segment (flags={p_flags:#x})")
        elif p_type == 0x6474E551 and (p_flags & 1) != 0:
            fail(f"{path.name}: executable PT_GNU_STACK (flags={p_flags:#x})")
    if not has_load:
        fail(f"{path.name}: missing PT_LOAD segment")


def build_selfhosted_harec_tests(
    badc: Path,
    hb: Path,
    qb: Path,
    as_wrap: Path,
    ld_wrap: Path,
    work_tree: Path,
    arch: str,
    qbe_tgt: str,
    badc_tgt: str,
    em: int,
) -> list[str]:
    shutil.copytree(HAREC_SRC, work_tree)
    shutil.copy2(work_tree / "configs" / "linux.mk", work_tree / "config.mk")
    bin_dir = work_tree / ".bin"
    bin_dir.mkdir()
    shutil.copy2(hb, bin_dir / "harec")
    os.utime(bin_dir / "harec", None)
    test_names = [f"tests/{p.stem}" for p in sorted((work_tree / "tests").glob("*.ha"))]
    env = {**os.environ, "BADC": str(badc), "BADC_AS_TARGET": badc_tgt}
    r = subprocess.run(
        [
            "make", f"-j{min(4, os.cpu_count() or 1)}",
            f"ARCH={arch}",
            f"HARECFLAGS=-a {arch}",
            f"QBE={qb}",
            f"QBEFLAGS=-t {qbe_tgt}",
            f"AS={as_wrap}",
            f"LD={ld_wrap}",
            "LDLINKFLAGS=--gc-sections -z noexecstack",
            *test_names,
        ],
        cwd=work_tree, env=env, capture_output=True, text=True,
    )
    if r.returncode != 0:
        fail(f"self-hosted harec tests build ({arch})", r.stderr + r.stdout)
    for tn in test_names:
        check_elf(work_tree / tn, em)
    return test_names


def build_selfhosted_hare_driver(
    badc: Path,
    hb: Path,
    qb: Path,
    as_wrap: Path,
    ld_wrap: Path,
    work_tree: Path,
    arch: str,
    qbe_tgt: str,
    badc_tgt: str,
    em: int,
) -> Path:
    shutil.copytree(HARE_SRC, work_tree)
    shutil.copy2(work_tree / "configs" / "linux.mk", work_tree / "config.mk")
    env = {**os.environ, "BADC": str(badc), "BADC_AS_TARGET": badc_tgt}
    r = subprocess.run(
        [
            "make", f"-j{min(4, os.cpu_count() or 1)}",
            f"ARCH={arch}",
            f"HAREC={hb}",
            f"HARECFLAGS=-a {arch}",
            f"QBE={qb}",
            f"QBEFLAGS=-t {qbe_tgt}",
            f"AS={as_wrap}",
            f"LD={ld_wrap}",
            "LDLINKFLAGS=--gc-sections -z noexecstack",
            ".bin/hare",
        ],
        cwd=work_tree, env=env, capture_output=True, text=True,
    )
    if r.returncode != 0:
        fail(f"self-hosted hare driver bootstrap ({arch})", r.stderr + r.stdout)
    hare_bin = work_tree / ".bin" / "hare"
    check_elf(hare_bin, em)
    return hare_bin


def run_linux_execution(
    badc: Path,
    toolchains: dict[str, tuple[Path, Path]],
    as_wrap: Path,
    ld_wrap: Path,
    work: Path,
    o_harec_trees: dict[str, Path],
    o_hare_trees: dict[str, Path],
) -> None:
    arch = host_hare_arch()
    spec = next((s for s in TARGET_SPECS if s[0] == arch), None)
    if spec is None:
        return
    _, qbe_tgt, badc_tgt, em = spec

    # Run all 39 self-hosted harec tests for both -O0 and -O builds.
    for label in ("badc-O0", "badc-O"):
        hb, qb = toolchains[label]
        if label == "badc-O" and arch in o_harec_trees:
            tree = o_harec_trees[arch]
        else:
            tree = work / f"exec-harec-{label}"
            build_selfhosted_harec_tests(
                badc, hb, qb, as_wrap, ld_wrap, tree, arch, qbe_tgt, badc_tgt, em
            )
        env = {
            **os.environ,
            "HARE_TD_rt": str(tree / ".cache" / "rt.td"),
            "HARE_TD_testmod": str(tree / ".cache" / "testmod.td"),
        }
        r = subprocess.run(
            ["./tests/run"], cwd=tree, env=env, capture_output=True, text=True
        )
        if r.returncode != 0:
            fail(f"[{label}] harec ./tests/run failed", r.stdout + r.stderr)
        n_tests = len(list((tree / "tests").glob("*.ha")))
        print(f"smoke OK [{label}]: harec ./tests/run ({n_tests} native tests passed)")

    # Drive the badc-bootstrapped hare 0.26.3 binary: `hare run` + stdlib `hare test`.
    hb, qb = toolchains["badc-O"]
    hare_tree = o_hare_trees[arch]
    hare_bin = hare_tree / ".bin" / "hare"
    hare_cache = work / "hare-run-cache"
    hare_cache.mkdir()
    run_env = {
        **os.environ,
        "BADC": str(badc),
        "BADC_AS_TARGET": badc_tgt,
        "HAREPATH": str(hare_tree),
        "HARECACHE": str(hare_cache),
        "XDG_CACHE_HOME": str(hare_cache),
        "HAREC": str(hb),
        "QBE": str(qb),
        "AS": str(as_wrap),
        "LD": str(ld_wrap),
        "NO_COLOR": "1",
    }
    hello = work / "hello.ha"
    hello.write_text(
        'use fmt;\n'
        'export fn main() void = {\n'
        '\tfmt::println("hello from self-hosted hare")!;\n'
        '};\n'
    )
    rh = subprocess.run(
        [str(hare_bin), "run", str(hello)],
        cwd=work, env=run_env, capture_output=True, text=True,
    )
    if rh.returncode != 0 or rh.stdout.strip() != "hello from self-hosted hare":
        fail("self-hosted hare run", rh.stdout + rh.stderr)

    rt = subprocess.run(
        [str(hare_bin), "test"],
        cwd=hare_tree, env=run_env, capture_output=True, text=True,
    )
    if rt.returncode != 0:
        fail("self-hosted hare test (stdlib)", rt.stdout + rt.stderr)
    summary = next(
        (l for l in reversed(rt.stdout.splitlines()) if "passed" in l), "passed"
    )
    print(f"smoke OK [badc-O]: self-hosted hare run + stdlib hare test ({summary.strip()})")


HARE_USE_RE = re.compile(
    r"^\s*use\s+(?:[A-Za-z_][A-Za-z0-9_]*\s*=\s*)?([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)",
    re.MULTILINE,
)

MACOS_HAREC_RT_HA = r"""
export type status = enum {
	SUCCESS,
	USER,
	LEX,
	PARSE,
	CHECK,
	_EXEC_FAILED,
	ABNORMAL = 255,
};
export type error = !void;
def SIGABRT: int = 6;
@symbol("c_rt_malloc") fn c_malloc(n: size) nullable *opaque;
@symbol("c_rt_realloc") fn c_realloc(p: nullable *opaque, n: size) nullable *opaque;
@symbol("c_rt_free") fn c_free(p: nullable *opaque) void;
@symbol("c_rt_write") fn write(fd: int, buf: *const opaque, n: size) size;
@symbol("c_rt_kill") fn kill(pid: int, sig: int) int;
@symbol("c_rt_getpid") fn getpid() int;
export @symbol("c_rt_exit") fn exit(status: int) never;
@symbol("c_rt_compile") fn c_compile(
	expected: int, src: *const u8, src_len: size, flags: *const *const u8, nflags: size,
) int;
export fn malloc(n: size) nullable *opaque = c_malloc(n);
export fn realloc(p: nullable *opaque, n: size) nullable *opaque = c_realloc(p, n);
export @symbol("rt.free") fn free_(p: nullable *opaque) void = c_free(p);
export fn compile(expected: (status | void), src: str, flags: str...) (void | error) = {
	let cflags: []*const u8 = [];
	defer {
		for (let i = 0z; i < len(cflags); i += 1) free(cflags[i]);
		free(cflags);
	};
	for (let i = 0z; i < len(flags); i += 1) append(cflags, alloc_cstr(flags[i]))!;
	const exp_i: int = match (expected) {
	case void => yield -1;
	case let s: status => yield s: int;
	};
	const rc = c_compile(exp_i, *(&src: **const u8), len(src), *(&cflags: **const *const u8), len(cflags));
	if (rc < 0) return error;
	match (expected) {
	case void => if (rc == status::SUCCESS) return error;
	case let exp: status => if (rc != exp) return error;
	};
};
"""

MACOS_HAREC_SHIM_C = r"""
#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

void *c_rt_malloc(size_t n) {
    if (n == 0 || n > ((size_t)1 << 40)) return NULL;
    return calloc(1, n);
}
void *c_rt_realloc(void *p, size_t n) {
    if (n == 0) { free(p); return NULL; }
    if (n > ((size_t)1 << 40)) return NULL;
    return realloc(p, n);
}
void c_rt_free(void *p) { free(p); }
size_t c_rt_write(int fd, const void *buf, size_t n) {
    ssize_t r = write(fd, buf, n);
    return r < 0 ? 0 : (size_t)r;
}
int c_rt_kill(int pid, int sig) { return kill(pid, sig); }
int c_rt_getpid(void) { return (int)getpid(); }
void c_rt_exit(int status) { _exit(status); }

int c_rt_compile(int expected, const uint8_t *src, size_t src_len,
                 const uint8_t *const *flags, size_t nflags) {
    (void)expected;
    int pfd[2];
    if (pipe(pfd) != 0) return -1;
    pid_t pid = fork();
    if (pid < 0) return -1;
    if (pid == 0) {
        close(pfd[1]);
        dup2(pfd[0], 0);
        close(pfd[0]);
        freopen("/dev/null", "w", stdout);
        freopen("/dev/null", "w", stderr);
        const char *badc = getenv("BADC_BIN");
        if (!badc) badc = "badc";
        char **argv = calloc(nflags + 7, sizeof(char *));
        size_t k = 0;
        argv[k++] = (char *)badc;
        argv[k++] = "--hare";
        argv[k++] = "--target=macos-aarch64";
        for (size_t i = 0; i < nflags; i++) {
            argv[k++] = (char *)flags[i];
        }
        argv[k++] = "-o/dev/null";
        argv[k++] = "-";
        argv[k++] = NULL;
        execv(badc, argv);
        _exit(5);
    }
    close(pfd[0]);
    size_t off = 0;
    while (off < src_len) {
        ssize_t w = write(pfd[1], src + off, src_len - off);
        if (w <= 0) break;
        off += (size_t)w;
    }
    close(pfd[1]);
    int st = 0;
    if (waitpid(pid, &st, 0) < 0) return -1;
    if (WIFEXITED(st)) return WEXITSTATUS(st);
    return -1;
}

extern void hare_main(void);
int main(void) {
    hare_main();
    return 0;
}
"""


def _hare_tags_match(name: str, active: set[str]) -> tuple[str, int] | None:
    stem = name.rsplit(".", 1)[0]
    parts = re.split(r"([+-])", stem)
    base = parts[0]
    if len(parts) == 1:
        return (base, 0)
    matched = 0
    for i in range(1, len(parts), 2):
        op, tag = parts[i], parts[i + 1]
        if op == "+":
            if tag not in active:
                return None
            matched += 1
        elif tag in active:
            return None
    return (base, matched)


def _discover_hare_modules(root: Path, active: set[str]) -> dict[str, tuple[list[Path], list[Path]]]:
    modules: dict[str, tuple[list[Path], list[Path]]] = {}
    for dirpath, dirnames, filenames in os.walk(root):
        d = Path(dirpath)
        rel = d.relative_to(root)
        if any(p.startswith(".") or p in ("configs", "docs", "scripts", "tests") for p in rel.parts):
            dirnames[:] = []
            continue
        mod_parts = []
        ok = True
        for p in rel.parts:
            m = _hare_tags_match(p, active)
            if m is None:
                ok = False
                break
            if m[0]:
                mod_parts.append(m[0])
        if not ok:
            dirnames[:] = []
            continue
        if not mod_parts:
            continue
        if len(mod_parts) >= 2 and mod_parts[0] == "rt" and mod_parts[1] in (
            "linux", "freebsd", "openbsd", "netbsd", "dragonflybsd", "libc", "test"
        ):
            dirnames[:] = []
            continue
        best: dict[tuple[str, str], tuple[int, Path]] = {}
        for fn in sorted(filenames):
            if not (fn.endswith(".ha") or fn.endswith(".s")):
                continue
            ext = fn.rsplit(".", 1)[1]
            m = _hare_tags_match(fn, active)
            if m is None:
                continue
            base, prio = m
            key = (base if base else fn, ext)
            if key not in best or prio > best[key][0]:
                best[key] = (prio, d / fn)
        mod_name = "::".join(mod_parts)
        ha, asm = modules.setdefault(mod_name, ([], []))
        for (_, ext), (_, p) in sorted(best.items()):
            (ha if ext == "ha" else asm).append(p)
    result = {k: (sorted(v[0]), sorted(v[1])) for k, v in modules.items() if v[0]}
    if "rt" in result and "linux" in active:
        arch = "x86_64" if "x86_64" in active else "aarch64"
        rt_asm = root / "rt" / "linux" / arch
        if rt_asm.is_dir():
            ha_f, s_f = result["rt"]
            result["rt"] = (ha_f, sorted(set(s_f) | set(rt_asm.glob("*.s"))))
    return result


def _run_badc(cmd: list[str], env: dict[str, str], desc: str) -> None:
    r = subprocess.run(cmd, env=env, capture_output=True, text=True)
    if r.returncode != 0:
        fail(desc, r.stderr + r.stdout)


def _build_badc_hare_cmd(
    badc: Path, arch: str, badc_tgt: str, em: int, cmd_mod: str, work: Path
) -> Path:
    modules = _discover_hare_modules(HARE_SRC, {"linux", arch})
    all_mods = set(modules)
    deps_map: dict[str, set[str]] = {}
    for m, (ha_files, _) in modules.items():
        ds: set[str] = set()
        for f in ha_files:
            for d in HARE_USE_RE.findall(f.read_text(errors="ignore")):
                if d != m and d in all_mods:
                    ds.add(d)
        deps_map[m] = ds

    needed: set[str] = set()
    stack = [cmd_mod, "rt"]
    while stack:
        cur = stack.pop()
        if cur in needed:
            continue
        needed.add(cur)
        stack.extend(deps_map[cur] - needed)

    indeg = {m: len(deps_map[m] & needed) for m in needed}
    rev: dict[str, list[str]] = {m: [] for m in needed}
    for m in needed:
        for d in deps_map[m] & needed:
            rev[d].append(m)
    order: list[str] = []
    ready = deque(sorted(m for m, deg in indeg.items() if deg == 0))
    while ready:
        cur = ready.popleft()
        order.append(cur)
        for nxt in sorted(rev[cur]):
            indeg[nxt] -= 1
            if indeg[nxt] == 0:
                ready.append(nxt)

    env = dict(os.environ)
    objs: list[Path] = []
    for m in order:
        ha_files, s_files = modules[m]
        safe = m.replace("::", "_")
        td = work / f"{safe}.td"
        obj = work / f"{safe}.o"
        cmd = [
            str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O",
            "-c", "-t", str(td), "-o", str(obj),
        ]
        if m != cmd_mod:
            cmd.extend(["-N", m])
        cmd.extend(str(f) for f in ha_files)
        _run_badc(cmd, env, f"badc --hare {cmd_mod} dep {m} ({arch})")
        env[f"HARE_TD_{m}"] = str(td)
        objs.append(obj)
        for i, sf in enumerate(s_files):
            ao = work / f"{safe}_asm_{i}.o"
            _run_badc(
                [str(badc), "-q", f"--target={badc_tgt}", "-c", "-o", str(ao), str(sf)],
                env, f"badc asm {sf.name} ({arch})",
            )
            objs.append(ao)

    out_bin = work / cmd_mod.replace("::", "_")
    _run_badc(
        [
            str(badc), "--ld", "--gc-sections", "-z", "noexecstack",
            "-T", str(HARE_SRC / "rt/hare.sc"), "-o", str(out_bin),
            *[str(o) for o in objs],
        ],
        env, f"badc --ld {cmd_mod} ({arch})",
    )
    check_elf(out_bin, em)
    return out_bin


def check_badc_hare_frontend_parity(badc: Path, work: Path) -> None:
    tests_ha = sorted((HAREC_SRC / "tests").glob("*.ha"))
    linux_test_bins: dict[str, tuple[Path, list[Path], dict[str, str]]] = {}

    for arch, _, badc_tgt, em in TARGET_SPECS:
        tdir = work / f"badc-hare-tests-{arch}"
        tdir.mkdir()
        env = dict(os.environ)
        rt_td = tdir / "rt.td"
        rt_o = tdir / "rt.o"
        _run_badc(
            [
                str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O",
                "-c", "-N", "rt", "-t", str(rt_td), "-o", str(rt_o),
                *[str(HAREC_SRC / p) for p in rt_ha_sources(arch)],
            ],
            env, f"badc --hare rt ({arch})",
        )
        env["HARE_TD_rt"] = str(rt_td)
        asm_os = []
        for i, sp in enumerate((f"rt/+linux/start+{arch}.s", f"rt/+linux/syscall+{arch}.s")):
            ao = tdir / f"rt_s_{i}.o"
            _run_badc(
                [str(badc), "-q", f"--target={badc_tgt}", "-c", "-o", str(ao), str(HAREC_SRC / sp)],
                env, f"badc asm {sp}",
            )
            asm_os.append(ao)
        tm_td = tdir / "testmod.td"
        tm_o = tdir / "testmod.o"
        _run_badc(
            [
                str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O",
                "-c", "-N", "testmod", "-t", str(tm_td), "-o", str(tm_o),
                str(HAREC_SRC / "testmod/measurement.ha"),
                str(HAREC_SRC / "testmod/testmod.ha"),
            ],
            env, f"badc --hare testmod ({arch})",
        )
        env["HARE_TD_testmod"] = str(tm_td)

        built_bins = []
        for t in tests_ha:
            to = tdir / f"{t.stem}.o"
            tbin = tdir / t.stem
            _run_badc(
                [str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O", "-c", "-o", str(to), str(t)],
                env, f"badc --hare {t.name} ({arch})",
            )
            _run_badc(
                [
                    str(badc), "--ld", "--gc-sections", "-z", "noexecstack",
                    "-T", str(HAREC_SRC / "rt/hare.sc"), "-o", str(tbin),
                    str(rt_o), *[str(a) for a in asm_os], str(tm_o), str(to),
                ],
                env, f"badc --ld {t.stem} ({arch})",
            )
            check_elf(tbin, em)
            built_bins.append(tbin)
        linux_test_bins[arch] = (tdir, built_bins, env)

        cmd_dir = work / f"badc-hare-cmd-{arch}"
        cmd_dir.mkdir()
        _build_badc_hare_cmd(badc, arch, badc_tgt, em, "cmd::hare", cmd_dir)
        print(
            f"smoke OK [badc --hare {arch}]: {len(tests_ha)} harec tests + "
            f"cmd/hare driver compiled (--verify-ssa -O) and linked directly"
        )

    # Native execution of all 39 badc --hare-built harec tests (including rt::compile checks).
    if platform.system() == "Linux" and host_hare_arch() in linux_test_bins:
        arch = host_hare_arch()
        badc_tgt = "linux-x64" if arch == "x86_64" else "linux-aarch64"
        tdir, built_bins, env = linux_test_bins[arch]
        wrap = tdir / "harec_wrap.sh"
        wrap.write_text(
            f'#!/bin/sh\nexec "{badc}" --hare --target={badc_tgt} "$@"\n'
        )
        wrap.chmod(0o755)
        run_env = {**env, "HAREC": str(wrap)}
        for tb in built_bins:
            r = subprocess.run([str(tb)], env=run_env, capture_output=True, text=True)
            if r.returncode != 0:
                fail(f"badc --hare native test {tb.name}", r.stdout + r.stderr)
        print(f"smoke OK [badc --hare native]: {len(built_bins)} harec tests passed on Linux {arch}")
    elif platform.system() == "Darwin" and host_hare_arch() == "aarch64":
        mdir = work / "badc-hare-macos-arm64"
        mdir.mkdir()
        shim_c = mdir / "shim.c"
        shim_c.write_text(MACOS_HAREC_SHIM_C)
        shim_o = mdir / "shim.o"
        _run_badc([str(badc), "-O", "-c", "-o", str(shim_o), str(shim_c)], dict(os.environ), "badc macos shim.c")
        rt_m = mdir / "rt_macos.ha"
        rt_m.write_text(MACOS_HAREC_RT_HA)
        env = {
            **os.environ,
            "BADC_BIN": str(badc),
            "BADC_COMPILE_OUT": str(mdir / "rt_compile_tmp.o"),
        }
        rt_td = mdir / "rt.td"
        rt_o = mdir / "rt.o"
        _run_badc(
            [
                str(badc), "--hare", "--target=macos-aarch64", "--verify-ssa", "-O",
                "-c", "-N", "rt", "-t", str(rt_td), "-o", str(rt_o),
                *[str(HAREC_SRC / f"rt/{n}.ha") for n in ("abort", "cstrings", "ensure", "memcpy", "memmove", "memset", "strcmp")],
                str(rt_m),
            ],
            env, "badc --hare macos rt",
        )
        env["HARE_TD_rt"] = str(rt_td)
        tm_td = mdir / "testmod.td"
        tm_o = mdir / "testmod.o"
        _run_badc(
            [
                str(badc), "--hare", "--target=macos-aarch64", "--verify-ssa", "-O",
                "-c", "-N", "testmod", "-t", str(tm_td), "-o", str(tm_o),
                str(HAREC_SRC / "testmod/measurement.ha"),
                str(HAREC_SRC / "testmod/testmod.ha"),
            ],
            env, "badc --hare macos testmod",
        )
        env["HARE_TD_testmod"] = str(tm_td)
        for t in tests_ha:
            to = mdir / f"{t.stem}.o"
            tbin = mdir / t.stem
            _run_badc(
                [
                    str(badc), "--hare", "--target=macos-aarch64", "--verify-ssa", "-O",
                    "-m", "hare_main", "-c", "-o", str(to), str(t),
                ],
                env, f"badc --hare macos {t.name}",
            )
            _run_badc(
                [str(badc), "-o", str(tbin), str(shim_o), str(rt_o), str(tm_o), str(to)],
                env, f"badc link macos {t.stem}",
            )
            r = subprocess.run([str(tbin)], env=env, capture_output=True, text=True, timeout=60)
            if r.returncode != 0:
                fail(f"badc --hare macos test {t.name} (rc={r.returncode})", r.stderr + r.stdout)
        print(f"smoke OK [badc --hare native]: {len(tests_ha)} harec tests passed on macOS arm64 (-O)")

    # Verify one-command `badc --hare build` on the 48-module `cmd/hare` driver.
    for arch, _qbe_tgt, badc_tgt, em in TARGET_SPECS:
        out_bin = work / f"badc-hare-build-cmd-hare-{arch}"
        _run_badc(
            [
                str(badc), "--hare", "build", "-O", "--verify-ssa",
                f"--target={badc_tgt}", "-L", str(HARE_SRC),
                "-o", str(out_bin), str(HARE_SRC / "cmd/hare"),
            ],
            {}, f"badc --hare build cmd/hare ({arch})",
        )
        verify_elf64_exec(out_bin, em)
    print("smoke OK [badc --hare build]: cmd/hare (48 modules) built for x86_64 and aarch64")


def main() -> int:
    if os.name != "posix" or sys.platform.startswith("win"):
        print("hare smoke skipped (POSIX-only toolchain)")
        return 0
    start = time.monotonic()
    badc = resolve_badc()
    cc = shutil.which("cc")
    if cc is None:
        fail("reference build: no host C compiler (cc) on PATH")

    r = subprocess.run([sys.executable, str(HARE_DIR / "setup.py")])
    if r.returncode == _setup.MISSING_ASSET:
        print(f"hare smoke skipped: asset not on release {_setup.RELEASE_TAG} yet")
        return 0
    if r.returncode != 0:
        fail("setup.py")

    with tempfile.TemporaryDirectory(prefix="hare-smoke-") as work_str:
        work = Path(work_str)
        qbe_cfg = work / "qbe-cfg"
        qbe_cfg.mkdir()
        (qbe_cfg / "config.h").write_text(f"#define Deftgt {host_qbe_deftgt()}\n")

        toolchains: dict[str, tuple[Path, Path]] = {}
        try:
            toolchains["ref"] = build_toolchain_ref(cc, work, qbe_cfg)
            toolchains["badc-O0"] = build_toolchain_badc(badc, work, qbe_cfg, False)
            toolchains["badc-O"] = build_toolchain_badc(badc, work, qbe_cfg, True)
        except subprocess.CalledProcessError as e:
            fail(f"toolchain build: {e.cmd[0]} exited {e.returncode}")

        n_qbe = check_qbe_suite_parity(toolchains)
        n_harec = check_harec_qbe_parity(toolchains, work)
        print(
            f"smoke OK [parity]: harec ({len(HAREC_UNITS)} TUs) + qbe ({len(QBE_SRCS)} TUs) "
            f"at -O0 and -O match reference ({n_qbe} QBE tests x 4 targets, "
            f"{n_harec} harec tests x 2 arches)"
        )

        as_wrap, ld_wrap = write_wrappers(work)
        hb, qb = toolchains["badc-O"]
        o_harec_trees: dict[str, Path] = {}
        o_hare_trees: dict[str, Path] = {}
        for arch, qbe_tgt, badc_tgt, em in TARGET_SPECS:
            hc_tree = work / f"selfhost-harec-{arch}"
            build_selfhosted_harec_tests(
                badc, hb, qb, as_wrap, ld_wrap, hc_tree, arch, qbe_tgt, badc_tgt, em
            )
            o_harec_trees[arch] = hc_tree
            h_tree = work / f"selfhost-hare-{arch}"
            build_selfhosted_hare_driver(
                badc, hb, qb, as_wrap, ld_wrap, h_tree, arch, qbe_tgt, badc_tgt, em
            )
            o_hare_trees[arch] = h_tree
            print(
                f"smoke OK [selfhost {arch}]: {n_harec} harec tests + hare 0.26.3 driver "
                f"assembled and linked by badc"
            )

        if platform.system() == "Linux":
            run_linux_execution(
                badc, toolchains, as_wrap, ld_wrap, work, o_harec_trees, o_hare_trees
            )

        check_badc_hare_frontend_parity(badc, work)

    print(f"hare smoke OK ({time.monotonic() - start:.1f}s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
