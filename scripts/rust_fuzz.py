#!/usr/bin/env python3
"""Random Rust programs, compiled by `badc` and by rustc.

Each topic writes programs of one kind from a seed. The reference compiler
builds them, `badc -O0`, `badc -O`, and `badc -O --rust-panic=abort` do the
same, and the tool compares what the programs print, or which parts of a program
the compilers reject. What the reference rejects is left out of a program that
is to run.

The topics:

%(topics)s

A program with a difference is saved under `--keep`, and fails the run.
`--reduce` makes it smaller first. A topic names the differences that badc has on
purpose (`accepts` and `accepts_item`), each with the issue that records it.

The reference is `--rustc`, else `BADC_RUST_REFERENCE`, else rustc on PATH. badc's
borrow checker accepts some correct functions that rustc rejects. With
`--precise "rustc +nightly -Zpolonius=next"`, the tool reports those that this
one rejects, too; without, it reports none of them.
`--badc-home` names the library of a badc that is not installed. The run and
all its processes have the limits of `capped.py` for memory and time.
"""
from __future__ import annotations

import argparse
import concurrent.futures
import dataclasses
import itertools
import os
import platform
import random
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

import capped

COMPILE_SECONDS, RUN_SECONDS = 300, 60


@dataclasses.dataclass
class Whole:
    """A program that is compared as it is."""

    text: str
    edition: str = "2024"


@dataclasses.dataclass
class Parts:
    """Items on lines of their own. Those that the reference rejects are left out."""

    head: str
    items: list[str]
    # What `main` does to show the item with the same index. Without calls, nothing runs.
    calls: list[str] = dataclasses.field(default_factory=list)
    edition: str = "2024"
    # Whether badc has to reject the same items.
    is_strict: bool = False
    first: str = ""
    # The items that are unsound. badc has to reject them, whatever the reference does.
    unsound: list[int] = dataclasses.field(default_factory=list)

    def __post_init__(self) -> None:
        self.items = [" ".join(item.split("\n")) for item in self.items]

    @property
    def text(self) -> str:
        main = ["fn main() {", self.first, *self.calls, "}", ""]
        return "\n".join([self.head, *self.items, *(main if self.calls else ["fn main() {}", ""])])

    def of(self, kept: list[int]) -> Parts:
        items = [self.items[i] for i in kept]
        calls = [self.calls[i] for i in kept] if self.calls else []
        unsound = [n for n, i in enumerate(kept) if i in self.unsound]
        return dataclasses.replace(self, items=items, calls=calls, unsound=unsound)

    def item_at(self, line: int) -> int | None:
        """The index of the item in this line, or whose call is in it."""
        first = self.head.count("\n") + 2
        i, call = line - first, line - first - len(self.items) - 2
        found = i if i < len(self.items) else call
        return found if 0 <= found < len(self.items) else None


@dataclasses.dataclass
class Crates:
    """A program of several crates. Each file begins with a line `//# name.rs`. For the root of
    another crate, `extern` follows, and what options say of the crate; for the contents that a
    file gets later, `edit`."""

    text: str
    edition: str = "2024"

    def files(self) -> list[tuple[str, list[str], str]]:
        parts = re.split(r"^//# (.*)\n", self.text, flags=re.M)[1:]
        heads = (head.split() for head in parts[::2])
        return [(head[0], head[1:], text) for head, text in zip(heads, parts[1::2]) if head]

    def externs(self) -> list[tuple[str, str, dict[str, str]]]:
        """The names of the other crates with their files and what is said of them."""
        found = []
        for name, words, _ in self.files():
            if words[:1] == ["extern"]:
                known = dict(word.split("=", 1) for word in words[1:] if "=" in word)
                found.append((known.pop("name", Path(name).stem), name, known))
        return found


Program = Whole | Parts | Crates


@dataclasses.dataclass
class Topic:
    make: Callable[[random.Random], Program]
    # Whether a line of badc's output that differs from the reference's is an accepted difference,
    # by the lines before it, the reference's line, and badc's.
    accepts: Callable[[list[str], str, str], bool] | None = None
    # Whether badc can accept this item, which the reference rejects.
    accepts_item: Callable[[str], bool] | None = None
    # Whether badc can reject this item with this message, though the reference accepts it.
    rejects_item: Callable[[str, str], bool] | None = None
    # A text that no program of badc can print, whatever the reference says about the program.
    never: str = ""
    # Whether badc can accept what the reference rejects, where a more precise analysis does, too.
    is_precise: bool = False
    # Whether the interpreter runs the programs, too, and checks the alignment of each access.
    is_interpreted: bool = False
    # The options for badc and for the reference.
    badc: tuple[str, ...] = ()
    rustc: tuple[str, ...] = ()


TOPICS: dict[str, Topic] = {}


def topic(name: str, **options) -> Callable:
    """Adds the function that writes the programs of a topic. Its docstring describes them."""

    def add(make):
        TOPICS[name] = Topic(make, **options)
        return make

    return add


class Skipped(Exception):
    """The reference cannot take part."""


@dataclasses.dataclass
class Difference:
    what: str
    program: Program


class Compilers:
    def __init__(self, args: argparse.Namespace, work: Path):
        # Some programs are compiled in a folder of their own.
        self.badc = str(Path(args.badc).resolve())
        self.home = args.badc_home and str(Path(args.badc_home).resolve())
        self.work = work
        self.rustc, self.precise = args.rustc.split(), args.precise.split()

    def run(self, command: list[str], seconds: int, folder: Path | None = None,
            **variables: str) -> subprocess.CompletedProcess:
        environment = dict(os.environ) | variables
        if self.home:
            environment["BADC_HOME"] = self.home
        try:
            return subprocess.run(
                command, capture_output=True, text=True, errors="replace", timeout=seconds,
                env=environment, stdin=subprocess.DEVNULL, cwd=folder)
        except subprocess.TimeoutExpired:
            return subprocess.CompletedProcess(command, 124, "", "error: it does not end")

    def reference(self, source: Path, edition: str, *options: str) -> subprocess.CompletedProcess:
        return self.run(
            [*self.rustc, "--edition", edition, "-A", "warnings", *options, str(source)],
            COMPILE_SECONDS)

    def ours(self, source: Path, edition: str, *options: str) -> subprocess.CompletedProcess:
        return self.run(
            [self.badc, "--edition", edition, *options, str(source)], COMPILE_SECONDS)

    def output(self, program: Path, is_reference: bool = False) -> tuple[int, list[str]]:
        result = self.run([str(program)], RUN_SECONDS)
        program.unlink(missing_ok=True)
        if is_reference and "has overflowed its stack" in result.stderr:
            raise Skipped("the program needs more stack than there is")
        return result.returncode, result.stdout.split("\n")


def errors_at(messages: str, source: Path, length: int = 200) -> dict[int, str]:
    """The errors by their lines: `path:1:2: error: message` of badc, and `error: message` with
    `--> path:1:2` below of the reference."""
    path = re.escape(str(source))
    ours = re.findall(rf"^{path}:(\d+):\d+: error: ([^\n]*)", messages, re.M)
    pattern = rf"^(error[^\n]*)\n(?:[^\n]*\n)??\s*--> {path}:(\d+):\d+"
    theirs = [(line, text) for text, line in re.findall(pattern, messages, re.M)]
    return {int(line): text[:length] for line, text in reversed(ours + theirs)}


def first_message(result: subprocess.CompletedProcess) -> str:
    lines = (result.stderr + result.stdout).split("\n")
    found = [line for line in lines if re.search(r"error|panicked", line)]
    return (found or lines)[0][:300]


class Check:
    """The comparison of one program."""

    def __init__(self, compilers: Compilers, topic: Topic, source: Path):
        self.compilers, self.topic, self.source = compilers, topic, source
        self.program = source.with_suffix(".exe")

    def difference(self, program: Program) -> Difference | None:
        if self.topic.never and self.topic.never in self.printed(program):
            return Difference(f"badc's program prints {self.topic.never}", program)
        if isinstance(program, Crates):
            with tempfile.TemporaryDirectory(dir=self.compilers.work) as folder:
                return self.compare_crates(program, Path(folder))
        accepted = program
        if isinstance(program, Parts):
            kept, why = self.accepted(program, self.reference)
            if program.is_strict:
                ours, why_not = self.accepted(program, self.ours)
                wanted = set(kept) - set(program.unsound)
                for i in sorted(wanted ^ set(ours)):
                    if i in program.unsound:
                        what = "badc accepts this, and it is unsound"
                    elif i in kept:
                        what = f"badc rejects this, and rustc does not: {why_not[i]}"
                    elif self.topic.is_precise and self.is_accepted_by_precise(program, i):
                        continue
                    elif self.topic.accepts_item and self.topic.accepts_item(program.items[i]):
                        continue
                    else:
                        what = f"rustc rejects this, and badc does not: {why[i]}"
                    alone = program.of(sorted({i, *(n for n in kept if n < i)}))
                    # Another item can be the cause of the message on this line.
                    if i not in program.unsound and self.agree_on_last(alone):
                        continue
                    return Difference(f"{what}\n  {program.items[i][:600]}", alone)
            accepted = program.of(kept)
            if not accepted.calls:
                return None
        self.source.write_text(accepted.text)
        result = self.reference(accepted.edition)
        if result.returncode:
            raise Skipped(first_message(result))
        want = self.compilers.output(self.program, is_reference=True)
        found = self.compare_runs(want, accepted)
        if found and isinstance(accepted, Parts) and self.topic.rejects_item:
            _, why_not = self.accepted(accepted, self.ours)
            left = [i for i, item in enumerate(accepted.items)
                    if not (i in why_not and self.topic.rejects_item(item, why_not[i]))]
            if len(left) < len(accepted.items):
                return self.difference(accepted.of(left))
        return found

    def agree_on_last(self, program: Parts) -> bool:
        """Whether both compilers accept the last item of the program, or both reject it."""
        last = len(program.items) - 1
        theirs, ours = (self.accepted(program, c)[0] for c in (self.reference, self.ours))
        return (last in theirs) == (last in ours)

    def compare_crates(self, program: Crates, folder: Path) -> Difference | None:
        """The object and the messages depend neither on the number of threads nor on the cache,
        and the program prints what the reference's prints."""
        edits = {}
        for name, words, text in program.files():
            if words == ["edit"]:
                edits[name] = text
            else:
                (folder / name).write_text(text)
        options, given = [f"--edition={program.edition}"], {}

        def give(name: str, file: str, known: dict[str, str]) -> None:
            options.extend(["--extern", f"{name}={file}"])
            options.extend(["--extern-edition", f"{name}:{known.get('edition', '2024')}"])
            for flag in filter(None, known.get("cfg", "").split(",")):
                options.extend(["--extern-cfg", f"{name}:{flag}"])
            if "env" in known:
                options.extend(["--extern-env", f"{name}:V={known['env']}"])
            second = known.get("second")
            if "deps" in known:
                deps = [n for n in known["deps"].split(",") if n != second]
                options.extend(["--extern-deps", f"{name}:{','.join(deps)}"])
            if second:
                options.extend(["--extern-dep", f"{name}:{second}={second}_2"])

        for name, file, known in program.externs():
            second = known.get("second")
            if second and f"{second}_2" not in given:
                given[f"{second}_2"] = given[second]
                give(f"{second}_2", *given[second])
                options.extend(["--extern-crate-name", f"{second}_2:{second}"])
            given[name] = (file, known)
            give(name, file, known)

        def ours(cache: str, *more: str) -> tuple[int, str, bytes]:
            command = [self.compilers.badc, *options, *more, "-q", "main.rs"]
            result = self.compilers.run(
                command, COMPILE_SECONDS, folder, BADC_PROC_MACRO_CACHE=str(folder / cache))
            made = folder / "main.o"
            code = made.read_bytes() if made.exists() else b""
            made.unlink(missing_ok=True)
            return result.returncode, result.stderr + result.stdout, code

        def differs(what: str, want: tuple, found: tuple) -> Difference | None:
            if want == found:
                return None
            texts = f"\n  {want[0]} {want[1][:600]}\n  {found[0]} {found[1][:600]}"
            return Difference(f"{what}: {texts if want[:2] != found[:2] else 'the object'}", program)

        one = ours("one", "--backend-threads=1", "-c", "-o", "main.o")
        if one[0] not in (0, 1) or one[0] == 0 and not one[2]:
            return Difference(f"badc ends with {one[0]}: {one[1][:600]}", program)
        found = differs("several threads", one, ours("many", "--backend-threads=4", "-c", "-o", "main.o"))
        found = found or differs("the cache", one, ours("many", "-c", "-o", "main.o"))
        before = {name: (folder / name).read_text() for name in edits if (folder / name).exists()}
        for name, text in edits.items():
            (folder / name).write_text(text)
        if edits and not found:
            new = ours("new", "-c", "-o", "main.o")
            found = differs("the cache after an edit", new, ours("many", "-c", "-o", "main.o"))
        for name, text in before.items():
            (folder / name).write_text(text)
        if found:
            return found
        want = self.printed_by_reference(program, folder)
        for level in ("-O0", "-O"):
            result = ours("many", level, "-o", "main.exe")
            if result[0]:
                return Difference(f"{level}: badc: {result[1][:600]}", program)
            got = self.compilers.output(folder / "main.exe")
            if got != want:
                lines = [(a, b) for a, b in itertools.zip_longest(want[1], got[1]) if a != b]
                return Difference(f"{level}: {want[0]} {got[0]} {lines[:1]}", program)
        return None

    def printed_by_reference(self, program: Crates, folder: Path) -> tuple[int, list[str]]:
        names = [name for name, *_ in program.externs()]
        if len({n for n in names if re.fullmatch(r"c\d", n)}) < len(names):
            raise Skipped("the names of the crates are for badc only")
        crates = [*program.externs(), ("main", "main.rs", {"edition": program.edition})]
        for i, (name, file, known) in enumerate(crates):
            kind = {"main": "bin"}.get(name, known.get("kind", "lib"))
            used = [n for n in known["deps"].split(",") if n] if "deps" in known else names[:i]
            options = [w for n in used for w in ("--extern", n)] + ["-L", "."]
            options += [w for f in known.get("cfg", "").split(",") if f for w in ("--cfg", f)]
            options += ["-o", "main.exe"] if name == "main" else ["--out-dir", "."]
            command = [*self.compilers.rustc, "--edition", known.get("edition", "2024"), "-A",
                       "warnings", "--crate-name", name, "--crate-type", kind, *options, file]
            variables = {"V": known["env"]} if "env" in known else {}
            result = self.compilers.run(command, COMPILE_SECONDS, folder, **variables)
            if result.returncode:
                raise Skipped(first_message(result))
        return self.compilers.output(folder / "main.exe", is_reference=True)

    def printed(self, program: Program) -> str:
        """What badc's program prints. That is nothing for one that badc rejects."""
        self.source.write_text(program.text)
        options = (*self.topic.badc, "-o", str(self.program))
        result = self.compilers.ours(self.source, program.edition, *options)
        return "\n".join(self.compilers.output(self.program)[1]) if result.returncode == 0 else ""

    def is_accepted_by_precise(self, program: Parts, i: int) -> bool:
        """Whether the more precise reference accepts the item. Without one, nothing is known."""
        if not self.compilers.precise:
            return True
        self.source.write_text(program.of([i]).text)
        command = [*self.compilers.precise, "--edition", program.edition, "-A", "warnings"]
        output = ["--emit=metadata", "-o", str(self.program), str(self.source)]
        return self.compilers.run([*command, *output], COMPILE_SECONDS).returncode == 0

    def reference(self, edition: str) -> subprocess.CompletedProcess:
        return self.compilers.reference(
            self.source, edition, *self.topic.rustc, "-o", str(self.program))

    def ours(self, edition: str) -> subprocess.CompletedProcess:
        return self.compilers.ours(self.source, edition, *self.topic.badc, "-fsyntax-only")

    def accepted(self, program: Parts, compiler: Callable) -> tuple[list[int], dict[int, str]]:
        """The items that a compiler accepts together, and the messages for the others. Errors can
        hide others, so it takes several turns."""
        kept, why = list(range(len(program.items))), {}
        while kept:
            present = program.of(kept)
            self.source.write_text(present.text)
            result = compiler(program.edition)
            if result.returncode == 0:
                break
            errors = errors_at(result.stderr + result.stdout, self.source)
            rejected = {present.item_at(line): text for line, text in errors.items()}
            rejected.pop(None, None)
            if not rejected or "panicked" in result.stderr:
                raise Skipped(first_message(result))
            why |= {kept[i]: text for i, text in rejected.items()}
            kept = [n for i, n in enumerate(kept) if i not in rejected]
        return kept, why

    def compare_runs(self, want: tuple[int, list[str]], program: Program) -> Difference | None:
        levels = [(), ("-O",), ("-O", "--rust-panic=abort")]
        if self.topic.is_interpreted:
            levels.insert(0, ("--interp", "-mstrict-align"))
        for level in levels:
            name = " ".join(level) or "-O0"
            is_interpreted = "--interp" in level
            output = () if is_interpreted else ("-o", str(self.program))
            result = self.compilers.ours(
                self.source, program.edition, *self.topic.badc, *level, *output)
            if result.returncode != (want[0] if is_interpreted else 0):
                return Difference(f"{name}: badc: {first_message(result)}", program)
            # A panic ends the program here, with its output so far.
            has_panic = want[0] == 101 or "catch_unwind" in program.text
            if "abort" in name and has_panic:
                self.program.unlink(missing_ok=True)
                break
            status, got = want[0], result.stdout.split("\n")
            if not is_interpreted:
                status, got = self.compilers.output(self.program)
            for i, (theirs, ours) in enumerate(zip(want[1], got)):
                accepts = self.topic.accepts
                if theirs != ours and not (accepts and accepts(want[1][:i], theirs, ours)):
                    what = f"{name}: line {i + 1}\n  rustc: {theirs[:400]}\n  badc:  {ours[:400]}"
                    return Difference(what, program)
            if (status, len(got)) != (want[0], len(want[1])):
                what = f"{name}: it ends with {status} after {len(got)} lines, and rustc's with "
                return Difference(what + f"{want[0]} after {len(want[1])}", program)
        return None


def smaller(text: str) -> list[str]:
    """The program without one of its statements or blocks, the largest first, and with the
    argument of a call in place of the call."""
    opened, spans, calls, start = [], set(), [], 0
    strings = re.compile(r'"(?:\\.|[^"\\])*"|\'(?:\\.[^\']*|[^\'\\])\'')
    hidden = strings.sub(lambda m: "_" * len(m[0]), text)
    for i, c in enumerate(hidden):
        if c in "{(":
            opened.append((start, i))
            start = i + 1
        elif c in "})" and opened:
            before, bracket = opened.pop()
            start = i + 1
            if c == "}":
                spans |= {(before, i + 1), (bracket + 1, i)}
                continue
            start = before
            name = re.search(r"\w+$", hidden[:bracket])
            if name and "," not in hidden[bracket:i]:
                calls.append(text[: name.start()] + text[bracket + 1 : i] + text[i + 1 :])
        elif c == ";":
            spans.add((start, i + 1))
            start = i + 1
    spans = sorted((s for s in spans if hidden[s[0] : s[1]].strip()), key=lambda s: s[0] - s[1])
    return [text[:a] + text[b:] for a, b in spans] + calls


def smaller_programs(program: Program) -> list[Program]:
    if isinstance(program, Whole):
        return [dataclasses.replace(program, text=text) for text in smaller(program.text)]
    count, found = len(program.items), []
    for size in (count // 2, count // 4, 1):
        for at in range(0, count, max(size, 1)):
            found.append(program.of([i for i in range(count) if not at <= i < at + size]))
    for i, item in enumerate(program.items):
        for text in smaller(item):
            items = [*program.items[:i], text, *program.items[i + 1 :]]
            found.append(dataclasses.replace(program, items=items))
    return found


def reduced(check: Check, found: Difference, jobs: int) -> Difference:
    """A smaller program with a difference, as far as leaving out parts of it leads."""

    def tried(job: tuple[int, Program]) -> Difference | None:
        i, program = job
        source = check.source.with_stem(f"{check.source.stem}-{i}")
        own = Check(check.compilers, check.topic, source)
        try:
            return own.difference(program)
        except Skipped:
            return None
        finally:
            own.source.unlink(missing_ok=True)
            own.program.unlink(missing_ok=True)

    def size(difference: Difference) -> int:
        return len(difference.program.text)

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        start, last = 0, size(found) + 1
        while True:
            programs = smaller_programs(found.program)
            if start >= len(programs):
                if size(found) == last:
                    return found
                start, last = 0, size(found)
                continue
            differences = pool.map(tried, enumerate(programs[start : start + jobs]))
            smallest = min((d for d in differences if d), key=size, default=None)
            if smallest:
                found = smallest
            else:
                start += jobs


# What several topics use.

LOUD = """\
use std::cell::{Cell, RefCell}; use std::fmt::Write;
thread_local!(static LOG: RefCell<String> = RefCell::new(String::new()));
fn log(s: &str) { LOG.with(|l| l.borrow_mut().push_str(s)); }
fn logged() -> String { LOG.with(|l| std::mem::take(&mut *l.borrow_mut())) }
"""


def leaks(before: list[str], theirs: str, ours: str) -> bool:
    """The reference loses values when a destructor panics (rust-lang/rust#47949), and badc drops
    each of them once."""
    runs = [line for line in [*before, theirs] if not line.startswith(" ")]
    is_loud = runs and " loud:" in runs[-1]
    return bool(is_loud) and " left 0 " in ours and "TWICE" not in ours and " left 0 " not in theirs


# A program in which the functions and the destructor of an allocator panic has no defined behavior.
MOVES = LOUD + """\
use std::alloc::{AllocError, Allocator, Global, Layout}; use std::ptr::NonNull;
thread_local!(static ALIVE: RefCell<Vec<u32>> = RefCell::new(Vec::new());
    static AT: Cell<u32> = Cell::new(0); static LAST: Cell<u32> = Cell::new(0);
    static NEXT: Cell<u32> = Cell::new(0); static LOUD: Cell<bool> = Cell::new(false);
    static BLOCKS: Cell<usize> = Cell::new(0));
fn tick() {
    AT.with(|a| a.set(a.get() + 1));
    if AT.with(|a| a.get()) == LAST.with(|l| l.get()) { log("!"); panic!(); }
}
fn begin() -> u32 {
    let id = NEXT.with(|x| { x.set(x.get() + 1); x.get() });
    ALIVE.with(|a| a.borrow_mut().push(id));
    id
}
fn end(id: u32) {
    ALIVE.with(|a| {
        let mut a = a.borrow_mut();
        match a.iter().position(|x| *x == id) { Some(i) => { a.swap_remove(i); } None => log("TWICE") }
    });
}
struct D(u32, u32);
impl Drop for D {
    fn drop(&mut self) {
        log(&format!(" {}", self.0));
        end(self.1);
        if LOUD.with(|l| l.get()) && !std::thread::panicking() { tick(); }
    }
}
struct A(u32, u32);
impl Drop for A { fn drop(&mut self) { log(&format!(" A{}", self.0)); end(self.1); } }
unsafe impl Allocator for A {
    fn allocate(&self, l: Layout) -> Result<NonNull<[u8]>, AllocError> {
        log(&format!(" +{}", l.size()));
        BLOCKS.with(|b| b.set(b.get() + 1));
        Global.allocate(l)
    }
    unsafe fn deallocate(&self, p: NonNull<u8>, l: Layout) {
        log(&format!(" -{}", l.size()));
        BLOCKS.with(|b| b.set(b.get() - 1));
        unsafe { Global.deallocate(p, l) }
    }
}
#[inline(never)] fn mk(n: u32) -> D { tick(); D(n, begin()) }
#[inline(never)] fn al(n: u32) -> A { tick(); A(n, begin()) }
#[inline(never)] fn vc(a: D, b: D, of: A) -> Vec<D, A> { let mut v = Vec::new_in(of); v.push(a); tick(); v.push(b); v }
#[inline(never)] fn eat<T>(t: T) -> bool { tick(); let _t = t; tick(); true }
#[inline(never)] fn see(d: &D) -> bool { tick(); d.0 % 3 != 0 }
#[inline(never)] fn id<T>(t: T) -> T { tick(); t }
#[inline(never)] fn c(x: u32, n: u32) -> bool { tick(); (x + n) % 3 == 0 }
#[inline(never)] fn two(a: D, b: D) -> u32 { tick(); drop(a); tick(); b.0 }
#[inline(never)] fn call<F: FnOnce(u32) -> bool>(f: F, n: u32) -> bool { tick(); let b = f(n); tick(); b }
fn some(x: u32, d: D) -> Option<D> { tick(); if x % 2 == 0 { Some(d) } else { None } }
#[inline(never)] fn stop(n: u32) -> u32 { tick(); if n > 9 { log("."); panic!(); } n }
#[inline(never)] fn no(n: u32) -> ! { tick(); let d = mk(n); log("."); std::panic::resume_unwind(Box::new(d.0)) }
struct P { a: D, b: D }
struct Q { p: P, o: Option<D>, n: u32 }
fn run(f: fn(u32), x: u32, last: u32, loud: bool) -> (u32, String) {
    AT.with(|a| a.set(0)); LAST.with(|a| a.set(last)); LOUD.with(|l| l.set(loud));
    ALIVE.with(|a| a.borrow_mut().clear()); BLOCKS.with(|b| b.set(0));
    let ok = std::panic::catch_unwind(|| f(x)).is_ok();
    let left = ALIVE.with(|a| a.borrow().len()) + BLOCKS.with(|b| b.get());
    (AT.with(|a| a.get()), format!("{} left {left} ok {ok}", logged()))
}
fn all(name: &str, f: fn(u32)) {
    std::panic::set_hook(Box::new(|_| {}));
    for x in 0..3 { for loud in [false, true] {
        let (count, s) = run(f, x, 0, loud);
        println!("{name}({x}){}:{s}", if loud { " loud" } else { "" });
        for k in 1..=count.min(45) { println!("  {k}:{}", run(f, x, k, loud).1); }
    } }
}
"""


class Moves:
    """Writes functions, and knows which variables have a value: `yes`, `no`, or `maybe`."""

    # The parts of each type that can move on their own, and the type as it is written.
    PARTS = {"D": [""], "P": [".a", ".b"], "T": [".0", ".1"], "B": [".a", ".b"], "C": [".a", ".b"],
             "O": [""], "V": [""], "Q": [".p.a", ".p.b", ".o"]}
    TYPES = {"D": "D", "P": "P", "T": "(D, D)", "B": "Box<P>", "C": "Box<P, A>", "O": "Option<D>",
             "V": "Vec<D, A>", "Q": "Q"}

    def __init__(self, rnd: random.Random, ends: list[str]):
        """`ends` are functions that only a panic leaves for some arguments."""
        self.rnd, self.count, self.depth = rnd, 0, 0
        self.ends = ends
        self.loops: list[str] = []
        # The variables around a loop: another turn needs them.
        self.locked: list[set[str]] = []

    def name(self, prefix: str = "v") -> str:
        self.count += 1
        return f"{prefix}{self.count}"

    @staticmethod
    def copy(env: dict) -> dict:
        return {name: (kind, dict(parts)) for name, (kind, parts) in env.items()}

    @staticmethod
    def merge(a: dict | None, b: dict | None) -> dict | None:
        """What is known where two paths meet, of which None does not come there."""
        if a is None or b is None:
            return b if a is None else a
        return {
            name: (kind, {p: v if v == b[name][1][p] else "maybe" for p, v in parts.items()})
            for name, (kind, parts) in a.items() if name in b
        }

    def is_free(self, name: str) -> bool:
        return not any(name in names for names in self.locked)

    def whole(self, env: dict, kinds: str) -> list[str]:
        return [name for name, (kind, parts) in env.items()
                if kind in kinds and self.is_free(name) and set(parts.values()) == {"yes"}]

    def places(self, env: dict) -> list[str]:
        """The places of the type D with a value."""
        return [name + part for name, (kind, parts) in env.items() if self.is_free(name)
                for part, state in parts.items()
                if state == "yes" and kind not in "OV" and part != ".o"]

    @staticmethod
    def take(env: dict, place: str) -> str:
        for name, (_, parts) in env.items():
            for part in parts:
                if name + part == place or name == place or (name + part).startswith(place + "."):
                    parts[part] = "no"
        return place

    def single(self, env: dict) -> str:
        """A value of the type D."""
        draw, places = self.rnd.random(), self.places(env)
        if places and draw < 0.5:
            return self.take(env, self.rnd.choice(places))
        if draw < 0.6:
            return f"id({self.single(env)})"
        return f"mk({self.rnd.randrange(1, 90)})"

    def condition(self, env: dict) -> str:
        places = self.places(env)
        if places and self.rnd.random() < 0.3:
            return f"see(&{self.rnd.choice(places)})"
        return f"c(x, {self.rnd.randrange(9)})"

    def allocator(self) -> str:
        return f"al({self.rnd.randrange(1, 90)})"

    def value(self, env: dict, kind: str) -> str:
        whole = self.whole(env, kind)
        if kind != "D" and whole and self.rnd.random() < 0.4:
            return self.take(env, self.rnd.choice(whole))
        match kind:
            case "D":
                return self.single(env)
            case "P" if (boxes := self.whole(env, "BC")) and self.rnd.random() < 0.4:
                return f"*{self.take(env, self.rnd.choice(boxes))}"
            case "P":
                return f"P {{ a: {self.single(env)}, b: {self.single(env)} }}"
            case "T":
                return f"({self.single(env)}, {self.single(env)})"
            case "B":
                return f"Box::new({self.value(env, 'P')})"
            case "C":
                return f"Box::new_in({self.value(env, 'P')}, {self.allocator()})"
            case "V":
                return f"vc({self.single(env)}, {self.single(env)}, {self.allocator()})"
            case "O":
                return f"some(x + {self.rnd.randrange(2)}, {self.single(env)})"
            case _:
                return f"Q {{ p: {self.value(env, 'P')}, o: {self.value(env, 'O')}, n: 1 }}"

    def branches(self, env: dict, kind: str) -> tuple[str, dict | None]:
        """A value from one of several paths."""
        condition, way = self.condition(env), self.rnd.randrange(4)

        def end(code: str, after: dict | None) -> str:
            return f"{code}\n{'return' if after is None else self.value(after, kind)}"

        if way == 0:
            (a, first), (b, second) = (self.block(self.copy(env), 1) for _ in range(2))
            text = f"if {condition} {{\n{end(a, first)}\n}} else {{\n{end(b, second)}\n}}"
            return text, self.merge(first, second)
        if way == 1:
            label, first = self.name("l"), self.copy(env)
            early = self.value(first, kind)
            code, second = self.block(self.copy(env), 1)
            text = f"'{label}: {{\nif {condition} {{ break '{label} {early}; }}\n{end(code, second)}\n}}"
            return text, self.merge(first, second)
        if way == 2:
            arms, after = [], None
            for i in range(3):
                code, left = self.block(self.copy(env), 1)
                arms.append(f"{i if i < 2 else '_'} => {{\n{end(code, left)}\n}}")
                after = self.merge(after, left)
            return "match x % 3 {\n" + "\n".join(arms) + "\n}", after
        label = self.name("l")
        self.locked.append(set(env))
        code, _ = self.block(self.copy(env), 2)
        self.locked.pop()
        after = self.copy(env)
        value = self.value(after, kind)
        text = f"'{label}: loop {{\n{{\n{code}\n}}\nif true {{ break '{label} {value}; }}\n}}"
        return text, after

    def block(self, env: dict, size: int) -> tuple[str, dict | None]:
        """Statements, and what is known after them, or None if they do not end there."""
        lines = []
        for _ in range(self.rnd.randrange(1, size + 3)):
            line, after = self.statement(env)
            lines.append(line)
            if after is None:
                return "\n".join(lines), None
            env = after
        return "\n".join(lines), env

    def inner(self, env: dict, size: int) -> tuple[str, dict | None]:
        """A block, with which its own variables end."""
        self.depth += 1
        code, after = self.block(self.copy(env), size)
        self.depth -= 1
        return code, after and {name: after[name] for name in after if name in env}

    def declared(self, env: dict, kind: str, state: str = "yes") -> str:
        name = self.name()
        env[name] = (kind, {part: state for part in self.PARTS[kind]})
        return name

    def statement(self, env: dict) -> tuple[str, dict | None]:
        rnd, kind = self.rnd, self.rnd.choice("DDDPTBCCOVQ")
        way = rnd.randrange(30)
        is_deep = self.depth >= 3
        singles, records = self.whole(env, "D"), self.whole(env, "PT")
        if way <= 4:
            value = self.value(env, kind)
            return f"let mut {self.declared(env, kind)} = {value};", env
        if way == 5 and not is_deep:
            value, after = self.branches(self.copy(env), kind)
            if after is None:
                return f"let {self.name()} = {value};", None
            after = {name: after[name] for name in after if name in env}
            return f"let mut {self.declared(after, kind)} = {value};", after
        if way == 6:
            return f"let mut {self.declared(env, kind, 'no')}: {self.TYPES[kind]};", env
        if way <= 8:
            return self.assign(env)
        if way == 9:
            return self.assign_part(env)
        if way <= 11 and (places := self.places(env) + self.whole(env, "PTBCOVQ")):
            return f"eat({self.take(env, rnd.choice(places))});", env
        if way == 12:
            return f"two({self.single(env)}, {self.single(env)});", env
        if way == 13 and not is_deep:
            condition = self.condition(env)
            first, a = self.inner(env, 2)
            if rnd.random() < 0.4:
                return f"if {condition} {{\n{first}\n}}", self.merge(a, self.copy(env))
            second, b = self.inner(env, 2)
            return f"if {condition} {{\n{first}\n}} else {{\n{second}\n}}", self.merge(a, b)
        if way == 14 and not is_deep:
            arms, after = [], None
            for i in range(3):
                code, left = self.inner(env, 1)
                arms.append(f"{i if i < 2 else '_'} => {{\n{code}\n}}")
                after = self.merge(after, left)
            return "match x % 3 {\n" + "\n".join(arms) + "\n}", after
        if way == 15 and not is_deep:
            return self.loop(env)
        if way == 16 and self.loops:
            jump = rnd.choice(["break", "continue"])
            return f"if {self.condition(env)} {{ {jump} '{rnd.choice(self.loops)}; }}", env
        if way == 17:
            after = self.copy(env)
            condition, value = self.condition(env), self.single(after)
            return f"let _ = {condition} {rnd.choice(['&&', '||'])} eat({value});", self.merge(env, after)
        if way == 18:
            return self.matched(env)
        if way == 19:
            value, without = self.optional(env)
            code, after = self.without(without, value)
            end = "" if after is None else "\nreturn;"
            name = self.declared(env, "D")
            return f"let Some(mut {name}) = {value} else {{\n{code}{end}\n}};", env
        if way == 20 and singles:
            name, call = self.take(env, rnd.choice(singles)), self.name("f")
            if rnd.random() < 0.6:
                return self.object_call(name, call), env
            return f"let {call} = move || see(&{name});\n{call}();", env
        if way == 21 and records:
            name, i = rnd.choice(records), rnd.randrange(2)
            kind, parts = env[name]
            parts[self.PARTS[kind][i]] = "no"
            part = self.declared(env, "D")
            pattern = {"P": ("P {{ a: mut {}, .. }}", "P {{ b: mut {}, .. }}"),
                       "T": ("(mut {}, _)", "(_, mut {})")}[kind][i].format(part)
            return f"let {pattern} = {name};", env
        if way == 22 and singles:
            name = rnd.choice(singles)
            value = f"mk({rnd.randrange(90)})"
            return f"let mut {self.declared(env, 'D')} = std::mem::replace(&mut {name}, {value});", env
        if way == 23 and self.depth and rnd.random() < 0.4:
            return "return;", None
        if way == 24 and (options := self.whole(env, "O")):
            return self.filled(env, rnd.choice(options)), env
        if way == 29 and self.ends:
            return f"{rnd.choice(self.ends)}(x, {rnd.randrange(5)});", env
        if way >= 27 and (vectors := self.whole(env, "V")):
            return self.changed(env, rnd.choice(vectors)), env
        if way >= 25:
            return self.borrowed(env)
        if is_deep:
            return "tick();", env
        code, after = self.inner(env, 2)
        return f"{{\n{code}\n}}", after

    def object_call(self, name: str, call: str) -> str:
        """A call that consumes a boxed object, which owns the variable `name`."""
        rnd, family = self.rnd, self.rnd.choice(["Fn", "FnMut", "FnOnce"])
        use = f"eat({name})" if family == "FnOnce" and rnd.random() < 0.5 else f"see(&{name})"

        def boxed(value: str, traits: str) -> str:
            if rnd.random() < 0.5:
                return f"Box::new({value}) as Box<dyn {traits}>"
            return f"Box::new_in({value}, {self.allocator()}) as Box<dyn {traits}, A>"

        send = rnd.choice(["", " + Send"])
        value = boxed(f"move |n: u32| {use} == (n > 1)", f"{family}(u32) -> bool{send}")
        return rnd.choice([
            f"call({value}, x);", f"Some(x).map({value});",
            f"call({boxed(value, 'FnOnce(u32) -> bool')}, x);", f"let mut {call} = {value};\n{call}(x);"])

    def changed(self, env: dict, name: str) -> str:
        """Lets elements come to a vector or leave it."""
        i, element = self.name("i"), self.name()
        ways = [
            f"{name}.push({self.rnd.choice(['mk(7)', 'mk(8)'])});", f"eat({name}.pop());", f"{name}.truncate(1);",
            f"{name}.retain(see);", f"{name}.shrink_to_fit();", f"{name}.swap_remove(0);",
            f"for {i} in &{name} {{ see({i}); }}", f"{name}.resize_with(4, || mk(9));",
            f"{name} = vc(mk(1), mk(2), al(3));", f"{name}.insert(1, mk(3));",
        ]
        if self.rnd.random() < 0.6:
            return self.rnd.choice(ways)
        end = self.rnd.choice(["", f"\nif c(x, {i} as u32) {{ break; }}"])
        return f"for ({i}, {element}) in {self.take(env, name)}.into_iter().enumerate() {{\neat({element});{end}\n}}"

    def assign(self, env: dict) -> tuple[str, dict]:
        names = [name for name in env if self.is_free(name)]
        if not names:
            return "tick();", env
        name = self.rnd.choice(names)
        kind, parts = env[name]
        value = self.value(env, kind)
        parts.update(dict.fromkeys(parts, "yes"))
        return f"{name} = {value};", env

    def assign_part(self, env: dict) -> tuple[str, dict]:
        """A field gets a value while the rest of its struct has one."""
        places = [
            (name, part) for name, (kind, parts) in env.items()
            if kind in "PTQ" and self.is_free(name) for part in parts
            if part != ".o" and all(v == "yes" for p, v in parts.items() if p != part)
        ]
        if not places:
            return "tick();", env
        name, part = self.rnd.choice(places)
        value, parts = self.single(env), env[name][1]
        if any(v != "yes" for p, v in parts.items() if p != part):
            return f"eat({value});", env
        parts[part] = "yes"
        return f"{name}{part} = {value};", env

    def loop(self, env: dict) -> tuple[str, dict]:
        i, label = self.name("i"), self.name("l")
        self.locked.append(set(env))
        self.loops.append(label)
        code, after = self.inner(env, 3)
        self.loops.pop()
        self.locked.pop()
        left, last = self.copy(env), ""
        if after is not None and (places := self.places(left)) and self.rnd.random() < 0.6:
            last = f"\nif c(x, {i}) {{ eat({self.take(left, self.rnd.choice(places))}); break; }}"
        text = f"'{label}: for {i} in 0..3u32 {{\n{{\n{code}\n}}{last}\n}}"
        return text, self.merge(self.copy(env), left)

    def optional(self, env: dict) -> tuple[str, dict]:
        """An option to take apart, and what is known where it has no value: a variable stays
        there, and can get one."""
        without, options = self.copy(env), self.whole(env, "O")
        if options and self.rnd.random() < 0.7:
            return self.take(env, self.rnd.choice(options)), without
        return self.value(env, "O"), self.copy(env)

    def filled(self, env: dict, name: str) -> str:
        """Gives an option another value through a reference."""
        how = self.rnd.choice(["insert({})", "replace({})", "get_or_insert_with(|| {})"])
        value = f"mk({self.rnd.randrange(90)})" if "with" in how else self.single(env)
        return f"{name}.{how.format(value)};"

    def without(self, env: dict, value: str) -> tuple[str, dict | None]:
        """The branch for an option without a value, which it can get there."""
        late = self.filled(env, value) + "\n" if value in env and self.rnd.random() < 0.7 else ""
        code, after = self.inner(env, 1)
        return late + code, after

    def borrowed(self, env: dict) -> tuple[str, dict | None]:
        """Branches that look into a temporary, which lives as long as they do."""
        rnd, name, value = self.rnd, self.name(), f"id({self.value(env, 'O')})"
        head = rnd.choice(["&{}", "&mut {}", "{}.as_ref()", "{}.as_mut()"]).format(value)
        if rnd.random() < 0.2:
            self.locked.append(set(env))
            code, _ = self.inner(env, 1)
            self.locked.pop()
            return f"for {name} in {head} {{\nsee({name});\n{code}\n}}", env
        (first, a), (second, b) = self.inner(env, 1), self.inner(env, 1)
        first = f"see({name});\n{first}" + ("" if a is None else f"\nsee({name});")
        if rnd.random() < 0.4:
            text = f"if let Some({name}) = {head} {{\n{first}\n}} else {{\n{second}\n}}"
        else:
            otherwise = rnd.choice(["None", "_"])
            text = (f"match {head} {{\nSome({name}) => {{\n{first}\n}}\n"
                    f"{otherwise} => {{\n{second}\n}}\n}}")
        return text, self.merge(a, b)

    def matched(self, env: dict) -> tuple[str, dict | None]:
        name = self.name()
        value, without = self.optional(env)
        inside = self.copy(env)
        inside[name] = ("D", {"": "yes"})
        first, a = self.inner(inside, 2)
        second, b = self.without(without, value)
        if a is not None:
            a.pop(name, None)
        after, guard, more = self.merge(a, b), "", ""
        if self.rnd.random() < 0.5:
            guard, more = f" if see(&{name})", f"Some({name}) => {{ eat({name}); }}\n"
            after = self.merge(after, self.copy(env))
        elif self.rnd.random() < 0.3:
            text = f"if let Some(mut {name}) = {value} {{\n{first}\n}} else {{\n{second}\n}}"
            return text, after
        otherwise = self.rnd.choice(["None", "_"])
        arms = f"Some(mut {name}){guard} => {{\n{first}\n}}\n{more}{otherwise} => {{\n{second}\n}}"
        return f"match {value} {{\n{arms}\n}}", after


def without_end(rnd: random.Random, name: str) -> str:
    """A function that returns at once for some arguments, and does not return for the others."""
    test = rnd.choice(["x == 1", "x != 2", "x + n > 3", "n < x", "x == 0 || n == 2"])
    body = rnd.choice([
        "loop { i += 1; stop(i); }", "loop { i += 1 + stop(i) % 2; }", "no(i)",
        "let d = mk(i + 50); loop { i += 1; see(&d); stop(i); }",
        "let a = [i, x, n, i + 1]; loop { i += 1; stop(i + a[(i % 4) as usize] % 2); }",
        "loop { if c(x, i) { no(i) } i += 1; }",
    ])
    value = rnd.choice(["n", "x + n", "7"])
    first, second = f"return {value};", f"let mut i = n + 1; i += x;\n{body}"
    if rnd.random() < 0.5:
        code = f"if {test} {{ {first} }}\n{second}"
    else:
        code = f"if !({test}) {{\n{second}\n}}\n{value}"
    return f"#[inline(never)] #[allow(unused_mut)] fn {name}(x: u32, n: u32) -> u32 {{\n{code}\n}}"


@topic("moves", accepts=leaks)
def moves(rnd: random.Random) -> Program:
    """values that move between variables, fields, and branches, in loops and out of them, with a
    panic at each call in turn, also in the destructors: which destructors run, and in which order"""
    functions, calls = [], []
    ends = [f"g{i}" for i in range(rnd.randrange(3))]
    functions += [without_end(rnd, name) for name in ends]
    for i in range(rnd.randrange(2, 5)):
        code, _ = Moves(rnd, ends).block({}, 9)
        functions.append(f"fn f{i}(x: u32) {{\n{code}\n}}")
        calls.append(f'all("f{i}", f{i});')
    return Whole("\n".join([MOVES, *functions, "fn main() {", *calls, "}", ""]))


FUTURES = LOUD + """\
use std::future::Future; use std::pin::Pin; use std::task::{Context, Poll, Waker};
struct Wait(u32);
impl Future for Wait {
    type Output = u32;
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> {
        if self.0 == 0 { Poll::Ready(7) } else { self.0 -= 1; Poll::Pending }
    }
}
struct Big<const N: usize>([u8; N]);
#[inline(never)] fn big<const N: usize>(s: u32) -> Big<N> {
    let mut b = Big([0; N]);
    for i in 0..N { b.0[i] = (s as usize * 31 + i * 7) as u8; }
    b
}
#[inline(never)] fn sum(b: &[u8]) -> u32 {
    b.iter().fold(17u32, |a, x| a.wrapping_mul(31).wrapping_add(*x as u32))
}
#[inline(never)] fn mix<const N: usize>(b: &Big<N>, s: u32) -> Big<N> {
    let mut c = Big(b.0);
    for x in c.0.iter_mut() { *x = x.wrapping_mul(3).wrapping_add(s as u8); }
    c
}
struct D(u32, [u8; 9]);
impl D {
    fn new(n: u32) -> D { D(n, [n as u8; 9]) }
    fn is_whole(&self) -> bool { self.1.iter().all(|x| *x == self.0 as u8) }
    fn get(&self) -> u32 { assert!(self.is_whole()); self.0 }
}
impl Drop for D {
    fn drop(&mut self) { log(&format!("d{}{} ", self.0, if self.is_whole() { "" } else { "BAD" })); }
}
struct Pair<const N: usize> { a: Big<N>, n: u32, d: Option<D> }
async fn pass<T>(t: T, n: u32) -> T { Wait(n).await; t }
fn check(n: u32) { if n % 11 == 3 { log("panic "); panic!("p"); } }
fn some<T>(n: u32, t: T) -> Option<T> { if n % 4 == 1 { None } else { Some(t) } }
fn res<T>(n: u32, t: T) -> Result<T, D> { if n % 4 == 1 { Err(D::new(n % 90 + 100)) } else { Ok(t) } }
type Task = Pin<Box<dyn Future<Output = u32>>>;
fn poll(f: &mut Task) -> Result<Poll<u32>, ()> {
    let mut context = Context::from_waker(Waker::noop());
    let once = std::panic::AssertUnwindSafe(|| f.as_mut().poll(&mut context));
    std::panic::catch_unwind(once).map_err(|_| ())
}
fn run(name: &str, make: &dyn Fn() -> Task) {
    std::panic::set_hook(Box::new(|_| {}));
    let mut n = 0;
    {
        let mut f = make();
        while n < 4000 {
            n += 1;
            match poll(&mut f) {
                Ok(Poll::Ready(v)) => { log(&format!("={v}")); break; }
                Ok(Poll::Pending) => {}
                Err(()) => { log("caught"); break; }
            }
        }
    }
    println!("{name} {n} {}", logged());
    for k in 0..n.min(25) {
        { let mut f = make(); for _ in 0..k { let _ = poll(&mut f); } }
        println!("{name} dropped after {k}: {}", logged());
    }
}
"""


class Futures:
    """Writes the bodies of async functions. A scope is a list of names with their types: `u` for
    u32, `d` for a value with a destructor, and a number for so many bytes, negative by reference."""

    SIZES = (1, 2, 3, 5, 8, 16, 17, 33, 64, 100, 200, 333)

    def __init__(self, rnd: random.Random, callable_: int):
        self.rnd, self.callable, self.count = rnd, callable_, 0

    def name(self, prefix: str = "v") -> str:
        self.count += 1
        return f"{prefix}{self.count}"

    def number(self, scope: list, depth: int = 0) -> str:
        choices = [lambda: f"{self.rnd.randrange(100)}u32", lambda: "x"]
        for name, kind in scope:
            text = {"u": name, "d": f"{name}.get()"}.get(kind, f"sum(&{name}.0)")
            choices += [lambda text=text: text] * 2
        if depth < 2:
            def one():
                return self.number(scope, depth + 1)

            choices += [lambda: f"({one()}).wrapping_add({one()})",
                        lambda: f"({one()}) ^ {self.wait(scope, depth + 1)}",
                        lambda: self.wait(scope, depth + 1)]
        return self.rnd.choice(choices)()

    def wait(self, scope: list, depth: int = 0) -> str:
        way = self.rnd.randrange(5)
        if way == 0 and self.callable and depth < 2:
            called = self.rnd.randrange(self.callable)
            return f"f{called}({self.number(scope, depth + 1)} % 9).await"
        if way == 1 and depth < 2:
            return f"pass({self.number(scope, depth + 1)}, {self.rnd.randrange(2)}).await"
        if way == 2:
            return "async { Wait(1).await + x % 5 }.await"
        return f"Wait({self.rnd.randrange(3)}).await"

    def bytes(self, scope: list, size: int, depth: int = 0) -> str:
        same = [name for name, kind in scope if kind in (size, -size)]
        choices = [lambda: f"big::<{size}>({self.number(scope, 2)})"]
        if same:
            choices += [lambda: f"mix(&{self.rnd.choice(same)}, {self.number(scope, 2)})"] * 3
        if depth < 2:
            def block():
                return f"{{\n{self.block(scope, 1)}\n{self.bytes(scope, size, depth + 1)}\n}}"

            def match():
                values = [self.bytes(scope, size, depth + 1) for _ in range(2)]
                return (f"match {self.number(scope, 1)} % 3 {{\n0 => {values[0]},\n1 => {block()}\n"
                        f"_ => {values[1]}\n}}")

            def leave():
                return (f"'q: {{\nlet t = {self.bytes(scope, size, depth + 1)};\n"
                        f"if {self.number(scope, 1)} % 3 == 0 {{ break 'q mix(&t, 1); }}\n"
                        f"{self.wait(scope)};\nmix(&t, {self.number(scope, 1)})\n}}")

            choices += [lambda: f"if {self.number(scope, 1)} % 2 == 0 {block()} else {block()}",
                        lambda: f"pass({self.bytes(scope, size, depth + 1)}, 1).await",
                        match, lambda: self.loop(scope, size), leave]
        return self.rnd.choice(choices)()

    def loop(self, scope: list, size: int) -> str:
        i, t = self.name("i"), self.name("t")
        inside = self.block([*scope, (i, "u"), (t, size)], 1)
        return (f"{{\nlet mut {i} = 0u32;\nloop {{\n{i} += 1;\nlet {t} = {self.bytes(scope, size, 2)};\n"
                f"if {i} > {self.rnd.randrange(1, 4)} {{ break mix(&{t}, {i}); }}\n{inside}\n}}\n}}")

    def block(self, scope: list, depth: int = 0) -> str:
        scope, lines = list(scope), []
        for _ in range(self.rnd.randrange(1, 4 if depth else 7)):
            lines.append(self.statement(scope, depth))
        lines.append(f"acc = acc.rotate_left(5) ^ {self.number(scope, 2)};")
        return "\n".join(lines)

    def statement(self, scope: list, depth: int) -> str:
        """A statement, which can add names to the scope."""
        rnd, way = self.rnd, self.rnd.randrange(27)
        number, wait, size = self.number, self.wait, self.rnd.choice(self.SIZES)
        owned = [(n, k) for n, k in scope if isinstance(k, int) and k > 0]
        loud = [n for n, k in scope if k == "d"]
        value = self.count % 200
        if way <= 1:
            name, text = self.name(), number(scope)
            scope.append((name, "u"))
            return f"let {name} = {text};"
        if way <= 4:
            name, text = self.name(), self.bytes(scope, size, depth)
            scope.append((name, size))
            return f"let mut {name} = {text};"
        if way == 5:
            scope.append((name := self.name("d"), "d"))
            return f"let {name} = D::new({value} + (x & 1));"
        if way == 6 and owned:
            of, kind = rnd.choice(owned)
            scope.append((name := self.name("r"), -kind))
            return f"let {name} = &{of};"
        if way == 7:
            return f"acc = acc.wrapping_mul(33) ^ {number(scope)};"
        if way == 11 and loud and depth == 0:
            name = rnd.choice(loud)
            return f"let {name} = pass({name}, 1).await;"
        if way == 12:
            return f"check({number(scope, 1)});"
        if way == 13:
            name, text = self.name(), self.bytes(scope, size, 2)
            otherwise = f"{self.block(scope, 2)}\nreturn {number(scope, 1)};"
            line = f"let Some(mut {name}) = some({number(scope, 1)}, {text}) else {{\n{otherwise}\n}};"
            scope.append((name, size))
            return line
        if way == 18:
            name, text = self.name(), self.bytes(scope, size, 2)
            line = (f"let {name} = async {{\nlet t = res({number(scope, 1)}, {text})?;\n{wait(scope)};\n"
                    f"Ok::<u32, D>(sum(&t.0))\n}}.await;\nlet {name} = match {name} {{\nOk(n) => n,\n"
                    f"Err(e) => {{\n{wait(scope)};\ne.get()\n}}\n}};")
            scope.append((name, "u"))
            return line
        if way == 19 and owned:
            of, kind = rnd.choice(owned)
            name = self.name("r")
            return f"let {name} = &{of}.0[{kind} / 2..];\n{wait(scope)};\nacc ^= sum({name});"
        if way == 20:
            name = self.name("d")
            line = (f"let {name};\nif {number(scope, 1)} % 2 == 0 {{\n{name} = D::new({value});\n"
                    f"{wait(scope)};\n}} else {{\n{wait(scope)};\n{name} = D::new({value} + 1);\n}}")
            scope.append((name, "d"))
            return line
        if way == 21:
            # A tuple: rustc drops the elements of an array that is partly moved in the wrong order.
            name = self.name()
            line = (f"let {name} = (D::new({value}), D::new({value} + 2));\n{wait(scope)};\n"
                    f"let (_, {name}) = {name};")
            scope.append((name, "d"))
            return line
        if way == 22:
            name, some, none = self.name(), self.name("t"), rnd.choice(["None", "_"])
            line = (f"let {name} = match some({number(scope, 1)}, {self.bytes(scope, size, 2)}) {{\n"
                    f"Some({some}) => {some},\n{none} => {{\n{self.block(scope, 2)}\n"
                    f"return {wait(scope)};\n}}\n}};")
            scope.append((name, size))
            return line
        if depth < 2 and (8 <= way <= 17 or way > 22):
            return self.nested(scope, depth, way, size)
        return f'log("w{self.count} ");\n{wait(scope)};'

    def nested(self, scope: list, depth: int, way: int, size: int) -> str:
        number, wait, value = self.number, self.wait, self.count % 200

        def inside(*names) -> str:
            return self.block([*scope, *names], depth + 1)

        if way == 8:
            return f"if {number(scope, 1)} % 2 == 0 {{\n{inside()}\n}} else {{\n{inside()}\n}}"
        if way == 9:
            i = self.name("i")
            return f"for {i} in 0..{self.rnd.randrange(1, 4)}u32 {{\n{inside((i, 'u'))}\n}}"
        a, b, i = self.name("a"), self.name("b"), self.name("i")
        pair = (f"Pair {{ a: {self.bytes(scope, size, 2)}, n: {number(scope, 1)}, "
                f"d: Some(D::new({value})) }}")
        if way == 10:
            return (f"match Some({pair}) {{\nSome(Pair {{ a: {a}, n: {b}, d }}) if {b} % 5 != 0 => {{\n"
                    f"{inside((a, size), (b, 'u'))}\n}}\nSome(p) => {{\n{inside()}\nacc ^= p.n;\n}}\n"
                    f"None => {{\n{inside()}\n}}\n}}")
        if way == 14:
            return (f"let {a} = {pair};\nif {number(scope, 1)} % 2 == 0 {{\nlet {b} = {a}.d;\n{inside()}\n"
                    f"drop({b});\n}}\n{wait(scope)};\nacc ^= sum(&{a}.a.0) ^ {a}.n;")
        if way == 15:
            return (f"let {a} = async {{ {wait(scope)} ^ {number(scope, 1)} }};\n{inside()}\n"
                    f"acc ^= {a}.await;")
        both = f"({number(scope, 1)}, (D::new({value}), {self.bytes(scope, size, 2)}))"
        if way == 23:
            return (f"match res{both} {{\nOk(({a}, {b})) => {{\n{inside((a, 'd'), (b, size))}\n}}\n"
                    f"Err({a}) => {{\n{inside((a, 'd'))}\n}}\n}}")
        if way == 24:
            later = self.rnd.choice([f"{a} = Some(D::new({value} + 1))", f"{a}.insert(D::new({value} + 1))"])
            return (f"let mut {a} = some({number(scope, 1)}, D::new({value}));\nmatch {a} {{\n"
                    f"None => {{\n{inside()}\n{later};\n}}\nSome(ref {b}) => {{\nacc ^= {b}.get();\n"
                    f"{inside()}\nacc ^= {b}.get();\n}}\n}}\n{wait(scope)};\n"
                    f"acc ^= {a}.map_or(0, |d| d.get());")
        if way == 25:
            return (f"if let Some({b}) = &some{both} {{\n{inside()}\nacc ^= {b}.0.get() ^ sum(&{b}.1.0);\n"
                    f"}} else {{\n{inside()}\n}}")
        if way == 26:
            return (f"let mut {a} = some{both};\nmatch {a} {{\nSome(({b}, _)) => {{\n{inside((b, 'd'))}\n}}\n"
                    f"None => {{\n{a}.insert((D::new({value} + 3), big(x)));\n{inside()}\n}}\n}}")
        if way == 16:
            text = self.bytes([*scope, (i, "u")], size, 2)
            return (f"let mut {i} = 0u32;\nwhile let Some({a}) = some({i}, {text}) {{\n{i} += 1;\n"
                    f"{inside((a, size), (i, 'u'))}\nif {i} > 3 {{ break; }}\n}}")
        jump = self.rnd.choice(["continue", "break"])
        return (f"'{a}: for {i} in 0..3u32 {{\nlet {b} = D::new({value});\nfor j in 0..3u32 {{\n"
                f"{self.block([*scope, (i, 'u'), ('j', 'u')], 2)}\n"
                f"if ({i} + j) % 3 == {self.rnd.randrange(3)} {{ {jump} '{a}; }}\n}}\n"
                f"acc ^= {b}.get();\n{wait(scope)};\n}}")


@topic("futures", rustc=("-C", "overflow-checks=on"), badc=("--rust-debug-assertions",))
def futures(rnd: random.Random) -> Program:
    """async functions that keep values of many sizes while they wait: their results, and which
    destructors run after a panic, and when a future is dropped after each number of polls"""
    functions, calls = [], []
    for i in range(rnd.randrange(2, 5)):
        body = Futures(rnd, i)
        functions.append(f"async fn f{i}(x: u32) -> u32 {{\nlet mut acc = x;\n{body.block([])}\n"
                         f"{body.block([])}\nacc\n}}")
        calls.append(f'for x in [0, 1, 6] {{ run("f{i}", &move || Box::pin(f{i}(x))); }}')
    allowed = "#![allow(unused, dead_code, unreachable_code)]"
    return Whole("\n".join([allowed, FUTURES, *functions, "fn main() {", *calls, "}", ""]))


def limits(bits: int, is_signed: bool) -> tuple[int, int]:
    """The least and the greatest number of a type."""
    return (-(1 << bits - 1), (1 << bits - 1) - 1) if is_signed else (0, (1 << bits) - 1)


def shown_calls(lines: list[str], calls: list[str], edition: str = "2024") -> Parts:
    """Declarations, of which the first two are for all, and statements that each print."""
    functions = [f"fn c{i}() {{ {call.strip()} }}" for i, call in enumerate(calls)]
    shown = [""] * (len(lines) - 2) + [f"c{i}();" for i in range(len(calls))]
    items = [*lines[2:], *functions]
    return Parts("\n".join(lines[:2]), items, shown, edition, is_strict=True)


ORDER = """\
#![allow(warnings)]
use std::ops::*;
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)] struct V(i32);
macro_rules! op { ($($t:ident $f:ident $o:tt;)*) => { $(impl $t for V { type Output = V;
    fn $f(self, o: V) -> V { print!("[{}{}{}] ", self.0, stringify!($o), o.0);
    V((self.0 $o o.0) % 1000) } })* } }
op! { Add add +; Sub sub -; Mul mul *; }
impl AddAssign for V { fn add_assign(&mut self, o: V) { print!("[{}+={}] ", self.0, o.0);
    self.0 = (self.0 + o.0) % 1000; } }
impl AddAssign<i32> for V { fn add_assign(&mut self, o: i32) { print!("[{}+={}i] ", self.0, o);
    self.0 = (self.0 + o) % 1000; } }
impl Neg for V { type Output = V; fn neg(self) -> V { print!("[-{}] ", self.0); V(-self.0) } }
impl Index<usize> for S { type Output = i32; fn index(&self, i: usize) -> &i32 { print!("ix{i} ");
    [&self.f, &self.g][i % 2] } }
impl IndexMut<usize> for S { fn index_mut(&mut self, i: usize) -> &mut i32 { print!("ixm{i} ");
    if i % 2 == 0 { &mut self.f } else { &mut self.g } } }
#[derive(Clone, Copy, Debug, Default)] struct S { f: i32, g: i32, h: V }
impl S { fn add(&mut self, n: i32) -> i32 { print!("add{n} "); self.f = (self.f + n) % 1000;
    self.f } fn get(&self, n: i32) -> i32 { print!("get{n} ");
    self.g + n } fn eat(self, a: i32, b: i32) -> i32 { print!("eat "); self.f + a * b } }
struct D(i32);
impl Deref for D { type Target = i32; fn deref(&self) -> &i32 { print!("* "); &self.0 } }
impl DerefMut for D { fn deref_mut(&mut self) -> &mut i32 { print!("*m "); &mut self.0 } }
fn t(n: i32) -> i32 { print!("{n} "); n }
fn u(n: usize) -> usize { print!("u{n} "); n }
fn two(a: i32, b: i32) -> i32 { print!("two({a},{b}) "); (a * 3 + b) % 1000 }
fn three(a: i32, b: V, c: i32) -> i32 { print!("three({a},{},{c}) ", b.0);
    (a + b.0 * 2 + c) % 1000 }
fn m(x: &mut i32, n: i32) -> i32 { print!("m({x},{n}) "); *x = (*x + n) % 1000; *x }
fn w(n: i32) -> i32 { n % 1000 }
"""


class Order:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0

    def index(self, depth):
        if depth > 0:
            return self.rnd.choice(
                [
                    '0', '1', '2', '3', f'u({self.rnd.randint(0, 3)})',
                    f'(({self.number(depth - 1)}).unsigned_abs() as usize % 4)',
                ]
            )
        return str(self.rnd.randint(0, 3))

    def place(self, depth):
        rnd = self.rnd
        return rnd.choice(
            [
                'x', 'y', 'x', 'y', f'a[{self.index(depth)}]', 's.f', 's.g', 'p.0', 'p.1', '(*b)',
                f'v[{self.index(depth)}]', f's[{self.index(depth)}]', '(*d)', 'n.1.0',
                f'c[{rnd.randint(0, 1)}][{self.index(depth)}]',
            ]
        )

    def vector_place(self, depth):
        return self.rnd.choice(['s.h', 'q', 'k[0]', f'k[{self.index(depth)} % 2]'])

    def literal(self):
        if self.rnd.random() < 0.5:
            return str(self.rnd.randint(-9, 9))
        return f't({self.rnd.randint(-9, 9)})'

    def number(self, depth):
        rnd = self.rnd
        draw = rnd.random()
        if depth <= 0 or draw < 0.1:
            return rnd.choice([self.literal(), self.place(0), self.place(0)])
        one = lambda: self.number(depth - 1)
        if draw < 0.24:
            if rnd.random() < 0.6:
                operator = rnd.choice(['+', '-', '*', '+', '-', '&', '|', '^'])
                return f'w({one()} {operator} {one()})'
            return f"({self.place(depth - 1)} {rnd.choice('+-&|^')} {one()})"
        if draw < 0.32:
            return f'two({one()}, {one()})'
        if draw < 0.36:
            return f'three({one()}, {self.vector(depth - 1)}, {one()})'
        if draw < 0.5:
            return f'{{ {self.statement(depth - 1)} {one()} }}'
        if draw < 0.56:
            return f'(if {self.condition(depth - 1)} {{ {one()} }} else {{ {one()} }})'
        if draw < 0.6:
            return f's.add({one()})'
        if draw < 0.64:
            return f's.get({one()})'
        if draw < 0.67:
            return f's.eat({one()}, {one()})'
        if draw < 0.71:
            return f'm(&mut {self.place(depth - 1)}, {one()})'
        if draw < 0.75:
            return f'({one()}, {one()}).{rnd.randint(0, 1)}'
        if draw < 0.79:
            return f'[{one()}, {one()}, {one()}][{rnd.randint(0, 2)}]'
        if draw < 0.83:
            fields = [f'f: {one()}', f'g: {one()}', f'h: {self.vector(depth - 1)}']
            rnd.shuffle(fields)
            way = rnd.random()
            if way < 0.6:
                return f"(S {{ {', '.join(fields)} }}).{rnd.choice(['f', 'g', 'h.0'])}"
            return f"(S {{ {fields[0]}, ..s }}).{rnd.choice(['f', 'g', 'h.0'])}"
        if draw < 0.87:
            return f"(|z: i32| w({(self.place(0) if rnd.random() < 0.3 else 'z')} + z))({one()})"
        if draw < 0.9:
            return (
                f'(match {one()} {{ {rnd.randint(-3, 3)} => {one()}, z if z > '
                f'{rnd.randint(-9, 9)} => w(z + {one()}), _ => {one()} }})'
            )
        if draw < 0.93:
            return f'{self.vector(depth - 1)}.0'
        if draw < 0.96:
            return f'(({one()} as i8) as i32)'
        return f'*(&{self.place(depth - 1)})'

    def vector(self, depth):
        rnd = self.rnd
        draw = rnd.random()
        if depth <= 0 or draw < 0.2:
            return rnd.choice([f'V({self.literal()})', self.vector_place(0)])
        if draw < 0.55:
            return f"({self.vector(depth - 1)} {rnd.choice('+-*')} {self.vector(depth - 1)})"
        if draw < 0.62:
            return f'(-{self.vector(depth - 1)})'
        if draw < 0.75:
            return f'{{ {self.statement(depth - 1)} {self.vector_place(depth - 1)} }}'
        return f'V({self.number(depth - 1)})'

    def condition(self, depth):
        rnd = self.rnd
        draw = rnd.random()
        if depth <= 0 or draw < 0.6:
            return (
                f"({self.number(depth - 1)} {rnd.choice(['<', '>', '==', '!=', '<=', '>='])} "
                f"{self.number(depth - 1)})"
            )
        if draw < 0.8:
            return (
                f"({self.condition(depth - 1)} {rnd.choice(['&&', '||', '&', '|', '^'])} "
                f"{self.condition(depth - 1)})"
            )
        return f"({self.vector(depth - 1)} {rnd.choice(['<', '==', '>='])} {self.vector(depth - 1)})"

    def statement(self, depth):
        rnd = self.rnd
        draw = rnd.random()
        depth = max(depth, 0)
        if draw < 0.25:
            return f'{self.place(depth)} = {self.number(depth)};'
        if draw < 0.5:
            return (
                f"{self.place(depth)} {rnd.choice(['+=', '-=', '^=', '&=', '|='])} "
                f"w({self.number(depth)});"
            )
        if draw < 0.6:
            return f'{self.vector_place(depth)} += {self.vector(depth)};'
        if draw < 0.66:
            return f'{self.vector_place(depth)} += {self.number(depth)};'
        if draw < 0.72:
            return f'{self.vector_place(depth)} = {self.vector(depth)};'
        if draw < 0.8:
            return (
                f'({self.place(depth)}, {self.place(depth)}) = ({self.number(depth)}, '
                f'{self.number(depth)});'
            )
        if draw < 0.84:
            return (
                f'[{self.place(depth)}, _, {self.place(depth)}] = [{self.number(depth)}, '
                f'{self.number(depth)}, {self.number(depth)}];'
            )
        if draw < 0.88:
            return (
                f'S {{ f: {self.place(depth)}, g: {self.place(depth)}, .. }} = S {{ g: '
                f'{self.number(depth)}, f: {self.number(depth)}, h: {self.vector(depth)} }};'
            )
        if draw < 0.93:
            return f'if {self.condition(depth)} {{ {self.statement(depth - 1)} }}'
        self.count += 1
        return f'let z{self.count} = {self.number(depth)}; x ^= z{self.count};'

    def function(self, i):
        self.count = 0
        body = ' '.join((self.statement(3) for _ in range(self.rnd.randint(1, 3))))
        return (
            f'fn f{i}() {{ let (mut x, mut y, mut a, mut p) = (1, 2, [3, 4, 5, 6], (7, 8)); let '
            f'mut s = S {{ f: 9, g: 10, h: V(11) }}; let (mut q, mut k, mut b, mut v, mut d, mut '
            f'n, mut c) = (V(12), [V(13), V(14)], Box::new(15), vec![16, 17, 18, 19], D(20), (0, '
            f'(21, 22)), [[23, 24, 25, 26], [27, 28, 29, 30]]); {body} let e = {self.number(3)}; '
            f'println!("| {{}} {{x}} {{y}} {{a:?}} {{p:?}} {{s:?}} {{q:?}} {{k:?}} {{b}} {{v:?}} '
            f'{{}} {{n:?}} {{c:?}}", e, d.0); }}'
        )


@topic("order")
def order(rnd: random.Random) -> Program:
    """operands, calls, assignments, and blocks inside of one another, each of which prints when it
    is evaluated"""
    writer = Order(rnd)
    calls = [f'print!("{i}: "); f{i}();' for i in range(30)]
    return Parts(ORDER, [writer.function(i) for i in range(30)], calls)


PLACES = """\
#![allow(warnings, unconditional_panic, arithmetic_overflow)]
use std::cell::RefCell;
use std::rc::Rc;
thread_local! { static LOG: RefCell<String> = RefCell::new(String::new()); }
fn log(s: &str) { LOG.with(|l| { let mut l = l.borrow_mut(); l.push_str(s); l.push(' '); }) }
fn t(n: i32) -> i32 { log(&n.to_string()); n }
fn u(n: usize) -> usize { log(&format!("u{n}")); n }
type R = [i32; 3];
type M = [R; 2];
struct L(M);
impl Drop for L { fn drop(&mut self) { log(&format!("~{}", self.0[0][0])); } }
fn mk(n: i32) -> M { [[n, n + 1, n + 2], [n + 3, n + 4, n + 5]] }
fn lo(n: i32) -> L { log(&format!("L{n}")); L(mk(n)) }
fn bx(n: i32) -> Box<M> { log(&format!("b{n}")); Box::new(mk(n)) }
fn bb(n: i32) -> [Box<R>; 2] { mk(n).map(Box::new) }
fn bs(n: i32) -> Box<[Box<[i32]>]> { IntoIterator::into_iter(mk(n)).map(|r|
    Box::new(r) as Box<[i32]>).collect() }
struct N { m: M, b: Box<M>, l: L, o: Box<L>, q: [Box<R>; 2] }
fn nn(n: i32) -> N { N { m: mk(n), b: Box::new(mk(n + 1)), l: L(mk(n + 2)),
    o: Box::new(L(mk(n + 3))), q: bb(n + 4) } }
struct W { a: M, b: M, c: M, r: [R; 3] }
struct S<'a> { r: &'a M, s: &'a [R], d: &'a [&'a [i32]], m: &'a mut M }
"""


PLACES_RUN = """\
fn run(f: fn(&W, &[&[i32]])) -> String { let w = W { a: mk(100), b: mk(110), c: mk(120), r: [[130;
    3], [131; 3], [132; 3]] }; let e: [&[i32]; 3] = [&[140, 141, 142], &[143, 144, 145], &[146,
    147]]; let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&w, &e)));
    let s = LOG.with(|l| std::mem::take(&mut *l.borrow_mut())); format!("{s}{}", match r {
    Ok(()) => String::new(), Err(p) => format!("PANIC {}",
    p.downcast_ref::<String>().map(|s|
    s.as_str()).or(p.downcast_ref::<&str>().copied()).unwrap_or("?")) }) }
"""


# The variables of each function.
PLACES_START = """\
let (mut a, mut b, mut b2, mut r, mut s, mut d, mut c, mut c2, mut c3) = (mk(1), bx(2), bx(3),
&w.a, &w.r[..], &e[1..], mk(4), mk(5), mk(6));
let mut m = &mut c3;
let (mut bb, mut bs, mut v, mut n, mut l, mut rb, mut p, mut rc) = (self::bb(10), self::bs(11),
vec![[12, 13, 14], [15, 16, 17]], nn(18), lo(19), &b2, &w.a, Rc::new(mk(20)));
let mut c4 = mk(21);
let mut k = S { r: &w.a, s: &w.b, d: e, m: &mut c4 };
let (mut x3, mut x4) = ([mk(22), mk(23)], [&w.a, &w.b]);
let (mut i, mut j, mut i4) = (1, 0, 5);"""


class Places:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0
        self.loop = False

    def twice(self):
        return self.rnd.choice(
            [
                'a', 'a', 'b', 'b', 'r', 'r', 's', 's', 'm', 'm', 'd', 'd', 'bb', 'bb', 'bs', 'bs',
                'v', 'n.m', 'n.b', 'n.l.0', 'n.o.0', 'n.q', 'l.0', 'k.r', 'k.s', 'k.d', 'k.m',
                '(*b)', '(*r)', '(*m)', '(*k.r)', '(*rb)', 'rb', '(*p)', 'w.a', 'w.r', '(&a)',
                '(&mut a)', 'mk(7)', 'bx(8)', 'lo(9).0', 'nn(20).b', 'nn(30).m', 'rc', 'x3[u(0)]',
                'x3[1]', '(*x4[0])', 'x4[1]',
            ]
        )

    def index(self, depth, limit):
        rnd = self.rnd
        draw = rnd.random()
        k = str(rnd.randint(0, limit - 1)) if rnd.random() < 0.94 else str(limit)
        if depth <= 0 or draw < 0.2:
            return rnd.choice([k, k, f'u({k})', 'i', 'j'])
        if draw < 0.35:
            return f'u({self.index(depth - 1, limit)})'
        if draw < 0.85:
            return f'{{ {self.statement(depth - 1)} {self.index(depth - 1, limit)} }}'
        if draw < 0.9:
            return (
                f'(if {self.number(depth - 1)} > {rnd.randint(-9, 9)} {{ '
                f'{self.statement(depth - 1)} {self.index(0, limit)} }} else {{ '
                f'{self.index(depth - 1, limit)} }})'
            )
        if draw < 0.94:
            return (
                f"{{ if {self.number(depth - 1)} > {rnd.randint(-9, 40)} {{ "
                f"{rnd.choice(['return', 'return', 'panic!()'])}; }} {self.index(0, limit)} }}"
            )
        return f'(({self.number(depth - 1)}) as usize % {limit})'

    def place(self, depth):
        rnd = self.rnd
        if rnd.random() < 0.06:
            return rnd.choice(['n.q[0][1]', 'a[0][0]', 'i4', 'w.c[1][1]', 'n.m[1][2]'])
        return f'{self.twice()}[{self.index(depth, 2)}][{self.index(depth, 3)}]'

    def line(self, depth):
        if (
            r_ := self.rnd.choice(
                [
                    'a', 'b', 'r', 's', 'm', 'v', 'n.m', 'n.b', 'n.l.0', 'n.o.0', 'l.0', 'k.r',
                    'k.s', 'k.m', 'x3[0]',
                ]
            )
        ):
            return f'{r_}[{self.index(depth, 2)}]'
        return ''

    def number(self, depth):
        rnd = self.rnd
        draw = rnd.random()
        if depth <= 0 or draw < 0.2:
            return rnd.choice([f't({rnd.randint(-9, 9)})', str(rnd.randint(0, 9)), 'i4'])
        if draw < 0.7:
            return self.place(depth - 1)
        if draw < 0.8:
            return f'{{ {self.statement(depth - 1)} {self.number(depth - 1)} }}'
        return f'{self.place(depth - 1)}.wrapping_add({self.number(depth - 1)})'

    def statement(self, depth):
        rnd = self.rnd
        draw = rnd.random()
        depth = max(depth, 0)
        k = rnd.randint(40, 99)
        if draw < 0.5:
            return rnd.choice(
                [
                    f'a = mk({k});', f'b = bx({k});', f'*b = mk({k});', 'r = &w.b;', 'r = &w.c;',
                    's = &w.c;', 's = &w.r[1..];', 's = &[];', 'd = e;', 'd = &[];', 'm = &mut c;',
                    'm = &mut c2;', f'bb = self::bb({k});',
                    f'bb[{rnd.randint(0, 1)}] = Box::new([{k}, 1, 2]);', f'bs = self::bs({k});',
                    f'bs[{rnd.randint(0, 1)}] = Box::new([{k}]);', f'v = vec![[{k}; 3]; 2];',
                    f'v.push([{k}; 3]);', f'n = nn({k});', f'n.m = mk({k});', f'n.b = bx({k});',
                    f'n.l = lo({k});', f'*n.o = lo({k});', f'n.o = Box::new(lo({k}));',
                    f'n.q[1] = Box::new([{k}; 3]);', f'l = lo({k});', f'l.0 = mk({k});',
                    'k.r = &w.c;', 'k.s = &w.a;', 'k.s = &[];', 'k.d = &[];', 'k.d = e;',
                    f'*k.m = mk({k});', 'rb = &b2;', 'p = &w.b;', 'rc = Rc::new(mk(66));',
                    'drop(b);', 'drop(bb);', 'drop(bs);', 'drop(l);', 'drop(n);', 'drop(n.b);',
                    'x3[0] = mk(77);', 'x3 = [mk(78); 2];', 'x4[0] = &w.c;', 'x4 = [&w.b; 2];',
                    'i = 0;', 'j = 1;', 'i += 1;', 'i4 += 1;',
                ]
            )
        if draw < 0.62:
            return f'{self.place(depth)} = {self.number(depth)};'
        if draw < 0.72:
            return f"{self.place(depth)} {rnd.choice(['+=', '^='])} {self.number(depth)} % 100;"
        self.count += 1
        z = f'z{self.count}'
        if draw < 0.78:
            return f'let {z} = {self.place(depth)}; i4 ^= {z};'
        if draw < 0.83:
            return f'let {z} = &{self.place(depth)}; i4 ^= *{z};'
        if draw < 0.88:
            return f'let {z} = &mut {self.place(depth)}; *{z} += 1; i4 ^= *{z};'
        if draw < 0.92:
            return f'let {z} = {self.line(depth)}; i4 ^= {z}[2];'
        if draw < 0.94:
            return f'{self.line(depth)} = [{self.number(depth)}, 5, 6];'
        if draw < 0.96:
            return f'let [{z}, .., ref y{z}] = {self.line(depth)}; i4 ^= {z} + *y{z};'
        if draw < 0.98:
            return (
                f'match {self.place(depth)} {{ {z} @ 0..=50 => i4 ^= {z}, ref {z} => i4 += *{z} % '
                f'9 }}'
            )
        return f'std::mem::swap(&mut {self.place(depth)}, &mut i4);'

    def function(self, i):
        self.count = 0
        body = ' '.join((self.statement(3) for _ in range(self.rnd.randint(1, 2))))
        start = PLACES_START.replace("\n", " ")
        return (
            f"fn f{i}<'a>(w: &'a W, e: &'a [&'a [i32]]) {{ {start} {body} "
            f'log(&format!("{{i4}} {{i}} {{j}}")); }}'
        )


@topic("places", accepts=lambda _, theirs, ours: theirs.split("PANIC")[0] == ours.split("PANIC")[0])
def places(rnd: random.Random) -> Program:
    """places through arrays, slices, boxes, references, and fields, whose indices are evaluated
    with side effects: assignments, borrows, and moves of them, also those that are rejected"""
    writer = Places(rnd)
    calls = [f'println!("{i}: {{}}", run(f{i}));' for i in range(30)]
    first = "std::panic::set_hook(Box::new(|_| {}));"
    functions = [writer.function(i) for i in range(30)]
    return Parts(PLACES + PLACES_RUN, functions, calls, is_strict=True, first=first)


CLOSURES = """\
#![allow(warnings)]
#[derive(Debug)] struct Loud(u8);
impl Drop for Loud { fn drop(&mut self) { print!("d{} ", self.0); } }
struct P { a: Loud, b: (String, u8), c: Loud }
struct Q { x: Loud, y: Loud }
impl Drop for Q { fn drop(&mut self) { print!("Q "); } }
enum E { A(Loud, u8), B { s: String }, C }
fn once<R>(f: impl FnOnce() -> R) -> R { print!("once "); f() }
fn many<R>(mut f: impl FnMut() -> R) -> R { print!("many "); f(); f() }
fn shared<R>(f: impl Fn() -> R) -> R { print!("shared "); let r = f(); f(); r }
fn boxed(f: Box<dyn FnOnce() + '_>) { print!("boxed "); f() }
"""


CAPTURED = {
    'a': ('Loud', 'Loud(1)'), 's': ('String', 'String::from("s")'),
    't': ('(Loud, String, u8)', '(Loud(2), String::from("t"), 3)'),
    'p': ('P', 'P { a: Loud(4), b: (String::from("p"), 5), c: Loud(6) }'),
    'q': ('Q', 'Q { x: Loud(7), y: Loud(8) }'), 'n': ('u32', '10'),
    'b': ('Box<(Loud, String)>', 'Box::new((Loud(9), String::from("b")))'),
    'v': ('Vec<Loud>', 'vec![Loud(20), Loud(21)]'), 'o': ('Option<Loud>', 'Some(Loud(22))'),
    'e': ('E', 'E::A(Loud(23), 24)'), 'r': ('&mut (Loud, u8)', '&mut (Loud(25), 26)'),
    'k': ('[Loud; 2]', '[Loud(27), Loud(28)]'),
}


CAPTURED_PLACES = [
    ('a', 'L'), ('s', 'S'), ('t.0', 'L'), ('t.1', 'S'), ('t.2', 'N'), ('p.a', 'L'), ('p.b.0', 'S'),
    ('p.b.1', 'N'), ('p.c', 'L'), ('q.x', 'L'), ('q.y', 'L'), ('n', 'N'), ('b.0', 'L'),
    ('b.1', 'S'), ('v', 'V'), ('o', 'O'), ('r.0', 'L'), ('r.1', 'N'), ('k[0]', 'L'), ('k[1]', 'L'),
    ('t', 'T'), ('p', 'P'), ('q', 'Q'), ('e', 'E'), ('b', 'B'), ('k', 'K'),
]


class Closures:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0

    def name(self):
        self.count += 1
        return f'x{self.count}'

    def use(self, used, depth=1, only=None):
        rnd = self.rnd
        places = [
            name
            for name in CAPTURED_PLACES
            if only is None or name[0].split('.')[0].split('[')[0] in only
        ]
        place, kind = rnd.choice(places)
        used.add(re.split('[.\\[]', place)[0])
        name = self.name()
        if depth > 0 and rnd.random() < 0.12:
            inner = ' '.join((self.use(used, depth - 1, only) for _ in range(rnd.randint(1, 2))))
            move = rnd.choice(['', '', 'move '])
            return f'{{ let mut {name} = {move}|| {{ {inner} }}; {name}(); }}'
        uses = {
            'L': [
                f'print!("{{}} ", {place}.0);',
                f'let {name} = &{place}; print!("{{}} ", {name}.0);',
                f'let {name} = {place}; print!("m{{}} ", {name}.0);', f'drop({place});',
                f'{place}.0 += 1;', f'{place} = Loud({rnd.randint(50, 99)});', f'let _ = {place};',
                f'let _ = &{place};', f'let {name} = &mut {place}; {name}.0 += 2;',
                f'let Loud(ref {name}) = {place}; print!("{{}} ", {name});',
            ],
            'S': [
                f'print!("{{}} ", {place}.len());', f"{place}.push('z');",
                f'let {name} = {place}; print!("{{}} ", {name});', f'let _ = {place};',
                f'{place} = String::new();', f'let {name} = &{place}; print!("{{}} ", {name});',
                f'let {name} = {place}.as_str(); print!("{{}} ", {name});',
            ],
            'N': [
                f'print!("{{}} ", {place});', f'{place} += 1;',
                f'let {name} = {place}; print!("{{}} ", {name} + 1);', f'let _ = {place};',
                f'let {name} = &mut {place}; *{name} += 2;',
            ],
            'V': [
                f'print!("{{}} ", {place}.len());', f'{place}.push(Loud(30));', f'{place}.pop();',
                f'let {name} = {place}; print!("{{}} ", {name}.len());',
                f'for {name} in &{place} {{ print!("{{}} ", {name}.0); }}', f'{place}[0].0 += 1;',
            ],
            'O': [
                f'if let Some({name}) = &{place} {{ print!("{{}} ", {name}.0); }}',
                f'if let Some({name}) = {place} {{ print!("m{{}} ", {name}.0); }}',
                f'print!("{{}} ", {place}.is_some());', f'{place}.take();', f'let _ = {place};',
                f'match {place} {{ Some(_) => print!("some "), None => print!("none ") }}',
                f'if let Some(ref mut {name}) = {place} {{ {name}.0 += 1; }}',
            ],
            'T': [
                f'let ({name}, ..) = {place}; print!("m{{}} ", {name}.0);',
                f'let (ref {name}, _, y) = {place}; print!("{{}} {{}} ", {name}.0, y);',
                f'let (_, {name}, _) = {place}; print!("{{}} ", {name});',
                f'match {place} {{ (_, _, 3) => print!("three "), (ref {name}, ..) => '
                f'print!("{{}} ", {name}.0) }}',
                f'let {name} = {place}; print!("{{}} ", {name}.2);', f'let (_, _, _) = {place};',
                f'let {name} = &{place}; print!("{{}} ", {name}.2);',
            ],
            'P': [
                f'let P {{ a: {name}, .. }} = {place}; print!("m{{}} ", {name}.0);',
                f'let P {{ b: (ref {name}, y), .. }} = {place}; print!("{{}} {{}} ", {name}, y);',
                f'let {name} = {place}; print!("{{}} ", {name}.a.0);',
                f'let {name} = &{place}.b; print!("{{}} ", {name}.1);',
                f'let P {{ .. }} = {place};', f'{place}.b = (String::from("w"), 9);',
            ],
            'Q': [
                f'let Q {{ x: ref {name}, .. }} = {place}; print!("{{}} ", {name}.0);',
                f'let {name} = {place}; print!("{{}} ", {name}.x.0);', f'drop({place});',
                f'let _ = {place};',
            ],
            'E': [
                f'match {place} {{ E::A(ref {name}, _) => print!("{{}} ", {name}.0), _ => '
                f'print!("other ") }}',
                f'match {place} {{ E::A({name}, m) => print!("m{{}} {{}} ", {name}.0, m), E::B {{ '
                f's }} => print!("{{}} ", s), E::C => () }}',
                f'if let E::C = {place} {{ print!("c "); }}', f'let _ = {place};',
                f'{place} = E::B {{ s: String::from("n") }};',
                f'if let E::A(_, ref mut {name}) = {place} {{ *{name} += 1; }}',
            ],
            'B': [
                f'let {name} = {place}; print!("{{}} ", {name}.0.0);',
                f'let ({name}, _) = *{place}; print!("m{{}} ", {name}.0);',
                f'let {name} = &*{place}; print!("{{}} ", {name}.1);',
                f'let {name} = *{place}; print!("{{}} ", {name}.1);',
            ],
            'K': [
                f'let [{name}, _] = {place}; print!("m{{}} ", {name}.0);',
                f'let [_, ref {name}] = {place}; print!("{{}} ", {name}.0);',
                f'let {name} = {place}; print!("{{}} ", {name}[1].0);',
                f'print!("{{}} ", {place}.len());',
                f'let [ref {name} @ ..] = {place}; print!("{{}} ", {name}.len());',
            ],
        }[kind]
        statement = rnd.choice(uses)
        if rnd.random() < 0.08 and (not used.add('n')):
            return f"if n {rnd.choice(['> 5', '< 5'])} {{ {statement} }}"
        return '{ ' + statement + ' }' if rnd.random() < 0.35 else statement

    def function(self, i):
        rnd = self.rnd
        self.count = 0
        used = set()
        body = ' '.join((self.use(used) for _ in range(rnd.randint(1, 3))))
        move = rnd.choice(['', '', '', 'move '])
        how = rnd.choice(
            ['direct', 'direct', 'twice', 'once', 'many', 'shared', 'boxed', 'ret', 'never', 'ref',
             'object', 'mapped']
        )
        family = rnd.choice(['Fn', 'FnMut', 'FnMut', 'FnOnce'])
        after = set()
        if rnd.random() < 0.6 and used:
            post = ' '.join((self.use(after, 0, used) for _ in range(rnd.randint(0, 2))))
        else:
            post = ''
        decl = ' '.join(
            (
                f'let mut {v}: {CAPTURED[v][0]} = {CAPTURED[v][1]};'
                for v in CAPTURED
                if v in used | after
            )
        )
        call = {
            'direct': 'let mut f = %s; print!("%s ", size_of_val(&f)); f();',
            'twice': 'let mut f = %s; print!("%s ", size_of_val(&f)); f(); f();',
            'once': 'let f = %s; print!("%s ", size_of_val(&f)); once(f);',
            'many': 'let f = %s; print!("%s ", size_of_val(&f)); many(f);',
            'shared': 'let f = %s; print!("%s ", size_of_val(&f)); shared(f);',
            'boxed': 'let f = %s; print!("%s ", size_of_val(&f)); boxed(Box::new(f));',
            'never': 'let f = %s; print!("%s ", size_of_val(&f)); drop(f);',
            'ref': 'let mut f = %s; print!("%s ", size_of_val(&f)); { let g = &mut f; g(); } f();',
            'ret': 'let f = %s; print!("%s ", size_of_val(&f)); f();',
            'object': f'let f: Box<dyn {family}() + \'_> = Box::new(%s); print!("%s ", size_of_val(&*f)); once(f);',
            'mapped': f'let f: Box<dyn {family}(u8) + \'_> = Box::new(%s); print!("%s ", size_of_val(&*f)); '
                      'Some(1).map(f);',
        }[how].replace('%s "', '{} "') % f"{move}|{'_' if how == 'mapped' else ''}| {{ {body} }}"
        return f'fn t{i}() {{ {decl} {call} print!("| "); {post} print!("end "); }}'


def is_array_reversed(_: list[str], theirs: str, ours: str) -> bool:
    """The reference drops what is left of an array that is partly moved from its end, against the
    Reference, which has the order of the elements (https://github.com/kromych/badc/issues/3431)."""
    theirs, ours = theirs.split(), ours.split()
    different = [i for i, (a, b) in enumerate(zip(theirs, ours)) if a != b]
    is_drop = all(re.fullmatch(r"d\d+", word) for i in different for word in (theirs[i], ours[i]))
    return len(theirs) == len(ours) and is_drop and sorted(theirs) == sorted(ours)


def is_named_without_value(item: str, message: str) -> bool:
    """The reference lets a program name a place behind a box or a reference that has moved away
    (https://github.com/kromych/badc/issues/3432)."""
    moved = re.search(r"use of moved value: `([br])`", message)
    return bool(moved) and f"let _ = {moved[1]}." in item


@topic("closures", accepts=is_array_reversed, rejects_item=is_named_without_value)
def closures(rnd: random.Random) -> Program:
    """closures that use variables, fields, and parts of patterns by reference, by mutable reference,
    and by value: their sizes, and when the captured values are dropped, in each edition"""
    writer = Closures(rnd)
    edition = rnd.choice(["2018", "2021", "2024"])
    functions = [writer.function(i) for i in range(40)]
    calls = [f'print!("{i}: "); t{i}(); println!();' for i in range(40)]
    return Parts(CLOSURES, functions, calls, edition)


CONTEXTS = """\
#![allow(warnings)]
use std::marker::PhantomData;
struct W<T, F>(T, F);
struct V<T, F>(T, F, PhantomData<fn(F) -> F>);
struct H<T, F> { w: W<T, F>, n: u8 }
enum E<T, F> { A(W<T, F>), B(T, F) }
struct S<T>(T);
impl<T> S<T> {
    fn m<F: Fn(&T) -> bool>(self, f: F) -> W<T, F> { W(self.0, f) }
    fn n<F>(&self, f: F) -> W<u8, F> where F: Fn(&T) -> bool { W(1, f) }
    fn p<F>(self, f: F) -> W<T, F> { W(self.0, f) }
}
fn w<T, F: Fn(&T) -> bool>(t: T, f: F) -> W<T, F> { W(t, f) }
fn v<T, F: Fn(&T) -> bool>(t: T, f: F) -> V<T, F> { V(t, f, PhantomData) }
fn o<T, F: Fn(&T) -> bool>(t: T, f: Option<F>) -> W<T, F> { W(t, f.unwrap()) }
fn i<T, F>(t: T, f: F) -> W<T, F> where F: Fn(&T) -> bool { W(t, f) }
fn bare<T, F>(t: T, f: F) -> W<T, F> { W(t, f) }
fn take<T, F>(w: W<T, F>) {}
fn held<T, F: Fn(&T) -> bool>(w: W<T, F>) {}
fn held_v<T, F: Fn(&T) -> bool>(w: V<T, F>) {}
fn take_v<T, F>(w: V<T, F>) {}
fn some<X>(x: Option<X>) {}
fn one<X>(x: X) -> X { x }
fn yes() -> bool { true }"""


@topic("contexts")
def contexts(rnd: random.Random) -> Program:
    """closures without written types in calls that a type is expected of: whether the
    bounds of the callee and the expected type tell the types of the parameters"""
    values = [("u8", "1u8", "x.count_ones() == 1"), ("String", "String::new()", "x.is_empty()"),
              ("Vec<u8>", "vec![1u8]", "x.len() == 1"), ("i32", "1", "*x % 2 == 0")]

    def closure(ty: str, body: str, is_told: bool = True) -> str:
        """Where nothing tells the type, the body needs it. Otherwise it would be a type with one
        lifetime for the reference, and with any for badc, which checks the body for all."""
        body = rnd.choice([body, body, body, f"yes() && {body}", f"{{ let y = x; {body.replace('x', 'y')} }}",
                           *(["true"] if is_told else [])])
        name = f"x: &{ty}" if rnd.random() < 0.15 else "x"
        return f"{'move ' if rnd.random() < 0.2 else ''}|{name}| {body}"

    def made(ty: str, value: str, body: str) -> tuple[str, str]:
        """An expression with a closure, and the name of its type."""
        f, untold = closure(ty, body), closure(ty, body, False)
        return rnd.choice([
            (f"w({value}, {f})", "W"), (f"i({value}, {f})", "W"), (f"v({value}, {f})", "V"),
            (f"S({value}).m({f})", "W"), (f"S::m(S({value}), {f})", "W"), (f"w({value}, {{ {f} }})", "W"),
            (f"o({value}, Some({untold}))", "W"), (f"bare({value}, {untold})", "W"), (f"W({value}, {untold})", "W"),
            (f"S({value}).p({untold})", "W"), (f"w({value}, one({untold}))", "W"),
            (f"w({value}, Box::new({untold}))", "W"),
        ])

    def item(n: int) -> str:
        ty, value, body = rnd.choice(values)
        e, name = made(ty, value, body)
        f = rnd.choice(["_", "_", "_", f"fn(&{ty}) -> bool", f"Box<dyn Fn(&{ty}) -> bool>"])
        t = f"{name}<{rnd.choice(['_', ty])}, {f}>"
        if rnd.random() < 0.2:
            e = rnd.choice([f"{{ {e} }}", f"if yes() {{ {e} }} else {{ panic!() }}",
                            f"match yes() {{ true => {e}, _ => panic!() }}", f"one({e})"])
        suffix = "_v" if name == "V" else ""
        uses = [
            f"let a = {e};", f"let a: {t} = {e};", f"let a: {t} = {e};", f"let a: Option<{t}> = Some({e});",
            f"let a: Box<{t}> = Box::new({e});", f"let a: ({t}, u8) = ({e}, 1);", f"let a: [{t}; 1] = [{e}];",
            f"take{suffix}({e});", f"held{suffix}({e});", f"some(Some({e}));", f"let a: {t}; a = {e};",
            f"let a = one::<{t}>({e});", f"let a: {name}<{t}, u8> = {name.lower()}({e}, |_| true);",
        ]
        if name == "W":
            uses += [f"let a = H {{ w: {e}, n: 1 }};", f"let a: H<_, _> = H {{ w: {e}, n: 1 }};", f"let a = E::A({e});",
                     f"let a: E<_, _> = E::A({e});", f"let a: E<_, _> = E::B({value}, {closure(ty, body, False)});"]
        if rnd.random() < 0.1:
            return f"fn f{n}() -> {name}<{ty}, impl Fn(&{ty}) -> bool> {{ {e} }}"
        return f"fn f{n}() {{ {rnd.choice(uses)} }}"

    return Parts(CONTEXTS, [item(n) for n in range(120)], is_strict=True)


ITERATORS = """\
#![allow(warnings)]
use std::cell::Cell;
use std::collections::*;
use std::iter::*;
use std::ops::ControlFlow::*;
thread_local!(static ALIVE: Cell<i64> = const { Cell::new(0) });
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct D(u32);
fn mk(n: u32) -> D { ALIVE.set(ALIVE.get() + 1); D(n) }
impl Clone for D { fn clone(&self) -> D { mk(self.0) } }
impl Drop for D { fn drop(&mut self) { ALIVE.set(ALIVE.get() - 1); } }
fn all(n: u32) -> Vec<D> { (0..n).map(|i| mk(i * 7 % 10)).collect() }
fn even(d: &D) -> bool { d.0 % 2 == 0 }
fn low(d: &D) -> bool { d.0 < 6 }
fn up(d: D) -> D { mk(d.0 + 1) }
fn show(at: &str, x: impl std::fmt::Debug) { println!("{at} {x:?}"); }
fn end(at: &str) { println!("{at} left {}", ALIVE.replace(0)); }"""


class Iterators:
    """Writes functions with a chain of iterators. What the last one can do is in `can`: `d` to go from
    the back, `e` to tell its length, `c` to be cloned, and `p` to look at the next item."""

    # A source, and what it can do. A vector that becomes one again can keep its memory.
    SOURCES = [("all({n}).into_iter()", "dec")] * 6 + [
        ("all({n}).iter().cloned().collect::<Vec<_>>().into_iter()", "dec"),
        ("[mk(3), mk(1), mk(4), mk(1), mk(5)].into_iter()", "dec"),
        ("all({n}).into_boxed_slice().into_vec().into_iter()", "dec"),
        ("VecDeque::from(all({n})).into_iter()", "dec"),
        ("all({n}).into_iter().collect::<LinkedList<_>>().into_iter()", "dec"),
        ("all({n}).into_iter().collect::<BTreeSet<_>>().into_iter()", "de"), ("(0..{n}).map(mk)", "dec"),
        ("(1..={n}).rev().map(mk)", "dc"), ("once(mk(9))", "dec"), ("repeat_n(mk(2), {k})", "dec"),
        ("empty::<D>()", "dec"), ("successors(Some(mk(1)), |d| (d.0 < 30).then(|| mk(d.0 * 2)))", "c"),
        ("Some(mk(8)).into_iter()", "dec"),
        ("all({n}).into_iter().collect::<BinaryHeap<_>>().into_sorted_vec().into_iter()", "dec"),
        ("(0..{n}).step_by({s}).map(mk)", "dec"),
        ("from_fn({{ let mut n = {n}; move || (n > 0).then(|| {{ n -= 1; mk(n) }}) }})", "c"),
    ]
    # An adapter, what the iterator has to be able to do for it, and what is left of that.
    ADAPTERS = [
        (".map(up)", "", "dec"), (".filter(even)", "", "dc"), (".skip({k})", "", "dec"), (".take({n})", "", "ec"),
        (".step_by({s})", "", "ec"), (".chain({source})", "", "c"), (".rev()", "d", "dec"),
        *[(".peekable()", "", "decp")] * 2, (".fuse()", "", "dec"), (".inspect(|d| {{ low(d); }})", "", "dec"),
        (".take_while(low)", "", "c"), (".skip_while(low)", "", "c"),
        (".map_while(|d| (d.0 < 9).then(|| up(d)))", "", "c"),
        (".scan(0, |s, d| {{ *s += d.0; Some(mk(*s)) }})", "", "c"), (".flat_map(|d| vec![d; {k}])", "", "dc"),
        (".map(|d| [d.clone(), d]).flatten()", "", "dc"), (".map(Some).flatten()", "", "dc"),
        (".enumerate().map(|(n, d)| mk(n as u32 * 3 + d.0))", "", "ec"),
        (".zip({source}).map(|(a, b)| mk(a.0 * 2 + b.0))", "", "c"), (".cycle().take({n})", "c", "c"),
        (".filter_map(|d| (d.0 != 3).then_some(d))", "", "dc"), (".skip({k}).take({n})", "", "ec"),
    ]
    STEPS = [
        ('show("next", {i}.next());', ""), ('show("nth", {i}.nth({k}));', ""),
        ('show("least", {i}.size_hint().0);', ""), ('show("back", {i}.next_back());', "d"),
        ('show("nth back", {i}.nth_back({k}));', "d"), ('show("len", {i}.len());', "e"),
        *[('show("peek", {i}.peek());', "p")] * 4, ('show("next if", {i}.next_if(even));', "p"),
        ('show("taken", {i}.by_ref().take({k}).collect::<Vec<_>>());', ""), ('show("find", {i}.find(even));', ""),
        *[('show("copy", {i}.clone().collect::<Vec<_>>());', "c")] * 3,
        ('show("copy", {i}.clone().filter(even).collect::<Vec<_>>());', "c"),
        ('show("copy", {i}.clone().map(up).last());', "c"), ('show("position", {i}.position(|d| d.0 == 4));', ""),
        ('let mut c = {i}.clone(); show("copy", c.next()); {i} = c;', "c"),
        ('show("any", {i}.any(|d| d.0 > 7));', ""),
    ]
    ENDS = [('let v = {i}.collect::<Vec<_>>(); show("vec", (v.len() <= v.capacity(), &v));', "")] * 5 + [
        ('show("deque", {i}.collect::<VecDeque<_>>());', ""), ('show("box", {i}.collect::<Box<[_]>>());', ""),
        ('show("set", {i}.collect::<BTreeSet<_>>());', ""), ('show("list", {i}.collect::<LinkedList<_>>());', ""),
        ('show("heap", {i}.collect::<BinaryHeap<_>>().into_sorted_vec());', ""),
        ('show("fold", {i}.fold(1, |a, d| a * 3 % 1009 + d.0));', ""),
        ('show("rfold", {i}.rfold(1, |a, d| a * 3 % 1009 + d.0));', "d"), ('show("max", {i}.max());', ""),
        ('show("min", {i}.min_by_key(|d| d.0 % 4));', ""), ('show("last", {i}.last());', ""),
        ('show("count", {i}.count());', ""), ('show("parts", {i}.partition::<Vec<_>, _>(even));', ""),
        ('show("reduce", {i}.reduce(|a, b| if even(&a) {{ a }} else {{ b }}));', ""),
        ('show("pairs", {i}.map(|d| (d.0, d)).unzip::<_, _, Vec<_>, VecDeque<_>>());', ""), ("drop({i});", ""),
        ('show("try", {i}.map(|d| if d.0 < 12 {{ Ok(d) }} else {{ Err(d.0) }}).collect::<Result<Vec<_>, _>>());', ""),
        ('show("option", {i}.map(|d| (d.0 != 5).then_some(d)).collect::<Option<Vec<_>>>());', ""),
        ('show("sorted", {i}.is_sorted());', ""),
        ('show("flow", {i}.try_fold(0, |a, d| if d.0 == 6 {{ Break(a) }} else {{ Continue(a + d.0) }}));', ""),
        ('let mut v = all({k}); v.extend({i}); show("extended", (v.len() <= v.capacity(), &v));', ""),
        ('show("eq", {i}.eq(all({n})));', ""),
        ('let mut v = all({n}); show("out", v.splice(..{k}.min(v.len()), {i}).collect::<Vec<_>>()); show("", v);', ""),
        ('for d in {i} {{ if d.0 == 2 {{ show("left at", &d); break; }} }}', ""),
        ('show("cmp", {i}.cmp(all({k})));', ""),
        ('show("names", {i}.map(|d| d.0.to_string()).collect::<String>());', ""),
        ('show("sum", {i}.map(|d| d.0).sum::<u32>());', ""),
    ]

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def filled(self, text: str, i: str = "") -> str:
        def numbers() -> dict[str, int]:
            return {"n": self.rnd.randrange(1, 9), "k": self.rnd.randrange(4), "s": self.rnd.randrange(1, 4)}

        source = self.rnd.choice(self.SOURCES)[0].format(**numbers())
        return text.format(i=i, source=source, **numbers())

    def function(self, n: int) -> str:
        source, can = self.rnd.choice(self.SOURCES)
        lines, name = [f"let mut i0 = {self.filled(source)};"], "i0"

        def some(kinds: list[tuple[str, str]]) -> str:
            return self.filled(self.rnd.choice([text for text, needs in kinds if set(needs) <= set(can)]), name)

        for step in range(1, self.rnd.randrange(1, 5)):
            lines += [some(self.STEPS) for _ in range(self.rnd.randrange(4))]
            text, needs, left = self.rnd.choice([a for a in self.ADAPTERS if set(a[1]) <= set(can)])
            lines.append(f"let mut i{step} = {name}{self.filled(text)};")
            name, can = f"i{step}", "".join(c for c in left if c in can or c == "p")
        lines += [some(self.STEPS) for _ in range(self.rnd.randrange(4))] + [some(self.ENDS)]
        return f"fn t{n}() {{ {' '.join(lines)} }}"


@topic("iterators")
def iterators(rnd: random.Random) -> Program:
    """chains of iterators over collections, with steps from both ends and copies between the
    adapters, and what takes the rest: the items, the sizes, and whether all are dropped"""
    writer = Iterators(rnd)
    return Parts(ITERATORS, [writer.function(n) for n in range(60)],
                 [f't{n}(); end("t{n}");' for n in range(60)])


BINDINGS = """\
#![allow(warnings)]
#[derive(Debug)] struct Loud(u8);
impl Drop for Loud { fn drop(&mut self) { print!("d{} ", self.0); } }
#[derive(Debug)] struct S<T> { a: T, b: u8, c: T }
#[derive(Debug)] struct P<T>(T, u8, T);
#[derive(Debug)] enum E<T> { A(T), B { x: T, y: u8 }, C, D(T, T) }
"""


class Bindings:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0
        self.loud = 0

    def ty(self, depth):
        rnd = self.rnd
        k = rnd.choice(
            ['u8', 'u8', 'char', 'bool', 'String', 'Loud', 'i8'] if depth <= 0 else [
                'u8', 'char', 'String', 'Loud', 'tup', 'tup', 'arr', 'arr', 'opt', 'S', 'P', 'E',
                'E', 'ref', 'box',
            ]
        )
        if k in ('u8', 'i8', 'char', 'bool', 'String', 'Loud'):
            return (k,)
        if k == 'tup':
            return ('tup', [self.ty(depth - 1) for _ in range(rnd.randint(1, 3))])
        if k == 'arr':
            return ('arr', self.ty(depth - 1), rnd.randint(1, 4))
        return (k, self.ty(depth - 1))

    def show(self, t):
        k = t[0]
        if k == 'tup':
            return '(' + ', '.join(map(self.show, t[1])) + (',)' if len(t[1]) == 1 else ')')
        if k == 'arr':
            return f'[{self.show(t[1])}; {t[2]}]'
        if k == 'opt':
            return f'Option<{self.show(t[1])}>'
        if k == 'ref':
            return f"&'static {self.show(t[1])}"
        if k == 'box':
            return f'Box<{self.show(t[1])}>'
        if k in 'SPE' and len(k) == 1:
            return f'{k}<{self.show(t[1])}>'
        return k

    def val(self, t):
        rnd = self.rnd
        k = t[0]
        if k == 'u8':
            return rnd.randint(0, 9)
        if k == 'i8':
            return rnd.randint(-5, 5)
        if k == 'char':
            return rnd.choice('abcz')
        if k == 'bool':
            return rnd.random() < 0.5
        if k == 'String':
            return ''.join((rnd.choice('xy') for _ in range(rnd.randint(0, 2))))
        if k == 'Loud':
            self.loud += 1
            return self.loud % 250
        if k == 'tup':
            return [self.val(x) for x in t[1]]
        if k == 'arr':
            return [self.val(t[1]) for _ in range(t[2])]
        if k == 'opt':
            return ('Some', self.val(t[1])) if rnd.random() < 0.75 else ('None',)
        if k in ('ref', 'box'):
            return self.val(t[1])
        if k == 'S':
            return (self.val(t[1]), rnd.randint(0, 9), self.val(t[1]))
        if k == 'P':
            return (self.val(t[1]), rnd.randint(0, 9), self.val(t[1]))
        v = rnd.choice('ABCD')
        return {
            'A': lambda: ('A', self.val(t[1])),
            'B': lambda: ('B', self.val(t[1]), rnd.randint(0, 9)), 'C': lambda: ('C',),
            'D': lambda: ('D', self.val(t[1]), self.val(t[1])),
        }[v]()

    def ex(self, t, v):
        k = t[0]
        if k == 'u8':
            return f'{v}u8'
        if k == 'i8':
            return f'({v}i8)'
        if k == 'char':
            return f"'{v}'"
        if k == 'bool':
            return str(v).lower()
        if k == 'String':
            return f'String::from("{v}")'
        if k == 'Loud':
            return f'Loud({v})'
        if k == 'tup':
            return '(' + ', '.join(
                (self.ex(a, b) for a, b in zip(t[1], v))
            ) + (',)' if len(v) == 1 else ')')
        if k == 'arr':
            return '[' + ', '.join((self.ex(t[1], b) for b in v)) + ']'
        if k == 'opt':
            return f'Some({self.ex(t[1], v[1])})' if v[0] == 'Some' else 'None'
        if k == 'ref':
            return f'&{self.ex(t[1], v)}'
        if k == 'box':
            return f'Box::new({self.ex(t[1], v)})'
        if k == 'S':
            return f'S {{ a: {self.ex(t[1], v[0])}, b: {v[1]}, c: {self.ex(t[1], v[2])} }}'
        if k == 'P':
            return f'P({self.ex(t[1], v[0])}, {v[1]}, {self.ex(t[1], v[2])})'
        if v[0] == 'A':
            return f'E::A({self.ex(t[1], v[1])})'
        if v[0] == 'B':
            return f'E::B {{ x: {self.ex(t[1], v[1])}, y: {v[2]} }}'
        if v[0] == 'C':
            return 'E::C'
        return f'E::D({self.ex(t[1], v[1])}, {self.ex(t[1], v[2])})'

    def name(self, b):
        self.count += 1
        n = f'x{self.count}'
        b.append(n)
        return n

    def bind(self, b, copy):
        rnd = self.rnd
        n = self.name(b)
        return rnd.choice(
            [
                '', '', '', 'mut ' if copy else '', 'ref ', 'ref ',
                'ref mut ' if self.place else 'ref ',
            ]
        ) + n

    def seq(self, ts, vs, b, arr):
        rnd = self.rnd
        n = len(ts)
        if rnd.random() < 0.45:
            i = rnd.randint(0, n)
            j = rnd.randint(i, n)
            rest = '..'
            if arr and rnd.random() < 0.6:
                rest = rnd.choice(
                    ['', 'ref ', 'mut ', 'ref mut ' if self.place else '']
                ) + self.name(b) + ' @ ..'
            return [
                self.pat(a, c, b)
                for a, c in zip(ts[:i], vs[:i])
            ] + [rest] + [self.pat(a, c, b) for a, c in zip(ts[j:], vs[j:])]
        return [self.pat(a, c, b) for a, c in zip(ts, vs)]

    def pat(self, t, v, b):
        rnd = self.rnd
        k = t[0]
        q = rnd.random()
        copy = k in ('u8', 'i8', 'char', 'bool')
        if q < 0.14:
            return '_'
        if q < 0.36 or k in ('String', 'Loud', 'box'):
            return self.bind(b, copy)
        if q < 0.42 and k != 'ref':
            x = self.bind(b, copy)
            c = []
            p = self.pat(t, v, c)
            return f'{x} @ {p}' if not c and p != '_' and ('|' not in p) else x
        if k in ('u8', 'i8'):
            if self.irr:
                return self.bind(b, copy)
            lo = max(v - rnd.randint(0, 2), -128 if k == 'i8' else 0)
            c = [
                str(v), f'{lo}..={v + rnd.randint(0, 2)}', f'{lo}..{v + 1}', f'{lo}..', f'..={v}',
                str(v + 1), f'{v + 1} | {v}',
            ]
            p = rnd.choice(c)
            if '|' in p:
                return f'({p})'
            if rnd.random() < 0.6 or '..' not in p:
                return p
            if p.endswith('..') or p.startswith('..'):
                return f'{self.name(b)} @ ({p})'
            return f'{self.name(b)} @ {p}'
        if k == 'char':
            if self.irr:
                return self.bind(b, copy)
            return rnd.choice([f"'{v}'", "'a'..='c'", "'b' | 'z'"]).join(['(', ')'])
        if k == 'bool':
            if self.irr:
                return self.bind(b, copy)
            return rnd.choice([str(v).lower(), 'true | false'.join(['(', ')'])])
        if k == 'tup':
            ps = self.seq(t[1], v, b, False)
            return '(' + ', '.join(ps) + (',)' if len(ps) == 1 and ps[0] != '..' else ')')
        if k == 'arr':
            return '[' + ', '.join(self.seq([t[1]] * len(v), v, b, True)) + ']'
        if k == 'ref':
            return ('&' if rnd.random() < 0.5 else '') + self.paren(self.pat(t[1], v, b))
        if k == 'S':
            f = [('a', t[1], v[0]), ('b', ('u8',), v[1]), ('c', t[1], v[2])]
            rnd.shuffle(f)
            m = rnd.randint(0, 3)
            return 'S { ' + ', '.join(
                [f'{n}: {self.pat(x, y, b)}' for n, x, y in f[:m]] + ([] if m == 3 else ['..'])
            ) + ' }'
        if k == 'P':
            return 'P(' + ', '.join(self.seq([t[1], ('u8',), t[1]], v, b, False)) + ')'
        if self.irr:
            return self.bind(b, copy)
        if k == 'opt':
            if v[0] == 'None':
                return rnd.choice(['None', 'Some(_)'])
            return f'Some({self.pat(t[1], v[1], b)})'
        if v[0] == 'A':
            return f'E::A({self.pat(t[1], v[1], b)})'
        if v[0] == 'B':
            return rnd.choice(
                [
                    lambda: f"E::B {{ x: {self.pat(t[1], v[1], b)}, y: {self.pat(('u8',), v[2], b)} }}",
                    lambda: f'E::B {{ x: {self.pat(t[1], v[1], b)}, .. }}', lambda: 'E::B { .. }',
                ]
            )()
        if v[0] == 'C':
            return rnd.choice(['E::C', 'E::C | E::A(_)']).join(['(', ')'])
        return 'E::D(' + ', '.join(self.seq([t[1], t[1]], v[1:], b, False)) + ')'

    def paren(self, p):
        if ' @ ' in p or ('..' in p and p[0] not in '([SPE') or p.startswith(('mut ', '&', '-')):
            return f'({p})'
        return p

    def function(self, i):
        rnd = self.rnd
        self.count = 0
        t = self.ty(rnd.choice([1, 2, 2, 3]))
        v = self.val(t)
        self.place = rnd.random() < 0.35
        self.irr = False
        how = rnd.choice(
            ['match', 'match', 'iflet', 'let', 'let', 'param', 'refmatch', 'slice', 'whilelet']
        )

        def out(names: list[str]) -> str:
            shown = ' '.join('{:?}' for _ in names) + (' ' if names else '')
            return f'println!("{shown}|"' + ''.join(f', {x}' for x in names) + ');'

        e = self.ex(t, v)
        ty = self.show(t)
        if how in ('let', 'param'):
            self.irr = True
            b = []
            p = self.pat(t, v, b)
            if how == 'let':
                bound = f'let {p}: {ty} = {e};'
                if self.place:
                    bound = f'let mut v: {ty} = {e}; let {p} = v;'
                return f'fn t{i}() {{ {bound} {out(b)} print!("end "); }}'
            return f'fn p{i}({p}: {ty}) {{ {out(b)} }} fn t{i}() {{ p{i}({e}); print!("end "); }}'
        scr = 'v' if self.place else e
        pre = f'let mut v: {ty} = {e}; ' if self.place else ''
        if how == 'refmatch':
            pre = f"let {('mut ' if self.place else '')}v: {ty} = {e}; "
            scr = '&mut v' if self.place else '&v'
        if how == 'slice':
            n = rnd.randint(1, 4)
            t = ('arr', t, n)
            v = [v] + [self.val(t[1]) for _ in range(n - 1)]
            pre = f'let mut v = vec!{self.ex(t, v)}; '
            scr = '&mut v[..]' if self.place else '&v[..]'
        arms = []
        for _ in range(rnd.randint(1, 3)):
            b = []
            p = self.pat(t, v, b)
            if rnd.random() < 0.2 and (not b):
                b2 = []
                q = self.pat(t, v, b2)
                p = f'{p} | {q}' if not b2 else p
            g = f" if {rnd.choice(['true', 'false'])}" if rnd.random() < 0.15 else ''
            arms.append((p, g, out(b)))
        if how == 'iflet':
            p, g, o = arms[0]
            return (
                f'fn t{i}() {{ {pre}if let {p} = {scr} {{ {o} }} else {{ println!("else"); }} '
                f'print!("end "); }}'
            )
        if how == 'whilelet':
            p, g, o = arms[0]
            return f'fn t{i}() {{ {pre}while let {p} = {scr} {{ {o} break; }} print!("end "); }}'
        return f'fn t{i}() {{ {pre}match {scr} {{ ' + ' '.join(
            (f'{p}{g} => {{ {o} }}' for p, g, o in arms)
        ) + ' _ => println!("none") } print!("end "); }'


@topic("bindings", accepts=is_array_reversed)
def bindings(rnd: random.Random) -> Program:
    """patterns of all forms with bindings, on values, references, and slices: which places the
    bindings refer to, what is moved out, and when the rest is dropped"""
    writer = Bindings(rnd)
    edition = rnd.choice(["2021", "2024"])
    calls = [f'print!("{i}: "); t{i}(); println!();' for i in range(30)]
    return Parts(BINDINGS, [writer.function(i) for i in range(30)], calls, edition)


MATCHES = """\
#![allow(warnings)]
use std::cell::Cell;
#[derive(Clone, Copy, Debug, PartialEq)] enum E<T: Copy> { A, B(T), C { x: T, y: T }, D(T, u8), F }
#[derive(Clone, Copy, Debug, PartialEq)] enum P { P0, P1, P2, P3, P4, P5, P6, P7 }
#[derive(Clone, Copy, Debug, PartialEq)] #[repr(i8)] enum N {
    M = -100, L = -1, Z = 0, U = 1, H = 99 }
#[derive(Clone, Copy, Debug, PartialEq)] struct S2<T: Copy> { a: T, b: bool }
#[derive(Clone, Copy, Debug, PartialEq)] #[repr(C, packed)] struct K { a: u8, b: u32 }
thread_local!(static G: Cell<u32> = Cell::new(0));
fn g(b: bool) -> bool { G.with(|c| c.set(c.get() + 1)); b }
fn h<T: std::fmt::Debug>(t: T) -> i64 { let mut n = 7i64; for b in format!("{t:?}").bytes() {
    n = n.wrapping_mul(31).wrapping_add(b as i64) } n }
"""


MATCHED_NUMBERS = ['i8', 'u8', 'u16', 'i32', 'u64', 'i64', 'i128', 'usize']


def matched_type(rnd, depth):
    k = rnd.random()
    if depth <= 0 or k < 0.28:
        return rnd.choice(MATCHED_NUMBERS + ['bool', 'char', 'P', 'N', '&str', 'f64'])
    if k < 0.42:
        return ('opt', matched_type(rnd, depth - 1))
    if k < 0.62:
        return (
            'tup', tuple((matched_type(rnd, depth - 1) for _ in range(rnd.choice([1, 2, 2, 3]))))
        )
    if k < 0.74:
        return ('E', matched_type(rnd, depth - 1))
    if k < 0.8:
        return ('S2', matched_type(rnd, depth - 1))
    if k < 0.86:
        return ('ref', matched_type(rnd, depth - 1))
    if k < 0.91:
        return ('arr', matched_type(rnd, 0), rnd.choice([1, 2, 3]))
    if k < 0.97:
        return ('slice', matched_type(rnd, 0))
    return 'K'


def shown_type(t):
    if isinstance(t, str):
        return "&'static str" if t == '&str' else t
    k = t[0]
    return {
        'opt': lambda: f'Option<{shown_type(t[1])}>',
        'tup': lambda: '(' + ''.join((shown_type(x) + ', ' for x in t[1])) + ')',
        'E': lambda: f'E<{shown_type(t[1])}>', 'S2': lambda: f'S2<{shown_type(t[1])}>',
        'ref': lambda: f"&'static {shown_type(t[1])}",
        'arr': lambda: f'[{shown_type(t[1])}; {t[2]}]',
        'slice': lambda: f"&'static [{shown_type(t[1])}]",
    }[k]()


EDGES = {
    'i8': [-128, -3, -1, 0, 1, 2, 5, 127], 'u8': [0, 1, 2, 3, 7, 9, 200, 255],
    'u16': [0, 1, 2, 300, 65535], 'i32': [-2147483648, -7, -1, 0, 1, 2, 3, 4, 8, 100, 2147483647],
    'u64': [0, 1, 2, 63, 64, 1 << 63, (1 << 64) - 1],
    'i64': [-(1 << 63), -1, 0, 1, 2, 40, (1 << 63) - 1],
    'i128': [-(1 << 127), -(1 << 64), -1, 0, 1, 1 << 64, (1 << 127) - 1],
    'usize': [0, 1, 2, 3, (1 << 64) - 1],
}


CHARS = ['a', 'b', 'z', '0', '9', '\u00e9', '\\u{10FFFF}', '\\0', '\\u{D7FF}', '\\u{E000}']


TEXTS = ['"a"', '"b"', '"ab"', '"ba"', '""', '"abc"', '"xyz"', '"long one"', '"\u00e9"']


FLOATS = ['0.0', '-0.0', '1.5', '-2.0', '1e10', 'f64::INFINITY']


def matched_value(rnd, t):
    if isinstance(t, str):
        if t in EDGES:
            v = rnd.choice(EDGES[t])
            if v < 0 and v == EDGES[t][0]:
                return f'{t}::MIN'
            return f'({v}{t})' if v < 0 else f'{v}{t}'
        if t == 'bool':
            return rnd.choice(['true', 'false'])
        if t == 'char':
            return "'" + rnd.choice(CHARS) + "'"
        if t == 'P':
            return 'P::P%d' % rnd.randrange(8)
        if t == 'N':
            return 'N::' + rnd.choice('MLZUH')
        if t == '&str':
            return rnd.choice(TEXTS)
        if t == 'f64':
            return rnd.choice(FLOATS + ['f64::NAN'])
        if t == 'K':
            return f'K {{ a: {rnd.randrange(3)}, b: {rnd.randrange(3)} }}'
    k = t[0]
    if k == 'opt':
        return 'None' if rnd.random() < 0.3 else f'Some({matched_value(rnd, t[1])})'
    if k == 'tup':
        return '(' + ''.join((matched_value(rnd, x) + ', ' for x in t[1])) + ')'
    if k == 'E':
        v = rnd.choice('ABCDF')
        return {
            'A': 'E::A', 'F': 'E::F', 'B': f'E::B({matched_value(rnd, t[1])})',
            'C': f'E::C {{ x: {matched_value(rnd, t[1])}, y: {matched_value(rnd, t[1])} }}',
            'D': f'E::D({matched_value(rnd, t[1])}, {rnd.randrange(4)})',
        }[v]
    if k == 'S2':
        return f"S2 {{ a: {matched_value(rnd, t[1])}, b: {rnd.choice(['true', 'false'])} }}"
    if k == 'ref':
        return '&' + matched_value(rnd, t[1])
    if k == 'arr':
        return '[' + ', '.join((matched_value(rnd, t[1]) for _ in range(t[2]))) + ']'
    if k == 'slice':
        return '&[' + ', '.join(
            (matched_value(rnd, t[1]) for _ in range(rnd.randrange(5)))
        ) + '][..]'


class Bound:
    def __init__(self):
        self.n = []

    def new(self):
        self.n.append('v%d' % len(self.n))
        return self.n[-1]


def pattern_number(rnd, t, v):
    return f'{t}::MIN' if v < 0 and v == EDGES[t][0] else str(v)


def pattern(rnd, t, depth, ns, ok=True):
    """ok: whether names may appear."""
    k = rnd.random()
    if k < 0.12:
        return '_'
    if ok and k < 0.26:
        return ns.new()
    if ok and k < 0.3 and (not (isinstance(t, str) and t == '&str')):
        n = ns.new()
        return n + ' @ (' + pattern(rnd, t, depth - 1, ns, False) + ')'
    if k < 0.42 and depth > 0:
        ps = [pattern(rnd, t, depth - 1, ns, False) for _ in range(rnd.choice([2, 2, 3, 5]))]
        return '(' + ' | '.join(ps) + ')'
    if isinstance(t, str):
        if t in EDGES:
            p = EDGES[t]
            a = rnd.choice(p)
            if rnd.random() < 0.6:
                return pattern_number(rnd, t, a)
            b = rnd.choice(p)
            a, b = (min(a, b), max(a, b))
            m = rnd.random()
            if m < 0.2:
                return f'({pattern_number(rnd, t, a)}..)'
            if m < 0.35:
                return f'(..={pattern_number(rnd, t, b)})'
            if m < 0.6 and a < b:
                return f'({pattern_number(rnd, t, a)}..{pattern_number(rnd, t, b)})'
            return f'({pattern_number(rnd, t, a)}..={pattern_number(rnd, t, b)})'
        if t == 'bool':
            return rnd.choice(['true', 'false'])
        if t == 'char':
            return rnd.choice(
                [
                    "'" + rnd.choice(CHARS) + "'", "('a'..='y')", "('0'..'9')",
                    "('\\0'..='\\u{D7FF}')", "('b'..)",
                ]
            )
        if t == 'P':
            return 'P::P%d' % rnd.randrange(8)
        if t == 'N':
            return 'N::' + rnd.choice('MLZUH')
        if t == '&str':
            return rnd.choice(TEXTS)
        if t == 'f64':
            return rnd.choice(
                ['0.0', '1.5', '-2.0', '(0.0..=1.5)', '(..0.0)', '(1.0..)', '(-2.0..1.5)']
            )
        if t == 'K':
            return rnd.choice(
                [
                    f'K {{ a: {rnd.randrange(3)}, b: _ }}', f'K {{ b: {rnd.randrange(3)}, .. }}',
                    f"K {{ a: 0 | 1, b: {(pattern(rnd, 'u16', 0, ns, False) if 0 else '1..=2')} }}",
                ]
            )
    k = t[0]
    if k == 'opt':
        if rnd.random() < 0.3:
            return 'None'
        return f'Some({pattern(rnd, t[1], depth - 1, ns, ok)})'
    if k == 'tup':
        return '(' + ''.join((pattern(rnd, x, depth - 1, ns, ok) + ', ' for x in t[1])) + ')'
    if k == 'E':
        v = rnd.choice('ABBCCDF')
        if v in 'AF':
            return 'E::' + v
        if v == 'B':
            return f'E::B({pattern(rnd, t[1], depth - 1, ns, ok)})'
        if v == 'C':

            def part() -> str:
                return pattern(rnd, t[1], depth - 1, ns, ok)

            return rnd.choice([
                lambda: f'E::C {{ x: {part()}, .. }}',
                lambda: f'E::C {{ y: {part()}, x: {part()} }}',
            ])()
        return f"E::D({pattern(rnd, t[1], depth - 1, ns, ok)}, {pattern(rnd, 'u8', 0, ns, ok)})"
    if k == 'S2':
        if rnd.random() < 0.7:
            return (
                f"S2 {{ a: {pattern(rnd, t[1], depth - 1, ns, ok)}, b: "
                f"{pattern(rnd, 'bool', 0, ns, ok)} }}"
            )
        return f"S2 {{ b: {pattern(rnd, 'bool', 0, ns, ok)}, .. }}"
    if k == 'ref':
        return '&' + pattern(rnd, t[1], depth - 1, ns, ok)
    if k == 'arr':
        if rnd.random() < 0.3 and t[2] > 1:
            if rnd.random() < 0.5:
                return f'[{pattern(rnd, t[1], 0, ns, ok)}, ..]'
            return f'[.., {pattern(rnd, t[1], 0, ns, ok)}]'
        return '[' + ', '.join((pattern(rnd, t[1], 0, ns, ok) for _ in range(t[2]))) + ']'
    if k == 'slice':
        a = [pattern(rnd, t[1], 0, ns, ok) for _ in range(rnd.randrange(3))]
        b = [pattern(rnd, t[1], 0, ns, ok) for _ in range(rnd.randrange(2))]
        m = rnd.random()
        if m < 0.4:
            mid = []
        else:
            mid = ['..'] if m < 0.7 or not ok else ['ref ' + ns.new() + ' @ ..']
        return '&[' + ', '.join(a + mid + b) + ']'


def shared_pattern(rnd, t):
    """Alternatives that give one name."""
    if isinstance(t, tuple) and t[0] == 'E':
        n = 'w'
        return (
            rnd.choice(
                [
                    f'E::B({n}) | E::C {{ x: {n}, .. }}',
                    f'E::C {{ x: {n}, y: _ }} | E::C {{ y: {n}, .. }} | E::D({n}, 0..=2)',
                    f'E::D({n}, 1) | E::B({n})',
                ]
            ),
            [n],
        )
    if isinstance(t, tuple) and t[0] == 'tup' and (len(t[1]) > 1) and (t[1][0] == t[1][1]):
        rest = ', _' * (len(t[1]) - 2)
        a = pattern(rnd, t[1][0], 1, None, False)
        return (f'(w, {a}{rest}) | ({a}, w{rest})', ['w'])
    return None


def matches_text(rnd):
    fns = []
    main = []
    for i in range(14):
        t = matched_type(rnd, rnd.choice([1, 2, 2, 3]))
        arms = []
        for j in range(rnd.choice([2, 3, 4, 6, 9, 14])):
            self = shared_pattern(rnd, t) if rnd.random() < 0.15 else None
            if self:
                p, names = self
            else:
                ns = Bound()
                p = pattern(rnd, t, 3, ns)
                names = ns.n
            gd = rnd.random()
            use = '(' + ''.join((n + ', ' for n in names)) + ')'
            if gd < 0.7:
                guard = ''
            elif gd < 0.95:
                guard = f' if g(h({use}) % {rnd.choice([2, 3])} == 0)'
            else:
                guard = ' if g(false)'
            arms.append(f'        {p}{guard} => ({j}, h({use})),')
        arms.append('        _ => (99, 0),')
        by = rnd.random() < 0.3
        fns.append(
            f"fn f{i}(v: {shown_type(t)}) -> (i32, i64) {{\n    match {('(v,).0' if by else 'v')} "
            f"{{\n" + '\n'.join(arms) + '\n    }\n}'
        )
        vals = [matched_value(rnd, t) for _ in range(40)]
        main.append(
            f"    let all: &[{shown_type(t)}] = &[{', '.join(vals)}];\n"
            f'    for v in all {{ let x = f{i}(*v); print!("{{x:?}} "); }} '
            'println!("{}", G.with(|c| c.replace(0)));'
        )
    return MATCHES + '\n'.join(fns) + '\nfn main() {\n' + '\n'.join(main) + '\n}\n'


@topic("matches")
def matches(rnd: random.Random) -> Program:
    """matches with many arms on nested values, with ranges, alternatives, guards, and constants:
    which arm is taken, what it binds, and how often the guards run"""
    return Whole(matches_text(rnd))


OPERATORS = """\
#![allow(warnings)]
use std::hint::black_box as bb; use std::panic::*; use std::cell::RefCell;
const fn nn_f32(x: f32) -> f32 { if x == x { x } else { 7.0 } }
const fn nn_f64(x: f64) -> f64 { if x == x { x } else { 7.0 } }
thread_local! { static SEEN: RefCell<String> = const { RefCell::new(String::new()) }; }
fn hook(i: &PanicHookInfo) {
    let place = i.location().unwrap();
    let is_own = place.file() == file!();
    let place = if is_own { format!("{}:{}", place.line(), place.column()) } else { "lib".into() };
    let text = i.payload_as_str().unwrap_or("?");
    SEEN.with(|s| *s.borrow_mut() = format!("{place} {text}"));
}
fn go<R: std::fmt::Debug>(n: &str, f: impl FnOnce() -> R + UnwindSafe) {
    match catch_unwind(f) {
        Ok(v) => println!("{n}: {v:?}"),
        Err(_) => println!("{n}: panic {}", SEEN.with(|s| s.borrow().clone())),
    }
}
"""

WIDTHS = {f"{sign}{bits}": bits for sign in "iu" for bits in (8, 16, 32, 64, 128)}
WIDTHS |= {"isize": 64, "usize": 64}
INTEGERS, FLOAT_TYPES = list(WIDTHS), ["f32", "f64"]
# Integers come up twice as often.
SCALARS = [*INTEGERS, *INTEGERS, *FLOAT_TYPES, "bool", "char"]


class Operators:
    """Writes functions of numbers. Those for constants use only what cannot panic. A scope has the
    type of each variable, and whether it can change."""

    def __init__(self, rnd: random.Random, is_const: bool = False):
        self.rnd, self.is_const = rnd, is_const
        # The functions so far, with their results and parameters.
        self.functions: list[tuple[str, str, list[str]]] = []

    def literal(self, kind: str) -> str:
        rnd = self.rnd
        if kind == "bool":
            return rnd.choice(["true", "false"])
        if kind == "char":
            return rnd.choice(["'a'", "'Z'", "'\\u{e9}'", "'\\u{1F600}'"])
        if kind in FLOAT_TYPES:
            some = ["0.0", "1.5", "-2.25", "1e10", "3.0", "0.1", "-0.0", "1e-7", "123456.789",
                    f"{kind}::MAX", f"{kind}::MIN_POSITIVE", f"{kind}::INFINITY"]
            any_ = f"{rnd.randint(-1000, 1000)}.{rnd.randint(0, 99)}"
            return rnd.choice(some) if rnd.random() < 0.6 else any_
        bits = WIDTHS[kind]
        low, high = limits(bits, kind[0] == "i")
        value = rnd.choice([
            low, high, 0, 1, high - 1, low + 1, rnd.randint(low, high), rnd.randint(max(low, -9), 9),
            rnd.randint(max(low, -300), min(high, 300)), 1 << rnd.randint(0, bits - 2),
        ])
        if value == low < 0:
            return f"{kind}::MIN"
        return f"({value}{kind})" if value < 0 else f"{value}{kind}"

    def value(self, kind: str, scope: dict, depth: int) -> str:
        rnd, draw = self.rnd, self.rnd.random()
        known = [name for name, (own, _) in scope.items() if own == kind]
        if depth <= 0 or draw < 0.12:
            return rnd.choice(known) if known and rnd.random() < 0.75 else self.literal(kind)

        def of(kind: str) -> str:
            return self.value(kind, scope, depth - 1)

        functions = [f for f in self.functions if f[1] == kind]
        if draw < 0.2:
            return f"(if {of('bool')} {{ {of(kind)} }} else {{ {of(kind)} }})"
        if draw < 0.26:
            of_match = rnd.choice(["u8", "i32", "i64"])
            a, b, c, d = sorted(rnd.sample(range(100), 4))
            last = "200..=255" if of_match == "u8" else f"{of_match}::MIN..0"
            arms = [f"{a}..={b} => {of(kind)}", f"{c} | {d} => {of(kind)}", f"{last} => {of(kind)}"]
            return f"(match {of(of_match)} {{ {', '.join(arms)}, _ => {of(kind)} }})"
        if draw < 0.3:
            parts = [of(kind) for _ in range(rnd.randint(1, 4))]
            return f"[{', '.join(parts)}][({of('usize')} % {len(parts)}) as usize]"
        if draw < 0.33:
            return f"({of(rnd.choice(INTEGERS))}, {of(kind)}).1"
        if draw < 0.4 and functions:
            name, _, types = rnd.choice(functions)
            return f"{name}({', '.join(of(kind) for kind in types)})"
        if kind == "bool":
            return self.condition(of)
        if kind == "char":
            return f"({of('u8')} as char)"
        if kind in FLOAT_TYPES:
            return self.float(kind, of)
        if not self.is_const and rnd.random() < 0.5:
            return self.checked(kind, of)
        return self.integer(kind, of)

    def condition(self, of: Callable[[str], str]) -> str:
        rnd, draw = self.rnd, self.rnd.random()
        if draw < 0.6:
            kind = rnd.choice([*INTEGERS, *FLOAT_TYPES, "char"])
            return f"({of(kind)} {rnd.choice(['<', '<=', '>', '>=', '==', '!='])} {of(kind)})"
        if draw < 0.7:
            return f"(!{of('bool')})"
        return f"({of('bool')} {rnd.choice(['&&', '||', '&', '|', '^', '==', '!='])} {of('bool')})"

    def float(self, kind: str, of: Callable[[str], str]) -> str:
        # The bits of a NaN are not fixed, so none leaves an operation.
        draw = self.rnd.random()
        if draw < 0.55:
            return f"nn_{kind}({of(kind)} {self.rnd.choice('+-*/')} {of(kind)})"
        if draw < 0.8:
            return f"({of(self.rnd.choice(INTEGERS))} as {kind})"
        if draw < 0.9:
            return f"nn_{kind}({of('f64' if kind == 'f32' else 'f32')} as {kind})"
        return f"(-{of(kind)})"

    def checked(self, kind: str, of: Callable[[str], str]) -> str:
        """What can panic: with checks on, also plain operators."""
        rnd, draw, is_signed = self.rnd, self.rnd.random(), kind[0] == "i"
        if draw < 0.65:
            return f"({of(kind)} {rnd.choice(['+', '-', '*', '+', '-', '/', '%'])} {of(kind)})"
        if draw < 0.72 and is_signed:
            return f"(-{of(kind)})"
        if draw < 0.8:
            count = of(rnd.choice(["u8", "u32", "i32", "usize"]))
            return f"({of(kind)} {rnd.choice(['<<', '>>'])} {count})"
        if draw < 0.85:
            return f"[{of(kind)}, {of(kind)}][{of('usize')}]"
        if draw < 0.92:
            methods = ["pow(3)", "pow(2)", "div_euclid(3)", "rem_euclid(7)", "rem_euclid(0)", "isqrt()",
                       f"ilog2() as {kind}"]
            methods += ["abs()", "signum()"] if is_signed else ["next_power_of_two()"]
            return f"({of(kind)}.{rnd.choice(methods)})"
        other = of(rnd.choice(["i32", "u64", "u8"]))
        return rnd.choice([
            f"({of(kind)}.checked_add({of(kind)}).unwrap())",
            f'({of(kind)}.checked_sub({of(kind)}).expect("no difference"))',
            f"({other}.try_into().unwrap_or({self.literal(kind)}))",
        ])

    def integer(self, kind: str, of: Callable[[str], str]) -> str:
        """What gives a value for all operands."""
        rnd, of_same = self.rnd, lambda: of(kind)
        basic = rnd.choice(["add", "sub", "mul"])
        counts = ["count_ones", "count_zeros", "leading_zeros", "leading_ones", "trailing_zeros",
                  "trailing_ones"]
        some = rnd.choice(["add", "sub", "mul", "div", "rem", "div_euclid", "rem_euclid"])
        cast = of(rnd.choice(SCALARS))
        count = f"({of(rnd.choice(['u8', 'u32', 'usize']))} % {WIDTHS[kind]})"
        forms = {
            f"({of_same()} {rnd.choice('&|^')} {of_same()})": 8,
            f"{of_same()}.wrapping_{basic}({of_same()})": 18,
            f"{of_same()}.saturating_{basic}({of_same()})": 6,
            f"(match {of_same()}.checked_{some}({of_same()}) "
            f"{{ Some(v) => v, None => {self.literal(kind)} }})": 8,
            f"({{ let (v, o) = {of_same()}.overflowing_{basic}({of_same()}); "
            f"if o {{ v ^ {self.literal(kind)} }} else {{ v }} }})": 6,
            f"{of_same()}.wrapping_{rnd.choice(['shl', 'shr'])}({of('u32')})": 8,
            f"({of_same()} {rnd.choice(['<<', '>>'])} {count})": 4,
            f"{of_same()}.rotate_{rnd.choice(['left', 'right'])}({of('u32')})": 4,
            f"{of_same()}.{rnd.choice(['swap_bytes', 'reverse_bits', 'to_be'])}()": 4,
            f"({of(rnd.choice(INTEGERS))}.{rnd.choice(counts)}() as {kind})": 4,
            f"({cast} as {kind})" if "f" not in cast[:1] else f"(({cast}) as {kind})": 18,
            f"{of_same()}.wrapping_pow({of('u32')} % 9)": 3,
            f"({of_same()}.abs_diff({of_same()}) as {kind})": 3,
            f"(!{of_same()})": 3,
            f"{of_same()}.wrapping_neg()": 3,
        }
        return rnd.choices(list(forms), list(forms.values()))[0]

    def statements(self, scope: dict, depth: int, count: int) -> str:
        return " ".join(self.statement(scope, depth) for _ in range(count))

    def statement(self, scope: dict, depth: int) -> str:
        rnd, draw = self.rnd, self.rnd.random()
        mutable = [(name, kind) for name, (kind, is_mutable) in scope.items() if is_mutable]
        if draw < 0.35 or not mutable:
            kind, name = rnd.choice(SCALARS), f"v{len(scope)}_{rnd.randint(0, 99)}"
            text = f"let mut {name}: {kind} = {self.value(kind, scope, 2)};"
            scope[name] = (kind, True)
            return text
        name, kind = rnd.choice(mutable)
        if draw < 0.6 or depth <= 0:
            return f"{name} = {self.value(kind, scope, 2)};"
        if draw < 0.68 and kind in INTEGERS:
            return f"{name} {rnd.choice('&|^')}= {self.value(kind, scope, 2)};"

        def inside(more: dict | None = None) -> str:
            return self.statements({**scope, **(more or {})}, depth - 1, rnd.randint(1, 3))

        if draw < 0.85:
            otherwise = f" else {{ {inside()} }}" if rnd.random() < 0.5 else ""
            return f"if {self.value('bool', scope, 2)} {{ {inside()} }}{otherwise}"
        turn, leave = f"c{rnd.randint(0, 9999)}", ""
        if rnd.random() < 0.4:
            jump = rnd.choice(["continue", "break"])
            leave = f"if {self.value('bool', scope, 1)} {{ {jump}; }} "
        body = inside({turn: ("u32", False)})
        return (f"let mut {turn} = 0u32; while {turn} < {rnd.randint(1, 6)} "
                f"{{ {turn} += 1; {leave}{body} }}")

    def function(self, i: int) -> str:
        rnd = self.rnd
        types, result = [rnd.choice(SCALARS) for _ in range(rnd.randint(1, 4))], rnd.choice(SCALARS)
        scope = {f"a{n}": (kind, True) for n, kind in enumerate(types)}
        parameters = ", ".join(f"mut a{n}: {kind}" for n, kind in enumerate(types))
        body = self.statements(scope, 2, rnd.randint(1, 5))
        prefix = "const " if self.is_const else ""
        text = f"{prefix}fn f{i}({parameters}) -> {result} {{ {body} {self.value(result, scope, 3)} }}"
        self.functions.append((f"f{i}", result, types))
        return text

    def shown(self, call: str, result: str) -> str:
        return f"{call}.to_bits()" if result in FLOAT_TYPES else call


CHECKED = ("-C", "overflow-checks=on", "-C", "debug-assertions=on", "-A", "unconditional_panic",
           "-A", "arithmetic_overflow")


@topic("operators", rustc=CHECKED, badc=("--rust-debug-assertions",))
def operators(rnd: random.Random) -> Program:
    """arithmetic, comparisons, casts, and methods of numbers with checks on: the results, or the
    message, line, and column of the panic"""
    writer = Operators(rnd)
    functions, calls = [writer.function(i) for i in range(30)], []
    for i, (name, result, types) in enumerate(writer.functions):
        for n in range(3):
            values = ", ".join(f"bb({writer.literal(kind)})" for kind in types)
            calls.append(f'go("{i}.{n}", || {writer.shown(f"{name}({values})", result)});')
    first = "set_hook(Box::new(hook));"
    return Whole("\n".join([OPERATORS, *functions, "fn main() {", first, *calls, "}", ""]))


@topic("constants")
def constants(rnd: random.Random) -> Program:
    """const functions with branches, loops, and calls, evaluated at compile time and at run time"""
    writer = Operators(rnd, is_const=True)
    items, calls = [writer.function(i) for i in range(30)], []
    for i, (name, result, types) in enumerate(writer.functions):
        first, second = ([writer.literal(kind) for kind in types] for _ in range(2))
        items.append(f"const C{i}: {result} = {name}({', '.join(first)});")
        shown = [writer.shown(f"C{i}", result)]
        for values in (first, second):
            run = f"{name}({', '.join(f'bb({value})' for value in values)})"
            shown.append(writer.shown(run, result))
        calls.append(f'println!("{i}: {{:?}} {{:?}} {{:?}}", {", ".join(shown)});')
    return Whole("\n".join([OPERATORS, *items, "fn main() {", *calls, "}", ""]))


TEMPORARIES_RUN = """\
fn start(s: u64) { BITS.with(|b| b.set(s.wrapping_mul(0x9E3779B97F4A7C15) ^ (s << 7))); NEXT.with(|c| c.set(0)); }
fn taken() -> String { LOG.with(|l| std::mem::take(&mut *l.borrow_mut())) }
fn called(name: &str, f: fn(D, D) -> Option<u32>) {
    for s in 0..24 { start(s); let r = f(mk(), mk()); println!("{name} {s} {r:?} {}", taken()); }
}
fn polled<F: Future<Output = Option<u32>>>(name: &str, f: fn(D, D) -> F) {
    for s in 0..24 { for stop in 0..4 {
        start(s);
        let mut r = None;
        {
            let mut f = Box::pin(f(mk(), mk()));
            for _ in 0..stop {
                if let Poll::Ready(v) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { r = Some(v); break; }
            }
        }
        println!("{name} {s} {stop} {r:?} {}", taken());
    } }
}
"""


MEMORY = """\
#![allow(warnings)]
use std::mem::{MaybeUninit, transmute};
type M = MaybeUninit<u8>;
static A: u8 = 11;
static X: [u16; 4] = [1, 2, 3, 4];
fn f0(x: u8) -> u8 { x + 1 }
fn f1(x: u8) -> u8 { x * 2 }
const TEXT: &str = "constant text";
#[derive(Clone, Copy, Debug)] enum E { A, B(u8), C(&'static u8), D { x: u16, s: &'static str } }
#[derive(Clone, Copy, Debug)] #[repr(C)] struct S {
    a: u8, p: &'static u8, b: u16, s: &'static [u16], c: u8 }
const unsafe fn bytes(to: *mut M, from: *const M, n: usize) { let mut i = 0; while i < n { unsafe {
    *to.add(i) = *from.add(i) }; i += 1; } }
const unsafe fn back(to: *mut M, from: *const M, n: usize) { let mut i = n; while i > 0 { i -= 1;
    unsafe { *to.add(i) = *from.add(i) }; } }
const unsafe fn block(to: *mut M, from: *const M, n: usize) { unsafe {
    std::ptr::copy(from, to, n) } }
const unsafe fn halves(to: *mut M, from: *const M, n: usize) { let h = n / 2; unsafe {
    std::ptr::copy_nonoverlapping(from.add(h), to.add(h), n - h);
    std::ptr::copy_nonoverlapping(from, to, h); } }
const unsafe fn words(to: *mut M, from: *const M, n: usize) { let mut i = 0; while i + 4 <= n {
    unsafe { *(to.add(i) as *mut [M; 4]) = *(from.add(i) as *const [M; 4]) }; i += 4;
    } while i < n { unsafe { *to.add(i) = *from.add(i) }; i += 1; } }
"""


STORED = [
    ("&'static u8", ['&A', '&5', '&TABLE[3]']),
    ("&'static str", ['TEXT', '"ab"', 'TEXT.split_at(3).1', '""']),
    ("&'static [u16]", ['&X', '&[7, 8]', '&[]', 'X.split_at(1).1']), ('u32', ['7', '0xdead_beef']),
    ("Option<&'static u8>", ['None', 'Some(&A)', 'Some(&9)']),
    ('E', ['E::A', 'E::B(3)', 'E::C(&A)', 'E::D { x: 4, s: "de" }', 'E::D { x: 0, s: TEXT }']),
    (
        'S',
        ['S { a: 1, p: &A, b: 2, s: &X, c: 3 }', 'S { a: 9, p: &TABLE[1], b: 8, s: &[5], c: 7 }'],
    ),
    ("(u8, &'static str, u16)", ['(1, "xy", 2)', '(3, TEXT, 4)']),
    ('Option<E>', ['None', 'Some(E::C(&TABLE[0]))', 'Some(E::A)']),
    ('[Option<u16>; 3]', ['[None, Some(1), Some(2)]']),
]


STORED_FUNCTIONS = ('fn(u8) -> u8', ['f0', 'f1'])


def memory_text(rnd):
    out = [MEMORY, 'static TABLE: [u8; 5] = [1, 2, 3, 4, 5];\n']
    show = []
    for k in range(rnd.randint(2, 5)):
        stored, values = rnd.choice(STORED)
        n = rnd.randint(2, 4)
        copies = ['bytes', 'back', 'block', 'halves', 'words']
        body = [
            f"let mut a: [{stored}; {n}] = [{', '.join((rnd.choice(values) for _ in range(n)))}];",
            f'let mut b = [const {{ MaybeUninit::<{stored}>::uninit() }}; {n}];',
            f'let mut raw = [const {{ M::uninit() }}; {n} * size_of::<{stored}>()];',
            'let z = size_of::<' + stored + '>();',
        ]
        for i in range(n):
            body.append(
                f'unsafe {{ {rnd.choice(copies)}((&raw mut b[{i}]) as *mut M, (&raw const '
                f'a[{rnd.randrange(n)}]) as *const M, z) }};'
            )
        for _ in range(rnd.randint(0, 5)):
            i, j = (rnd.randrange(n), rnd.randrange(n))
            way = rnd.randrange(5)
            if way == 0:
                body.append(
                    f'unsafe {{ {rnd.choice(copies)}((&raw mut a[{i}]) as *mut M, (&raw const '
                    f'b[{j}]) as *const M, z) }};'
                )
            elif way == 1:
                body.append(
                    f'unsafe {{ {rnd.choice(copies)}((&raw mut raw) as *mut M, (&raw const b) as '
                    f'*const M, {n} * z); {rnd.choice(copies)}((&raw mut b) as *mut M, (&raw '
                    f'const raw) as *const M, {n} * z) }};'
                )
            elif way == 2 and i != j:
                body.append(f'b.swap({i}, {j});')
            elif way == 3:
                body.append(f'a[{i}] = {rnd.choice(values)}; b[{j}] = MaybeUninit::new(a[{i}]);')
            else:
                k2 = rnd.randint(0, 8)
                body.append(
                    f'{{ let mut c = MaybeUninit::<{stored}>::uninit(); let cut = if {k2} < z {{ '
                    f'{k2} }} else {{ z }}; let (p, q) = ((&raw mut c) as *mut M, (&raw const '
                    f'b[{j}]) as *const M); unsafe {{ {rnd.choice(copies)}(p.add(cut), '
                    f'q.add(cut), z - cut); {rnd.choice(copies)}(p, q, cut); }} b[{i}] = c; }}'
                )
        end = rnd.choice(
            [
                f'let mut i = 0; while i < {n} {{ a[i] = unsafe {{ b[i].assume_init() }}; i += 1; '
                f'}} a',
                f'unsafe {{ transmute::<[MaybeUninit<{stored}>; {n}], [{stored}; {n}]>(b) }}',
            ]
        )
        kind = rnd.choice(['const', 'static'])
        out.append(f"{kind} V{k}: [{stored}; {n}] = {{ {' '.join(body)} {end} }};\n")
        show.append(f'println!("{{:?}}", V{k});')
    n = rnd.randint(1, 3)
    out.append(
        f"const F: [fn(u8) -> u8; {n}] = {{ let a: [fn(u8) -> u8; {n}] = "
        f"[{', '.join((rnd.choice(STORED_FUNCTIONS[1]) for _ in range(n)))}]; let mut b = [const "
        f"{{ MaybeUninit::<fn(u8) -> u8>::uninit() }}; {n}]; unsafe {{ "
        f"{rnd.choice(['bytes', 'back', 'halves', 'words'])}((&raw mut b) as *mut M, (&raw const "
        f"a) as *const M, size_of_val(&a)); transmute(b) }} }};\n"
    )
    show.append('for f in F { println!("{}", f(5)); }')
    return ''.join(out) + 'fn main() { ' + ' '.join(show) + ' }\n'


@topic("memory")
def memory(rnd: random.Random) -> Program:
    """constants and statics whose initializers copy values with pointers in them by bytes, words,
    halves, and blocks, through uninitialized memory"""
    return Whole(memory_text(rnd))


METHOD_NAMES = ['m0', 'm1', 'm2', 'm3', 'clone', 'len', 'as_ref']


def methods_parts(rnd):
    n = rnd.randint(2, 4)
    types = [f'T{i}' for i in range(n)]
    copied = [rnd.random() < 0.4 for _ in types]
    lines = [
        '#![allow(warnings)]',
        'use std::ops::{Deref, DerefMut}; use std::rc::Rc; use std::fmt::Debug;',
    ]
    has_generic = rnd.random() < 0.5
    for i, t in enumerate(types):
        lines.append(
            (
                '#[derive(Clone, Copy, Debug)] ' if copied[i] else rnd.choice(
                    ['#[derive(Clone, Debug)] ', '#[derive(Debug)] ', '']
                )
            ) + f'struct {t}(u8);'
        )
    targets = {}
    for i, t in enumerate(types):
        if rnd.random() < 0.45 and i + 1 < n:
            u = types[rnd.randint(i + 1, n - 1)]
            lines.append(
                f'impl Deref for {t} {{ type Target = {u}; fn deref(&self) -> &{u} {{ '
                f'Box::leak(Box::new({u}(self.0 + 10))) }} }}'
            )
            targets[t] = u
            if rnd.random() < 0.5:
                lines.append(
                    f'impl DerefMut for {t} {{ fn deref_mut(&mut self) -> &mut {u} {{ '
                    f'Box::leak(Box::new({u}(self.0 + 20))) }} }}'
                )
    receivers = ['self', '&self', '&mut self']
    used = {}
    for t in types:
        ms = rnd.sample(
            METHOD_NAMES[:4] + (['clone'] if rnd.random() < 0.3 else []), rnd.randint(0, 2)
        )
        functions = []
        for m in ms:
            owned = ['self: Rc<Self>', 'self: Box<Self>'] if rnd.random() < 0.15 else []
            receiver = rnd.choice(receivers + owned)
            functions.append(f'fn {m}({receiver}) -> String {{ format!("{t}::{m} inherent") }}')
        if functions:
            lines.append(f"impl {t} {{ {' '.join(functions)} }}")
    traits = []
    for k in range(rnd.randint(1, 4)):
        ms = rnd.sample(METHOD_NAMES[:4], rnd.randint(1, 2))
        taken = [rnd.choice(receivers) for _ in ms]
        defaults = [rnd.random() < 0.3 for _ in ms]
        g = rnd.random() < 0.2
        name = f'Q{k}'
        traits.append((name, ms, taken, defaults, g))
        lines.append(
            f"trait {name}{('<X>' if g else '')} {{ " + ' '.join(
                (
                    f'fn {m}({s}) -> String' + (
                        f' where Self: Sized {{ format!("default {name}::{m}") }}' if d else ';'
                    )
                    for m, s, d in zip(ms, taken, defaults)
                )
            ) + ' }'
        )
        around = [('', ''), ('&', ''), ('&mut ', ''), ('Box<', '>')]
        forms = [f'{before}{t}{after}' for before, after in around for t in types]
        forms += [f'Vec<{types[0]}>', f'[{types[0]}]', f'[{types[0]}; 2]', 'u8', 'str', '&str']
        if has_generic and rnd.random() < 0.35:
            b = rnd.choice(['Copy', 'Debug', 'Clone', 'Deref', 'Sized'])
            x = '<X>' if g else ''
            is_unsized = rnd.random() < 0.4 and b not in ('Copy', 'Clone', 'Sized')
            bounds = f"{b}{' + ?Sized' if is_unsized else ''}{', X' if g else ''}"
            form = rnd.choice(['T', '&T', 'Box<T>', 'Vec<T>'])
            functions = [f'fn {m}({s}) -> String {{ String::from("blanket {name}::{m}") }}'
                         for m, s, d in zip(ms, taken, defaults) if not d]
            lines.append(f"impl<T: {bounds}> {name}{x} for {form} {{ {' '.join(functions)} }}")
        else:
            for f in rnd.sample(forms, rnd.randint(1, 4)):
                lines.append(
                    f"impl {name}{('<u8>' if g else '')} for {f} {{ " + ' '.join(
                        (
                            f'fn {m}({s}) -> String {{ format!("{name}::{m} for {f}") }}'
                            for m, s, d in zip(ms, taken, defaults)
                            if not d or rnd.random() < 0.5
                        )
                    ) + ' }'
                )
    if rnd.random() < 0.3:
        lines[-1:] = [
            'mod hidden { use super::*; pub trait H { fn m1(&self) -> String { '
            'String::from("hidden") } } impl<T> H for T {} }'
        ] + lines[-1:]
    values = []
    for t in types:
        values += [
            (f'{t}(1)', t), (f'&{t}(1)', None), (f'&mut {t}(1)', None), (f'Box::new({t}(1))', None),
            (f'Rc::new({t}(1))', None), (f'&&{t}(1)', None), (f'&mut &mut {t}(1)', None),
            (f'&Box::new({t}(1))', None), (f'&&mut {t}(1)', None), (f'Some({t}(1))', None),
        ]
    values += [
        (f'vec![{types[0]}(1)]', None), (f'[{types[0]}(1), {types[0]}(2)]', None),
        (f'&[{types[0]}(1)][..]', None), ('5u8', None), ('&5u8', None), ('"s"', None), ('5', None),
    ]
    calls = []
    for j in range(40):
        v, _ = rnd.choice(values)
        m = rnd.choice(METHOD_NAMES[:4])
        calls.append(f'    {{ let mut x = {v}; println!("{j} {{}}", x.{m}()); }}')
    functions = []
    if has_generic:
        for j in range(4):
            q = rnd.choice(traits)
            m = rnd.choice(q[1])
            g = '<u8>' if q[4] else ''
            u = rnd.choice([f'x: T', f'x: &T', f'x: &mut T', f'mut x: Box<T>'])
            functions.append(
                f"fn g{j}<T: {q[0]}{g}{rnd.choice(['', ' + Copy', ' + Clone', ' + Deref'])}>({u}) "
                f"-> String {{ x.{m}() }}"
            )
            t = rnd.choice(types)
            a = {
                'x: T': f'{t}(1)', 'x: &T': f'&{t}(1)', 'x: &mut T': f'&mut {t}(1)',
                'mut x: Box<T>': f'Box::new({t}(1))',
            }[u]
            calls.append(f'    println!("g{j} {{}}", g{j}({a}));')
    return (lines + functions, calls)


@topic("methods")
def methods(rnd: random.Random) -> Program:
    """calls of methods that types, traits, and blanket impls define for values, references, and
    smart pointers with Deref: which method is called, or that the call is an error"""
    edition = rnd.choice(["2018", "2021", "2024"])
    return shown_calls(*methods_parts(rnd), edition)


def impls_parts(rnd):
    n = rnd.randint(2, 4)
    lines = [
        '#![allow(warnings)]',
        'use std::fmt::{Debug, Display}; use std::marker::PhantomData; use std::rc::Rc;',
    ]
    base = ['u8', 'i32', 'String', '(u8, i32)', '[u8; 2]', 'Vec<u8>', 'Option<i32>', "&'static str"]
    val = {
        'u8': '7u8', 'i32': '-3i32', 'String': 'String::from("s")', '(u8, i32)': '(1u8, 2i32)',
        '[u8; 2]': '[8u8, 9]', 'Vec<u8>': 'vec![1u8]', 'Option<i32>': 'Some(5i32)',
        "&'static str": '"t"',
    }
    traits = []
    for k in range(n):
        sup = rnd.choice(traits)['n'] if traits and rnd.random() < 0.35 else None
        generic = rnd.random() < 0.35
        trait = dict(
            n=f'Tr{k}', g=generic, sup=sup, ty=rnd.random() < 0.6, k=rnd.random() < 0.6,
            dm=rnd.random() < 0.5, gm=rnd.random() < 0.4, st=rnd.random() < 0.5,
        )
        b = rnd.choice(['Debug', 'Debug + Default', 'Debug + Clone'])
        b = b + ' + Name'
        trait['b'] = b
        parts, own = [], f"{trait['n']}::id(self)"
        if trait['ty']:
            parts.append(f'type Out: {b}; fn out(&self) -> Self::Out;')
        if trait['k']:
            parts.append(f"const K: i32{rnd.choice([' = 5', ''])};")
        parts.append('fn id(&self) -> String;')
        if trait['dm']:
            parts.append(f'fn twice(&self) -> String {{ format!("{{}}+{{}}", {own}, {own}) }}')
        if trait['gm']:
            shown = f'format!("{{}}~{{}}", {own}, y.name())'
            parts.append(f'fn with<Y: Name>(&self, y: Y) -> String {{ {shown} }}')
        if trait['st']:
            parts.append(f'fn make() -> String {{ String::from("{trait["n"]}::make") }}')
        head = f"trait {trait['n']}{'<X>' if generic else ''}{': ' + sup if sup else ''}"
        lines.append(f"{head} {{ {' '.join(parts)} }}")
        trait['kd'] = lines[-1].find('const K: i32 = 5') >= 0
        traits.append(trait)
    lines.append(
        'trait Name { fn name(&self) -> String; } ' + ' '.join(
            (
                f'impl Name for {b} {{ fn name(&self) -> String {{ String::from("{b}") }} }}'
                for b in base
            )
        ) + (
            ' impl<T: Name> Name for Box<T> { fn name(&self) -> String { format!("Box<{}>", '
            '(**self).name()) } } impl<A: Name, B: Name> Name for (A, B, ()) { fn name(&self) -> '
            'String { format!("({},{})", self.0.name(), self.1.name()) } }'
        )
    )
    lines.append(
        '#[derive(Debug, Clone, Default)] struct W<T>(T); #[derive(Debug, Clone, Copy, Default)] '
        'struct Z; #[derive(Debug, Clone)] enum E<T> { A(T), B } impl<T: Name> Name for W<T> { '
        'fn name(&self) -> String { format!("W<{}>", self.0.name()) } } impl Name for Z { fn '
        'name(&self) -> String { String::from("Z") } }'
    )
    done = {}

    def body(trait, who, selfty, outs=('u8', 'i32', 'String')):
        ot = rnd.choice(outs)
        s = ''
        if trait['ty']:
            s += f"type Out = {ot}; fn out(&self) -> Self::Out {{ {val.get(ot, 'todo!()')} }} "
        if trait['k'] and (not trait['kd'] or rnd.random() < 0.5):
            s += f'const K: i32 = {rnd.randint(1, 99)}; '
        s += f'fn id(&self) -> String {{ String::from("{who}") }} '
        if trait['dm'] and rnd.random() < 0.3:
            s += f'fn twice(&self) -> String {{ String::from("twice {who}") }} '
        if trait['st'] and rnd.random() < 0.4:
            s += f'fn make() -> String {{ String::from("make {who}") }} '
        return s
    for trait in traits:
        gs = ['<u8>', '<i32>', '<String>'] if trait['g'] else ['']
        done[trait['n']] = []
        ts = rnd.sample(base + ['Z', 'W<u8>', 'E<i32>'], rnd.randint(1, 4))
        for t in ts:
            for generic in rnd.sample(gs, rnd.randint(1, len(gs))):
                lines.append(
                    f"impl {trait['n']}{generic} for {t} {{ "
                    f"{body(trait, trait['n'] + generic + ' for ' + t, t)} }}"
                )
                done[trait['n']].append((t, generic))
        if rnd.random() < 0.6:
            generic = rnd.choice(gs)
            f = rnd.choice(['Box<T>', 'Rc<T>', '&T', 'Option<Box<T>>', '(T, T)'])
            U = rnd.choice(traits)
            ug = rnd.choice(['<u8>', '<i32>']) if U['g'] else ''
            name, through = f"{trait['n']}{generic} for {f}", f"<T as {U['n']}{ug}>"
            inner = {
                'Box<T>': f'{through}::id(&**self)', 'Rc<T>': f'{through}::id(&**self)',
                '&T': f'{through}::id(*self)', 'Option<Box<T>>': '"o"',
                '(T, T)': f'{through}::id(&self.0)',
            }[f]
            text = body(trait, name, f)
            text = text.replace(f'String::from("{name}")', f'format!("{name} [{{}}]", {inner})', 1)
            lines.append(f"impl<T: {U['n']}{ug}> {name} {{ {text} }}")
    vals = dict(val)
    vals.update(
        {
            'Z': 'Z', 'W<u8>': 'W(3u8)', 'E<i32>': 'E::A(4i32)', 'Box<u8>': 'Box::new(7u8)',
            'Box<i32>': 'Box::new(8i32)', 'Box<Z>': 'Box::new(Z)', 'Rc<Z>': 'Rc::new(Z)',
            '(u8, u8)': '(1u8, 2u8)', 'Box<Box<u8>>': 'Box::new(Box::new(7u8))',
            "&'static u8": '&9u8', '(Z, Z)': '(Z, Z)', 'Box<String>': 'Box::new(String::from("b"))',
        }
    )
    functions = []
    calls = []
    for j in range(8):
        trait = rnd.choice(traits)
        generic = rnd.choice(['<u8>', '<i32>', '<String>']) if trait['g'] else ''
        e = []
        q = f"<T as {trait['n']}{generic}>"
        e.append(f'{q}::id(&t)')
        if trait['ty']:
            e += [f'format!("{{:?}}", {q}::out(&t))', f'{q}::out(&t).name()']
        if trait['k']:
            e.append(f'({q}::K * 2 + 1).to_string()')
        if trait['dm']:
            e.append(f'{q}::twice(&t)')
        if trait['gm']:
            e.append(
                f"{q}::with(&t, "
                f"{rnd.choice(['1u8', 'Z', 'Box::new(2i32)', '(1u8, Z, ())', 'W(String::new())'])})"
            )
        if trait['st']:
            e.append(f'{q}::make()')
        if trait['sup']:
            S = [x for x in traits if x['n'] == trait['sup']][0]
            e += [f"<T as {S['n']}>::id(&t)"] if not S['g'] else []
        extra = rnd.choice(['', ' + Clone', ' + Debug'])
        shown = ', '.join(rnd.sample(e, min(len(e), 3)))
        bounds = f"{trait['n']}{generic}{extra}"
        functions.append(f'fn g{j}<T: {bounds}>(t: T) -> String {{ [{shown}].join(" ") }}')
        for t in rnd.sample(sorted(vals), 6):
            calls.append(f'    println!("g{j} {{}}", g{j}({vals[t]}));')
    for j in range(8):
        trait = rnd.choice(traits)
        generic = rnd.choice(['<u8>', '<i32>']) if trait['g'] else ''
        t = rnd.choice(sorted(vals))
        if trait['ty'] and (not generic):
            ot = f"<Out = {rnd.choice(['u8', 'i32', 'String'])}>"
        else:
            ot = ''
        if not trait['st'] and (not trait['k']) and (not trait['gm']):
            twice = 'd.twice()' if trait['dm'] else '0'
            calls.append(
                f"    {{ let d: Box<dyn {trait['n']}{generic or ot}> = Box::new({vals[t]}); "
                f'println!("d{j} {{}} {{}}", d.id(), {twice}); }}'
            )
        uses = [f'id(&{vals[t]})']
        uses += ['K'] if trait['k'] else []
        uses += ['make()'] if trait['st'] else []
        uses += [f'out(&{vals[t]}).name()'] if trait['ty'] else []
        use = f"<{t} as {trait['n']}{generic}>::{rnd.choice(uses)}"
        calls.append(f'    println!("s{j} {{}}", {use});')
    return (lines + functions, calls)


@topic("impls")
def impls(rnd: random.Random) -> Program:
    """generic traits with associated types, constants, defaults, blanket impls, and objects: which
    impl answers, or that none does"""
    return shown_calls(*impls_parts(rnd))


def auto_traits_text(rnd, n=7):
    lines = [
        '#![allow(warnings)]', 'use std::{rc::Rc,sync::{Arc,Mutex},cell::Cell,marker::PhantomData};'
    ]
    is_generic = [rnd.random() < 0.4 for _ in range(n)]

    def kind(i, d=0):
        k = rnd.randrange(12)
        if k < 6 and d < 3:
            j = rnd.randrange(n)
            a = '<' + kind(i, d + 2) + '>' if is_generic[j] else ''
            return rnd.choice(
                [
                    'Box<{}>', 'Vec<{}>', 'Option<Box<{}>>', 'Arc<{}>', 'Mutex<Option<Box<{}>>>',
                    'PhantomData<{}>', "&'static {}", '(Box<{}>, u8)',
                ]
            ).format(f'S{j}{a}')
        if k == 6 and is_generic[i]:
            return 'T'
        if k == 7:
            return rnd.choice(['u8', 'String', 'Box<dyn Fn() + Send + Sync>'])
        if k == 8 and rnd.random() < 0.35:
            return rnd.choice(
                ['Rc<u8>', 'Cell<u8>', '*const u8', 'Box<dyn Fn()>', 'Box<dyn Fn() + Send>']
            )
        return rnd.choice(['u8', 'u32', 'Vec<u8>'])
    for i in range(n):
        g = "<T: 'static>" if is_generic[i] else ''
        fs = ', '.join(
            (f'f{k}: {kind(i)}' for k in range(rnd.randrange(1, 4)))
        ) + (', p: PhantomData<T>' if is_generic[i] else '')
        lines.append(f'struct S{i}{g} {{ {fs} }}')
        if rnd.random() < 0.15:
            lines.append(
                f"unsafe impl{g} {rnd.choice(['Send', 'Sync'])} for "
                f"S{i}{('<T>' if is_generic[i] else '')} {{}}"
            )
        elif rnd.random() < 0.1 and is_generic[i]:
            lines.append(
                f"unsafe impl<T: 'static + {rnd.choice(['Sync', 'Send', 'Clone'])}> "
                f"{rnd.choice(['Send', 'Sync'])} for S{i}<T> {{}}"
            )
    lines.append(
        'struct W<T: ?Sized>(PhantomData<T>); trait N { fn s(&self) -> u8 { 0 } fn y(&self) -> '
        'u8 { 0 } } impl<T: ?Sized> N for W<T> {} impl<T: ?Sized + Send> W<T> { fn s(&self) -> '
        'u8 { 1 } } impl<T: ?Sized + Sync> W<T> { fn y(&self) -> u8 { 1 } }'
    )
    lines.append('fn main() {')
    for i in range(n):
        for a in ['u8', 'Cell<u8>', 'Rc<u8>'] if is_generic[i] else ['']:
            t = f'S{i}<{a}>' if a else f'S{i}'
            lines.append(
                f'print!("{{}}{{}} ", W::<{t}>(PhantomData).s(), W::<{t}>(PhantomData).y());'
            )
    lines.append('println!(); }')
    return '\n'.join(lines) + '\n'


@topic("auto_traits")
def auto_traits(rnd: random.Random) -> Program:
    """types that contain each other through pointers, cells, and collections: which of them are Send
    and Sync"""
    return Whole(auto_traits_text(rnd))


SENT = """\
#![allow(warnings)]
use std::future::Future;
use std::pin::Pin;
pub struct D(pub u32); impl Drop for D { fn drop(&mut self) {} }
pub async fn leaf(x: u32) -> u32 { x }
pub fn id<F: Future>(f: F) -> F { f }
pub fn send<F: Future + Send>(f: F) -> F { f }
pub fn local<'a, F: Future + 'a>(f: F) -> Pin<Box<dyn Future<Output = F::Output> + 'a>> { Box::pin(f) }
pub fn boxed<'a, F: Future + Send + 'a>(f: F) -> Pin<Box<dyn Future<Output = F::Output> + Send + 'a>> { Box::pin(f) }
pub trait Side: Sync + Sized { type Other: Side; fn other(self) -> Self::Other; fn value(&self) -> u32; }
pub struct Left(pub u32); pub struct Right(pub u32);
impl Side for Left { type Other = Right; fn other(self) -> Right { Right(self.0 + 1) } fn value(&self) -> u32 { self.0 } }
impl Side for Right { type Other = Left; fn other(self) -> Left { Left(self.0 * 2) } fn value(&self) -> u32 { self.0 } }
pub async fn both<T, S: Side>(t: T, s: &S) -> u32 { s.value() }
pub async fn kept<T>(t: T, x: u32) -> u32 { x }
"""

SENT_MAIN = """\
#![allow(warnings)]
use std::{future::Future, pin::pin, task::{Context, Poll, Waker}};
struct W<T>(T); trait N { fn sent(&self) -> u8 { 0 } } impl<T> N for W<T> {}
impl<T: Send> W<T> { fn sent(&self) -> u8 { 1 } }
fn run<F: Future<Output = u32>>(f: F) -> u32 {
    match pin!(f).poll(&mut Context::from_waker(Waker::noop())) { Poll::Ready(v) => v, _ => 0 } }
"""


class Sent:
    """Writes async code, and tells of each text whether its future is Send."""

    def __init__(self, rnd: random.Random):
        self.rnd = rnd
        self.functions: list[tuple[str, bool]] = []

    def wrapped(self, depth: int) -> tuple[str, bool]:
        """A future that a function with a bound gives back."""
        body, is_sent = self.body(depth)
        name = self.rnd.choice(["id", "id", "local", *["send", "boxed"] * is_sent])
        return f"{name}(async move {{ {body} }})", is_sent and name != "local"

    def future(self, depth: int) -> tuple[str, bool]:
        if depth < 3 and self.rnd.random() < 0.6:
            return self.wrapped(depth + 1)
        name, is_sent = self.rnd.choice([("leaf", True), *self.functions])
        return f"{name}(x % 7)", is_sent

    def body(self, depth: int = 0) -> tuple[str, bool]:
        rnd, lines, all_sent = self.rnd, ["let mut s = x;"], True
        for i in range(rnd.randrange(1, 4)):
            future, is_sent = self.future(depth)
            way = rnd.randrange(6)
            if way == 0:
                lines.append(f"for x in 0..2u32 {{ match {future}.await {{ 0 => {{}} v => s ^= v }} }}")
            elif way == 1:
                lines.append(f"let f = |x: u32| {future}; s ^= f(s).await ^ f({i}).await;")
            elif way == 2:
                kept, is_kept_sent = rnd.choice([
                    ("D(x)", True), ("std::cell::Cell::new(x)", True), ("&std::cell::Cell::new(x)", False),
                    ("std::rc::Rc::new(x)", False), ("std::sync::Arc::new(D(x))", True)])
                is_sent = is_sent and is_kept_sent
                lines.append(f"let k{i} = {kept}; s ^= {future}.await; drop(k{i});")
            else:
                lines.append(f"s = s.rotate_left(3) ^ {future}.await;")
            all_sent = all_sent and is_sent
        return " ".join([*lines, "s"]), all_sent

    def borrowed(self, name: str) -> tuple[str, bool]:
        """A function with a future that borrows a value of an associated type."""
        rnd = self.rnd
        first, is_sent = rnd.choice([("&x", True), ("&x", True), ("&s", True), ("x", True), ("(&x, &s)", True),
                                     ("&std::cell::Cell::new(x)", False)])
        kind, other = rnd.choice([("S::Other", "s"), ("S::Other", "s"), ("(S::Other, S)", "s.0"), ("(S::Other, S)", "s.1")])
        use = rnd.choice(["kept(|| {{ let _ = &one; }}, x).await", "kept(&one, x).await", "kept((&one, 1), x).await",
                          "{{ let mut one = std::pin::pin!(one); std::future::poll_fn(|c| one.as_mut().poll(c)).await }}",
                          "{{ let f = id(async {{ one.await }}); kept(|| {{ let _ = &f; }}, x).await }}", "one.await"]).format()
        value = "Left(x).other()" if kind == "S::Other" else "(Left(x).other(), Left(7))"
        return (f"async fn {name}_of<S: Side>(x: u32, s: {kind}) -> u32 {{ let k = {first.replace('&std', 'std')}; "
                f"let one = both({'&k' if 'Cell' in first else 'k'}, &{other}); let v = {use}; v ^ {other}.value() }}\n"
                f"pub async fn {name}(x: u32) -> u32 {{ {name}_of::<Left>(x, {value}).await }}"), is_sent

    def function(self, name: str) -> str:
        if self.rnd.random() < 0.3:
            text, is_sent = self.borrowed(name)
        elif self.rnd.random() < 0.5:
            body, is_sent = self.body()
            text = f"pub async fn {name}(x: u32) -> u32 {{ {body} }}"
        else:
            body, is_sent = self.wrapped(0)
            bound = " + Send" if is_sent and self.rnd.random() < 0.3 else ""
            text = f"pub fn {name}(x: u32) -> impl Future<Output = u32>{bound} {{ {body} }}"
        self.functions.append((name, is_sent))
        return text


@topic("sent_futures")
def sent_futures(rnd: random.Random) -> Program:
    """futures of other crates, with bounds and with values that they hold while they wait: which
    of them are Send, and their results"""
    sent = Sent(rnd)
    first = [sent.function(f"f{i}") for i in range(rnd.randrange(1, 5))]
    second = [sent.function(f"g{i}") for i in range(rnd.randrange(3))]
    calls = [f'println!("{name} {{}} {{}}", W({name}(3)).sent(), run({name}(5)));'
             for name, _ in rnd.sample(sent.functions, len(sent.functions))]
    return Crates("\n".join([
        "//# c0.rs extern edition=2024", SENT + "\n".join(first),
        "//# c1.rs extern edition=2024", "#![allow(warnings)]\nuse std::future::Future;\npub use c0::*;",
        *second, "//# main.rs", SENT_MAIN + "use c1::*;\nfn main() {", *calls, "}", ""]))


PARTS = """\
#![allow(warnings)]
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
struct Any<'t>(*const u8, &'t u8);
unsafe impl Send for Any<'_> {}
unsafe impl Sync for Any<'_> {}
impl Clone for Any<'_> { fn clone(&self) -> Self { Any(self.0, self.1) } }
struct Long<'t>(*const u8, &'t u8);
unsafe impl Send for Long<'static> {}
unsafe impl Sync for Long<'static> {}
impl Clone for Long<'static> { fn clone(&self) -> Self { Long(self.0, self.1) } }
struct Pair<'s, 't>(*const u8, &'s u8, &'t u8);
unsafe impl<'t> Send for Pair<'t, 't> {}
unsafe impl<'s, 't: 's> Sync for Pair<'s, 't> {}
impl<'s: 't, 't> Clone for Pair<'s, 't> { fn clone(&self) -> Self { Pair(self.0, self.1, self.2) } }
struct Bound<'t, T: 't>(*const u8, &'t T);
unsafe impl<'t, T: Sync + 't> Send for Bound<'t, T> {}
unsafe impl<'t, T: Sync + 'static> Sync for Bound<'t, T> {}
#[derive(Clone)] struct In<'t, T>(u8, T, PhantomData<&'t u8>);
#[derive(Clone)] enum Or<'t, T> { A, B(T, &'t u8), C { next: Option<Box<Or<'t, T>>> } }
#[derive(Clone)] struct Here<'t, T>(Option<Box<There<'t, T>>>, T);
#[derive(Clone)] struct There<'t, T>(&'t u8, Vec<Here<'t, T>>);
async fn wait() {}
fn send<T: Send>(t: T) {}
fn sync<T: Sync>(t: T) {}
fn clone<T: Clone>(t: T) {}
"""


# A future with a value of a type whose impl relates lifetimes is not `Send` with rustc (#3684).
@topic("parts", accepts_item=lambda item: "Bound<" in item and "wait()" in item)
def parts(rnd: random.Random) -> Program:
    """impls of Send, Sync, and Clone that are for one lifetime or relate several, and values that
    have parts of these types, among them closures and futures: which of them have the trait"""
    life = lambda: rnd.choice(["'a", "'a", "'b", "'static", "'static"])

    def some(depth: int) -> str:
        if depth == 0 or rnd.random() < 0.25:
            leaf = rnd.choice(["Any<{}>", "Long<{}>", "Long<{}>", "Pair<{}, {}>", "Pair<{}, {}>", "&{} u8", "u8", "T"])
            return leaf.format(life(), life())
        of = rnd.choice(
            ["({}, {})", "({}, {})", "[{}; 2]", "In<@, {}>", "Or<@, {}>", "Here<@, {}>", "There<@, {}>", "Option<{}>", "Vec<{}>", "Box<{}>", "Arc<{}>", "Mutex<{}>"]
            + ["PhantomData<{}>", "Rc<{}>", "&@ {}", "Cell<{}>", "Bound<@, {}>", "(u8, {})"]
        )
        return re.sub("@", lambda _: life(), of.format(some(depth - 1), some(depth - 1)))

    items = []
    while len(items) < 120:
        bound = rnd.choice(["T", "T: Send", "T: Sync + Send", "T: Clone", "T: Send + Clone", "T: Send + Sync + 'static"])
        value = rnd.choice(
            ["x", "x", "(x, 1)", "Some(x)", "[x]", "Box::new(x)", "move || { let y = &x; }", "|| { let y = &x; }", "|n: u8| x"]
            + ["async move { let y = &x; }", "async move { let y = x; wait().await; let z = y; }", "async { let y = &x; wait().await; }"]
            + ["async move { let y = Long(&1, &1); wait().await; let z = (y, x); }"]
        )
        to = rnd.choice(["send", "send", "sync", "clone"])
        items.append(f"mod m{len(items)} {{ use super::*; fn f<'a, 'b, {bound}>(x: {some(rnd.randint(0, 2))}) {{ {to}({value}) }} }}")
    return Parts(PARTS, items, is_strict=True)


CALLS = """\
#![allow(warnings)]
trait Names { type Name: Copy; }
#[derive(Clone, Copy)] struct Of<'t, T>(&'t u8, T);
fn forever<T: 'static>(t: T) {}
fn during<'t, T: 't>(t: T, of: &'t u8) {}
fn once<R>(f: impl FnOnce() -> R) -> R { f() }
fn twice<R>(f: impl Fn() -> R) -> R { f(); f() }
fn known<'t, T: 't>(t: T, of: &'t u8) -> impl Copy + 't { 1u8 }
fn hidden<T>(t: T) -> impl Copy { 1u8 }
fn made<T: Copy>(t: T) -> impl Fn() { move || { let u = t; } }
fn lent<T: Copy>(t: T) -> impl AsyncFn() { async move || { let u = t; } }
async fn wait() {}
"""


@topic("calls")
def calls(rnd: random.Random) -> Program:
    """closures and async closures that are called where they are written, by a variable, and by a
    function that takes or borrows them, with captures of all kinds of types whose lifetimes the
    body needs, and futures that are used later"""
    items = []
    while len(items) < 120:
        bound = rnd.choice(["Copy", "Copy", "Copy + 'a", "Copy + 'b", "Copy + 'static"])
        kind = rnd.choice(["T", "T", "N::Name", "&'a u8", "&'b u8", "&'a T", "Of<'a, u8>", "Of<'b, T>", "u8"])
        value = rnd.choice(["x", "x", "known(x, a)", "known(x, b)", "hidden(x)", "Some(x)", "Of(a, x)", "(a, b)"])
        needs = rnd.choice(["forever(v)", "forever(v)", "during(v, a)", "during(v, b)", "during(v, &1)", "let u = v;", "let u = &v;"])
        move = rnd.choice(["", "move "])
        if rnd.random() < 0.55:
            closure = f"{move}|| {{ {needs} }}"
            use = rnd.choice(
                ["({0})();", "({0})();", "let c = {0}; c();", "once({0});", "let c = {0}; once(c);", "twice({0});", "(&{0})();"]
                + ["let c = &{0}; c(); once(c);", "once(|| ({0})());", "made(v)();", "once(made(v));"]
            )
            head = "fn"
        else:
            closure = f"async {move}|| {{ {needs} {rnd.choice(['', 'wait().await;'])} }}".replace(") }", "); }").replace(") wait", "); wait")
            use = rnd.choice(
                ["({0})().await;", "let f = ({0})(); f.await;", "let c = {0}; c().await;", "let c = {0}; let f = c(); f.await;"]
                + ["let f = {{ let c = {0}; c() }}; f.await;", "let f = Box::pin(({0})()); f.await;", "let f = async {{ ({0})().await; }}; f.await;"]
                + ["let f = lent(v)(); f.await;", "lent(v)().await;", "let c = {0}; let f = c(); drop(c); f.await;"]
            )
            head = "async fn"
        items.append(
            f"{head} f{len(items)}<'a, 'b, T: {bound}, N: Names>(x: {kind}, a: &'a u8, b: &'b u8) "
            f"{{ let v = {value}; {use.format(closure)} }}"
        )
    return Parts(CALLS, items, is_strict=True)


TEMPORARIES = """\
#![allow(warnings)]
use std::alloc::{AllocError, Allocator, Global, Layout};
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::ptr::NonNull;
use std::task::{Context, Poll, Waker};
thread_local! { static LOG: RefCell<String> = const { RefCell::new(String::new()) };
    static NEXT: Cell<u32> = const { Cell::new(0) }; static BITS: Cell<u64> = const {
    Cell::new(0) }; }
fn log(s: &str) { LOG.with(|l| l.borrow_mut().push_str(s)); }
fn bit() -> bool { BITS.with(|b| { let v = b.get(); b.set(v.rotate_right(1)); v & 1 == 1 }) }
struct D(u32);
impl Drop for D { fn drop(&mut self) { log(&format!("~{} ", self.0)); } }
fn mk() -> D { let n = NEXT.with(|c| { c.set(c.get() + 1); c.get() }); log(&format!("+{n} "));
    D(n) }
impl D { fn id(&self) -> &D { self } fn n(&self) -> u32 { self.0 } fn eat(self, o: D) -> D {
    log("eat "); o } fn with(&self, n: u32) -> u32 { log("with "); n } }
struct P { a: D, b: D, n: u32 }
enum E { A(D, D), B(D), C }
struct W { d: D }
impl std::ops::Deref for W { type Target = D; fn deref(&self) -> &D { &self.d } }
struct A(D);
unsafe impl Allocator for A {
    fn allocate(&self, l: Layout) -> Result<NonNull<[u8]>, AllocError> { log("new "); Global.allocate(l) }
    unsafe fn deallocate(&self, p: NonNull<u8>, l: Layout) { log("free "); unsafe { Global.deallocate(p, l) } } }
fn two(a: D, b: D) -> D { log("two "); if bit() { a } else { b } }
fn num(a: &D, n: u32) -> u32 { log("num "); a.0 + n }
fn opt() -> Option<D> { if bit() { Some(mk()) } else { None } }
fn en() -> E { if bit() { E::A(mk(), mk()) } else if bit() { E::B(mk()) } else { E::C } }
fn small() -> u32 { if bit() { 1 } else { 2 } }
fn try_n() -> Option<u32> { if bit() { Some(small()) } else { None } }
struct Y(bool, D);
impl Future for Y { type Output = u32; fn poll(mut self: Pin<&mut Self>,
    _: &mut Context<'_>) -> Poll<u32> { if self.0 { Poll::Ready(1) } else { self.0 = true;
    log("w "); Poll::Pending } } }
fn y() -> Y { let b = bit(); Y(b, mk()) }
"""


class Temporaries:
    def __init__(self, rnd, is_async):
        self.rnd = rnd
        self.is_async = is_async
        self.variables = []
        self.count = 0
        self.loops = 0
        self.budget = 26

    def fresh(self, p='v'):
        self.count += 1
        return f'{p}{self.count}'

    def pick(self):
        return self.rnd.choice(self.variables) if self.variables else None

    def live(self, t):
        return [v for v in self.variables if v[1] == t and v[2]]

    def loud(self, n):
        self.budget -= 1
        rnd = self.rnd
        c = rnd.random()
        if n <= 0 or self.budget < 0 or c < 0.22:
            return 'mk()'
        if c < 0.34:
            l = [v for v in self.live('D') if v[3] == self.loops]
            if l:
                v = rnd.choice(l)
                v[2] = False
                return v[0]
            return 'mk()'
        if c < 0.46:
            return f'two({self.loud(n - 1)}, {self.loud(n - 1)})'
        if c < 0.54:
            return f'{self.loud(n - 1)}.eat({self.loud(n - 1)})'
        if c < 0.6:
            return (
                f"P {{ b: {self.loud(n - 1)}, a: {self.loud(n - 1)}, n: {self.number(n - 1)} "
                f"}}.{rnd.choice('ab')}"
            )
        if c < 0.66:
            return f'({self.loud(n - 1)}, {self.number(n - 1)}).0'
        if c < 0.72:
            return (
                f"P {{ a: {self.loud(n - 1)}, ..P {{ a: {self.loud(n - 1)}, b: mk(), n: "
                f"{self.number(n - 1)} }} }}.{rnd.choice('ab')}"
            )
        if c < 0.8:
            return self.branch(n, self.loud)
        if c < 0.88:
            return self.block(n, self.loud)
        if c < 0.93:
            if rnd.random() < 0.5:
                return f'*Box::new({self.loud(n - 1)})'
            return f'*Box::new_in({self.loud(n - 1)}, A({self.loud(n - 1)}))'
        if c < 0.97:
            return f'opt().unwrap_or_else(|| mk())'
        return f'match en() {{ E::A(x, _) => x, E::B(x) => x, E::C => {self.loud(n - 1)} }}'

    def number(self, n):
        self.budget -= 1
        rnd = self.rnd
        c = rnd.random()
        if n <= 0 or self.budget < 0 or c < 0.15:
            return rnd.choice(['small()', '1', 'mk().0'])
        if c < 0.27:
            return f'num({self.ref(n - 1)}, {self.number(n - 1)})'
        if c < 0.36:
            return f'({self.number(n - 1)} + {self.number(n - 1)})'
        if c < 0.44:
            return f'{self.loud(n - 1)}.id().with({self.number(n - 1)})'
        if c < 0.56:
            return self.exit(n)
        if c < 0.66 and self.is_async:
            return 'y().await'
        if c < 0.72:
            return self.branch(n, self.number)
        if c < 0.79:
            return self.block(n, self.number)
        if c < 0.86:
            return (
                f'[{self.number(n - 1)}, {self.number(n - 1)}, 3][({self.number(n - 1)} % 3) as '
                f'usize]'
            )
        if c < 0.93:
            return f'({self.cond(n - 1)}) as u32'
        return f'{self.loud(n - 1)}.0'

    def exit(self, n):
        c = self.rnd.random()
        if c < 0.55:
            return 'try_n()?'
        if c < 0.75 and self.loops:
            return '(if bit() { break } else { 1 })'
        if c < 0.85 and self.loops:
            return '(if bit() { continue } else { 1 })'
        return '(if bit() { return None } else { 2 })'

    def ref(self, n):
        l = self.live('D')
        if l and self.rnd.random() < 0.4:
            return '&' + self.rnd.choice(l)[0]
        return self.rnd.choice(
            [
                f'&{self.loud(n)}', f'{self.loud(n)}.id()', f'&({self.loud(n)}, 1).0',
                f'&W {{ d: {self.loud(n)} }}', f'&*Box::new_in({self.loud(n)}, A(mk()))',
            ]
        )

    def cond(self, n):
        c = self.rnd.random()
        if n <= 0 or c < 0.3:
            return self.rnd.choice(['bit()', 'small() == 1', 'mk().0 % 2 == 0'])
        if c < 0.6:
            return f"{self.cond(n - 1)} {self.rnd.choice(['&&', '&&'])} {self.cond(n - 1)}"
        if c < 0.75:
            return f'({self.cond(n - 1)} || {self.cond(n - 1)})'
        return f'{self.number(n - 1)} == {self.number(n - 1)}'

    def scoped(self, f):
        keep = [list(v) for v in self.variables]
        o = self.variables
        self.variables = [list(v) for v in self.variables]
        t = f()
        moved = [v[2] for v in self.variables[:len(o)]]
        self.variables = o
        return (t, moved)

    def join(self, ms):
        for i, v in enumerate(self.variables):
            v[2] = v[2] and all((m[i] for m in ms))

    def branch(self, n, f):
        rnd = self.rnd
        c = rnd.random()
        if c < 0.4:
            q = self.cond(n - 1)
            a, m1 = self.scoped(lambda: self.body(n - 1, f))
            b, m2 = self.scoped(lambda: self.body(n - 1, f))
            self.join([m1, m2])
            return f'if {q} {{ {a} }} else {{ {b} }}'
        if c < 0.6:

            def then():
                self.variables.append(['x', 'D', True, self.loops])
                t = self.body(n - 1, f)
                self.variables = [
                    v
                    for v in self.variables
                    if v[0] != 'x' or v is not self.variables[-1]
                ]
                return t
            q = rnd.choice(
                [
                    'let Some(x) = opt()', 'let E::B(x) = en()', 'let Some(x) = opt() && bit()',
                    'bit() && let Some(x) = opt()', f'let (x, 1) = ({self.loud(n - 1)}, small())',
                ]
            )
            a, m1 = self.scoped(then)
            b, m2 = self.scoped(lambda: self.body(n - 1, f))
            self.join([m1, m2])
            return f'if {q} {{ {a} }} else {{ {b} }}'
        arms = rnd.choice(
            [
                ('en()', ['E::A(x, _)', 'E::A(_, x)', 'E::B(ref x)', '_']),
                ('en()', ['E::A(x, z)', 'E::B(x)', 'E::C']),
                ('opt()', ['Some(x) if bit()', 'Some(ref x)', 'None']),
                (
                    '(opt(), opt())',
                    [
                        '(Some(x), None) | (None, Some(x))', '(Some(x), Some(z)) if small() == 1',
                        '_',
                    ],
                ),
                (self.loud(n - 1), ['x if x.0 % 2 == 0', 'D(1)', '_']),
                (self.ref(n - 1), ['x if x.n() % 2 == 1', '_']),
            ]
        )
        if rnd.random() < 0.45:
            arms = rnd.choice(
                [
                    ('small()', ['1 if ?', '2 if ?', '_']),
                    ('opt()', ['Some(x) if ?', 'None if ?', '_']),
                    ('en()', ['E::A(x, _) if ?', 'E::B(x) if ?', '_']),
                    ('(small(), opt())', ['(1, Some(x)) if ?', '(_, None) if ?', '(_, ref x)']),
                ]
            )
        out = []
        ms = []
        for p in arms[1]:
            y = '?' in p
            if y:
                p = p.replace('?', self.guard(n - 1))
            y = y and 'y' in p.split(' if ', 1)[1].replace('y()', '')

            def then():
                own = ['y', 'D', True, self.loops]
                if y:
                    self.variables.append(own)
                t = self.body(n - 1, f)
                self.variables = [v for v in self.variables if v is not own]
                return t
            t, m = self.scoped(then)
            out.append(f'{p} => {{ {t} }}')
            ms.append(m)
        self.join(ms)
        return f"match {arms[0]} {{ {' '.join(out)} }}"

    def guard(self, n):
        rnd = self.rnd
        if rnd.random() < 0.7:
            q = [
                rnd.choice(
                    [
                        'let Some(y) = opt()', 'let E::B(y) = en()',
                        f'let (y, 1) = ({self.loud(n - 1)}, small())', 'let Some(ref y) = opt()',
                    ]
                )
            ]
        else:
            q = []
        q = [self.cond(n - 1) for _ in range(rnd.choice([0, 0, 1, 1, 2]))] + q
        q = [
            x if not x.startswith('let') and '||' not in x else x
            for x in q
        ] + [self.cond(0) for _ in range(rnd.choice([0, 0, 1]))]
        return ' && '.join((f'({x})' if not x.startswith('let') else x for x in q)) or 'bit()'

    def body(self, n, f):
        t = ''.join((self.stmt(n) for _ in range(self.rnd.choice([0, 0, 1, 1, 2]))))
        return t + f(n)

    def block(self, n, f):
        t, m = self.scoped(lambda: self.body(n - 1, f))
        self.join([m])
        return f'{{ {t} }}'

    def stmt(self, n):
        self.budget -= 1
        rnd = self.rnd
        c = rnd.random()
        if self.budget < 0:
            return 'log("- "); '
        if c < 0.22:
            e = self.loud(n)
            v = self.fresh()
            self.variables.append([v, 'D', True, self.loops])
            return f"let {('mut ' if rnd.random() < 0.4 else '')}{v} = {e}; ".replace(
                'let mut', 'let mut'
            )
        if c < 0.3:
            e = self.ref(n)
            v = self.fresh('r')
            if not e.endswith('.id()'):
                return f'let {v} = {e}; log("r "); let _ = {v}.0; '
            return f'{e}.n(); '
        if c < 0.36:
            return f'let _ = {self.loud(n)}; '
        if c < 0.42:
            return f'let ({self.fresh()}, _) = ({self.loud(n)}, {self.loud(n)}); '
        if c < 0.48:
            v = self.fresh()
            e = self.loud(n)
            self.variables.append([v, 'D', True, self.loops])
            return f'let {v}; {v} = {e}; '
        if c < 0.54:
            v = self.fresh()
            q = self.cond(1)
            a = self.loud(n)
            return f'let {v}; if {q} {{ {v} = {a}; }} '
        if c < 0.6:
            v = self.fresh()
            return f'let Some({v}) = opt() else {{ {self.stmt(n - 1)} return None }}; '
        if c < 0.66:
            return (
                f'let P {{ a: {self.fresh()}, .. }} = P {{ a: {self.loud(n)}, b: {self.loud(n)}, '
                f'n: {self.number(n)} }}; '
            )
        if c < 0.72:
            v = self.fresh('m')
            return f'let mut {v} = {self.loud(n)}; {v} = {self.loud(n)}; '
        if c < 0.8:
            self.loops += 1
            t, m = self.scoped(
                lambda: ''.join((self.stmt(n - 1) for _ in range(rnd.choice([1, 2]))))
            )
            self.loops -= 1
            k = self.fresh('i')
            return f'for {k} in 0..2 {{ {t} }} '
        if c < 0.86:
            l = self.live('D')
            l = [v for v in l if v[3] == self.loops]
            if l:
                v = rnd.choice(l)
                v[2] = False
                q = rnd.random() < 0.5
                return f'if bit() {{ drop({v[0]}); }} ' if q else f'drop({v[0]}); '
        if c < 0.93:
            return f'{self.number(n)}; '
        return f'{self.loud(n)}; '


@topic("temporaries")
def temporaries(rnd: random.Random) -> Program:
    """expressions with temporary values, and exits from inside of them by `?`, `break`, and `return`
    in plain and in async functions: when each temporary value is dropped"""
    functions, calls = [], []
    for i in range(12):
        is_async = rnd.random() < 0.5
        writer = Temporaries(rnd, is_async)
        body = "".join(writer.stmt(3) for _ in range(rnd.randint(2, 4)))
        last = writer.number(2) if rnd.random() < 0.5 else f"num({writer.ref(1)}, {writer.number(1)})"
        prefix = "async " if is_async else ""
        functions.append(f"{prefix}fn f{i}(p: D, q: D) -> Option<u32> {{ {body}Some({last}) }}")
        run = "polled" if is_async else "called"
        calls.append(f'{run}("f{i}", |p, q| f{i}(p, q));')
    return Parts(TEMPORARIES + TEMPORARIES_RUN, functions, calls)


LAYOUTS = """\
#![allow(dead_code, unused_variables, unreachable_code, unreachable_patterns, overflowing_literals)]
use std::{cmp::Ordering, convert::Infallible, fmt::Debug, marker::PhantomData};
use std::{mem::{discriminant, offset_of}, num::*, time::Duration};
fn f1(x: u8) -> u8 { x + 1 }
#[derive(Clone, Copy)] struct F(fn(u8) -> u8);
impl Debug for F {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "F{}", (self.0)(1)) }
}
impl PartialEq for F { fn eq(&self, o: &F) -> bool { (self.0)(1) == (o.0)(1) } }
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(align(2))] struct A2(u8);
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(align(16))] struct A16(u8);
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(align(8))] struct Al8;
fn at<T, U>(whole: &T, part: &U) -> usize { part as *const U as usize - whole as *const T as usize }
#[inline(never)] fn pass<T>(x: T) -> T { x }
#[inline(never)] fn try_value<T: Copy + Debug + PartialEq>(all: &[T], v: T) {
    println!("  {v:?}");
    let (some, none) = (pass(Some(v)), pass(None::<Option<T>>));
    let (more, other) = (pass(Some(some)), pass(Some(None::<T>)));
    let is_same = matches!(more, Some(Some(x)) if x == v);
    println!("  {} {is_same} {} {}", some == Some(v), matches!(other, Some(None)), none.is_none());
    let (a, b) = (pass(Ok::<T, u8>(v)), pass(Err::<T, u8>(7)));
    let is_ok = matches!(a, Ok(x) if x == v);
    println!("  {is_ok} {} {:?}", matches!(b, Err(7)), pass((1u8, v, 2u16)));
    let same = |x: &T| (discriminant(x) == discriminant(&v), *x == v);
    println!("  {:?}", all.iter().map(same).collect::<Vec<_>>());
}
"""


class Layouts:
    """Declares types, and knows some values of each. Fields are a pair: whether they have names,
    and their types. None is for a unit."""

    DERIVED = "#[derive(Debug, Clone, Copy, PartialEq)] "
    LEAVES = (
        ["bool"] * 6 + ["char"] * 3 + ["u8"] * 5 + ["i8"] * 2 + ["u16"] * 3 + ["u32"] * 2
        + ["u64"] * 2 + ["i16", "i32", "i64", "usize", "u128", "i128", "f32", "f64", "()"]
        + ["NonZeroU8", "NonZeroU8", "NonZeroI16", "NonZeroU32", "NonZeroU64", "NonZeroU128"]
        + ["&'static u8"] * 3 + ["&'static str"] * 2 + ["F", "Ordering", "Ordering", "Infallible"]
        + ["PhantomData<u64>", "[u64; 0]", "A2", "A16", "Al8", "Duration"]
    )
    # Not to be used in constant patterns.
    WITHOUT_PATTERNS = ("F", "f32", "f64", "Duration")
    VALUES = {
        "bool": ["true", "false"], "char": ["'a'", "'\\0'", "'\\u{10ffff}'", "'\\u{d7ff}'"],
        "f32": ["1.5f32", "-0.25f32", "0.0f32"], "f64": ["2.5f64", "-1e300f64", "0.0f64"],
        "()": ["()"], "&'static u8": ["&7u8", "&9u8"], "&'static str": ['"x"', '"yes"', '""'],
        "F": ["F(f1)"], "Ordering": ["Ordering::Less", "Ordering::Equal", "Ordering::Greater"],
        "PhantomData<u64>": ["PhantomData"], "[u64; 0]": ["[]"], "A2": ["A2(3)"],
        "A16": ["A16(5)"], "Al8": ["Al8"], "Duration": ["Duration::new(5, 999_999_999)"],
        "Infallible": [],
    }

    def __init__(self, rnd: random.Random):
        self.rnd = rnd
        # The parts of each declared type: ("struct", fields) or ("enum", [(name, fields)...]).
        self.declared: dict[str, tuple] = {}
        self.generic: dict[str, tuple] = {}

    def type(self, depth: int = 0, parameters: list[str] | None = None) -> str:
        draw, inner = self.rnd.random(), lambda: self.type(depth + 1, parameters)
        if parameters and draw < 0.45:
            return self.rnd.choice(parameters)
        if depth > 2 or draw < 0.55:
            return self.rnd.choice(self.LEAVES)
        if draw < 0.68 and self.declared:
            return self.rnd.choice(list(self.declared))
        if draw < 0.76 and self.generic:
            name = self.rnd.choice(list(self.generic))
            return f"{name}<{', '.join(inner() for _ in self.generic[name][0])}>"
        if draw < 0.86:
            return f"Option<{inner()}>"
        if draw < 0.94:
            return f"({', '.join(inner() for _ in range(self.rnd.randrange(2, 4)))})"
        return f"[{inner()}; {self.rnd.randrange(1, 3)}]"

    @staticmethod
    def arguments(text: str) -> list[str]:
        """The parts between the outermost brackets of a type."""
        parts, depth, start = [], 0, 0
        for i, c in enumerate(text):
            depth += (c in "<([") - (c in ">)]")
            if c == "," and depth == 0:
                parts.append(text[start:i].strip())
                start = i + 1
        return [*parts, text[start:].strip()]

    def parts_of(self, kind: str) -> tuple | None:
        """What a declared type consists of, with the arguments of a generic one."""
        if kind in self.declared:
            return self.declared[kind]
        name, _, rest = kind.partition("<")
        if name not in self.generic:
            return None
        parameters, (shape, data) = self.generic[name]
        given = dict(zip(parameters, self.arguments(rest[:-1])))

        def filled(fields):
            if fields is None:
                return None
            pattern = r"\b[TU]\b"
            return fields[0], [re.sub(pattern, lambda m: given[m[0]], t) for t in fields[1]]

        if shape == "struct":
            return shape, filled(data)
        return shape, [(variant, filled(fields)) for variant, fields in data]

    def value(self, kind: str) -> str | None:
        """A value of the type, or None if there is none."""
        rnd = self.rnd
        if kind in self.VALUES:
            return rnd.choice(self.VALUES[kind]) if self.VALUES[kind] else None
        if number := re.fullmatch(r"([iu])(8|16|32|64|128|size)", kind):
            bits = 64 if number[2] == "size" else int(number[2])
            low, high = limits(bits, number[1] == "i")
            return f"({rnd.choice([low, high, 0, 1, rnd.randint(low, high)])}{kind})"
        if number := re.fullmatch(r"NonZero([IU])(\d+)", kind):
            bits = int(number[2])
            high = (1 << bits - (number[1] == "I")) - 1
            return f"{kind}::new({rnd.choice([1, high, rnd.randint(1, high)])}).unwrap()"
        if kind.startswith("Option<"):
            inner = self.value(kind[7:-1])
            return "None" if inner is None or rnd.random() < 0.35 else f"Some({inner})"
        if kind[0] == "(":
            parts = [self.value(part) for part in self.arguments(kind[1:-1])]
            return None if None in parts else f"({', '.join(parts)})"
        if kind[0] == "[":
            element, _, count = kind[1:-1].rpartition("; ")
            parts = [self.value(element) for _ in range(int(count))]
            return None if None in parts else f"[{', '.join(parts)}]"
        shape, data = self.parts_of(kind)
        if shape == "struct":
            return self.built(kind.partition("<")[0], data)
        known = [self.built(f"{kind.partition('<')[0]}::{name}", fields) for name, fields in data]
        return rnd.choice([value for value in known if value] or [None])

    def built(self, name: str, fields: tuple | None) -> str | None:
        if fields is None:
            return name
        values = [self.value(kind) for kind in fields[1]]
        if None in values:
            return None
        if fields[0]:
            return f"{name} {{ {', '.join(f'f{i}: {v}' for i, v in enumerate(values))} }}"
        return f"{name}({', '.join(values)})"

    def has_patterns(self, kind: str) -> bool:
        """Whether a constant of this type can be a pattern."""
        if kind in self.WITHOUT_PATTERNS:
            return False
        if kind.startswith("Option<"):
            return self.has_patterns(kind[7:-1])
        if kind[0] == "(" and kind != "()":
            return all(self.has_patterns(part) for part in self.arguments(kind[1:-1]))
        if kind[0] == "[":
            return self.has_patterns(kind[1:-1].rpartition("; ")[0])
        if (parts := self.parts_of(kind)) is None:
            return True
        lists = [parts[1]] if parts[0] == "struct" else [fields for _, fields in parts[1]]
        return all(self.has_patterns(kind) for fields in lists if fields for kind in fields[1])

    @staticmethod
    def written(fields: tuple | None) -> str:
        if fields is None:
            return ""
        if fields[0]:
            return f" {{ {', '.join(f'f{i}: {kind}' for i, kind in enumerate(fields[1]))} }}"
        return f"({', '.join(fields[1])})"

    def fields(self, counts: list[int], parameters: list[str] | None = None) -> tuple:
        kinds = [self.type(1 if parameters else 0, parameters) for _ in range(self.rnd.choice(counts))]
        return self.rnd.random() < 0.5, kinds

    def generic_type(self, name: str) -> str:
        rnd, parameters = self.rnd, ["T", "U"][: self.rnd.randrange(1, 3)]
        head = f"{name}<{', '.join(parameters)}>"
        is_struct = rnd.random() < 0.5
        data = [("", self.fields([1, 2, 3, 4], parameters))]
        if not is_struct:
            some = [self.fields([1, 2, 3, 4], parameters) if rnd.random() < 0.65 else None
                    for _ in range(rnd.randrange(1, 6))]
            data = [(f"V{i}", fields) for i, fields in enumerate(some)]
        # Every parameter has to be used.
        text = " ".join(kind for _, fields in data if fields for kind in fields[1])
        unused = [p for p in parameters if not re.search(rf"\b{p}\b", text)]
        if is_struct:
            data[0][1][1].extend(unused)
            self.generic[name] = (parameters, ("struct", data[0][1]))
            end = "" if data[0][1][0] else ";"
            return f"{self.DERIVED}struct {head}{self.written(data[0][1])}{end}"
        if unused:
            data.append((f"V{len(data)}", (False, unused)))
        self.generic[name] = (parameters, ("enum", data))
        variants = ", ".join(variant + self.written(fields) for variant, fields in data)
        return f"{self.DERIVED}enum {head} {{ {variants} }}"

    def struct(self, name: str) -> str:
        rnd = self.rnd
        fields = None if rnd.random() < 0.05 else self.fields([0, 1, 2, 3, 4, 5, 6])
        forms = ["C", "align(8)", "align(32)", "C, align(4)"]
        form = f"#[repr({rnd.choice(forms)})] " if rnd.random() < 0.3 else ""
        self.declared[name] = ("struct", fields)
        end = "" if fields and fields[0] else ";"
        return f"{self.DERIVED}{form}struct {name}{self.written(fields)}{end}"

    def enum(self, name: str) -> str:
        rnd, count = self.rnd, self.rnd.choice([1, 1, 2, 2, 2, 3, 3, 4, 5, 6, 9])
        has_units = rnd.random() < 0.25
        data = [(f"V{i}", None if has_units or rnd.random() < 0.35 else self.fields([0, 1, 1, 1, 1, 2, 2, 3, 4]))
                for i in range(count)]
        is_plain = all(fields is None for _, fields in data)
        form, numbers = "", [""] * count
        if rnd.random() < 0.4:
            ranges = {"u8": (0, 255), "C": (-(2**31), 2**31 - 1), "i16": (-(2**15), 2**15 - 1),
                      "u64": (0, 2**61), "align(8)": (-128, 127), "i128": (-(2**61), 2**61)}
            if not is_plain:
                ranges["C, u8"] = (0, 255)
            kind = rnd.choice(list(ranges))
            form, limits = f"#[repr({kind})] ", ranges[kind]
            if is_plain:
                numbers = [f" = {n}" for n in rnd.sample(range(*limits), count)]
        elif is_plain and rnd.random() < 0.5:
            limits = rnd.choice([(-128, 127), (0, 255), (-40000, 40000), (0, 2**40)])
            numbers = [f" = {n}" for n in rnd.sample(range(*limits), count)]
        self.declared[name] = ("enum", data)
        variants = [v + self.written(fields) + n for (v, fields), n in zip(data, numbers)]
        return f"{self.DERIVED}{form}enum {name} {{ {', '.join(variants)} }}"

    def functions_of(self, name: str) -> list[str]:
        """What shows the places of an enum's fields, and finds a variant."""
        data, arms = self.declared[name][1], []
        for i, (variant, fields) in enumerate(data):
            names = [f"x{j}" for j in range(len(fields[1]))] if fields else []
            pattern = "" if fields is None else f"({', '.join(names)})"
            if fields and fields[0]:
                pattern = f" {{ {', '.join(f'f{j}: x{j}' for j in range(len(names)))} }}"
            places = ", ".join([str(i), *(f"at(e, {x})" for x in names)])
            arms.append(f"{name}::{variant}{pattern} => vec![{places}]")
        some = self.rnd.sample(range(len(data)), self.rnd.randint(0, len(data)))
        rest = [] if len(some) == len(data) else ["_ => 99"]
        ends = {None: "", True: " { .. }", False: "(..)"}
        found = [f"{name}::{data[i][0]}{ends[data[i][1] and data[i][1][0]]} => {i}" for i in some]
        never = "#[inline(never)] fn"
        functions = [
            f"{never} places_{name}(e: &{name}) -> Vec<usize> {{ match e {{ {', '.join(arms)} }} }}",
            f"{never} some_{name}(e: {name}) -> usize {{ match e {{ {', '.join(found + rest)} }} }}",
        ]
        if all(fields is None for _, fields in data):
            functions.append(f"{never} number_{name}(e: {name}) -> i64 {{ e as i64 }}")
        return functions

    def shown(self, name: str) -> tuple[list[str], list[str]]:
        """Items for a declared type, and what `main` prints about it."""
        (shape, data), items = self.declared[name], []
        inside = ("", f"Option<{name}>", f"Option<Option<{name}>>", f"Result<{name}, u8>",
                  f"Option<(u8, {name})>")
        sizes = ", ".join(f"size_of::<{kind or name}>()" for kind in inside)
        body = [f'println!("{name} {{}} {{:?}}", align_of::<{name}>(), [{sizes}]);']
        if shape == "struct" and data and data[1]:
            offsets = [f"offset_of!({name}, {'f' if data[0] else ''}{i})" for i in range(len(data[1]))]
            body.append(f'println!("  at {{:?}}", [{", ".join(offsets)}]);')
        if shape == "enum":
            items += self.functions_of(name)
        values = [value for value in (self.value(name) for _ in range(5)) if value]
        if not values:
            return items, body
        body += [f"let vs = pass([{', '.join(values)}]);", "for v in vs { try_value(&vs, v); }"]
        if shape == "enum":
            body.append(f'for v in vs {{ println!("  {{:?}} {{}}", places_{name}(&v), some_{name}(pass(v))); }}')
            if all(fields is None for _, fields in data):
                body.append(f'for v in vs {{ println!("  {{}}", number_{name}(v)); }}')
        items += [f"const C{name}: {name} = {self.rnd.choice(values)};",
                  f"static S{name}: Option<{name}> = Some(C{name});",
                  f"static N{name}: [Option<{name}>; 2] = [None, S{name}];"]
        body.append(f'println!("  {{:?}} {{:?}} {{:?}}", C{name}, pass(&S{name}), pass(&N{name}));')
        if self.has_patterns(name):
            body.append(f'println!("  {{}}", vs.iter().filter(|v| matches!(v, &&C{name})).count());')
        return items, body


@topic("layouts")
def layouts(rnd: random.Random) -> Program:
    """structs and enums of all representations, generic ones among them: their sizes, alignments,
    offsets, and niches, and what becomes of their values in calls, options, and constants"""
    writer, items, body = Layouts(rnd), [], []
    items += [writer.generic_type(f"G{i}") for i in range(rnd.randrange(6))]
    for i in range(20):
        name = f"T{i}"
        items.append(writer.struct(name) if rnd.random() < 0.35 else writer.enum(name))
        more, shown = writer.shown(name)
        items += more
        body.append("{ " + " ".join(shown) + " }")
    return Whole("\n".join([LAYOUTS, *items, "fn main() {", *body, "}", ""]))


BORROWS = """\
#![allow(warnings)]
pub struct W(u8);
impl Drop for W { fn drop(&mut self) {} }
pub struct N(u8);
pub struct Pr { a: W, b: N }
pub struct H<'a> { r: &'a mut W, n: u8 }
pub struct Hd<'a> { r: &'a W }
impl Drop for Hd<'_> { fn drop(&mut self) {} }
pub struct Hs<'a> { r: &'a W, o: Option<&'a N> }
fn pick<'a>(a: &'a W, b: &'a W) -> &'a W { a }
fn fst<'a>(a: &'a W, b: &W) -> &'a W { a }
fn pickm<'a>(a: &'a mut W, b: &'a mut W) -> &'a mut W { a }
fn getm<'a>(a: &'a mut W) -> Option<&'a mut W> { Some(a) }
fn get<'a>(a: &'a W) -> Option<&'a W> { Some(a) }
fn same(a: &W) -> &W { a }
fn samem(a: &mut W) -> &mut W { a }
fn put<'a>(v: &mut Vec<&'a W>, w: &'a W) { v.push(w) }
fn setr<'a>(v: &mut &'a W, w: &'a W) { *v = w }
fn swapr<'a>(a: &mut &'a mut W, b: &mut &'a mut W) {}
fn uw(w: &W) {}
fn um(w: &mut W) {}
fn uv(v: &Vec<&W>) {}
fn tk(w: W) {}
fn tn(n: N) {}
fn un(n: &N) {}
fn unm(n: &mut N) {}
fn mk() -> W { W(1) }
fn mn() -> N { N(1) }
fn cond() -> bool { true }
fn u8s(a: u8, b: u8) {}
impl Pr { fn am(&mut self) -> &mut W { &mut self.a } fn aa(&self) -> &W {
    &self.a } fn new() -> Pr { Pr { a: mk(), b: mn() } } fn len(&self) -> u8 {
    1 } fn set(&mut self, x: u8) {} fn into(self) -> W { mk() } }
impl W { fn g(&self) -> u8 { self.0 } fn s(&mut self, x: u8) { self.0 = x;
    } fn it(&self) -> std::slice::Iter<'_, u8> { [].iter() } fn me(&mut self) -> &mut Self {
    self } }
impl<'a> H<'a> { fn rr(&mut self) -> &mut W { self.r } fn long(self) -> &'a mut W {
    self.r } fn sh(&self) -> &W { self.r } }
impl<'a> Hs<'a> { fn long(&self) -> &'a W { self.r } }
fn mkh<'a>(r: &'a mut W) -> H<'a> { H { r, n: 1 } }
fn call<F: FnMut()>(mut f: F) { f() }
fn once<F: FnOnce()>(f: F) { f() }
fn mapw<'a, R>(w: &'a W, f: impl FnOnce(&'a W) -> R) -> R { f(w) }
"""


class Borrows:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0
        self.vars = []
        self.ret = None
        self.loops = []
        self.depth = 0
        self.size = 0

    def new(self, p):
        self.count += 1
        return f'{p}{self.count}'

    def of(self, *ts):
        return [v for v in self.vars if v[1] in ts]

    def one(self, *ts):
        c = self.of(*ts)
        if not c:
            return None
        return c[min(len(c) - 1, int(self.rnd.random() ** 0.6 * len(c)))]

    def wplace(self, mut=False):
        c = []
        for n, t, m in self.vars:
            if t == 'W' and (m or not mut):
                c.append(n)
            if t == 'Pr' and (m or not mut):
                c += [n + '.a'] * 2
            if t == '&mut W':
                c.append('*' + n)
            if t == '&W' and (not mut):
                c.append('*' + n)
            if t == '&mut Pr':
                c += [n + '.a']
            if t == '&Pr' and (not mut):
                c.append(n + '.a')
            if t == 'H':
                c.append('*' + n + '.r')
            if t in ('Hd', 'Hs') and (not mut):
                c.append('*' + n + '.r')
            if t == '&mut &mut W':
                c.append('**' + n)
            if t == '(W,W)' and (m or not mut):
                c += [n + '.0', n + '.1']
        return self.rnd.choice(c) if c else None

    def nplace(self, mut=False):
        c = []
        for n, t, m in self.vars:
            if t == 'N' and (m or not mut):
                c.append(n)
            if t == 'Pr' and (m or not mut):
                c.append(n + '.b')
            if t == '&mut Pr':
                c.append(n + '.b')
            if t == '&Pr' and (not mut):
                c.append(n + '.b')
        return self.rnd.choice(c) if c else None

    def prplace(self, mut=False):
        c = []
        for n, t, m in self.vars:
            if t == 'Pr' and (m or not mut):
                c.append(n)
            if t == '&mut Pr':
                c.append('*' + n)
            if t == '&Pr' and (not mut):
                c.append('*' + n)
        return self.rnd.choice(c) if c else None

    def ref(self, depth=0):
        draw = self.rnd.random()
        v = self.one('&W')
        if v and draw < 0.3:
            return v[0]
        if draw < 0.36 and depth < 2:
            a, b = (self.ref(depth + 1), self.ref(depth + 1))
            if a and b:
                return f"{self.rnd.choice(['pick', 'fst'])}({a}, {b})"
        if draw < 0.42 and depth < 2:
            a = self.ref(depth + 1)
            if a:
                return f'same({a})'
        if draw < 0.48:
            p = self.prplace()
            if p:
                return f'{in_parentheses(p)}.aa()'
        if draw < 0.52:
            h = self.one('Hs')
            if h:
                return self.rnd.choice([h[0] + '.r', h[0] + '.long()'])
        if draw < 0.55:
            h = self.one('H')
            if h:
                return h[0] + '.sh()'
        if draw < 0.6 and depth < 2:
            m = self.refm(depth + 1)
            if m:
                return m
        if draw < 0.63:
            return self.rnd.choice(['&mk()', '&W(3)'])
        p = self.wplace()
        return '&' + p if p else v[0] if v else None

    def refm(self, depth=0):
        draw = self.rnd.random()
        v = self.one('&mut W')
        if v and draw < 0.3:
            return v[0]
        if v and draw < 0.36:
            return f'&mut *{v[0]}'
        if draw < 0.42 and depth < 2:
            a, b = (self.refm(depth + 1), self.refm(depth + 1))
            if a and b:
                return f'pickm({a}, {b})'
        if draw < 0.5 and depth < 2:
            a = self.refm(depth + 1)
            if a:
                return f'samem({a})'
        if draw < 0.56:
            p = self.prplace(True)
            if p:
                return f'{in_parentheses(p)}.am()'
        if draw < 0.62:
            h = self.one('H')
            if h:
                return self.rnd.choice([h[0] + '.r', h[0] + '.rr()', h[0] + '.long()'])
        if draw < 0.66:
            h = self.one('&mut &mut W')
            if h:
                return self.rnd.choice(['*' + h[0], '&mut **' + h[0]])
        p = self.wplace(True)
        return '&mut ' + p if p else v[0] if v else None

    def own(self):
        draw = self.rnd.random()
        if draw < 0.5:
            return 'mk()'
        c = [n for n, t, m in self.vars if t == 'W'] + [
            n + '.a'
            for n, t, m in self.vars
            if t == 'Pr'
        ]
        return self.rnd.choice(c) if c else 'mk()'

    def let(self, t, e, mut=None):
        n = self.new(
            {
                'W': 'w', 'N': 'n', 'Pr': 'p', '&W': 'r', '&mut W': 'm', '&Pr': 'q', '&mut Pr': 'z',
                'Vec<&W>': 'v', 'H': 'h', 'Hd': 'd', 'Hs': 't', '&mut &mut W': 'mm', 'c': 'c',
                'cm': 'cm', 'co': 'co', '(W,W)': 'tu', 'it': 'it', 'O': 'o', 'Om': 'om',
            }[t]
        )
        m = mut if mut is not None else self.rnd.random() < 0.6
        self.vars.append((n, t, m))
        return f"let {('mut ' if m else '')}{n} = {e};"

    def stmt(self):
        self.size += 1
        draw = self.rnd.random()
        R = self.rnd
        K = [
            (8, self.s_own), (12, self.s_ref), (12, self.s_refm), (8, self.s_assign_ref),
            (7, self.s_assign_own), (16, self.s_use), (5, self.s_move), (6, self.s_if),
            (6, self.s_loop), (3, self.s_block), (5, self.s_opt), (5, self.s_struct),
            (5, self.s_vec), (6, self.s_closure), (4, self.s_ret), (4, self.s_two),
            (3, self.s_iter), (3, self.s_pat), (3, self.s_match),
        ]
        t = sum((k for k, _ in K))
        x = R.random() * t
        for k, f in K:
            x -= k
            if x < 0:
                return f() or self.s_use() or 'cond();'

    def s_own(self):
        draw = self.rnd.random()
        if draw < 0.45:
            return self.let('W', self.own())
        if draw < 0.6:
            return self.let('N', 'mn()')
        if draw < 0.9:
            return self.let('Pr', 'Pr::new()')
        return self.let('(W,W)', f'({self.own()}, {self.own()})')

    def s_ref(self):
        if self.rnd.random() < 0.12:
            p = self.prplace()
            if p:
                return self.let('&Pr', '&' + p)
        e = self.ref()
        return e and self.let('&W', e)

    def s_refm(self):
        draw = self.rnd.random()
        if draw < 0.12:
            p = self.prplace(True)
            if p:
                return self.let('&mut Pr', '&mut ' + p)
        if draw < 0.2:
            c = [v for v in self.of('&mut W') if v[2]]
            if c:
                return self.let('&mut &mut W', '&mut ' + self.rnd.choice(c)[0])
        e = self.refm()
        if not e:
            return None
        if self.rnd.random() < 0.8 or not e.startswith('&'):
            return self.let('&mut W', e)
        return self.typed('&mut W', e)

    def typed(self, t, e):
        l = self.let(t, e)
        return l.replace(' = ', ': ' + t + ' = ', 1)

    def s_assign_ref(self):
        c = [
            v
            for v in self.vars
            if v[1] in ('&W', '&mut W') and v[2]
        ] + [v for v in self.of('Hs', 'H') if v[2]]
        if not c:
            return None
        v = self.rnd.choice(c)
        e = self.ref() if v[1] in ('&W', 'Hs') else self.refm()
        if not e:
            return None
        return f"{v[0]}{('.r' if v[1] in ('Hs', 'H') else '')} = {e};"

    def s_assign_own(self):
        draw = self.rnd.random()
        if draw < 0.2:
            p = self.nplace(True)
            if p:
                return p + ' = mn();'
        if draw < 0.35:
            p = self.prplace(True)
            if p:
                return p + ' = Pr::new();'
        p = self.wplace(True)
        return p and p + ' = ' + self.own() + ';'

    def s_use(self):
        draw = self.rnd.random()
        if draw < 0.08:
            c = self.one('c', 'cm', 'co')
            if c:
                return c[0] + '();'
        if draw < 0.14:
            v = self.one('Vec<&W>')
            if v:
                return f'uv(&{v[0]});'
        if draw < 0.2:
            p = self.nplace()
            if p:
                return f'un(&{p});'
        if draw < 0.25:
            p = self.nplace(True)
            if p:
                return f'unm(&mut {p});'
        if draw < 0.3:
            v = self.one('it')
            if v:
                return v[0] + '.next();' if v[2] else v[0] + '.count();'
        if draw < 0.55:
            m = self.refm()
            if m:
                return self.rnd.choice([f'um({m});', f'um({m});', f'{in_parentheses(m)}.s(1);'])
        e = self.ref()
        return e and self.rnd.choice([f'uw({e});', f'uw({e});', f'{in_parentheses(e)}.g();'])

    def s_move(self):
        draw = self.rnd.random()
        if draw < 0.2:
            n = self.one('N')
            if n:
                return f'tn({n[0]});'
        if draw < 0.35:
            n = self.one('Pr')
            if n:
                return self.rnd.choice([f'drop({n[0]});', f'tk({n[0]}.a);', f'tk({n[0]}.into());'])
        if draw < 0.5:
            n = self.one('H', 'Hd', 'Hs', 'Vec<&W>', '&mut W', 'c', 'cm', 'co')
            if n:
                return f'drop({n[0]});'
        w = self.one('W')
        return w and f'tk({w[0]});'

    def body(self, k):
        keep = len(self.vars)
        self.depth += 1
        out = [self.stmt() for _ in range(k)]
        self.depth -= 1
        del self.vars[keep:]
        return ' '.join((x for x in out if x))

    def few(self):
        return self.rnd.choice([1, 1, 2, 2, 3])

    def s_if(self):
        if self.depth > 2:
            return None
        a = self.body(self.few())
        if self.rnd.random() < 0.55:
            return f'if cond() {{ {a} }}'
        return f'if cond() {{ {a} }} else {{ {self.body(self.few())} }}'

    def s_loop(self):
        if self.depth > 2:
            return None
        k = self.rnd.random()
        self.loops.append(1)
        a = self.body(self.few())
        ex = self.rnd.choice(['if cond() { break; }', 'if cond() { continue; }', ''])
        b = self.body(self.rnd.choice([0, 1, 1, 2])) if ex or k < 0.5 else ''
        self.loops.pop()
        if k < 0.5:
            return f'while cond() {{ {a} {ex} {b} }}'
        if k < 0.6:
            return f'for i in 0..2 {{ {a} {ex} {b} }}'
        return f'loop {{ {a} if cond() {{ break; }} {b} }}'

    def s_block(self):
        if self.depth > 2:
            return None
        return f'{{ {self.body(self.few())} }}'

    def arm(self, t, n, k):
        keep = len(self.vars)
        self.vars.append((n, t, False))
        self.depth += 1
        out = [self.stmt() for _ in range(k)]
        self.depth -= 1
        del self.vars[keep:]
        return ' '.join((x for x in out if x))

    def s_opt(self):
        if self.depth > 2:
            return None
        if self.rnd.random() < 0.7:
            m = self.refm()
            n = self.new('m')
            if not m:
                return None
            h, t = (f'getm({m})', '&mut W')
        else:
            m = self.ref()
            n = self.new('r')
            if not m:
                return None
            h, t = (f'get({m})', '&W')
        a = self.arm(t, n, self.few())
        b = self.body(self.rnd.choice([0, 1, 2]))
        k = self.rnd.random()
        if k < 0.45:
            return f'if let Some({n}) = {h} {{ {a} }} else {{ {b} }}'
        if k < 0.6:
            return f'while let Some({n}) = {h} {{ {a} }}'
        if k < 0.7:
            self.vars.append((n, t, False))
            return f'let Some({n}) = {h} else {{ {b} return{self.retv()} }};'
        return f'match {h} {{ Some({n}) => {{ {a} }} None => {{ {b} }} }}'

    def s_struct(self):
        draw = self.rnd.random()
        if draw < 0.45:
            m = self.refm()
            return m and self.let('H', self.rnd.choice([f'H {{ r: {m}, n: 1 }}', f'mkh({m})']))
        e = self.ref()
        if not e:
            return None
        if draw < 0.7:
            return self.let('Hd', f'Hd {{ r: {e} }}')
        p = self.nplace()
        return self.let(
            'Hs',
            f"Hs {{ r: {e}, o: "
            f"{('Some(&' + p + ')' if p and self.rnd.random() < 0.5 else 'None')} }}",
        )

    def s_vec(self):
        v = self.one('Vec<&W>')
        if not v or self.rnd.random() < 0.35:
            e = self.ref()
            return self.let(
                'Vec<&W>', f'vec![{e}]' if e and self.rnd.random() < 0.5 else 'Vec::<&W>::new()',
                True,
            )
        e = self.ref()
        if not e:
            return None
        return self.rnd.choice(
            [
                f'{v[0]}.push({e});', f'put(&mut {v[0]}, {e});', f'{v[0]}.clear();',
                f'if let Some(x) = {v[0]}.first() {{ uw(x); }}',
            ]
        )

    def s_closure(self):
        draw = self.rnd.random()
        mv = 'move ' if self.rnd.random() < 0.25 else ''
        if draw < 0.3:
            e = self.ref()
            return e and self.let('c', f'{mv}|| uw({e})')
        if draw < 0.6:
            m = self.refm()
            return m and self.let('cm', f'{mv}|| um({m})', self.rnd.random() < 0.8)
        if draw < 0.7:
            return self.let('co', f'{mv}|| tk({self.own()})')
        if draw < 0.8 and self.depth <= 2:
            if not self.loops and (not self.ret):
                return f"{self.rnd.choice(['call', 'once'])}({mv}|| {{ {self.body(self.few())} }});"
            return None
        e = self.ref()
        if e:
            return self.let(
                '&W', f"mapw({e}, |x| {self.rnd.choice(['x', 'same(x)', 'pick(x, x)'])})"
            )

    def retv(self):
        if not self.ret:
            return ''
        e = self.ref() if self.ret == '&W' else self.refm()
        return ' ' + (e or 'loop {}')

    def s_ret(self):
        if not self.ret and self.rnd.random() < 0.7:
            return None
        return f'if cond() {{ return{self.retv()}; }}'

    def s_two(self):
        draw = self.rnd.random()
        if draw < 0.35:
            c = [v for v in self.vars if v[1] == 'Pr' and v[2]] + self.of('&mut Pr')
            if c:
                v = self.rnd.choice(c)[0]
                return self.rnd.choice(
                    [
                        f'{v}.set({v}.len());', f'{v}.am().s({v}.len());',
                        f'u8s({v}.len(), {{ {v}.set(1); 1 }});',
                    ]
                )
        if draw < 0.6:
            c = [v for v in self.of('&mut W') if v[2]]
            if len(c) > 1:
                a, b = self.rnd.sample(c, 2)
                return f'swapr(&mut {a[0]}, &mut {b[0]});'
        if draw < 0.8:
            c = [v for v in self.of('&W') if v[2]]
            e = self.ref()
            if c and e:
                return f'setr(&mut {self.rnd.choice(c)[0]}, {e});'
        w = self.wplace(True)
        return w and f'{in_parentheses(w)}.s({in_parentheses(w)}.g());'

    def s_iter(self):
        w = self.wplace()
        if not w or self.depth > 2:
            return None
        if self.rnd.random() < 0.5:
            return self.let('it', f'{in_parentheses(w)}.it()')
        return f'for x in {in_parentheses(w)}.it() {{ {self.body(self.few())} }}'

    def s_pat(self):
        draw = self.rnd.random()
        if draw < 0.4:
            c = self.of('Pr')
            if c:
                v = self.rnd.choice(c)
                a, b = (self.new('r'), self.new('n'))
                md = self.rnd.random()
                if md < 0.4:
                    self.vars.append((a, '&W', False))
                    return f'let Pr {{ a: {a}, .. }} = &{v[0]};'
                if md < 0.7 and v[2]:
                    self.vars.append((a, '&mut W', False))
                    return f'let Pr {{ a: {a}, .. }} = &mut {v[0]};'
                self.vars += [(a, 'W', False), (b, 'N', False)]
                return f'let Pr {{ a: {a}, b: {b} }} = {v[0]};'
        c = self.of('(W,W)')
        if c:
            v = self.rnd.choice(c)
            a, b = (self.new('m'), self.new('r'))
            if v[2] and self.rnd.random() < 0.6:
                self.vars += [(a, '&mut W', False), (b, '&W', False)]
                return f'let (ref mut {a}, ref {b}) = {v[0]};'
            a, b = (self.new('w'), self.new('w'))
            self.vars += [(a, 'W', False), (b, 'W', False)]
            return f'let ({a}, {b}) = {v[0]};'

    def s_match(self):
        if self.depth > 2:
            return None
        c = [v for v in self.of('Pr', '&mut Pr')]
        if not c:
            return None
        v = self.rnd.choice(c)
        n = self.new('m')
        isr = v[1] == '&mut Pr'
        if not isr and (not v[2]):
            return None
        x = self.arm('&mut W', n, self.few())
        y = self.body(self.rnd.choice([0, 1]))
        return (
            f"match {('' if isr else '&mut ')}{v[0]} {{ Pr {{ a: {n}, b: N(1) }} => {{ {x} }} _ "
            f"=> {{ {y} }} }}"
        )


def in_parentheses(p):
    return f'({p})' if p[0] in '*&' else p


BORROWED_PARAMETERS = [
    ("p: &'a mut Pr, q: &'a W", [('p', '&mut Pr', False), ('q', '&W', False)]),
    ("p: &'a mut W, q: &'b W", [('p', '&mut W', False), ('q', '&W', False)]),
    ("mut p: &'a mut W, mut q: &'a mut W", [('p', '&mut W', True), ('q', '&mut W', True)]),
    ("p: &'a Pr, mut q: Pr", [('p', '&Pr', False), ('q', 'Pr', True)]),
    ("mut p: H<'a>, q: &'a W", [('p', 'H', True), ('q', '&W', False)]),
    ("p: Hs<'a>, mut q: &'a W", [('p', 'Hs', False), ('q', '&W', True)]),
    ("mut p: Vec<&'a W>, q: &'a mut Pr", [('p', 'Vec<&W>', True), ('q', '&mut Pr', False)]),
    ('mut p: W, mut q: Pr', [('p', 'W', True), ('q', 'Pr', True)]),
    ("p: &'a mut &'b mut W, q: &'b W", [('p', '&mut &mut W', False), ('q', '&W', False)]),
]


def borrows_function(rnd, i, size=None):
    g = Borrows(rnd)
    sig, vs = rnd.choice(BORROWED_PARAMETERS)
    g.vars = list(vs)
    draw = rnd.random()
    g.ret = '&W' if draw < 0.2 else '&mut W' if draw < 0.35 else None
    n = size or rnd.choice([3, 4, 5, 6, 7, 8, 10, 12])
    out = []
    for _ in range(n):
        out.append(g.stmt())
    if g.ret:
        out.append(f"{(g.ref() if g.ret == '&W' else g.refm()) or 'loop {}'}")
    ret = {'&W': " -> &'a W", '&mut W': " -> &'a mut W", None: ''}[g.ret]
    return f"fn f{i}<'a, 'b>({sig}){ret} {{ " + ' '.join((x for x in out if x)) + ' }'


@topic("borrows", is_precise=True)
def borrows(rnd: random.Random) -> Program:
    """functions that borrow, move, assign, and branch, with values that have destructors: which of
    them the borrow checker rejects"""
    return Parts(BORROWS, [borrows_function(rnd, i) for i in range(150)], is_strict=True)


LOANS = """\
#![allow(warnings)]
use std::collections::HashMap;
use std::cell::{RefCell, Cell, Ref, RefMut};
use std::rc::Rc;
pub struct W(u8, u8);
impl Drop for W { fn drop(&mut self) {} }
impl Clone for W { fn clone(&self) -> W { W(1, 2) } }
pub struct P<'x> { w: &'x W, v: &'x [W] }
impl<'x> P<'x> { fn long(&self) -> &'x W { self.w } fn short(&self) -> &W {
    self.w } fn all(&self) -> std::slice::Iter<'x, W> { self.v.iter() } }
pub struct Q<'x> { w: &'x mut W }
impl<'x> Q<'x> { fn get(&mut self) -> &mut W { self.w } fn into(self) -> &'x mut W { self.w } }
pub trait Tr { type A<'g> where Self: 'g; type B; fn a<'g>(&'g self) -> Self::A<'g>;
    fn b(&self) -> Self::B; }
impl Tr for W { type A<'g> = &'g W; type B = u8; fn a<'g>(&'g self) -> &'g W {
    self } fn b(&self) -> u8 { 1 } }
impl<'t> Tr for Vec<&'t W> { type A<'g> = &'g W where 't: 'g; type B = &'t W;
    fn a<'g>(&'g self) -> &'g W { self[0] } fn b(&self) -> &'t W { self[0] } }
fn ga<T: Tr>(t: &T) -> T::A<'_> { t.a() }
fn gb<T: Tr>(t: &T) -> T::B { t.b() }
fn mk() -> W { W(1, 1) }
fn cond() -> bool { true }
fn u<T>(t: T) {}
fn ur<T: ?Sized>(t: &T) {}
fn um<T: ?Sized>(t: &mut T) {}
fn same<T: ?Sized>(t: &T) -> &T { t }
fn samem<T: ?Sized>(t: &mut T) -> &mut T { t }
fn pick<'x, T: ?Sized>(a: &'x T, b: &'x T) -> &'x T { a }
fn pickm<'x, T>(a: &'x mut T, b: &'x mut T) -> &'x mut T { a }
fn app<A, B>(a: A, f: impl FnOnce(A) -> B) -> B { f(a) }
fn app2<A, B, F: Fn(&A) -> &B>(a: &A, f: F) -> &B { f(a) }
fn fld(w: &W) -> &u8 { &w.0 }
fn fldm(w: &mut W) -> &mut u8 { &mut w.0 }
fn its<'x>(v: &'x [W]) -> impl Iterator<Item = &'x W> + 'x { v.iter() }
fn itb<'x>(v: &'x [W]) -> Box<dyn Iterator<Item = &'x W> + 'x> { Box::new(v.iter()) }
fn cl<'x>(w: &'x W) -> impl Fn() -> &'x W { move || w }
fn each(v: &[W], mut f: impl FnMut(&W)) {}
fn eachm(v: &mut [W], mut f: impl FnMut(&mut W)) {}
fn eachl<'x>(v: &'x [W], mut f: impl FnMut(&'x W)) {}
fn dy(f: &mut dyn FnMut(&W)) {}
fn keep<'x>(v: &mut Vec<&'x W>, w: &'x W) {}
"""


OWNER = ('W',)


BYTE = ('u8',)


TEXT = ('S',)


def a_vec(t):
    return ('V', t)


def a_ref(t):
    return ('R', t)


def a_mut(t):
    return ('M', t)


def an_option(t):
    return ('O', t)


def an_iter(t):
    return ('I', t)


def a_box(t):
    return ('B', t)


PAIR = ('P',)


PAIR_REF = ('Q',)


CELL = ('RC',)


GUARD = ('GR',)


GUARD_MUT = ('GM',)


MAP = ('HM',)


COUNTER = ('K',)


def loaned_type(t, lt=''):
    k = t[0]
    return {
        'W': lambda: 'W', 'u8': lambda: 'u8', 'S': lambda: 'String',
        'V': lambda: f'Vec<{loaned_type(t[1], lt)}>', 'R': lambda: f'&{lt} {loaned_type(t[1], lt)}',
        'M': lambda: f'&{lt} mut {loaned_type(t[1], lt)}',
        'O': lambda: f'Option<{loaned_type(t[1], lt)}>', 'P': lambda: f"P<{lt or chr(39) + '_'}>",
        'Q': lambda: f"Q<{lt or chr(39) + '_'}>", 'RC': lambda: 'RefCell<W>',
        'HM': lambda: 'HashMap<u8, W>', 'B': lambda: f'Box<{loaned_type(t[1], lt)}>',
    }[k]()


COPIED = ('u8', 'R', 'P0')


class Loans:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0
        self.vars = []
        self.depth = 0
        self.ret = None
        self.fuel = 0

    def new(self, p='x'):
        self.count += 1
        return f'{p}{self.count}'

    def places(self, t):
        out = []
        for n, ty, m in self.vars:
            if ty == t:
                out.append((n, m))
            if ty[0] == 'R' and ty[1] == t:
                out.append((f'(*{n})', False))
            if ty[0] == 'M' and ty[1] == t:
                out.append((f'(*{n})', True))
            if ty[0] == 'B' and ty[1] == t:
                out.append((f'(*{n})', m))
            if ty == ('GM',) and t == OWNER:
                out.append((f'(*{n})', m))
            if ty == ('GR',) and t == OWNER:
                out.append((f'(*{n})', False))
            if t == OWNER and ty == PAIR_REF:
                out.append((f'(*{n}.w)', True))
            if t == BYTE and ty == OWNER:
                out += [(f'{n}.0', m), (f'{n}.1', m)]
            if t == BYTE and ty in (a_mut(OWNER),):
                out += [(f'{n}.0', True), (f'{n}.1', True)]
            if ty[0] == 'V' and ty[1] == t:
                out.append((f'{n}[0]', m))
            if ty in (a_mut(a_vec(t)),):
                out.append((f'{n}[0]', True))
            if ty in (a_ref(a_vec(t)),):
                out.append((f'{n}[0]', False))
        return out

    def place(self, t, mut):
        c = [p for p, m in self.places(t) if m or not mut]
        return self.rnd.choice(c) if c else None

    def rules(self, t, depth):
        k = t[0]
        e = lambda x: self.ex(x, depth + 1)
        L = []

        def a(w, f):
            L.append((w, f))
        for n, ty, m in self.vars:
            if ty == t:
                a(4 if t[0] in ('R', 'M', 'O', 'I') else 2, lambda n=n: n)
        a_ = lambda x, mut=False: self.place(x, mut)

        def on(x, mut, txt):

            def f():
                p = a_(x, mut)
                return p and txt.replace('@', p)
            return f

        def w1(x, txt):

            def f():
                p = e(x)
                return p and txt.replace(
                    '@', '(' + p + ')' if '@.' in txt or ('@()' in txt and p[0] in '&*m|') else p
                )
            return f

        def w2(x, y, txt):

            def f():
                p = e(x)
                q = e(y) if p else None
                return q and txt.replace('@', '(' + p + ')' if '@.' in txt else p).replace('#', q)
            return f
        if k == 'u8':
            a(2, lambda: '1')
            a(1, on(a_vec(OWNER), False, '(@.len() as u8)'))
            a(1, w1(a_ref(BYTE), '*@'))
            a(1, on(OWNER, False, '@.0'))
            a(1, w1(an_iter(a_ref(OWNER)), '(@.count() as u8)'))
        if k == 'W':
            a(2, lambda: 'mk()')
            a(1, w1(a_ref(OWNER), '@.clone()'))
            a(0.5, on(a_vec(OWNER), True, '@.remove(0)'))
            a(0.4, on(a_vec(OWNER), True, '@.pop().unwrap()'))
            a(0.4, on(an_option(OWNER), True, '@.take().unwrap()'))
            a(0.3, on(OWNER, True, 'std::mem::replace(&mut @, mk())'))
        if k == 'B':
            a(2, lambda: f'Box::new({e(t[1])})' if t[1] == OWNER else None)
        if k == 'V':
            a(1, lambda: 'Vec::new()')
            a(2, w1(t[1], 'vec![@]'))
            if t[1][0] == 'R':
                a(3, w1(an_iter(t[1]), '@.collect::<Vec<_>>()'))
            if t[1] == OWNER:
                a(1, on(a_vec(OWNER), False, '@.clone()'))
                a(0.6, on(a_vec(OWNER), True, 'std::mem::take(&mut @)'))
                a(0.6, on(a_vec(OWNER), True, '@.split_off(1)'))
        if k == 'R':
            x = t[1]
            a(4, on(x, False, '&@'))
            a(1.2, w1(t, 'same(@)'))
            a(1.2, w2(t, t, 'pick(@, #)'))
            a(1.5, w1(an_option(t), '@.unwrap()'))
            a(0.8, w1(a_mut(x), '&*@'))
            a(0.5, w2(an_option(t), t, '@.unwrap_or(#)'))
            a(0.5, w1(t, 'app(@, |x| x)'))
            if x == OWNER:
                a(1, on(a_vec(OWNER), False, '&@[0]'))
                a(1, on(PAIR, False, '@.long()'))
                a(1, on(PAIR, False, '@.short()'))
                a(0.8, on(PAIR, False, '@.w'))
                a(0.7, w1(COUNTER, '@()'))
                a(0.6, on(OWNER, False, 'ga(&@)'))
                a(0.6, on(a_vec(a_ref(OWNER)), False, 'gb(&@)'))
                a(0.6, on(a_vec(a_ref(OWNER)), False, 'ga(&@)'))
                a(0.6, on(a_vec(a_ref(OWNER)), False, '@[0]'))
                a(0.6, w1(a_ref(OWNER), 'app2(@, |x| x)'))
                a(0.5, on(GUARD, False, '&*@'))
                a(0.5, on(MAP, False, '&@[&1]'))
                a(0.4, on(a_box(OWNER), False, '@.as_ref()'))
            if x == BYTE:
                a(1.5, w1(a_ref(OWNER), 'fld(@)'))
                a(1, w1(a_ref(OWNER), '&@.1'))
                a(0.8, w1(a_ref(OWNER), 'app2(@, fld)'))
                a(0.8, w1(a_ref(OWNER), 'app2(@, |x| &x.0)'))
            if x == a_vec(OWNER):
                pass
        if k == 'M':
            x = t[1]
            a(4, on(x, True, '&mut @'))
            a(1.2, w1(t, 'samem(@)'))
            a(1, w2(t, t, 'pickm(@, #)'))
            a(1.5, w1(an_option(t), '@.unwrap()'))
            a(0.5, w1(t, '&mut *@'))
            a(0.5, w1(t, 'app(@, |x| x)'))
            if x == OWNER:
                a(1, on(a_vec(OWNER), True, '&mut @[0]'))
                a(1, on(PAIR_REF, True, '@.get()'))
                a(0.7, w1(PAIR_REF, '@.into()'))
                a(0.5, on(GUARD_MUT, True, '&mut *@'))
                a(0.6, on(MAP, True, '@.entry(1).or_insert_with(|| mk())'))
                a(0.5, on(an_option(OWNER), True, '@.get_or_insert_with(|| mk())'))
                a(0.4, on(an_option(OWNER), True, '@.insert(mk())'))
                a(0.4, on(a_box(OWNER), True, '@.as_mut()'))
            if x == BYTE:
                a(1.5, w1(a_mut(OWNER), 'fldm(@)'))
                a(1, w1(a_mut(OWNER), '&mut @.1'))
        if k == 'O':
            x = t[1]
            a(1.5, w1(x, 'Some(@)'))
            a(0.4, lambda: 'None')
            if x[0] == 'R':
                y = x[1]
                a(1, w1(an_iter(x), '@.next()'))
                a(0.7, w1(an_iter(x), '@.last()'))
                a(0.7, w1(an_iter(x), '@.find(|x| cond())'))
                a(0.6, w1(an_iter(x), '@.max_by_key(|x| 1)'))
                a(0.8, w1(t, '@.map(|x| same(x))'))
                a(0.6, w1(t, '@.filter(|x| cond())'))
                a(0.7, w2(t, t, '@.or(#)'))
                a(0.7, w2(t, t, '@.or_else(|| #)'))
                a(0.6, w2(t, t, '@.and_then(|x| if cond() { Some(x) } else { # })'))
                a(0.6, w1(an_option(a_mut(y)), '@.map(|x| &*x)'))
                a(0.4, on(t, True, '@.take()'))
                if y == OWNER:
                    a(1.5, on(a_vec(OWNER), False, '@.first()'))
                    a(1, on(a_vec(OWNER), False, '@.get(1)'))
                    a(0.8, on(an_option(OWNER), False, '@.as_ref()'))
                    a(1, on(MAP, False, '@.get(&1)'))
                    a(0.5, on(a_vec(a_ref(OWNER)), False, '@.first().copied()'))
                    a(0.5, on(a_vec(a_ref(OWNER)), True, '@.pop()'))
                if y == BYTE:
                    a(1, w1(an_option(a_ref(OWNER)), '@.map(|x| &x.0)'))
                    a(1, w1(an_option(a_ref(OWNER)), '@.map(fld)'))
            if x[0] == 'M':
                y = x[1]
                a(0.6, w1(t, '@.map(|x| samem(x))'))
                a(0.8, w1(an_iter(x), '@.next()'))
                a(0.5, w1(an_iter(x), '@.find(|x| cond())'))
                a(0.5, w1(an_iter(x), '@.last()'))
                if y == OWNER:
                    a(1.5, on(a_vec(OWNER), True, '@.last_mut()'))
                    a(1, on(a_vec(OWNER), True, '@.get_mut(1)'))
                    a(0.8, on(an_option(OWNER), True, '@.as_mut()'))
                    a(1, on(MAP, True, '@.get_mut(&1)'))
                if y == BYTE:
                    a(1, w1(an_option(a_mut(OWNER)), '@.map(|x| &mut x.0)'))
                    a(1, w1(an_option(a_mut(OWNER)), '@.map(fldm)'))
            if x == OWNER:
                a(0.8, on(a_vec(OWNER), True, '@.pop()'))
                a(0.6, on(an_option(OWNER), True, '@.take()'))
                a(0.5, w1(an_option(a_ref(OWNER)), '@.cloned()'))
        if k == 'I':
            x = t[1]
            a(0.8, w1(t, '@.filter(|x| cond())'))
            a(0.8, w2(t, t, '@.chain(#)'))
            a(0.6, w1(t, '@.take(2)'))
            a(0.6, w1(t, '@.skip(1)'))
            a(0.6, w1(an_option(x), '@.into_iter()'))
            a(0.6, w1(a_vec(x), '@.into_iter()') if x[0] == 'R' else lambda: None)
            a(0.5, w1(t, '@.map(|x| x)'))
            a(0.4, w1(t, '@.enumerate().map(|(i, x)| x)'))
            a(0.4, w1(t, '@.inspect(|x| {})'))
            a(0.4, w1(t, '@.take_while(|x| cond())'))
            if x == a_ref(OWNER):
                a(3, on(a_vec(OWNER), False, '@.iter()'))
                a(0.8, on(a_vec(OWNER), False, 'its(&@)'))
                a(0.8, on(a_vec(OWNER), False, 'itb(&@)'))
                a(0.8, on(MAP, False, '@.values()'))
                a(0.7, on(PAIR, False, '@.all()'))
                a(0.7, w2(t, t, '@.zip(#).map(|(a, b)| if cond() { a } else { b })'))
                a(0.6, w2(t, t, '@.zip(#).map(|(a, b)| a)'))
                a(0.5, w1(t, '@.flat_map(|x| Some(x))'))
                a(0.5, w1(t, '@.map(same)'))
                a(0.5, w2(t, a_ref(OWNER), '@.map(|x| #)'))
            if x == a_mut(OWNER):
                a(3, on(a_vec(OWNER), True, '@.iter_mut()'))
                a(0.8, on(MAP, True, '@.values_mut()'))
            if x == a_ref(BYTE):
                a(2, w1(an_iter(a_ref(OWNER)), '@.map(|x| &x.0)'))
                a(1, w1(an_iter(a_ref(OWNER)), '@.map(fld)'))
            if x == a_mut(BYTE):
                a(2, w1(an_iter(a_mut(OWNER)), '@.map(|x| &mut x.0)'))
                a(1, w1(an_iter(a_mut(OWNER)), '@.map(fldm)'))
            if x == OWNER:
                a(1, on(a_vec(OWNER), True, '@.drain(..)'))
                a(1, w1(a_vec(OWNER), '@.into_iter()'))
        if k == 'P':
            a(
                2,
                lambda: (lambda p, q: q and f'P {{ w: {p}, v: &{q} }}')(
                    e(a_ref(OWNER)), self.place(a_vec(OWNER), False)
                ),
            )
        if k == 'Q':
            a(2, w1(a_mut(OWNER), 'Q { w: @ }'))
        if k == 'RC':
            a(1, w1(OWNER, 'RefCell::new(@)'))
        if k == 'GR':
            a(1, on(CELL, False, '@.borrow()'))
        if k == 'GM':
            a(1, on(CELL, False, '@.borrow_mut()'))
        if k == 'HM':
            a(1, lambda: 'HashMap::new()')
        if k == 'K':
            a(1.5, w1(a_ref(OWNER), 'move || @'))
            a(1, w1(a_ref(OWNER), '|| @'))
            a(1, w1(a_ref(OWNER), 'cl(@)'))
        return L

    def ex(self, t, depth=0):
        self.fuel += 1
        if self.fuel > 400:
            return None
        if depth > 3:
            c = [n for n, ty, m in self.vars if ty == t] + (
                ['&' + p for p, m in self.places(t[1])] if t[0] == 'R' else [
                    '&mut ' + p
                    for p, m in self.places(t[1])
                    if m
                ] if t[0] == 'M' else ['mk()'] if t == OWNER else ['1'] if t == BYTE else []
            )
            return self.rnd.choice(c) if c else None
        L = self.rules(t, depth)
        for _ in range(4):
            if not L:
                return None
            x = self.rnd.random() * sum((w for w, _ in L))
            for w, f in L:
                x -= w
                if x <= 0:
                    break
            v = f()
            if v:
                return as_it_is(v)
        return None
    TY = [
        (3, OWNER), (3, a_vec(OWNER)), (5, a_ref(OWNER)), (5, a_mut(OWNER)), (3, a_ref(BYTE)),
        (2, a_mut(BYTE)), (4, an_option(a_ref(OWNER))), (3, an_option(a_mut(OWNER))),
        (1.5, an_option(OWNER)), (4, an_iter(a_ref(OWNER))), (2.5, an_iter(a_mut(OWNER))),
        (1, an_iter(a_ref(BYTE))), (1, an_iter(a_mut(BYTE))), (2.5, a_vec(a_ref(OWNER))),
        (1.5, PAIR), (1.5, PAIR_REF), (0.8, CELL), (0.8, GUARD), (0.8, GUARD_MUT), (1, MAP),
        (1.5, COUNTER), (0.6, a_box(OWNER)), (0.5, an_iter(OWNER)), (1, an_option(a_ref(BYTE))),
    ]

    def ty(self):
        x = self.rnd.random() * sum((w for w, _ in self.TY))
        for w, t in self.TY:
            x -= w
            if x <= 0:
                return t
        return OWNER

    def let(self):
        t = self.ty()
        self.fuel = 0
        e = self.ex(t)
        if not e:
            return None
        n = self.new()
        m = self.rnd.random() < 0.65 or t[0] in ('I', 'V', 'HM', 'GM', 'Q')
        self.vars.append((n, t, m))
        return f"let {('mut ' if m else '')}{n} = {as_is(e)};"

    def use(self):
        c = self.vars
        if not c:
            return None
        n, t, m = c[min(len(c) - 1, int(self.rnd.random() ** 0.6 * len(c)))]
        draw = self.rnd.random()
        if draw < 0.45:
            return f'u({n});'
        if draw < 0.6:
            return f'ur(&{n});'
        if draw < 0.68 and m:
            return f'um(&mut {n});'
        return None

    def asg(self):
        c = [v for v in self.vars if v[2] and v[1][0] not in ('I', 'K')]
        if not c:
            return None
        n, t, m = self.rnd.choice(c)
        self.fuel = 0
        e = self.ex(t)
        return e and f'{n} = {as_is(e)};'

    def act(self):
        self.fuel = 0
        draw = self.rnd.random()
        p = lambda t, m: self.place(t, m)
        if draw < 0.2:
            v = p(a_vec(OWNER), True)
            return v and self.rnd.choice([f'{v}.push(mk());', f'{v}.clear();', f'{v}.push(mk());'])
        if draw < 0.35:
            v = p(a_vec(a_ref(OWNER)), True)
            e = self.ex(a_ref(OWNER))
            return v and e and self.rnd.choice(
                [
                    f'{v}.push({as_is(e)});', f'keep(&mut {v}, {as_is(e)});',
                    f'{v}.retain(|x| cond());',
                ]
            )
        if draw < 0.5:
            t = self.rnd.choice(
                [
                    a_ref(OWNER), a_mut(OWNER), an_option(a_ref(OWNER)), an_option(a_mut(OWNER)),
                    an_iter(a_ref(OWNER)), OWNER, a_ref(BYTE),
                ]
            )
            e = self.ex(t)
            return e and f'u({as_is(e)});'
        if draw < 0.58:
            v = p(OWNER, True)
            return v and f'{v} = mk();'
        if draw < 0.64:
            v = p(BYTE, True)
            return v and self.rnd.choice([f'{v} = 3;', f'{v} += 1;'])
        if draw < 0.7:
            v = p(MAP, True)
            return v and f'{v}.insert(1, mk());'
        if draw < 0.78:
            v = p(a_vec(OWNER), False)
            w = self.ex(a_ref(OWNER))
            return v and w and self.rnd.choice(
                [
                    f'each(&{v}, |x| ur({w}));', f'each(&{v}, |x| ur(pick(x, {w})));',
                    f'eachl(&{v}, |x| ur({w}));',
                ]
            )
        if draw < 0.86:
            v = p(a_vec(a_ref(OWNER)), True)
            w = p(a_vec(OWNER), False)
            return v and w and self.rnd.choice(
                [
                    f'eachl(&{w}, |x| {v}.push(x));', f'{v}.extend({w}.iter());',
                    f'for x in {w}.iter() {{ {v}.push(x); }}',
                ]
            )
        if draw < 0.92:
            v = p(a_vec(OWNER), True)
            return v and self.rnd.choice(
                [f'eachm(&mut {v}, |x| {{ x.0 = 1; }});', f'{v}.iter_mut().for_each(|x| x.1 += 1);']
            )
        v = p(a_vec(a_ref(OWNER)), True)
        return v and f'dy(&mut |x| {{ {v}.clear(); }});'

    def body(self, k, extra=()):
        keep = len(self.vars)
        self.vars += extra
        self.depth += 1
        out = [self.stmt() for _ in range(k)]
        self.depth -= 1
        del self.vars[keep:]
        return ' '.join((x for x in out if x))

    def few(self):
        return self.rnd.choice([1, 1, 2, 2, 3])

    def bra(self):
        if self.depth > 1:
            return None
        self.fuel = 0
        draw = self.rnd.random()
        if draw < 0.3:
            return f'if cond() {{ {self.body(self.few())} }}' + (
                f' else {{ {self.body(self.few())} }}' if self.rnd.random() < 0.4 else ''
            )
        if draw < 0.55:
            t = self.rnd.choice([a_ref(OWNER), a_mut(OWNER), OWNER])
            e = self.ex(an_option(t))
            if not e:
                return None
            n = self.new()
            b = self.body(self.few(), [(n, t, False)])
            return self.rnd.choice(
                [
                    f'if let Some({n}) = {as_is(e)} {{ {b} }} else {{ {self.body(1)} }}',
                    f'match {as_is(e)} {{ Some({n}) => {{ {b} }} None => {{ {self.body(1)} }} }}',
                    f'while let Some({n}) = {as_is(e)} {{ {b} }}',
                ]
            )
        if draw < 0.8:
            t = self.rnd.choice([a_ref(OWNER), a_mut(OWNER), a_ref(OWNER), a_mut(BYTE)])
            e = self.ex(an_iter(t))
            if not e:
                return None
            n = self.new()
            return f'for {n} in {as_is(e)} {{ {self.body(self.few(), [(n, t, False)])} }}'
        return (
            f"while cond() {{ {self.body(self.few())} "
            f"{self.rnd.choice(['', 'if cond() { break; }', 'if cond() { continue; }'])} }}"
        )

    def retn(self):
        if not self.ret:
            return None
        self.fuel = 0
        e = self.ex(self.ret)
        return e and f'if cond() {{ return {as_is(e)}; }}'

    def stmt(self):
        for _ in range(4):
            x = self.rnd.random() * 21
            kinds = [(9, self.let), (12, self.use), (14, self.asg), (17.5, self.act),
                     (20.3, self.bra), (21, self.retn)]
            v = next(make for end, make in kinds if x < end)()
            if v:
                return v
        return None


def as_it_is(v):
    return v


def as_is(v):
    return v


LOANED_PARAMETERS = [
    ("p: &'a mut Vec<W>", ('p', a_mut(a_vec(OWNER)), False)),
    ("p: &'a Vec<W>", ('p', a_ref(a_vec(OWNER)), False)),
    ('mut p: Vec<W>', ('p', a_vec(OWNER), True)), ("p: &'a mut W", ('p', a_mut(OWNER), False)),
    ("p: P<'a>", ('p', PAIR, False)), ("mut p: Q<'a>", ('p', PAIR_REF, True)),
    ("p: &'a mut HashMap<u8, W>", ('p', a_mut(MAP), False)),
    ("mut p: Vec<&'a W>", ('p', a_vec(a_ref(OWNER)), True)),
    ("p: &'a RefCell<W>", ('p', a_ref(CELL), False)),
    ('mut p: Option<W>', ('p', an_option(OWNER), True)),
    ("p: &'a mut Option<W>", ('p', a_mut(an_option(OWNER)), False)),
    ("mut p: Option<&'a mut W>", ('p', an_option(a_mut(OWNER)), True)),
]


def loans_function(rnd, i, size=None):
    g = Loans(rnd)
    a, b = rnd.sample(LOANED_PARAMETERS, 2)
    q = (
        b[0].replace('p:', 'q:', 1).replace("'a", "'b" if rnd.random() < 0.3 else "'a"),
        ('q',) + b[1][1:],
    )
    g.vars = [a[1], q[1]]
    draw = rnd.random()
    if draw < 0.16:
        g.ret = a_ref(OWNER)
    elif draw < 0.26:
        g.ret = a_mut(OWNER)
    elif draw < 0.36:
        g.ret = an_option(a_ref(OWNER))
    else:
        g.ret = a_vec(a_ref(OWNER)) if draw < 0.42 else None
    out = [g.stmt() for _ in range(size or rnd.choice([2, 3, 4, 5, 6, 7, 8]))]
    if g.ret:
        g.fuel = 0
        out.append(g.ex(g.ret) or 'loop {}')
    ret = f" -> {loaned_type(g.ret, chr(39) + 'a')}" if g.ret else ''
    return f"fn f{i}<'a, 'b>({a[0]}, {q[0]}){ret} {{ " + ' '.join((x for x in out if x)) + ' }'


@topic("loans", is_precise=True)
def loans(rnd: random.Random) -> Program:
    """expressions of wanted types over collections, options, iterators, closures, and cells, whose
    loans end early or late: which functions the borrow checker rejects"""
    return Parts(LOANS, [loans_function(rnd, i) for i in range(150)], is_strict=True)


LIFETIMES = """\
#![allow(warnings)]
use std::cell::Cell;
use std::marker::PhantomData;
use std::rc::Rc;
use std::fmt::Debug;
#[derive(Clone, Copy)] pub struct C1<'a, T>(&'a T);
pub struct I1<'a, T>(Cell<&'a T>);
pub struct M1<'a, T>(&'a mut T);
pub struct K1<'a>(fn(&'a u8));
pub struct T2<'a, 'b>(&'a u8, &'b u8);
pub struct N2<'a, 'b: 'a>(&'a mut &'b u8);
pub struct D1<'a>(&'a u8);
impl Drop for D1<'_> { fn drop(&mut self) {} }
pub enum E1<'a, T> { A(&'a T), B(T), C }
pub type AL<'a> = C1<'a, u8>;
pub type A2<'a, T> = Option<C1<'a, T>>;
pub type AS = C1<'static, u8>;
impl<'a, T> C1<'a, T> { fn new(t: &'a T) -> Self { C1(t) } fn get(&self) -> &'a T {
    self.0 } fn sh(&self) -> &T { self.0 } fn with<'b>(self, o: &'b T) -> C1<'b, T> where 'a: 'b {
    C1(self.0) } fn st(t: &'a T) -> C1<'a, T> where T: 'static { C1(t) } }
impl<'a, T> M1<'a, T> { fn new(t: &'a mut T) -> Self { M1(t) } fn get(&mut self) -> &mut T {
    self.0 } fn into(self) -> &'a mut T { self.0 } }
impl<'a, T> I1<'a, T> { fn new(t: &'a T) -> Self { I1(Cell::new(t)) } fn put(&self, t: &'a T) {
    self.0.set(t) } fn take(&self) -> &'a T { self.0.get() } }
impl<'a, 'b> T2<'a, 'b> { fn one(&self) -> &'a u8 { self.0 } fn two(self) -> &'b u8 {
    self.1 } fn swap(self) -> T2<'b, 'a> { T2(self.1, self.0) } fn mix<'c>(self) -> T2<'c,
    'c> where 'a: 'c, 'b: 'c { T2(self.0, self.1) } }
pub trait G<'a> { fn g(&self) -> &'a u8; fn p(&self, x: &'a u8) {} }
impl<'a> G<'a> for C1<'a, u8> { fn g(&self) -> &'a u8 { self.0 } }
impl<'a, 'b> G<'a> for T2<'a, 'b> { fn g(&self) -> &'a u8 { self.0 } }
impl<'a> G<'a> for u8 { fn g(&self) -> &'a u8 { &1 } }
pub trait H { type O; fn o(self) -> Self::O; fn r(&self) -> Self::O; }
impl<'a> H for &'a u8 { type O = C1<'a, u8>; fn o(self) -> C1<'a, u8> {
    C1(self) } fn r(&self) -> C1<'a, u8> { C1(self) } }
impl<'a, 'b> H for T2<'a, 'b> { type O = &'b u8; fn o(self) -> &'b u8 {
    self.1 } fn r(&self) -> &'b u8 { self.1 } }
fn cond() -> bool { true }
fn u<T>(t: T) {}
fn id<T>(t: T) -> T { t }
fn rr<'x, T: ?Sized>(t: &'x T) -> &'x T { t }
fn st<T: 'static>(t: T) {}
fn sr(t: &'static u8) {}
fn b2<'x>(a: &'x u8, b: &'x u8) -> &'x u8 { a }
fn fa<'x, 'y>(a: &'x u8, b: &'y u8) -> &'x u8 { a }
fn o1<'x: 'y, 'y>(a: &'x u8, b: &'y u8) -> &'y u8 { a }
fn e1<'x: 'x>(a: &'x u8) -> &'x u8 { a }
fn gg<'x, X: G<'x>>(x: X) -> &'x u8 { x.g() }
fn gd<'x>(x: &dyn G<'x>) -> &'x u8 { x.g() }
fn hh<X: H>(x: X) -> X::O { x.o() }
fn hr<X: H>(x: &X) -> X::O { x.r() }
fn bg<'x>(x: C1<'x, u8>) -> Box<dyn G<'x> + 'x> { Box::new(x) }
fn im<'x>(x: &'x u8) -> impl G<'x> + 'x { C1(x) }
fn mc<'x>(x: &mut &'x u8, y: &'x u8) { *x = y; }
fn vv<'x>(v: &mut Vec<&'x u8>, y: &'x u8) { v.push(y); }
fn ap<A, B>(a: A, f: impl FnOnce(A) -> B) -> B { f(a) }
fn hf(f: impl for<'q> Fn(&'q u8) -> &'q u8) {}
fn hc<'x>(f: impl Fn(&'x u8) -> &'x u8, x: &'x u8) -> &'x u8 { f(x) }
fn fp<'x>(f: fn(&'x u8) -> &'x u8, x: &'x u8) -> &'x u8 { f(x) }
fn dd<'x>(d: &'x dyn Debug) {}
fn bd<'x>(d: Box<dyn Debug + 'x>) -> Box<dyn Debug + 'x> { d }
"""


NUMBER_TYPE = ('u8',)


def lifetimes_type(t, f=lambda l: l):
    k = t[0]
    if k == 'u8':
        return 'u8'
    a = [f(x) if isinstance(x, str) else lifetimes_type(x, f) for x in t[1:]]
    sp = lambda l: l + ' ' if l else ''
    lt = lambda l: l or "'_"
    return {
        'R': lambda: f'&{sp(a[0])}{a[1]}', 'M': lambda: f'&{sp(a[0])}mut {a[1]}',
        'C': lambda: f'C1<{lt(a[0])}, u8>', 'I': lambda: f'I1<{lt(a[0])}, u8>',
        'X': lambda: f'M1<{lt(a[0])}, u8>', 'K': lambda: f'K1<{lt(a[0])}>',
        'T': lambda: f'T2<{lt(a[0])}, {lt(a[1])}>', 'N': lambda: f'N2<{lt(a[0])}, {lt(a[1])}>',
        'O': lambda: f'Option<{a[0]}>', 'V': lambda: f'Vec<{a[0]}>', 'D': lambda: f'D1<{lt(a[0])}>',
        'G': lambda: f'Box<dyn G<{lt(a[0])}> + {lt(a[1])}>',
        'B': lambda: f'Box<dyn Debug + {lt(a[0])}>',
        'FP': lambda: f'fn(&{sp(a[0])}u8) -> &{sp(a[0])}u8',
    }[k]()


def without_lifetimes(t):
    return tuple(
        (
            '' if isinstance(x, str) and i else without_lifetimes(x) if isinstance(x, tuple) else x
            for i, x in enumerate(t)
        )
    )


RU = ('R', '', NUMBER_TYPE)


MU = ('M', '', NUMBER_TYPE)


CU = ('C', '')


IU = ('I', '')


XU = ('X', '')


TU = ('T', '', '')


DU = ('D', '')


GU = ('G', '', '')


BU = ('B', '')


POINTER_TYPE = ('FP', '')


OR = ('O', RU)


VR = ('V', RU)


RR = ('R', '', RU)


MR = ('M', '', RU)


KU = ('K', '')


NU = ('N', '', '')


LIFETIMES_TYPES = [RU] * 7 + [MU] * 2 + [CU] * 4 + [IU] * 2 + [XU] * 2 + [TU] * 3 + [
    DU, GU, GU, BU, OR, OR, VR, RR, MR, MR, POINTER_TYPE, NU
]


class Lifetimes:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0
        self.vars = []
        self.lts = ["'a", "'b"]
        self.fuel = 0

    def new(self):
        self.count += 1
        return f'v{self.count}'

    def lt(self, p=0.5):
        return self.rnd.choice(self.lts + ["'static"]) if self.rnd.random() < p else ''

    def written(self, t, p=0.5):
        return lifetimes_type(t, lambda _: self.lt(p))

    def of(self, t):
        return [n for n, ty, m in self.vars if ty == t]

    def ofm(self, t):
        return [n for n, ty, m in self.vars if ty == t and m]

    def ex(self, t, depth=0):
        self.fuel += 1
        if depth > 3 or self.fuel > 40:
            L = self.of(t)
            return self.rnd.choice(L) if L else self.base(t)
        L = [(4, lambda n=n: n) for n in self.of(t)]

        def a(w, *f):
            L.extend(((w, x) for x in f))
        e = lambda x: self.ex(x, depth + 1)
        tf = lambda: self.rnd.random() < 0.35
        L1 = lambda: f'::<{self.lt(1)}>' if tf() else ''
        k = t[0]
        if t == NUMBER_TYPE:
            return self.rnd.choice(['1', '2'] + [n for n, ty, m in self.vars if ty == NUMBER_TYPE])
        if t == RU:
            locs = [n for n, ty, m in self.vars if ty == NUMBER_TYPE]
            a(2, lambda: '&1' if not locs else f'&{self.rnd.choice(locs)}')
            a(
                1, lambda: f'&*{e(MU)}', lambda: f'{e(CU)}.0', lambda: f'{e(CU)}.get()',
                lambda: f'{e(CU)}.sh()', lambda: f'{e(TU)}.0', lambda: f'{e(TU)}.1',
                lambda: f'{e(TU)}.one()', lambda: f'{e(TU)}.two()', lambda: f'{e(IU)}.take()',
                lambda: f'&*{e(XU)}.0', lambda: f'*{e(RR)}', lambda: f'*{e(MR)}',
                lambda: f'&**{e(MR)}', lambda: f'{e(OR)}.unwrap()', lambda: f'{e(VR)}[0]',
            )
            a(
                1, lambda: f'b2({e(RU)}, {e(RU)})', lambda: f'fa({e(RU)}, {e(RU)})',
                lambda: f'o1({e(RU)}, {e(RU)})', lambda: f'e1{L1()}({e(RU)})',
                lambda: f'gg({e(CU)})', lambda: f'gg({e(TU)})', lambda: f'gd(&{e(CU)})',
                lambda: f'gd(&*{e(GU)})', lambda: f'{e(GU)}.g()', lambda: f'hh({e(TU)})',
                lambda: f'hr(&{e(TU)})', lambda: f'im({e(RU)}).g()', lambda: f'id({e(RU)})',
                lambda: f'rr({e(RU)})', lambda: f'ap({e(RU)}, |x| x)',
                lambda: f'hc(|x| x, {e(RU)})', lambda: f'fp({e(POINTER_TYPE)}, {e(RU)})',
                lambda: f'{e(POINTER_TYPE)}({e(RU)})', lambda: f'hc(|x| {e(RU)}, {e(RU)})',
                lambda: f'({e(RU)} as {self.written(RU)})',
                lambda: f'id::<{self.written(RU, 1)}>({e(RU)})',
                lambda: f'if cond() {{ {e(RU)} }} else {{ {e(RU)} }}',
                lambda: f'{{ let {{}} = (); {e(RU)} }}'.replace('let {} = (); ', ''),
            )
            a(
                1, lambda: f'<T2<{self.lt(1)}, {self.lt(1)}>>::two({e(TU)})',
                lambda: f'<C1<{self.lt(1)}, u8> as G>::g(&{e(CU)})',
                lambda: f'<u8 as G<{self.lt(1)}>>::g(&1)',
            )
        elif t == MU:
            locs = [n for n, ty, m in self.vars if ty == NUMBER_TYPE and m]
            if locs:
                a(3, lambda: f'&mut {self.rnd.choice(locs)}')
            a(1, lambda: f'{e(XU)}.into()', lambda: f'&mut *{e(MU)}', lambda: f'id({e(MU)})')
            if self.ofm(XU):
                a(
                    2, lambda: f'{self.rnd.choice(self.ofm(XU))}.get()',
                    lambda: f'&mut *{self.rnd.choice(self.ofm(XU))}.0',
                )
        elif t == CU:
            a(
                1, lambda: f'C1({e(RU)})', lambda: f'C1::new({e(RU)})',
                lambda: f'C1::<{self.lt(1)}, u8>::new({e(RU)})', lambda: f'C1::<u8>({e(RU)})',
                lambda: f'AL::<{self.lt(1)}>::new({e(RU)})',
                lambda: f'AS::new({e(RU)})' if tf() else f'AL::new({e(RU)})',
                lambda: f'{e(CU)}.with({e(RU)})', lambda: f'hh({e(RU)})', lambda: f'hr(&{e(RU)})',
                lambda: f'{e(RU)}.o()', lambda: f'id({e(CU)})',
                lambda: f'<&{self.lt()} u8 as H>::o({e(RU)})', lambda: f'C1::st({e(RU)})',
            )
        elif t == IU:
            a(
                1, lambda: f'I1::new({e(RU)})', lambda: f'I1::<{self.lt(1)}, u8>::new({e(RU)})',
                lambda: f'I1(Cell::new({e(RU)}))',
            )
        elif t == XU:
            a(
                1, lambda: f'M1::new({e(MU)})', lambda: f'M1({e(MU)})',
                lambda: f'M1::<{self.lt(1)}, u8>({e(MU)})',
            )
        elif t == TU:
            a(
                1, lambda: f'T2({e(RU)}, {e(RU)})', lambda: f'{e(TU)}.swap()',
                lambda: f'{e(TU)}.mix()',
                lambda: f'T2::<{self.lt(1)}, {self.lt(1)}>({e(RU)}, {e(RU)})',
                lambda: f'{e(TU)}.mix::<{self.lt(1)}>()' if tf() else f'id({e(TU)})',
            )
        elif t == DU:
            a(1, lambda: f'D1({e(RU)})')
        elif t == GU:
            a(
                1, lambda: f'Box::new({e(CU)})', lambda: f'Box::new({e(TU)})',
                lambda: f'bg({e(CU)})', lambda: f'Box::new(1u8)',
            )
        elif t == BU:
            a(
                1, lambda: f'Box::new({e(RU)})', lambda: f'bd(Box::new({e(RU)}))',
                lambda: f'bd({e(BU)})',
            )
        elif t == POINTER_TYPE:
            a(
                1, lambda: '(|x| x)', lambda: f'rr::<u8>', lambda: f'e1',
                lambda: f'id::<{self.written(RU, 1)}>',
            )
        elif t == OR:
            a(
                1, lambda: f'Some({e(RU)})', lambda: 'None',
                lambda: f'None::<{self.written(RU, 1)}>', lambda: f'{e(OR)}.or({e(OR)})',
                lambda: f'{e(VR)}.pop()', lambda: f'{e(OR)}.map(|x| x)',
                lambda: f'{e(VR)}.first().copied()',
                lambda: f'Some::<{self.written(RU, 1)}>({e(RU)})',
            )
        elif t == VR:
            a(
                1, lambda: f'vec![{e(RU)}]', lambda: f'vec![{e(RU)}, {e(RU)}]',
                lambda: f'Vec::<{self.written(RU, 1)}>::new()',
                lambda: f'{e(VR)}.into_iter().map(|x| x).collect::<Vec<_>>()',
                lambda: f'{e(VR)}.clone()',
            )
        elif t == RR:
            locs = [n for n, ty, m in self.vars if ty == RU]
            a(2, lambda: f'&{self.rnd.choice(locs)}' if locs else f'&{e(RU)}')
            a(1, lambda: f'&*{e(MR)}', lambda: f'&{e(CU)}.0')
        elif t == MR:
            locs = self.ofm(RU)
            a(3, lambda: f'&mut {self.rnd.choice(locs)}' if locs else f'&mut {e(RU)}')
            a(1, lambda: f'&mut {e(VR)}[0]')
        elif t == NU:
            a(1, lambda: f'N2({e(MR)})')
        elif t == KU:
            a(1, lambda: 'K1(|x| {})')
        w = [x for x, _ in L]
        return self.rnd.choices(L, w)[0][1]()

    def base(self, t):
        if t == MU:
            return '&mut 5'
        return {
            RU: '&1', CU: 'C1(&1)', IU: 'I1::new(&1)', XU: 'M1(&mut 5)', TU: 'T2(&1, &1)',
            DU: 'D1(&1)', GU: 'Box::new(1u8)', BU: 'Box::new(1u8)', POINTER_TYPE: '(|x| x)',
            OR: 'None', VR: 'vec![]', RR: '&&1', MR: '&mut &1', NU: 'N2(&mut &1)', KU: 'K1(|x| {})',
            NUMBER_TYPE: '1',
        }[t]

    def e(self, t):
        self.fuel = 0
        return self.ex(t)

    def stmt(self):
        rnd = self.rnd.random()
        R = self.rnd
        if rnd < 0.45:
            t = R.choice(LIFETIMES_TYPES + [NUMBER_TYPE, NUMBER_TYPE, NUMBER_TYPE])
            x = self.e(t)
            n = self.new()
            m = R.random() < 0.6
            if R.random() < 0.4 and t != POINTER_TYPE:
                ann = f': {self.written(t, 0.4)}'
            else:
                ann = ': fn(_) -> _' if t == POINTER_TYPE else ''
            self.vars.append((n, t, m))
            return f"let {('mut ' if m else '')}{n}{ann} = {x};"
        if rnd < 0.55:
            c = [(n, t) for n, t, m in self.vars if m]
            if c:
                n, t = R.choice(c)
                return f'{n} = {self.e(t)};'
        if rnd < 0.62:
            return f'mc({self.e(MR)}, {self.e(RU)});'
        if rnd < 0.67:
            return f'*{self.e(MR)} = {self.e(RU)};'
        if rnd < 0.71:
            return f'{self.e(IU)}.put({self.e(RU)});'
        if rnd < 0.74:
            return f'vv(&mut {self.e(VR)}, {self.e(RU)});'
        if rnd < 0.77:
            return f"hf(|x| {R.choice(['x', self.e(RU)])});"
        if rnd < 0.79:
            return R.choice([f'sr({self.e(RU)});', f'st({self.e(R.choice(LIFETIMES_TYPES))});'])
        if rnd < 0.85 and self.vars:
            return f'u({R.choice(self.vars)[0]});'
        if rnd < 0.92:
            keep = len(self.vars)
            b = ' '.join((self.stmt() for _ in range(R.choice([1, 2]))))
            del self.vars[keep:]
            return f'if cond() {{ {b} }}'
        if rnd < 0.96:
            t = R.choice([TU, CU])
            x = self.e(t)
            a, b = (self.new(), self.new())
            if t == TU:
                self.vars += [(a, RU, False), (b, RU, False)]
                return f"let {R.choice(['T2', f'T2::<{self.lt(1)}, {self.lt(1)}>'])}({a}, {b}) = {x};"
            self.vars.append((a, RU, False))
            return f"let {R.choice(['C1', f'C1::<{self.lt(1)}, u8>'])}({a}) = {x};"
        return f'let _ = {self.e(R.choice(LIFETIMES_TYPES))};'


def lifetimes_function(rnd, i, size=None):
    g = Lifetimes(rnd)
    ps = []
    bounds = rnd.choice(["'a, 'b", "'a, 'b", "'a, 'b: 'a", "'a: 'b, 'b"])
    for n in 'pqr'[:rnd.choice([1, 2, 2, 3])]:
        t = rnd.choice(LIFETIMES_TYPES + [NUMBER_TYPE, NUMBER_TYPE])
        m = rnd.random() < 0.5
        if t == POINTER_TYPE:
            only = rnd.choice(g.lts)
            written = lifetimes_type(t, lambda _, only=only: only)
        else:
            written = lifetimes_type(t, lambda _: g.lt(0.7))
        ps.append(f"{'mut ' if m else ''}{n}: {written}")
        g.vars.append((n, t, m))
    ret = rnd.choice(LIFETIMES_TYPES) if rnd.random() < 0.75 else None
    body = [g.stmt() for _ in range(size or rnd.choice([0, 1, 1, 2, 2, 3, 4, 5]))]
    if ret:
        body.append(g.e(ret))
    if ret and ret != POINTER_TYPE:
        rnd = (
            f" -> "
            f"{lifetimes_type(ret, lambda _: rnd.choice(g.lts + g.lts + [chr(39) + 'static']))}"
        )
    else:
        rnd = f' -> {lifetimes_type(ret, lambda _, l=rnd.choice(g.lts): l)}' if ret else ''
    return f"fn f{i}<{bounds}>({', '.join(ps)}){rnd} {{ {' '.join(body)} }}"


@topic("lifetimes", is_precise=True)
def lifetimes(rnd: random.Random) -> Program:
    """declarations with lifetimes, bounds, objects, and types of every variance, and functions that
    move values between them: which functions are rejected"""
    return Parts(LIFETIMES, [lifetimes_function(rnd, i) for i in range(150)], is_strict=True)


GUARDS = """\
#![allow(warnings)]
use std::future::Future;
use std::pin::Pin;
use std::ops::{Deref, DerefMut, Add};
use std::borrow::Cow;
pub struct W(u8, String);
pub struct S3 { a: W, b: W, c: u8 }
pub struct Gd<'x>(&'x mut W);
impl Drop for Gd<'_> { fn drop(&mut self) {} }
impl Deref for Gd<'_> { type Target = W; fn deref(&self) -> &W { self.0 } }
impl DerefMut for Gd<'_> { fn deref_mut(&mut self) -> &mut W { self.0 } }
pub trait Lend { type It<'s> where Self: 's; fn nx<'s>(&'s mut self) -> Option<Self::It<'s>>; }
pub struct Win<'x>(&'x mut [u8]);
impl<'x> Lend for Win<'x> { type It<'s> = &'s mut [u8] where 'x: 's;
    fn nx<'s>(&'s mut self) -> Option<&'s mut [u8]> { Some(&mut self.0[..]) } }
fn lnx<L: Lend>(l: &mut L) -> Option<L::It<'_>> { l.nx() }
impl<'x> Add<&'x W> for &'x W { type Output = &'x u8; fn add(self, o: &'x W) -> &'x u8 { &self.0 } }
async fn ay<'x>(w: &'x W) -> &'x u8 { &w.0 }
async fn am(w: &mut W) { w.0 = 1; }
async fn ar<'x>(w: &'x mut W) -> &'x mut u8 { &mut w.0 }
async fn tick() {}
fn bf<'x>(w: &'x W) -> Pin<Box<dyn Future<Output = &'x u8> + 'x>> { Box::pin(async move { &w.0 }) }
fn bg<'x>(w: &'x mut W) -> Pin<Box<dyn Future<Output = ()> + 'x>> { Box::pin(am(w)) }
fn hr<F>(f: F) where F: for<'q> Fn(&'q W) -> &'q u8 {}
fn hm<F>(f: F) where F: for<'q> FnMut(&'q mut W) -> &'q mut u8 {}
fn once<R>(f: impl FnOnce() -> R) -> R { f() }
fn many(mut f: impl FnMut()) { f(); f(); }
fn comp<'x, A>(a: &'x A, f: impl Fn(&'x A) -> &'x u8 + 'x) -> impl Fn() -> &'x u8 + 'x {
    move || f(a) }
fn cond() -> bool { true }
fn u<T>(t: T) {}
fn ur<T: ?Sized>(t: &T) {}
fn um<T: ?Sized>(t: &mut T) {}
fn w() -> W { W(1, String::new()) }
fn s3() -> S3 { S3 { a: w(), b: w(), c: 1 } }
fn cw<'x>(w: &'x W) -> Cow<'x, str> { Cow::Borrowed(&w.1) }
"""


GUARDED_VALUES = [
    ('W', 'w()', 0), ('S', 's3()', 0), ('A', '[w(), w(), w()]', 0), ('V', 'vec![w(), w()]', 0),
    ('BX', 'Box::new(w())', 0), ('OW', 'Some(w())', 0), ('BF', '[1u8, 2, 3, 4]', 0),
    ('RW', '&{W}', 0), ('MW', '&mut {W}', 0), ('RW', '&*{MW}', 0), ('MW', '&mut *{MW}', 0),
    ('RU', '&{W}.0', 0), ('MU', '&mut {W}.0', 0), ('RU', '&{RW}.0', 0), ('MU', '&mut {MW}.0', 0),
    ('RU', '&*{MU}', 0), ('RW', '&{S}.a', 0), ('MW', '&mut {S}.a', 0), ('MW', '&mut {S}.b', 0),
    ('RW', '&{S}.b', 0), ('RU', '&{S}.c', 0), ('MU', '&mut {S}.c', 0), ('RW', '&{A}[0]', 0),
    ('MW', '&mut {A}[1]', 0), ('RW', '&{V}[0]', 0), ('MW', '&mut {V}[0]', 0), ('RW', '&{BX}', 0),
    ('MW', '&mut {BX}', 0), ('W', '*{BX}', 0), ('BX', 'Box::new({W})', 0), ('FU', 'ay({RW})', 1),
    ('FU', 'ay(&{W})', 1), ('FM', 'am({MW})', 1), ('FM', 'am(&mut {W})', 1),
    ('FM', 'am(&mut {S}.a)', 1), ('FM', 'am(&mut {S}.b)', 1), ('FR', 'ar({MW})', 1),
    ('FR', 'ar(&mut {W})', 1), ('PU', 'bf({RW})', 1), ('PU', 'bf(&{W})', 1), ('PM', 'bg({MW})', 1),
    ('PM', 'bg(&mut {W})', 1), ('FM', 'async {{ {W}.0 = 1; tick().await; {W}.0 = 2; }}', 1),
    ('FM', 'async move {{ ur(&{W}); }}', 1), ('FM', 'async {{ ur({RW}); tick().await; }}', 1),
    ('FM', 'async {{ um({MW}); }}', 1),
    ('FM', 'async {{ let r = &mut {S}.a; tick().await; r.0 = 1; }}', 1),
    ('FU', 'async move {{ &{RW}.0 }}', 1), ('RU', '{FU}.await', 1), ('RU', '{PU}.await', 1),
    ('MU', '{FR}.await', 1), ('RU', 'ay({RW}).await', 1), ('MU', 'ar({MW}).await', 1),
    ('RU', 'ay(&{W}).await', 1), ('CL', '|| &{W}.0', 0), ('CL', 'move || &{RW}.0', 0),
    ('CL', '|| &{RW}.0', 0), ('CL', '|| &{S}.a.0', 0), ('CM', '|| {{ {W}.0 += 1; }}', 0),
    ('CM', '|| {{ {S}.a.0 += 1; }}', 0), ('CM', '|| {{ {MW}.0 += 1; }}', 0),
    ('CM', '|| {{ {S}.b.0 += 1; }}', 0), ('CO', 'move || {W}', 0), ('CO', '|| {S}.a', 0),
    ('CL', 'comp({RW}, |x| &x.0)', 0), ('CL', 'comp({RW}, |x| {{ let y = &x.0; y }})', 0),
    ('RU', '{CL}()', 0), ('W', '{CO}()', 0), ('RU', 'once(|| &{W}.0)', 0),
    ('MU', 'once(|| &mut {W}.0)', 0), ('MW', 'once(|| &mut *{MW})', 0),
    ('RU', '(|| || &{W}.0)()()', 0), ('G', 'Gd(&mut {W})', 0), ('G', 'Gd({MW})', 0),
    ('G', 'Gd(&mut {S}.a)', 0), ('RU', '&{G}.0', 0), ('MU', '&mut {G}.0', 0), ('RW', '&{G}', 0),
    ('MW', '&mut {G}', 0), ('OM', 'Some(&mut {W})', 0), ('OM', '{V}.first_mut()', 0),
    ('OM', '{V}.iter_mut().next()', 0), ('OM', '{OW}.as_mut()', 0), ('MW', '{OM}.unwrap()', 0),
    ('OM', '{OM}.take()', 0), ('OM', '{OM}.as_deref_mut()', 0), ('W', '{OW}.unwrap()', 0),
    ('OW', '{OW}.take()', 0), ('OW', '{V}.pop()', 0), ('WN', 'Win(&mut {BF})', 0),
    ('WN', 'Win({MS})', 0), ('MS', 'lnx(&mut {WN}).unwrap()', 0), ('MS', '{WN}.nx().unwrap()', 0),
    ('MU', '&mut {MS}[0]', 0), ('RU', '&{MS}[0]', 0), ('MS', '&mut {BF}[1..]', 0),
    ('MS', '&mut {MS}[1..]', 0), ('RU', '{RW} + {RW}', 0), ('RU', '&{W} + &{W}', 0),
    ('RU', '{RW} + &{W}', 0), ('CO2', 'cw({RW})', 0), ('CO2', 'cw(&{W})', 0), ('W', '{S}.a', 0),
    ('W', '{S}.b', 0), ('S', 'S3 {{ a: w(), ..{S} }}', 0),
    ('S', 'S3 {{ a: {W}, b: w(), c: 1 }}', 0), ('RU', 'if cond() {{ {RU} }} else {{ {RU} }}', 0),
    ('MW', 'if cond() {{ {MW} }} else {{ {MW} }}', 0),
    ('RW', 'match {OW} {{ Some(ref x) => x, None => {RW} }}', 0),
    ('MW', 'match {OM} {{ Some(x) => x, None => {MW} }}', 0), ('RU', '{{ let t = {RU}; t }}', 0),
    ('RU', "'l: {{ if cond() {{ break 'l {RU}; }} {RU} }}", 0),
    ('RU', 'loop {{ if cond() {{ break {RU}; }} }}', 0),
]


GUARDED_COPIES = ('RW', 'RU')


class Guards:
    def __init__(self, rnd, is_async):
        self.rnd = rnd
        self.a = is_async
        self.count = 0
        self.vars = []
        self.d = 0

    def new(self):
        self.count += 1
        return f'v{self.count}'

    def var(self, t, mut=False):
        c = [n for n, ty, m in self.vars if ty == t and (m or not mut)]
        return self.rnd.choice(c[-3:]) if c else None

    def fill(self, x, depth=0):
        out = ''
        i = 0
        while i < len(x):
            if x.startswith('{{', i) or x.startswith('}}', i):
                out += x[i]
                i += 2
                continue
            if x[i] == '{':
                j = x.index('}', i)
                t = x[i + 1:j]
                i = j + 1
                v = self.var(t)
                if v is None or (
                    depth < 2 and self.rnd.random() < 0.12 and (t in ('RW', 'MW', 'RU', 'MU'))
                ):
                    if v is None and (
                        depth > 1 or (
                            t in (
                                'W', 'S', 'A', 'V', 'BF', 'BX', 'OW', 'WN', 'G'
                            ) and self.rnd.random() < 0.93
                        )
                    ):
                        return None
                    v = self.expr(t, depth + 1)
                    if v is None:
                        return None
                    v = f'({v})'
                out += v
                continue
            out += x[i]
            i += 1
        return out

    def expr(self, t, depth=0):
        c = [e for e in GUARDED_VALUES if e[0] == t and (self.a or not e[2])]
        for _ in range(4):
            v = self.fill(self.rnd.choice(c)[1], depth) if c else None
            if v:
                return v
        return None

    def block(self, k):
        keep = len(self.vars)
        self.d += 1
        b = ' '.join(filter(None, (self.stmt() for _ in range(k))))
        self.d -= 1
        del self.vars[keep:]
        return b

    def bind(self, t):
        n = self.new()
        self.vars.append((n, t, False))
        return n

    def pat(self):
        rnd = self.rnd.randrange(9)
        if rnd == 0:
            v = self.var('S')
            if v:
                a, b = (self.new(), self.new())
                self.vars += [(a, 'W', False), (b, 'RW', False)]
                return f'let S3 {{ a: {a}, b: ref {b}, .. }} = {v};'
        if rnd == 1:
            v = self.var('A')
            if v:
                a, b = (self.new(), self.new())
                self.vars += [(a, 'MW', False), (b, 'MW', False)]
                return f'let [{a}, .., {b}] = &mut {v};'
        if rnd == 2:
            v = self.var('A')
            if v:
                a, b = (self.new(), self.new())
                self.vars += [(a, 'RW', False), (b, 'MW', False)]
                return f'let [ref {a}, ref mut {b}, _] = {v};'
        if rnd == 3:
            v = self.var('A')
            if v:
                a = self.new()
                self.vars += [(a, 'W', True)]
                return f'let [mut {a}, ..] = {v};'
        if rnd in (4, 5):
            v = self.expr('OM')
            if v:
                n = self.new()
                self.vars.append((n, 'MW', False))
                b = self.block(self.rnd.choice([1, 2]))
                self.vars.pop()
                return f'if let Some({n}) = {v} {{ {b} }}' + (
                    f' else {{ {self.block(1)} }}' if self.rnd.random() < 0.4 else ''
                )
        if rnd == 6:
            v = self.var('V')
            if v:
                n = self.new()
                m = self.new()
                self.vars += [(n, 'RW', False), (m, 'RW', False)]
                b = self.block(1)
                self.vars.pop()
                self.vars.pop()
                return f'if let [{n}, .., {m}] = &{v}[..] {{ {b} }}'
        if rnd == 7:
            v = self.var('OW', True)
            if v:
                n = self.new()
                self.vars.append((n, 'MW', False))
                b = self.block(1)
                self.vars.pop()
                return f'match {v} {{ Some(ref mut {n}) => {{ {b} }} None => {{ {self.block(1)} }} }}'
        if rnd == 8:
            v = self.var('S')
            if v:
                a, b = (self.new(), self.new())
                self.vars += [(a, 'MW', False), (b, 'MW', False)]
                return f'let S3 {{ a: {a}, b: {b}, .. }} = &mut {v};'
        return None

    def stmt(self):
        for _ in range(5):
            rnd = self.rnd.random()
            R = self.rnd
            if rnd < 0.5:
                e = R.choice([e for e in GUARDED_VALUES if self.a or not e[2]])
                v = self.fill(e[1])
                if v:
                    n = self.new()
                    m = R.random() < 0.75
                    self.vars.append((n, e[0], m))
                    return f"let {('mut ' if m else '')}{n} = {v};"
            elif rnd < 0.62 and self.vars:
                n, t, m = R.choice(self.vars[-6:])
                return R.choice([f'ur(&{n});', f'u({n});', f'ur(&{n});', f'um(&mut {n});'])
            elif rnd < 0.72:
                c = [
                    (n, t)
                    for n, t, m in self.vars
                    if m and t not in ('CL', 'CM', 'CO', 'FM', 'FU', 'FR')
                ]
                if c:
                    n, t = R.choice(c)
                    v = self.expr(t)
                    if v:
                        return f'{n} = {v};'
            elif rnd < 0.76:
                v = self.var('MW') or self.var('W', True)
                if v:
                    return f'{v}.0 = 1;'
            elif rnd < 0.8:
                v = self.var('CM')
                if v:
                    return R.choice([f'{v}();', f'many(&mut {v});', f'many({v});'])
            elif rnd < 0.83 and self.a:
                v = self.var('FM') or self.var('PM')
                if v:
                    return f'{v}.await;'
            elif rnd < 0.92:
                v = self.pat()
                if v:
                    return v
            elif self.d < 2:
                b = self.block(R.choice([1, 2]))
                return R.choice(
                    [
                        f'if cond() {{ {b} }}', f'while cond() {{ {b} }}',
                        f'loop {{ {b} if cond() {{ break; }} }}', f'hr(|x| {{ {b} &x.0 }});',
                        f'many(|| {{ {b} }});', f'once(|| {{ {b} }});',
                    ]
                )
        return ''


def guards_function(rnd, i, size=None):
    a = rnd.random() < 0.5
    g = Guards(rnd, a)
    ps = [
        ("p: &'a mut W", 'p', 'MW'), ("q: &'a W", 'q', 'RW'), ('mut o: W', 'o', 'W'),
        ('mut s: S3', 's', 'S'), ('mut v: Vec<W>', 'v', 'V'), ("x: Option<&'a mut W>", 'x', 'OM'),
        ('mut ar: [W; 3]', 'ar', 'A'), (
            "b: &'a mut [u8]", 'b', 'MS'
        ), ("mut gd: Gd<'a>", 'gd', 'G'),
    ]
    ps = rnd.sample(ps, rnd.choice([2, 3, 3]))
    g.vars = [(n, t, 'mut ' in p.split(':')[0]) for p, n, t in ps]
    ret = rnd.choice(['RU', 'MU', 'RW', 'MW', None, None, None, None])
    body = [g.stmt() for _ in range(size or rnd.choice([2, 3, 4, 5, 6, 7, 8]))]
    if ret:
        body.append(g.expr(ret) or 'loop {}')
    rnd = {
        'RU': " -> &'a u8", 'MU': " -> &'a mut u8", 'RW': " -> &'a W", 'MW': " -> &'a mut W",
        None: '',
    }[ret]
    return (
        f"{('async ' if a else '')}fn f{i}<'a>({', '.join((p for p, _, _ in ps))}){rnd} {{ "
        f"{' '.join(filter(None, body))} }}"
    )


def has_unused_future(text: str) -> bool:
    """A future that nothing uses after it is made. For rustc, its end uses what it borrows."""
    made = re.finditer(r"let (?:mut )?(v\d+) = async ", text)
    return any(not re.search(rf"\b{m[1]}\b", text[m.end():]) for m in made)


@topic("guards", is_precise=True, accepts_item=has_unused_future)
def guards(rnd: random.Random) -> Program:
    """futures, lending iterators, slice patterns, partial moves, updates of structs, guards, and
    nested closures: which functions the borrow checker rejects"""
    return Parts(GUARDS, [guards_function(rnd, i) for i in range(150)], is_strict=True)


BINDERS = """\
#![allow(warnings)]
use std::any::TypeId;
trait Out { type O; }
trait Tr<'x> { type A; }
trait L { type B<'x>; type C<'x, T>; }
trait Ob<'x> {}
trait Pl {}
trait Sta: 'static {}
struct S<'a>(&'a ());
impl<'a> Out for S<'a> { type O = &'a u8; }
struct P<'a, 'b>(&'a (), &'b ());
impl<'a, 'b> Out for P<'a, 'b> { type O = (&'b u8, &'a u16); }
struct G<T>(T);
impl<T> Out for G<T> { type O = Option<T>; }
struct H<'a, T>(&'a (), T);
impl<'a, T: Out> Out for H<'a, T> { type O = (T::O, &'a u8); }
struct F<'a>(&'a ());
impl<'a> Out for F<'a> { type O = for<'b> fn(&'b u8, &'a u8); }
struct D<'a>(&'a ());
impl<'a> Out for D<'a> { type O = Box<dyn for<'b> Fn(&'b u8, &'a u8) + 'a>; }
impl<'x> Tr<'x> for u8 { type A = &'x u8; }
impl<'x, 'y> Tr<'x> for S<'y> { type A = (&'x u8, &'y u8); }
impl L for u8 { type B<'x> = &'x u16; type C<'x, T> = (T, &'x u8); }
struct W<'a, T>(&'a (), T);
fn eq<T: 'static, U: 'static>() -> u8 { (TypeId::of::<T>() == TypeId::of::<U>()) as u8 }
"""


STATIC = "'static"


def bound_type(t):
    k, l, c, binder = t
    f = f"for<{', '.join(binder)}> " if binder else ''
    self = [bound_type(x) for x in c]
    if k in ('u8', 'u16'):
        return k
    if k == 'ref':
        return f'&{l[0]} {self[0]}'
    if k == 'mut':
        return f'&{l[0]} mut {self[0]}'
    if k == 'tup':
        return '(' + ''.join((x + ', ' for x in self)) + ')'
    if k == 'vec':
        return f'Vec<{self[0]}>'
    if k == 'w':
        return f'W<{l[0]}, {self[0]}>'
    if k == 'fn':
        return f"{f}fn({', '.join(self[:-1])}) -> {self[-1]}"
    if k == 'dyn':
        return f"Box<dyn {f}Fn({', '.join(self[:-1])}) -> " + (
            f'({self[-1]})' if 'dyn' in self[-1] else self[-1]
        ) + f' + {l[0]}>'
    if k == 'ob':
        return f'Box<dyn {f}Ob<{l[1]}> + {l[0]}>'
    if k == 'obr':
        return f'&{l[0]} (dyn Ob<{l[1]}> + {l[0]})'
    if k == 'pl':
        return f'&{l[0]} dyn Pl'
    if k == 'sta':
        return f'&{l[0]} dyn Sta'
    if k == 'S':
        return f'<S<{l[0]}> as Out>::O'
    if k == 'P':
        return f'<P<{l[0]}, {l[1]}> as Out>::O'
    if k == 'G':
        return f'<G<{self[0]}> as Out>::O'
    if k == 'H':
        return f'<H<{l[0]}, S<{l[1]}>> as Out>::O'
    if k == 'F':
        return f'<F<{l[0]}> as Out>::O'
    if k == 'D':
        return f'<D<{l[0]}> as Out>::O'
    if k == 'T':
        return f'<u8 as Tr<{l[0]}>>::A'
    if k == 'T2':
        return f'<S<{l[0]}> as Tr<{l[1]}>>::A'
    if k == 'B':
        return f'<u8 as L>::B<{l[0]}>'
    if k == 'C':
        return f'<u8 as L>::C<{l[0]}, {self[0]}>'
    if k == 'opt':
        return f'Option<{self[0]}>'
    raise Exception(k)


def node(k, l=(), c=(), binder=()):
    return (k, tuple(l), tuple(c), tuple(binder))


BYTE_NODE, SHORT_NODE = node('u8'), node('u16')
ref_node = lambda l, t=BYTE_NODE: node('ref', [l], [t])


UNIT_NODE = node('tup')


class Binders:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0

    def new(self):
        self.count += 1
        return f"'l{self.count}"

    def lifetime(self, scope):
        return self.rnd.choice(scope * 3 + [STATIC]) if scope else STATIC

    def type(self, depth, scope):
        rnd = self.rnd
        k = rnd.random()
        l = self.lifetime(scope)
        m = self.lifetime(scope)
        if depth <= 0:
            return ref_node(l) if scope and k < 0.6 else rnd.choice([BYTE_NODE, SHORT_NODE])
        sub = lambda scope=scope: self.type(depth - 1, scope)
        if k < 0.14:
            return node(
                rnd.choice(['ref', 'ref', 'mut']), [l],
                [sub([l] if l != STATIC and rnd.random() < 0.85 else [] if l == STATIC else scope)],
            )
        if k < 0.22:
            return node('tup', [], [sub() for _ in range(rnd.randint(1, 3))])
        if k < 0.27:
            return node('vec', [], [sub()])
        if k < 0.31:
            return node('w', [l], [sub()])
        if k < 0.6:
            return self.signature('fn', [], depth, scope)
        if k < 0.69:
            return self.signature('dyn', [l], depth, scope)
        if k < 0.71:
            b = self.new()
            return node('ob', [l, b], [], [b])
        if k < 0.73:
            return node('obr', [l, m])
        if k < 0.75:
            return node(rnd.choice(['pl', 'sta']), [l])
        k = rnd.choice(['S', 'P', 'G', 'H', 'F', 'D', 'T', 'T2', 'B', 'C'])
        return node(
            k, [l, m][:{'P': 2, 'H': 2, 'T2': 2, 'G': 0}.get(k, 1)], [sub()] if k in 'GC' else []
        )

    def signature(self, k, l, depth, scope):
        binder = [self.new() for _ in range(self.rnd.choice([0, 1, 1, 1, 2, 2]))]
        ps = [self.type(depth - 1, scope + binder) for _ in range(self.rnd.randint(1, 2))]
        used = [
            x
            for x in binder
            if self.rnd.random() < 0.6 and any((x in free_lifetimes(p) for p in ps))
        ]
        if used:
            ps.append(node('tup', [], [ref_node(x) for x in used]))
        return node(
            k, l,
            ps + [self.type(depth - 1, scope + used) if self.rnd.random() < 0.5 else UNIT_NODE],
            binder,
        )


def free_lifetimes(t):
    k, l, c, binder = t
    out = set(l) - {STATIC}
    for x in c:
        out |= free_lifetimes(x)
    return out - set(binder)


def expanded(t, new):
    k, l, c, binder = t
    c = [expanded(x, new) for x in c]
    if k in 'SPGHFDTBC' or k == 'T2':
        if k in ('S', 'T'):
            return ref_node(l[0])
        if k == 'P':
            return node('tup', [], [ref_node(l[1]), ref_node(l[0], SHORT_NODE)])
        if k == 'G':
            return node('opt', [], c)
        if k == 'H':
            return node('tup', [], [ref_node(l[1]), ref_node(l[0])])
        if k == 'B':
            return ref_node(l[0], SHORT_NODE)
        if k == 'C':
            return node('tup', [], [c[0], ref_node(l[0])])
        if k == 'T2':
            return node('tup', [], [ref_node(l[1]), ref_node(l[0])])
        b = new()
        f = [ref_node(b), ref_node(l[0]), UNIT_NODE]
        return node('fn', [], f, [b]) if k == 'F' else node('dyn', [l[0]], f, [b])
    return node(k, l, c, binder)


def outlives(t):
    k, l, c, binder = t
    return {l[0]} if k in ('pl', 'sta') else free_lifetimes(t)


def has_implied_bounds(t):
    k, l, c, binder = t
    if k in ('ref', 'mut') and outlives(c[0]) - {l[0], STATIC}:
        return True
    if k == 'obr' and l[1] not in (l[0], STATIC):
        return True
    return any((has_implied_bounds(x) for x in c))


def renamed(t, rnd, m):
    k, l, c, binder = t
    m = dict(m)
    binder = list(binder)
    for x in binder:
        m[x] = f"'n{rnd.randrange(10 ** 6)}"
    l = [m.get(x, x) for x in l]
    binder = [m[x] for x in binder]
    rnd.shuffle(binder)
    return node(k, l, [renamed(x, rnd, m) for x in c], binder)


def uses_of(t, path=(), scope=()):
    k, l, c, binder = t
    scope = scope + tuple(binder)
    out = []
    if k != 'ob':
        out += [(path, i, scope) for i in range(len(l))]
    else:
        out += [(path, 0, scope[:len(scope) - len(binder)])]
    for i, x in enumerate(c):
        out += uses_of(x, path + (i,), scope)
    return out


def with_lifetime(t, path, i, new):
    k, l, c, binder = t
    if not path:
        l = list(l)
        l[i] = new
        return node(k, l, c, binder)
    c = list(c)
    c[path[0]] = with_lifetime(c[path[0]], path[1:], i, new)
    return node(k, l, c, binder)


def similar(rnd, t):
    t = renamed(t, rnd, {})
    if rnd.random() < 0.25:
        return t
    for _ in range(rnd.choice([1, 1, 2])):
        us = uses_of(t)
        if not us:
            break
        p, i, scope = rnd.choice(us)
        t = with_lifetime(t, p, i, rnd.choice(list(scope) * 2 + [STATIC]))
    return t


@topic("binders")
def binders(rnd: random.Random) -> Program:
    """function pointers and objects with `for<\'a>` inside of one another: which types are the same
    for `TypeId`, and which are subtypes of which"""
    writer, items, calls = Binders(rnd), [], []
    for i in range(20):
        kind = writer.type(3, [])
        whole = expanded(kind, writer.new)
        others = [whole, similar(rnd, kind), similar(rnd, whole), similar(rnd, whole)]
        same = ", ".join(f"eq::<{bound_type(kind)}, {bound_type(other)}>()" for other in others)
        items.append(f"fn e{i}() {{ println!(\"{i} {{:?}}\", [{same}]); }}")
        calls.append(f"e{i}();")
        pairs = [(a, b) for other in others[:3] for a, b in ((kind, other), (other, kind))]
        for a, b in pairs:
            # rustc does not know what follows from a type that is well-formed:
            # https://github.com/rust-lang/rust/issues/25860.
            if not any(has_implied_bounds(expanded(x, writer.new)) for x in (a, b)):
                items.append(f"fn s{len(items)}(x: {bound_type(a)}) -> {bound_type(b)} {{ x }}")
                calls.append("")
    return Parts(BINDERS, items, calls, is_strict=True)


OBJECTS = """\
#![allow(warnings)]
use std::any::Any;
use std::rc::Rc;
use std::sync::Arc;
trait Named: 'static { const NAME: &'static str; }
impl Named for u8 { const NAME: &'static str = "u8"; }
impl Named for u16 { const NAME: &'static str = "u16"; }
impl Named for String { const NAME: &'static str = "String"; }
trait Show { fn show(&self) -> String; fn change(&mut self); }
struct S0;
impl Show for S0 { fn show(&self) -> String { "S0".into() } fn change(&mut self) {} }
struct S1(u32);
impl Show for S1 {
    fn show(&self) -> String { format!("S1 {}", self.0) } fn change(&mut self) { self.0 += 1; }
}
struct S2(String, [u64; 3]);
impl Show for S2 {
    fn show(&self) -> String { format!("S2 {} {:?}", self.0, self.1) }
    fn change(&mut self) { self.0.push('!'); self.1[2] += 1; }
}
#[repr(align(32))] struct S3(u8);
impl Show for S3 {
    fn show(&self) -> String { format!("S3 {} {}", self.0, &raw const *self as usize % 32) }
    fn change(&mut self) { self.0 *= 2; }
}
impl Drop for S1 { fn drop(&mut self) { println!("  drop S1 {}", self.0); } }
impl Drop for S3 { fn drop(&mut self) { println!("  drop S3 {}", self.0); } }
"""

OBJECT_VALUES = ["S0", "S1(7)", 'S2("x".into(), [1, 2, 3])', "S3(5)"]
ARGUMENTS = ["u8", "u16", "String"]


@dataclasses.dataclass
class Super:
    """A supertrait. Its argument is a type, `X`, the parameter of the trait below, or nothing."""

    of: Trait
    argument: str
    # What its associated type has to be, if the trait below says so.
    output: str = ""


@dataclasses.dataclass
class Trait:
    """A trait of the topic `objects`."""

    index: int
    has_argument: bool
    has_output: bool
    # Whether an impl for all types has it.
    is_for_all: bool
    supers: list[Super]
    autos: list[str]

    def path(self, argument: str, *outputs: str) -> str:
        inside = ", ".join([*([argument] if self.has_argument else []), *outputs])
        return f"T{self.index}" + (f"<{inside}>" if inside else "")

    def call(self, method: str, argument: str, value: str) -> str:
        path = f"T{self.index}" + (f"::<{argument}>" if self.has_argument else "")
        return f"{path}::{method}{self.index}({value})"

    def above(self, argument: str) -> list[tuple[Super, str]]:
        """All supertraits, with their arguments if this one has `argument`."""
        found = []
        for s in self.supers:
            own = argument if s.argument == "X" else s.argument
            found += [(s, own), *s.of.above(own)]
        return found


class Objects:
    """Traits, the types that have them, and conversions between their object types."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.traits = rnd, []
        for i in range(rnd.randint(3, 7)):
            self.traits.append(self.trait(i))

    def trait(self, i: int) -> Trait:
        rnd = self.rnd
        has_argument, is_for_all = rnd.random() < 0.6, rnd.random() < 0.25
        supers = []
        for _ in range(rnd.choice([0, 1, 1, 2, 2, 3]) if self.traits and not is_for_all else 0):
            of = rnd.choice(self.traits)
            argument = rnd.choice(ARGUMENTS + ["X"] * (3 * has_argument)) if of.has_argument else ""
            output = rnd.choice(ARGUMENTS) if of.has_output and rnd.random() < 0.3 else ""
            if all((s.of, s.argument) != (of, argument) for s in supers):
                supers.append(Super(of, argument, output))
        autos = [a for a in ("Send", "Sync", "Any") if rnd.random() < 0.15 and not is_for_all]
        has_output = not has_argument and not is_for_all and rnd.random() < 0.4
        return Trait(i, has_argument, has_output, is_for_all, supers, autos)

    @staticmethod
    def output(t: Trait, value: int) -> str:
        """The associated type of `t` for the type with the number `value`."""
        return ARGUMENTS[(t.index + value) % 3]

    def has(self, value: int, t: Trait) -> bool:
        """Whether the type with this number can have the trait."""
        fits = lambda s: not s.output or s.output == self.output(s.of, value)
        return all(fits(s) and self.has(value, s.of) for s in t.supers)

    def declaration(self, t: Trait) -> str:
        rnd, i = self.rnd, t.index
        above = [s.of.path(s.argument, *([f"O{s.of.index} = {s.output}"] if s.output else []))
                 for s in t.supers]
        above += t.autos + ["Show"] * (not t.supers or rnd.random() < 0.2)
        rnd.shuffle(above)
        name = "X::NAME" if t.has_argument else '"-"'
        shown = [s.of.call("m", s.argument, "self") for s in t.supers if rnd.random() < 0.4]
        shown = "".join(f" + &{x}" for x in ["self.show()", *shown])
        output = f"type O{i}: Named; " if t.has_output else ""
        output_name = f" + Self::O{i}::NAME" if t.has_output else ""
        bounds = f": {' + '.join(above)}" if above else ""
        parameter = "<X: Named>" if t.has_argument else ""
        text = (
            f"trait T{i}{parameter}{bounds} {{ {output}"
            f'fn m{i}(&self) -> String {{ format!("m{i} {{}} ", {name}){shown}{output_name} }} '
            f'fn r{i}(&mut self) -> String {{ self.change(); String::from("r{i} ") + &self.show() }} '
            f'fn b{i}(self: Box<Self>) -> String {{ String::from("b{i} ") + &self.show() }} '
            f"fn s{i}(self) -> u32 where Self: Sized {{ {i} }} }}\n"
            f"fn g{i}<{'X: Named, ' if t.has_argument else ''}U: {t.path('X')} + ?Sized>(u: &U) "
            f"-> String {{ u.m{i}() }}\n")
        if t.is_for_all:
            parameter = "X: Named, " if t.has_argument else ""
            return text + f"impl<{parameter}U: Show + ?Sized> {t.path('X')} for U {{}}\n"
        for value in range(len(OBJECT_VALUES)):
            if not self.has(value, t):
                continue
            for argument in ARGUMENTS if t.has_argument else [""]:
                own = f'fn m{i}(&self) -> String {{ format!("S{value} m{i} {argument} ") + &self.show() }}'
                output = f"type O{i} = {self.output(t, value)}; " if t.has_output else ""
                text += (f"impl {t.path(argument)} for S{value} "
                         f"{{ {output}{own if rnd.random() < 0.5 else ''} }}\n")
        return text

    def object(self, t: Trait, argument: str, value: int, autos: list[str]) -> str:
        """The object type of the trait that the type with the number `value` can become, with some
        of the auto traits."""
        outputs = {}
        for s, _ in [(Super(t, argument), argument), *t.above(argument)]:
            if s.of.has_output:
                outputs.setdefault(s.of.index, [s.of, ""])[1] += s.output
        stated = [f"O{i} = {self.output(of, value)}" for i, (of, by) in outputs.items() if not by]
        if stated and self.rnd.random() < 0.05:
            stated[0] = stated[0].split("=")[0] + "= " + self.rnd.choice(ARGUMENTS)
        named = [f" + {a}" for a in autos if self.rnd.random() < 0.4]
        return f"dyn {t.path(argument, *stated)}{''.join(named)}"

    def argument(self, t: Trait) -> str:
        return self.rnd.choice(ARGUMENTS) if t.has_argument else ""

    def target(self, t: Trait, argument: str) -> tuple[Trait, str]:
        """Another trait: mostly a supertrait of this one."""
        above, own = t.above(argument), self.rnd.random()
        if above and own < 0.9:
            s, of_super = self.rnd.choice(above)
            return s.of, of_super if own < 0.8 else self.argument(s.of)
        t = self.rnd.choice(self.traits)
        return t, self.argument(t)

    def item(self, n: int) -> str:
        rnd = self.rnd
        values = [(t, v) for t in self.traits for v in range(4) if self.has(v, t)]
        t, value = rnd.choice([(t, v) for t, v in values if t.supers and rnd.random() < 0.8] or values)
        argument, made = self.argument(t), OBJECT_VALUES[value]
        source = self.object(t, argument, value, ["Send", "Sync"])
        to, to_argument = self.target(t, argument)
        autos = [a for a in ("Send", "Sync") if a in source or rnd.random() < 0.05]
        target = self.object(to, to_argument, value, autos)
        if to.has_argument and rnd.random() < 0.15:
            target = target.replace(f"T{to.index}<{to_argument}", f"T{to.index}<_")
        k = rnd.choice(["&", "&", "&mut", "Box", "Box", "Rc", "Arc", "*", "dot", "generic", "in", "any"])
        shown = to.call("m", to_argument, "&*y")
        sizes = "std::mem::size_of_val(&*y), std::mem::align_of_val(&*y)"
        show = f'println!("{n} {{}} {{}} {{}}", {shown}, {sizes});'
        if k in ("Box", "Rc", "Arc"):
            last = f'println!("{n} {{}}", {to.call("b", to_argument, "y")});' if k == "Box" else ""
            body = (f"let x: {k}<{source}> = {k}::new({made}); let y: {k}<{target}> = x; {show} "
                    f"{last if rnd.random() < 0.5 else ''}")
        elif k == "&mut":
            body = (f"let mut s = {made}; let x: &mut ({source}) = &mut s; "
                    f"let y: &mut ({target}) = x; {show} "
                    f'println!("{n} {{}}", {to.call("r", to_argument, "&mut *y")});')
        elif k == "*":
            body = (f"let s = {made}; let x: *const ({source}) = &s; let y: *const ({target}) = x; "
                    f"let y = unsafe {{ &*y }}; {show}")
        elif k == "dot":
            body = f'let s = {made}; let x: &({source}) = &s; println!("{n} {{}}", x.m{to.index}());'
        elif k == "generic":
            given = f"::<{to_argument}, _>" if to.has_argument and rnd.random() < 0.7 else ""
            body = (f"let s = {made}; let x: &({source}) = &s; "
                    f'println!("{n} {{}}", g{to.index}{given}(x));')
        elif k == "in" and t.has_argument:
            inside = lambda text: text.replace(f"<{argument}", "<X", 1)
            body = (f"fn f<X: Named>(x: &({inside(source)})) -> &({inside(target)}) {{ x }} "
                    f"let s = {made}; let y = f::<{argument}>(&s); {show}")
        elif k == "any":
            asked = rnd.choice([value, rnd.randrange(4)])
            body = (f"let s = {made}; let x: &({source}) = &s; let y: &dyn Any = x; "
                    f'println!("{n} {{}} {{}}", y.is::<S{asked}>(), y.type_id() == '
                    f"std::any::TypeId::of::<S{value}>());")
        else:
            body = f"let s = {made}; let x: &({source}) = &s; let y: &({target}) = x; {show}"
        return f"fn i{n}() {{ {body} }}"


@topic("objects")
def objects(rnd: random.Random) -> Program:
    """trait objects of random hierarchies of traits, with impls for all types beside them: which
    object types become which others, through each kind of pointer, and what their methods do"""
    writer = Objects(rnd)
    head = OBJECTS + "".join(writer.declaration(t) for t in writer.traits).rstrip("\n")
    items = [writer.item(n) for n in range(40)]
    return Parts(head, items, [f"i{n}();" for n in range(len(items))], is_strict=True)


TOLD = """\
#![allow(warnings)]
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::Rc;
trait Has { type Of: ?Sized; }
trait Mark {}
impl Mark for u8 {}
impl<T: ?Sized> Mark for Box<T> where T: Mark {}
struct Good; struct Unsized; struct Local; struct Unmarked; struct Twice<T>(T); struct Boxed<T>(T);
impl Has for Good { type Of = u8; }
impl Has for Unsized { type Of = str; }
impl Has for Local { type Of = Rc<u8>; }
impl Has for Unmarked { type Of = String; }
impl<T> Has for Twice<T> { type Of = T; }
impl<T: Has> Has for Boxed<T> { type Of = Box<T::Of>; }
trait Tr: Sized {
    const C: u8 = 1; const NONE: Option<Self> = None; type A;
    fn m(&self) {} fn s() {} fn made() -> Self { loop {} } fn eat(self) {}
}
impl<T: Tr> Tr for Vec<T> { type A = u8; }
trait Sub: Tr {}
trait As { type X: Tr; }
trait Object {}
impl<X: Tr> Object for X {}
struct Needs<T: Tr>(T);
fn make<T>() -> T { loop {} }
fn needs<X: Tr>() {}
fn sees<X: Tr>(_: &X) {}
fn some<X: Tr>() -> Option<X> { None }
fn takes<X: Tr>(_: X) {}
fn is_send<X: Send>() {}
fn tie<T>(_: &T, _: &T) {}
"""
# For each bound the type whose `Of` lacks what it asks for, and that type.
TOLD_BOUNDS = {"": ("Unsized", "str"), "Send": ("Local", "Rc<u8>"), "Mark": ("Unmarked", "String")}
# The uses of an impl `Tr for W<T>`, where `B` is the type for `T`.
TOLD_USES = """\
fn f() { needs::<W<B>>() }
fn f() { takes(W(make::<B>())) }
fn f() { W(make::<B>()).m() }
fn f() { <W<B> as Tr>::m(&make()) }
fn f() { W::<B>::m(&make()) }
fn f() { Tr::m(&W(make::<B>())) }
fn f() { let _ = <W<B> as Tr>::s; }
fn f() -> u8 { <W<B> as Tr>::C }
fn f() -> u8 { W::<B>::C }
const F: u8 = <W<B> as Tr>::C;
const F: [u8; <W<B> as Tr>::C as usize] = [0];
static F: fn() = needs::<W<B>>;
fn f() { let _: <W<B> as Tr>::A = make(); }
fn f(_: <W<B> as Tr>::A) {}
struct F(<W<B> as Tr>::A);
fn f() { let _: &dyn Object = &W(make::<B>()); }
fn f(_: Needs<W<B>>) {}
struct F(Needs<W<B>>);
fn f() { let _ = Needs(W(make::<B>())); }
impl Sub for W<B> {}
struct F; impl As for F { type X = W<B>; }
fn f() { needs::<Vec<W<B>>>() }
fn f() -> impl Tr { W(make::<B>()) }
fn f() where W<B>: Tr {}
async fn f() { takes(W(make::<B>())) }
fn f() { let c = || takes(W(make::<B>())); c() }
fn f() { let x = make(); sees(&x); let _: W<B> = x; }
fn f() { let x = some(); let _: Option<W<B>> = x; }
fn f() { let w = W(make()); w.m(); let _: W<B> = w; }
fn f() { let w = W(make()); Tr::m(&w); let _: W<B> = w; }
fn f() { let x = <W<_> as Tr>::NONE; let _: Option<W<B>> = x; }
fn f() { let x = Tr::made(); let _: W<B> = x; }
fn f() { let g = W::made; let _: fn() -> W<B> = g; }
fn f() { let x = Needs(W(make())); let _: Needs<W<B>> = x; }
fn f() { let c = |x: &W<_>| x.m(); c(&W(make::<B>())); }
fn f() { let mut v = Vec::new(); v.push(W(make())); v[0].m(); let _: Vec<W<B>> = v; }
fn f() { let x = W(make()); let _: &dyn Object = &x; let _: W<B> = x; }
fn f() { let _: Option<W<B>> = Some(()).map(|_| Tr::made()); }
"""
# The same where only the bounds of a function tell something of `T`.
TOLD_GENERIC_USES = """\
fn f<T: Has>() where BOUND { needs::<W<T>>() }
fn f<T: Has>(x: W<T>) where BOUND { x.m() }
fn f<T: Has>(_: <W<T> as Tr>::A) where BOUND {}
fn f<T: Has>(_: Needs<W<T>>) where BOUND {}
struct Y<T>(T); impl<T: Has> Tr for Y<T> where BOUND { type A = u8; fn m(&self) { needs::<W<T>>() } }
impl<T: Has> Sub for W<T> where BOUND {}
struct Y<T>(T); impl<T: Has> As for Y<T> where BOUND { type X = W<T>; }
"""
# The uses of an impl of `W<T>` itself, of a function `free`, and of a struct `S<T, U>`.
TOLD_OWN_USES = """\
fn f() { W(make::<B>()).i() }
fn f() { W::<B>::i(&make()) }
fn f() { let _ = W::<B>::j; }
fn f() -> u8 { W::<B>::K }
const F: u8 = W::<B>::K;
fn f() { let x = W::NO; let _: Option<B> = x; }
fn f(x: Option<B>) { if let W::NO = x {} }
const F: Option<B> = W::NO;
fn f() { let x = W::j(); let _: Option<B> = x; }
fn f() { let g = W::j; let _: fn() -> Option<B> = g; }
fn f() { let w = W(make()); w.i(); let _: W<B> = w; }
"""
TOLD_FUNCTION_USES = """\
fn f() { free(make::<B>()) }
fn f() { let g = free; g(make::<B>()) }
fn f() { let _: fn(B) = free; }
fn f() { Some(make::<B>()).map(free); }
fn f() { let x = make(); free(&x); let _: &B = &x; }
"""
TOLD_STRUCT_USES = """\
fn f(_: S<B, U>) {}
struct F(S<B, U>);
fn f() { let _: S<B, U>; }
fn f() { let _ = S(make::<B>(), PhantomData::<U>); }
fn f() { let _ = S::<B, U>::new; }
fn f() { let x = S(make(), PhantomData); let _: S<B, U> = x; }
"""
# Traits of the library that `W<T>` implements, the items of the impl, and a use of `w`.
TOLD_OPERATORS = [
    ("std::ops::Add<u8>", "type Output = u8; fn add(self, _: u8) -> u8 { 1 }", "let _ = w + 1;"),
    ("std::ops::Neg", "type Output = u8; fn neg(self) -> u8 { 1 }", "let _ = -w;"),
    ("std::ops::Index<u8>", "type Output = u8; fn index(&self, _: u8) -> &u8 { &1 }", "let _ = w[1];"),
    ("Deref", "type Target = String; fn deref(&self) -> &String { loop {} }", "w.len();"),
    ("Deref", "type Target = u8; fn deref(&self) -> &u8 { &1 }", "let _ = *w;"),
    ("Iterator", "type Item = u8; fn next(&mut self) -> Option<u8> { None }", "for _ in w {}"),
    ("Iterator", "type Item = u8; fn next(&mut self) -> Option<u8> { None }", "w.map(|x| x).count();"),
    ("std::fmt::Display", "fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { Ok(()) }",
     'println!("{w}");'),
    ("std::fmt::Display", "fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { Ok(()) }",
     "w.to_string();"),
    ("PartialEq", "fn eq(&self, _: &Self) -> bool { true }", "let _ = w == w;"),
    ("Clone", "fn clone(&self) -> Self { loop {} }", "let _ = vec![w; 3];"),
]


class Told:
    """An item with a type parameter that is told only by a bound of another one."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.bound = rnd, rnd.choice(["", "", "Send", "Mark"])
        lacks, of = TOLD_BOUNDS[self.bound]
        self.type, self.told = ("Good", "u8") if rnd.random() < 0.35 else (lacks, of)
        # The bounds that lead from `T` to `U`, and whether each of them is one of `Has`.
        names, self.has_steps = ["T", "U"], False
        if rnd.random() < 0.25:
            self.type, self.bounds = f"Box<{self.told}>", ["T: Deref<Target = U>"]
        elif rnd.random() < 0.2:
            self.type, self.bounds = f"Boxed<{self.type}>", ["T: Has<Of = Box<U>>"]
        else:
            for i in range(rnd.choice([0, 0, 1, 1, 2])):
                self.type = f"Twice<{self.type}>"
                names.insert(-1, f"V{i}")
            self.has_steps = True
            self.bounds = [f"{one}: Has<Of = {next_}>" for one, next_ in zip(names, names[1:])]
        rnd.shuffle(names)
        # A bound of `U` or of another parameter is in the list of parameters or in the clause.
        self.clause, self.generics = [], []
        bounds = [*self.bounds, *([f"U: {self.bound}"] if self.bound else [])]
        for name in names:
            own = [b.split(": ", 1)[1] for b in bounds if b.startswith(f"{name}: ")]
            inline = bool(own) and rnd.random() < 0.5
            self.generics.append(f"{name}: {own[0]}" if inline else name)
            self.clause += [] if inline else [f"{name}: {b}" for b in own]
        rnd.shuffle(self.clause)

    def parts(self) -> tuple[str, str]:
        clause = f" where {', '.join(self.clause)}" if self.clause else ""
        return f"<{', '.join(self.generics)}>", clause

    def use(self, uses: str) -> str:
        return re.sub(r"\bB\b", self.type, self.rnd.choice(uses.splitlines())).replace("U>", f"{self.told}>")

    def item(self) -> str:
        rnd, (generics, clause) = self.rnd, self.parts()
        kind = rnd.random()
        if kind < 0.45:
            impl = f"impl{generics} Tr for W<T>{clause} {{ type A = u8; }}"
            if not self.has_steps or rnd.random() < 0.75:
                return f"{impl} {self.use(TOLD_USES)}"
            # The steps before the last one lead to `U`, and the last one is `U` itself.
            steps = ["<" * n + "T" + " as Has>::Of" * n for n in range(1, len(self.bounds) + 1)]
            bounds = [f"{step}: Has" for step in steps[:-1]]
            if rnd.random() < 0.5:
                bounds.append(f"{steps[-1]}: {self.bound or 'Sized'}")
            use, clause = rnd.choice(TOLD_GENERIC_USES.splitlines()), ", ".join(bounds)
            return f"{impl} {use.replace('BOUND', clause).replace(' where  {', ' {')}"
        if kind < 0.6:
            return (f"impl{generics} W<T>{clause} {{ fn i(&self) {{}} fn j() -> Option<T> {{ None }} "
                    f"const K: u8 = 1; const NO: Option<T> = None; }} {self.use(TOLD_OWN_USES)}")
        if kind < 0.7:
            return f"fn free{generics}(_: T){clause} {{}} {self.use(TOLD_FUNCTION_USES)}"
        if kind < 0.78 and len(self.bounds) == 1:
            bounds = ", ".join([*self.bounds, *([f"U: {self.bound}"] if self.bound else [])])
            return (f"struct S<T, U>(T, PhantomData<U>) where {bounds}; impl<T, U> S<T, U> where {bounds} "
                    f"{{ fn new() {{}} }} {self.use(TOLD_STRUCT_USES)}")
        if kind < 0.84:
            return (f"struct P<T>(T, *const u8); unsafe impl{generics} Send for P<T>{clause} {{}} "
                    f"fn f() {{ is_send::<P<{self.type}>>() }}")
        name, items, use = rnd.choice(TOLD_OPERATORS)
        value = f"let w = W(make::<{self.type}>());"
        if rnd.random() < 0.5:
            value, use = "let (w, z) = (W(make()), make()); tie(&w, &z);", f"{use} let _: W<{self.type}> = z;"
        return f"impl{generics} {name} for W<T>{clause} {{ {items} }} fn f() {{ {value} {use} }}"


@topic("told")
def told(rnd: random.Random) -> Program:
    """impls, functions, and structs with a type parameter that only a bound of another parameter
    tells: which uses of them are rejected, also where the types become known after the use"""
    items = [f"mod m{i} {{ use super::*; struct W<T>(T); {Told(rnd).item()} }}" for i in range(120)]
    return Parts(TOLD, items, is_strict=True)


NEEDS = """\
#![allow(warnings)]
use std::iter::*;
use std::ops::Add;
trait It { type Item; fn get() -> Self::Item { loop {} } }
trait Sub: It<Item = u8> {}
trait Two<T> { type Out; }
impl It for u8 { type Item = u8; }
impl It for u16 { type Item = u8; }
impl It for String { type Item = u16; }
impl<T: It> It for Vec<T> { type Item = T::Item; }
impl<T> It for [T; 2] { type Item = T; }
impl<T: It<Item = u8>> It for Box<T> { type Item = T; }
impl Sub for u8 {}
trait Good { fn go() {} fn on(&self) {} }
fn is<X: Good + ?Sized>() {}
fn on<X: Good>(x: X) {}
fn it<X: Iterator>(x: X) {}
fn back<X: DoubleEndedIterator>(x: X) {}
fn exact<X: ExactSizeIterator + FusedIterator>(x: X) {}
fn all<X: IntoIterator>(x: X) {}
fn send<X: Send>(x: X) {}
"""
# What an impl asks of its parameters `A` and `B`. The parts of a line are bounds.
NEEDS_BOUNDS = """\
A: It
A: It<Item = u8>
A: It<Item = B>
A: It | B: It<Item = A::Item>
A: It | B: It<Item = <A as It>::Item> | A::Item: Copy
A: Sub
A: Sub | B: It<Item = u8>
A: It<Item = B> | B: Clone
A: It | A::Item: It<Item = B>
Vec<A>: It<Item = B>
Vec<A>: It
[A; 2]: It<Item = B>
Box<A>: It
A: Iterator<Item = B>
A: Iterator<Item = u8> | B: Iterator<Item = A::Item>
A: Iterator | A::Item: It<Item = B>
A: IntoIterator<Item = B>
A: IntoIterator | A::IntoIter: Clone
A: Fn(u8) -> B
A: FnOnce() -> B | B: It
A: Add<B, Output = u8>
A: Add<Output = B>
A: Two<B, Out = u8>
A: Two<B> | A::Out: It
"""
# Uses of a value or a type of the library with `A` and `B` in it.
NEEDS_LIBRARY = """\
it(x: Cloned<A>)
it(x: Copied<A>)
back(x: Cloned<A>)
exact(x: Copied<A>)
it(x: Chain<A, B>)
back(x: Chain<A, B>)
exact(x: Zip<A, B>)
it(x: Zip<A, B>)
it(x: Peekable<A>)
back(x: Rev<A>)
it(x: Map<A, B>)
it(x: Filter<A, B>)
it(x: Flatten<A>)
all(x: Flatten<A>)
it(x: Fuse<A>)
exact(x: Fuse<A>)
it(x: Box<A>)
it(x: &mut A)
all(x: Option<A>)
back(x: Skip<A>)
"""
NEEDS_LIBRARY_BOUNDS = """\
A: Iterator
A: Iterator<Item = &'a B> | B: Clone + 'a
A: Iterator<Item = &'a B> | B: Copy + 'a
A: Iterator | B: Iterator
A: Iterator<Item = B>
A: Iterator | B: Iterator<Item = A::Item>
A: DoubleEndedIterator | B: DoubleEndedIterator<Item = A::Item>
A: DoubleEndedIterator<Item = &'a B> | B: Clone + 'a
A: ExactSizeIterator + FusedIterator | B: ExactSizeIterator + FusedIterator
A: ExactSizeIterator<Item = &'a B> + FusedIterator | B: Copy + 'a
A: ExactSizeIterator + DoubleEndedIterator
A: Iterator<Item = B> | B: IntoIterator
A: Iterator | A::Item: IntoIterator
A: Iterator | B: FnMut(A::Item) -> u8
A: Iterator | B: FnMut(&A::Item) -> bool
"""


# Bounds of a function, and whether its calls give futures.
NEEDS_CALLS = """\
AsyncFn(u8) -> B | yes
AsyncFnMut(u8) -> B | yes
AsyncFnOnce(u8) -> B | yes
AsyncFn(u8) | yes
Fn(u8) -> B |\x20
FnOnce(u8) -> B |\x20
"""


class Needs:
    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def changed(self, bounds: list[str]) -> list[str]:
        """The bounds, or fewer or other ones, which can be enough all the same."""
        rnd = self.rnd
        if rnd.random() < 0.3:
            return bounds
        out = []
        for bound in bounds:
            draw = rnd.random()
            if draw < 0.35:
                continue
            if draw < 0.5:
                bound = re.sub(r"<(?:B, )?(?:Item|Out|Output) = [^>]*(?:<[^>]*>[^>]*)?>", lambda m: "<B>" if "<B" in m[0] else "", bound)
            elif draw < 0.6:
                bound = bound.replace("= u8", "= u16") if "= u8" in bound else bound.replace("= B", "= u8")
            elif draw < 0.7:
                # With another type for `Item` two bounds would tell it.
                bound = re.sub(r": It(<Item = u8>)?$", ": Sub", bound)
            out.append(bound)
        return out + rnd.choice([[], [], ["B: Copy"], ["A: Clone"], ["B: It"]])

    def signature(self, bounds: list[str], lifetime: str = "") -> tuple[str, str]:
        """The parameters and the clause, with some of the bounds in the list of parameters."""
        inline = {name: [] for name in "AB"}
        clause = []
        for bound in bounds:
            name, needs = bound.split(": ", 1)
            if name in inline and self.rnd.random() < 0.4:
                inline[name].append(needs)
            else:
                clause.append(bound)
        generics = ", ".join([*([lifetime] if lifetime else []), *(f"{n}: {' + '.join(b)}" if b else n for n, b in inline.items())])
        return f"<{generics}>", f" where {', '.join(clause)}" if clause else ""

    def item(self) -> str:
        rnd = self.rnd
        if rnd.random() < 0.35:
            use, bounds = rnd.choice(NEEDS_LIBRARY.splitlines()), rnd.choice(NEEDS_LIBRARY_BOUNDS.splitlines()).split(" | ")
            generics, clause = self.signature(self.changed(bounds), "'a")
            function, x = re.match(r"(\w+)\((.*)\)", use).groups()
            return f"fn f{generics}({x}){clause} {{ {function}(x) }}"
        if rnd.random() < 0.15:
            call, future = rnd.choice(NEEDS_CALLS.splitlines()).split(" | ")
            extra = rnd.choice(["", "", " + Send", " + Sync", " + Send + Sync"])
            clause = rnd.choice(["", "", "B: Send", "B: Future", "B: Future<Output = u8> + Send"])
            use = rnd.choice(["send(a(1))", "drop(a(1))", "send(async move { a(1).await; })", "send(async move { let b = a(1).await; b })",
                              "send(&a)", "let c = a(1); send(c)"]) if future else rnd.choice(["send(a(1))", "send(a)"])
            return f"fn f<A: {call}{extra}, B>(mut a: A, b: B){' where ' * bool(clause)}{clause} {{ {use} }}"
        bounds = rnd.choice(NEEDS_BOUNDS.splitlines()).split(" | ")
        (own, own_clause), (generics, clause) = self.signature(bounds), self.signature(self.changed(bounds))
        kind = rnd.random()
        if kind < 0.6:
            made = f"struct P<A, B>(A, B); impl{own} Good for P<A, B>{own_clause} {{}}"
            use = rnd.choice(["is::<P<A, B>>()", "<P<A, B> as Good>::go()", "on(P(a, b))", "P(a, b).on()", "P::<A, B>::go()",
                              "let x: Box<dyn Fn()> = Box::new(|| is::<P<A, B>>())", "is::<P<Vec<A>, B>>()", "is::<P<A, u8>>()"])
        elif kind < 0.8:
            made = f"struct P<A, B>(A, B); impl{own} P<A, B>{own_clause} {{ fn own() {{}} fn me(&self) {{}} const K: u8 = 1; }}"
            use = rnd.choice(["P::<A, B>::own()", "P(a, b).me()", "let _ = P::<A, B>::K", "let g = P::<A, B>::own; g()"])
        else:
            made = f"fn needs{own}(a: A, b: B){own_clause} {{}}"
            use = rnd.choice(["needs(a, b)", "needs::<A, B>(a, b)", "let g = needs::<A, B>; g(a, b)", "(|| needs(a, b))()"])
        return f"{made} fn f{generics}(a: A, b: B){clause} {{ {use} }}"


@topic("needs")
def needs(rnd: random.Random) -> Program:
    """generic functions that use an impl, a function, or an iterator of the library with their
    own parameters, whose bounds are enough for that or not, with associated types in many of
    them"""
    items = [f"mod m{i} {{ use super::*; {Needs(rnd).item()} }}" for i in range(120)]
    return Parts(NEEDS, items, is_strict=True)


UNSIZING = """\
#![allow(warnings)]
use std::alloc::{AllocError, Allocator, Layout};
use std::cell::{Cell, Ref, RefCell, RefMut, UnsafeCell};
use std::fmt::{Debug, Display};
use std::mem::ManuallyDrop;
use std::pin::Pin;
use std::ptr::NonNull;
use std::rc::{self, Rc};
use std::sync::Arc;
struct Mine;
unsafe impl Allocator for Mine {
    fn allocate(&self, _: Layout) -> Result<NonNull<[u8]>, AllocError> { Err(AllocError) }
    unsafe fn deallocate(&self, _: NonNull<u8>, _: Layout) {}
}
trait Base { fn b(&self) {} }
trait Top: Base + Debug { fn t(&self) {} }
#[derive(Debug)] struct Unit;
impl Base for Unit {}
impl Top for Unit {}
struct Last<T: ?Sized> { n: u8, t: T }
struct Two<T: ?Sized> { r: *const T, t: T }
struct Holds<T>(T);
struct With<'r, A, T: ?Sized> { r: &'r u8, a: A, t: T }
trait Takes<'t> { fn take(&self, x: &'t u8) {} }
#[derive(Debug)] struct Shares<'t>(&'t u8);
impl<'t> Takes<'t> for Shares<'t> {}
impl Base for Shares<'_> {}
#[derive(Debug)] struct Keeps<'t>(Cell<&'t u8>);
impl<'t> Takes<'t> for Keeps<'t> {}
impl Base for Keeps<'_> {}
"""
# Pointers and other types around `T`. Each `'x` is any lifetime, before the conversion and after.
UNSIZING_POINTERS = """\
&T
&'a T
&mut T
&'static T
*const T
*mut T
NonNull<T>
Box<T>
Box<T, Mine>
Box<T, &'a Mine>
Rc<T>
Arc<T>
rc::Weak<T>
Ref<'a, T>
RefMut<'a, T>
Pin<&T>
Pin<&mut T>
Pin<Box<T>>
Pin<Box<T, Mine>>
Pin<Box<T, &'a Mine>>
Pin<Rc<T>>
Pin<Arc<T>>
Pin<Pin<Box<T>>>
Pin<Pin<&mut T>>
Cell<&'a T>
RefCell<Box<T>>
UnsafeCell<Box<T>>
Cell<Pin<Box<T, Mine>>>
Option<Box<T>>
ManuallyDrop<Box<T>>
Holds<Box<T>>
(Box<T>, u8)
[Box<T>; 1]
Box<Box<T>>
Rc<RefCell<T>>
&'x Cell<T>
&'x mut RefCell<T>
&'x Last<Cell<T>>
&'x With<'x, &'x u8, T>
&'x mut With<'x, &'x u8, T>
&'x mut T
Rc<With<'x, Cell<&'x u8>, T>>
*const Cell<T>
Cell<&'x T>
Cell<&'x mut T>
Pin<&'x mut T>
Arc<UnsafeCell<T>>
Pin<Box<Cell<T>>>
Box<Last<T>>
Box<Two<T>>
Pin<Box<Last<T>, Mine>>
Arc<Last<Last<T>>>
"""
# A type and one that its pointers can or cannot turn into.
UNSIZING_TYPES = """\
[u8; 3] | [u8]
[u8; 3] | [u16]
[u8] | [u8; 3]
Unit | dyn Base
Unit | dyn Top
Unit | dyn Top + Send
Unit | dyn Debug + 'a
Unit | dyn Display
Rc<u8> | dyn Debug
Rc<u8> | dyn Debug + Send
&'a u8 | dyn Debug
&'a u8 | dyn Debug + 'a
dyn Top | dyn Base
dyn Top | dyn Debug
dyn Base | dyn Top
dyn Top + Send | dyn Top
dyn Top | dyn Top + Send
dyn Top + 'static | dyn Top + 'a
dyn Top + 'a | dyn Top + 'static
str | dyn Debug
[u8] | dyn Debug
S | dyn Debug
S | dyn Debug + 'a
S | dyn Base
[S; 2] | [S]
[S; 2] | dyn Debug
[&'x u8; 2] | [&'x u8]
[&'x u8; 2] | [&'x u8]
[Cell<&'x u8>; 1] | [Cell<&'x u8>]
[fn(&'x u8); 1] | [fn(&'x u8)]
Shares<'x> | dyn Takes<'x> + 'x
Shares<'x> | dyn Takes<'x> + 'x
Keeps<'x> | dyn Takes<'x> + 'x
Shares<'x> | dyn Base + 'x
dyn Takes<'x> + 'x | dyn Takes<'x> + 'x
dyn Base + 'x | dyn Base + 'x
"""


INNER_HEAD = """\
#![allow(warnings)]
use std::{any::Any, marker::PhantomData, rc::Rc};
trait Plain { type Of; }
trait Lends { type Of<'x>; }
trait Takes<'x> { type Of; }
trait Gives<X> { type Of; }
trait Stated { type Of: 'static; type For<'x>: 'x; }
trait Holds { type In: Plain; }
trait Keeps { type In: Plain + 'static; }
trait Marked: 'static {}
struct Kept<X: 'static>(X);
struct Lent<'e, X: ?Sized>(&'e X);
fn need<X: ?Sized + 'static>() {}
"""

# The bound of the parameter `T` and an associated type of it. `'x` is a lifetime of the binder
# around it, and `'e` one of the item.
INNER_TYPES = [
    ("Plain", "T::Of"),
    ("Lends", "T::Of<'x>"),
    ("Lends", "T::Of<'e>"),
    ("for<'x> Takes<'x>", "<T as Takes<'x>>::Of"),
    ("Gives<fn(&u8)>", "<T as Gives<fn(&u8)>>::Of"),
    ("for<'x> Gives<fn(&'x u8)>", "<T as Gives<fn(&'x u8)>>::Of"),
    ("for<'x> Gives<fn(&u8, &'x u8)>", "<T as Gives<fn(&u8, &'x u8)>>::Of"),
    ("Stated", "T::Of"),
    ("Stated", "T::For<'x>"),
    ("Holds", "<T::In as Plain>::Of"),
    ("Keeps", "<T::In as Plain>::Of"),
    ("Keeps + Gives<<T as Keeps>::In>", "<T as Gives<<T as Keeps>::In>>::Of"),
    ("Copy", "T"),
]
INNER_BINDERS = [
    "for<'x> fn({})", "for<'x> fn(&'x u8) -> Option<{}>", "for<'x> fn(&'x u8, Vec<{}>)",
    "dyn for<'x> Fn({})", "dyn for<'x> Fn(&'x u8) -> Option<{}>",
    "for<'z> fn(&'z u8, for<'x> fn({}))", "for<'z> fn(&'z for<'x> fn({}))",
]


def inner_type(rnd: random.Random, i: int) -> str:
    """An item that needs a type with an associated type in it to outlive something."""
    bound, inner = rnd.choice(INNER_TYPES)
    binders = [*INNER_BINDERS, *(["Vec<{}>", "{}", "Option<fn({})>"] if "'x" not in inner else [])]
    of = rnd.choice(binders).format(inner)
    is_sized = not of.startswith("dyn")
    bound += rnd.choice(["", "", " + 'e", " + 'static"])
    params = f"<'e, T: {bound}>"
    boxed = of if is_sized else f"Box<{of}>"
    named = f"S{i}<{{}}, T>"
    declared = (f"struct S{i}{params}(Option<&'e ({of})>, PhantomData<T>); "
                f"impl{params} {named.format("'e")} {{ fn new() -> Self {{ S{i}(None, PhantomData) }} "
                f"const NEW: Self = S{i}(None, PhantomData); }} ")
    made = rnd.choice([f"S{i}::new()", f"S{i}::NEW", f"S{i}(None, PhantomData)"])
    is_static = " + 'static" in bound
    life = rnd.choice(["'e", "'static"])
    uses = [
        f"fn f{i}{params}() {{ need::<{of}>() }}",
        f"fn f{i}{params}() {{ let _: Option<&{life} ({of})> = None; }}",
        f"fn f{i}{params}() {{ let _: Option<Lent<{life}, {of}>> = None; }}",
        f"fn f{i}{params}(of: &{life} ({of})) {{ let _: Option<&{life} ({of})> = None; }}",
        f"fn f{i}{params}(of: &{life} ({of})) {{ let _: Option<&{life} T> = None; }}",
        f"fn f{i}{params}() {{ let _: Option<Kept<{boxed}>> = None; }}",
        f"fn f{i}{params}(of: {boxed}) -> Box<dyn Any> {{ Box::new(of) }}",
        f"fn f{i}{params}(of: {boxed}) -> Box<dyn Any> {{ Box::new(move || of) }}" if is_static else "",
        f"fn f{i}{params}(of: Rc<{boxed}>) -> Rc<dyn Any + {life}> {{ of }}",
        f"fn f{i}{params}(of: fn(&{of})) -> fn(&{life} ({of})) {{ of }}",
        f"fn f{i}{params}(of: fn(&{life} ({of}))) {{ let _: Option<&{life} T> = None; }}",
        f"struct S{i}{params}({boxed}, &'e T); impl{params} Marked for S{i}<'e, T> {{}}",
        f"struct S{i}{params}(PhantomData<&'e T>, Kept<{boxed}>);",
        declared + f"fn f{i}{params}() -> {named.format(life)} {{ {made} }}",
        declared + f"fn f{i}{params}() {{ let _: {named.format(life)} = {made}; }}",
        declared + f"fn f{i}{params}(of: {named.format(life)}) {{ let _: Option<&{life} T> = None; }}",
        declared + f"fn f{i}{params}(of: {named.format(life)}) -> Option<&{life} ({of})> {{ of.0 }}",
        declared + f"fn f{i}{params}(of: {named.format("'e")}) -> Box<dyn Any> {{ Box::new(of) }}",
    ]
    return rnd.choice([use for use in uses if use])


def is_stated_type(item: str) -> bool:
    """Whether the declaration of the associated type says what the item needs, or a parameter
    does for a type with a binder in its arguments. rustc does not use the first inside of a
    binder, and never the second (#3694)."""
    return "Stated" in item or "<fn(&u8" in item and "(of: " in item


@topic("inner_types", accepts_item=is_stated_type)
def inner_types(rnd: random.Random) -> Program:
    """types with an associated type inside of a binder, or with a binder in its arguments, in items
    that need them to outlive something"""
    return Parts(INNER_HEAD, [inner_type(rnd, i) for i in range(24)], is_strict=True)


KEPT_HEAD = """\
#![allow(warnings)]
use std::{fmt::Display, future::Future, pin::Pin};
type Shown = Box<dyn Display>;
trait Gives { type Gift; }
struct ByCall<F>(F);
struct ByFuture<F>(F);
struct ByIter<I>(I);
struct Same<T>(T);
struct Pair<T, U>(T, U);
impl<R, F: Fn() -> R> Gives for ByCall<F> { type Gift = R; }
impl<F: Future> Gives for ByFuture<F> { type Gift = F::Output; }
impl<I: Iterator> Gives for ByIter<I> { type Gift = I::Item; }
impl<T: Gives> Gives for Same<T> { type Gift = T::Gift; }
impl<T: Gives, U> Gives for Pair<T, U> { type Gift = T::Gift; }
impl<T: Gives> Gives for Option<T> { type Gift = T::Gift; }
fn item<'x>() -> &'x str where 'x: 'x { "" }
fn made<'x>() -> impl Fn() -> &'x str + 'static { || "" }
fn stash<X: Display + 'static>(x: Option<X>) {}
fn applied<A, B, R>(f: impl FnOnce(A, B) -> R, a: A, b: B) -> R { f(a, b) }
trait Text { fn text<'x>(&'x self) -> &'x str; }
impl<'s> Text for &'s str { fn text<'x>(&'x self) -> &'x str { self } }
fn forever<T: 'static>(x: T) -> &'static T { Box::leak(Box::new(x)) }
"""

# What gives a `&'L str` without having one. `'L` is not a part of what the value has to outlive.
KEPT_GIVERS = [
    "ByCall(|| -> &'L str { \"\" })", "ByCall(item::<'L>)", "ByCall(made::<'L>())",
    "ByFuture(async { let none: &'L str = \"\"; none })",
    "ByFuture(async { std::future::ready(()).await; let none: &'L str = \"\"; none })",
    "ByIter(std::iter::from_fn(|| None::<&'L str>))", "ByIter((0..1).map(|_| -> &'L str { \"\" }))",
    "ByIter((0..1).map(|n| (n, n)).filter_map(|_| None::<&'L str>))",
]
KEPT_AROUND = ["Same({})", "Some({})", "Pair({}, 1u8)", "Pair({}, String::new())", "Same(Same({}))"]

HELD_DEREF = """\
impl<T: B2> std::ops::Deref for Held<T> { type Target = str; fn deref(&self) -> &str { \
self.1.text() } } fn as_text(t: &'static str) -> &'static str { t } fn trimmed<T: B2>(h: &Held<T>) \
-> &str { h.trim() }"""
HELD_LEND = """\
trait Lend { fn lend(&self) -> Box<dyn Display + '_>; } impl<T: Gives<Gift: Display + Copy>> Lend \
for Held<T> { fn lend(&self) -> Box<dyn Display + '_> { Box::new(self.1) } } fn by<L: Lend + \
'static>(l: L) -> Shown { forever(l).lend() } fn hidden<T: Gives<Gift: Display + Copy> + 'static>(\
h: Held<T>) -> impl Lend + 'static { h }"""

# The generic items that take the gift for `'static` because the giver is, and the use of them for
# the giver `x` and the gift `s`. `B` are the bounds.
KEPT_USES = [
    ("fn keep<T: B>(_: T, g: T::Gift) -> Shown { Box::new(g) }", "keep(x, s)"),
    ("fn keep<T: B>(_: T, g: T::Gift) -> Shown { let g = move || g; Box::new(g()) }", "keep(x, s)"),
    ("fn keep<T: B>(_: T, g: T::Gift) -> Shown { let of = |g| Box::new(g) as Shown; of(g) }",
     "keep(x, s)"),
    ("fn keep<T: B>(_: T, g: T::Gift) -> Shown { Box::new(g) }", "applied(keep, x, s)"),
    ("fn keep<T: B>(_: T, g: T::Gift) -> Shown { Box::new(g) }",
     "{ let keep: fn(_, _) -> Shown = keep; keep(x, s) }"),
    ("fn keep<T: B>(_: T) -> impl Fn(T::Gift) -> Shown { |g| Box::new(g) }", "keep(x)(s)"),
    ("fn keep<T: B>(_: T, g: T::Gift) -> impl Display + 'static { g }", "Box::new(keep(x, s))"),
    ("fn keep<T: B>(_: &'static T, g: T::Gift) -> Shown { Box::new(g) }",
     "keep(Box::leak(Box::new(x)), s)"),
    ("struct S<T>(T); impl<T: B> S<T> { fn keep(&self, g: T::Gift) -> Shown { Box::new(g) } }",
     "S(x).keep(s)"),
    ("trait Keep { type Gift; fn keep(&self, g: Self::Gift) -> Shown; } impl<T: B> Keep for T { "
     "type Gift = T::Gift; fn keep(&self, g: T::Gift) -> Shown { Box::new(g) } }",
     "{ let x: Box<dyn Keep<Gift = &'L str>> = Box::new(x); x.keep(s) }"),
    ("trait Keep { type Gift; fn keep(&self, g: Self::Gift) -> Shown; } struct S<T>(T); impl<T: B> "
     "Keep for S<T> { type Gift = T::Gift; fn keep(&self, g: T::Gift) -> Shown { Box::new(g) } } "
     "fn by<K: Keep>(k: K, g: K::Gift) -> Shown { k.keep(g) }", "by(S(x), s)"),
    ("trait Keep: Gives<Gift: Display> + Sized + 'static { fn keep(self, g: Self::Gift) -> Shown { "
     "Box::new(g) } } impl<T: B> Keep for T {}", "x.keep(s)"),
    ("trait Keep { type Gift; const KEEP: fn(Self::Gift) -> Shown; } impl<T: B> Keep for T { type "
     "Gift = T::Gift; const KEEP: fn(T::Gift) -> Shown = |g| Box::new(g); } fn by<K: Keep>(_: K, "
     "g: K::Gift) -> Shown { (K::KEEP)(g) }", "by(x, s)"),
    ("trait Keep { fn keep<T: B>(&self, x: T, g: T::Gift) -> Shown; } struct S; impl Keep for S { "
     "fn keep<T: B>(&self, _: T, g: T::Gift) -> Shown { Box::new(g) } }", "S.keep(x, s)"),
    ("trait Keep { type Gift; fn keep<'k>(&'k self, g: Self::Gift) -> Box<dyn Display + 'k>; } "
     "impl<T: Gives<Gift: Display>> Keep for T { type Gift = T::Gift; fn keep<'k>(&'k self, "
     "g: T::Gift) -> Box<dyn Display + 'k> { Box::new(g) } }",
     "{ let x: &'static _ = Box::leak(Box::new(x)); x.keep(s) }"),
    ("struct D<T: B>(T, Option<T::Gift>); impl<T: B> Drop for D<T> { fn drop(&mut self) { "
     "stash(self.1.take()) } }", "{ drop(D(x, Some(s))); Box::new(1) }"),
    ("struct D<T: B> { x: T, g: Option<T::Gift> } impl<T: B> Drop for D<T> { fn drop(&mut self) { "
     "stash(self.g.take()) } }", "{ let _d = D { x, g: Some(s) }; Box::new(1) }"),
    ("fn odd<T: B>(n: u8, x: T, g: T::Gift) -> Shown { if n > 0 { even(n - 1, x, g) } else { "
     "Box::new(1) } } fn even<T: B>(n: u8, x: T, g: T::Gift) -> Shown { if n > 0 { odd(n - 1, x, "
     "g) } else { Box::new(g) } }", "odd(3, x, s)"),
    ("async fn keep<T: B>(_: T, g: T::Gift) -> Shown { Box::new(g) }",
     "{ let _ = keep(x, s); Box::new(1) }"),
    # Generic code that knows what its parameter gives by a bound only passes that on.
    ("fn keep<T: B>(_: T, g: T::Gift) -> Shown { Box::new(g) } fn by<R: Display, F: Fn() -> R + "
     "'static>(f: F, r: R) -> Shown { keep(ByCall(f), r) }", "by(|| -> &'L str { \"\" }, s)"),
    ("fn keep<T: B>(_: T, g: T::Gift) -> Shown { Box::new(g) } fn by<R: Display, F: Future<Output "
     "= R> + 'static>(f: F, r: R) -> Shown { keep(ByFuture(f), r) }",
     "by(async { let none: &'L str = \"\"; none }, s)"),
    # The function itself has the bound, so only who calls it has to show that.
    ("trait Keep: Gives<Gift: Display> + Sized { fn keep(self, g: Self::Gift) -> Shown where Self: "
     "'static { Box::new(g) } } impl<T: Gives<Gift: Display>> Keep for T {}", "x.keep(s)"),
    ("trait Keep: Sized { type Gift; fn keep(self, g: Self::Gift) -> Shown where Self: 'static; } "
     "impl<T: Gives<Gift: Display>> Keep for T { type Gift = T::Gift; fn keep(self, g: T::Gift) -> "
     "Shown where T: 'static { Box::new(g) } }", "x.keep(s)"),
    ("trait Keep: Gives<Gift: Display> + Sized { fn keep(self, g: Self::Gift) -> Shown where Self: "
     "'static { Box::new(g) } } impl<T: Gives<Gift: Display>> Keep for T {} fn by<K: Keep + "
     "'static>(k: K, g: K::Gift) -> Shown { k.keep(g) }", "by(x, s)"),
    # The gift is in a value of a type that does not have to outlive what is in it.
    *[(HELD_DEREF, f"Box::new({use})") for use in (
        "&**forever(Held(x, s))", "forever(Held(x, s)).trim()", "as_text(forever(Held(x, s)))",
        "forever(Some(Held(x, s))).as_deref().unwrap()", "&*forever(vec![Held(x, s)])[0]",
        "std::ops::Deref::deref(forever(Held(x, s)))", "&***forever(forever(Held(x, s)))",
        "forever(Some(Held(x, s))).iter().map(trimmed).next().unwrap()")],
    ("impl<T: B2> std::ops::Index<u8> for Held<T> { type Output = str; fn index(&self, _: u8) -> "
     "&str { self.1.text() } }", "Box::new(&forever(Held(x, s))[1])"),
    ("impl<'h, T: B2> IntoIterator for &'h Held<T> { type Item = &'h str; type IntoIter = "
     "std::option::IntoIter<&'h str>; fn into_iter(self) -> Self::IntoIter { "
     "Some(self.1.text()).into_iter() } }",
     "{ let mut out = \"\"; for t in forever(Held(x, s)) { out = t; } Box::new(out) }"),
    *[("impl<T: B2> AsRef<str> for Held<T> { fn as_ref(&self) -> &str { let Held(_, g) = self; "
       "g.text() } } fn by<A: AsRef<str>>(a: &'static A) -> &'static str { "
       "<&A as AsRef<str>>::as_ref(forever(a)) }", f"Box::new({use})") for use in (
        "AsRef::<str>::as_ref(forever(Held(x, s)))", "by(forever(Held(x, s)))", "by(forever(Box::new(Held(x, s))))")],
    ("trait Keep { fn keep(self) -> Shown; } trait Sub: Keep {} impl<T: B> Keep for Held<T> { fn "
     "keep(self) -> Shown { Box::new(self.1) } } impl<T: B> Sub for Held<T> {} fn by<S: Sub>(s: S) "
     "-> Shown { s.keep() }", "by(Held(x, s))"),
    ("trait Keep { fn keep(self) -> Shown; } trait Has { type A: Keep; fn a(self) -> Self::A; } "
     "impl<T: B> Keep for Held<T> { fn keep(self) -> Shown { Box::new(self.1) } } struct Of<T: "
     "Gives>(Held<T>); impl<T: B> Has for Of<T> { type A = Held<T>; fn a(self) -> Held<T> { self.0 "
     "} } fn by<S: Has>(s: S) -> Shown { s.a().keep() }", "by(Of(Held(x, s)))"),
    *[(HELD_LEND, use) for use in (
        "{ let l: &'static dyn Lend = forever(Held(x, s)); l.lend() }", "by(Held(x, s))",
        "{ let l: Box<dyn Lend> = Box::new(Held(x, s)); Box::leak(l).lend() }",
        "forever(Held(x, s)).lend()", "Lend::lend(forever(Held(x, s)))",
        "forever(hidden(Held(x, s))).lend()")],
    ("trait Keep { fn keep(self) -> Shown; } trait Gets { fn get(self) -> impl Keep; } impl<T: B> "
     "Keep for Held<T> { fn keep(self) -> Shown { Box::new(self.1) } } struct Of<T: Gives>(Held<T>); "
     "impl<T: B> Gets for Of<T> { fn get(self) -> impl Keep { self.0 } } fn by(x: impl Gets) -> Shown "
     "{ x.get().keep() }", "by(Of(Held(x, s)))"),
    ("trait Lend { type V<'v>: Keep<'v> where Self: 'v; fn view<'v>(&'v self) -> Self::V<'v>; } "
     "trait Keep<'v> { fn keep(self) -> Box<dyn Display + 'v>; } struct View<'v, T: Gives>(&'v "
     "Held<T>); impl<'v, T: B2> Keep<'v> for View<'v, T> { fn keep(self) -> Box<dyn Display + 'v> "
     "{ Box::new(self.0.1.text()) } } impl<T: B2> Lend for Held<T> { type V<'v> = View<'v, T> "
     "where T: 'v; fn view<'v>(&'v self) -> View<'v, T> { View(self) } } fn by<'l, L: Lend>(l: &'l "
     "L) -> Box<dyn Display + 'l> { l.view().keep() }", "by(forever(Held(x, s)))"),
]

# The same givers where nothing keeps the gift for longer than it lives.
KEPT_SOUND = [
    ("fn keep<'l, T: Gives<Gift: Display> + 'l>(_: T, g: T::Gift) -> Box<dyn Display + 'l> { "
     "Box::new(g) }", "Box::new(keep(x, s).to_string().len())"),
    ("trait Keep: Gives<Gift: Display> + Sized { fn keep(self, g: Self::Gift) -> Shown where Self: "
     "'static { Box::new(g) } fn first(&self) -> u8 { 1 } } impl<T: Gives<Gift: Display>> Keep for "
     "T {}", "Box::new(x.first())"),
    ("trait Keep { type Gift; fn keep<'k>(&'k self, g: Self::Gift) -> Box<dyn Display + 'k>; } "
     "impl<T: Gives<Gift: Display>> Keep for T { type Gift = T::Gift; fn keep<'k>(&'k self, "
     "g: T::Gift) -> Box<dyn Display + 'k> { Box::new(g) } }",
     "{ let n = x.keep(s).to_string().len(); Box::new(n) }"),
    ("fn run<T: 'static, R>(x: T, f: impl FnOnce(&T) -> R) -> R { f(&x) }",
     "Box::new(run(x, |_| 2))"),
    ("fn keep<T: Gives<Gift: Display> + 'static>(_: T, g: T::Gift) -> usize { g.to_string().len() }",
     "Box::new(keep(x, s))"),
    ("struct D<T: Gives + 'static>(T, Option<T::Gift>); impl<T: Gives + 'static> Drop for D<T> { fn "
     "drop(&mut self) { self.1.take(); } }", "{ drop(D(x, Some(s))); Box::new(1) }"),
    *[(HELD_DEREF, f"Box::new({use}.len())") for use in (
        "Held(x, s)", "Some(Held(x, s)).as_deref().unwrap()", "(&*Held(x, s))",
        "vec![Held(x, s)].iter().map(trimmed).collect::<String>()")],
    *[(HELD_LEND, f"Box::new({use}.to_string().len())") for use in (
        "Held(x, s).lend()", "{ let l: &dyn Lend = &Held(x, s); l.lend().to_string() }")],
    ("trait Lend { fn len(&self) -> usize; } impl<T: B2> Lend for Held<T> { fn len(&self) -> usize { "
     "self.1.text().len() } }", "{ let l: Box<dyn Lend> = Box::new(Held(x, s)); Box::new(l.len()) }"),
]


def kept_item(rnd: random.Random, i: int, is_unsound: bool) -> str:
    """A function that makes a `&'a str` outlive `'static`, or the same with one that does."""
    giver = rnd.choice(KEPT_GIVERS)
    for _ in range(rnd.choice([0, 0, 1, 2])):
        giver = rnd.choice(KEPT_AROUND).format(giver)
    is_sound = not is_unsound and rnd.random() < 0.5
    items, use = rnd.choice(KEPT_SOUND if is_sound else KEPT_USES)
    is_plain = items.startswith("fn keep<T: B>(_: T, g: T::Gift) -> Shown") and " by<" not in items
    if is_plain and rnd.random() < 0.6:
        # Through functions that only pass both on.
        depth = rnd.randint(1, 3)
        names = ["keep", *(f"k{n}" for n in range(depth))]
        items += "".join(f" fn {to}<T: B>(x: T, g: T::Gift) -> Shown {{ {of}(x, g) }}"
                         for of, to in zip(names, names[1:]))
        use = use.replace("keep;", f"{names[-1]};").replace("keep(", f"{names[-1]}(")
        use = use.replace("applied(keep", f"applied({names[-1]}")
        use = use.replace(f"; {names[-1]}(x, s)", "; keep(x, s)")
    bounds = rnd.choice(["Gives<Gift: Display> + 'static", "'static + Gives<Gift: Display>"])
    items = items.replace("T: B2", "T: Gives<Gift: Text>").replace("T: B", f"T: {bounds}")
    if "Held<T>" in items:
        # Each module has impls for a type of its own.
        items = f"struct Held<T: Gives>(T, T::Gift); {items}"
    life, params = ("'a", "<'a>") if is_unsound or is_sound else ("'static", "")
    use, giver = use.replace("'L", life), giver.replace("'L", life)
    body = f"pub fn f{params}(s: &{life} str) -> Shown {{ let x = {giver}; {use} }}"
    return f"mod m{i} {{ use super::*; {items} {body} }}"


@topic("gifts")
def gifts(rnd: random.Random) -> Program:
    """generic items that conclude from what a type outlives that what it gives does, for types
    whose lifetimes do not tell that: closures, futures, and function items"""
    unsound = [i for i in range(16) if rnd.random() < 0.6]
    items = [kept_item(rnd, i, i in unsound) for i in range(16)]
    return Parts(KEPT_HEAD, items, is_strict=True, unsound=unsound)


@topic("unsizing")
def unsizing(rnd: random.Random) -> Program:
    """pointers to values that become pointers to slices and trait objects: smart pointers with
    and without an allocator of the program, pins, cells, and structs around them, with any
    lifetimes in all of these"""
    items = []
    while len(items) < 150:
        pointer = rnd.choice(UNSIZING_POINTERS.splitlines())
        other = pointer if rnd.random() < 0.9 else rnd.choice(UNSIZING_POINTERS.splitlines())
        one, two = rnd.choice(UNSIZING_TYPES.splitlines()).split(" | ")
        # rustc tries the coercion, and rejects it, where the types differ in a lifetime only and
        # subtyping is enough.
        if "Pin<Box" in pointer and "Mine" in pointer and one.split(" +")[0] == two.split(" +")[0]:
            continue
        put = lambda pointer, of: re.sub(r"\bT\b", f"({of})" if "+" in of and re.match(r"[&*]", pointer) else of, pointer)
        lifetime = "" if rnd.random() < 0.5 else " + 'a"
        bounds = rnd.choice(["S", "S: Debug", f"S: Debug{lifetime}", "S: Base + 'static", "S: ?Sized + Debug"])
        source, target = put(pointer, one), put(other, two)
        # An elided lifetime of the result needs one of the parameter.
        source, target = (re.sub(r"&(?!')", "&'a ", x) for x in (source, target))
        lifetimes = ["'a", "'a", "'b", "'static"]
        source, target = (re.sub("'x", lambda _: rnd.choice(lifetimes), x) for x in (source, target))
        body = rnd.choice(["x", "x", "{ let y: R = x; y }", "return x", "if true { x } else { loop {} }", "x as R"]).replace("R", target)
        items.append(f"mod m{len(items)} {{ use super::*; fn f<'a, 'b, {bounds}>(x: {source}) -> {target} {{ {body} }} }}")
    return Parts(UNSIZING, items, is_strict=True)


POINTERS = """\
#![allow(warnings)]
use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::rc::Rc;
type St = fn(&'static str);
type Al = for<'a> fn(&'a str);
fn st(x: &'static str) { std::hint::black_box((x, 1)); }
fn al(x: &str) { std::hint::black_box((x, 2)); }
fn see<T: 'static + Copy>(n: &str, x: T) -> T { let t = TypeId::of::<T>();
    assert_eq!(std::mem::size_of::<T>(), 8); let p: usize = unsafe {
    std::mem::transmute_copy(&x) }; let ty = if t == TypeId::of::<St>() {
    "st" } else if t == TypeId::of::<Al>() { "al" } else { "?" };
    let is_st = p == st as St as usize; println!("{n} {ty}{}", if ty == "al" && is_st {
    " UNSOUND" } else { "" }); x }
fn id<T>(x: T) -> T { x }
fn two<T>(a: T, b: T) -> T { if yes() { b } else { a } }
fn yes() -> bool { std::env::args().count() > 0 }
fn no() -> bool { !yes() }
fn app<A, B>(f: impl Fn(A) -> B, a: A) -> B { f(a) }
struct W<T>(T);
struct G<T> { a: T, b: Option<T> }
impl<T: Copy> G<T> { fn get(&self) -> T { self.a } fn set(&mut self, t: T) { self.a = t; } }
"""


class Pointers:
    def __init__(self, rnd):
        self.rnd = rnd
        self.count = 0
        self.vars = []
        self.out = []

    def new(self):
        self.count += 1
        return f'v{self.count}'

    def value(self, depth=2):
        rnd = self.rnd
        draw = rnd.random()
        if depth <= 0 or draw < 0.32:
            return rnd.choice(['st as St', 'al as Al', 'al as St', 'al as Al', 'st as St'])
        if draw < 0.55 and self.vars:
            return rnd.choice(self.vars)
        name = lambda: self.value(depth - 1)
        return rnd.choice(
            [
                lambda: f'id({name()})', lambda: f'two({name()}, {name()})',
                lambda: f'if yes() {{ {name()} }} else {{ {name()} }}',
                lambda: f'if no() {{ {name()} }} else {{ {name()} }}',
                lambda: f'app(|x| x, {name()})', lambda: f'Some({name()}).unwrap()',
                lambda: f'W({name()}).0', lambda: f'({name()}, {name()}).{rnd.randint(0, 1)}',
                lambda: f'[{name()}, {name()}][{rnd.randint(0, 1)}]',
                lambda: f'vec![{name()}, {name()}][{rnd.randint(0, 1)}]',
                lambda: f'match yes() {{ true => {name()}, false => {name()} }}',
                lambda: f'{{ let t = {name()}; t }}', lambda: f'(|| {name()})()',
                lambda: f'app(|x| {{ if no() {{ return {name()}; }} x }}, {name()})',
                lambda: f'[{name()}].into_iter().map(|x| x).next().unwrap()',
                lambda: f'[{name()}, {name()}].into_iter().fold({name()}, |_, x| x)',
                lambda: f'Some({name()}).or(Some({name()})).unwrap()',
                lambda: f'None.unwrap_or({name()})',
                lambda: f'loop {{ if yes() {{ break {name()}; }} break {name()}; }}',
                lambda: f'*&{name()}' if self.vars else 'al as Al',
                lambda: f'G {{ a: {name()}, b: None }}.get()', lambda: f'Cell::new({name()}).get()',
                lambda: f'({name()}) as St',
            ]
        )()

    def stmt(self):
        rnd = self.rnd
        draw = rnd.random()
        if draw < 0.45 or not self.vars:
            name = self.new()
            annotation = rnd.choice([''] * 8 + [': St', ': Al', ': fn(_)', ': fn(&_)'])
            self.out.append(f'let mut {name}{annotation} = {self.value()};')
            self.vars.append(name)
        elif draw < 0.6:
            self.out.append(f'{rnd.choice(self.vars)} = {self.value()};')
        elif draw < 0.66:
            name = self.new()
            self.out.append(
                f'let mut {name} = Vec::new(); {name}.push({self.value()}); '
                f'{name}.push({self.value()}); let mut {name}b = {name}[{rnd.randint(0, 1)}];'
            )
            self.vars.append(name + 'b')
        elif draw < 0.71:
            name = self.new()
            self.out.append(
                f'let mut {name} = None; if no() {{ {name} = Some({self.value()}); }} {name} = '
                f'Some({self.value()}); let mut {name}b = {name}.unwrap();'
            )
            self.vars.append(name + 'b')
        elif draw < 0.76:
            name = self.new()
            self.out.append(
                f'let mut {name}; if no() {{ {name} = {self.value()}; }} else {{ {name} = '
                f'{self.value()}; }}'
            )
            self.vars.append(name)
        elif draw < 0.81:
            name = self.new()
            self.out.append(
                f'let mut {name} = G {{ a: {self.value()}, b: None }}; '
                f'{name}.set({self.value()}); {name}.b = Some({self.value()}); let mut {name}b = '
                f'{name}.get();'
            )
            self.vars.append(name + 'b')
        elif draw < 0.85:
            name = self.new()
            self.out.append(
                f'let {name} = RefCell::new({self.value()}); *{name}.borrow_mut() = '
                f'{self.value()}; let mut {name}b = *{name}.borrow();'
            )
            self.vars.append(name + 'b')
        elif draw < 0.89:
            name = self.new()
            self.out.append(
                f'let {name} = |x| x; let mut {name}b = {name}({self.value()}); let mut {name}c = '
                f'{name}({self.value()});'
            )
            self.vars += [name + 'b', name + 'c']
        elif draw < 0.92:
            a, b = (rnd.choice(self.vars), rnd.choice(self.vars))
            self.out.append(
                f'if {a!r} != {b!r} {{ let t = {a}; {a} = {b}; {b} = t; }}'.replace("'", '"')
            )
        elif draw < 0.95:
            name = self.new()
            self.out.append(
                f'let mut {name} = HashMap::new(); {name}.insert(1, {self.value()}); '
                f'{name}.insert(2, {self.value()}); let mut {name}b = '
                f'{name}[&{rnd.randint(1, 2)}];'
            )
            self.vars.append(name + 'b')
        else:
            name = self.new()
            self.out.append(
                f'let mut {name} = {rnd.choice(self.vars)}; {{ let r = &mut {name}; *r = '
                f'{self.value()}; }}'
            )
            self.vars.append(name)


# rustc does not find a common type for some pointers in the branches of `if`, and badc does.
@topic("pointers", never="UNSOUND")
def pointers(rnd: random.Random) -> Program:
    """function pointers that go through variables, collections, closures, and cells without a written
    type: whether they become pointers for one lifetime or for all"""
    writer = Pointers(rnd)
    for _ in range(rnd.randint(1, 5)):
        writer.stmt()
    shown = [f'see("{name}", {name});' for name in writer.vars]
    body = " ".join([*writer.out, *shown])
    return Parts(POINTERS, [f"fn shown() {{ {body} }}"], ["shown();"])


class Package:
    """One of the crates of a program: macros, functions, types, and modules, which use those of
    the crates before it."""

    def __init__(self, rnd: random.Random, i: int, before: list[Package]):
        self.rnd, self.i, self.name = rnd, i, f"c{i}"
        self.edition = rnd.choice(["2015", "2018", "2021", "2024", "2024"])
        self.uses = [p for p in before if rnd.random() < 0.6]
        self.flags = [f for f in (f"flag{i}", f"other{i}") if rnd.random() < 0.4]
        self.env = f"v{rnd.randrange(100)}" if rnd.random() < 0.4 else None
        self.is_macros = i > 0 and rnd.random() < 0.06
        self.files: dict[str, str] = {}
        # The paths of macros that take an expression, and of functions, from other crates.
        self.macros, self.functions, self.shows = [], [], []
        self.write()

    def number(self) -> str:
        return f"{self.rnd.randrange(1, 1000)}u32"

    def value(self, depth: int = 2, own: bool = True) -> str:
        """An expression of type `u32` in which `x` has a meaning."""
        rnd = self.rnd
        used = [p for p in self.uses if not p.is_macros]
        if depth == 0 or rnd.random() < 0.2:
            return rnd.choice(["x", self.number()])
        inner = lambda: self.value(depth - 1, own)
        choices = [
            f"{inner()}.wrapping_add({inner()})", f"({inner()} ^ {inner()})",
            f"{{ let t = {inner()}; t.rotate_left({rnd.randrange(32)}) }}",
            f"[{inner()}, {inner()}].iter().map(|&n: &u32| n / 3).sum::<u32>()",
            f"if cfg!(flag{self.i}) {{ {inner()} }} else {{ {inner()} }}",
            # rustc breaks a longer text into lines.
            f'(stringify!({self.value(0)}).len() as u32)', f'(concat!("a", {rnd.randrange(999)}).len() as u32)',
            f'option_env!("V").map_or({self.number()}, |v| v.len() as u32)',
            "(module_path!().len() as u32)", "line!()",
            f"match {inner()} {{ 0..=9 => {inner()}, n => n >> 1 }}",
        ]
        if own:
            choices += [f"own{self.i}!({inner()})", f"part{self.i}::inner({inner()})"]
        for p in used:
            choices += [f"::{p.name}::{m}!({inner()})" for m in p.macros]
            choices += [f"::{p.name}::{f}({inner()})" for f in p.functions]
        return rnd.choice(choices)

    def function(self, name: str, depth: int = 3, own: bool = True) -> str:
        rnd = self.rnd
        near = [f"use part{self.i}::inner as near; let x = near(x);",
                f"use part{self.i}::*; let x = inner(x) + 1;"] if own else []
        nested = rnd.choice([
            *near, "", "", f"const K: u32 = {self.number()}; let x = x ^ K;",
            "fn half(n: u32) -> u32 { n / 2 } let x = half(x);",
            "macro_rules! here { ($e:expr) => { $e + 1 } } let x = here!(x / 2);",
            "struct L(u32); impl L { fn get(&self) -> u32 { self.0 } } let x = L(x).get();"])
        return f"pub fn {name}(x: u32) -> u32 {{ {nested} {self.value(depth, own)} }}"

    def mistake(self) -> str:
        """Something that is wrong, in a body that may have no use or where it counts."""
        i = self.i
        return self.rnd.choice([
            f"pub fn wrong{i}() {{ let = 3; }}", f"pub fn wrong{i}() -> u32 {{ 1 +* 2 }}",
            f"pub fn wrong{i}() {{ none{i}!(1); }}", f"pub fn wrong{i}() -> u32 {{ \"a\" }}",
            f"pub fn wrong{i}( {{ }}", f"none{i}!();", f"mod missing{i};", f"use c9::none{i};",
            f"pub fn wrong{i}() {{ impl None{i} for u32 {{}} }}", f"pub const W{i}: u32 = {{ let = 1; 2 }};",
            f"macro_rules! bad{i} {{ ($e:expr) => {{ $f }} }}", f"pub fn wrong{i}() {{ again{i}!(); }}\n"
            f"macro_rules! again{i} {{ () => {{ again{i}!() }} }}", f"pub static S{i}: u8 = 300;"])

    def write(self) -> None:
        rnd, i, name = self.rnd, self.i, self.name
        if self.is_macros:
            self.files[f"{name}.rs"] = f"""\
extern crate proc_macro; use proc_macro::TokenStream;
#[proc_macro] pub fn twice{i}(t: TokenStream) -> TokenStream {{ format!("(({{t}}) / 2 * {self.number()} % 7919)").parse().unwrap() }}
#[proc_macro_derive(Told{i})] pub fn told(t: TokenStream) -> TokenStream {{
    let n = t.into_iter().count();
    format!("pub fn told{i}(x: u32) -> u32 {{{{ x ^ {{n}} }}}}").parse().unwrap()
}}
"""
            self.macros.append(f"twice{i}")
            return
        used = [p for p in self.uses if not p.is_macros]
        old = "".join(f"extern crate {p.name};\n" for p in self.uses if self.edition == "2015")
        lines = [f"macro_rules! own{i} {{ ($e:expr) => {{{{ let t = $e; t % 1000 + {self.number()} }}}} }}"]
        inner = self.function("inner", 2, own=False)
        inline = rnd.random() < 0.5
        if inline:
            lines.append(f"mod part{i} {{ {inner} }}")
        else:
            lines.append(f"mod part{i};")
            self.files[f"part{i}.rs"] = inner + "\n"
        items = [f"pub const N{i}: u32 = {self.number()};"]
        if rnd.random() < 0.3:
            path = rnd.choice(["", "self::", "crate::"]) + f"part{i}::inner"
            items.append(f"pub use {path} as i{i};")
            self.functions.append(f"i{i}")
        for p in used:
            if p.functions and rnd.random() < 0.3:
                items.append(f"use ::{p.name}::{{{rnd.choice(p.functions)} as _, self as near{p.name}}};")
        items.append(self.function(f"f{i}"))
        self.functions.append(f"f{i}")
        items.append(f"#[macro_export] macro_rules! m{i} {{ ($e:expr) => {{ $crate::f{i}($e) ^ $crate::N{i} }} }}")
        self.macros.append(f"m{i}")
        if rnd.random() < 0.4:
            items.append(f"macro_rules! define{i} {{ ($n:ident, $k:expr) => {{ #[macro_export] macro_rules! $n {{ "
                         f"($e:expr) => {{ ($e).wrapping_mul($k) ^ $crate::N{i} }} }} }} }}\ndefine{i}!(d{i}, {self.number()});")
            self.macros.append(f"d{i}")
        if rnd.random() < 0.4:
            items.append(f"macro_rules! make{i} {{ ($($n:ident)*) => {{ $(pub fn $n(x: u32) -> u32 {{ x ^ N{i} }})* }} }}\n"
                         f"make{i}!(g{i} h{i});")
            self.functions += [f"g{i}", f"h{i}"]
        if rnd.random() < 0.4:
            items.append(f"#[derive(Debug, Clone, Default, PartialEq)] pub struct P{i} {{ pub a: u32, pub b: Option<u8> }}\n"
                         f"fn hidden{i}() {{ impl P{i} {{ pub fn made(a: u32) -> Self {{ P{i} {{ a: {self.value(1)}, b: None }} }} }} }}"
                         .replace("x", "a"))
            self.shows.append(f'println!("{{:?}}", ::{name}::P{i}::made(5));')
        if rnd.random() < 0.3:
            items += [f"#[cfg(other{i})] pub fn k{i}(x: u32) -> u32 {{ x + 1 }}",
                      f"#[cfg(not(other{i}))] pub fn k{i}(x: u32) -> u32 {{ x + 2 }}"]
            self.functions.append(f"k{i}")
        if rnd.random() < 0.3:
            self.files[f"text{i}.txt"] = "word " * rnd.randrange(9) + "\n"
            items.append(f'pub fn t{i}(x: u32) -> u32 {{ x + include_str!("text{i}.txt").len() as u32 }}')
            self.functions.append(f"t{i}")
        for p in used:
            for m in p.macros:
                if rnd.random() < 0.25:
                    items.append(f"pub use ::{p.name}::{m} as r{i}{m};")
                    self.macros.append(f"r{i}{m}")
        rnd.shuffle(items)
        if rnd.random() < 0.12:
            items.insert(rnd.randrange(len(items) + 1), self.mistake())
        self.files = {f"{name}.rs": old + "\n".join(lines + items) + "\n"} | self.files


@topic("crates")
def crates(rnd: random.Random) -> Program:
    """programs of several crates with macros, modules, conditions, and included files, compiled
    on one and on several threads, with an empty cache, a full one, and one from before an edit"""
    packages: list[Package] = []
    for i in range(rnd.randrange(1, 6)):
        packages.append(Package(rnd, i, packages))
    has_lists = rnd.random() < 0.5
    parts, files = [], {}
    for p in packages:
        words = [f"{p.name}.rs", "extern", f"edition={p.edition}"]
        words += [f"kind={'proc-macro' if p.is_macros else 'lib'}"]
        words += [f"cfg={','.join(p.flags)}"] if p.flags else []
        words += [f"env={p.env}"] if p.env else []
        words += [f"deps={','.join(u.name for u in p.uses)}"] if has_lists else []
        # Cargo can list a crate twice. This one uses the second of them.
        words += [f"second={rnd.choice(p.uses).name}"] if has_lists and p.uses and rnd.random() < 0.3 else []
        for name, text in p.files.items():
            parts.append(f"//# {' '.join(words) if name == f'{p.name}.rs' else name}\n{text}")
            files[name] = text
    if rnd.random() < 0.07:
        name = rnd.choice(["c0", "c0", "crate", "self", "std", "core", "alloc", "proc_macro", "a-b"])
        parts.append(f"//# again.rs extern name={name}\n{files['c0.rs']}")
    lines = ['println!("{} {}", file!(), module_path!());']
    for p in packages:
        lines += [f'println!("{m} {{}}", ::{p.name}::{m}!({rnd.randrange(99)}u32));' for m in p.macros]
        lines += [f'println!("{f} {{}}", ::{p.name}::{f}({rnd.randrange(99)}));' for f in p.functions]
        lines += p.shows
    rnd.shuffle(lines)
    main = "fn main() {\n" + "\n".join(lines) + "\n}\n"
    files["main.rs"] = main
    parts.append("//# main.rs\n" + main)
    # The number of a function, a macro, or a text is another one, or something is wrong now.
    name = rnd.choice(sorted(files))
    numbers = list(re.finditer(r"\b\d+(?=u32|\b)", files[name]))
    if numbers and rnd.random() < 0.9:
        at = rnd.choice(numbers)
        changed = files[name][: at.start()] + str(rnd.randrange(1, 31)) + files[name][at.end() :]
    else:
        changed = files[name] + rnd.choice(["\n", "// more\n", "fn more() { let = 1; }\n", "fn (\n"])
    parts.append(f"//# {name} edit\n{changed}")
    return Crates("".join(parts))


LOADED = """\
#![allow(warnings)]
extern "C" fn early() {{ unsafe {{ std::env::set_var("LOADED_{0}", "") }} }}
#[used]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
static EARLY: extern "C" fn() = early;
#[macro_export] macro_rules! m{0} {{ () => {{ $crate::value() }}; }}
"""

# Each has items and a value, with the name of a crate. An import and a macro use the crate even if
# a module has the name as well, other paths do not.
MENTIONS = [
    ("", "{0}::value()"),
    ("mod {0} {{ pub fn value() -> u32 {{ 1 }} }}", "::{0}::value()"),
    ("use {0} as _;", "2u32"),
    ("extern crate {0};", "{0}::value()"),
    ("fn u{0}() -> u32 {{ {0}::value() }}", "3u32"),
    ("mod n{0} {{ mod {0} {{}} pub mod inner {{ pub fn f() -> u32 {{ {0}::value() }} }} }}", "n{0}::inner::f()"),
    ("use {0}::value as w{0};", "w{0}()"),
    ("", "{0}::m{0}!()"),
    ("use {0} as o{0};", "o{0}::value()"),
    ("mod {0} {{ pub fn value() -> u32 {{ 4 }} }}", "{0}::value()"),
    ("mod g{0} {{ pub mod {0} {{ pub fn value() -> u32 {{ 5 }} }} }} use g{0}::*;", "{0}::value()"),
    ("mod {0} {{ pub fn v{0}() -> u32 {{ 6 }} }} pub use {0}::*;", "v{0}()"),
    ("mod {0} {{ pub fn value() -> u32 {{ 7 }} }} pub use {0}::value as v{0};", "v{0}()"),
    ("mod {0} {{ pub fn value() -> u32 {{ 7 }} }} pub use self::{0}::value as v{0};", "v{0}()"),
    ("mod {0} {{ macro_rules! z {{ () => {{ 7u32 }}; }} pub(crate) use z; }}", "{0}::z!()"),
    ("", "{{ mod {0} {{ pub fn value() -> u32 {{ 8 }} }} {0}::value() }}"),
    ("", "{{ let {0} = 9u32; {0} }}"),
    ("fn {0}() -> u32 {{ 10 }}", "{0}()"),
    ("#[cfg(any())] use {0} as _;", "11u32"),
    ("macro_rules! q{0} {{ () => {{ {0}::value() }}; }}", "12u32"),
]


@topic("loaded")
def loaded(rnd: random.Random) -> Program:
    """crates that run a function at the start of the program, and others that use them or only have
    something with their name: which of them are a part of the program"""
    names, parts, has_lists = [], [], rnd.random() < 0.6
    for name in [*(f"c{i}" for i in range(rnd.randrange(1, 6))), "main"]:
        some = [(n, *rnd.choice(MENTIONS)) for n in names if rnd.random() < 0.6]
        items = [items.format(n) for n, items, _ in some]
        value = " ^ ".join([f"{len(names) + 20}", *(f"{value.format(n)}.rotate_left({i + 1})" for i, (n, _, value) in enumerate(some))])
        known = f" edition={rnd.choice(['2018', '2021', '2024'])}" + (f" deps={','.join(names)}" if has_lists else "")
        text = [f"//# {name}.rs" + (f" extern{known}" if name != "main" else ""), "#![allow(warnings)]" if name == "main" else LOADED.format(name).rstrip()]
        text += [*items, f"pub fn value() -> u32 {{ {value} }}"]
        if name == "main":
            text += ["fn main() {", 'println!("{}", value());',
                     f'for i in 0..{len(names)} {{ if std::env::var_os(format!("LOADED_c{{i}}")).is_some() {{ println!("c{{i}}"); }} }}', "}"]
        parts.append("\n".join(text))
        names.append(name)
    return Crates("\n".join(parts) + "\n")


def seeds_of(args: argparse.Namespace) -> list[tuple[str, int]]:
    names = args.topics or list(TOPICS)
    return [(name, seed) for name in names for seed in range(args.start, args.start + args.count)]


def fuzz(args: argparse.Namespace, compilers: Compilers) -> int:
    def one(job: tuple[str, int]):
        name, seed = job
        topic = TOPICS[name]
        check = Check(compilers, topic, compilers.work / f"{name}-{seed}.rs")
        # The seed of a program names its topic, so that no two topics repeat their choices.
        try:
            program = topic.make(random.Random(f"{name}-{seed}"))
            found = check.difference(program)
            return found and (reduced(check, found, args.jobs) if args.reduce else found)
        except Skipped as reason:
            return reason
        finally:
            check.source.unlink(missing_ok=True)
            check.program.unlink(missing_ok=True)

    counts = {name: [0, 0, 0] for name in TOPICS}
    jobs = seeds_of(args)
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for (name, seed), found in zip(jobs, pool.map(one, jobs)):
            counts[name][0] += 1
            if isinstance(found, Skipped):
                counts[name][1] += 1
            elif found:
                counts[name][2] += 1
                kept = Path(args.keep) / f"{name}-{seed}.rs"
                kept.parent.mkdir(parents=True, exist_ok=True)
                kept.write_text(found.program.text)
                if counts[name][2] <= args.show:
                    print(f"{name} {seed}, edition {found.program.edition}: {found.what}\n  {kept}")
    for name, (count, skipped, bad) in counts.items():
        if count:
            print(f"{name:12} {count} programs, {skipped} without the reference, {bad} differ")
    is_empty = any(count == skipped for count, skipped, _ in counts.values() if count)
    return int(is_empty or any(bad for *_, bad in counts.values()))


def self_test(args: argparse.Namespace) -> None:
    """Without a compiler: each topic gives the same program for the same seed, and the parts of
    the tool that read messages and leave out statements."""
    for name, topic in TOPICS.items():
        first, second, other = (repr(topic.make(random.Random(s))) for s in ("1", "1", "2"))
        assert first == second and first != other, name
        assert topic.make.__doc__, name
    source = Path("/tmp/a.rs")
    messages = "error[E0382]: use of moved value\n --> /tmp/a.rs:7:9\n  |\nnote: x\n --> /tmp/a.rs:3:1\n"
    assert errors_at(messages, source) == {7: "error[E0382]: use of moved value"}
    assert errors_at("/tmp/a.rs:5:1: error: no\n/tmp/a.rs:6:1: warning: x\n", source) == {5: "no"}
    parts = Parts("a\nb", ["fn x() {}", "fn y() {}"], ["x();", "y();"])
    lines = parts.text.split("\n")
    assert [parts.item_at(lines.index(s) + 1) for s in ("b", "fn y() {}", "x();")] == [None, 1, 0]
    texts = smaller('fn f() { a("};"); if b { c(); } }')
    assert "fn f() { a(\"};\"); }" in [" ".join(t.split()) for t in texts], texts
    assert "fn f() { if b { c(); } }" in [" ".join(t.split()) for t in texts], texts
    print("rust_fuzz.py self-test ok")


# The types of operands of assembly with their sizes, and a value of each.
ASM_TYPES = {
    "u8": (1, "201"), "i8": (1, "-7"), "u16": (2, "40000"), "i16": (2, "-300"),
    "u32": (4, "4000000000"), "i32": (4, "-70000"), "u64": (8, "12345678901234567890"),
    "i64": (8, "-5"), "usize": (8, "77"), "f32": (4, "1.5"), "f64": (8, "-0.25"),
    "*const u8": (8, "64 as *const u8"),
}
OTHER_ASM_TYPES = {
    "bool": (1, "true"), "char": (4, "'x'"), "u128": (16, "9"), "(u8, u8)": (2, "(1, 2)"),
    "&str": (16, '"text"'), "fn(u8) -> u8": (8, "|x| x"),
}


@dataclasses.dataclass
class AsmRegisters:
    """The registers of a class. `bank` is `g` for general ones, `b` for their low bytes, and `v`
    for vectors, `whole` the modifier for 64 bits."""

    bank: str
    whole: str
    modifiers: str


ASM_CLASSES = {
    "arm": {
        "reg": AsmRegisters("g", ":x", "xw"), "vreg": AsmRegisters("v", ":d", "bhsdqv"),
        "vreg_low16": AsmRegisters("v", ":d", "bhsdqv"),
    },
    "x86": {
        "reg": AsmRegisters("g", ":r", "lxer"), "reg_abcd": AsmRegisters("g", ":r", "lxerh"),
        "reg_byte": AsmRegisters("b", "", ""), "xmm_reg": AsmRegisters("v", "", "xyz"),
    },
}
# Few registers by their names, so that some meet, and names that have no operands.
ASM_NAMES = {
    "arm": {
        **{f"{p}{i}": ("g", f"x{i}") for i in range(4) for p in "xw"}, "x30": ("g", "x30"),
        "lr": ("g", "x30"), **{f"{p}{i}": ("v", f"d{i}") for i in range(3) for p in "vbhsdq"},
    },
    "x86": {
        **{n: ("g", w) for w, names in (("rax", "rax eax ax"), ("rcx", "rcx ecx cx"),
                                        ("r8", "r8 r8d r8w")) for n in names.split()},
        "al": ("b", "al"), "cl": ("b", "cl"), "r8b": ("b", "r8b"),
        **{f"xmm{i}": ("v", f"xmm{i}") for i in range(3)},
    },
}
NO_ASM_NAMES = {
    "arm": "sp x29 fp x19 xzr x31 p0 x01 rax".split(),
    "x86": "rsp ebp rbx bl ah rip k0 mm0 st(0) xmm32 x0".split(),
}


class Assembly:
    """One call of `asm!`, which moves values from its inputs to its outputs. Only what the code
    has defined is read: `in` operands until the first late output is written."""

    def __init__(self, rnd: random.Random):
        self.rnd = rnd
        is_arm = platform.machine().lower() in ("arm64", "aarch64")
        self.arch = "arm" if is_arm else "x86"
        self.is_wrong = rnd.random() < 0.45
        self.lets, self.shown, self.args = [], [], []
        # The operands by their names here: the bank, how the template has it, and its type.
        self.operands: dict[str, tuple[str, str, str]] = {}
        self.defined: dict[str, int] = {}
        self.code: list[str] = []

    def slip(self, chance: float) -> bool:
        return self.is_wrong and self.rnd.random() < chance

    def register(self) -> tuple[str, str, str, bool]:
        """How the operand names it, the bank, the text in the code, and whether it is a class."""
        rnd = self.rnd
        if self.slip(0.08):
            return f'"{rnd.choice(NO_ASM_NAMES[self.arch])}"', "none", "", False
        if rnd.random() < 0.35:
            name = rnd.choice(list(ASM_NAMES[self.arch]))
            bank, text = ASM_NAMES[self.arch][name]
            return f'"{name}"', bank, text, False
        name = rnd.choice(list(ASM_CLASSES[self.arch]))
        return name, ASM_CLASSES[self.arch][name].bank, name, True

    def type_for(self, bank: str) -> str:
        rnd = self.rnd
        if self.slip(0.1):
            return rnd.choice([*OTHER_ASM_TYPES, *ASM_TYPES])
        fits = {
            ("arm", "g"): list(ASM_TYPES), ("arm", "v"): list(ASM_TYPES)[:-1],
            ("arm", "none"): ["u64"], ("x86", "none"): ["u64"],
            ("x86", "g"): list(ASM_TYPES)[2:], ("x86", "b"): ["u8", "i8"],
            ("x86", "v"): ["u32", "i32", "u64", "i64", "f32", "f64"],
        }
        return rnd.choice(fits[self.arch, bank])

    def operand(self, i: int) -> None:
        rnd = self.rnd
        name, bank, text, is_class = self.register()
        how = rnd.choice(["in", "in", "out", "lateout", "inout", "inlateout"])
        ty = self.type_for(bank)
        if how != "in" and ty.startswith("fn"):
            ty = "u64"  # No number that the code writes is a function.
        size, value = (ASM_TYPES | OTHER_ASM_TYPES)[ty]
        before = f"v{i}"
        if how == "in" or how.startswith("in"):
            self.lets.append(f"let mut v{i}: {ty} = std::hint::black_box({value});")
        expr, after = before, before
        if how != "in" and rnd.random() < 0.2:
            expr, after = (f"v{i} => _", "") if how.startswith("in") else ("_", "")
        elif how.startswith("in") and how != "in" and rnd.random() < 0.4:
            other = self.type_for(bank) if self.slip(0.3) else ty
            self.lets.append(f"let mut w{i}: {other};")
            expr, after = f"v{i} => w{i}", f"w{i}"
        elif how in ("out", "lateout"):
            self.lets.append(f"let mut v{i}: {ty};")
        if after and how != "in":
            self.shown.append(after)
        if is_class:
            registers = ASM_CLASSES[self.arch][name]
            named = "" if rnd.random() < 0.4 else rnd.choice(["a", "b", "fn", "type", "x_"]) + str(i)
            text = f"@{i}{registers.whole}"
            if self.slip(0.06):
                others = set("abehlqrwxyz") - set(registers.modifiers)
                text = f"@{i}:{rnd.choice(sorted(others))}"
        else:
            named = f"n{i}" if self.slip(0.05) else ""
        self.args.append((i, named, is_class, f"{how}({name}) {expr}"))
        if bank == "none":
            return
        self.operands[f"{how} {i}"] = (bank, text, ty)
        if how.startswith("in"):
            self.defined[f"{how} {i}"] = size

    def move(self, to: str, readable: list[str]) -> None:
        """Writes the operand `to` from one of the readable ones that has enough bytes, or a
        number."""
        rnd, arm = self.rnd, self.arch == "arm"
        bank, text, ty = self.operands[to]
        size = (ASM_TYPES | OTHER_ASM_TYPES)[ty][0]
        moves = {
            ("arm", "g", "g"): "mov {}, {}", ("arm", "v", "v"): "fmov {}, {}",
            ("arm", "g", "v"): "fmov {}, {}", ("arm", "v", "g"): "fmov {}, {}",
            ("x86", "g", "g"): "mov {}, {}", ("x86", "v", "v"): "movaps {}, {}",
            ("x86", "g", "v"): "movq {}, {}", ("x86", "v", "g"): "movq {}, {}",
            ("x86", "b", "b"): "mov {}, {}",
        }
        # The address of a function is another one in each program.
        found = [r for r in readable if self.defined[r] >= size
                 and not self.operands[r][2].startswith("fn")
                 and (self.arch, bank, self.operands[r][0]) in moves]
        if found and rnd.random() < 0.8:
            source = rnd.choice(found)
            line = moves[self.arch, bank, self.operands[source][0]]
            self.code.append(line.format(text, self.operands[source][1]))
            self.defined[to] = self.defined[source]
        elif bank == "v":
            self.code.append(f"movi {text}, #0" if arm else f"xorps {text}, {text}")
            self.defined[to] = 8
        else:
            self.code.append(f"mov {text}, {rnd.randint(0, 100)}")
            self.defined[to] = 8 if bank == "g" else 1

    def body(self) -> None:
        early = [o for o in self.operands if o.split()[0] in ("out", "inout")]
        late = [o for o in self.operands if "late" in o]
        self.rnd.shuffle(early)
        self.rnd.shuffle(late)
        for o in early:
            self.move(o, [r for r in self.defined])
        for o in late:
            self.move(o, [r for r in self.defined])
            # The register can have been that of an input.
            self.defined = {r: n for r, n in self.defined.items() if not r.startswith("in ")}

    def options(self) -> list[str]:
        rnd = self.rnd
        chosen = [o for o in ("nostack", "preserves_flags", "nomem") if rnd.random() < 0.3]
        if self.shown and "nomem" in chosen and rnd.random() < 0.5:
            chosen.append("pure")
        for wrong in ("pure", "readonly", "nomem", "raw") + (("noreturn",) if self.shown else ()):
            if self.slip(0.04):
                chosen.append(wrong)
        rnd.shuffle(chosen)
        found = [f"options({', '.join(chosen)})"] if chosen else []
        has_class = any(a[2] and not a[3].startswith("in(") for a in self.args)
        if (not has_class and rnd.random() < 0.1) or self.slip(0.05):
            found.insert(0, 'clobber_abi("C")')
        return found

    def item(self, name: str) -> str:
        rnd = self.rnd
        for i in range(rnd.randint(1, 5)):
            self.operand(i)
        self.body()
        kind = {a[0]: (not a[2]) * 2 + bool(a[1]) for a in self.args}
        self.args.sort(key=lambda a: kind[a[0]])
        if self.slip(0.1):
            rnd.shuffle(self.args)
        order = [a[0] for a in self.args if not a[1] and a[2]]
        names = {a[0]: a[1] or str(order.index(a[0])) for a in self.args if a[2]}
        lines = [re.sub(r"@(\d+)((?::\w)?)", lambda m: "{" + names[int(m[1])] + m[2] + "}", line)
                 for line in self.code]
        used = " ".join(lines)
        unused = [n for n in names.values() if not re.search(r"\{" + n + r"[:}]", used)]
        if unused and not self.slip(0.2):
            lines.append("/* " + " ".join("{" + n + "}" for n in unused) + " */")
        if self.slip(0.03):
            lines.append(rnd.choice(["/* {9} */", "/* {zz} */", "/* { */", "/* } */"]))
        text = ", ".join([f'"{line}"' for line in lines or [""]]
                         + [f"{a[1]} = {a[3]}" if a[1] else a[3] for a in self.args]
                         + self.options())
        shown = " ".join("{:?}" for _ in self.shown)
        values = "".join(f", {v}" for v in self.shown)
        return (f"fn {name}() -> String {{ {' '.join(self.lets)} unsafe {{ asm!({text}) }}; "
                f'format!("{shown}"{values}) }}')


@topic("assembly")
def assembly(rnd: random.Random) -> Program:
    """calls of `asm!` with operands in classes and in registers with names, late and early
    outputs, modifiers, and options, many of them wrong: which ones the compilers reject, and what
    the others compute"""
    items = [Assembly(rnd).item(f"f{i}") for i in range(25)]
    calls = [f'println!("f{i} {{}}", f{i}());' for i in range(len(items))]
    return Parts("#![allow(warnings)]\nuse std::arch::asm;", items, calls, is_strict=True)


OVERLAPS = """\
#![allow(warnings)]
use std::{array::from_fn, hint::black_box, mem::zeroed, ptr};
#[repr(C, align(16))] struct Room([u8; 1024]);
fn run(name: &str, step: unsafe fn(*mut u8, usize, usize), a: usize, b: usize) {
    let mut room = Room(from_fn(|i| (i * 13 + i / 7) as u8));
    unsafe { step((&raw mut room).cast(), black_box(a), black_box(b)) };
    println!("{name} {}", room.0.iter().map(|b| format!("{b:02x}")).collect::<String>());
}"""
# What a step does with `p` and `q`, which are pointers to `T`. `@` is an expression for a `T` that
# reads `*p` in another order, `E` the type with the alignment of `T`, and `K` a number of them.
OVERLAPPING = [
    "*q = *p;", "q.write(*p);", "q.write(p.read());", "ptr::write(q, ptr::read(p));", "*q = p.read();",
    "let t = *p; *q = t;", "let t = p.read(); q.write(t);", "*q = same(*p);", "*q = same(same(*p));",
    "*q = get(p);", "q.write(get(p));", "put(q, *p);", "put(q, get(p));", "*q = turned(p);",
    "q.write(turned(p));", "put(q, turned(p));", "*q = @;", "q.write(@);", "let t = @; *q = t;",
    "*q = if black_box(true) { *p } else { zeroed() };", "*q = { black_box(1); *p };",
    "*q = match black_box(2) { 1 => zeroed(), 2 => *p, _ => @ };", "let n; (*q, n) = (*p, 1u8);",
    "*q.cast::<[T; 2]>() = [*p, *p.cast::<E>().add(K).cast::<T>()];", "(|t: T| *q = t)(*p);",
    "struct W(T); *q.cast::<W>() = W(*p);",
    "#[repr(C)] #[derive(Clone, Copy)] struct W(T, [E; K]); *q.cast::<W>() = *p.cast::<W>();",
    "black_box(ptr::replace(q, *p));", "ptr::swap(p, q);", "ptr::copy(p, q, 1);",
    "for i in 0..3 { *q.cast::<E>().add(i).cast::<T>() = *p; }", "let r = &mut *q; *r = turned(r);",
    "let r = &mut *q; let p: *const T = r; *r = @;", "let p = q; *p = @;", "let p = q; *p = turned(p);",
    "#[repr(C)] struct O { a: [E; K], t: T, b: [E; K] } let mut o = base.cast::<O>().read(); "
    "let x = (&raw mut o.t).cast::<E>().DISTANCE.cast::<T>(); STORE base.cast::<O>().write(o);",
    "#[repr(C)] #[derive(Clone, Copy)] struct A { a: [E; K], t: T } "
    "#[repr(C)] #[derive(Clone, Copy)] struct B { t: T, b: [E; K] } "
    "#[repr(C)] union U { a: A, b: B } let u = &mut *base.cast::<U>(); u.a.t = u.b.t;",
]
UNALIGNED = ["q.write_unaligned(p.read_unaligned());", "let t = p.read_unaligned(); q.write_unaligned(t);",
             "ptr::write_unaligned(q, get(p));"]


def overlapping_type(rnd: random.Random) -> tuple[str, str, int, int, str]:
    """A type without padding of which any bytes are a value: its declaration as `T`, the type with
    its alignment, both sizes, and an expression that reads `*p` in another order."""
    widths = {"u8": 1, "u16": 2, "u32": 4, "u64": 8}

    def turned(place: str, n: int) -> str:
        by = rnd.randrange(1, n) if n > 1 else 0
        if n > 12:
            return f"from_fn(|i| {place}[(i + {by}) % {n}])"
        return f"[{', '.join(f'{place}[{(i + by) % n}]' for i in range(n))}]"

    if rnd.random() < 0.55:
        element = rnd.choice(["u8", "u8", *widths])
        n = rnd.choice([1, 2, 3, 4, 5, 7, 8, 9, 12, 15, 16, 17, 20, 24, 31, 32, 33, 40, 48, 64, 65, 100])
        n = max(1, min(n, 200 // widths[element]))
        return f"type T = [{element}; {n}];", element, widths[element], n * widths[element], turned("(*p)", n)
    fields = []
    for i in range(rnd.randint(1, 6)):
        fields.append([f"f{i}", rnd.choice(list(widths)), rnd.choice([0, 0, 1, 2, 3, 5, 9, 16])])
    fields.sort(key=lambda f: -widths[f[1]])
    largest = fields[0][1]
    size = sum(widths[ty] * max(n, 1) for _, ty, n in fields)
    if size % widths[largest]:
        fields.append(["rest", "u8", widths[largest] - size % widths[largest]])
        size += fields[-1][2]
    scalars = [name for name, _, n in fields if not n]
    values = [f"{name}: " + (turned(f"(*p).{name}", n) if n else f"(*p).{rnd.choice(scalars)} as {ty}")
              for name, ty, n in fields]
    declared = ", ".join(f"{name}: [{ty}; {n}]" if n else f"{name}: {ty}" for name, ty, n in fields)
    text = f"#[repr(C)] #[derive(Clone, Copy)] struct T {{ {declared} }}"
    return text, largest, widths[largest], size, f"T {{ {', '.join(values)} }}"


def overlapping_step(rnd: random.Random, name: str) -> tuple[str, str]:
    declared, element, width, size, turned = overlapping_type(rnd)
    is_unaligned = rnd.random() < 0.15
    form = rnd.choice(UNALIGNED if is_unaligned else OVERLAPPING)
    if is_unaligned:
        width = 1
    k = rnd.randint(1, min(12, max(1, size // width)))
    sides = [f".add({rnd.randint(0, k)})", f".sub({rnd.randint(0, k)})"]
    text = form.replace("STORE", rnd.choice(["*x = o.t;", "o.t = *x;", "x.write(o.t);", "o.t = x.read();"]))
    text = text.replace(".DISTANCE", rnd.choice(sides)).replace("K", str(k)).replace("@", turned)
    text = re.sub(r"\bE\b", element, text)
    read = "p.read_unaligned()" if is_unaligned else rnd.choice(["*p", "p.read()"])
    helpers = {
        "same": "fn same(t: T) -> T { t }",
        "get": f"unsafe fn get(p: *const T) -> T {{ {read} }}",
        "put": f"unsafe fn put(q: *mut T, t: T) {{ {rnd.choice(['*q = t', 'q.write(t)'])} }}",
        "turned": f"unsafe fn turned(p: *const T) -> T {{ {turned} }}",
    }
    inline = ["#[inline(never)] ", "#[inline(always)] ", "#[inline] ", ""]
    named = [helper for h, helper in helpers.items() if f"{h}(" in text]
    used = "".join(f"{rnd.choice(inline)}{helper} " for helper in named)
    a = width * rnd.randrange(0, 200 // width)
    distance = width * rnd.choice([0, *rnd.choices(range(1, size // width + 2), k=5)])
    b = max(a + distance if rnd.random() < 0.6 else a - distance, 0)
    offsets = ("a", "b") if rnd.random() < 0.6 else (str(a), str(b))
    places = f"let (p, q) = (base.add({offsets[0]}).cast::<T>(), base.add({offsets[1]}).cast::<T>());"
    if rnd.random() < 0.3:
        # The memory is an object that the function knows.
        own = "let mut room = base.cast::<Room>().read(); let whole = base; let base = (&raw mut room).cast::<u8>();"
        places, text = f"{own} {places}", f"{text} whole.cast::<Room>().write(room);"
    item = f"unsafe fn {name}(base: *mut u8, a: usize, b: usize) {{ {declared} {used}{places} {text} }}"
    return item, f'run("{name}", {name}, {a}, {b});'


@topic("overlaps")
def overlaps(rnd: random.Random) -> Program:
    """copies between places behind raw pointers that overlap in part or are the same, by
    assignments, reads and writes, calls, and results that read the place they go to: the bytes"""
    steps = [overlapping_step(rnd, f"step{i}") for i in range(30)]
    return Parts(OVERLAPS, [item for item, _ in steps], [call for _, call in steps])


PACKED = """\
#![allow(warnings)]
use std::{fmt::Debug, hint::black_box, mem::{self, MaybeUninit}, ptr};
#[derive(Clone, Copy, Debug, PartialEq)] struct In { x: u32, y: u64, z: u16 }
#[derive(Clone, Copy, Debug, PartialEq)] enum E { A, B(u32), C { v: [u16; 5], w: u64 } }
#[derive(Clone, Copy, Debug, PartialEq)] #[repr(u32)] enum Few { One = 1, Two }
#[derive(Clone, Copy)] union U { a: u32, b: [u16; 5], c: f64 }
#[derive(Clone, Copy, Debug, PartialEq)] #[repr(u128)] enum Wide { A = 1, B = 1 << 100, C }
#[derive(Clone, Copy)] #[repr(C, packed)] union Loose { a: u32, b: [u16; 5], c: In }
#[derive(Clone, Copy)] #[repr(C, packed)] struct Inner { a: u8, b: In, c: u8 }
#[repr(C, packed)] struct Tail { a: u8, t: [u16] }
fn tail(bytes: &'static [u8; 7]) -> &'static Tail {
    unsafe { &*(ptr::slice_from_raw_parts(bytes.as_ptr(), 3) as *const Tail) }
}
impl In { fn sum(self) -> u64 { self.x as u64 + self.y + self.z as u64 } }
trait Look { fn look(&self) -> u64; }
impl Look for In { fn look(&self) -> u64 { self.y } }
impl Look for u16 { fn look(&self) -> u64 { *self as u64 } }
static ONE: In = In { x: 1, y: 2, z: 3 };
fn inc(x: u32) -> u32 { x + 1 }
fn dec(x: u32) -> u32 { x - 1 }
fn show<T: Debug>(t: T) { println!("{t:?}"); }"""
# The types of the fields: what shows a value `$` of the type, two values, and below statements
# for a field `@`, where `@@` stands for the `@` of a pattern.
PACKED_TYPES = """\
u16 | $ | 258 | 7
  @ ^= 5; show(@ as u8);
u32 | $ | 5 | 70000
  @ >>= 1;
  match @ { 5 => show(1), 6..=99 => show(2), _ => show(3) }
  @ = @.wrapping_mul(@);
  show([1, 2, 3][@ as usize % 3]);
  show(@ < 9);
  show(@ == 5 && @ != 6);
u64 | $ | 1 << 40 | 3
  @ += 1; @ <<= 2;
  show(@ as f32);
  show(!@);
  let r = 1..@; show(r.end);
i128 | $ | -5 | 1 << 100
  @ -= 1; @ *= 3;
  show(-@);
  show(@ < 0);
  show(@ as i16);
f32 | $ | 1.5 | -0.25
  @ *= 3.0;
  show(-@);
  show(@ as i32);
  show(@ < 0.0);
  show(@.abs());
f64 | $ | 2.5 | 1e10
  @ /= 4.0;
  @ = -@;
  show(@ as u64);
  show(@.max(3.0));
  show(@ >= 2.5);
char | $ | 'x' | '\\u{e4}'
  show(@ as u32);
  match @ { 'a'..='z' => show(1), _ => show(2) }
  show(@.is_alphabetic());
[u32; 5] | $ | [1, 2, 3, 4, 5] | [9; 5]
  show(@[i]);
  @[i] = 70;
  @[i] ^= 3; @[1] = @[i];
  let [a, .., b] = @; show((b, a));
  for x in @ { show(x); }
  if let [1, x, ..] = @ { show(x); }
  @ = { let t = @; [t[4]; 5] };
  let [_, t @@ .., b] = @; show((t, b));
  show({ @ }.iter().sum::<u32>());
[u64; 9] | $ | [4; 9] | [1, 2, 3, 4, 5, 6, 7, 8, 9]
  show(@[8]); @[i] = 1;
  let [.., x] = @; show(x);
[[u16; 2]; 3] | $ | [[1, 2]; 3] | [[1, 2], [3, 4], [5, 6]]
  show(@[i][1]); @[1] = @[i];
  @[2][1] = 9;
(u8, u64, u16) | $ | (1, 2, 3) | (4, 5, 6)
  show(@.1); @.1 ^= 7;
  let (a, b, c) = @; show((c, b, a));
  if let (1, b, _) = @ { show(b); }
  (@.0, @.1) = (8, 9);
  let (.., c) = @; show(c);
In | $ | In { x: 1, y: 2, z: 3 } | In { x: 4, y: 5, z: 6 }
  show(@.y); @.x ^= 1;
  show(@.sum());
  let In { x, z, .. } = @; show((z, x));
  @ = In { y: 9, ..@ };
  show({ @ }.look());
  @.z = @.x as u16;
E | $ | E::C { v: [1, 2, 3, 4, 5], w: 6 } | E::B(7)
  match @ { E::A => show(1), E::B(n) => show(n), E::C { v, w } => show((w, v)) }
  if let E::C { w, .. } = @ { show(w); }
  @ = E::A;
  show(matches!(@, E::C { v: [1, ..], .. }));
  let E::C { v: [a, .., b], w } = @ else { return }; show((a, b, w));
Few | $ | Few::One | Few::Two
  show(@ as u64);
  match @ { Few::One => show(1), Few::Two => show(2) }
Wide | $ | Wide::B | Wide::A
  show(@ as u128);
  match @ { Wide::A => show(1), Wide::B => show(2), Wide::C => show(3) }
[E; 3] | $ | [E::A; 3] | [E::B(1), E::C { v: [1; 5], w: 2 }, E::B(3)]
  show(@[i]); @[i] = E::A;
  match @ { [E::B(a), .., E::B(b)] => show((a, b)), [_, E::C { w, .. }, _] => show(w), _ => show(0) }
  if let E::B(n) = @[i] { show(n); }
Option<u64> | $ | Some(5) | None
  if let Some(x) = @ { show(x); }
  show(@.map(|x| x * 2));
  show(@.unwrap_or(9));
  match @ { Some(x) if x > 3 => show(x), Some(_) => show(1), None => show(2) }
  while let Some(x) = @ { show(x); @ = None; }
  let x = (|| Some(@? + 1))(); show(x);
Option<&'static In> | $ | Some(&ONE) | None
  if let Some(x) = @ { show(x.y); }
  show(@.map(|x| x.z));
  match @ { Some(In { x, .. }) => show(x), None => show(&0) }
Option<[u16; 7]> | $ | Some([3; 7]) | None
  if let Some([a, .., b]) = @ { show((a, b)); }
  show(@.unwrap_or([7; 7]));
U | unsafe { $.a } | U { b: [2, 1, 3, 4, 5] } | U { b: [9; 5] }
  unsafe { show(@.b[0]); @.b[1] = 7; }
  @.c = -1.5; unsafe { show(@.c); }
  unsafe { let U { b: [x, ..] } = @; show(x); }
Loose | unsafe { $.a } | Loose { c: ONE } | Loose { c: In { x: 4, y: 1 << 40, z: 6 } }
  unsafe { show({ @.b[1] }); @.b[i] = 7; show({ @.b[2] }); }
  @.c = In { x: 1, y: 2, z: 3 }; unsafe { let Loose { c: In { z, .. } } = @; show(z); }
&'static Tail | { $.t[1] } | tail(b"1234567") | tail(b"abcdefg")
  show({ @.t[i] }); show(mem::size_of_val(@));
  let Tail { t: [a, .., b], .. } = *@ else { return }; show((a, b));
Inner | { $.b } | Inner { a: 1, b: ONE, c: 2 } | Inner { a: 3, b: In { x: 7, y: 8, z: 9 }, c: 4 }
  show({ @.b.y }); @.b.x = 6;
  let Inner { b: In { y, .. }, c, .. } = @; show((c, y));
  @.b = ONE;
MaybeUninit<[u64; 3]> | unsafe { $.assume_init() } | MaybeUninit::new([1, 2, 3]) | MaybeUninit::new([4; 3])
  @ = MaybeUninit::uninit(); @ = MaybeUninit::new([5, 6, 7]);
&'static str | $ | "text" | "\\u{e4}bc"
  show(@.len());
  match @ { "text" => show(1), _ => show(2) }
  show(@.chars().rev().collect::<String>());
  show(@.get(2..));
  @ = @.get(2..).unwrap_or("none");
&'static [u32] | $ | &[1, 2, 3] | &[9]
  show(@.first());
  for x in @ { show(x); }
  show(@.iter().max());
  if let [a, _, b] = @ { show((a, b)); }
  @ = @.get(1..).unwrap_or(&[7, 8]);
&'static dyn Look | $.look() | &ONE | &77u16
  show(mem::size_of_val(@));
fn(u32) -> u32 | ($)(4) | inc | dec
  show((@)((@)(8)));
  show([1u32, 2].map(@));"""
# These go for each type. `S` is the packed struct, `V` and `W` are values of the field.
PACKED_STEPS = [
    "SHOW(@);", "let t = @; SHOW(t);", "@ = V;", "@ = W;", "let t = @; @ = W; SHOW(t);", "@ = same(@);",
    "let S { f, .. } = *p; SHOW(f);", "match *p { S { pad: PAD, f, .. } => SHOW(f), S { end, .. } => show(end) }",
    "let c = || @; let t = c(); SHOW(t);", "let mut c = |t: T| @ = t; c(W);", "let t = (|| { @ = V; @ })(); SHOW(t);",
    "let mut q = black_box(S { pad: PAD, f: W, end: 3 }); q.f = @; SHOW(q.f); @ = q.f;",
    "@ = if i == 2 { @ } else { V };", "let q = [*p; 2]; SHOW(q[i - 1].f);",
    "let q = S { pad: PAD, ..*p }; SHOW(q.f); show(q.end);", "SHOW(Box::new(*p).f);",
    "let q = &raw mut @; unsafe { q.write_unaligned(W); let t = q.read_unaligned(); SHOW(t); }",
    "let q = &raw const @; let t = [@; 3]; SHOW(t[i]); SHOW(unsafe { ptr::read_unaligned(q) });",
    "let mut t = mem::replace(p, S { pad: PAD, f: V, end: 5 }); SHOW(t.f); t.f = @; SHOW(t.f);",
    "let t = (@, 1u8, @); SHOW(t.2); SHOW(t.0);", "let t = Some(@); if let Some(f) = t { SHOW(f); }",
    "fn get<T: Copy>(p: &G<T>) -> T { p.f } let g = G::<T> { pad: PAD, f: @ }; SHOW(get(&g)); SHOW(g.f);",
    "fn set<T: Copy>(p: &mut G<T>, f: T) { p.f = f; } let mut g = G::<T> { pad: PAD, f: V }; set(&mut g, @); "
    "SHOW(g.f);",
    "loop { let t = @; if i > 1 { SHOW(t); break; } }", "let t; (t, @) = (@, W); SHOW(t);",
]


def packed_step(rnd: random.Random, name: str) -> str:
    kind, *own = rnd.choice(re.split(r"\n(?! )", PACKED_TYPES)).split("\n  ")
    ty, look, one, other = kind.split(" | ")
    if rnd.random() < 0.3:
        one, other = other, one
    pad, value = rnd.choice([("u8", "1"), ("u8", "1"), ("u16", "1"), ("[u8; 3]", "[1, 1, 1]"), ("u32", "1")])
    packing = f"#[repr({rnd.choice(['', 'C, '])}packed{rnd.choice(['', '', '(2)', '(4)'])})]"
    steps = [rnd.choice(PACKED_STEPS if rnd.random() < 0.6 else own) for _ in range(rnd.randint(2, 6))]
    body = " ".join(f"{{ let p = &mut *p; {step} }}" for step in [*steps, "SHOW(@);"])
    # The struct is a variable, an element, a part of another one, or behind a pointer.
    before, after = rnd.choice([
        ("let mut s = first; let p = black_box(&mut s);", ""),
        ("let mut s = first; let p = &mut s;", ""),
        ("let mut s = [first; 3]; let p = &mut black_box(&mut s)[1];", ""),
        ("#[repr(packed)] struct O { a: u8, s: S } let mut o = O { a: 1, s: first }; let mut s = o.s; let p = &mut s;",
         "o.s = *p; SHOW(o.s.f);"),
        ("let mut s = Box::new(first); let p = &mut *s;", ""),
        ("let mut s = [first; 2]; let p = unsafe { &mut *black_box(&raw mut s).cast::<S>().add(1) };", ""),
    ])
    text = re.sub(r"SHOW\(((?:[^()]|\([^()]*\))*)\)", lambda m: f"show({look.replace('$', '{ ' + m[1] + ' }')})",
                  f"let first = S {{ pad: PAD, f: V, end: 5 }}; {before} {body} {after}")
    for word, meaning in {"PAD": value, "V": one, "W": other}.items():
        text = re.sub(rf"\b{word}\b", lambda _: meaning, text)
    text = text.replace("@@", "\0").replace("@", "p.f").replace("\0", "@")
    inline = rnd.choice(["#[inline(never)] ", "#[inline] ", ""])
    return (f"{inline}fn {name}(i: usize) {{ type T = {ty}; fn same(t: T) -> T {{ t }} "
            f"{packing} #[derive(Clone, Copy)] struct S {{ pad: {pad}, f: T, end: u8 }} "
            f"{packing} #[derive(Clone, Copy)] struct G<T: Copy> {{ pad: {pad}, f: T }} {text} }}")


@topic("packed", is_interpreted=True)
def packed(rnd: random.Random) -> Program:
    """fields of packed structs with many types, which are read, written, matched, captured, and
    called: the values, and in the interpreter the alignment that each access relies on"""
    names = [f"step{i}" for i in range(30)]
    items = [packed_step(rnd, name) for name in names]
    return Parts(PACKED, items, [f'println!("{name}"); {name}(black_box(2));' for name in names], is_strict=True)


SORTS = """\
#![allow(warnings)]
use std::{cell::Cell, cmp::{Ordering, Reverse}, collections::HashMap, fmt::Debug, hint::black_box, num::NonZero};
use std::panic::{AssertUnwindSafe, catch_unwind};
thread_local!(static LIVE: Cell<i64> = const { Cell::new(0) });
struct Random(u64);
impl Random {
    fn next(&mut self, below: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) % below
    }
}
fn keys(seed: u64, n: u64, pattern: u64, below: u64) -> Vec<u64> {
    let mut random = Random(seed);
    let mut all: Vec<u64> = (0..n).map(|i| match pattern {
        0 => random.next(below), 1 | 2 => i, 3 => n - i, 4 => i % 17, 5 => i.min(n - i), 6 => 7,
        7 => (n - i) / 5, 8 => (i + n / 3) % n, _ => i / 9 * 9 + random.next(9),
    }).collect();
    if pattern == 2 { for _ in 0..3 { let (a, b) = (random.next(n + 1), random.next(n + 1)); if a < n && b < n { all.swap(a as usize, b as usize); } } }
    all
}
// An element that counts how many of them there are, and one with a place of its own.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)] struct Counted(u64);
impl Clone for Counted { fn clone(&self) -> Self { Self::of(self.0, 0) } }
impl Drop for Counted { fn drop(&mut self) { LIVE.set(LIVE.get() - 1); } }
#[derive(Debug, Clone)] struct Placed { key: u64, place: usize }
impl PartialEq for Placed { fn eq(&self, other: &Self) -> bool { self.key == other.key } }
impl Eq for Placed {}
impl PartialOrd for Placed { fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) } }
impl Ord for Placed { fn cmp(&self, other: &Self) -> Ordering { self.key.cmp(&other.key) } }
trait Element: Clone + Debug + PartialOrd { fn of(key: u64, place: usize) -> Self; }
macro_rules! elements { ($($t:ty: $key:ident $place:ident => $e:expr;)*) => { $(impl Element for $t { fn of($key: u64, $place: usize) -> Self { $e } })* }; }
elements! {
    u8: k p => k as u8; u16: k p => k as u16; u32: k p => k as u32; u64: k p => k; u128: k p => (k as u128) << 70;
    i8: k p => k as i8; i16: k p => 90i16.wrapping_sub(k as i16); i32: k p => k as i32 - 50; i64: k p => 40 - k as i64;
    bool: k p => k & 1 == 1; char: k p => char::from_u32(k as u32 * 77 % 50000).unwrap(); (): k p => ();
    NonZero<u8>: k p => NonZero::new(k as u8 | 1).unwrap(); NonZero<i32>: k p => NonZero::new(!(k as i32)).unwrap();
    Ordering: k p => (k % 3).cmp(&1); Option<u8>: k p => k.checked_sub(3).map(|k| k as u8); (u8, i16): k p => (k as u8 / 4, (k as i16).wrapping_neg());
    f32: k p => if k == 5 { -0.0 } else { k as f32 / 3.0 }; f64: k p => 9.0 - k as f64;
    [u8; 3]: k p => [k as u8 / 7, 0, k as u8]; [u16; 9]: k p => [k as u16 / 3; 9]; [u64; 5]: k p => [1, k / 2, k, 0, 0];
    String: k p => format!("{}", k * 7919); &'static str: k p => ["", "a", "ab", "abc", "abd", "b", "\\u{e9}t\\u{e9}", "zz"][k as usize % 8];
    Vec<u8>: k p => vec![k as u8 / 3; k as usize % 5]; Box<u32>: k p => Box::new(k as u32); Reverse<u16>: k p => Reverse(k as u16);
    Counted: k p => { LIVE.set(LIVE.get() + 1); Counted(k) }; Placed: k p => Placed { key: k, place: p };
}
fn make<T: Element>(keys: &[u64]) -> Vec<T> { keys.iter().enumerate().map(|(i, k)| T::of(*k, i)).collect() }
fn show<T: Debug + ?Sized>(what: &str, value: &T) {
    let text = format!("{value:?}");
    let sum = text.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    println!("{what} {sum:016x} {}", text.chars().take(60).collect::<String>());
}
// Whether both have the same elements, in whatever order.
fn are_the_same<T: Debug>(a: &[T], b: &[T]) -> bool {
    let texts = |v: &[T]| { let mut all = HashMap::new(); for x in v { *all.entry(format!("{x:?}")).or_insert(0) += 1; } all };
    texts(a) == texts(b)
}"""
ORDERED = ("u8 u16 u32 u64 u128 i8 i16 i32 i64 bool char () NonZero<u8> NonZero<i32> Ordering Option<u8> (u8,i16) [u8;3] [u16;9] "
           "[u64;5] String &'static_str Vec<u8> Box<u32> Reverse<u16> Counted Placed").split()
SORTING = [
    "v.sort(); show(NAME, &v);", "v.sort_by(|a, b| b.cmp(a)); show(NAME, &v);", "v.sort_by(|a, b| a.cmp(b)); show(NAME, &v);",
    "v.sort_by_key(|x| Reverse(x.clone())); show(NAME, &v);", "v.sort_by_cached_key(|x| x.clone()); show(NAME, &v);",
    "v.sort_unstable(); let order: Vec<_> = v.iter().map(|x| v.partition_point(|y| y < x)).collect(); show(NAME, &order);",
    "v.sort_unstable_by(|a, b| b.cmp(a)); println!(\"{} {}\", v.is_sorted_by(|a, b| a >= b), are_the_same(&v, &old));",
    "if v.len() > 0 { let at = AT % v.len(); let (left, x, right) = v.select_nth_unstable(at); "
    "println!(\"{} {}\", left.iter().all(|y| *y <= *x), right.iter().all(|y| *y >= *x)); println!(\"{}\", are_the_same(&v, &old)); "
    "let mut all = old.clone(); all.sort(); println!(\"{}\", all[at] == v[at]); }",
    # A comparison that panics, after fewer calls than any algorithm needs, or that contradicts itself.
    "let calls = Cell::new(0); let r = catch_unwind(AssertUnwindSafe(|| v.SORT_by(|a, b| { calls.set(calls.get() + 1); "
    "if calls.get() * 2 > old.len() { std::panic::resume_unwind(Box::new(1)); } a.cmp(b) }))); "
    "println!(\"{} {}\", r.is_err(), are_the_same(&v, &old));",
    "let mut random = Random(9); let r = catch_unwind(AssertUnwindSafe(|| v.SORT_by(|a, b| "
    "if random.next(2) == 0 { Ordering::Less } else { a.cmp(b) }))); println!(\"{}\", are_the_same(&v, &old));",
    "v.sort(); v.dedup(); show(NAME, &v); for x in old.iter().step_by(5) { print!(\"{:?} \", v.binary_search(x)); } println!();",
    "let mut m: Vec<_> = v.chunks(7).map(|c| c.to_vec()).collect(); m.sort(); show(NAME, &m);",
]
COMPARING = [
    "let w = v.clone(); println!(\"{} {}\", v == w, v != w);",
    "for n in 0..v.len().min(40) { let mut w = v.clone(); w[n] = T::of(AT, 0); print!(\"{}\", (w == v) as u8 + 2 * (w[n..] != v[n..]) as u8); } println!();",
    "for n in 0..v.len().min(24) { let mut w = v.clone(); w[n] = T::of(AT, 0); print!(\"{:?} {} {} \", w.partial_cmp(&v), w < v, w[n..] >= v[n / 2..]); } println!();",
    "for (a, b) in v.windows(8).zip(v.windows(8).skip(3)) { let (a, b): (&[T; 8], &[T; 8]) = (a.try_into().unwrap(), b.try_into().unwrap()); "
    "print!(\"{}{:?}\", (a == b) as u8, a.partial_cmp(b)); } println!();",
    "for (a, b) in v.windows(3).zip(v.windows(3).skip(2)) { let (a, b): (&[T; 3], &[T; 3]) = (a.try_into().unwrap(), b.try_into().unwrap()); "
    "print!(\"{}{}\", (*a == *b) as u8, (a[..2] == b[1..]) as u8); } println!();",
    "for n in 0..v.len().min(20) { print!(\"{} {} {} \", v.starts_with(&v[n..]), v.ends_with(&v[..n]), v.contains(&T::of(n as u64, 0))); } println!();",
]


def sorting_step(rnd: random.Random, name: str) -> str:
    is_sorting = rnd.random() < 0.65
    kind = rnd.choice(ORDERED + ([] if is_sorting else ["f32", "f64"])).replace("_", " ")
    length = rnd.choice([0, 1, 2, 3, rnd.randrange(4, 24), rnd.randrange(16, 40), rnd.randrange(40, 400), rnd.randrange(400, 3000)])
    below = rnd.choice([2, 5, 60, 250, 1 << 20])
    text = rnd.choice(SORTING if is_sorting else COMPARING).replace("SORT", rnd.choice(["sort", "sort_unstable"]))
    text = text.replace("NAME", f'"{name}"').replace("AT", str(rnd.randrange(300)))
    return (f"fn {name}() {{ type T = {kind}; let old: Vec<T> = make(&keys({rnd.getrandbits(32)}, black_box({length}), "
            f"{rnd.randrange(10)}, {below})); let mut v = old.clone(); {text} }}")


@topic("sorts")
def sorts(rnd: random.Random) -> Program:
    """vectors of many types and lengths in random and in nearly sorted orders, which are sorted,
    divided, and searched, also by comparisons that panic or contradict themselves, and slices,
    arrays, and strings that are compared: the elements, and how many are dropped"""
    names = [f"step{i}" for i in range(30)]
    calls = [f'{name}(); println!("{name} {{}}", LIVE.get());' for name in names]
    return Parts(SORTS, [sorting_step(rnd, name) for name in names], calls, is_strict=True)


REPEATS = """use std::cell::Cell;
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
static STATE: AtomicU64 = AtomicU64::new(1);
static FIXED: [u64; 16] = [2, 7, 1, 8, 2, 8, 1, 8, 2, 8, 4, 5, 9, 0, 4, 5];
struct Mark<'a>(&'a Cell<u64>, u64);
impl Drop for Mark<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get().wrapping_mul(3).wrapping_add(self.1));
    }
}
"""


@topic("repeats")
def repeats(rnd: random.Random) -> Program:
    """functions that are called again with equal arguments and only give a value, or on one path
    also print, write, read what changes, or panic; recursions whose calls overlap; callers with
    values to drop, and a destructor that makes the call again that has panicked"""
    integers = ["i8", "u8", "i16", "i32", "u32", "i64", "u64"]
    signatures = [(rnd.choice([*integers, "f64"]), rnd.choice(["i32", "i64", "i16", "u32"]), rnd.choice(integers))
                  for _ in range(rnd.randrange(4, 8))]
    again = len(signatures) - 1

    def value(k: int, d: str, x: str) -> str:
        return f"(f{k}(({d}) as {signatures[k][1]}, ({x}) as {signatures[k][2]}) as u64)"

    def special(k: int) -> str:
        """What makes a call more than its value, or only looks as if it did."""
        def test() -> str:
            return rnd.choice(["x as u64 & 1 == 1", "d as i64 & 1 == 0", "x as u64 & 7 == 3", "d == 2"])

        effects = [f"if {test()} {{ STATE.fetch_add(x as u64, Relaxed); }}", f'if {test()} {{ print!("p{k} "); }}',
                   f'if {test()} && x as u64 & 48 == 32 {{ panic!("{k} {{}}", d); }}',
                   f'assert!(x as u64 & 63 != {rnd.choice([3, 35, 40])} || d != 1, "of {k}");',
                   f"if {test()} {{ r ^= unsafe {{ std::ptr::read_volatile(&FIXED[2]) }}; }}"]
        others = [f"if {test()} {{ r = r.wrapping_add(STATE.load(Relaxed)); }}", f"r = r.wrapping_add(FIXED[(x as usize).wrapping_add({k}) & 15]);",
                  "{ let mut own = [x as u64, d as u64, 1, 0]; own[x as usize & 3] ^= 5; r = r.wrapping_add(own[(x as usize & 7) >> 1]); }",
                  "for i in 0..(x as u64 & 3) { r = r.wrapping_mul(3).wrapping_add(i); }",
                  f"r = r.wrapping_add((x as i64).wrapping_div(d as i64 | {rnd.choice([1, 3, 9])}) as u64);",
                  "r = r.wrapping_add(Some(x as u64).filter(|v| v & 1 == 0).map_or(3, |v| v & 15));"]
        if k == again:
            return f"    {rnd.choice(effects[2:4])}\n"
        if rnd.random() < 0.5:
            return ""
        taken = rnd.sample(others, rnd.choice([0, 1, 1, 2]))
        if rnd.random() < 0.6:
            taken.insert(rnd.randrange(len(taken) + 1), rnd.choice(effects))
        return "".join(f"    {text}\n" for text in taken)

    def function(k: int) -> str:
        result, first, second = signatures[k]
        steps = rnd.choices([(1, 0), (2, 0), (1, 1), (2, 1), (3, 0), (1, -1)], [4, 4, 2, 2, 1, 1], k=rnd.choice([1, 2, 2, 2, 3]))

        def kept(x: str) -> str:
            return x if rnd.random() < 0.85 else f"({x}) as {rnd.choice(['u8', 'i8', 'i16', 'u32'])} as {second}"

        numbers = [kept(f"x.wrapping_add({add})" if add > 0 else "x.wrapping_sub(1)" if add else "x") for _, add in steps]
        calls = [f"(f{k}(d.wrapping_sub({by}), {x}) as u64)" for (by, _), x in zip(steps, numbers)]
        if k and rnd.random() < 0.4:
            calls.insert(rnd.randrange(len(calls) + 1), value(rnd.randrange(k), str(rnd.randrange(3)), "x"))
        total = "r"
        for call in calls:
            by = rnd.choice(["", "", ".wrapping_mul(3)"])
            total = f"{total}.{rnd.choice(['wrapping_add', 'wrapping_add', 'wrapping_sub'])}({call}{by})"
        last, end = rnd.randrange(3), rnd.choice(["r ^ x as u64", "r.wrapping_add(d as u64)", "r", "r.wrapping_add(1)"])
        a, b = (f"(({text}) & 0xfffffff) as f64" if result == "f64" else f"({text}) as {result}" for text in (end, total))
        head = f"{rnd.choice(['', '#[inline(never)] '])}fn f{k}(d: {first}, x: {second}) -> {result} {{\n    let mut r = {rnd.randrange(9)}u64;\n{special(k)}"
        shape = rnd.randrange(3)
        if shape == 0:
            return head + f"    if (d as i32) <= {last} {{ return {a}; }}\n    {b}\n}}\n"
        if shape == 1:
            return head + f"    if (d as i32) <= {last} {{ {a} }} else {{ {b} }}\n}}\n"
        return head + f"    match d as i32 {{\n        i32::MIN..={last} => {a},\n        n if n % 2 == 0 => {b},\n        _ => r.wrapping_add({calls[0]}) as {result},\n    }}\n}}\n"

    def user(j: int) -> str:
        """Calls that are equal or nearly, on ways that lead from one to the other or do not."""
        k = rnd.randrange(len(signatures))

        def call() -> str:
            return value(k, *rnd.choice([("d", "x")] * 4 + [("d + 0", "x"), ("d", "x ^ 1"), ("d - 1", "x"), ("d", "x ^ 256"), ("d", "x ^ (1 << 32)")]))

        def between() -> str:
            return rnd.choice(["", "", "", "STATE.fetch_add(1, Relaxed); ", "cell.set(cell.get() ^ r); ", "let _mark = Mark(cell, r); "])

        lines = [f"r = r.wrapping_add({value(k, 'd', 'x')});"]
        for _ in range(rnd.randrange(1, 4)):
            what = f"{between()}r = r.wrapping_mul(5).wrapping_add({call()});"
            lines.append(rnd.choice([what, f"if x & {rnd.randrange(1, 8)} != 0 {{ {what} }}", f"for _ in 0..{rnd.randrange(1, 4)} {{ {what} }}",
                                     f"if x % 3 != 0 {{ {what} }} else {{ {between()}r ^= {call()}; }}"]))
        if rnd.random() < 0.3:
            lines[0] = f"if x & 2 != 0 {{ {lines[0]} }}"
        if rnd.random() < 0.4:
            lines.insert(rnd.randrange(len(lines)), f"let _mark = Mark(cell, {j});")
        body = "".join(f"    {line}\n" for line in lines)
        return f"#[inline(never)]\nfn u{j}(d: i64, x: u64, cell: &Cell<u64>) -> u64 {{\n    let mut r = 0u64;\n{body}    r.wrapping_add(STATE.load(Relaxed))\n}}\n"

    users = range(rnd.randrange(2, 5))
    runs = "".join(f"            show(catch_unwind(AssertUnwindSafe(|| u{j}(black_box(d), black_box(x), &cell))));\n" for j in users)
    return Whole(REPEATS + "".join(function(k) for k in range(len(signatures))) + "".join(user(j) for j in users) + f"""
struct Again(i64, u64);
impl Drop for Again {{
    fn drop(&mut self) {{
        println!("again");
        println!("again {{}}", {value(again, "self.0", "self.1")});
    }}
}}
#[inline(never)]
fn end(d: i64, x: u64) -> u64 {{
    let _again = Again(d, x);
    {value(again, "d", "x")}
}}
fn show(r: std::thread::Result<u64>) {{
    match r {{
        Ok(v) => print!("{{v}} "),
        Err(e) => print!("({{}}) ", e.downcast_ref::<String>().map_or("text", |s| s.as_str())),
    }}
}}
fn main() {{
    std::panic::set_hook(Box::new(|_| ()));
    let cell = Cell::new(0);
    for x in [0u64, 1, 2, 3, 35, 100, 200, 4294967295, 1234567890123] {{
        for d in 0..9i64 {{
{runs}            println!("{{}} {{}}", cell.get(), STATE.load(Relaxed));
        }}
    }}
    static PANICS: AtomicU64 = AtomicU64::new(0);
    std::panic::set_hook(Box::new(|_| {{
        if PANICS.fetch_add(1, Relaxed) == 1 {{
            println!("twice");
            std::process::exit(0);
        }}
    }}));
    for x in [0u64, 3, 35, 40] {{
        for d in 1..5i64 {{
            println!("{{}}", end(black_box(d), black_box(x)));
        }}
    }}
}}
""")


COLLECTED = """use std::hint::black_box;
fn main() {
    let mut s = 88172645463325252u64;
    let mut next = move || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for n in 0..40u64 {
"""


@topic("collected")
def collected(rnd: random.Random) -> Program:
    """functions that sort records and collect the results of a closure, which keeps a state and
    fails in several ways, each with a payload of its own, and go through the records again: what
    they return, with many values live at once"""
    def function(k: int) -> str:
        fields, width = rnd.randrange(2, 6), rnd.randrange(3, 7)
        kinds = [rnd.choices(["u64", "u32", "(u64, u64)"], [3, 1, 1], k=rnd.randrange(5)) for _ in range(rnd.randrange(2, 6))]

        def value(kind: str) -> str:
            if kind == "u32":
                return "a as u32"
            if kind == "u64":
                return rnd.choice(["a", "b", "end", "x.0", "x.1", "a ^ b", "k"])
            return rnd.choice(["(a, b)", "(end, k)", "last.unwrap_or((k, a))"])

        def error(i: int) -> str:
            return f"E{k}::V{i}" + f"({', '.join(map(value, kinds[i]))})" * bool(kinds[i])

        def test() -> str:
            return rnd.choice(["end < a", "a & 7 == 3", "b == 0", "last.is_some_and(|p| p.1 > a)", "end > seen && *w == 5"])

        fails = "".join(f"        if {test()} {{\n            return Err({error(i)});\n        }}\n" for i in range(1, len(kinds)))
        return f"""#[derive(Debug, Clone)]
enum E{k} {{ {', '.join(f"V{i}" + f"({', '.join(kind)})" * bool(kind) for i, kind in enumerate(kinds))} }}
#[derive(Debug, Clone)]
struct Item{k} {{ {', '.join(f'f{i}: u64' for i in range(fields))} }}
#[inline({rnd.choice(['never', 'always'])})]
fn step{k}(s: u64, a: u64, b: u64, c: u64, d: u64) -> Result<u64, u64> {{
    if (s ^ a) & 1023 == 7 {{ Err(s ^ d) }} else {{ Ok(s.rotate_left(5) ^ a.wrapping_mul(b | 1) ^ c) }}
}}
#[inline(never)]
fn f{k}(mut raw: Vec<([u64; {width}], u64)>, k: u64) -> Result<(u64, Vec<Item{k}>), E{k}> {{
    raw.sort_by_key(|(x, _)| x[{rnd.choice([0, 0, 1])}]);
    let raw: Vec<_> = raw.into_iter().map(|(x, w)| (({', '.join(f'x[{i}]' for i in range(width))}), w)).collect();
    let mut last: Option<(u64, u64)> = None;
    let mut seen = {rnd.choice(['k', '0'])};
    let items: Vec<Item{k}> = raw.iter().map(|(x, w)| {{
        let (a, b) = (x.0, x.1);
        let end = a.wrapping_add(b);
        a.checked_add(b).ok_or({error(0)})?;
{fails}        last = Some((a, end));
        seen = seen.max(end) ^ *w;
        Ok(Item{k} {{ {', '.join(f"f{i}: {rnd.choice(['a', 'b', 'end', 'x.2', 'end - a', '*w'])}" for i in range(fields))} }})
    }}).collect::<Result<_, _>>()?;
    let mut sum = items.last().map_or(k, |i| i.f0 + i.f1);
    for ((x, w), i) in raw.iter().zip(&items) {{
        sum = step{k}(sum, i.f0, i.f1, *w, x.2).map_err(|a| {{
            let (b, end, last) = (i.f0, i.f1 ^ x.1, Some((a, k)));
            {error(rnd.randrange(len(kinds)))}
        }})?;
    }}
    Ok((sum ^ seen, items))
}}
""", width

    functions = [function(k) for k in range(rnd.randrange(3, 7))]
    runs = "".join(
        f"        let raw = (0..n % 9).map(|i| ([i * 4096 + (next() >> 58){', next() >> 52' * (width - 1)}], next() >> 60)).collect();\n"
        f'        println!("{k} {{:?}}", f{k}(black_box(raw), n));\n' for k, (_, width) in enumerate(functions))
    return Whole("".join(text for text, _ in functions) + COLLECTED + runs + "    }\n}\n")


ROUNDS = """use std::cell::Cell;
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};
struct Mark<'a>(&'a Cell<u64>, usize);
impl Drop for Mark<'_> {
    fn drop(&mut self) {
        self.0.set(self.0.get().wrapping_mul(7).wrapping_add(self.1 as u64 + 1));
    }
}
"""


@topic("rounds")
def rounds(rnd: random.Random) -> Program:
    """loops over arrays of a few values, over references to them, and over small ranges, in one
    another, with `continue` and `break` to labels, subscripts and divisions that panic in some
    rounds, and values with destructors in the arrays and in the bodies"""
    serial = itertools.count()

    def number(names: list[str], depth: int = 0) -> str:
        shape = rnd.randrange(7 if depth < 2 else 3)
        if shape <= 1:
            return rnd.choice(names)
        if shape == 2:
            return f"{rnd.randrange(5)}usize"
        a, b = number(names, depth + 1), number(names, depth + 1)
        if shape == 3:
            return f"({a}).wrapping_add({b})"
        if shape == 4:
            return f"({a}).wrapping_mul({b}) % {rnd.randrange(3, 9)}"
        if shape == 5:
            return f"({a} ^ {b})"
        return f"({a}).wrapping_sub({rnd.randrange(1, 3)}) % {rnd.randrange(3, 9)}"

    def test(names: list[str]) -> str:
        a = rnd.choice(names)
        return rnd.choice([f"{a} == {rnd.randrange(3)}", f"{a} == {rnd.choice(names)}", f"{number(names, 1)} % 3 == 1",
                           f"{a} == 0 && {rnd.choice(names)} == 0"])

    def block(names: list[str], labels: list[str], pad: str, depth: int) -> str:
        return "".join(statement(names, labels, pad, depth) for _ in range(rnd.randrange(1, 4)))

    def statement(names: list[str], labels: list[str], pad: str, depth: int) -> str:
        k, inner = next(serial), pad + "    "
        shape = rnd.randrange(16 if depth else 8)
        if shape <= 2:
            return f"{pad}h = h.wrapping_mul(31).wrapping_add(({number(names)}) as u64);\n"
        if shape == 3 and labels:
            return f"{pad}if {test(names)} {{ {rnd.choice(['continue', 'continue', 'break'])} {rnd.choice(labels)}; }}\n"
        if shape <= 5:
            at = rnd.choice([f"{number(names)} % {rnd.choice([5, 5, 5, 6, 8])}", f"({rnd.choice(names)}).wrapping_add({rnd.choice(names)}) % {rnd.choice(names)}"])
            return f"{pad}h = h.wrapping_add(v[{at}] as u64);\n"
        if shape == 6:
            return f"{pad}h ^= (({number(names)}) {rnd.choice('/%')} {rnd.choice(names)}) as u64;\n"
        if shape == 7:
            return f"{pad}let _m{k} = Mark(log, {number(names)});\n"
        x, label = f"x{k}", f"'l{k}"
        items = [number(names) for _ in range(rnd.choice([1, 2, 3, 3, 3, 4, 5]))]
        array = f"[{', '.join(items)}]"
        body = block([*names, x], [*labels, label], inner, depth - 1)
        if shape <= 10:
            return f"{pad}{label}: for {x} in {array}{rnd.choice(['', '', '', '.into_iter().rev()'])} {{\n{body}{pad}}}\n"
        if shape == 11:
            return f"{pad}{label}: for &{x} in {rnd.choice(['&' + array, array + '.iter()'])} {{\n{body}{pad}}}\n"
        if shape == 12:
            of = rnd.choice(["0..3usize", "(0..4usize).rev()", "1..=3usize", f"0..{rnd.choice(names)} % 4", "(0..9usize).step_by(3)"])
            return f"{pad}{label}: for {x} in {of} {{\n{body}{pad}}}\n"
        if shape == 13:
            marks = ", ".join(f"Mark(log, {i})" for i in items)
            return f"{pad}{label}: for m{k} in [{marks}] {{\n{inner}let {x} = m{k}.1;\n{body}{pad}}}\n"
        if shape == 14:
            other = ", ".join(number(names) for _ in range(rnd.randrange(1, 5)))
            body = block([*names, x, f"y{k}"], [*labels, label], inner, depth - 1)
            return f"{pad}{label}: for ({x}, y{k}) in {array}.into_iter().zip([{other}]) {{\n{body}{pad}}}\n"
        body = block([*names, x, f"left{k}"], [*labels, label], inner, depth - 1)
        return (f"{pad}let mut it{k} = {array}.into_iter();\n{pad}{label}: while let Some({x}) = it{k}.next() {{\n"
                f"{inner}let left{k} = it{k}.{rnd.choice(['len()', 'as_slice().len()', 'as_slice().iter().fold(0usize, |a, b| a.wrapping_mul(3) ^ b)'])};\n"
                f"{body}{inner}if {test([x])} {{ let _ = it{k}.next_back(); }}\n{pad}}}\n")

    count = rnd.randrange(3, 6)
    functions = "".join(f"#[inline(never)]\nfn f{k}(a: usize, b: usize, v: &[u32], log: &Cell<u64>) -> u64 {{\n    let mut h = {k}u64;\n"
                        f"{''.join(statement(['a', 'b'], [], '    ', 3) for _ in range(3))}    h\n}}\n" for k in range(count))
    return Whole(ROUNDS + functions + f"""
fn main() {{
    std::panic::set_hook(Box::new(|_| ()));
    let v: Vec<u32> = (3..8).collect();
    let f = [{', '.join(f'f{k}' for k in range(count))}];
    for a in 0..5 {{
        for b in 0..4 {{
            for f in f {{
                let log = Cell::new(0);
                let r = catch_unwind(AssertUnwindSafe(|| f(black_box(a), black_box(b), black_box(&v), &log)));
                let r = r.map_err(|e| e.downcast_ref::<String>().map_or("text", |s| s.as_str()).to_string());
                print!("{{r:?}} {{}}; ", log.get());
            }}
            println!();
        }}
    }}
}}
""")


MISTAKES = """#![allow(unused, clippy::all)]
macro_rules! nothing { ($($t:tt)*) => {}; }
macro_rules! text { () => { "a" }; }
macro_rules! function { ($n:ident) => { fn $n() {} }; }"""
# Items to put a mistake in. N is the number of the item.
RIGHT = [
    "use std::ops::Deref as DN;",
    "use std::{fmt as fN, ops::{Add as aN, Sub as bN}};",
    "use ::core::{self as cN, cell::Cell as CN};",
    "pub(crate) use std::collections::*;",
    "nothing!(1 | 2);",
    "nothing![a b];",
    "nothing! { a => b }",
    "function!(gN);",
    "struct SN; impl SN { nothing!(a); fn f() {} }",
    "trait TN { nothing! { a } fn f(); }",
    "macro_rules! mN { ($a:expr, $($b:ident),*) => { 1 }; (b) => { [2] } }",
    "macro_rules! mN { () => { fn gN() {} } } mN!();",
    "#[allow(clippy::foo, unused)] fn gN() {}",
    "#[doc = text!()] fn gN() {}",
    '#[doc = "a"] #[inline(never)] #[must_use] fn gN() -> u8 { 1 }',
    "#[derive(Clone, Copy, PartialEq)] struct SN { a: u8, b: [u8; 2] }",
    "#[derive(Debug)] enum EN { A, B(u8, i8), C { d: u8 } }",
    '#[cfg(any(unix, windows, not(target_os = "none")))] fn gN() {}',
    "#[repr(C, align(8))] struct SN(u8);",
    "pub(in crate) const CN: u8 = 1 + 2 * 3;",
    "static SN: &[(u8, &str)] = &[(1, \"a\"), (2, \"b\")];",
    "type AN<'a, T> = Option<&'a mut [T]>;",
    "fn gN<'a, T: Clone + 'a, const M: usize>(a: &'a [T; M]) -> &'a T where T: Copy { &a[0] }",
    "trait TN: Clone { type A: Copy; const B: u8 = 1; fn f(&self) -> Self::A; }",
    "struct SN<T>(T); impl<T> Drop for SN<T> { fn drop(&mut self) {} }",
    "fn gN(a: u8) -> u8 { match a { 0 | 1 => 2, 3..=5 if a > 4 => { 6 } _ => a } }",
    "fn gN(a: Option<u8>) -> u8 { let Some(b) = a else { return 0 }; if let Some(c) = a { b + c } else { b } }",
    "fn gN() { 'a: loop { while true { break 'a; } } for i in 0..3 { let _ = i as u8; } }",
    "fn gN() -> u8 { let f = |a: u8, b| -> u8 { a + b }; let (x, mut y) = (1, 2); y += x; f(x, y) }",
    "fn gN(a: &[u8]) -> usize { a.iter().map(|b| *b as usize).sum::<usize>() + a[..1].len() }",
    "unsafe fn gN(a: *const u8) -> u8 { unsafe { *a } }",
    'extern "C" fn gN(a: u8) -> u8 { !a }',
    "mod nN { pub fn f() -> u8 { super::hN() } } fn hN() -> u8 { self::nN::f(); 1 }",
]
MISTAKEN = re.compile(r"""'\w+\b(?!')|"[^"]*"|\w+|::|=>|->|\.\.=?|&&|\|\||[-+*/%&|^=!<>]=|.""")
SLIPS = [
    "::", ",", ";", ":", "=", "=>", "->", "|", "&", "!", "#", "$", ".", "..", "?", "<", ">", "+", "-", "*", "@", "'a", "1",
    '"a"', "a", "_", "mod", "fn", "self", "super", "crate", "pub", "mut", "ref", "where", "as", "in", "if", "let", "const",
]


@topic("mistakes")
def mistakes(rnd: random.Random) -> Program:
    """items with one token too many, one too few, or a wrong one, also where `cfg` removes the
    item, which the compilers have to reject alike"""

    def item(n: int) -> str:
        text = re.sub(r"(?<=[A-Za-z])N\b", str(n), rnd.choice(RIGHT))
        tokens = MISTAKEN.findall(text)
        places = [i for i, token in enumerate(tokens) if token not in " ([{"]
        i = rnd.choice(places)
        shape = rnd.randrange(5)
        if tokens[i] in ")]}":
            # The rest of the file is no part of the item.
            tokens[i] = rnd.choice(")]}") if shape == 0 else f"{rnd.choice(SLIPS)} {tokens[i]}"
        elif shape == 0:
            tokens[i] = ""
        elif shape == 1:
            tokens[i] = f"{tokens[i]} {tokens[i]}"
        elif shape == 2:
            tokens[i] = f" {rnd.choice(SLIPS)} {tokens[i]}"
        elif shape == 3:
            tokens[i] = f" {rnd.choice(SLIPS)} "
        else:
            k = rnd.choice(places)
            if tokens[k] not in ")]}":
                tokens[i], tokens[k] = tokens[k], tokens[i]
        if re.search(r"& *(mut +)?self *:", "".join(tokens)):
            # rustc drops a `:` without a type here, except in the input of a macro.
            return item(n)
        # rustc checks the names of lints before `cfg` removes the item.
        is_removed = "allow" not in text and rnd.random() < 0.25
        return "#[cfg(false)] " * is_removed + "".join(tokens)

    return Parts(MISTAKES, [item(n) for n in range(12)], is_strict=True)


def described() -> str:
    lines = []
    for name, topic in TOPICS.items():
        words = " ".join((topic.make.__doc__ or "").split())
        first = f"  {name:13} "
        while words:
            cut = words if len(words) <= 60 else words[: words.rindex(" ", 0, 61)]
            lines.append(first + cut)
            words, first = words[len(cut):].strip(), " " * 16
    return "\n".join(lines)


def main() -> int:
    text = (__doc__ or "") % {"topics": described()}
    parser = argparse.ArgumentParser(
        description=text, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("topics", nargs="*", metavar="topic", help="all without one")
    parser.add_argument("--badc", default="target/release/badc")
    parser.add_argument("--badc-home")
    parser.add_argument("--rustc", default=os.environ.get("BADC_RUST_REFERENCE", "rustc"))
    parser.add_argument("--precise", default="", metavar="COMMAND")
    parser.add_argument("--start", type=int, default=0, help="the first seed")
    parser.add_argument("--count", type=int, default=20, help="programs of each topic")
    parser.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    parser.add_argument("--keep", default="target/rust_fuzz", help="for the programs that differ")
    parser.add_argument("--show", type=int, default=3, help="differences to print for each topic")
    parser.add_argument("--reduce", action="store_true")
    parser.add_argument("--print", action="store_true", help="only write the programs to stdout")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    unknown = [name for name in args.topics if name not in TOPICS]
    if unknown:
        parser.error(f"no topic {', '.join(unknown)}")
    if args.self_test:
        self_test(args)
        return 0
    if args.print:
        for name, seed in seeds_of(args):
            print(TOPICS[name].make(random.Random(f"{name}-{seed}")).text)
        return 0
    if not os.environ.get(capped.INSIDE):
        return capped.run([sys.executable, *sys.argv], capped.MAX_GIB, capped.MAX_SECONDS)
    with tempfile.TemporaryDirectory(prefix="rust_fuzz") as work:
        return fuzz(args, Compilers(args, Path(work)))


if __name__ == "__main__":
    sys.exit(main())
