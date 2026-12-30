#!/usr/bin/env python3
"""Perf-table harness comparing badc against the vendored tcc and the
reference compilers on a small fixture set.

Each fixture is compiled with every available compiler, the result is
run three times, and more up to nine while the runs spread by more than
3%, and the median wall-clock is reported. The table goes to stdout in
GitHub-Flavored-Markdown so the CI job can route it into
$GITHUB_STEP_SUMMARY, followed by how far the runs spread.

On Linux the runs go to one CPU, a core of the highest capacity where
the cores differ, whose clock is held where a governor ramps it with
load: a short run's time otherwise depends on how far the clock had
ramped. The output states what holds it, or why nothing does.

Exit status:
* 0 -- table printed; every binary built and ran successfully.
* 1 -- one or more entries failed to build or run.

Legs probed (skipped when the compiler or the flag is absent):
* badc               -- target/release/badc next to repo root.
* badc -O            -- same with -O.
* tcc                -- built by build_tcc.sh from demos/tinycc sources.
* ccc -O2            -- Claude's C Compiler, built by build_ccc.py, on Linux
  x86_64 and aarch64 (`ccc_legs` states why it is one leg).
* clang -O0, gcc -O0 -- the reference compilers on PATH, off Windows.
* clang -O2, gcc -O2 -- same.
* <cc> -O2 -march=<level> -- the same pair pinned to the instruction-set
  level badc assumes for the host architecture (BASELINE_LEVEL), so the
  table compares badc against them at its own baseline rather than at
  their defaults.
* cl /Od, cl /O2     -- MSVC cl.exe on Windows, with the CRT as a DLL
  (/MD) as badc's binaries import it, so the binary sizes compare.
* cl /O2 /arch:<ext> -- the same at the level's extensions (MSVC_ARCH).

A leg is named by the flags that distinguish it, so two legs of one
compiler are two rows. Every optimized leg passes -DNDEBUG, as a release
build does; no compiler's -O implies it. The unoptimized entries keep
asserts live.

Override the badc binary via $BADC, the tcc binary via $TCC and the ccc
binary via $CCC.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

import build_ccc

PERF_DIR = Path(__file__).resolve().parent
REPO_ROOT = PERF_DIR.parent.parent

WIN = sys.platform == "win32"
EXE = ".exe" if WIN else ""
RUNS_PER_FIXTURE = 3
# A median takes runs past RUNS_PER_FIXTURE, up to MAX_RUNS, while its
# runs spread by more than SPREAD_TOLERANCE (the largest time over the
# smallest, less one).
MAX_RUNS = 9
SPREAD_TOLERANCE = 0.03
# The cpufreq governors that set a CPU's clock from its recent load, so
# that a short run's time depends on how far the clock had ramped.
RAMPING_GOVERNORS = ("schedutil", "ondemand", "conservative")
TIMING_LINE_RE = re.compile(r"in\s+(\d+(?:\.\d+)?)\s+ms")
# The record contract `scripts/perf_publish.py` files: 3 states each
# leg's flags and the level it pins, so two legs of one compiler are two
# entries.
SCHEMA = 3
# The compilers the table measures badc against, probed in this order.
REFERENCE_CC = ("clang", "gcc")
# The instruction-set level badc's codegen assumes on each architecture
# (doc/native-compilation.md). badc takes no -march; the reference
# compilers get one leg pinned here as well as their default ones.
BASELINE_LEVEL = {"x86_64": "x86-64-v3", "aarch64": "armv8.4-a"}
# cl has no -march; its `/arch` names the extensions a level carries.
MSVC_ARCH = {"x86-64-v3": "/arch:AVX2", "armv8.4-a": "/arch:armv8.4"}
# `platform.machine()` answers with the host's own spelling.
ARCH_ALIAS = {"arm64": "aarch64", "ARM64": "aarch64", "amd64": "x86_64",
              "AMD64": "x86_64", "x64": "x86_64"}
# What a leg's name keeps in the binary it builds; every other character
# becomes `_`, so `cl /O2` and `gcc -O2 -march=...` are filenames.
SLUG_OK = re.compile(r"[^A-Za-z0-9._-]")

# The SQLite amalgamation only parses once the features pulling in
# headers badc does not ship are switched off (load-extension, the
# Apple AFP locking path, deprecated entry points). The same knobs are
# harmless for clang and tcc, so every compiler gets them.
SQLITE_DEFINES = [
    "-DSQLITE_OMIT_LOAD_EXTENSION",
    "-DSQLITE_THREADSAFE=0",
    "-DSQLITE_DEFAULT_MEMSTATUS=0",
    "-DSQLITE_DQS=0",
    "-DSQLITE_OMIT_DEPRECATED",
    "-DSQLITE_OMIT_PROGRESS_CALLBACK",
    "-DSQLITE_OMIT_SHARED_CACHE",
    "-DSQLITE_OMIT_AUTOINIT",
    "-DSQLITE_WITHOUT_ZONEMALLOC=1",
    "-DSQLITE_DEFAULT_WAL_SYNCHRONOUS=1",
    "-DSQLITE_ENABLE_LOCKING_STYLE=0",
    # sqlite reaches for MSVC's __umulh / _umul128 intrinsics and the
    # SEH wrappers; disabling them selects the portable fallbacks. Both
    # are inert for clang and tcc, which never take the MSVC paths.
    "-DSQLITE_DISABLE_INTRINSIC",
    "-DSQLITE_OMIT_SEH",
    # glibc gates `mremap` + `MREMAP_MAYMOVE` behind `_GNU_SOURCE`; the
    # sqlite amalgamation hard-references both on Linux. macOS / BSD
    # headers ignore the macro.
    "-D_GNU_SOURCE",
]

# Extra compile flags per fixture. The `-I` entries put each vendored
# demo directory on the include search path: badc resolves quoted
# includes against the search path rather than the including file's
# directory, and the path is harmless for clang and tcc.
FIXTURE_FLAGS: dict[str, list[str]] = {
    "crypto.c": [f"-I{REPO_ROOT}/demos/tweetnacl"],
    "sqlite.c": [f"-I{REPO_ROOT}/demos/sqlite3", *SQLITE_DEFINES],
    "sqlite_bench.c": [f"-I{REPO_ROOT}/demos/sqlite3", *SQLITE_DEFINES],
    "compress.c": [
        f"-I{REPO_ROOT}/demos/miniz",
        # Keep only the in-memory zlib-style codec; drop the ZIP archive,
        # stdio, and wall-clock paths that reach for headers badc and tcc
        # do not ship (sys/utime.h, struct utimbuf).
        "-DMINIZ_NO_STDIO",
        "-DMINIZ_NO_TIME",
        "-DMINIZ_NO_ARCHIVE_APIS",
    ],
    "stb.c": [f"-I{REPO_ROOT}/demos/stb"],
    # quickjs_bench.c drives the full engine, so its other seven
    # translation units ride along as extra source arguments. qjs.c is
    # excluded -- the bench supplies its own main().
    "quickjs_bench.c": [
        f"-I{REPO_ROOT}/demos/quickjs",
        "-D_GNU_SOURCE",
        '-DCONFIG_VERSION="2024"',
        f"{REPO_ROOT}/demos/quickjs/quickjs.c",
        f"{REPO_ROOT}/demos/quickjs/quickjs-libc.c",
        f"{REPO_ROOT}/demos/quickjs/cutils.c",
        f"{REPO_ROOT}/demos/quickjs/libregexp.c",
        f"{REPO_ROOT}/demos/quickjs/libunicode.c",
        f"{REPO_ROOT}/demos/quickjs/dtoa.c",
        f"{REPO_ROOT}/demos/quickjs/repl_stub.c",
    ],
}

# Flags applied only when the compiler is badc. The bundled msvc_compat.h
# presents the MSVC surface sqlite's Windows paths expect; it is guarded by
# `_WIN32`, so the include changes nothing on other targets. clang and tcc
# use the real system headers and must not see this include.
BADC_FIXTURE_FLAGS: dict[str, list[str]] = {
    "sqlite.c": ["-include", "msvc_compat.h"],
    "sqlite_bench.c": ["-include", "msvc_compat.h"],
}

# Compilers that cannot build a given fixture, by the leg's first word,
# skipped rather than counted as a build failure. The vendored tcc does not
# implement the AArch64 `yield` instruction quickjs uses in a spin loop;
# quickjs includes <sys/time.h> and <unistd.h>, which MSVC does not ship.
FIXTURE_SKIP_COMPILERS: dict[str, set[str]] = {
    "quickjs_bench.c": {"tcc", "cl"},
}

# The same, on one host architecture only. tcc and ccc ship no
# <immintrin.h> for the x86-64 vector kernels; elsewhere those fixtures
# take their portable loops.
ARCH_FIXTURE_SKIP_COMPILERS: dict[str, dict[str, set[str]]] = {
    "x86_64": {
        "blake2b.c": {"tcc", "ccc"},
        "adler32.c": {"tcc", "ccc"},
        "crc32.c": {"tcc", "ccc"},
    },
}


def skips(fixture: str, leg: str, arch: str = "") -> bool:
    """Whether the leg named `leg` sits out `fixture` on the architecture
    `arch`, the host's when empty."""
    on_arch = ARCH_FIXTURE_SKIP_COMPILERS.get(host_arch(arch), {})
    skipped = FIXTURE_SKIP_COMPILERS.get(fixture, set()) | on_arch.get(fixture, set())
    return leg.split()[0] in skipped


