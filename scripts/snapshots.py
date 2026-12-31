#!/usr/bin/env python3
"""Regenerate the per-fixture SSA + asm snapshots under tests/snapshots/.

For every `.c` file under `tests/fixtures/c/`, this writes three files:

  tests/snapshots/ssa/<name>.ssa            -- target-independent SSA dump
  tests/snapshots/asm/<name>.x64.asm        -- linux-x64 disassembly
  tests/snapshots/asm/<name>.aarch64.asm    -- linux-aarch64 disassembly

The asm is normalized through `objdump --disassemble --no-show-raw-insn
--no-addresses` so per-emit byte-offset shifts don't churn the snapshot
for cosmetic reasons. Cross-arch ELFs are produced via `badc
--target=linux-{x64,aarch64}` and disassembled with the host objdump
(llvm-objdump on macOS, GNU objdump on Linux, both handle either ELF
class).

A fixture may pin extra badc flags for its snapshots with a leading
`// snapshot-flags: ...` comment (e.g. `-c -mcmodel=kernel` for a form
only a relocatable object shows). The flags apply to the SSA and every
asm emission; a target that rejects them drops that snapshot. A
`// snapshot-flags(<target>): ...` line adds flags for that target's
emission only; the SSA dump is linux-x64's. With `-c`
the object is disassembled with relocations shown (`-r`), which is where
the addressing form of an unresolved reference is visible.

Fixtures that fail to compile (missing headers in the stripped fixture
form, etc.) are logged but don't fail the run.

`--check` follows the regeneration with a git comparison against the
commit, failing on added, removed and modified snapshots alike.

`--frame-sizes` reports the static stack bytes the corpus reserves, and
with `--against REV` diffs that against the snapshots committed at REV.

`--budget` reports the corpus access ratios and fails when the
callee-saved entry/exit traffic per function is over its ceiling; a
`--check` run ends with the same test. A fixture with a
`// snapshot-budget: exempt` line is left out of the ratios.
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def repo_root() -> Path:
    out = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"],
        capture_output=True,
        text=True,
    )
    if out.returncode == 0:
        return Path(out.stdout.strip())
    # An rsync/tar export of the tree carries no .git; the script's own
    # location fixes the root.
    return Path(__file__).resolve().parents[1]


def ensure_badc(root: Path, given: Path | None) -> Path:
    # A binary the caller names is taken as is: CI builds one per runner
    # from the same commit and shares it. Otherwise always rebuild: a
    # stale binary compiles a fixture it does not understand as a skip,
    # and a skip unlinks that fixture's snapshots, so the run reports no
    # drift while removing content. The CLI needs `full`; without it the
    # build leaves whatever binary was there.
    if given is not None:
        if not given.is_file():
            raise SystemExit(f"[snapshots] --badc {given}: not a file")
        return given.resolve()
    # The binary cargo builds: under CARGO_TARGET_DIR when that is set.
    badc = root / os.environ.get("CARGO_TARGET_DIR", "target") / "release" / "badc"
    print("[snapshots] building badc release...", flush=True)
    subprocess.run(
        ["cargo", "build", "--release", "--quiet", "--features", "full"],
        cwd=root,
        check=True,
    )
    return badc


TARGETS = [("x64", "linux-x64"), ("aarch64", "linux-aarch64")]
OBJDUMP_FLAGS = ["--disassemble", "--no-show-raw-insn", "--no-addresses"]


# objdump's disassembly bakes in several forms of absolute addresses
# that shift on any earlier-code reflow even when the local emit is
# unchanged. Each regex below rewrites one form to a stable token so a
# diff line surfaces only when the actual mnemonic / operand mix
# changes.
ASM_NORMALIZATION_RULES: tuple[tuple[re.Pattern[str], str], ...] = (
    # `callq 0x4002dc <.text+0xbc>` and similar: branch / call operand
    # followed by an `<symbol+offset>` annotation. Both halves shift in
    # lock-step on any earlier reflow. Both halves sit on one line: the
    # separator must not cross a newline, or an immediate at the end of
    # one instruction plus the `<symbol>:` label opening the next
    # function match as a pair and the label is dropped.
    (re.compile(r"0x[0-9a-fA-F]+[ \t]+<[^>\n]+>"), "<addr>"),
    # `callq *0xfe89(%rip)           # 0x4100c0`: trailing absolute
    # annotation appended after a RIP-relative computation. objdump
    # writes a space after the `#` of a comment and none after the `#`
    # of an aarch64 immediate, which separates the two forms whatever
    # column the operands leave the comment in.
    (re.compile(r"\s+#\s+0x[0-9a-fA-F]+\s*$", re.MULTILINE), ""),
    # `0xfe89(%rip)`: x86_64 RIP-relative addressing. The offset is
    # measured from the next instruction's address and shifts whenever
    # any earlier code or .rodata moves.
    (re.compile(r"0x[0-9a-fA-F]+\(%rip\)"), "<rip>"),
    # objdump pads the comment after an operand to a column its own text
    # sets, so once the offset reads `<rip>` the padding measures nothing
    # but the displacement's digit count: one space separates the two.
    (re.compile(r"(<rip>[^\n#]*?)[ \t]+#"), r"\1 #"),
    # Bytes of .text objdump does not decode -- data the unit put there --
    # print after their absolute address, right-aligned, --no-addresses
    # notwithstanding: `  400540: 04 04 ...` or `  4005b8: b8 fe ff ff`.
    (
        re.compile(r"^[ \t]*[0-9a-f]+:(?=(?: [0-9a-f]{2})+(?:[ \t]|$))", re.MULTILINE),
        "  <addr>:",
    ),
    # aarch64 ADRP / load-symbol pairs: `adrp x16, 0x410000` then
    # `ldr x16, [x16, #0xc0]`. The page address + offset together name
    # a fixed symbol; treat the pair as a single placeholder.
    (re.compile(r"adrp(\s+\w+,)\s+0x[0-9a-fA-F]+"), r"adrp\1 <page>"),
    # aarch64 ADRP / ADD address materialization: `adrp x0, <page>`
    # then `add x0, x0, #0x958`. The `add` immediate is the low 12
    # bits of the same materialized address the (already-normalized)
    # ADRP names, so it is layout-dependent in lock-step with the
    # page. An `add` that reuses the ADRP's destination register on
    # the next line is always this pattern, never arithmetic, so the
    # immediate carries no codegen signal and is normalized to keep
    # the snapshot stable against any earlier reflow.
    #
    # The ADRP operand reads `<addr>` rather than `<page>` when the
    # disassembler resolved the page to a symbol, since the `<addr>`
    # rule above consumes the address and its `<symbol>` comment
    # together. Both spellings introduce the same pair.
    (
        re.compile(
            r"(adrp\s+(\w+),\s+<(?:page|addr)>\n\s*add\s+\2,\s+\2,\s+)"
            r"#0x[0-9a-fA-F]+"
        ),
        r"\1<lo12>",
    ),
    # aarch64 ADRP / LDR slot load: `adrp x0, <page>` then
    # `ldr x0, [x0, #0xd0]`. Same argument as the `add` form -- the
    # offset is the low 12 bits of the address the ADRP names, so it
    # shifts with any earlier reflow and carries no codegen signal.
    (
        re.compile(
            r"(adrp\s+(\w+),\s+<(?:page|addr)>\n\s*ldr\s+\2,\s+\[\2,\s+)"
            r"#0x[0-9a-fA-F]+(\])"
        ),
        r"\1<lo12>\3",
    ),
    # The x86_64 runtime entry stub passes the image-base-relative offset
    # of `__c5_entry` to the startup helper through `movl $off, %esi`,
    # right after `movq %rsp, %rdi`. That offset is a whole-image layout
    # value: it shifts whenever anything ahead of .text changes size,
    # including the host-dependent `.gnu.version_r` (a macOS cross-build
    # omits the glibc Verneed a native Linux build reads from the host
    # libc and emits). Anchored on the stub's `rdi`/`esi` pair so it never
    # matches an ordinary `%esi` load, it carries no codegen signal.
    (
        re.compile(r"(movq\s+%rsp,\s+%rdi\n\s+movl\s+)\$0x[0-9a-fA-F]+(,\s+%esi).*"),
        r"\1$<entry_off>\2",
    ),
    # The aarch64 stub passes the same offset in `x1`, right after `mov
    # x0, sp`, as a `mov`/`movk` pair. Same layout value, same absence of
    # codegen signal. `mov x0, sp` alone also starts ordinary sequences
    # that load `x1` with a real constant, so the trailing `movk` is part
    # of the anchor.
    (
        re.compile(
            r"(mov\s+x0,\s+sp\n\s+mov\s+x1,\s+)#0x[0-9a-fA-F]+.*"
            r"(\n\s+movk\s+x1,\s+#0x0,\s+lsl\s+#16)"
        ),
        r"\1<entry_off>\2",
    ),
)


# The fill that aligns the next function's entry: no-ops after a function's
# last instruction, a return or an unconditional jump or trap, up to the
# blank line before the next symbol. It belongs to no function (a symbol's
# size covers its code only), and its length follows every change to the
# function's size, so it carries no codegen signal.
ENTRY_FILL_RE = re.compile(
    r"(\n[ \t]*(?:retq?|ud2|brk\b[^\n]*|b[r]?\b[^\n]*|jmp[q]?\b[^\n]*)\n)"
    r"(?:[ \t]*(?:nop[wl]?|data16\b[^\n]*nop[wl]?|xchg[w]?\s+%ax,\s*%ax)\b[^\n]*\n)+"
    r"(?=\n|\Z)"
)


def normalize_asm(text: str) -> str:
    for pattern, replacement in ASM_NORMALIZATION_RULES:
        text = pattern.sub(replacement, text)
    return ENTRY_FILL_RE.sub(r"\1", text)


SNAPSHOT_FLAGS_RE = re.compile(
    r"^//\s*snapshot-flags(?:\(([\w-]+)\))?:\s*(.+?)\s*$", re.MULTILINE
)


def fixture_flags(src: Path, target: str) -> list[str]:
    flags: list[str] = []
    for m in SNAPSHOT_FLAGS_RE.finditer(src.read_text(errors="replace")):
        if m.group(1) in (None, target):
            flags += m.group(2).split()
    return flags


def emit_ssa(badc: Path, src: Path, dst: Path, tmp_bin: Path, root: Path) -> bool:
    # Pin the cross-target so the SSA dump's register allocation is
    # host-independent (the docstring at the top of this file calls
    # the dump target-independent; without --target the host's
    # default arch leaks into the snapshot register names, which
    # then diff between macOS aarch64 hosts and Linux x86_64 CI).
    # Pass the source path relative to the repo root (with cwd=root)
    # so `__FILE__` in an `assert` embeds a checkout-independent path
    # into `.data`; an absolute path bakes the checkout prefix into
    # the segment and drifts the snapshot across differently-named
    # trees.
    rel = src.relative_to(root)
    proc = subprocess.run(
        [
            str(badc),
            "-q",
            "-O",
            "--target=linux-x64",
            "--dump-ssa",
            *fixture_flags(src, "linux-x64"),
            "-o",
            str(tmp_bin),
            str(rel),
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
        cwd=root,
    )
    # `--target=<arch>` emits a cross-host advisory on stderr only
    # when the target arch differs from the host arch. The line is
    # host-conditional and would split snapshots by host; drop it.
    # Diagnostic lines also embed the absolute fixture path
    # (`/Volumes/src/...` on macOS, `/home/runner/work/...` on
    # CI). Rewrite any reference to the fixture itself down to
    # the bare filename so the snapshot is stable.
    text = proc.stderr.decode("utf-8", errors="replace")
    text = "\n".join(
        line for line in text.splitlines()
        if "[B7009]" not in line
    )
    text = text.replace(str(src.relative_to(root)), src.name).replace(str(src), src.name)
    if text and not text.endswith("\n"):
        text += "\n"
    dst.write_text(text)
    return proc.returncode == 0


def fixture_text_ranges(map_path: Path, source: str) -> list[tuple[int, int]] | None:
    """Return the `.text` address ranges a snapshot shows: the badc link
    map's rows up to the end of the last contribution it attributes to
    `source`, the path the fixture was compiled from, less the rows of
    the other inputs and the fill after each. The snapshot keeps to the
    writer's entry stub and the fixture's own code: the runtime and the
    pool every image shares would otherwise churn the whole tree on any
    runtime edit, wherever the link places them.

    The fixture's rows are selected by name rather than the other inputs
    excluded by theirs, so the runtime's and the pool's labels need not be
    enumerated here. None when the map is missing or names no
    contribution from `source`.
    """
    try:
        text = map_path.read_text()
    except OSError:
        return None
    in_text = False
    # (start, size, input), the input None for a fill row.
    rows: list[tuple[int, int, str | None]] = []
    for line in text.splitlines():
        if re.match(r"\.text\s+0x", line):
            in_text = True
            continue
        if not in_text:
            continue
        if not line.strip() or not line.startswith(" "):
            break
        fill = re.match(r"\s+\*fill\*\s+0x([0-9a-fA-F]+)\s+0x([0-9a-fA-F]+)", line)
        if fill:
            rows.append((int(fill.group(1), 16), int(fill.group(2), 16), None))
            continue
        # A contribution is `[name] 0xaddr 0xsize input`, with the name
        # wrapped onto its own line when long; symbol rows carry no size
        # and don't match.
        m = re.match(r"\s+(?:\S+\s+)?0x([0-9a-fA-F]+)\s+0x([0-9a-fA-F]+)\s+(\S+)\s*$", line)
        if m:
            rows.append((int(m.group(1), 16), int(m.group(2), 16), m.group(3)))
    ends = [start + size for start, size, who in rows if who == source]
    if not ends:
        return None
    stop = max(ends)
    ranges: list[tuple[int, int]] = []
    keep = True
    for start, size, who in rows:
        if start >= stop:
            break
        if who is not None:
            keep = who in (source, "<internal>")
        if not keep:
            continue
        end = min(start + size, stop)
        if ranges and ranges[-1][1] == start:
            ranges[-1] = (ranges[-1][0], end)
        else:
            ranges.append((start, end))
    return ranges


def emit_asm(badc: Path, src: Path, dst: Path, tmp_bin: Path, target: str, root: Path) -> bool:
    # Relative source path + cwd=root: keep `__FILE__` checkout-independent
    # (see emit_ssa).
    flags = fixture_flags(src, target)
    # `-Map` records where each input's .text lies; `-c` produces no link
    # and takes no map (an object carries no runtime).
    map_path = tmp_bin.with_suffix(".map")
    map_flags = [] if "-c" in flags else [f"-Map={map_path}"]
    rel = str(src.relative_to(root))
    proc = subprocess.run(
        [str(badc), "-q", "-O", f"--target={target}", *flags, *map_flags,
         "-o", str(tmp_bin), rel],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        cwd=root,
    )
    if proc.returncode != 0:
        return False
    ranges = None if "-c" in flags else fixture_text_ranges(map_path, rel)
    # One disassembly per range; the first runs from the section start, as
    # a whole-section listing does, and the later ones drop the header.
    windows: list[list[str]] = [[]]
    if ranges:
        windows = [[f"--stop-address=0x{ranges[0][1]:x}"]]
        windows += [
            [f"--start-address=0x{start:x}", f"--stop-address=0x{end:x}"]
            for start, end in ranges[1:]
        ]
    if "-c" in flags:
        windows[0].append("-r")
    # llvm-objdump's output text differs from GNU objdump's enough that
    # snapshots taken with one cannot match the other (mnemonic spelling,
    # operand syntax, header line shape). Prefer llvm-objdump everywhere
    # so the snapshot tree is determined by `badc`'s output rather than
    # the host's binutils choice. Fall back to plain `objdump` for hosts
    # that ship only the GNU form.
    tool = "llvm-objdump" if shutil.which("llvm-objdump") else "objdump"
    text = ""
    for i, extra in enumerate(windows):
        proc = subprocess.run(
            [tool, *OBJDUMP_FLAGS, *extra, str(tmp_bin)],
            capture_output=True,
            check=False,
        )
        out = proc.stdout.decode("utf-8", errors="replace")
        if i > 0:
            out = out.split("Disassembly of section .text:\n", 1)[-1]
        text += out
    # objdump's header line bakes in the binary path, which churns the
    # snapshot every run because the temp dir name varies. Replace the
    # path with the snapshot's stable name.
    text = text.replace(str(tmp_bin), dst.stem)
    text = normalize_asm(text)
    dst.write_text(text)
    return True


def regenerate(root: Path, only: list[str] | None, given: Path | None) -> int:
    badc = ensure_badc(root, given)
    fixtures_dir = root / "tests" / "fixtures" / "c"
    snap_root = root / "tests" / "snapshots"
    (snap_root / "ssa").mkdir(parents=True, exist_ok=True)
    (snap_root / "asm").mkdir(parents=True, exist_ok=True)

    sources = sorted(fixtures_dir.glob("*.c"))
    if only:
        wanted = {n if n.endswith(".c") else n + ".c" for n in only}
        sources = [s for s in sources if s.name in wanted]

    written = 0
    skipped: list[str] = []
    regressed: list[str] = []
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td) / "bin"
        for src in sources:
            name = src.stem
            ssa_path = snap_root / "ssa" / f"{name}.ssa"
            asm_paths = [snap_root / "asm" / f"{name}.{suffix}.asm" for suffix, _ in TARGETS]
            had_snapshots = ssa_path.exists() or any(p.exists() for p in asm_paths)
            ok = emit_ssa(badc, src, ssa_path, tmp, root)
            if not ok:
                # A fixture that never had snapshots cannot build here --
                # a negative test, or asm for another architecture. One
                # that HAD them and now fails is a regression, and
                # unlinking would report it as no drift at all.
                if had_snapshots:
                    regressed.append(name)
                    continue
                ssa_path.unlink(missing_ok=True)
                for p in asm_paths:
                    p.unlink(missing_ok=True)
                skipped.append(name)
                continue
            for suffix, target in TARGETS:
                asm_path = snap_root / "asm" / f"{name}.{suffix}.asm"
                if not emit_asm(badc, src, asm_path, tmp, target, root):
                    asm_path.unlink(missing_ok=True)
            written += 1

    print(f"[snapshots] wrote {written} fixtures, skipped {len(skipped)}")
    if skipped:
        for s in skipped:
            print(f"[snapshots] skip {s}")
    if regressed:
        for r in regressed:
            print(f"[snapshots] ERROR {r}: had snapshots and no longer compiles")
        raise SystemExit(1)
    return 0


CHECK_DIFF_LINES = 200


def check_clean(root: Path) -> int:
    """Fail when the regeneration left `tests/snapshots/` differing from
    the commit.

    `git diff` reports tracked files only, so a fixture added without its
    snapshots -- whose regeneration writes untracked files -- reads as
    clean. `git status --porcelain` reports both, and the three cases get
    separate messages because they take different actions. Fixtures that
    produce no code take no snapshots and are skipped by design, so the
    rule is on the generator's output rather than on a fixture count.
    """
    out = subprocess.run(
        ["git", "status", "--porcelain", "-uall", "--", "tests/snapshots"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    added: list[str] = []
    removed: list[str] = []
    modified: list[str] = []
    for line in out.splitlines():
        status, path = line[:2], line[3:]
        if status == "??":
            added.append(path)
        elif "D" in status:
            removed.append(path)
        else:
            modified.append(path)
    for label, paths in (
        ("produced but not committed (a fixture was added without its "
         "snapshots; commit them)", added),
        ("committed but no longer produced (the fixture is gone or no "
         "longer compiles; remove them)", removed),
        ("differ from the committed copy (compiler output changed)", modified),
    ):
        if not paths:
            continue
        print(f"[snapshots] {len(paths)} snapshot(s) {label}:")
        for p in paths[:40]:
            print(f"  {p}")
    if modified:
        diff = subprocess.run(
            ["git", "--no-pager", "diff", "--", "tests/snapshots"],
            cwd=root,
            capture_output=True,
            text=True,
        ).stdout.splitlines()
        for line in diff[:CHECK_DIFF_LINES]:
            print(line)
    if added or removed or modified:
        return 1
    print("[snapshots] tests/snapshots/ is clean")
    return 0


# The static SP decrements a function emits: the explicit subtraction of
# a prologue or a call-site adjustment, and the stores that reserve as
# they save -- the aarch64 pre-indexed `[sp, #-N]!` writeback, the
# x86-64 push. The aarch64 immediate is 12 bits with an optional
# `lsl #12`, so a reservation over 4095 bytes is a shifted instruction
# plus a remainder and a reader that drops the shift undercounts it
# 4096-fold. A variable adjustment (alloca, over-alignment) has no
# static size and matches no form; a release (`add sp`, the
# post-indexed `[sp], #N` load, pop) returns bytes and is not read.
FRAME_DECREMENTS: dict[str, re.Pattern[str]] = {
    "aarch64": re.compile(
        r"\bsub\s+sp,\s*sp,\s*#(?P<imm>0x[0-9a-fA-F]+|\d+)"
        r"(?:\s*,\s*lsl\s*#(?P<shift>\d+))?"
        r"|\[sp,\s*#-(?P<pre>0x[0-9a-fA-F]+|\d+)\]!"
    ),
    "x64": re.compile(
        r"\bsubq?\s+\$(?P<imm>0x[0-9a-fA-F]+|\d+),\s*%rsp\b|\b(?P<push>pushq?)\s"
    ),
}

PUSH_BYTES = 8


def snapshot_arch(name: str) -> str:
    for suffix, _ in TARGETS:
        if name.endswith(f".{suffix}.asm"):
            return suffix
    raise ValueError(f"not an asm snapshot name: {name}")


def frame_bytes(text: str, arch: str) -> int:
    """Total static stack bytes reserved across a snapshot's functions."""
    total = 0
    for m in FRAME_DECREMENTS[arch].finditer(text):
        form = m.groupdict()
        if form.get("push"):
            total += PUSH_BYTES
            continue
        imm = form.get("imm") or form.get("pre")
        value = int(imm, 16) if imm.startswith("0x") else int(imm)
        if form.get("shift"):
            value <<= int(form["shift"])
        total += value
    return total


