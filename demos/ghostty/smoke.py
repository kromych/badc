#!/usr/bin/env python3
"""Compile Ghostty's terminal core with badc and run its unit tests.

The steps are those of `zig build test-lib-vt`: the generators of the Unicode
tables are built and run, the declarations of the image library's C header
are translated, the library is compiled, and the core is built with its C
interface (`vt-c`). `--zig-library` also builds the core without it (`vt`),
whose tests are among those of `vt-c`. The core is also built as a static
library, which the C programs under Ghostty's `example/` link. badc does all of
it. The core's SIMD functions, which are C++, are left out, as with the build's
`-Dsimd=false`.

A program runs its tests from the source tree, in Debug mode, where Ghostty
checks the integrity of its data after each step; some of its tests compile
in no other mode. `-O0` leaves the optimizer out, and the run takes several
times as long. The keys are `<table>` for a generated file with the contents the
official Zig 0.17.1 gives it, `<program>` for a program that builds, prints
its summary and exits 0, `<program> <file>: <n> pass, <m> skip` for the tests
of a source file, none of which fails, and `example <name>` for a C program that
prints what it does with the official compiler's library. They are compared with
`expected/<host>.txt` (`demos/_expected.py`); `--record` writes it.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import re
import subprocess
import sys
import tempfile
import time
from collections import Counter
from pathlib import Path

DEMO_DIR = Path(__file__).resolve().parent
REPO_ROOT = DEMO_DIR.parents[1]
import setup as ghostty_setup  # noqa: E402  demos/ghostty/setup.py, beside this script

sys.path.insert(0, str(DEMO_DIR.parent))
import _expected  # noqa: E402

SRC = ghostty_setup.SRC_ROOT
GHOSTTY = SRC / "ghostty"
UUCODE = SRC / "uucode" / "src"
WUFFS = SRC / "wuffs" / "release" / "c"
STD = SRC / "zig" / "lib" / "std"
EXE = ".exe" if os.name == "nt" else ""
BUILD_LIMIT = 1200.0
TEST_LIMIT = 1800.0

# The sha256 of what the generators write when the official compiler builds them.
TABLES = {
    "tables.zig": "5e7fa50d9d0c0da3a6f4ad11d747c5ce85f5ac00c6a635fba4839df913b05fef",
    "props.zig": "e0ad6b488f6b5d48a526d55d1fdd3fba9ea267a697f4a53d3ee5d4cad539febd",
    "symbols.zig": "43bbdff55dc0787b17fa2f73cd6b183ebbaa640e999b4ca27276970e1d71d869",
}

# The sha256 of what the C programs under example/ print with the official compiler's library.
EXAMPLES = {
    "c-vt": "9504c1b2313a55ebd37aa7a185d42778bd80395f1298a6b68b03751e600150d8",
    "c-vt-build-info": "2e5546076f7673b950460f36bbe2e2be51f5f63329c04ff2fac4a431e4ffdef9",
    "c-vt-color-scheme": "c746410c993fe3a1672ae60aaee8dced2d6ad2ae6437290be26d252962388606",
    "c-vt-colors": "28dca4c3e837576b7be54e156d9d6c761754f252a5f559927d3bfe2cdf3bf9a0",
    "c-vt-compression": "5bf5b92a1d70c5e6100cf37afdc84f425b3ad8d4ffd04e0c3a81ebcac7f912c7",
    "c-vt-effects": "6a7945e8aceca6a5be5be17bb11647bc778e8b5363500ae9818a364a00217190",
    "c-vt-encode-focus": "06e579d4d73a5df25d3f36f6164d4ce0f50ec2f8dd10538af55f5f2169f88ac9",
    "c-vt-encode-key": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    "c-vt-encode-mouse": "a3b13722372377716453234d1c0075ac076ef517e4722cc7d51ff2d7b6f7acf9",
    "c-vt-formatter": "5f12574be2d63f24ce50073ab140e0981857a211694405e0648b1e97e84ac63f",
    "c-vt-grid-ref-tracked": "77d7e10d34798770aea1df4deb3ed17cf1a46746e77dba00b8ce151f13f0d8a7",
    "c-vt-grid-traverse": "32d031fed33dc79e0d144dc360f692acd0415dc8eca68e50f3f687847b9ab834",
    "c-vt-kitty-graphics": "3a501f5e359df49574d717e8651441e6e030e8c4a12001fdb9a945d51b7d076a",
    "c-vt-modes": "dbe214bf8a6118edef3c53f9c7895e04ad9ab681d210bba0f03acc447df114c0",
    "c-vt-paste": "b628032469f88515ab5adfd3a47186db6da61b8f5b0e92d946e774aecb0c45dc",
    "c-vt-render": "e62da382dbf312e5d3040c74bd1b1faa232d955d08130f1bc7ad9d62de4df809",
    "c-vt-search": "2b9c9a50c567ccb222943677ab49b32bc93929f993b0b6b667f87ece8c288396",
    "c-vt-selection": "4d6df8bf244012ee3c371a815cdfea580748803d94420f63639de968df959d5f",
    "c-vt-selection-gesture": "b3a9f9b2d2c3fb71492e87a2570903cfd104afcb15b21764bb4f56706a16625a",
    "c-vt-sgr": "c5b63207ad49f7cfd8cc52f0570f636b3e2aa951827ef92dd237b679361b56ab",
    "c-vt-size-report": "21531769705fb04e9e47639480764c068301d4b3a9189d375db43638dc99b905",
    "c-vt-snapshot": "26f077f7853b53f936200ce93638db56fbc841bcc7c04cd9dbf1e8b3a1da1932",
    "c-vt-static": "9504c1b2313a55ebd37aa7a185d42778bd80395f1298a6b68b03751e600150d8",
    "c-vt-stream": "ff676267996ba30fb1ab0fe16e483b2dac13297e9e73ad7b5e719af295f9c5e6",
}

WUFFS_FLAGS = ["-DWUFFS_CONFIG__MODULES"] + [
    f"-DWUFFS_CONFIG__MODULE__{m}"
    for m in ("AUX__BASE", "AUX__IMAGE", "BASE", "ADLER32", "CRC32", "DEFLATE", "JPEG", "PNG", "ZLIB")
] + ["-I", str(GHOSTTY / "pkg" / "wuffs" / "include"), "-I", str(WUFFS)]

# The options modules `zig build` writes, as far as the core reads them.
BUILD_OPTIONS = """\
pub const simd: bool = false;
"""
TERMINAL_OPTIONS = """\
pub const Artifact = enum(u1) {{ ghostty = 0, lib = 1 }};
pub const artifact: Artifact = .lib;
pub const c_abi: bool = {c_abi};
pub const oniguruma: bool = false;
pub const simd: bool = false;
pub const slow_runtime_safety: bool = true;
pub const tmux_control_mode: bool = false;
{features}
pub const version_string: []const u8 = "0.1.0-dev";
pub const version_major: usize = 0;
pub const version_minor: usize = 1;
pub const version_patch: usize = 0;
pub const version_pre: ?[]const u8 = "dev";
pub const version_build: ?[]const u8 = null;
"""
FEATURES = (
    "snapshot", "formatter", "selection", "search", "render_state", "input_encode", "color",
    "grid_introspection", "glyph_protocol", "kitty_graphics",
)

START = re.compile(r"^(\d+)/(\d+) (.*?)\.\.\.", re.M)
VERDICT = re.compile(r"(OK|SKIP|FAIL \([^)\n]*\)|FAIL)$", re.M)
SUMMARY = re.compile(r"^(?:All \d+ tests passed\.|\d+ passed; \d+ skipped; \d+ failed\.)", re.M)


class Build:
    """badc's runs, in a directory of their own, and the verdicts so far."""

    def __init__(self, badc: Path, work: Path, opt: str, jobs: int, verbose: bool) -> None:
        self.badc, self.work, self.verbose = badc, work, verbose
        self.verdicts = _expected.Verdicts()
        self.opt = [opt, "--verify-ssa", f"-j{jobs}"]
        # The programs get a home folder of their own, never the user's.
        home = work / "home"
        xdg = {f"XDG_{n}_HOME": str(home / n.lower()) for n in ("CACHE", "CONFIG", "DATA", "STATE")}
        # macOS keeps freed large blocks in the process, which doubles badc's footprint here.
        self.env = {**os.environ, "MallocLargeCache": "0", "HOME": str(home), **xdg}
        home.mkdir(parents=True, exist_ok=True)

    def run(self, argv: list[str], limit: float, cwd: Path) -> subprocess.CompletedProcess[str]:
        if self.verbose:
            print("+", " ".join(argv), flush=True)
        try:
            return subprocess.run(argv, cwd=cwd, env=self.env, stdin=subprocess.DEVNULL, capture_output=True,
                                  text=True, encoding="utf-8", errors="replace", timeout=limit)
        except subprocess.TimeoutExpired as e:
            out = (e.stdout or b"").decode("utf-8", "replace")
            err = (e.stderr or b"").decode("utf-8", "replace")
            return subprocess.CompletedProcess(argv, -1, out, err + f"\ntimed out after {limit:g} s\n")

    def compile(self, what: str, argv: list[str]) -> bool:
        t0 = time.monotonic()
        r = self.run([str(self.badc), "-q", *self.opt, *argv], BUILD_LIMIT, GHOSTTY)
        print(f"ghostty: {what}: rc={r.returncode} in {time.monotonic() - t0:.0f} s", flush=True)
        if r.returncode:
            print((r.stdout + r.stderr)[-4000:])
        return r.returncode == 0

    def zig(self, what: str, root: Path, modules: dict, out: Path, *extra: str) -> bool:
        """Build the program with the root module `root`. `modules` has the
        dependencies of each module by its path, the root's under None."""
        argv = [f"--zig-std={STD}", "--zig-mode=debug", *extra]
        argv += [f"--zig-dep={n}={p}" for n, p in modules[None].items()]
        for path, deps in modules.items():
            if path is not None:
                argv.append(f"--zig-module={path.parent.name}-{path.stem}={path}")
                argv += [f"--zig-dep={n}={p}" for n, p in deps.items()]
        return self.compile(what, [*argv, str(root), "-o", str(out)])


