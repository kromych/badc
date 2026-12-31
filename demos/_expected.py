#!/usr/bin/env python3
"""Per-file verdicts of a demo's suites against the list of the files
expected to pass on the host.

A smoke records one verdict per key -- a suite's name and a path relative to
its root, or a test's name -- and compares the keys that passed with
`expected/<host>.txt` beside it, sorted, one key per line, `<host>` the badc
target of the machine. A listed key that does not pass fails the run and is
named; a key that passes and is not listed is reported as newly passing and
does not fail it. `--record` writes the host's list from the run. A verdict
bound by a time limit records its time, and one that passed in over half its
limit is reported, so a verdict the host's load decides is visible.

    python3 demos/_expected.py --self-test
"""

from __future__ import annotations

import os
import platform
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path


def host() -> str:
    """The badc target of the running machine."""
    arch = "aarch64" if platform.machine().lower() in ("arm64", "aarch64") else "x64"
    if sys.platform == "darwin":
        return f"macos-{arch}"
    if os.name == "nt":
        return "windows-arm64" if arch == "aarch64" else "windows-x64"
    return f"linux-{arch}"


class Verdicts:
    """The verdicts of one run, by key, with the times of the timed ones."""

    def __init__(self) -> None:
        self.passed: dict[str, bool] = {}
        self.notes: dict[str, str] = {}
        self.times: dict[str, tuple[float, float]] = {}

    def add(self, key: str, ok: bool, seconds: float | None = None,
            limit: float | None = None, note: str = "") -> None:
        if key in self.passed:
            raise ValueError(f"duplicate key {key!r}")
        if not key or "\n" in key or key != key.strip():
            raise ValueError(f"key {key!r} is not one trimmed line")
        self.passed[key] = ok
        if note:
            self.notes[key] = note
        if seconds is not None and limit is not None:
            self.times[key] = (seconds, limit)

    def timed(self, label: str, seconds: float, limit: float) -> None:
        """The time of a step whose limit bounds several verdicts."""
        self.times[label] = (seconds, limit)

    def count(self, prefix: str = "") -> tuple[int, int]:
        """(passed, total) of the keys that start with `prefix`."""
        keys = [k for k in self.passed if k.startswith(prefix)]
        return sum(self.passed[k] for k in keys), len(keys)


def manifest_path(demo: Path, target: str | None = None) -> Path:
    return demo / "expected" / f"{target or host()}.txt"


def read(path: Path) -> set[str] | None:
    """The keys a manifest lists, None when there is none."""
    try:
        text = path.read_text(encoding="utf-8")
    except FileNotFoundError:
        return None
    return {line.rstrip("\r") for line in text.split("\n") if line.rstrip("\r")}


