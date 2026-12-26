#!/usr/bin/env python3
"""Compile-throughput counters over a fixed corpus of translation units.

Absolute compile seconds are not comparable between runs: the hosted
runner class changes underneath them, and the reference compiler on the
same corpus has moved by a factor of six across a fortnight of CI. What
is comparable is a ratio taken *within one run on one machine*, where
the machine cancels. This reports four over the whole corpus and five
over generated inputs:

  * `-O0 / -O` -- the cost of the unoptimised build over the optimized
    one. `-O` runs the optimization passes on top of the same front end,
    so it costs more; a build that is cheaper with them is paying for
    the volume of unoptimised code somewhere in the back end.
  * `slowest / next` -- the slowest unit's cost over the next slowest
    one's at `-O0`. A pass whose cost is super-linear in the size of one
    function moves this and leaves the aggregate nearly where it was:
    the regression this counter was written for multiplied a single unit
    by 7.4x while the corpus mean moved 2.2x. Both terms are large units
    doing real back-end work, so the per-invocation front-end floor --
    which is a property of the host, not of the compiler -- cancels out
    of them rather than setting the scale as it would against a median.
  * `slowest / next` at `-O` -- the same ratio over the optimized
    times. The `-O0` one cannot see a pass that only `-O` runs, and a
    slower `-O` lowers `-O0 / -O`, which fails only when it rises.
  * `2N / N functions` -- the cost of compiling with `-g` and linking a
    unit of 2N one-line functions over that of one of N. The corpus
    cannot show a cost that grows with the square of the number of
    functions, as its largest unit holds two thousand: a search of the
    whole symbol table per function took a unit of 40,000 from 0.7 s to
    18 s and left every corpus counter where it was.
  * `rounds / allocation` -- the register allocator's scratch rounds per
    allocation over the corpus at `-O` for linux-x64, which
    `BADC_ALLOC_STATS` reports. An x86-64 allocation colors again while a
    site is left without its two scratch registers; a count, it is the
    same on every host, and it sees an allocator that reruns on a crowded
    function, which the times do not. The separate coloring count
    includes density trials and retries within a scratch round.
  * `2N / N asm statements` -- the same over functions that each hold an
    `asm` statement declaring a symbol, compiled only. A copy of the
    unit's symbol declarations per statement took 16,000 of them from
    0.3 s to 24 s.
  * `2N / N loops` -- the cost at `-O` of one function of 2N loops in
    sequence, with values live across all of them, over that of one of
    N. Such a function's dominator tree is as deep as the function, and
    the register pressure has the allocator save values around its loops
    and branch arms: a search up that tree from every block for the arm
    holding it made a function of 16,000 loops cost 28 s.
  * `2N / N saves` -- the same over loops with no `if`s and more values
    live across them than there are registers, which the allocator saves
    around each loop. Searches of the saves made so far per save, of a
    saved value's every definition, and of every block with saves per
    block made a function of 16,000 loops cost 27 s.
  * `2N / N struct returns` -- the same over a function of N pairs of
    inlined calls in sequence, returning a three-word structure and a tag
    with a value set on one path only, the results kept on one arm of an
    `if`. Carrying every slot written so far through each block's state
    made one of 2,000 pairs take 86 s. A member read on a path no store
    reaches, live from the read back to the entry, and a walk of the
    frame's objects per access made 8,000 pairs cost 2.52 to 2.68 times
    4,000, where 2,000 against 1,000 read under the ceiling.

Each scaling pair also reports its compiles' user and system CPU time
and minor page faults, where the platform reports a child's: a `2N / N`
over its ceiling whose user time grows no faster than the pair's input
is spent in the system. The faults' own `2N / N` has no ceiling, as it
follows the allocator rather than the compiler: glibc returns a freed
block of 32 MiB or more to the kernel and keeps a smaller one for
reuse, and the tables of 8,000 struct returns pass 32 MiB where those
of 4,000 do not, so the pair reads 2.64 to 2.78 on Linux against 2.09
to 2.18 on macOS, with user time at 2.09 to 2.14.

For both generated sizes the report also gives the compiler's peak RSS
in bytes per source byte, from the same repetition as the fastest build.
It excludes the separate linker process. The ratio is informational:
the allocator and the compiler's fixed startup cost vary across hosts.

`--check` fails when any is over its committed ceiling.

The two costs of a ratio are taken back to back, so load that starts or
stops between them does not cancel: struct returns read 1.57 to 3.40 in
one VM lane while its host's load average went from 24 to 56. The
measurement holds the load lock exclusively (`host_load.py`).

The corpus defaults to the eight QuickJS units `demos/quickjs/smoke.py`
builds, on the defines it uses. They are gitignored -- `demos/quickjs/
setup.py` fetches them -- so the check belongs in a job that has already
run that fetch. `quickjs.c` carries the computed-goto interpreter
dispatch loop, which is the shape that separates a per-function
super-linear cost from ordinary front-end cost; a corpus without one
holds no signal for the tail counter.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import NamedTuple

try:
    import resource
except ImportError:  # Windows reports no child's CPU time.
    resource = None

import host_load

if sys.platform == "win32":
    import ctypes
    from ctypes import wintypes

    class ProcessMemoryCounters(ctypes.Structure):
        _fields_ = [
            ("cb", wintypes.DWORD),
            ("PageFaultCount", wintypes.DWORD),
            ("PeakWorkingSetSize", ctypes.c_size_t),
            ("remaining", ctypes.c_size_t * 7),
        ]


REPO_ROOT = Path(__file__).resolve().parents[1]
QJS = REPO_ROOT / "demos" / "quickjs"

# The units and defines `demos/quickjs/smoke.py` builds, plus the two
# drivers that link against them.
CORPUS = [
    QJS / n
    for n in (
        "quickjs.c",
        "quickjs-libc.c",
        "cutils.c",
        "libregexp.c",
        "libunicode.c",
        "dtoa.c",
        "qjs.c",
        "qjsc.c",
    )
]
DEFINES = ("_GNU_SOURCE", 'CONFIG_VERSION="0"', "CONFIG_ALL_UNICODE")

# Ceilings over the corpus above. Both counters are ratios over units
# measured in the same run, so one set covers every host.
#
# The margin comes from the distribution, sampled over the commit window
# that carried the regression this was written for and on three hosts:
# macos-aarch64, linux-x64, linux-aarch64. `-O0/-O` reads 0.24 to 0.35
# healthy and 0.62 to 0.70 broken; `slowest / next` reads 7.2 to 12.1
# healthy and 49.8 to 69.3 broken. The step is one commit: a frame-slot
# pass that solved two reachability relations with a worklist re-visiting
# a block once per bit that arrived rather than once per component took
# its parent's 0.35 / 7.3 to 0.70 / 49.9 on one host.
#
# The ceilings sit between the two bands. 0.45 clears the worst healthy
# point by 29% and stops 27% short of the lowest broken one; 25.0 clears
# 12.1 by 107% and stops 50% short of 49.8.
#
# Contending load biases `-O0/-O` towards its ceiling, so a loaded
# runner is stricter than an idle one rather than looser: measured
# against twenty spinners on a twenty-core host it rises from 0.28 to
# 0.34.
#
# The `-O` tail reads 17.6 on linux-x64, 20.3 on linux-aarch64 and 22.3
# on macos-aarch64. 35.0 clears the highest by 57%, and the slowest
# unit costing twice as much at `-O` passes it on every one of them
# (35.2 on the lowest). It sees a cost that grows with the corpus's
# largest function and no other: an allocator that reran up to 93 times
# on a crowded 1000-line function left this corpus's `-O` times where
# they were (quickjs.c 4904 ms against 4893 ms on linux-x64), so that
# shape takes a generated input, not this counter.
#
# A ceiling moves only deliberately: measure, read the report, and
# change the number in the commit that spends it.
#
# `2N / N functions` reads 2.0 where every per-function step is constant
# (2.04 on macos-aarch64, 2.02 for linux-x64). One step that searched a
# per-function list for each function read 2.9, and the searches of the
# symbol table 7.5. `2N / N asm statements` reads 2.0 to 2.1 on all five
# targets, read 3.8 to 4.3 while each statement copied the unit's
# declarations, and 3.6 while each label definition scanned its section's
# labels.
#
# `2N / N loops` reads 2.12 to 2.14 on macos-aarch64, and 2.92 to 2.94
# with the dominator-tree search per block. 2.5 clears the first by 17%
# and stops 14% short of the second. `2N / N saves` reads 2.20 to 2.23
# there, 2.88 to 2.90 with the search of every block with saves per
# block, and 3.47 with the searches per save as well. 2.5 clears the first
# by 12% and stops 13% short of the second.
#
# `2N / N struct returns` at 4,000 pairs reads 2.09 to 2.23 on the five
# targets, idle, and 2.52 to 2.68 with a member read on a path no store
# reaches live back to the entry and a walk of the frame's objects per
# access. At 1,000 pairs the two read 1.94 to 2.16 and 2.14 to 2.40, and
# overlap. 2.4 clears the first by 8% and stops 5% short of the second.
#
# `rounds / allocation` reads 1.07 (2,295 rounds over 2,137 allocations,
# at most 8 in one); one more round for every allocation would read 2.07.
# 1.30 clears the first by 21%.
CEILINGS = {
    "rounds_per_allocation": 1.30,
    "o0_over_o": 0.45,
    "slowest_over_next": 25.0,
    "slowest_over_next_o": 35.0,
    "functions_2n_over_n": 2.6,
    "asm_2n_over_n": 2.6,
    "loops_2n_over_n": 2.5,
    "saves_2n_over_n": 2.5,
    "returns_2n_over_n": 2.4,
}

# N of each generated input.
SCALING_FUNCTIONS = 20000
SCALING_ASM = 8000
SCALING_LOOPS = 2000
SCALING_SAVES = 4000
SCALING_RETURNS = 4000


def scaling_source(n: int) -> str:
    """A unit of `n` one-line functions, each with a parameter."""
    body = "\n".join(f"int f{i}(int x) {{ return x + {i}; }}" for i in range(n))
    return body + "\nint main(void) { return f0(0); }\n"


def asm_source(n: int) -> str:
    """A unit of `n` functions, each with an `asm` statement that declares
    a symbol, and `n` file-scope `asm` statements, each defining one."""
    declares = "".join(f'void f{i}(void) {{ __asm__(".globl a{i}"); }}\n' for i in range(n))
    defines = "".join(f'__asm__(".globl g{i}\\ng{i}:\\n\\tret");\n' for i in range(n))
    return declares + defines


def loops_source(n: int, live: int = 24, ifs: int = 3) -> str:
    """One function of `n` loops in sequence, each followed by `ifs` `if`s,
    with `live` values live across all of them."""
    lines = ["extern void g(int);", "int f(const unsigned char *p, int len) {"]
    lines += [f"  int a{j} = len * {j + 3};" for j in range(live)]
    for s in range(n):
        lines.append(
            f"  for (int i = 0; i < len; i++) {{ if (p[i] == {s % 251}) "
            f"{{ g(a{s % live}); break; }} a{(s * 3 + 1) % live} += p[i]; }}"
        )
        lines += [
            f"  if (p[{t}] > {(s + t) % 200}) a{(s + 5 * t + 2) % live} ^= {s};"
            for t in range(ifs)
        ]
    lines.append("  return " + " + ".join(f"a{j}" for j in range(live)) + ";\n}")
    return "\n".join(lines) + "\n"


def saves_source(n: int) -> str:
    """`n` loops with 32 values live across them and no `if`s."""
    return loops_source(n, 32, 0)


def returns_source(n: int) -> str:
    """One function of `n` pairs of inlined calls that return a structure."""
    lines = [
        "struct P { long a, b, c; };",
        "struct O { long tag, val; };",
        "static inline __attribute__((always_inline)) struct P mk(long x, long y) "
        "{ struct P p = { x, y, x ^ y }; return p; }",
        "static inline __attribute__((always_inline)) struct O opt(long x) "
        "{ struct O o; o.tag = x & 1; if (o.tag) o.val = x * 3; return o; }",
        "extern void g(long);",
        "long f(long x, const unsigned char *s) {",
        "  struct P r = mk(x, x + 1);",
    ]
    lines += [
        f"  {{ struct P t = mk(r.a + s[{i % 64}], r.b ^ {i}); struct O o = opt(t.c); "
        f"if (o.tag) {{ r = t; r.c += o.val; }} else {{ r.a += t.b; g(r.c); }} }}"
        for i in range(n)
    ]
    lines.append("  return r.a + r.b + r.c;\n}")
    return "\n".join(lines) + "\n"


class Cost(NamedTuple):
    """Wall and CPU seconds and faults for a build, plus the compiler's
    peak RSS and input size in bytes. CPU and faults default to zero on
    hosts without resource, peak RSS to None where unavailable."""

    wall: float
    user: float
    sys: float
    faults: int
    peak_rss: int | None = None
    input_bytes: int = 0

    def rss_per_byte(self) -> str:
        if not self.peak_rss or not self.input_bytes:
            return "n/a"
        return f"{self.peak_rss / self.input_bytes:.2f} ({self.peak_rss} B/{self.input_bytes} B)"


def rss_bytes(maxrss: int, platform: str) -> int | None:
    """wait4 reports bytes on macOS and KiB on Linux."""
    if not maxrss:
        return None
    if platform == "darwin":
        return maxrss
    if platform.startswith(("linux", "freebsd")):
        return maxrss * 1024
    return None


def wait_for_peak_rss(child: subprocess.Popen) -> int | None:
    """Reap just this compiler. RUSAGE_CHILDREN's high-water mark cannot
    be differenced: it includes earlier builds and the linker."""
    if hasattr(os, "wait4"):
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        return rss_bytes(usage.ru_maxrss, sys.platform)

    child.wait()
    # CPython keeps the Windows process handle open until Popen is
    # destroyed. The peak working set is in bytes, even after exit.
    handle = getattr(child, "_handle", None)
    if sys.platform == "win32" and handle is not None:
        size = ctypes.sizeof(ProcessMemoryCounters)
        counters = ProcessMemoryCounters(cb=size)
        if ctypes.windll.psapi.GetProcessMemoryInfo(
            wintypes.HANDLE(int(handle)), ctypes.byref(counters), size
        ):
            return counters.PeakWorkingSetSize or None
    return None


def build_once(
    badc: Path, src: Path, tmp: Path, link: bool, flags: tuple[str, ...] = ("-g",)
) -> Cost:
    """The cost of compiling `src` with `flags` and, with `link`, of linking it."""
    obj, exe = tmp / "scale.o", tmp / "scale.out"
    cmds = [[str(badc), *flags, "-c", str(src), "-o", str(obj)]]
    if link:
        cmds.append([str(badc), *flags, str(obj), "-o", str(exe)])
    before = resource.getrusage(resource.RUSAGE_CHILDREN) if resource else None
    # wait4 waits without draining pipes. A file also handles diagnostics
    # larger than a pipe buffer without blocking the compiler.
    with tempfile.TemporaryFile() as log:
        start = time.perf_counter()
        for i, cmd in enumerate(cmds):
            with subprocess.Popen(cmd, stdout=log, stderr=subprocess.STDOUT) as child:
                if i == 0:
                    peak = wait_for_peak_rss(child)
                else:
                    child.wait()
                if child.returncode != 0:
                    log.seek(0)
                    tail = log.read().decode(errors="replace").strip().splitlines()[-3:]
                    raise SystemExit(f"[throughput] {src.name} failed:\n" + "\n".join(tail))
        wall = time.perf_counter() - start
    size = src.stat().st_size
    if before is None:
        return Cost(wall, 0.0, 0.0, 0, peak, size)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    return Cost(
        wall,
        after.ru_utime - before.ru_utime,
        after.ru_stime - before.ru_stime,
        after.ru_minflt - before.ru_minflt,
        peak,
        size,
    )


def scaling(
    badc: Path, reps: int, tmp: Path, n: int, source, link: bool, flags: tuple[str, ...] = ("-g",)
) -> tuple[Cost, Cost]:
    """The cost of the fastest build of the unit `source` writes for `n` and
    for `2 * n`, measured back to back as `measure` does its two levels."""
    srcs = []
    for size in (n, 2 * n):
        srcs.append(tmp / f"{source.__name__}{size}.c")
        srcs[-1].write_text(source(size), encoding="ascii")
    best: list[Cost | None] = [None, None]
    for _ in range(reps):
        for i, src in enumerate(srcs):
            cost = build_once(badc, src, tmp, link, flags)
            if best[i] is None or cost.wall < best[i].wall:
                best[i] = cost
    return best[0], best[1]


def growth(pair: tuple[Cost, Cost]) -> tuple[float, str]:
    """Wall growth, CPU and faults where available, and compiler peak RSS
    per input byte for each size."""
    n, n2 = pair
    ratio = n2.wall / n.wall if n.wall else float("inf")
    rss = f"; peak RSS/input byte {n.rss_per_byte()}, {n2.rss_per_byte()}"
    if resource is None:
        return ratio, rss
    user = n2.user / n.user if n.user else float("inf")
    faults = n2.faults / n.faults if n.faults else float("inf")
    return ratio, (
        f"; user {n.user:.3f}s, {n2.user:.3f}s, 2N/N {user:.2f}; "
        f"sys {n.sys:.3f}s, {n2.sys:.3f}s; "
        f"minor faults {n.faults}, {n2.faults}, 2N/N {faults:.2f}{rss}"
    )


def compile_once(badc: Path, src: Path, opt: bool, out: Path) -> float:
    cmd = [
        str(badc),
        "--gnu",
        "-c",
        "-I",
        str(QJS),
        *(f"-D{d}" for d in DEFINES),
        *(["-O"] if opt else []),
        str(src),
        "-o",
        str(out),
    ]
    start = time.perf_counter()
    r = subprocess.run(cmd, capture_output=True, text=True, errors="replace")
    elapsed = time.perf_counter() - start
    if r.returncode != 0:
        tail = (r.stderr or r.stdout).strip().splitlines()[-3:]
        raise SystemExit(f"[throughput] {src.name} failed:\n" + "\n".join(tail))
    return elapsed


def allocation_rounds(badc: Path, corpus: list[Path], out: Path) -> tuple[int, int, int, int, int]:
    """Allocations, scratch rounds and colorings with both maxima over the
    corpus at `-O` for linux-x64, from the compiler's `BADC_ALLOC_STATS`."""
    env = dict(os.environ, BADC_ALLOC_STATS="1")
    allocations = rounds = most = colorings = most_colorings = 0
    for src in corpus:
        cmd = [
            str(badc),
            "--gnu",
            "-c",
            "-I",
            str(QJS),
            *(f"-D{d}" for d in DEFINES),
            "-O",
            "--target=linux-x64",
            str(src),
            "-o",
            str(out),
        ]
        r = subprocess.run(cmd, capture_output=True, text=True, errors="replace", env=env)
        m = re.search(
            r"allocation stats: allocations=(\d+) rounds=(\d+) most=(\d+)"
            r"(?: colorings=(\d+) most_colorings=(\d+))?",
            r.stderr,
        )
        if r.returncode != 0 or not m:
            raise SystemExit(f"[throughput] {src.name}: no allocation stats for linux-x64")
        allocations += int(m.group(1))
        rounds += int(m.group(2))
        most = max(most, int(m.group(3)))
        if m.group(4) is not None:
            colorings += int(m.group(4))
            most_colorings = max(most_colorings, int(m.group(5)))
    return allocations, rounds, most, colorings, most_colorings