@dataclass
class Compiler:
    name: str
    cmd: list[str]
    # When True, the compiler invocation expects the output flag as
    # `-o <path>`; when False (MSVC), it expects `/Fe:<path>`.
    output_dash_o: bool = True
    # Extra flags appended after the source path.
    trailing: tuple[str, ...] = ()
    # The instruction-set level this leg pins, when it pins one.
    level: str = ""

    @property
    def flags(self) -> list[str]:
        """Every argument this leg passes for every fixture, past the
        binary. The per-fixture ones are in FIXTURE_FLAGS."""
        return [*self.cmd[1:], *self.trailing]


@dataclass
class Result:
    compiler: str
    fixture: str
    binary_bytes: int
    median_ms: float
    compile_ms: float
    # The spread of the runs the median took, and how many there were.
    spread: float = 0.0
    runs: int = 0


def host_arch(arch: str = "") -> str:
    """`arch`, or the host's architecture when empty, in the spelling
    BASELINE_LEVEL and ARCH_FIXTURE_SKIP_COMPILERS key on."""
    arch = arch or platform.machine()
    return ARCH_ALIAS.get(arch, arch)


def host_level(arch: str = "") -> str:
    """The instruction-set level badc assumes on this machine, or empty
    where it assumes none."""
    return BASELINE_LEVEL.get(host_arch(arch), "")


def accepts_flag(argv: list[str], flag: str) -> bool:
    """Whether the compiler `argv` compiles a trivial unit with `flag`."""
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "probe.c"
        src.write_text("int main(void) { return 0; }\n")
        obj = Path(tmp) / ("probe.obj" if WIN else "probe.o")
        try:
            r = subprocess.run([*argv, flag, "-c", str(src), "-o", str(obj)],
                               capture_output=True, text=True)
        except OSError:
            return False
        return r.returncode == 0


def reference_legs(name: str, argv: list[str], level: str,
                   trailing: tuple[str, ...] = ()) -> list[Compiler]:
    """The legs of one reference compiler: the two optimization levels
    the table has always carried, plus the baseline leg when the
    compiler takes the level's `-march`."""
    legs = [
        Compiler(f"{name} -O0", [*argv, "-O0"], trailing=trailing),
        Compiler(f"{name} -O2", [*argv, "-O2", "-DNDEBUG"], trailing=trailing),
    ]
    if not level:
        return legs
    march = f"-march={level}"
    if accepts_flag(argv, march):
        legs.append(Compiler(f"{name} -O2 {march}",
                             [*argv, "-O2", "-DNDEBUG", march],
                             trailing=trailing, level=level))
    else:
        print(f"info: {name} rejects {march}; skipping its baseline row",
              file=sys.stderr)
    return legs


def gcc_include_dir() -> str:
    """The directory of the headers gcc installs with itself (stddef.h,
    stdarg.h, stdatomic.h), as `gcc -print-file-name=include` names it;
    empty without a gcc that has one."""
    try:
        r = subprocess.run(["gcc", "-print-file-name=include"],
                           capture_output=True, text=True)
    except OSError:
        return ""
    path = r.stdout.strip()
    return path if r.returncode == 0 and Path(path).is_dir() else ""


def ccc_legs(exe: Path, gcc_include: str) -> list[Compiler]:
    """ccc's one leg. Every -O level runs the same pass pipeline; -O1 and up
    only predefine `__OPTIMIZE__`, which selects glibc's inline definitions
    of a few functions, and `-march` sets no x86-64 or AArch64 code
    generation option, so there is neither an -O0 leg nor a baseline leg.
    ccc ships no stddef.h or stdarg.h and looks for gcc's under a fixed list
    of Debian paths, so the host gcc's directory is searched after ccc's own
    headers and the C library's. It links with its own linker, which needs
    libm named."""
    return [Compiler("ccc -O2", [str(exe), "-O2", "-DNDEBUG",
                                 "-idirafter", gcc_include], trailing=("-lm",))]


def reference_programs(windows: bool) -> tuple[str, ...]:
    """The reference compilers probed on PATH. On Windows the reference is
    cl alone: a gcc there is MinGW's, with another C runtime than the one
    badc's binaries import, and machines differ in which of clang and gcc
    they put on PATH."""
    return () if windows else REFERENCE_CC


