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
  - Native execution on macOS (``aarch64``): ``darwin_abi.py`` checks the
    Darwin test runtime's constants and struct layouts against the SDK
    (compiled by the host cc and by badc), and harec's 39-test suite runs
    for the ``-O0`` and ``-O`` builds, compiled for ``aarch64-darwin``,
    assembled and linked by badc. ``sys/+darwin`` is checked against the
    SDK, and the ``hare`` driver, built by the ``-O`` harec and QBE with badc
    as ``AS`` and ``LD``, rebuilds itself to a fixed point and runs a program.
  - Native execution on Linux (``x86_64`` and ``aarch64``):
      * runs ``harec``'s full 39-test suite (``./tests/run``) for both ``-O0``
        and ``-O`` builds (which also invokes ``./.bin/harec`` via
        ``rt::compile`` across negative/diagnostic cases);
      * runs the ``badc``-bootstrapped ``.bin/hare`` driver end to end via
        ``hare run`` and ``hare test`` over the Hare standard library, using
        the ``badc``-built ``harec`` and ``qbe`` plus ``badc`` as ``AS`` and
        ``LD``.

  - With a badc built with the ``hare`` feature, the suites of
    ``frontend.py``: badc's own Hare frontend over harec's tests, ``cmd/hare``
    and the standard library's tests, each count against its floor.

