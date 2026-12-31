#!/usr/bin/env python3
"""Compare native Linux kernels compiled by badc and their upstream compilers."""

from __future__ import annotations

import argparse
import json
import math
import os
import platform
import random
import re
import shlex
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import run as perf

try:
    import resource
except ImportError:  # Windows, where only --self-test runs
    resource = None

HERE = perf.PERF_DIR
BADC = Path(os.environ.get("BADC", perf.REPO_ROOT / "target/release/badc")).resolve()
SUFFIX = {"c": "c", "fortran": "f90", "modula2": "mod", "c3": "c3", "hare": "ha", "rust": "rs",
          "zig": "zig"}
REF = {"c": "gcc", "fortran": "gfortran", "modula2": "gm2", "c3": "c3c", "hare": "harec",
       "rust": "rustc", "zig": "zig"}
# The version of the record that --json writes.
SCHEMA = 1
# Runtime argument, expected result and absolute tolerance. Integer results
# fit exactly in a double. The C programs also check their original results.
CASES = {
    "fib": (38, 39088169, 0),
    "qsort": (2000000, 2147484620, 0),
    "sieve": (30000000, 1857859, 0),
    "munchausen": (44000000, 3436, 0),
    "packet_filter": (4000, 0xc51d8025 + 24252000, 0),
    "nbody": (5000000, -0.169083134, 1e-9),
    "spectral_norm": (2000, 1.274224152, 1e-9),
    "mandelbrot": (2000, 0x364f690c, 0),
    "horner": (10000, 85376254.64, 0.85),
    "stencil": (400, 1399402.687868, 1e-6),
    "dgemm": (3, -42922.69940185547, 0),
    "rk_implicit": (600, 0.000233, 0.000002),
    "h2o_rhf": (8, -55.31836653736791, 1e-6),
    "h2o_vib": (6, 17347.341859729237, 1e-6),
    "fannkuch": (10, 73196, 0),
    "nqueens": (14, 457413, 0),
    "sudoku": (10, 0x4b803f60, 0),
    "binary_trees": (16, 14985902, 0),
    "blake2b": (3072, 0x30, 0),
    "adler32": (4096, 0xe030ccd4, 0),
    "crc32": (4096, 0x668bc80c, 0),
}


LIBRARIES = {
    "crypto": (1, 26225, 0),
    "compress": (2, 6512281, 0),
    "stb": (3, 341365, 0),
    "sqlite": (4, 891441688, 0),
    "sqlite_bench": (5, 145715, 0),
    "quickjs_bench": (6, 832040, 0),
}

# What `perf stat` counts in user mode beside the time of a run, by the name
# in the record.
COUNTERS = {
    "instructions": "instructions",
    "cycles": "cycles",
    "branches": "branches",
    "branch_misses": "branch-misses",
    "l1d_misses": "L1-dcache-load-misses",
}
# perf has no name for the cache misses of Apple's cores. Apple's CPU
# optimization guide lists this event as L1D_CACHE_MISS_LD_NONSPEC.
APPLE_L1D_MISSES = "event=0xbf"
# The times of a pair decide while the rounds of each program stay within
# this share of its median. Past it something other than the program moved
# them, and the counters decide.
SPREAD = 0.05


def tool(name: str) -> str:
    return os.environ.get(name.upper(), name)


def source(lang: str, name: str) -> Path:
    if name in LIBRARIES:
        directory = HERE / ("frontends" if lang == "c" else lang)
        return directory / f"libraries.{SUFFIX[lang]}"
    directory = HERE if lang == "c" else HERE / lang
    if lang == "fortran" and name in ("stencil", "dgemm"):
        directory /= "loops"
    return directory / f"{name}.{SUFFIX[lang]}"


def command(args, cwd: Path) -> None:
    result = subprocess.run(args, cwd=cwd, capture_output=True, text=True, timeout=180)
    if result.returncode:
        raise RuntimeError(f"{shlex.join(map(str, args))}\n{result.stdout}{result.stderr}")