def msvc_accepts(argv: list[str], flag: str) -> bool:
    """Whether cl `argv` takes `flag`. cl ignores an option it does not
    know with warning D9002 and exits 0, `/WX` or not, so the warning is
    what decides."""
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "probe.c"
        src.write_text("int main(void) { return 0; }\n")
        try:
            r = subprocess.run([*argv, flag, "/c", str(src),
                                f"/Fo:{Path(tmp) / 'probe.obj'}"],
                               capture_output=True, text=True, errors="replace")
        except OSError:
            return False
        return r.returncode == 0 and "D9002" not in r.stdout + r.stderr


def msvc_legs(argv: list[str], level: str) -> list[Compiler]:
    """cl's legs: /Od and /O2, plus the baseline leg at the level's
    `/arch` when cl takes it. Every leg links the CRT as a DLL (/MD)."""
    base = [*argv, "/nologo", "/MD"]
    legs = [
        Compiler("cl /Od", [*base, "/Od"], output_dash_o=False),
        Compiler("cl /O2", [*base, "/O2", "/DNDEBUG"], output_dash_o=False),
    ]
    arch = MSVC_ARCH.get(level, "")
    if not arch:
        return legs
    if msvc_accepts(base, arch):
        legs.append(Compiler(f"cl /O2 {arch}", [*base, "/O2", "/DNDEBUG", arch],
                             output_dash_o=False, level=level))
    else:
        print(f"info: cl rejects {arch}; skipping its baseline row",
              file=sys.stderr)
    return legs


def probe_compilers() -> list[Compiler]:
    found: list[Compiler] = []

    badc_env = os.environ.get("BADC")
    if badc_env:
        badc = Path(badc_env)
    else:
        badc = REPO_ROOT / "target" / "release" / f"badc{EXE}"
    if badc.is_file():
        found.append(Compiler("badc", [str(badc)]))
        found.append(Compiler("badc -O", [str(badc), "-O", "-DNDEBUG"]))
    else:
        print(f"info: badc not at {badc}; skipping badc rows", file=sys.stderr)

    tcc_env = os.environ.get("TCC")
    if tcc_env:
        tcc = Path(tcc_env)
    else:
        tcc = PERF_DIR / "build" / f"tcc{EXE}"
        # Bootstrap the vendored tinycc on first run so the perf
        # table reports a single-pass non-optimizing baseline
        # without the caller having to remember to invoke
        # `build_tcc.sh`. The build script is a no-op when its
        # output already exists. It is a POSIX script: on Windows the
        # `bash` on PATH may be WSL's, which builds a Linux tcc.
        if not tcc.is_file() and not WIN:
            build_script = PERF_DIR / "build_tcc.sh"
            if build_script.is_file():
                print(
                    f"info: bootstrapping vendored tinycc via {build_script.name}",
                    file=sys.stderr,
                )
                subprocess.run(["bash", str(build_script)], check=False)
    if tcc.is_file():
        # tcc's macho build needs the macOS SDK include path; the Linux
        # build is happy with the bundled `-B` directory holding
        # tccdefs.h.
        # -B finds tccdefs.h; -L puts the build dir on the library path
        # so tcc resolves its own libtcc1.a there.
        tcc_cmd = [
            str(tcc),
            f"-B{tcc.parent}",
            f"-I{tcc.parent}/include",
            f"-L{tcc.parent}",
        ]
        if sys.platform == "darwin":
            sdk = subprocess.run(
                ["xcrun", "--show-sdk-path"],
                capture_output=True,
                text=True,
                check=False,
            )
            if sdk.returncode == 0 and sdk.stdout.strip():
                tcc_cmd += [f"-I{sdk.stdout.strip()}/usr/include"]
        # The FP fixtures call libm (fabs); on Linux libm is a separate
        # archive that must be named at link time. macOS folds it into
        # libSystem, which tcc links by default.
        tcc_trailing = ("-lm",) if sys.platform == "linux" else ()
        found.append(Compiler("tcc", tcc_cmd, trailing=tcc_trailing))
    else:
        print(f"info: tcc not at {tcc}; skipping tcc rows", file=sys.stderr)

    ccc_env = os.environ.get("CCC")
    ccc = Path(ccc_env) if ccc_env else build_ccc.binary_path()
    if ccc is not None and ccc.is_file():
        gcc_include = gcc_include_dir()
        if gcc_include:
            found += ccc_legs(ccc, gcc_include)
        else:
            print("info: no gcc header directory for ccc; skipping its rows",
                  file=sys.stderr)
    elif ccc is not None:
        print(f"info: ccc not at {ccc}; run build_ccc.py for its rows",
              file=sys.stderr)

    # The FP fixtures and quickjs call libm (pow / fmod / ldexp); on
    # Linux libm is a separate archive that must be named at link
    # time, the same reason tcc needs it above. macOS folds it into
    # libSystem. Without `-lm` the link of quickjs_bench fails.
    cc_trailing = ("-lm",) if sys.platform == "linux" else ()
    level = host_level()
    # `/usr/bin/gcc` on macOS is clang; without this its legs would
    # report one compiler's numbers twice, under two names.
    by_version: dict[str, str] = {}
    for prog in reference_programs(WIN):
        if not shutil.which(prog):
            continue
        version = program_version(prog)
        first = by_version.get(version)
        if version and first:
            print(f"info: {prog} reports the version of {first} "
                  f"({version}); skipping its rows", file=sys.stderr)
            continue
        by_version[version] = prog
        found += reference_legs(prog, [prog], level, cc_trailing)

    if WIN and shutil.which("cl"):
        found += msvc_legs(["cl"], level)

    return found


def compile_argv(c: Compiler, src: Path, out: Path) -> list[str]:
    """The command line that builds `src` into `out` with leg `c`."""
    extra = list(FIXTURE_FLAGS.get(src.name, []))
    if c.name.startswith("badc"):
        extra += BADC_FIXTURE_FLAGS.get(src.name, [])
    if c.output_dash_o:
        return [*c.cmd, *extra, "-o", str(out), str(src), *c.trailing]
    # cl writes the object into the working directory unless told where.
    obj = out.with_name(out.name + ".obj")
    return [*c.cmd, *extra, f"/Fe:{out}", f"/Fo:{obj}", str(src), *c.trailing]


def failure_text(r: subprocess.CompletedProcess) -> str:
    """What a failed compiler said: cl prints its diagnostics on stdout
    and leaves stderr empty, the others the reverse."""
    return "\n".join(t.strip() for t in (r.stderr, r.stdout) if t and t.strip())


def compile_one(c: Compiler, src: Path, out: Path) -> float | None:
    """Compile `src` with `c`, returning the wall-clock in milliseconds, or
    `None` when the compiler failed or produced nothing."""
    argv = compile_argv(c, src, out)
    t0 = time.monotonic()
    r = subprocess.run(argv, capture_output=True, text=True, errors="replace")
    compile_ms = (time.monotonic() - t0) * 1000.0
    if r.returncode != 0:
        print(
            f"compile fail: {c.name} {src.name} -> exit {r.returncode}",
            file=sys.stderr,
        )
        said = failure_text(r)
        if said:
            print(said, file=sys.stderr)
        return None
    if not out.is_file() or out.stat().st_size == 0:
        print(
            f"compile fail: {c.name} {src.name} -> empty output {out}",
            file=sys.stderr,
        )
        return None
    # The vendored tcc emits unsigned Mach-O. Apple Silicon requires an
    # ad-hoc signature to run it. Keep signing outside the compiler timer.
    if c.name == "tcc" and sys.platform == "darwin" and host_arch() == "aarch64":
        if subprocess.run(["codesign", "-f", "-s", "-", str(out)]).returncode:
            return None
    return compile_ms