def measure(badc: Path, corpus: list[Path], reps: int, out: Path):
    """Minimum of `reps` runs per unit at each level. The minimum, not
    the mean: a run can only be delayed by whatever else the machine is
    doing, so the smallest sample is the one least contaminated by it.
    The two levels are measured back to back on each unit rather than in
    two passes, so a transient load lands on both and cancels out of
    their ratio instead of moving whichever pass it overlapped."""
    best: tuple[dict[str, float], dict[str, float]] = ({}, {})
    for _ in range(reps):
        for src in corpus:
            for i, opt in enumerate((False, True)):
                t = compile_once(badc, src, opt, out)
                best[i][src.name] = min(best[i].get(src.name, t), t)
    return best


def report(
    o0: dict[str, float],
    o1: dict[str, float],
    scale: tuple[Cost, Cost],
    asm: tuple[Cost, Cost],
    loops: tuple[Cost, Cost],
    saves: tuple[Cost, Cost],
    returns: tuple[Cost, Cost],
    alloc: tuple[int, int, int, int, int],
    check: bool,
) -> int:
    total0, total1 = sum(o0.values()), sum(o1.values())
    order = sorted(o0.items(), key=lambda kv: -kv[1])
    slowest, runner_up = order[0], order[1]
    ratio = total0 / total1 if total1 else float("inf")
    tail = slowest[1] / runner_up[1] if runner_up[1] else float("inf")
    order_o = sorted(o1.items(), key=lambda kv: -kv[1])
    slowest_o, runner_up_o = order_o[0], order_o[1]
    tail_o = slowest_o[1] / runner_up_o[1] if runner_up_o[1] else float("inf")
    print("| unit | -O0 (ms) | -O (ms) |\n|---|--:|--:|")
    for name in sorted(o0, key=lambda n: -o0[n]):
        print(f"| {name} | {o0[name] * 1000:.1f} | {o1[name] * 1000:.1f} |")
    print(
        f"\n[throughput] {len(o0)} units, -O0 {total0:.3f}s, -O {total1:.3f}s, "
        f"-O0/-O {ratio:.2f}, slowest/next {tail:.1f} "
        f"({slowest[0]} over {runner_up[0]}), at -O {tail_o:.1f} "
        f"({slowest_o[0]} over {runner_up_o[0]})"
    )
    grows, cpu = growth(scale)
    print(
        f"[throughput] {SCALING_FUNCTIONS} functions {scale[0].wall:.3f}s, "
        f"{2 * SCALING_FUNCTIONS} functions {scale[1].wall:.3f}s, 2N/N {grows:.2f}{cpu}"
    )
    asm_grows, cpu = growth(asm)
    print(
        f"[throughput] {SCALING_ASM} asm statements {asm[0].wall:.3f}s, "
        f"{2 * SCALING_ASM} {asm[1].wall:.3f}s, 2N/N {asm_grows:.2f}{cpu}"
    )
    loops_grow, cpu = growth(loops)
    print(
        f"[throughput] {SCALING_LOOPS} loops at -O {loops[0].wall:.3f}s, "
        f"{2 * SCALING_LOOPS} {loops[1].wall:.3f}s, 2N/N {loops_grow:.2f}{cpu}"
    )
    saves_grow, cpu = growth(saves)
    print(
        f"[throughput] {SCALING_SAVES} loops of saves at -O {saves[0].wall:.3f}s, "
        f"{2 * SCALING_SAVES} {saves[1].wall:.3f}s, 2N/N {saves_grow:.2f}{cpu}"
    )
    returns_grow, cpu = growth(returns)
    print(
        f"[throughput] {SCALING_RETURNS} struct-return pairs at -O {returns[0].wall:.3f}s, "
        f"{2 * SCALING_RETURNS} {returns[1].wall:.3f}s, 2N/N {returns_grow:.2f}{cpu}"
    )
    per_alloc = alloc[1] / alloc[0] if alloc[0] else float("inf")
    print(
        f"[throughput] linux-x64 -O: {alloc[0]} allocations, {alloc[1]} rounds, "
        f"rounds/allocation {per_alloc:.2f}, most {alloc[2]}"
    )
    if alloc[3]:
        print(
            f"[throughput] linux-x64 -O: {alloc[3]} colorings, "
            f"colorings/allocation {alloc[3] / alloc[0]:.2f}, most {alloc[4]}"
        )
    if not check:
        return 0
    rc = 0
    if per_alloc > CEILINGS["rounds_per_allocation"]:
        print(
            f"[throughput] FAIL: rounds/allocation {per_alloc:.2f} is over the "
            f"{CEILINGS['rounds_per_allocation']:.2f} ceiling. The allocator colors "
            f"a function again while an x86-64 site lacks its scratch registers; "
            f"find what leaves the sites starved, or raise the ceiling here with "
            f"the reason."
        )
        rc = 1
    if asm_grows > CEILINGS["asm_2n_over_n"]:
        print(
            f"[throughput] 2N/N asm statements {asm_grows:.2f} is over the "
            f"{CEILINGS['asm_2n_over_n']:.1f} ceiling. Twice the asm statements "
            f"cost more than twice as much; look for a statement or a "
            f"checkpoint that copies or searches what the unit's earlier "
            f"statements declared."
        )
        rc = 1
    if loops_grow > CEILINGS["loops_2n_over_n"]:
        print(
            f"[throughput] 2N/N loops {loops_grow:.2f} is over the "
            f"{CEILINGS['loops_2n_over_n']:.1f} ceiling. A function of twice "
            f"the loops costs more than twice as much at -O; look for a pass "
            f"that walks the function, or a dominator chain, once per block, "
            f"loop or region."
        )
        rc = 1
    if saves_grow > CEILINGS["saves_2n_over_n"]:
        print(
            f"[throughput] 2N/N saves {saves_grow:.2f} is over the "
            f"{CEILINGS['saves_2n_over_n']:.1f} ceiling. A function of twice "
            f"the loops, with values saved around each, costs more than twice "
            f"as much at -O; look for a search of every save, or of every "
            f"definition of a saved value, per save or per block."
        )
        rc = 1
    if returns_grow > CEILINGS["returns_2n_over_n"]:
        print(
            f"[throughput] 2N/N struct returns {returns_grow:.2f} is over the "
            f"{CEILINGS['returns_2n_over_n']:.1f} ceiling. A function of twice "
            f"the inlined calls costs more than twice as much at -O; look for "
            f"per-block state that holds every frame slot written so far, a "
            f"slot live from its reads back to the function's entry, or a "
            f"search of the frame's objects per access."
        )
        rc = 1
    if grows > CEILINGS["functions_2n_over_n"]:
        print(
            f"[throughput] 2N/N functions {grows:.2f} is over the "
            f"{CEILINGS['functions_2n_over_n']:.1f} ceiling. Twice the "
            f"functions cost more than twice as much to compile with -g and "
            f"link; look for a step that searches a per-unit list -- the "
            f"symbols, the variables, the unwind records -- once per function."
        )
        rc = 1
    if ratio > CEILINGS["o0_over_o"]:
        print(
            f"[throughput] -O0/-O {ratio:.2f} is over the "
            f"{CEILINGS['o0_over_o']:.2f} ceiling. The optimized build runs "
            f"strictly more passes over the same front end, so it has to "
            f"cost more; find the back-end cost that scales with the volume "
            f"of unoptimised code, or raise the ceiling here with the reason."
        )
        rc = 1
    if tail > CEILINGS["slowest_over_next"]:
        print(
            f"[throughput] slowest/next {tail:.1f} is over the "
            f"{CEILINGS['slowest_over_next']:.1f} ceiling. One unit costs far "
            f"more than the next largest; look for a pass whose cost is "
            f"super-linear in the size of a single function."
        )
        rc = 1
    if tail_o > CEILINGS["slowest_over_next_o"]:
        print(
            f"[throughput] slowest/next at -O {tail_o:.1f} is over the "
            f"{CEILINGS['slowest_over_next_o']:.1f} ceiling. One unit costs "
            f"far more than the next largest once the optimization passes "
            f"run; look for an -O pass whose cost is super-linear in the "
            f"size of a single function."
        )
        rc = 1
    return rc