def build_libraries(dest: Path) -> Path:
    demos = perf.REPO_ROOT / "demos"
    args = []
    for fixture in ("crypto.c", "compress.c", "sqlite.c", "stb.c", "quickjs_bench.c"):
        args.extend(perf.FIXTURE_FLAGS[fixture])
    sources = [demos / name / file for name, file in (("tweetnacl", "tweetnacl.c"),
               ("miniz", "miniz.c"), ("sqlite3", "sqlite3.c"))]
    lib = dest / "vendor.so"
    command([tool("gcc"), "-O3", "-march=native", "-ffp-contract=off", "-DNDEBUG",
             "-fPIC", "-shared", "-Wl,-z,defs", *args, *sources, HERE / "frontends/vendor.c",
             "-lm", "-lpthread", "-ldl", "-o", lib], dest)
    return lib


def build(lang: str, name: str, reference: bool, dest: Path, vendor: Path | None,
          baseline: Path | None = None) -> Path:
    # Another build of badc can take the place of the upstream compiler.
    badc = baseline if reference and baseline else BADC
    reference = reference and not baseline
    dest.mkdir(parents=True)
    exe = dest / "run"
    src = source(lang, name)
    obj = dest / "kernel.o"
    cc = tool("gcc")
    native = ["-march=native", "-ffp-contract=off"]
    compiler = [tool(REF[lang]), "-O3", *native] if reference else [badc, "-O", *native]
    if lang == "c" and not vendor:
        command([*compiler, "-DNDEBUG", "-DPERF_PORTABLE", "-I", HERE, src, "-lm", "-o", exe], dest)
        return exe

    objects = [obj]
    flags = []
    libs = [vendor, "-lm"] if vendor else ["-lm"]
    if lang == "c":
        command([*compiler, "-I", src.parent, "-c", src, "-o", obj], dest)
    elif lang == "modula2":
        flags += ["-Dbench=Kernel_bench" if reference else "-Dbench=Kernel__bench"]
        opts = (["-fiso", "-fno-scaffold-dynamic", "-fno-exceptions", "-fno-soft-check-all"]
                if reference else ["--m2-no-checks", "--m2-dialect=gm2-iso"])
        command([*compiler, *opts, "-I", src.parent, "-c", src, "-o", obj], dest)
        if reference:
            # gm2 prefixes the imports from our foreign definition modules.
            libs += ["-lm2pim", "-lm2iso", "-lstdc++"]
            aliases = []
            for module in ("MathC", "Heap", "Vendor"):
                text = (src.parent / f"{module}.def").read_text()
                for proc in re.findall(r"PROCEDURE (\w+)", text):
                    aliases += ["--redefine-sym", f"{module}_{proc}={proc}"]
            command([tool("objcopy"), *aliases, obj], dest)
    elif lang == "fortran":
        extra = ["-fwrapv"] if reference else []
        command([*compiler, *extra, "-c", src, "-o", obj], dest)
        if reference:
            libs += ["-lgfortran"]
    elif lang == "rust" and reference:
        # A static library, as it holds the standard library too.
        obj = dest / "kernel.a"
        objects = [obj]
        command([tool("rustc"), "--edition", "2024", "--crate-type", "staticlib",
                 "-C", "opt-level=3", "-C", "target-cpu=native", "-C", "panic=abort",
                 src, "-o", obj], dest)
    elif not reference:
        extra = {"hare": [], "rust": [*native, "--rust-panic=abort"]}.get(lang, native)
        command([badc, "-O", *extra, "-c", src, "-o", obj], dest)
    elif lang == "zig":
        command([tool("zig"), "build-obj", src, "-O", "ReleaseFast", "-mcpu=native",
                 "-lc", "-fllvm", "-fno-compiler-rt", f"-femit-bin={obj}"], dest)
    elif lang == "c3":
        cpu = ["--x86cpu=native"] if platform.machine() == "x86_64" else []
        command([tool("c3c"), "compile-only", "-O3", "-g0", "--use-stdlib=no",
                 "--fp-math=strict", *cpu, "--obj-out", dest, src], dest)
        objects = sorted(dest.glob("*.o"))
    elif lang == "hare":
        arch, target = {"x86_64": ("x86_64", "amd64_sysv"),
                        "aarch64": ("aarch64", "arm64")}[platform.machine()]
        command([tool("harec"), "-a", arch, "-o", "kernel.ssa", src], dest)
        command([tool("qbe"), "-t", target, "-o", "kernel.s", "kernel.ssa"], dest)
        command([cc, "-c", "kernel.s", "-o", obj], dest)
    if lang == "hare":
        flags += ["-DHARE"]
    command([cc, "-O2", "-no-pie", *flags, HERE / "frontends/driver.c", *objects, *libs, "-o", exe], dest)
    return exe