def write(path: Path, keys: set[str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.writelines(f"{k}\n" for k in sorted(keys))


def judge(name: str, demo: Path, verdicts: Verdicts, record: bool, *,
          scope: Callable[[str], bool] | None = None, target: str | None = None,
          out: Callable[[str], None] = print) -> bool:
    """Compare `verdicts` with the host's manifest, or with `record` write it.
    `scope` selects the keys the run covered; a record keeps the others.
    Returns whether the run passes against the manifest; a host without one
    fails, and so does a record of a run in which nothing passes."""
    target = target or host()
    path = manifest_path(demo, target)
    shown = path.relative_to(demo).as_posix()
    in_scope = scope or (lambda _k: True)
    passing = {k for k, ok in verdicts.passed.items() if ok}
    for key, (secs, limit) in sorted(verdicts.times.items()):
        if secs > limit / 2 and verdicts.passed.get(key, True):
            out(f"{name}: slow: {key} took {secs:.1f} s of its {limit:g} s limit")
    expected = read(path)
    if record:
        kept = {k for k in expected or () if not in_scope(k)}
        if not kept | passing:
            out(f"{name}: FAIL: nothing passes, so {shown} is not recorded")
            return False
        write(path, kept | passing)
        out(f"{name}: recorded {len(kept | passing)} keys in {shown}")
        return True
    if expected is None:
        out(f"{name}: FAIL: no {shown}; record it with --record")
        return False

    def detail(key: str, why: str = "") -> str:
        secs, limit = verdicts.times.get(key, (None, None))
        parts = [why] if why else []
        parts += [] if secs is None else [f"{secs:.1f} s of {limit:g} s"]
        return f" ({', '.join(parts)})" if parts else ""

    expected = {k for k in expected if in_scope(k)}
    missing = sorted(expected - passing)
    for key in sorted(passing - expected):
        out(f"{name}: newly passing: {key}{detail(key)}")
    for key in missing:
        why = verdicts.notes.get(key) or ("not run" if key not in verdicts.passed else "")
        out(f"{name}: FAIL: {key}{detail(key, why)}")
    out(f"{name}: {len(expected) - len(missing)}/{len(expected)} listed keys pass, "
        f"{len(passing - expected)} newly passing")
    return not missing


def self_test() -> int:
    with tempfile.TemporaryDirectory(prefix="badc-expected-") as t:
        demo = Path(t)
        lines: list[str] = []
        v = Verdicts()
        v.add("s a.mod", True)
        v.add("s b.mod", True, 20.0, 30.0)
        v.add("s c.mod", False, 30.0, 30.0, "timed out")
        v.add("t x", True)
        v.timed("t run", 1.0, 15.0)
        try:
            v.add("s a.mod", False)
            raise AssertionError("a duplicate key was taken")
        except ValueError:
            pass
        assert v.count("s ") == (2, 3)
        # A run in which nothing passes records nothing.
        nothing = Verdicts()
        nothing.add("s a.mod", False)
        assert not judge("t", demo, nothing, True, target="linux-x64", out=lines.append)
        assert not judge("t", demo, Verdicts(), True, target="linux-x64", out=lines.append)
        assert not manifest_path(demo, "linux-x64").exists() and "nothing passes" in lines[0]
        lines.clear()
        # A host without a manifest fails, naming the file.
        assert not judge("t", demo, v, False, target="linux-x64", out=lines.append)
        assert lines[-1] == "t: FAIL: no expected/linux-x64.txt; record it with --record", lines
        # A record round-trips, sorted, and names the slow pass only.
        lines.clear()
        assert judge("t", demo, v, True, target="linux-x64", out=lines.append)
        assert (demo / "expected" / "linux-x64.txt").read_text() == "s a.mod\ns b.mod\nt x\n"
        crlf = demo / "crlf.txt"
        crlf.write_bytes(b"s a.mod\r\nt x\r\n")
        assert read(crlf) == {"s a.mod", "t x"}
        assert [line for line in lines if "slow" in line] == ["t: slow: s b.mod took 20.0 s of its 30 s limit"]
        lines.clear()
        assert judge("t", demo, v, False, target="linux-x64", out=lines.append)
        assert lines[-1] == "t: 3/3 listed keys pass, 0 newly passing", lines
        # A listed key that fails fails the run and is named; one not run too.
        w = Verdicts()
        w.add("s a.mod", False, note="exit 1")
        w.add("s c.mod", True)
        w.add("t x", False)
        lines.clear()
        assert not judge("t", demo, w, False, target="linux-x64", out=lines.append)
        assert "t: FAIL: s a.mod (exit 1)" in lines and "t: FAIL: s b.mod (not run)" in lines, lines
        assert "t: FAIL: t x" in lines, lines
        w.passed["t x"] = True
        w.add("s d.mod", True, 2.0, 30.0)
        lines.clear()
        judge("t", demo, w, False, target="linux-x64", out=lines.append)
        assert "t: newly passing: s d.mod (2.0 s of 30 s)" in lines, lines
        assert "t: newly passing: s c.mod" in lines, lines
        # A newly passing key alone does not fail the run.
        w.passed["s a.mod"] = True
        w.add("s b.mod", True)
        assert judge("t", demo, w, False, target="linux-x64", out=lines.append)
        # A run over part of the keys is judged on them; its record keeps the rest.
        part = Verdicts()
        part.add("t x", False)
        in_t = lambda k: k.startswith("t ")  # noqa: E731
        assert judge("t", demo, Verdicts(), False, scope=lambda k: k.startswith("u "),
                     target="linux-x64", out=lines.append)
        assert not judge("t", demo, part, False, scope=in_t, target="linux-x64", out=lines.append)
        assert judge("t", demo, part, True, scope=in_t, target="linux-x64", out=lines.append)
        assert read(demo / "expected" / "linux-x64.txt") == {"s a.mod", "s b.mod"}
        for bad in ("", " k", "a\nb"):
            try:
                Verdicts().add(bad, True)
                raise AssertionError(f"key {bad!r} was taken")
            except ValueError:
                pass
    assert host().split("-")[0] in ("macos", "linux", "windows"), host()
    print("_expected.py: self-test passed")
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    print(__doc__, file=sys.stderr)
    sys.exit(2)