CPU_ROOT = Path("/sys/devices/system/cpu")


def fastest_cpus(cpu_root: Path = CPU_ROOT) -> list[int]:
    """The Linux CPUs of the highest `cpu_capacity` when the machine has
    cores of more than one capacity, else none. A run the scheduler places
    on such a machine lands on either kind, so one binary's runs would
    spread over unlike cores."""
    caps: dict[int, int] = {}
    for d in cpu_root.glob("cpu[0-9]*"):
        try:
            caps[int(d.name[3:])] = int((d / "cpu_capacity").read_text())
        except (OSError, ValueError):
            continue
    if len(set(caps.values())) < 2:
        return []
    top = max(caps.values())
    return sorted(c for c, v in caps.items() if v == top)


def governor(cpu: int, cpu_root: Path = CPU_ROOT) -> str:
    """The frequency governor Linux CPU `cpu` runs, or empty without one."""
    try:
        return (cpu_root / f"cpu{cpu}" / "cpufreq" / "scaling_governor").read_text().strip()
    except OSError:
        return ""


def clock_cpu(pin: int | None, cpu_root: Path = CPU_ROOT) -> int | None:
    """The CPU the runs go to: `pin`, else on Linux, where a ramping
    governor clocks the CPUs, the last one this process may run on, so that
    its clock can be held, and on Windows the last one, so that a run stays
    on one core; none where the runs need not stay on one CPU."""
    if pin is None and os.name == "nt":
        mask = windows_affinity()
        return mask.bit_length() - 1 if mask else None
    if pin is not None or not sys.platform.startswith("linux"):
        return pin
    cpu = max(os.sched_getaffinity(0))
    return cpu if governor(cpu, cpu_root) in RAMPING_GOVERNORS else None


def hold_clock(cpu: int | None, cpu_root: Path = CPU_ROOT
               ) -> tuple[str, subprocess.Popen | None, str]:
    """Keep CPU `cpu` at speed through the runs where its governor ramps the
    clock with load, which splits a short run's time by how far the clock
    had ramped. The performance governor holds it where the setting is
    writable; otherwise an idle-class busy loop on `cpu`, which every run
    preempts. Returns what holds the clock, or why nothing does, the busy
    loop, and the governor to restore."""
    if cpu is None:
        return ("not held: the runs are not pinned to a CPU whose governor "
                "this host exposes", None, "")
    if os.name == "nt":
        return (f"CPU {cpu} runs each binary at high priority; not held: "
                "Windows exposes no governor", None, "")
    gov = governor(cpu, cpu_root)
    if gov not in RAMPING_GOVERNORS:
        return (f"CPU {cpu} runs {f'the {gov} governor' if gov else 'without a governor'}, "
                "left as it is", None, "")
    path = cpu_root / f"cpu{cpu}" / "cpufreq" / "scaling_governor"
    try:
        path.write_text("performance")
        return f"CPU {cpu} set to the performance governor for the runs", None, gov
    except OSError:
        pass

    def idle() -> None:
        os.sched_setaffinity(0, {cpu})
        os.sched_setscheduler(0, os.SCHED_IDLE, os.sched_param(0))
    try:
        spinner = subprocess.Popen([sys.executable, "-c", "while True: pass"],
                                   preexec_fn=idle)
    except (OSError, subprocess.SubprocessError) as e:
        return f"not held: CPU {cpu} runs the {gov} governor ({e})", None, ""
    time.sleep(0.5)
    if spinner.poll() is not None:
        return f"not held: CPU {cpu} runs the {gov} governor", None, ""
    return f"CPU {cpu} held by an idle-class busy loop ({gov} governor)", spinner, ""


def release_clock(cpu: int | None, spinner: subprocess.Popen | None, gov: str,
                  cpu_root: Path = CPU_ROOT) -> None:
    """Stop the busy loop `hold_clock` started and restore the governor it set."""
    if spinner is not None:
        spinner.kill()
        spinner.wait()
    if gov and cpu is not None:
        (cpu_root / f"cpu{cpu}" / "cpufreq" / "scaling_governor").write_text(gov)


def spread(times: list[float]) -> float:
    """The largest of `times` over the smallest, less one."""
    return max(times) / min(times) - 1 if times and min(times) > 0 else 0.0


def windows_affinity(mask: int = 0) -> int:
    """This process's CPU mask on Windows, set to `mask` first when it is
    not zero. A process the harness starts inherits the mask it holds."""
    import ctypes
    from ctypes import wintypes
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.GetCurrentProcess.restype = wintypes.HANDLE
    size_p = ctypes.POINTER(ctypes.c_size_t)
    k32.GetProcessAffinityMask.argtypes = [wintypes.HANDLE, size_p, size_p]
    k32.SetProcessAffinityMask.argtypes = [wintypes.HANDLE, ctypes.c_size_t]
    me = k32.GetCurrentProcess()
    if mask:
        k32.SetProcessAffinityMask(me, ctypes.c_size_t(mask))
    own, system = ctypes.c_size_t(), ctypes.c_size_t()
    if not k32.GetProcessAffinityMask(me, ctypes.byref(own), ctypes.byref(system)):
        return 0
    return own.value


def run_pinned(argv: list[str], pin: int | None) -> subprocess.CompletedProcess:
    """Run `argv` on CPU `pin` when set: on Linux by its own affinity, on
    Windows by the harness's, which it inherits, at high priority."""
    if pin is None:
        return subprocess.run(argv, capture_output=True, text=True, errors="replace")
    if os.name != "nt":
        return subprocess.run(argv, capture_output=True, text=True, errors="replace",
                              preexec_fn=lambda: os.sched_setaffinity(0, {pin}))
    held = windows_affinity()
    windows_affinity(1 << pin)
    try:
        return subprocess.run(argv, capture_output=True, text=True, errors="replace",
                              creationflags=subprocess.HIGH_PRIORITY_CLASS)
    finally:
        windows_affinity(held)