def tree_frames(root: Path) -> dict[str, int]:
    asm = root / "tests" / "snapshots" / "asm"
    return {
        p.name: frame_bytes(p.read_text(errors="replace"), snapshot_arch(p.name))
        for p in sorted(asm.glob("*.asm"))
    }


def revision_frames(root: Path, rev: str) -> dict[str, int]:
    """The same accounting over the snapshots committed at `rev`."""
    listing = subprocess.run(
        ["git", "ls-tree", "-r", "-z", rev, "--", "tests/snapshots/asm"],
        cwd=root,
        capture_output=True,
        check=True,
    ).stdout.split(b"\0")
    entries = []
    for row in listing:
        if not row:
            continue
        meta, _, path = row.partition(b"\t")
        entries.append((meta.split()[2], Path(path.decode()).name))
    blobs = subprocess.run(
        ["git", "cat-file", "--batch"],
        cwd=root,
        input=b"".join(sha + b"\n" for sha, _ in entries),
        capture_output=True,
        check=True,
    ).stdout
    out: dict[str, int] = {}
    pos = 0
    for _, name in entries:
        head = blobs.index(b"\n", pos)
        size = int(blobs[pos:head].split()[-1])
        body = blobs[head + 1 : head + 1 + size].decode("utf-8", errors="replace")
        pos = head + 1 + size + 1
        out[name] = frame_bytes(body, snapshot_arch(name))
    return out


