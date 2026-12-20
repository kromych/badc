#!/usr/bin/env python3
"""Build DOOM (doomgeneric) with the reference C compiler and with badc, run
the attract-mode demos headless, and compare the frames.

Pipeline:
  - ``setup.py`` fetches the pinned doomgeneric tree and Freedoom's
    ``freedoom1.wad`` under ``.cache/``.
  - The 79 units of doomgeneric's Makefile, without a platform backend, plus
    ``headless.c`` (no window, no sound, a simulated clock, one hash line per
    frame) and ``heap.c`` (an arena at a fixed address, which serves the
    game's malloc family, renamed by the force-included ``heap.h``), are built
    at 320x200 four ways: the reference compiler at its lowest and its -O2
    level, and badc at -O0 and -O. The reference is ``cc`` on POSIX and
    MSVC's ``cl`` on Windows.
  - Each image runs the attract loop for ``FRAMES`` frames: the title, then
    DEMO1 (E1M6) to frame 7324, the credits, DEMO2 (E2M4) to 14680, a page,
    DEMO3 (E3M9) to 20996 and DEMO4 (E4M6) to 24169.
  - The reference's two levels have to agree with each other; otherwise the
    smoke reports the reference as nondeterministic and fails. Then each badc
    build has to match the reference frame for frame. A mismatch names the
    first differing frame with its demo, map and gametic, and writes that
    frame from both images as PPM files under ``.cache/mismatch/``.

badc builds with ``--gnu -fwrapv``: ``--gnu`` gives it the identity ``cc``
reports, under which doomgeneric packs its WAD structures, and ``-fwrapv``
defines the signed overflow DOOM's arithmetic performs; the POSIX reference
takes ``-fwrapv`` as well.

Override the badc binary via the ``BADC`` env var (default:
``target/release/badc``) and the frame count via ``--frames``.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

DOOM_DIR = Path(__file__).resolve().parent
REPO_ROOT = DOOM_DIR.parent.parent
CACHE = DOOM_DIR / ".cache"
SRC = CACHE / "doomgeneric"
WAD = CACHE / "freedoom1.wad"
MISMATCH = CACHE / "mismatch"
HEAP_C = DOOM_DIR / "heap.c"
HEAP_H = DOOM_DIR / "heap.h"
WIN = sys.platform == "win32"
EXE = ".exe" if WIN else ""

# doomgeneric's Makefile list, without its platform backend.
UNITS = """dummy am_map doomdef doomstat dstrings d_event d_items d_iwad d_loop d_main
d_mode d_net f_finale f_wipe g_game hu_lib hu_stuff info i_cdmus i_endoom i_joystick
i_scale i_sound i_system i_timer memio m_argv m_bbox m_cheat m_config m_controls
m_fixed m_menu m_misc m_random p_ceilng p_doors p_enemy p_floor p_inter p_lights
p_map p_maputl p_mobj p_plats p_pspr p_saveg p_setup p_sight p_spec p_switch
p_telept p_tick p_user r_bsp r_data r_draw r_main r_plane r_segs r_sky r_things
sha1 sounds statdump st_lib st_stuff s_sound tables v_video wi_stuff w_checksum
w_file w_main w_wad z_zone w_file_stdc i_input i_video doomgeneric""".split()

DEFINES = ["DOOMGENERIC_RESX=320", "DOOMGENERIC_RESY=200"]
FRAMES = 24200
# On the gate's lanes a run takes 6 to 30 s and a whole build 1 to 21 s.
RUN_TIMEOUT = 300
TOOL_TIMEOUT = 300
# What the hash line's demosequence field shows (D_DoAdvanceDemo).
SEQUENCE = {0: "the title page", 1: "DEMO1", 2: "the credits page", 3: "DEMO2",
            4: "a page", 5: "DEMO3", 6: "DEMO4"}

def fail(step: str, detail: str = "") -> None:
    tail = f"\n{detail[-3000:]}" if detail else ""
    print(f"smoke FAIL: {step}{tail}", file=sys.stderr)
    sys.exit(1)


def resolve_badc() -> Path:
    env = os.environ.get("BADC")
    p = Path(env) if env else REPO_ROOT / "target" / "release" / f"badc{EXE}"
    if not p.is_file():
        sys.exit(f"smoke: badc not built at {p} -- run `cargo build --release --features full`")
    return p


class Build:
    """One configuration: the commands that compile a unit and link the image."""

    def __init__(self, label: str, cc: list[str], cflags: list[str], env=None):
        self.label, self.cc, self.cflags, self.env = label, cc, cflags, env
        self.msvc = cc[0].endswith("cl.exe")
        self.obj = ".obj" if self.msvc else ".o"

    def compile(self, src: Path, obj: Path) -> list[str]:
        """The game's units and headless.c take heap.h ahead of their text."""
        heap = [] if src == HEAP_C else [HEAP_H]
        if self.msvc:
            return [*self.cc, *self.cflags, *(f"/D{d}" for d in DEFINES), f"/I{SRC}",
                    *(f"/FI{h}" for h in heap), "/c", str(src), f"/Fo{obj}"]
        return [*self.cc, *self.cflags, *(f"-D{d}" for d in DEFINES), "-I", str(SRC),
                *(a for h in heap for a in ("-include", str(h))), "-c", str(src), "-o", str(obj)]

    def link(self, objs: list[Path], exe: Path) -> list[str]:
        # I_Error's message box is user32's MessageBoxW.
        if self.msvc:
            return [*self.cc, "/MD", *map(str, objs), "user32.lib", f"/Fe{exe}"]
        return [*self.cc, "-o", str(exe), *map(str, objs), "-luser32" if WIN else "-lm"]