def run_one(out: Path, pin: int | None = None) -> tuple[float, float, int] | None:
    """The median of the binary's timed runs, each on CPU `pin` when set,
    their spread and their count: RUNS_PER_FIXTURE runs, and more up to
    MAX_RUNS while they spread past SPREAD_TOLERANCE."""
    times: list[float] = []
    while len(times) < RUNS_PER_FIXTURE or (
            spread(times) > SPREAD_TOLERANCE and len(times) < MAX_RUNS):
        r = run_pinned([str(out)], pin)
        if r.returncode != 0:
            print(
                f"run fail: {out.name} -> exit {r.returncode}",
                file=sys.stderr,
            )
            if r.stderr:
                print(r.stderr, file=sys.stderr)
            return None
        m = TIMING_LINE_RE.search(r.stdout)
        if not m:
            print(f"run: no timing line in output of {out.name}", file=sys.stderr)
            print(r.stdout, file=sys.stderr)
            return None
        # A fixture whose work the compiler did while translating it times
        # nothing; its zero is no measurement of the code it emitted.
        if float(m.group(1)) <= 0.0:
            print(f"run: {out.name} timed 0 ms: the work ran at compile time",
                  file=sys.stderr)
            print(r.stdout, file=sys.stderr)
            return None
        times.append(float(m.group(1)))
    return statistics.median(times), spread(times), len(times)


def kept_ms(ms: float) -> float:
    """The time with two decimals, or three digits if it is less than a millisecond."""
    return round(ms, 2) if ms >= 1 else float(f"{ms:.3g}")


def spread_summary(results: list[Result]) -> str:
    """How far the runs behind the table's medians spread: the median and
    the largest spread, and the rows still past SPREAD_TOLERANCE after
    MAX_RUNS runs."""
    if not results:
        return ""
    worst = max(results, key=lambda r: r.spread)
    wide = [r for r in results if r.spread > SPREAD_TOLERANCE]
    lines = [f"\nRun spread (largest time over smallest, less one): median "
             f"{statistics.median(r.spread for r in results):.1%}, largest "
             f"{worst.spread:.1%} ({worst.fixture}, {worst.compiler}); "
             f"{len(wide)} of {len(results)} rows above {SPREAD_TOLERANCE:.0%} "
             f"after up to {MAX_RUNS} runs."]
    lines += [f"- {r.fixture}, {r.compiler}: {r.spread:.1%} over {r.runs} runs"
              for r in sorted(wide, key=lambda r: -r.spread)]
    return "\n".join(lines)


def render_table(fixtures: list[str], results: list[Result],
                 order: list[str]) -> str:
    """The table, one section per fixture, its rows in the order the
    legs were probed: badc first, then tcc, then each reference compiler
    at its levels."""
    by_fix: dict[str, dict[str, Result]] = {}
    for r in results:
        by_fix.setdefault(r.fixture, {})[r.compiler] = r
    measured = {r.compiler for r in results}
    compilers = [c for c in order if c in measured]
    compilers += sorted(measured - set(compilers))

    out: list[str] = []
    for fix in fixtures:
        rows = by_fix.get(fix, {})
        if not rows:
            continue
        out.append(f"### {fix}")
        out.append("")
        out.append("| compiler | median (ms) | binary (bytes) | vs badc -O |")
        out.append("| --- | ---: | ---: | ---: |")
        baseline = rows.get("badc -O")
        for c in compilers:
            r = rows.get(c)
            if r is None:
                continue
            ratio = "-"
            if baseline is not None and baseline.median_ms > 0:
                ratio = f"{r.median_ms / baseline.median_ms:,.2f}x"
            shown = f"{r.median_ms:.1f}" if r.median_ms >= 1 else f"{kept_ms(r.median_ms):f}"
            out.append(
                f"| {r.compiler} | {shown} | {r.binary_bytes:,} | {ratio} |"
            )
        out.append("")
    return "\n".join(out)


def cpu_model() -> str:
    """The machine's processor, as the host reports it; empty when it does
    not say. The figures are comparable within one run only, so the page
    that publishes them names the machine each run landed on."""
    try:
        if WIN:
            import winreg

            key = winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE,
                                 r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
            return str(winreg.QueryValueEx(key, "ProcessorNameString")[0]).strip()
        if sys.platform == "darwin":
            out = subprocess.run(["sysctl", "-n", "machdep.cpu.brand_string"],
                                 capture_output=True, text=True)
            return out.stdout.strip()
        if sys.platform.startswith("linux"):
            for line in Path("/proc/cpuinfo").read_text().splitlines():
                for key in ("model name", "Model"):
                    if line.startswith(key):
                        return line.split(":", 1)[1].strip()
            # AArch64 kernels print the implementer and part numbers instead
            # of a name; lscpu carries the table that decodes them.
            out = subprocess.run(["lscpu"], capture_output=True, text=True)
            for line in out.stdout.splitlines():
                if line.startswith("Model name:"):
                    return line.split(":", 1)[1].strip()
    except OSError:
        pass
    return ""


IMAGE_DATA = Path("/imagegeneration/imagedata.json")
OS_RELEASE = Path("/etc/os-release")


def runner_image(image_data: Path = IMAGE_DATA,
                 os_release: Path = OS_RELEASE) -> str:
    """The image the machine booted, as it names itself. A GitHub runner
    publishes its image data where the job log's `Image:` line comes from;
    any other Linux host names its own release. Empty when neither says."""
    try:
        data = json.loads(image_data.read_text())
        for entry in data if isinstance(data, list) else []:
            for line in str(entry.get("detail", "")).splitlines():
                if line.startswith("Image:"):
                    return line.split(":", 1)[1].strip()
    except (OSError, ValueError, AttributeError):
        pass
    try:
        fields = dict(line.split("=", 1) for line
                      in os_release.read_text().splitlines() if "=" in line)
    except OSError:
        return ""
    name = fields.get("ID", "").strip('"')
    version = fields.get("VERSION_ID", "").strip('"')
    return f"{name}-{version}" if name and version else ""


def version_line(stdout: str, stderr: str, dash_version: bool) -> str:
    """The first line of a compiler's version output. Asked for nothing,
    MSVC prints its banner on stderr and its usage on stdout."""
    text = (stdout or stderr) if dash_version else (stderr or stdout)
    lines = text.strip().splitlines()
    return lines[0] if lines else ""


def program_version(prog: str, dash_version: bool = True) -> str:
    """A compiler's own version line. MSVC rejects `--version`."""
    argv = [prog, "--version"] if dash_version else [prog]
    try:
        r = subprocess.run(argv, capture_output=True, text=True, errors="replace")
    except OSError:
        return ""
    return version_line(r.stdout, r.stderr, dash_version)


def compiler_version(c: Compiler) -> str:
    return program_version(c.cmd[0], c.output_dash_o)


def named_compiler(c: Compiler) -> dict:
    """The leg as schema 3 states it: the name the results key on, the
    compiler's own version line, the flags it was given, and the
    instruction-set level it pins where it pins one."""
    doc = {"name": c.name}
    version = compiler_version(c)
    if version:
        doc["version"] = version
    doc["flags"] = c.flags
    if c.level:
        doc["level"] = c.level
    return doc