FRAME_MOVERS_SHOWN = 40


def frame_report(root: Path, against: str | None) -> int:
    """Print the corpus frame total, and against a revision the movers.

    The comparison covers the snapshots both sides carry: a fixture added
    since `against` has no earlier size and would otherwise read as growth.
    """
    cur = tree_frames(root)
    per_arch = {
        suffix: sum(v for k, v in cur.items() if snapshot_arch(k) == suffix)
        for suffix, _ in TARGETS
    }
    parts = " ".join(f"{a}={b}" for a, b in sorted(per_arch.items()))
    print(f"[frames] {len(cur)} snapshots, {sum(cur.values())} bytes ({parts})")
    if against is None:
        return 0
    old = revision_frames(root, against)
    shared = sorted(set(cur) & set(old))
    was, now = sum(old[k] for k in shared), sum(cur[k] for k in shared)

    # Growth first, then the largest shrinks: the cap trims the small
    # middle rather than either extreme.
    def rank(entry: tuple[str, int, int]) -> tuple[int, int, str]:
        delta = entry[2] - entry[1]
        return (0, -delta, entry[0]) if delta > 0 else (1, delta, entry[0])

    moved = sorted(
        ((k, old[k], cur[k]) for k in shared if old[k] != cur[k]), key=rank
    )
    grew = sum(1 for _, a, b in moved if b > a)
    pct = (now - was) / was * 100 if was else 0.0
    print(
        f"[frames] against {against}: {was} -> {now} ({now - was:+d}, {pct:+.1f}%), "
        f"{len(moved) - grew} shrink, {grew} grow, {len(shared) - len(moved)} same"
    )
    for name, a, b in moved[:FRAME_MOVERS_SHOWN]:
        print(f"  {b - a:+8d}  {name}  {a} -> {b}")
    if len(moved) > FRAME_MOVERS_SHOWN:
        print(f"  ... {len(moved) - FRAME_MOVERS_SHOWN} more")
    return 0