def counter_events(cpu: int, devices: Path = Path("/sys/bus/event_source/devices")) -> list[str]:
    """The events for `perf stat` on `cpu`: the CPU time, and COUNTERS in user mode."""
    events = ["task-clock", *(f"{event}:u" for event in COUNTERS.values())]
    for unit in devices.glob("apple_*_pmu"):
        first, _, last = (unit / "cpus").read_text().strip().partition("-")
        if int(first) <= cpu <= int(last or first):
            events[-1] = f"{unit.name}/{APPLE_L1D_MISSES}/u"
    return events


def perf_stat(events: list[str], out: str, argv: list[str]) -> list[str]:
    return [tool("perf"), "stat", "--no-big-num", "-o", out, "-e", ",".join(events), "--", *argv]


def parse_counts(text: str) -> dict[str, float]:
    """The counts in the output of `perf stat`, by their names in the record, and the time
    that the program took, which leaves out the start of perf. Where the cores differ, an event
    has a line for each kind, and only the kind that ran has a count."""
    names = {event: name for name, event in COUNTERS.items()}
    names |= {APPLE_L1D_MISSES: "l1d_misses", "task-clock": "cpu_ms"}
    counts = {}
    for line in text.splitlines():
        if elapsed := re.match(r"\s*([\d.]+) seconds time elapsed", line):
            counts["ms"] = float(elapsed[1]) * 1e3
        counted = re.match(r"\s*(\d+(?:\.\d+)?)\s+(?:msec\s+)?(\S+)(?:.*\(([\d.]+)%\))?", line)
        event = re.sub(r"^\w+/(.+)/\w*$", r"\1", counted[2]).removesuffix(":u") if counted else ""
        if event in names and counted[3]:
            raise ValueError(f"perf counted {event} for {counted[3]}% of the run")
        if event in names:
            counts[names[event]] = float(counted[1])
    return counts


def probe_counters(events: list[str]) -> str:
    """Why this host does not count, or nothing where it does."""
    try:
        with tempfile.NamedTemporaryFile(mode="r") as out:
            run = subprocess.run(perf_stat(events, out.name, ["true"]), capture_output=True, text=True)
            counts = parse_counts(out.read())
    except (OSError, ValueError) as error:
        return str(error)
    if run.returncode or "instructions" not in counts:
        level = Path("/proc/sys/kernel/perf_event_paranoid")
        return (f"perf stat counts no instructions (kernel.perf_event_paranoid is "
                f"{level.read_text().strip() if level.exists() else 'unknown'})")
    return ""