def uucode(tables: Path | None) -> dict:
    """The modules of the Unicode library, over the generated `tables`."""
    types, config, storage = (UUCODE / f"{n}.zig" for n in ("types", "config", "storage"))
    build_config = GHOSTTY / "src" / "build" / "uucode_config.zig"
    deps = {
        config: {"types.zig": types, "storage.zig": storage},
        storage: {"config.zig": config},
        build_config: {"config.zig": config, "storage.zig": storage},
    }
    if tables is not None:
        deps[UUCODE / "root.zig"] = {"types.zig": types, "config.zig": config, "tables": tables}
        deps[tables] = {"config.zig": config, "storage.zig": storage, "build_config": build_config}
    return deps


def generate(b: Build) -> bool:
    """The three tables, by the project's generators."""
    tables = b.work / "tables.zig"
    generators = [
        ("uucode_generate", UUCODE / "generate.zig", UUCODE.parent, "tables.zig", None),
        ("props-unigen", GHOSTTY / "src/unicode/props_uucode.zig", GHOSTTY, "props.zig", tables),
        ("symbols-unigen", GHOSTTY / "src/unicode/symbols_uucode.zig", GHOSTTY, "symbols.zig", tables),
    ]
    ok = True
    for name, root, cwd, output, over in generators:
        exe, out = b.work / (name + EXE), b.work / output
        modules = uucode(over)
        modules[None] = {"uucode": UUCODE / "root.zig"} if over else {
            "config.zig": UUCODE / "config.zig", "storage.zig": UUCODE / "storage.zig",
            "build_config": GHOSTTY / "src/build/uucode_config.zig"}
        built = b.zig(name, root, modules, exe)
        if built:
            r = b.run([str(exe), *([] if over else [str(out)])], BUILD_LIMIT, cwd)
            if over:
                out.write_text(r.stdout, encoding="utf-8", newline="\n")
            built = r.returncode == 0
        same = built and hashlib.sha256(out.read_bytes()).hexdigest() == TABLES[output]
        b.verdicts.add(output, same, note="" if same else "not what the official compiler's program writes")
        ok = ok and same
    return ok