def write_json(path: Path, compilers: list[Compiler], fixtures: list[str],
               results: list[Result], pin: int | None = None,
               clock: str = "") -> None:
    """The run as data, for the page that charts it: what ran where, and one
    record per (fixture, compiler) with the three measurements.

    This is the part of the schema-3 record the harness knows. The commit,
    the CI runner label and the runner image are the publisher's to add, and
    `scripts/perf_publish.py` stamps them; a field the host does not report is
    left out rather than written empty."""
    machine = {
        "system": platform.system(),
        "release": platform.release(),
        "arch": platform.machine(),
        "cpu": cpu_model(),
        "image": runner_image(),
        # The CI step overrides this with the runner's label.
        "runner": "local",
        "pinned_cpu": pin,
        "clock": clock,
    }
    doc = {
        "schema": SCHEMA,
        "taken": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "machine": {k: v for k, v in machine.items() if v not in (None, "")},
        "runs_per_fixture": RUNS_PER_FIXTURE,
        "compilers": [named_compiler(c) for c in compilers],
        "fixtures": fixtures,
        "results": [
            {
                "fixture": r.fixture,
                "compiler": r.compiler,
                "run_ms": kept_ms(r.median_ms),
                "compile_ms": round(r.compile_ms, 1),
                "binary_bytes": r.binary_bytes,
            } | ({"run_spread": round(r.spread, 4), "runs": r.runs} if r.runs else {})
            for r in results
        ],
    }
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(doc, indent=1) + "\n")


# A compiler for the self-test: it answers `-c` and rejects one -march,
# which is what a leg the host cannot pin has to look like.
FAKE_CC = """import sys
flags = sys.argv[1:]
if "-march=x86-64-v3" in flags:
    sys.stderr.write("fakecc: unsupported argument 'x86-64-v3'\\n")
    sys.exit(1)
out = flags[flags.index("-o") + 1] if "-o" in flags else "a.out"
open(out, "w").write("")
"""

# A cl for the self-test: like cl, it ignores an `/arch` it does not know
# with warning D9002 and still exits 0.
FAKE_CL = """import sys
for flag in sys.argv[1:]:
    if flag.startswith("/arch:") and flag != "/arch:AVX2":
        sys.stderr.write("cl : Command line warning D9002 : ignoring unknown "
                         f"option '{flag}'\\n")
"""