def sample(exe: Path, lang: str, name: str, calls: int, events: list[str]) -> tuple[dict, str]:
    """One run: what it took for each call, and its answer. `switches` counts the times
    that the scheduler gave the CPU to another process."""
    arg, expected, tolerance = (LIBRARIES if name in LIBRARIES else CASES)[name]
    argv = [str(exe), str(arg), str(calls)]
    counts_file = exe.with_suffix(".counts")
    if events:
        argv = perf_stat(events, str(counts_file), argv)
    # GNU Modula-2 implements wide SET operations in the runtime. The
    # portable hash can take over a minute on a single core.
    timeout = 300 if name == "blake2b" else 60
    before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_nivcsw
    start = time.monotonic_ns()
    result = subprocess.run(argv, text=True, capture_output=True, timeout=timeout)
    measured = {"ms": (time.monotonic_ns() - start) / 1e6}
    switches = resource.getrusage(resource.RUSAGE_CHILDREN).ru_nivcsw - before
    answer = result.stdout.strip()
    if result.returncode or not answer:
        raise RuntimeError(f"{exe} exited {result.returncode}\n{answer}\n{result.stderr}")
    if events:
        measured |= parse_counts(counts_file.read_text())
    measured = {key: value / calls for key, value in measured.items()} | {"switches": switches}
    if lang == "c" and name not in LIBRARIES:
        return measured, re.sub(r" in [\d.]+ ms", "", answer)
    if not math.isclose(float(answer), expected, rel_tol=0, abs_tol=tolerance):
        raise ValueError(f"{exe} returned {answer}, expected {expected} +/- {tolerance}")
    return measured, answer


def interrupted(runs: list[dict]) -> list[int]:
    """The rounds in which the scheduler took the CPU away far more often than in the others."""
    usual = statistics.median(run["switches"] for run in runs)
    return [i for i, run in enumerate(runs) if run["switches"] > 2 * usual + 10]


def spread(values: list[float]) -> float:
    middle = statistics.median(values)
    return (max(values) - min(values)) / middle if middle else 0.0


def judge(runs: dict[str, list[dict]]) -> dict:
    """The measure that decides the comparison, and badc's multiple of the reference in it:
    the time where the rounds of both programs agree, else the cycles where those do, else
    the instructions, which hardly depend on what else the machine does."""
    present = [m for m in ("ms", "cycles", "instructions") if all(m in r for leg in runs.values() for r in leg)]
    agree = [m for m in present
             if all(spread([r[m] for r in leg]) <= SPREAD for leg in runs.values())]
    by = agree[0] if agree else present[-1]
    badc, reference = (statistics.median(r[by] for r in runs[leg]) for leg in ("badc", "reference"))
    return {"by": by, "ratio": badc / reference, "agree": bool(agree)}


def rounded(value: float) -> float:
    return int(value) if value == int(value) else round(value, 4)


def compare(lang: str, name: str, binaries: dict[str, Path], trials: int, pin: int,
            events: list[str], reference: str) -> dict:
    order = list(binaries)
    rng = random.Random(42)
    runs = {leg: [] for leg in order}
    calls = dict.fromkeys(order, 1)
    answers = {}
    repeated = 0

    def once(leg: str) -> dict:
        measured, answer = sample(binaries[leg], lang, name, calls[leg], events)
        if answer != answers.setdefault(leg, answer):
            raise ValueError(f"{leg} returned inconsistent answers")
        return measured

    allowed = os.sched_getaffinity(0)
    try:
        os.sched_setaffinity(0, {pin})
        for trial in range(trials + 1):
            rng.shuffle(order)
            for leg in order:
                measured = once(leg)
                if trial:
                    runs[leg].append(measured)
                elif lang != "c" and name == "fib" and measured["ms"] < 10:
                    # Amortize process startup for optimizers that fold the recursion.
                    calls[leg] = 256
        for leg in order:
            while (bad := interrupted(runs[leg])) and repeated < 3 * trials:
                for i in bad:
                    runs[leg][i] = once(leg)
                    repeated += 1
    finally:
        os.sched_setaffinity(0, allowed)
    if lang == "c" and answers["badc"] != answers["reference"]:
        raise ValueError(f"C output mismatch: {answers}")
    measures = list(runs["badc"][0])
    samples = {leg: {m: [rounded(r[m]) for r in runs[leg]] for m in measures} for leg in runs}
    return dict(language=lang, kernel=name, reference=reference, calls=calls, answers=answers,
                repeated=repeated, samples=samples, verdict=judge(runs))