def core(b: Build, name: str, c_abi: bool) -> dict:
    """The modules of the core `name`."""
    write = lambda n, text: (b.work / n).write_text(text, encoding="utf-8") and b.work / n  # noqa: E731
    features = "\n".join(f"pub const {f}: bool = true;" for f in FEATURES)
    terminal = write(f"{name}_options.zig", TERMINAL_OPTIONS.format(c_abi=str(c_abi).lower(), features=features))
    wuffs = GHOSTTY / "pkg/wuffs/src/main.zig"
    modules = uucode(b.work / "tables.zig")
    modules[None] = {
        "build_options": write("build_options.zig", BUILD_OPTIONS), "terminal_options": terminal,
        "unicode_tables": b.work / "props.zig", "symbols_tables": b.work / "symbols.zig",
        "uucode": UUCODE / "root.zig", "wuffs": wuffs,
    }
    modules[wuffs] = {"wuffs_c": b.work / "wuffs_c.h"}    # badc translates a C header
    modules[wuffs] |= {p.name: p for p in sorted((SRC / "pixels").glob("1x1*"))}
    return modules


def examples(b: Build) -> None:
    """Ghostty's C programs on the core as a static library, by what they print."""
    lib = b.work / "libghostty-vt.a"
    if not b.zig("the static library", GHOSTTY / "src/lib_vt.zig", core(b, "lib", c_abi=True), lib, "--ar", *WUFFS_FLAGS):
        b.verdicts.add("examples", False, note="the library does not build")
        return
    for name, want in EXAMPLES.items():
        exe = b.work / (name + EXE)
        built = b.compile(name, ["-I", str(GHOSTTY / "include"), str(GHOSTTY / "example" / name / "src/main.c"),
                                 str(lib), str(b.work / "wuffs.o"), "-o", str(exe)])
        r = b.run([str(exe)], 60, b.work) if built else None
        # A paste session has a random password.
        text = re.sub(r"pw=[A-Za-z0-9+/=]+", "pw=RANDOM", r.stdout) if r else ""
        same = r is not None and r.returncode == 0 and hashlib.sha256(text.encode()).hexdigest() == want
        b.verdicts.add(f"example {name}", same, note="" if same else f"exit {r.returncode if r else 'none'}, other output")
        if r and not same:
            print(f"ghostty: {name}: exit {r.returncode}\n{text[-1500:]}{r.stderr[-500:]}")