def reference() -> tuple[list[Build], str]:
    """The reference compiler's two levels, and its name."""
    if not WIN:
        cc = shutil.which("cc")
        if cc is None:
            fail("reference build: no host C compiler (cc) on PATH")
        flags = ["-w", "-fwrapv"]
        return [Build("ref-O0", [cc], ["-O0", *flags]), Build("ref-O2", [cc], ["-O2", *flags])], cc
    sys.path.insert(0, str(DOOM_DIR.parent))
    import _win_kits

    target = "windows-arm64" if platform.machine().upper() == "ARM64" else "windows-x64"
    kits, vc = _win_kits.sdk_dirs(target), _win_kits.msvc_tools(target)
    if kits is None or vc is None:
        fail("reference build: no Windows SDK or MSVC tools; set BADC_WINDOWS_KITS / BADC_MSVC_TOOLS")
    arch = _win_kits.ARCH[target]
    host = "Hostarm64" if arch == "arm64" else "Hostx64"
    cl = vc / "bin" / host / arch / "cl.exe"
    env = {k: v for k, v in os.environ.items() if k not in ("INCLUDE", "LIB", "LIBPATH", "CL", "_CL_")}
    env["INCLUDE"] = ";".join(map(str, [vc / "include", *kits[1]]))
    env["LIB"] = ";".join(map(str, [vc / "lib" / arch, *kits[2]]))
    flags = ["/nologo", "/MD", "/W0", "/D_CRT_SECURE_NO_WARNINGS"]
    return [Build("ref-O0", [str(cl)], ["/Od", *flags], env),
            Build("ref-O2", [str(cl)], ["/O2", *flags], env)], str(cl)


def tool(b: Build, step: str, cmd: list[str], cwd: Path) -> None:
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, errors="replace", env=b.env,
                           cwd=cwd, timeout=TOOL_TIMEOUT)
    except subprocess.TimeoutExpired:
        fail(f"[{b.label}] {step}: did not finish in {TOOL_TIMEOUT}s")
    if r.returncode != 0:
        fail(f"[{b.label}] {step}: exit {r.returncode}", r.stdout + r.stderr)


def build(b: Build, work: Path) -> tuple[Path, float]:
    """Compile every unit and link; the image and the seconds it took."""
    start = time.monotonic()
    objdir = work / b.label
    objdir.mkdir(parents=True)
    srcs = [SRC / f"{u}.c" for u in UNITS] + [DOOM_DIR / "headless.c", HEAP_C]
    objs = []
    for src in srcs:
        obj = objdir / f"{src.stem}{b.obj}"
        tool(b, f"compile {src.name}", b.compile(src, obj), objdir)
        objs.append(obj)
    exe = work / f"doom-{b.label}{EXE}"
    tool(b, "link", b.link(objs, exe), objdir)
    return exe, time.monotonic() - start