def core_model(cpu: int) -> str:
    """The name of the core `cpu`: a machine can have two kinds."""
    listed = subprocess.run(["lscpu", "-e=CPU,MODELNAME"], capture_output=True, text=True).stdout
    names = dict(line.split(None, 1) for line in listed.splitlines()[1:] if len(line.split(None, 1)) == 2)
    return names.get(str(cpu), "").strip() or perf.cpu_model()


def record(args, cpu: int, clock: str, events: list[str], rows: list[dict], failures: list) -> dict:
    """The run as data: what ran where, and every round of every program. `commit` is the
    one that badc was built from, and `sources` the one that the kernels are from."""
    machine = dict(system=platform.system(), release=platform.release(), arch=platform.machine(),
                   cpu=core_model(cpu), image=perf.runner_image(), pinned_cpu=cpu, clock=clock)
    head = subprocess.run(["git", "-C", perf.REPO_ROOT, "rev-parse", "HEAD"], capture_output=True,
                          text=True).stdout.strip()
    # Of these, only the first takes `--version`.
    version = {"zig": ["zig", "version"], "hare": ["harec", "-v"]}
    about = subprocess.run([BADC, "--version"], capture_output=True, text=True).stdout
    built = re.search(r"^\s*commit ([0-9a-f]{40})$", about, re.M)
    versions = {"badc": perf.program_version(str(BADC))}
    if args.baseline:
        versions["baseline"] = perf.program_version(str(args.baseline))
    for lang in [] if args.baseline else args.languages:
        asked = version.get(lang, [REF[lang], "--version"])
        shown = subprocess.run([tool(asked[0]), asked[1]], capture_output=True, text=True)
        versions[lang] = perf.version_line(shown.stdout, shown.stderr, True)
    return dict(schema=SCHEMA, taken=time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
                commit=built[1] if built else head, sources=head, machine={k: v for k, v in machine.items() if v not in (None, "")},
                suite="libraries" if args.libraries else "native", trials=args.trials,
                spread_limit=SPREAD, events=events, compilers=versions, results=rows,
                failures=failures)


def add_to_page(page: dict, new: dict) -> dict:
    """The runs of the performance page's data file with `new` among them, the newest first.
    Results of the same commit on the same architecture go into one run."""
    def same(run: dict) -> bool:
        return all(run[key] == new[key] for key in ("commit", "suite")) and \
            run["machine"]["arch"] == new["machine"]["arch"]

    def key(row: dict) -> tuple:
        return row["language"], row["kernel"]

    runs = [run for run in page.get("runs", []) if not same(run)]
    old = next((run for run in page.get("runs", []) if same(run)), None)
    if old:
        fresh = {key(row) for row in new["results"]}
        kept = [row for row in old["results"] if key(row) not in fresh]
        new = new | {"results": kept + new["results"], "compilers": old["compilers"] | new["compilers"]}
    # The page tells what was measured, not what was not.
    runs.append({k: v for k, v in new.items() if k != "failures"})
    return {"schema": SCHEMA, "runs": sorted(runs, key=lambda run: run["taken"], reverse=True)}