def program(b: Build, name: str, c_abi: bool) -> None:
    """Build the core's test program and take the verdict of each test."""
    exe = b.work / (name + EXE)
    built = b.zig(name, GHOSTTY / "src/lib_vt.zig", core(b, name, c_abi), exe,
                  "--zig-test", *WUFFS_FLAGS, str(b.work / "wuffs.o"))
    if not built:
        b.verdicts.add(name, False, note="does not build")
        return
    t0 = time.monotonic()
    r = b.run([str(exe), "--seed=0x1234"], TEST_LIMIT, GHOSTTY)
    secs = time.monotonic() - t0
    text = r.stderr.replace("\r\n", "\n")
    marks = list(START.finditer(text))
    files: dict[str, Counter[str]] = {}
    for i, m in enumerate(marks):
        end = marks[i + 1].start() if i + 1 < len(marks) else len(text)
        v = VERDICT.search(text, m.end(), end)
        verdict = v.group(1) if v else "no verdict"
        test = m.group(3)
        if verdict not in ("OK", "SKIP"):
            print(f"ghostty: {name}: {test}: {verdict}\n{text[m.end():end][:2000]}")
        files.setdefault(re.split(r"\.(?:decl)?test[._]", test)[0], Counter())[verdict] += 1
    for file, n in files.items():
        failed = n.total() - n["OK"] - n["SKIP"]
        b.verdicts.add(f"{name} {file}: {n['OK']} pass, {n['SKIP']} skip", not failed, note=f"{failed} fail")
    complete = r.returncode == 0 and SUMMARY.search(text) is not None
    b.verdicts.add(name, complete, secs, TEST_LIMIT, "" if complete else f"exit {r.returncode}")
    passed, total = (sum(n["OK"] for n in files.values()), int(marks[0].group(2)) if marks else 0)
    print(f"ghostty: {name}: {passed} of {total} tests pass in {secs:.0f} s", flush=True)
    if not complete:
        print(text[-3000:])


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--badc", type=Path, default=os.environ.get("BADC"))
    ap.add_argument("--zig-library", action="store_true", help="test the core without its C interface, too")
    ap.add_argument("-O0", dest="opt", action="store_const", const="-O0", default="-O",
                    help="without the optimizer")
    ap.add_argument("-j", "--jobs", type=int, default=4, help="the compiler's threads (4)")
    ap.add_argument("--record", action="store_true", help="write the host's expected list")
    ap.add_argument("--work", type=Path, help="keep the build in this directory")
    ap.add_argument("-v", "--verbose", action="store_true")
    args = ap.parse_args(argv)
    badc = Path(args.badc or REPO_ROOT / "target" / "release" / f"badc{EXE}").resolve()
    if not badc.is_file():
        sys.exit(f"ghostty: no compiler at {badc}; build it with --features \"full zig\" or set BADC")
    ghostty_setup.main(["-v"] if args.verbose else [])
    with tempfile.TemporaryDirectory(prefix="badc-ghostty-") as tmp:
        work = (args.work or Path(tmp)).resolve()
        work.mkdir(parents=True, exist_ok=True)
        b = Build(badc, work, args.opt, args.jobs, args.verbose)
        (b.work / "wuffs_c.h").write_text("#include <wuffs-v0.4.c>\n", encoding="utf-8")
        ok = generate(b)
        ok = ok and b.compile("the image library", [
            "-c", "-DWUFFS_IMPLEMENTATION", *WUFFS_FLAGS, str(WUFFS / "wuffs-v0.4.c"),
            "-o", str(b.work / "wuffs.o")])
        if ok:
            examples(b)
            program(b, "vt-c", c_abi=True)
            if args.zig_library:
                program(b, "vt", c_abi=False)
        ran = lambda key: args.zig_library or key.split()[0] != "vt"  # noqa: E731
        # Everything here passes with the official compiler, so a list has no failures to leave out.
        complete = ok and all(b.verdicts.passed.values())
        if args.record and not complete:
            print("ghostty: FAIL: a run with a failure is not recorded")
        same = _expected.judge("ghostty", DEMO_DIR, b.verdicts, args.record and complete, scope=ran)
        return 0 if complete and same else 1


if __name__ == "__main__":
    sys.exit(main())