# A disassembly line's mnemonic is its first field, its operands the
# rest; a function opens with its `<name>:` label on a line of its own.
MNEMONIC_RE = re.compile(r"^\s+([a-z][a-z0-9._]*)\s*(.*)$")
FUNCTION_LABEL_RE = re.compile(r"^<[^>]+>:")

# What counts as a memory access, and which of those accesses are the
# entry/exit traffic a function pays for the callee-saved registers it
# touches: the stores of those registers in its prologue, the run of
# frame-record, stack-pointer and save instructions that opens it. A store
# of such a register later in the body is the value it holds, not a save.
# The frame register (aarch64 x29, x86_64 %rbp) is the frame record's when
# the prologue then sets it from the stack pointer, which any frame does
# whatever the allocator does with the rest of the bank; otherwise the
# allocator holds a value in it, and its store is a save.
ARCH_ACCESS: dict[str, dict[str, re.Pattern[str]]] = {
    "aarch64": {
        "mem": re.compile(r"^(ld|st|prfm)"),
        "saved": re.compile(r"\b(x19|x2[0-8]|d[89]|d1[0-5])\b"),
        # A large frame's prologue addresses some saves through x29.
        "stack": re.compile(r"\b(sp|x29)\b"),
        "frame": re.compile(r"^(stp|str)\s+x29, x30|^str\s+x30|^mov\s+x29, sp|"
                            r"^(add|sub)\s+(x29|sp), sp"),
        "fp": re.compile(r"\bx29\b"),
        "fp_set": re.compile(r"^mov\s+x29, sp|^add\s+x29, sp"),
    },
    "x64": {
        # A memory operand is a base/index form or a RIP-relative one.
        # `lea` writes the address itself and touches nothing.
        "mem": re.compile(r"\((?:%[a-z0-9]+)?[,%]|<rip>"),
        "saved": re.compile(r"%(rbx|ebx|bx|bl|r1[2-5][dwb]?)\b"),
        "stack": re.compile(r"\((%rsp|%rbp)\)|\(%rsp,|0x[0-9a-f]+\(%(rsp|rbp)\)"),
        "frame": re.compile(r"^push\w*\s+%rbp|^mov\w*\s+%rsp, %rbp|^(sub|add)\w*\s+\$\S+, %rsp"),
        "fp": re.compile(r"%rbp\b"),
        "fp_set": re.compile(r"^mov\w*\s+%rsp, %rbp"),
    },
}