def publish(page: Path, records: list[Path]) -> int:
    doc = json.loads(page.read_text()) if page.exists() else {}
    for path in records:
        doc = add_to_page(doc, json.loads(path.read_text()))
    page.write_text(json.dumps(doc, separators=(",", ":")).replace('{"language"', '\n{"language"') + "\n")
    print(f"{page}: {sum(len(run['results']) for run in doc['runs'])} results in {len(doc['runs'])} runs")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--languages", nargs="+", choices=SUFFIX, default=list(SUFFIX))
    parser.add_argument("--libraries", action="store_true", help="run the six C library drivers")
    parser.add_argument("--only", nargs="+", choices=[*CASES, *LIBRARIES])
    parser.add_argument("--trials", type=int, default=5)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--baseline", type=Path, metavar="BADC",
                        help="compare with this build of badc instead of the upstream compilers")
    parser.add_argument("--json", type=Path)
    parser.add_argument("--page", type=Path, metavar="DATA",
                        help="run nothing, and add the files of --add to the performance page's data")
    parser.add_argument("--add", type=Path, nargs="+", default=[], metavar="JSON")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if args.page:
        return publish(args.page, args.add)
    if args.trials < 1:
        parser.error("--trials must be positive")
    if args.baseline:
        args.baseline = args.baseline.resolve()
    if sys.platform != "linux" or platform.machine() not in ("x86_64", "aarch64"):
        parser.error("run on x86-64 or AArch64 Linux")
    allowed = os.sched_getaffinity(0)
    fastest = set(perf.fastest_cpus()) & allowed
    cpu = max(fastest or allowed) if args.cpu is None else args.cpu
    if cpu not in allowed:
        parser.error(f"CPU {cpu} not available")
    print(f"{platform.machine()} CPU {cpu}, median of {args.trials} runs after one warm-up")
    names = args.only or (list(LIBRARIES) if args.libraries else list(CASES))
    if any((name in LIBRARIES) != args.libraries for name in names):
        parser.error("run C library drivers separately with --libraries")
    events = counter_events(cpu)
    if refusal := probe_counters(events):
        print(f"no counters: {refusal}")
        events = []
    with tempfile.TemporaryDirectory() as tmp:
        vendor = build_libraries(Path(tmp)) if args.libraries else None
        clock, spinner, restore = perf.hold_clock(cpu)
        try:
            print(clock, flush=True)
            print("language  kernel           compiler   badc ms    ref ms  badc/ref  instr.  cycles"
                  "  decided by")
            return run(args, names, cpu, vendor, clock, events)
        finally:
            perf.release_clock(cpu, spinner, restore)


def run(args, names: list[str], cpu: int, vendor: Path | None, clock: str, events: list[str]) -> int:
    rows, failures = [], []
    for lang in args.languages:
        with tempfile.TemporaryDirectory() as tmp:
            run_language(lang, Path(tmp), args, names, cpu, vendor, events, rows, failures)
    if args.json:
        doc = record(args, cpu, clock, events, rows, failures)
        args.json.write_text(json.dumps(doc, separators=(",", ":")) + "\n")
    return int(bool(failures))


def show(row: dict) -> str:
    badc, reference = ({m: statistics.median(v) for m, v in row["samples"][leg].items()}
                       for leg in ("badc", "reference"))
    ratios = [f"{badc[m] / reference[m]:6.2f}" if reference.get(m) else "     -"
              for m in ("instructions", "cycles")]
    verdict = row["verdict"]
    note = {"ms": "time"}.get(verdict["by"], verdict["by"]) + ("" if verdict["agree"] else " (spread)")
    return (f"{row['language']:<9} {row['kernel']:<16} {row['reference']:<9} {badc['ms']:8.5g}"
            f" {reference['ms']:9.5g} {badc['ms'] / reference['ms']:9.4g}  {ratios[0]}  {ratios[1]}  {note}")


def run_language(lang, dest, args, names, cpu, vendor, events, rows, failures):
    binaries = {}

    for name in names:
        try:
            if not vendor or not binaries:
                binaries = {leg: build(lang, name, leg == "reference", dest / name / leg, vendor,
                                       args.baseline)
                            for leg in ("badc", "reference")}
            row = compare(lang, name, binaries, args.trials, cpu, events,
                          "baseline" if args.baseline else REF[lang])
            print(show(row), flush=True)
            rows.append(row)
        except (OSError, ValueError, RuntimeError, subprocess.TimeoutExpired) as error:
            failures.append([lang, name, str(error)])
            print(f"FAIL {lang} {name}: {error}", file=sys.stderr, flush=True)