def self_test() -> int:
    """The parts of the record that do not need a compiler: where the image
    name comes from, how a leg is named and stated, and the shape `--json`
    writes."""
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        cc = d / "fakecc.py"
        cc.write_text(FAKE_CC)
        argv = [sys.executable, str(cc)]
        assert accepts_flag(argv, "-march=armv8.4-a")
        assert not accepts_flag(argv, "-march=x86-64-v3")
        assert not accepts_flag([str(d / "absent")], "-march=armv8.4-a")
        # The level the compiler takes gets a third leg; the one it
        # rejects leaves the other two standing.
        legs = reference_legs("fakecc", argv, "armv8.4-a", ("-lm",))
        assert [c.name for c in legs] == [
            "fakecc -O0", "fakecc -O2",
            "fakecc -O2 -march=armv8.4-a"], [c.name for c in legs]
        assert legs[2].flags == [str(cc), "-O2", "-DNDEBUG",
                                 "-march=armv8.4-a", "-lm"], legs[2].flags
        assert legs[2].level == "armv8.4-a" and legs[1].level == ""
        rejected = reference_legs("fakecc", argv, "x86-64-v3")
        assert [c.name for c in rejected] == ["fakecc -O0", "fakecc -O2"], \
            [c.name for c in rejected]
        # An architecture badc states no level for asks for no -march.
        assert [c.name for c in reference_legs("fakecc", argv, "")] == \
            ["fakecc -O0", "fakecc -O2"]
        assert host_level("arm64") == "armv8.4-a"
        assert host_level("ARM64") == "armv8.4-a"
        assert host_level("AMD64") == "x86-64-v3"
        assert host_level("riscv64") == ""

        # cl's legs link the CRT as a DLL, and the baseline leg stands
        # only where cl takes the level's /arch; a D9002 is a refusal.
        fake_cl = d / "fakecl.py"
        fake_cl.write_text(FAKE_CL)
        cl = [sys.executable, str(fake_cl)]
        assert msvc_accepts(cl, "/arch:AVX2")
        assert not msvc_accepts(cl, "/arch:armv8.4")
        x64 = msvc_legs(cl, "x86-64-v3")
        assert [c.name for c in x64] == [
            "cl /Od", "cl /O2", "cl /O2 /arch:AVX2"], [c.name for c in x64]
        assert all("/MD" in c.flags and not c.output_dash_o for c in x64)
        assert x64[2].level == "x86-64-v3" and x64[1].level == ""
        assert [c.name for c in msvc_legs(cl, "armv8.4-a")] == ["cl /Od", "cl /O2"]
        # Windows measures against cl alone.
        assert reference_programs(True) == () and reference_programs(False) == REFERENCE_CC
        assert [c.name for c in msvc_legs(cl, "")] == ["cl /Od", "cl /O2"]

        # ccc is one leg, at -O2 with NDEBUG, given gcc's header directory.
        inc = "/usr/lib/gcc/aarch64-linux-gnu/13/include"
        ccc = ccc_legs(d / "ccc-arm", inc)
        assert [c.name for c in ccc] == ["ccc -O2"], [c.name for c in ccc]
        assert ccc[0].flags == ["-O2", "-DNDEBUG", "-idirafter", inc, "-lm"], \
            ccc[0].flags
        assert ccc[0].level == "" and ccc[0].output_dash_o
        # It takes the fixture's flags and none of badc's own.
        argv = compile_argv(ccc[0], d / "sqlite.c", d / "sqlite")
        assert "-DSQLITE_OMIT_SEH" in argv and "msvc_compat.h" not in argv, argv
        # ccc chooses its target by its file name, so the binary keeps the
        # name that targets the host, under the pin it was built from.
        on_x64 = build_ccc.binary_path("x86_64", "linux")
        assert on_x64 is not None and on_x64.name == "ccc", on_x64
        assert on_x64.parent.parent.name == f"ccc-{build_ccc.UPSTREAM_SHA[:8]}", on_x64
        assert build_ccc.binary_path("aarch64", "linux").name == "ccc-arm"
        # It emits Linux ELF only.
        assert build_ccc.binary_path("arm64", "darwin") is None
        assert build_ccc.binary_path("AMD64", "win32") is None
        assert build_ccc.binary_path("riscv64", "linux") is None

        # The unpacked ccc crate must build outside badc's workspace. Probe
        # Cargo's discovery in the build directory without fetching ccc.
        if shutil.which("cargo"):
            build_ccc.BUILD_DIR.mkdir(exist_ok=True)
            with tempfile.TemporaryDirectory(dir=build_ccc.BUILD_DIR) as tmp:
                src = Path(tmp)
                (src / "Cargo.toml").write_text(
                    '[package]\nname = "ccc-probe"\nversion = "0.0.0"\nedition = "2021"\n'
                )
                (src / "src").mkdir()
                (src / "src/lib.rs").touch()
                metadata = subprocess.check_output(
                    ["cargo", "metadata", "--offline", "--no-deps", "--format-version=1"],
                    cwd=src,
                )
                assert Path(json.loads(metadata)["workspace_root"]).samefile(src)

        # cl names the object as well as the executable, beside it; the
        # other legs take -o.
        src, exe = d / "fib.c", d / "bins" / "fib-cl__O2.exe"
        argv = compile_argv(x64[1], src, exe)
        assert f"/Fe:{exe}" in argv and f"/Fo:{exe}.obj" in argv, argv
        assert compile_argv(legs[0], src, d / "fib")[-4:] == [
            "-o", str(d / "fib"), str(src), "-lm"], compile_argv(legs[0], src, d / "fib")
        # quickjs sits out every cl and tcc leg; nothing else does.
        assert skips("quickjs_bench.c", "cl /O2 /arch:AVX2")
        assert skips("quickjs_bench.c", "tcc")
        assert not skips("quickjs_bench.c", "clang -O2")
        assert not skips("quickjs_bench.c", "badc -O")
        assert not skips("fib.c", "cl /O2")
        # The x86-64 vector kernels sit out tcc and ccc on x86-64 hosts
        # only; elsewhere they are portable C.
        assert skips("blake2b.c", "ccc -O2", "x86_64")
        assert skips("adler32.c", "tcc", "AMD64")
        assert not skips("blake2b.c", "badc -O", "x86_64")
        assert not skips("crc32.c", "ccc -O2", "aarch64")
        assert not skips("adler32.c", "tcc", "arm64")
        assert skips("quickjs_bench.c", "tcc", "aarch64")
        # A failure reports what the compiler said on either stream.
        said = failure_text(subprocess.CompletedProcess(
            ["cl"], 2, stdout="bad.c\nbad.c(1): error C2065: 'x': undeclared\n",
            stderr=""))
        assert "error C2065" in said, said
        assert failure_text(subprocess.CompletedProcess(
            ["cc"], 1, stdout="", stderr="bad.c:1: error: x\n")) == "bad.c:1: error: x"
        # cl's version is its banner, not the usage it prints beside it.
        banner = "Microsoft (R) C/C++ Optimizing Compiler Version 19.44.35223 for x64"
        assert version_line("usage: cl [ option... ] filename...\n",
                            f"{banner}\nCopyright (C) Microsoft Corporation.\n",
                            False) == banner
        assert version_line("clang version 22.1.8\n", "", True) == "clang version 22.1.8"

        # A leg states the flags it was given, whatever the compiler's
        # spelling of them, and its level only when it pins one. The
        # binaries here do not exist: a leg is stated without running one.
        msvc = Compiler("cl /O2", [str(d / "cl"), "/nologo", "/O2", "/DNDEBUG"],
                        output_dash_o=False)
        assert named_compiler(msvc)["flags"] == ["/nologo", "/O2", "/DNDEBUG"]
        assert "level" not in named_compiler(msvc)
        assert "version" not in named_compiler(msvc)
        assert named_compiler(Compiler("badc", [str(d / "badc")]))["flags"] == []
        # Two legs of one compiler are two entries, distinguished by name.
        assert len({named_compiler(c)["name"] for c in legs}) == 3
        assert SLUG_OK.sub("_", "gcc -O2 -march=x86-64-v3") == \
            "gcc_-O2_-march_x86-64-v3"
        assert SLUG_OK.sub("_", "cl /O2") == "cl__O2"

    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        (d / "imagedata.json").write_text(json.dumps([
            {"group": "Operating System", "detail": "Ubuntu\n24.04.3\nLTS"},
            {"group": "Runner Image",
             "detail": "Image: ubuntu-24.04-arm\nVersion: 20260907.300.1\n"},
        ]))
        (d / "os-release").write_text(
            'PRETTY_NAME="Ubuntu 24.04.3 LTS"\nID=ubuntu\n'
            'VERSION_ID="24.04"\n')
        assert runner_image(d / "imagedata.json",
                            d / "os-release") == "ubuntu-24.04-arm"
        # Without the runner's image data the host names its own release.
        assert runner_image(d / "absent.json",
                            d / "os-release") == "ubuntu-24.04"
        assert runner_image(d / "absent.json", d / "absent") == ""
        (d / "empty.json").write_text("[]")
        assert runner_image(d / "empty.json", d / "absent") == ""

        out = d / "perf.json"
        legs = [Compiler("badc -O", [str(d / "badc"), "-O"]),
                Compiler("gcc -O2 -march=x86-64-v3",
                         [str(d / "gcc"), "-O2", "-DNDEBUG",
                          "-march=x86-64-v3"], level="x86-64-v3")]
        write_json(out, legs, ["fib.c"],
                   [Result(compiler="badc -O", fixture="fib.c",
                           binary_bytes=18224, median_ms=103.04,
                           compile_ms=32.21)])
        doc = json.loads(out.read_text())
        assert doc["schema"] == 3, doc["schema"]
        assert doc["machine"]["runner"] == "local", doc["machine"]
        assert "" not in doc["machine"].values(), doc["machine"]
        assert doc["results"] == [
            {"fixture": "fib.c", "compiler": "badc -O", "run_ms": 103.04,
             "compile_ms": 32.2, "binary_bytes": 18224}], doc["results"]
        # The record lists the legs that ran, whatever set that is, and a
        # result keys the name of one of them.
        assert [c["name"] for c in doc["compilers"]] == \
            ["badc -O", "gcc -O2 -march=x86-64-v3"], doc["compilers"]
        assert doc["compilers"][0]["flags"] == ["-O"], doc["compilers"][0]
        assert doc["compilers"][1]["level"] == "x86-64-v3"
        assert doc["results"][0]["compiler"] == doc["compilers"][0]["name"]

        # The table reads in probe order and keeps a leg the order does
        # not name.
        rows = render_table(["fib.c"], [
            Result(compiler=n, fixture="fib.c", binary_bytes=1,
                   median_ms=m, compile_ms=1.0)
            for n, m in (("badc -O", 100.0), ("gcc -O2", 50.0),
                         ("tcc", 400.0))],
            ["badc -O", "tcc", "gcc -O2"])
        assert [line.split("|")[1].strip() for line in rows.splitlines()
                if line.startswith("| ") and "---" not in line][1:] == \
            ["badc -O", "tcc", "gcc -O2"], rows
        assert "| 0.50x |" in rows, rows
        # A time below the table's decimals keeps its digits.
        assert [kept_ms(ms) for ms in (103.044, 1.5, 0.0004567)] == [103.04, 1.5, 0.000457]
        rows = render_table(["fib.c"], [
            Result(compiler=n, fixture="fib.c", binary_bytes=1, median_ms=m, compile_ms=1.0)
            for n, m in (("badc -O", 0.0005), ("gcc -O2", 100.0))], ["badc -O", "gcc -O2"])
        assert "| badc -O | 0.000500 |" in rows and "| 200,000.00x |" in rows, rows

        # Runs go to the cores of the highest capacity only where the
        # capacities differ.
        cpus = d / "cpu"
        for c, cap in enumerate((571, 571, 1024, 1024)):
            (cpus / f"cpu{c}").mkdir(parents=True)
            (cpus / f"cpu{c}" / "cpu_capacity").write_text(f"{cap}\n")
        (cpus / "cpufreq").mkdir()
        assert fastest_cpus(cpus) == [2, 3], fastest_cpus(cpus)
        (cpus / "cpu0" / "cpu_capacity").write_text("1024\n")
        (cpus / "cpu1" / "cpu_capacity").write_text("1024\n")
        assert fastest_cpus(cpus) == []
        assert fastest_cpus(d / "absent") == []

        # A CPU without a governor or on the performance one needs no hold;
        # a writable governor is set to performance and restored.
        assert "without a governor" in hold_clock(1, cpus)[0]
        assert clock_cpu(3, cpus) == 3
        gov = cpus / "cpu2" / "cpufreq" / "scaling_governor"
        gov.parent.mkdir()
        gov.write_text("performance\n")
        assert hold_clock(2, cpus) == ("CPU 2 runs the performance governor, left as it is",
                                       None, "")
        gov.write_text("schedutil\n")
        note, spinner, restore = hold_clock(2, cpus)
        assert (spinner, restore, governor(2, cpus)) == (None, "schedutil", "performance"), note
        release_clock(2, spinner, restore, cpus)
        assert governor(2, cpus) == "schedutil"
        assert hold_clock(None, cpus)[0].startswith("not held")
        assert abs(spread([100.0, 103.0, 110.0]) - 0.1) < 1e-12
        write_json(out, legs, ["fib.c"],
                   [Result(compiler="badc -O", fixture="fib.c", binary_bytes=1,
                           median_ms=1.0, compile_ms=1.0, spread=0.0123, runs=4)],
                   clock="CPU 2 runs the performance governor")
        doc = json.loads(out.read_text())
        assert doc["results"][0]["run_spread"] == 0.0123, doc["results"]
        assert doc["results"][0]["runs"] == 4, doc["results"]
        assert doc["machine"]["clock"].startswith("CPU 2"), doc["machine"]
        # A run that timed nothing is no measurement; one that timed its
        # work is.
        if os.name != "nt":
            for ms, kept in (("0.00", False), ("12.50", True)):
                prog = d / f"timed-{ms}"
                prog.write_text(f"#!/bin/sh\necho 'fib(38) = 1 in {ms} ms'\n")
                prog.chmod(0o755)
                got = run_one(prog)
                assert (got is not None) == kept, (ms, got)
                assert not kept or got[0] == float(ms), got
    print("[perf run] self-test OK")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--json", type=Path, metavar="PATH",
                    help="also write the run as JSON, for the performance page")
    ap.add_argument("--only", metavar="A.c,B.c",
                    help="run these fixtures instead of the whole set")
    ap.add_argument("--self-test", action="store_true",
                    help="check the record shape; compile nothing")
    args = ap.parse_args()
    if args.self_test:
        return self_test()

    compilers = probe_compilers()
    if not compilers:
        print("error: no compilers found", file=sys.stderr)
        return 1
    fastest = fastest_cpus() if sys.platform.startswith("linux") else []
    pin = clock_cpu(fastest[0] if fastest else None)

    fixtures = [
        "fib.c",
        "qsort.c",
        "sieve.c",
        # Digit loop over a counted range: division and modulo by a
        # constant, a table load, and an early-exit compare.
        "munchausen.c",
        # Interprocedural specialization: const-aggregate CTFE, KnownBits
        # and Range pruning across two call sites, and a live stream loop.
        "packet_filter.c",
        # Floating point: register-held doubles with square roots and
        # divisions, a small helper to inline, an early-exit loop, and a
        # serial multiply-add chain beside its tree-shaped split.
        "nbody.c",
        "spectral_norm.c",
        "mandelbrot.c",
        "horner.c",
        # Independent double-precision updates. The element index advances
        # while a separate trip count decreases, as in Fortran DO loops.
        "stencil.c",
        "dgemm.c",
        "rk_implicit.c",
        "h2o_rhf.c",
        "h2o_vib.c",
        # Integer search: permutation flips, bitmask backtracking, a
        # constraint solver over small arrays; allocation-bound tree walks.
        "fannkuch.c",
        "nqueens.c",
        "sudoku.c",
        "binary_trees.c",
        "crypto.c",
        # Vector kernels: AVX2 and PCLMULQDQ intrinsics on x86-64, the
        # portable loops elsewhere.
        "blake2b.c",
        "adler32.c",
        "crc32.c",
        "compress.c",
        "stb.c",
        "sqlite.c",
        # Multi-phase workload (bulk insert, aggregation, sort, index,
        # join, subquery, update / delete; 100k + 50k rows).
        "sqlite_bench.c",
        "quickjs_bench.c",
    ]
    if args.only:
        want = [f.strip() for f in args.only.split(",") if f.strip()]
        missing = [f for f in want if f not in fixtures]
        if missing:
            print(f"error: unknown fixture(s): {', '.join(missing)}", file=sys.stderr)
            return 1
        fixtures = want
    results: list[Result] = []
    any_fail = False

    out_dir = PERF_DIR / "build" / "bins"
    out_dir.mkdir(parents=True, exist_ok=True)

    # Each leg's first compile loads the compiler cold -- on Windows the
    # process start and the scan of a new executable alone take hundreds of
    # milliseconds -- so one untimed compile per leg goes first, and every
    # timed one is a warm compile.
    for c in compilers:
        warm = PERF_DIR / fixtures[0]
        if warm.is_file():
            compile_one(c, warm, out_dir / f"warm-{SLUG_OK.sub('_', c.name)}{EXE}")

    clock, spinner, restore = hold_clock(pin)
    try:
        for fix in fixtures:
            src = PERF_DIR / fix
            if not src.is_file():
                print(f"missing fixture: {src}", file=sys.stderr)
                any_fail = True
                continue
            for c in compilers:
                if skips(fix, c.name):
                    continue
                out = out_dir / f"{src.stem}-{SLUG_OK.sub('_', c.name)}{EXE}"
                compile_ms = compile_one(c, src, out)
                if compile_ms is None:
                    any_fail = True
                    continue
                t = run_one(out, pin)
                if t is None:
                    any_fail = True
                    continue
                results.append(
                    Result(
                        compiler=c.name,
                        fixture=fix,
                        binary_bytes=out.stat().st_size,
                        median_ms=t[0],
                        compile_ms=compile_ms,
                        spread=t[1],
                        runs=t[2],
                    )
                )
    finally:
        release_clock(pin, spinner, restore)

    print("## perf comparison")
    print()
    if pin is not None:
        why = "a core of the highest capacity" if fastest else "the CPU whose clock is held"
        print(f"Runs pinned to CPU {pin}, {why}.")
    print(f"Clock: {clock}.")
    print()
    print(render_table(fixtures, results, [c.name for c in compilers]))
    print(spread_summary(results))
    if args.json:
        write_json(args.json, compilers, fixtures, results, pin, clock)
        print(f"\nwrote {args.json}")
    return 1 if any_fail else 0


if __name__ == "__main__":
    sys.exit(main())