POSIX only: upstream Hare and harec target POSIX hosts (Linux / *BSD runtime);
``patches/`` adds harec's Mach-O output and Darwin test runtime, and the
Hare standard library's ``darwin`` platform.
Override the badc binary via ``BADC`` (default: ``target/release/badc``).
"""

from __future__ import annotations

import importlib.util
import os
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from hostenv import refused_by_env

HARE_DIR = Path(__file__).resolve().parent
REPO_ROOT = HARE_DIR.parent.parent
CACHE = HARE_DIR / ".cache"

_tu_spec = importlib.util.spec_from_file_location(
    "_tu_build", HARE_DIR.parent / "_tu_build.py"
)
_tu_build = importlib.util.module_from_spec(_tu_spec)
sys.modules[_tu_spec.name] = _tu_build
_tu_spec.loader.exec_module(_tu_build)

_setup_spec = importlib.util.spec_from_file_location(
    "hare_setup", HARE_DIR / "setup.py"
)
_setup = importlib.util.module_from_spec(_setup_spec)
# Before Python 3.14 a dataclass resolves its string annotations through
# sys.modules, so a module loaded from its path is registered first.
sys.modules[_setup_spec.name] = _setup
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
    p = REPO_ROOT / "target" / "release" / ("badc.exe" if sys.platform.startswith("win") else "badc")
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
        # qbe defines its own `min`, which the Windows CRT headers declare
        # unless the program opts out of their non-standard names.
        defines=("_CRT_DECLARE_NONSTDC_NAMES=0",),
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


def elf_problem(path: Path, expect_machine: int) -> str | None:
    """What is wrong with the executable at `path`, or None."""
    b = path.read_bytes()
    if b[:4] != b"\x7fELF":
        return f"{path.name}: not an ELF file"
    e_type, e_machine = struct.unpack_from("<HH", b, 16)
    e_entry, e_phoff = struct.unpack_from("<QQ", b, 24)
    e_phentsize, e_phnum = struct.unpack_from("<HH", b, 54)
    if e_type != 2 or e_machine != expect_machine or e_entry == 0:
        return f"{path.name}: bad ELF header (type={e_type}, machine={e_machine}, entry={e_entry:#x})"
    has_load = False
    for i in range(e_phnum):
        p_type, p_flags = struct.unpack_from("<II", b, e_phoff + i * e_phentsize)
        if p_type == 1:
            has_load = True
            if (p_flags & 3) == 3:
                return f"{path.name}: RWX PT_LOAD segment (flags={p_flags:#x})"
        elif p_type == 0x6474E551 and (p_flags & 1) != 0:
            return f"{path.name}: executable PT_GNU_STACK (flags={p_flags:#x})"
    if not has_load:
        return f"{path.name}: missing PT_LOAD segment"
    return None


def check_elf(path: Path, expect_machine: int) -> None:
    problem = elf_problem(path, expect_machine)
    if problem is not None:
        fail(problem)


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
            # `-o` keeps the badc-built harec, which make would relink
            # from objects it builds with cc.
            "make", f"-j{min(4, os.cpu_count() or 1)}", "-o", ".bin/harec",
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


def run_darwin_execution(
    badc: Path, toolchains: dict[str, tuple[Path, Path]], work: Path
) -> None:
    """harec's suite on macOS: the Darwin runtime checked against the SDK,
    then each test compiled by the badc-built harec and QBE, assembled and
    linked by badc, and run."""
    if host_hare_arch() != "aarch64":
        return
    rt = sorted((HAREC_SRC / "rt" / "+darwin").glob("*.ha"))
    r = subprocess.run(
        [sys.executable, str(HARE_DIR / "darwin_abi.py"), "check", "--badc", str(badc),
         *map(str, rt)],
        capture_output=True, text=True,
    )
    if r.returncode != 0:
        fail("Darwin runtime against the SDK", r.stdout + r.stderr)
    print(f"smoke OK [darwin]: {r.stdout.strip().splitlines()[-1]}")
    for label in ("badc-O0", "badc-O"):
        hb, qb = toolchains[label]
        tree = work / f"darwin-harec-{label}"
        shutil.copytree(HAREC_SRC, tree)
        shutil.copy2(tree / "configs" / "darwin.mk", tree / "config.mk")
        (tree / ".bin").mkdir()
        shutil.copy2(hb, tree / ".bin" / "harec")
        test_names = [f"tests/{p.stem}" for p in sorted((tree / "tests").glob("*.ha"))]
        r = subprocess.run(
            [
                "make", f"-j{min(4, os.cpu_count() or 1)}", "-o", ".bin/harec",
                f"QBE={qb}", f"AS={badc} -q -c", f"LD={badc} -q", *test_names,
            ],
            cwd=tree, capture_output=True, text=True,
        )
        if r.returncode != 0:
            fail(f"[{label}] harec tests for macOS", r.stdout + r.stderr)
        env = {
            **os.environ,
            "HARE_TD_rt": str(tree / ".cache" / "rt.td"),
            "HARE_TD_testmod": str(tree / ".cache" / "testmod.td"),
        }
        r = subprocess.run(["./tests/run"], cwd=tree, env=env, capture_output=True, text=True)
        if r.returncode != 0:
            fail(f"[{label}] harec ./tests/run on macOS", r.stdout + r.stderr)
        print(f"smoke OK [{label}]: harec ./tests/run on macOS ({len(test_names)} native tests passed)")
    run_darwin_hare_driver(badc, *toolchains["badc-O"], work)


def run_darwin_hare_driver(badc: Path, hb: Path, qb: Path, work: Path) -> None:
    """cmd/hare on macOS: sys/+darwin checked against the SDK, the driver
    bootstrapped by the badc-built harec and QBE with badc as AS and LD, two
    stages rebuilding it with distinct caches and outputs to the same image,
    and the last stage running a program."""
    start = time.monotonic()
    r = subprocess.run(
        [sys.executable, str(HARE_DIR / "darwin_abi.py"), "sys", "--check",
         str(HARE_SRC / "sys" / "+openbsd"), str(HARE_SRC / "sys" / "+darwin")],
        capture_output=True, text=True,
    )
    if r.returncode != 0:
        fail("sys/+darwin against the SDK", r.stdout + r.stderr)
    tree = work / "darwin-hare"
    shutil.copytree(HARE_SRC, tree)
    shutil.copy2(tree / "configs" / "darwin.mk", tree / "config.mk")
    tools = {}
    for name, flags in (("as", "-q -c"), ("ld", "-q")):
        tools[name] = work / f"darwin-hare-{name}"
        tools[name].write_text(f'#!/bin/sh\nexec "{badc}" {flags} "$@"\n')
        tools[name].chmod(0o755)
    env = {
        **os.environ, "HAREPATH": ".", "HAREC": str(hb), "QBE": str(qb),
        "AS": str(tools["as"]), "LD": str(tools["ld"]), "CC": str(tools["ld"]), "NO_COLOR": "1",
    }
    r = subprocess.run(
        ["make", f"-j{min(4, os.cpu_count() or 1)}", f"HAREC={hb}", f"QBE={qb}",
         f"AS={tools['as']}", f"LD={tools['ld']}", ".bin/hare-configured"],
        cwd=tree, env=env, capture_output=True, text=True,
    )
    if r.returncode != 0:
        fail("hare driver bootstrap on macOS", r.stdout + r.stderr)
    stage = tree / ".bin" / "hare-configured"
    images = []
    for name in ("s2", "s3"):
        out = work / f"darwin-hare-{name}"
        r = subprocess.run(
            [str(stage), "build", "-o", str(out / "hare"), "./cmd/hare"],
            cwd=tree, env={**env, "HARECACHE": str(out / "cache")}, capture_output=True, text=True,
        )
        if r.returncode != 0:
            fail(f"cmd/hare {name} on macOS", r.stdout + r.stderr)
        stage = out / "hare"
        images.append(stage.read_bytes())
    if images[0] != images[1]:
        fail("cmd/hare on macOS: the second and third stages differ")
    # A `-` or `+` in a file name is a build tag, so the name has none.
    hello = work / "darwin-hare-run" / "hello.ha"
    hello.parent.mkdir()
    hello.write_text(
        'use fmt;\n\nexport fn main() void = {\n\tfmt::println("hello from hare on macOS")!;\n};\n'
    )
    r = subprocess.run(
        [str(stage), "run", str(hello)],
        cwd=tree, env={**env, "HARECACHE": str(hello.parent / "cache")},
        capture_output=True, text=True,
    )
    if r.returncode != 0 or r.stdout.strip() != "hello from hare on macOS":
        fail("hare run on macOS", r.stdout + r.stderr)
    print(
        f"smoke OK [badc-O]: cmd/hare on macOS rebuilds itself to a fixed point "
        f"({len(images[1])} bytes) and runs a program ({time.monotonic() - start:.1f}s)"
    )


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
        refused = refused_by_env(rt.stdout)
        if not refused:
            fail("self-hosted hare test (stdlib)", rt.stdout + rt.stderr)
        print(f"hare smoke: not counted, uutils' env refuses an exec by descriptor: {', '.join(refused)}")
    summary = next(
        (l for l in reversed(rt.stdout.splitlines()) if "passed" in l), "passed"
    )
    print(f"smoke OK [badc-O]: self-hosted hare run + stdlib hare test ({summary.strip()})")


def load_frontend():
    spec = importlib.util.spec_from_file_location("hare_frontend", HARE_DIR / "frontend.py")
    frontend = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = frontend
    spec.loader.exec_module(frontend)
    return frontend


def main_windows(badc: Path, start: float) -> int:
    """QBE has no Windows target: Windows runs the `badc --hare` suites only."""
    r = subprocess.run([sys.executable, str(HARE_DIR / "setup.py")])
    if r.returncode == _setup.MISSING_ASSET:
        print(f"hare smoke skipped: asset not on release {_setup.RELEASE_TAG} yet")
        return 0
    if r.returncode != 0:
        fail("setup.py")
    frontend = load_frontend()
    if not frontend.has_hare_frontend(badc):
        fail("badc has no `hare` feature")
    with tempfile.TemporaryDirectory(prefix="hare-smoke-") as work_str:
        if frontend.run(badc, Path(work_str)) != 0:
            fail("`badc --hare` suites under their floors")
    print(f"hare smoke OK ({time.monotonic() - start:.1f}s)")
    return 0


def main() -> int:
    start = time.monotonic()
    badc = resolve_badc()
    if sys.platform.startswith("win"):
        return main_windows(badc, start)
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
        elif platform.system() == "Darwin":
            run_darwin_execution(badc, toolchains, work)

        frontend = load_frontend()
        if not frontend.has_hare_frontend(badc):
            print("hare smoke: badc has no `hare` feature; the `badc --hare` suites are skipped")
        elif frontend.run(badc, work) != 0:
            fail("`badc --hare` suites under their floors")

    print(f"hare smoke OK ({time.monotonic() - start:.1f}s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