def access_counts(text: str, arch: str) -> tuple[int, int, int, int]:
    """Functions, instructions, memory accesses and stores of a
    callee-saved register to the stack in one disassembly."""
    rules = ARCH_ACCESS[arch]
    funcs = insts = mem = saves = 0
    # Stores of the frame register not yet known to be the frame record's.
    fp_pending = 0
    prologue = False
    for line in text.splitlines():
        if FUNCTION_LABEL_RE.match(line):
            funcs += 1
            saves += fp_pending
            fp_pending = 0
            prologue = True
            continue
        m = MNEMONIC_RE.match(line)
        if not m:
            continue
        mnemonic, operands = m.group(1), m.group(2)
        insts += 1
        # A save is a store of a callee-saved register to the stack.
        if arch == "x64":
            src, _, dst = operands.partition(",")

            def stores(reg: re.Pattern[str]) -> bool:
                return (mnemonic.startswith("push") and bool(reg.search(operands))) or (
                    mnemonic.startswith("mov") and bool(reg.search(src))
                    and bool(rules["stack"].search(dst)))
        else:
            stored = operands.split("[", 1)[0]

            def stores(reg: re.Pattern[str]) -> bool:
                return (mnemonic.startswith("st") and bool(reg.search(stored))
                        and bool(rules["stack"].search(operands)))
        save, fp_save = stores(rules["saved"]), stores(rules["fp"])
        insn = f"{mnemonic} {operands}"
        if prologue and not (save or fp_save) and not rules["frame"].match(insn):
            prologue = False
            saves += fp_pending
            fp_pending = 0
        if prologue and save:
            saves += 1
        elif prologue and fp_save:
            fp_pending += 1
        if prologue and rules["fp_set"].match(insn):
            fp_pending = 0
        if arch == "x64":
            # push / pop / leave name no operand but access the stack.
            if mnemonic.startswith(("push", "pop", "leave")):
                mem += 1
                continue
            if mnemonic.startswith(("lea", "nop")) or not rules["mem"].search(operands):
                continue
            mem += 1
            continue
        if rules["mem"].match(mnemonic):
            mem += 1
    return funcs, insts, mem, saves + fp_pending