def run(label: str, exe: Path, rundir: Path, frames: int, ppm: int | None = None) -> float:
    """Run the attract loop for `frames` frames in a fresh `rundir`; its seconds."""
    if rundir.exists():
        shutil.rmtree(rundir)
    rundir.mkdir(parents=True)
    cmd = [str(exe), "-iwad", str(WAD), "-hl-frames", str(frames), "-hl-out", "hashes.txt"]
    if ppm is not None:
        cmd += ["-hl-ppm", str(ppm)]
    env = {k: v for k, v in os.environ.items() if k not in ("DOOMWADDIR", "DOOMWADPATH")}
    start = time.monotonic()
    with (rundir / "stdout.txt").open("w") as out:
        try:
            r = subprocess.run(cmd, cwd=rundir, stdout=out, stderr=subprocess.STDOUT, env=env,
                               timeout=RUN_TIMEOUT)
        except subprocess.TimeoutExpired:
            fail(f"[{label}] {frames} frames did not finish in {RUN_TIMEOUT}s")
    secs = time.monotonic() - start
    if r.returncode != 0:
        fail(f"[{label}] exited {r.returncode}",
             (rundir / "stdout.txt").read_text(errors="replace"))
    return secs


def frames_of(rundir: Path) -> list[str]:
    return (rundir / "hashes.txt").read_text().splitlines()


def describe(line: str) -> str:
    """`DEMO2, map E2M4, gametic 5123` for a hash line."""
    f = dict(w.split("=", 1) for w in line.split()[2:] if "=" in w)
    level = line.split()[5]
    where = SEQUENCE.get(int(f.get("seq", -1)), f"demosequence {f.get('seq')}")
    level = "no map loaded" if level == "e0m0" else f"map {level.upper()}"
    return f"{where}, {level}, gametic {f.get('tic')}"


def compare(a: tuple[str, Path, Path], b: tuple[str, Path, Path], frames: int, why: str) -> None:
    """Fail at the first frame where the runs of `a` and `b` differ, with
    that frame written as PPM from both images."""
    (la, exe_a, run_a), (lb, exe_b, run_b) = a, b
    fa, fb = frames_of(run_a), frames_of(run_b)
    for n in (len(fa), len(fb)):
        if n != frames:
            fail(f"{la} / {lb}: {n} hash lines, expected {frames}")
    i = next((i for i, (x, y) in enumerate(zip(fa, fb)) if x != y), None)
    if i is None:
        return
    shots = []
    for label, exe in ((la, exe_a), (lb, exe_b)):
        out = MISMATCH / label
        run(label, exe, out, i + 1, ppm=i)
        shots.append(str(out / f"frame_{i:05d}.ppm"))
    fail(f"{why}: frame {i} differs, at {describe(fa[i])}",
         f"{la}: {fa[i]}\n{lb}: {fb[i]}\n"
         f"previous frame: {fa[i - 1] if i else '(none)'}\n"
         f"frame {i} written to {shots[0]} and {shots[1]}")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--frames", type=int, default=FRAMES, help=f"frames per run (default {FRAMES})")
    ap.add_argument("--jobs", type=int, default=2, help="images built and run at a time")
    args = ap.parse_args()
    start = time.monotonic()
    badc = resolve_badc()
    if subprocess.run([sys.executable, str(DOOM_DIR / "setup.py")]).returncode != 0:
        fail("setup.py")
    refs, ref_name = reference()
    gnu = ["--gnu", "-fwrapv", "-q"]
    builds = [*refs, Build("badc-O0", [str(badc)], ["-O0", *gnu]),
              Build("badc-O", [str(badc)], ["-O", *gnu])]
    if MISMATCH.exists():
        shutil.rmtree(MISMATCH)

    with tempfile.TemporaryDirectory(prefix="doom-smoke-") as work_str:
        work = Path(work_str)

        def build_and_run(b: Build) -> tuple[str, Path, Path, float, float]:
            exe, build_s = build(b, work)
            rundir = work / f"run-{b.label}"
            return b.label, exe, rundir, build_s, run(b.label, exe, rundir, args.frames)

        with concurrent.futures.ThreadPoolExecutor(max_workers=args.jobs) as pool:
            done = list(pool.map(build_and_run, builds))
        for label, _, _, build_s, run_s in done:
            print(f"doom [{label}]: built in {build_s:.1f}s, {args.frames} frames in {run_s:.1f}s")
        runs = {label: (label, exe, rundir) for label, exe, rundir, _, _ in done}
        compare(runs["ref-O0"], runs["ref-O2"], args.frames,
                f"the reference ({ref_name}) is nondeterministic: its -O0 and -O2 builds disagree")
        for label in ("badc-O0", "badc-O"):
            compare(runs[label], runs["ref-O2"], args.frames, f"[{label}] differs from the reference")
            print(f"smoke OK [{label}]: {args.frames} frames match ref-O2 ({ref_name})")
    print(f"doom smoke OK ({time.monotonic() - start:.1f}s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