def self_test() -> int:
    n = Cost(1, 1, 0, 1, rss_bytes(8, "linux"), 1024)
    n2 = Cost(2, 2, 0, 2, rss_bytes(12288, "darwin"), 2048)
    ratio, text = growth((n, n2))
    expected = "peak RSS/input byte 8.00 (8192 B/1024 B), 6.00 (12288 B/2048 B)"
    if ratio != 2 or not text.endswith(expected):
        raise SystemExit(f"[throughput] wrong scaling report: {ratio} {text}")
    missing = n._replace(peak_rss=rss_bytes(42, "unknown"))
    if n._replace(input_bytes=0).rss_per_byte() != "n/a" or missing.rss_per_byte() != "n/a":
        raise SystemExit("[throughput] unavailable RSS should report n/a")
    # A child with no compiler dependencies exercises the real wait path.
    with subprocess.Popen([sys.executable, "-c", "raise SystemExit(7)"]) as child:
        peak = wait_for_peak_rss(child)
        if child.returncode != 7 or (sys.platform in ("linux", "darwin") and not peak):
            raise SystemExit(f"[throughput] child exit {child.returncode}, peak RSS {peak}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument(
        "--badc",
        default=str(REPO_ROOT / "target" / "release" / "badc"),
        help="compiler under test",
    )
    ap.add_argument(
        "--files",
        nargs="+",
        metavar="SRC",
        help="corpus to measure instead of the QuickJS units; the counters "
        "are ratios over the population, so it has to reach the script in "
        "one run",
    )
    ap.add_argument(
        "--reps", type=int, default=3, help="runs per unit; the minimum counts"
    )
    ap.add_argument(
        "--check",
        action="store_true",
        help="fail when a counter is over its committed ceiling",
    )
    ap.add_argument("--self-test", action="store_true", help="test the counters without a compiler")
    args = ap.parse_args()
    if args.self_test:
        return self_test()

    badc = Path(args.badc)
    if not badc.is_file():
        raise SystemExit(f"[throughput] no compiler at {badc}")
    corpus = [Path(f) for f in args.files] if args.files else CORPUS
    missing = [str(p) for p in corpus if not p.is_file()]
    if missing:
        raise SystemExit(
            "[throughput] missing corpus sources: "
            + ", ".join(missing)
            + "\nrun `python3 demos/quickjs/setup.py` first"
        )
    if len(corpus) < 3:
        raise SystemExit("[throughput] the counters need at least three units")

    with tempfile.TemporaryDirectory() as tmp, host_load.held(exclusive=True) as waited:
        if waited > 1:
            print(f"[throughput] waited {waited:.0f} s for the load lock", file=sys.stderr)
        out = Path(tmp) / "unit.o"
        o0, o1 = measure(badc, corpus, args.reps, out)
        scale = scaling(badc, args.reps, Path(tmp), SCALING_FUNCTIONS, scaling_source, True)
        asm = scaling(badc, args.reps, Path(tmp), SCALING_ASM, asm_source, False)
        loops = scaling(badc, args.reps, Path(tmp), SCALING_LOOPS, loops_source, False, ("-O",))
        saves = scaling(badc, args.reps, Path(tmp), SCALING_SAVES, saves_source, False, ("-O",))
        returns = scaling(
            badc, args.reps, Path(tmp), SCALING_RETURNS, returns_source, False, ("-O",)
        )
        alloc = allocation_rounds(badc, corpus, out)
    return report(o0, o1, scale, asm, loops, saves, returns, alloc, args.check)


if __name__ == "__main__":
    sys.exit(main())