# Corpus ceiling per architecture: callee-saved accesses per function on
# one call's path -- the saves at entry and the restores at one exit,
# twice the saves. A function pays these on every call it receives,
# whatever path the call takes, so they are the part of the memory
# traffic that scales with call frequency rather than with the work done.
# A call leaves through one return site, so the restores of the others
# are not counted.
#
# Per function rather than per instruction: a change that removes
# instructions raises a per-instruction ratio without adding any traffic,
# and this budget must not read an optimization as a regression. Adding
# fixtures adds functions, so the corpus can grow without moving it.
#
# The margin comes from the distribution. Over the 417 commits that moved
# the asm snapshots from 2026-07-26 to 2026-09-19, the ratio rose by more
# than 0.022 on no commit but two: a merge of a branch, and a cross-block
# CSE that let a merged value's range span a call, which raised it 0.172
# (+35%) on aarch64 and 0.088 (+16%) on x86_64 and cost a kernel boot
# 3.5x its time. The headroom below is 0.044 over the ratios of
# 2026-09-19 -- twice the largest ordinary rise, half that regression on
# x86_64.
#
# A ceiling moves only deliberately: regenerate, read `--budget`, and
# change the number in the commit that spends it. A fixture marked
# `// snapshot-budget: exempt`, whose functions keep values live across
# calls by design, takes no part; its own snapshots pin its code.
#
# x64 0.536 -> 0.545: splicing callees aligned above 16 removed 25 functions,
# most of them 256-bit intrinsic bodies with no saves, and their test drivers
# keep the operands live across the checks they call (0.5338 -> 0.5405);
# the corpus lost 651 instructions and 346 memory accesses.
#
# aarch64 0.292 -> 0.298: splicing a small self-recursive function into
# itself keeps each level's values across the recursive call left in it,
# in the callee-saved registers its depth bound counts; 27 recursive
# functions grew (0.2910 -> 0.2971), and fib runs at 0.56 of its time on
# the aarch64 box, binary_trees at 0.91.
#
# aarch64 0.298 -> 0.302: inlined bodies take frame slots of their own, so
# sroa splits the vector-structure objects of the NEON structure load and
# store driver; its main keeps 11 more values across the checks it calls
# and makes 597 fewer memory accesses (0.2964 -> 0.3004).
#
# Since 2026-11-15 the count takes the prologue's saves alone. The figures
# above are of the earlier count, which took a store of a callee-saved
# register to the stack anywhere in a function: on aarch64 it missed the
# saves a large frame addresses through x29 and took stack-argument
# stores, and on x86_64 it took body stores through %rsp and %rbp. Over
# the corpus at 34fab95c37 the new count reads 0.2556 (aarch64) and
# 0.2922 (x86_64) where the old one read 0.2965 and 0.3738, so each
# ceiling is scaled by that ratio, keeping its headroom.
#
# aarch64 0.261 -> 0.268: a binary128 `long double` computes through the
# runtime routines, as with gcc, where its conversions were inline integer
# sequences; the values live across those calls take callee-saved
# registers in 9 fixtures, 20 saves (0.2599 -> 0.2666). In the 9-argument
# function of long_double_parameter_shapes.c gcc -O2 keeps the same eight
# doubles across the call, in one callee-saved register and 7 stack slots.
#
# aarch64 0.268 -> 0.270: an expression that a loop computes in several places
# is computed once, and its value lives through the checks between them. In the
# loops over the lanes of vectors that takes a callee-saved register, which
# pays: `check_s16x8` of vector_shifts_by_a_vector_of_counts.c saves three for
# two and has 3,858 instructions for 3,982, each weighed by 10 to the depth of
# its loop (0.2659 -> 0.2686).
#
# aarch64 0.270 -> 0.277: 17 new fixtures, whose drivers keep tables and counts
# in registers through the calls that they check, with 63 saves in 200
# functions. The functions that were there before keep theirs (0.2636 -> 0.2641).
#
# aarch64 0.277 -> 0.279: 5 new fixtures, whose drivers do the same, with 11 saves
# in 55 functions (0.2764 -> 0.2774). Those from before have as many as they had.
SAVED_PER_FUNCTION: dict[str, float] = {
    "aarch64": 0.279,
    "x64": 0.426,
}