def self_test() -> int:
    """The reading of perf's output, the choice of events, and the verdict."""
    hybrid = """# started on Sun Dec 27 17:15:12 2026

 Performance counter stats for 'run 38 1':

              2.25 msec task-clock:u
     <not counted>      apple_blizzard_pmu/instructions/u       (0.00%)
              1000      apple_avalanche_pmu/instructions/u      #    0.60  insn per cycle
                 7      apple_avalanche_pmu/event=0xbf/u
   <not supported>      apple_blizzard_pmu/L1-dcache-load-misses/u

       0.002500000 seconds time elapsed

       0.002000000 seconds user
"""
    assert parse_counts(hybrid) == {"instructions": 1000, "l1d_misses": 7, "ms": 2.5,
                                    "cpu_ms": 2.25}, parse_counts(hybrid)
    assert parse_counts("  12      branch-misses:u    # 0.1% of all branches") == {"branch_misses": 12}
    try:
        parse_counts("  12      cycles:u       (61.50%)")
        raise AssertionError("a count of a part of the run was taken")
    except ValueError:
        pass
    with tempfile.TemporaryDirectory() as tmp:
        for unit, cpus in (("apple_blizzard_pmu", "0-3\n"), ("apple_avalanche_pmu", "4-7\n")):
            (Path(tmp) / unit).mkdir()
            (Path(tmp) / unit / "cpus").write_text(cpus)
        assert counter_events(7, Path(tmp))[-1] == "apple_avalanche_pmu/event=0xbf/u"
        assert counter_events(0, Path(tmp) / "none")[-1] == "L1-dcache-load-misses:u"

    def leg(times, cycles, instructions):
        return [dict(ms=t, cycles=c, instructions=i)
                for t, c, i in zip(times, cycles, instructions)]
    calm = leg([100, 101, 102], [300, 301, 302], [900, 900, 900])
    loaded = leg([100, 140, 190], [300, 301, 302], [900, 900, 900])
    crowded = leg([100, 140, 190], [300, 350, 420], [900, 900, 901])
    assert judge({"badc": calm, "reference": calm}) == {"by": "ms", "ratio": 1.0, "agree": True}
    assert judge({"badc": loaded, "reference": calm})["by"] == "cycles"
    assert judge({"badc": calm, "reference": crowded})["by"] == "instructions"
    timed = [{"ms": t} for t in (100, 150, 200)]
    assert judge({"badc": timed, "reference": timed}) == {"by": "ms", "ratio": 1.0, "agree": False}
    assert interrupted([{"switches": n} for n in (3, 2, 40, 1, 2)]) == [2]
    assert interrupted([{"switches": n} for n in (30, 32, 40, 31, 35)]) == []

    def taken(day: str, commit: str, *rows: tuple) -> dict:
        return dict(taken=day, commit=commit, suite="native", machine={"arch": "x86_64"},
                    compilers={lang: day for lang, _ in rows}, failures=[],
                    results=[dict(language=lang, kernel="fib", ms=ms) for lang, ms in rows])
    page = add_to_page({}, taken("2026-01-01", "a", ("c", 1), ("zig", 2)))
    page = add_to_page(page, taken("2026-01-03", "b", ("c", 3)))
    page = add_to_page(page, taken("2026-01-02", "a", ("c", 4)))
    assert [(run["commit"], [row["ms"] for row in run["results"]]) for run in page["runs"]] == \
        [("b", [3]), ("a", [2, 4])], page
    assert page["runs"][1]["compilers"] == {"c": "2026-01-02", "zig": "2026-01-01"}
    for lang in SUFFIX:
        for name in [*CASES, *LIBRARIES]:
            assert source(lang, name).is_file(), source(lang, name)
    print("[frontend_bench] self-test OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