BUDGET_EXEMPT_RE = re.compile(r"^//\s*snapshot-budget:\s*exempt\b", re.MULTILINE)


def budget_exempt(root: Path, snapshot: Path) -> bool:
    """Whether the fixture behind asm `snapshot` opts out of the budget."""
    src = root / "tests" / "fixtures" / "c" / (snapshot.name.split(".")[0] + ".c")
    return src.exists() and BUDGET_EXEMPT_RE.search(src.read_text(errors="replace")) is not None


def corpus_access(root: Path) -> dict[str, tuple[int, int, int, int]]:
    """Per-architecture totals over the committed asm snapshots."""
    asm = root / "tests" / "snapshots" / "asm"
    out: dict[str, list[int]] = {suffix: [0, 0, 0, 0] for suffix, _ in TARGETS}
    for path in sorted(asm.glob("*.asm")):
        if budget_exempt(root, path):
            continue
        arch = snapshot_arch(path.name)
        for i, v in enumerate(access_counts(path.read_text(errors="replace"), arch)):
            out[arch][i] += v
    return {k: tuple(v) for k, v in out.items()}


def budget_report(root: Path) -> int:
    """Report the corpus access ratios and fail on a ceiling."""
    rc = 0
    for arch, (funcs, insts, mem, saves) in sorted(corpus_access(root).items()):
        if funcs == 0 or insts == 0:
            continue
        ratio = 2 * saves / funcs
        print(f"[budget] {arch}: {funcs} functions, {insts} instructions, "
              f"{mem * 100.0 / insts:.2f} memory accesses/100 instructions, "
              f"{ratio:.4f} callee-saved entry/exit accesses/function")
        ceiling = SAVED_PER_FUNCTION[arch]
        if ratio > ceiling:
            print(f"[budget] {arch}: {ratio:.4f} callee-saved entry/exit "
                  f"accesses per function is over the {ceiling:.4f} ceiling. "
                  f"A value whose range now spans a call costs its function a "
                  f"save and a restore on every call; find what widened the "
                  f"ranges, or raise the ceiling here with the reason.")
            rc = 1
    return rc


def self_test() -> int:
    """Exercise `check_clean` over the three states it separates, in a
    throwaway repository: the added case is the one `git diff` misses."""
    env = dict(
        os.environ,
        GIT_AUTHOR_NAME="t",
        GIT_AUTHOR_EMAIL="t@t",
        GIT_COMMITTER_NAME="t",
        GIT_COMMITTER_EMAIL="t@t",
    )
    with tempfile.TemporaryDirectory() as td:
        root = Path(td)
        snap = root / "tests" / "snapshots" / "ssa"
        snap.mkdir(parents=True)
        (snap / "a.ssa").write_text("a\n")
        for cmd in (["init", "-q"], ["add", "-A"], ["commit", "-qm", "s"]):
            subprocess.run(["git", *cmd], cwd=root, check=True, env=env)

        def state() -> int:
            return check_clean(root)

        assert state() == 0, "a committed corpus must read clean"
        (snap / "b.ssa").write_text("b\n")
        assert state() == 1, "an untracked snapshot must fail"
        (snap / "b.ssa").unlink()
        (snap / "a.ssa").unlink()
        assert state() == 1, "a removed snapshot must fail"
        (snap / "a.ssa").write_text("changed\n")
        assert state() == 1, "a modified snapshot must fail"
        (snap / "a.ssa").write_text("a\n")
        assert state() == 0, "the restored corpus must read clean again"

    # A frame past the aarch64 12-bit immediate is a shifted instruction
    # plus a remainder, and the page-wise probe splits it further; the
    # shift carries the bulk of the size. A save that reserves as it
    # stores counts its bytes in either disassembler's spelling of the
    # immediate; the release that undoes it, a store with no writeback
    # and a writeback on another base count nothing.
    cases = [
        ("aarch64", "\tsub\tsp, sp, #0x1, lsl #12\n\tstr\txzr, [sp]\n"
                    "\tsub\tsp, sp, #0x700\n", 5888),
        ("aarch64", "\tsub\tsp, sp, #0xf10\n", 3856),
        ("aarch64", "\tsub\tx0, x29, #0x1, lsl #12\n", 0),
        ("aarch64", "\tstp\tx20, x21, [sp, #-0x30]!\n\tstr\tx19, [sp, #0x10]\n"
                    "\tstp\tx29, x30, [sp, #0x20]\n\tadd\tx29, sp, #0x20\n"
                    "\tsub\tsp, sp, #0x40\n\tadd\tsp, sp, #0x40\n"
                    "\tldp\tx29, x30, [sp, #0x20]\n\tldr\tx19, [sp, #0x10]\n"
                    "\tldp\tx20, x21, [sp], #0x30\n\tret\n", 112),
        ("aarch64", "\tstr\tx19, [sp, #-32]!\n\tldr\tx19, [sp], #32\n", 32),
        ("aarch64", "\tstur\tx0, [sp, #-0x10]\n\tstrb\tw1, [x0, #-0x1]!\n", 0),
        ("x64", "\tsubq\t$0x1000, %rsp\n\tsubq\t$0x750, %rsp\n", 5968),
        ("x64", "\tsubq\t0x38(%rsp), %rdx\n", 0),
        ("x64", "\tpushq\t%rbp\n\tpushq\t%rbx\n\tsubq\t$0x20, %rsp\n"
                "\taddq\t$0x20, %rsp\n\tpopq\t%rbx\n\tpopq\t%rbp\n", 48),
        ("x64", "\tpush\t%rbx\n\tpop\t%rbx\n", 8),
    ]
    for arch, text, want in cases:
        got = frame_bytes(text, arch)
        assert got == want, f"{arch} frame decode: {got} != {want}"
    near = "\tleaq\t0x2f(%rip), %rax           # 0x401030 <x>\n"
    far = "\tleaq\t0x12345(%rip), %rax        # 0x413348 <x>\n"
    want = "\tleaq\t<rip>, %rax # <addr>\n"
    assert normalize_asm(near) == normalize_asm(far) == want, normalize_asm(near)
    runs = [
        ("  400540: 04 04 04 07 07 07 07 07         ........\n",
         "  400560: 04 04 04 07 07 07 07 07         ........\n"),
        ("  4005b8: b8 fe ff ff  \t.word\t0xfffffeb8\n",
         " 10005b8: b8 fe ff ff  \t.word\t0xfffffeb8\n"),
    ]
    for before, after in runs:
        got = normalize_asm(before)
        assert got == normalize_asm(after) and got.startswith("  <addr>: "), got
    assert normalize_asm("\tmovl\t$0x1, %eax\n") == "\tmovl\t$0x1, %eax\n"
    # Entry fill after a return goes; a no-op inside a body stays.
    filled = "<f>:\n\tnop\n\tretq\n\tnop\n\tnopw\t(%rax,%rax)\n\n<g>:\n\tretq\n"
    assert normalize_asm(filled) == "<f>:\n\tnop\n\tretq\n\n<g>:\n\tretq\n", normalize_asm(filled)
    tail = "<f>:\n\tret\n\tnop\n\tnop\n"
    assert normalize_asm(tail) == "<f>:\n\tret\n", normalize_asm(tail)
    assert snapshot_arch("f.aarch64.asm") == "aarch64"
    assert snapshot_arch("f.x64.asm") == "x64"

    # The access counters, over the forms that decide each field: a
    # callee-saved pair on the stack, an ordinary data access, an
    # address computation that reads nothing, and the frame record,
    # which is not the allocator's traffic. Restores count nothing, so a
    # second return site leaves the saves as they were.
    access_cases = [
        ("aarch64",
         "<f>:\n\tstp\tx20, x21, [sp, #-0x20]!\n\tstp\tx29, x30, [sp, #0x10]\n"
         "\tadd\tx29, sp, #0x10\n\tldr\tx0, [x1, #0x8]\n\tadd\tx0, x0, #0x1\n"
         "\tldp\tx20, x21, [sp], #0x20\n\tret\n"
         "\tldp\tx20, x21, [sp], #0x20\n\tret\n",
         (1, 9, 5, 1)),
        ("aarch64",
         "<f>:\n\tstp\tx29, x30, [sp, #-0x10]!\n\tmov\tx29, sp\n"
         "\tstur\tx19, [x29, #-0x8]\n\tldur\tx19, [x29, #-0x8]\n\tret\n",
         (1, 5, 3, 1)),
        ("x64",
         "<f>:\n\tpushq\t%rbp\n\tmovq\t%rsp, %rbp\n\tpushq\t%rbx\n"
         "\tmovq\t%r12, 0x8(%rsp)\n"
         "\tleaq\t(%rdi,%rcx), %rax\n\tmovq\t(%rax), %rdx\n"
         "\tmovq\t0x8(%rsp), %r12\n\tpopq\t%rbx\n\tretq\n"
         "\tpopq\t%rbx\n\tretq\n",
         (1, 11, 7, 2)),
        # The frame register holding a value is saved like the rest of the
        # bank: no prologue instruction sets it from the stack pointer.
        ("x64",
         "<f>:\n\tpushq\t%rbp\n\tpushq\t%rbx\n\tmovq\t%rdi, %rbp\n"
         "\tpopq\t%rbx\n\tpopq\t%rbp\n\tretq\n<g>:\n\tpushq\t%rbp\n\tretq\n",
         (2, 8, 5, 3)),
        ("aarch64",
         "<f>:\n\tstp\tx29, x30, [sp, #-0x10]!\n\tmov\tx29, x0\n"
         "\tldp\tx29, x30, [sp], #0x10\n\tret\n"
         "<g>:\n\tstp\tx28, x29, [sp, #-0x10]!\n\tstr\tx30, [sp, #-0x10]!\n"
         "\tret\n",
         (2, 7, 4, 2)),
    ]
    for arch, text, want in access_cases:
        got = access_counts(text, arch)
        assert got == want, f"{arch} access counts: {got} != {want}"
    print("[snapshots] self-test OK")
    return 0


def main(argv: list[str]) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument(
        "--only",
        nargs="*",
        help="restrict to the given fixture names (with or without .c)",
    )
    p.add_argument(
        "--check",
        action="store_true",
        help="after regenerating, fail if tests/snapshots/ differs from the "
        "commit -- added, removed or modified files alike",
    )
    p.add_argument(
        "--self-test",
        action="store_true",
        help="check the --check comparison itself and exit; no regeneration",
    )
    p.add_argument(
        "--frame-sizes",
        action="store_true",
        help="report the static stack bytes the committed corpus reserves "
        "and exit; no regeneration",
    )
    p.add_argument(
        "--budget",
        action="store_true",
        help="report the corpus access ratios, and fail when the "
        "callee-saved entry/exit traffic is over its ceiling; no "
        "regeneration",
    )
    p.add_argument(
        "--against",
        metavar="REV",
        help="with --frame-sizes, diff the totals against the snapshots "
        "committed at REV",
    )
    p.add_argument(
        "--badc",
        type=Path,
        metavar="PATH",
        help="regenerate with this badc binary instead of building one",
    )
    args = p.parse_args(argv)
    if args.self_test:
        return self_test()
    root = repo_root()
    if args.frame_sizes:
        return frame_report(root, args.against)
    if args.budget:
        return budget_report(root)
    rc = regenerate(root, args.only, args.badc)
    if rc != 0 or not args.check:
        return rc
    return check_clean(root) or budget_report(root)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
