#!/usr/bin/env python3
"""Random Zig programs, compiled by `badc` and by the official Zig compiler.

Each topic writes programs of one kind from a seed. A program is a list of
functions, each of which runs once at run time and once at comptime and
returns the bytes of its state. The reference compiler builds it, `badc` does
the same at -O0 and -O, and the tool compares which functions the compilers
reject and what the program prints. The interpreter of `badc` runs it, too,
and stops at an access whose address lacks the alignment that it states.

The topics:

%(topics)s

A program with a difference is saved under `--keep`, and fails the run.
`--reduce` leaves out functions and statements first, while a difference stays.
The differences that badc has on purpose are in `ACCEPTED`, each with the issue
that records it.

The reference is `--zig`, else `BADC_ZIG_REFERENCE`, else zig on PATH, and has to be
0.17.1, the version badc's frontend follows. badc compiles against the standard
library of the reference, except in a topic about its own. The run and all its
processes have 16 GiB of memory and one hour at most (`capped.py`).
"""
from __future__ import annotations

import argparse
import concurrent.futures
import dataclasses
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

import capped

VERSION = "0.17.1"
COMPILE_SECONDS, RUN_SECONDS = 300, 60


# What the programs print with: the interpreter has `printf`, too.
PRINT = """\
const std = @import("std");
pub const panic = std.debug.no_panic;
extern fn printf(format: [*:0]const u8, ...) c_int;
extern fn fflush(file: ?*anyopaque) c_int;
/// Prints texts, numbers, and lists of numbers on one line.
fn print(line: anytype) void {
    inline for (line) |x| {
        if (@TypeOf(x) == [:0]const u8) {
            _ = printf("%s ", x.ptr);
        } else if (@typeInfo(@TypeOf(x)) == .int) {
            _ = printf("%llu ", @as(u64, x));
        } else for (x) |n| {
            _ = printf("%llu ", @as(u64, n));
        }
    }
    _ = printf("\\n");
    _ = fflush(null);
}
"""


@dataclasses.dataclass
class Program:
    """Functions on lines of their own, each with the line of `main` that calls it."""

    head: str
    items: list[str]
    calls: list[str]
    bundled: bool = False  # Whether badc compiles it with its own library.
    library: str = ""  # The text of `library.zig`, a file that it imports.

    def __post_init__(self) -> None:
        self.items = [" ".join(item.split("\n")) for item in self.items]

    @property
    def text(self) -> str:
        main = ["pub export fn main() c_int { @setEvalBranchQuota(100000);", *self.calls, "return 0; }"]
        return "\n".join([PRINT + self.head, *self.items, *main, ""])

    def of(self, kept: list[int]) -> Program:
        return dataclasses.replace(self, items=[self.items[i] for i in kept], calls=[self.calls[i] for i in kept])

    @property
    def first(self) -> int:
        """The line of the first function."""
        return (PRINT + self.head).count("\n") + 2

    def item_at(self, line: int) -> int | None:
        """The index of the function in this line, or whose call is in it."""
        i, call = line - self.first, line - self.first - len(self.items) - 1
        found = i if i < len(self.items) else call
        return found if 0 <= found < len(self.items) else None


@dataclasses.dataclass
class Topic:
    make: Callable[[random.Random], Program]


TOPICS: dict[str, Topic] = {}
# A part of a function, and the issue that records why badc and Zig may differ on it.
ACCEPTED: list[tuple[str, str]] = [
    # An initializer that reads the payload it is stored to gets an undefined one at comptime,
    # and badc takes an undefined operand for zero.
    (r"w\.u = \.\{ \.c = [^;]*\bw\.u\.c\b|w\.o = [^;]*\bw\.o\.\?|w\.r = [^;]*\(try w\.r\)", "#3530"),
]


def is_accepted(item: str) -> bool:
    return any(re.search(part, item) for part, _ in ACCEPTED)


def topic(name: str) -> Callable:
    """Adds the function that writes the programs of a topic. Its docstring describes them."""

    def add(make):
        TOPICS[name] = Topic(make)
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
        self.badc, self.zig, self.work = args.badc, args.zig, work
        found = self.run([self.zig, "version"], RUN_SECONDS).stdout.strip()
        if found != VERSION:
            sys.exit(f"zig_fuzz.py: {self.zig} is {found or 'no Zig compiler'}, not {VERSION}")
        env = self.run([self.zig, "env"], RUN_SECONDS).stdout
        self.std = re.search(r'\.std_dir = "([^"]*)"', env)[1]

    def run(self, command: list[str], seconds: int) -> subprocess.CompletedProcess:
        caches = {f"ZIG_{k}_CACHE_DIR": str(self.work / "cache") for k in ("LOCAL", "GLOBAL")}
        try:
            return subprocess.run(
                command, capture_output=True, text=True, errors="replace", timeout=seconds,
                env={**os.environ, **caches}, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            return subprocess.CompletedProcess(command, 124, "", "error: it does not end")

    def reference(self, source: Path, *output: str) -> subprocess.CompletedProcess:
        return self.run([self.zig, "build-exe", "-j1", "-lc", *output, str(source)], COMPILE_SECONDS)

    def ours(self, source: Path, bundled: bool, *options: str) -> subprocess.CompletedProcess:
        mode = ["-q", "-j1", "--verify-ssa", "--zig-mode=debug", *([] if bundled else [f"--zig-std={self.std}"])]
        return self.run([self.badc, *mode, *options, str(source)], COMPILE_SECONDS)

    def output(self, program: Path) -> tuple[int, list[str]]:
        result = self.run([str(program)], RUN_SECONDS)
        program.unlink(missing_ok=True)
        return result.returncode, result.stdout.split("\n")


def errors_at(messages: str, source: Path, first: int) -> dict[int, str]:
    """The errors by lines from `first` on: both compilers write `path:1:2: error: message`. An
    error in a line before belongs to the first such line in the notes and the trace below it."""
    path = rf"(?:\S*[/\\])?{re.escape(source.name)}"
    starts = [m.start() for m in re.finditer(r"^\S[^\n]*: error: ", messages, re.M)]
    found: dict[int, str] = {}
    for a, b in zip(starts, [*starts[1:], len(messages)]):
        block = messages[a:b]
        lines = [int(n) for n in re.findall(rf"^\s*(?:\S+: )?{path}:(\d+):\d+", block, re.M)]
        at = next((n for n in lines if n >= first), None)
        if at is not None:
            found.setdefault(at, re.search(r": error: ([^\n]*)", block)[1][:200])
    return found


def first_message(result: subprocess.CompletedProcess) -> str:
    lines = (result.stderr + result.stdout).split("\n")
    found = [line for line in lines if re.search(r"error|panic", line)]
    return (found or lines)[0][:300]


class Check:
    """The comparison of one program."""

    def __init__(self, compilers: Compilers, source: Path):
        self.compilers, self.source = compilers, source
        self.program = source.with_suffix(".exe")

    def write(self, program: Program) -> None:
        """Writes the program in its directory, where all its variants have one library."""
        self.source.write_text(program.text)
        library = self.source.with_name("library.zig")
        if program.library and not library.exists():
            library.write_text(program.library)

    def difference(self, program: Program) -> Difference | None:
        """What the functions do that both compilers accept, then which ones only one accepts."""
        theirs = self.accepted(program, lambda: self.compilers.reference(self.source, "-fno-emit-bin"))
        if isinstance(theirs, str):
            raise Skipped(theirs)
        mine = self.accepted(program, lambda: self.compilers.ours(self.source, program.bundled, "-fsyntax-only"))
        if isinstance(mine, str):
            return Difference(f"badc: {mine}", program)
        (kept, why), (ours, why_not) = theirs, mine
        both = program.of([i for i in kept if i in ours])
        if both.items and (found := self.compare_runs(both)):
            return found
        for i in sorted(set(kept) ^ set(ours)):
            if is_accepted(program.items[i]):
                continue
            what = (f"badc rejects this, and Zig does not: {why_not[i]}" if i in kept else
                    f"Zig rejects this, and badc does not: {why[i]}")
            return Difference(f"{what}\n  {program.items[i][:900]}", program.of([i]))
        return None

    def compare_runs(self, program: Program) -> Difference | None:
        self.write(program)
        result = self.compilers.reference(self.source, f"-femit-bin={self.program}")
        if result.returncode:
            raise Skipped(first_message(result))
        want = self.compilers.output(self.program)
        for level in ("--interp -mstrict-align", "-O0", "-O", "-O -mstrict-align"):
            if "--interp" in level:
                result = self.compilers.ours(self.source, program.bundled, *level.split())
                status, got = result.returncode, result.stdout.split("\n")
                if status != want[0]:
                    return Difference(f"{level}: badc: {first_message(result)}", program)
            else:
                result = self.compilers.ours(self.source, program.bundled, *level.split(), "-o", str(self.program))
                if result.returncode:
                    return Difference(f"{level}: badc: {first_message(result)}", program)
                status, got = self.compilers.output(self.program)
            names = [int(re.search(r"\d+", item)[0]) for item in program.items]
            for theirs, mine in zip(want[1], got):
                if theirs != mine:
                    i, when, *_ = [*theirs.split(), "0", ""]
                    i = int(i)
                    alone = program.of([names.index(i)]) if i in names else program
                    if when == "comptime" and i in names and is_accepted(alone.items[0]):
                        continue
                    what = f"{level}:\n  zig:  {theirs[:300]}\n  badc: {mine[:300]}"
                    return Difference(f"{what}\n  {alone.items[0][:900]}", alone)
            if (status, len(got)) != (want[0], len(want[1])):
                what = f"{level}: it ends with {status} after {len(got)} lines, and Zig's with "
                return Difference(what + f"{want[0]} after {len(want[1])}", program)
        return None

    def accepted(self, program: Program, compiler: Callable) -> tuple[list[int], dict[int, str]] | str:
        """The functions that a compiler accepts together, and the messages for the others; or the
        message of a failure at none of them, as that of a compiler that crashes or does not end."""
        kept, why = list(range(len(program.items))), {}
        while kept:
            present = program.of(kept)
            self.write(present)
            result = compiler()
            if result.returncode == 0:
                break
            errors = errors_at(result.stderr + result.stdout, self.source, program.first)
            rejected = {present.item_at(line): text for line, text in errors.items()}
            rejected.pop(None, None)
            if not rejected:
                return first_message(result)
            why |= {kept[i]: text for i, text in rejected.items()}
            kept = [n for i, n in enumerate(kept) if i not in rejected]
        return kept, why


def smaller(text: str) -> list[str]:
    """The function without one of its statements or blocks, the largest first."""
    opened, spans, start = [], set(), 0
    for i, c in enumerate(text):
        if c == "{":
            opened.append((start, i))
            start = i + 1
        elif c == "}" and opened:
            before, bracket = opened.pop()
            start = i + 1
            spans |= {(before, i + 1), (bracket + 1, i)}
        elif c == ";":
            spans.add((start, i + 1))
            start = i + 1
    spans = sorted((s for s in spans if text[s[0] : s[1]].strip()), key=lambda s: s[0] - s[1])
    return [text[:a] + text[b:] for a, b in spans]


def reduced(check: Check, found: Difference, jobs: int) -> Difference:
    """A smaller program with a difference, as far as leaving out parts of it leads."""

    def tried(job: tuple[int, Program]) -> Difference | None:
        i, program = job
        own = type(check)(check.compilers, check.source.with_stem(f"{check.source.stem}_{i}"))
        try:
            return own.difference(program)
        except Skipped:
            return None
        finally:
            own.source.unlink(missing_ok=True)
            own.program.unlink(missing_ok=True)

    def programs(p: Program) -> list[Program]:
        fewer = [p.of([k for k in range(len(p.items)) if k != i]) for i in range(len(p.items)) if len(p.items) > 1]
        return fewer + [dataclasses.replace(p, items=[*p.items[:i], text, *p.items[i + 1:]])
                        for i, item in enumerate(p.items) for text in smaller(item)]

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        start, smaller_since = 0, False
        while True:
            left = programs(found.program)
            if start >= len(left):
                if not smaller_since:
                    return found
                start, smaller_since = 0, False
                continue
            differences = [d for d in pool.map(tried, enumerate(left[start : start + jobs])) if d]
            if differences:
                found, smaller_since = min(differences, key=lambda d: len(d.program.text)), True
            else:
                start += jobs


STATE = """\
const Bad = error{ Gone, Other };
const C = struct {
    n: u8 = 1,
    a: [3]u8 = .{ 1, 2, 3 },
    o: ?u8 = 5,
    fn inc(c: *C) void { c.n +%= 1; }
    fn add(c: *C, k: u8) *C { c.n +%= k; return c; }
    fn get(c: *const C) u8 { return c.n; }
    fn val(c: C) u8 { return c.n +% c.a[1]; }
    fn any(c: anytype) void { if (!@typeInfo(@TypeOf(c)).pointer.is_const) c.n +%= 3; }
    fn new(n: u8) C { return .{ .n = n }; }
    fn maybe(n: u8) ?C { return if (n % 2 == 0) null else .{ .n = n }; }
    fn made(n: u8) Bad!C { return if (n % 2 == 0) error.Gone else .{ .n = n }; }
};
const U = union(enum) { c: C, b: u8, v };
const N = union(enum) { x: u8, y: u16, z: u32, s: []const u8, p: *const [3]u8, o: ?u8, v };
const W = struct {
    c: C = .{},
    e: [2]C = .{ .{ .n = 10 }, .{ .n = 20 } },
    o: ?C = .{ .n = 30 },
    r: Bad!C = .{ .n = 40 },
    u: U = .{ .c = .{ .n = 50 } },
    ou: ?U = .{ .b = 60 },
    oo: ??C = @as(?C, .{ .n = 70 }),
    n: N = .{ .z = 0x01020304 },
    b: u8 = 80,
};
const State = [48]u8;
const Dump = struct {
    s: State = @splat(0),
    at: usize = 0,
    fn byte(d: *Dump, b: u8) void { d.s[d.at] = b; d.at += 1; }
    fn c(d: *Dump, v: C) void { d.byte(v.n); d.byte(v.a[0] +% 3 *% v.a[1] +% 7 *% v.a[2]); d.byte(v.o orelse 99); }
    fn u(d: *Dump, v: U) void { switch (v) { .c => |x| d.c(x), .b => |x| d.byte(x), .v => d.byte(98) } }
    fn n(d: *Dump, v: N) void {
        switch (v) {
            inline .x, .y, .z => |x| { d.byte(@truncate(x)); d.byte(@truncate(@as(u32, x) >> 8)); },
            .s => |x| { d.byte(x[0]); d.byte(@truncate(x.len)); },
            .p => |x| d.byte(x[1]),
            .o => |x| d.byte(x orelse 92),
            .v => d.byte(91),
        }
    }
    fn w(d: *Dump, v: W) void {
        d.c(v.c);
        for (v.e) |x| d.c(x);
        if (v.o) |x| d.c(x) else d.byte(97);
        if (v.r) |x| d.c(x) else |_| d.byte(96);
        d.u(v.u);
        if (v.ou) |x| d.u(x) else d.byte(95);
        if (v.oo) |x| { if (x) |y| d.c(y) else d.byte(94); } else d.byte(93);
        d.n(v.n);
        d.byte(v.b);
    }
};
fn show(id: u32, when: [:0]const u8, r: anyerror!State) void {
    if (r) |s| print(.{ id, when, s }) else |e| print(.{ id, when, @as([:0]const u8, @errorName(e)) });
}
var yes = true;
var one: usize = 1;"""


class Places:
    """Statements that reach the parts of a `W` through unwraps and branches."""

    def __init__(self, rnd: random.Random):
        self.rnd = rnd
        self.fresh = 0

    def name(self, prefix: str) -> str:
        self.fresh += 1
        return f"{prefix}{self.fresh}"

    def pick(self, *weighted: tuple[int, Callable[[], str] | str]) -> str:
        found = self.rnd.choices([f for _, f in weighted], [n for n, _ in weighted])[0]
        return found if isinstance(found, str) else found()

    def leave(self) -> str:
        return self.pick((3, "return error.Left"), (1, "unreachable"), (2, "return done(&w)"))

    def number(self) -> str:
        return self.pick((3, str(self.rnd.randrange(1, 9))), (1, "w.b"), (1, "@intCast(i)"), (1, "w.c.get()"))

    def index(self, count: int) -> str:
        return self.pick((2, str(self.rnd.randrange(count))), (1, "i"))

    def condition(self) -> str:
        return self.pick((3, "t"), (2, "!t"), (1, "w.b > 9"), (1, "i == 1"))

    def branches(self, place: Callable[[], str]) -> str:
        """One of two places, in parentheses."""
        label = self.name("l")
        a, b = place(), place()
        return self.pick(
            (3, f"(if ({self.condition()}) {a} else {b})"),
            (2, f"(switch (i) {{ 0 => {a}, else => {b} }})"),
            (2, f"({label}: {{ if ({self.condition()}) break :{label} {a}; break :{label} {b}; }})"),
        )

    def struct(self, depth: int = 2) -> str:
        """A place of type `C`."""
        plain = [(4, "w.c"), (3, lambda: f"w.e[{self.index(2)}]"), (2, "k"), (2, "x"), (1, "p.*")]
        if depth == 0:
            return self.pick(*plain)
        less = lambda: self.struct(depth - 1)  # noqa: E731
        return self.pick(
            *plain, (2, "w.o.?"), (4, lambda: f"(w.o orelse {self.leave()})"),
            (3, "(try w.r)"), (3, lambda: f"(w.r catch {self.leave()})"),
            (2, lambda: f"({self.pick((1, 'w.o orelse'), (1, 'w.r catch'))} {less()})"),
            (2, lambda: f"(w.r catch |e{self.name('')}| switch (e{self.fresh}) {{ error.Gone, error.Other => {self.leave()} }})"),
            (2, "w.oo.?.?"), (2, lambda: f"((w.oo orelse {self.leave()}) orelse {self.leave()})"),
            (2, "w.u.c"), (3, lambda: self.branches(less)), (1, lambda: f"(&{less()}).*"),
            (1, lambda: f"C.new({self.number()})"), (1, lambda: f"(C.maybe({self.number()}) orelse {self.leave()})"),
            (1, lambda: f"(C.made({self.number()}) catch {less()})"),
            (1, lambda: f"@as(C, {less()})"), (1, "c"),
        )

    def union(self) -> str:
        """A place of type `U`."""
        return self.pick(
            (4, "w.u"), (2, "w.ou.?"), (4, lambda: f"(w.ou orelse {self.leave()})"),
            (3, lambda: self.branches(lambda: self.pick((1, "w.u"), (1, "w.ou.?")))), (1, "ku"))

    def numbers(self) -> str:
        """A `switch` on a place of type `N`, with captures of several fields."""
        q = self.name("q")
        items = self.rnd.sample([".x", ".y", ".z"], self.rnd.randrange(1, 4))
        texts = self.rnd.sample([".s", ".p"], self.rnd.randrange(1, 3))
        by_pointer = self.rnd.randrange(5) == 0
        inline = "inline " if self.rnd.randrange(4) == 0 else ""
        place = self.pick((4, "w.n"), (1, "@as(N, w.n)"), (1, lambda: self.branches(lambda: "w.n")))
        number = f"|*{q}| {q}.* +%= 1" if by_pointer else f"|{q}| w.b +%= @truncate({q} ^ ({q} >> 7))"
        return (f"switch ({place}) {{ {inline}{', '.join(items)} => {number}, "
                f"{', '.join(texts)} => |{q}| w.b +%= {q}[{q}.len - 1], .o{', .x' if '.x' not in items else ''} => |{q}| "
                f"w.b +%= {q} orelse 9, else => {{}} }}")

    def optional(self) -> tuple[str, str]:
        """A place that is an optional, and the type of its payload."""
        return self.rnd.choice([
            ("w.o", "C"), (f"(w.oo orelse {self.leave()})", "C"), ("w.oo.?", "C"),
            (f"{self.struct()}.o", "u8"), (f"{self.struct()}.o", "u8"),
            (self.branches(lambda: "w.o"), "C"), (f"C.maybe({self.number()})", "C"), ("w.ou", "U")])

    def change(self, place: str, ty: str) -> str:
        """A statement that changes the value of a type at a place."""
        if ty == "u8":
            return f"{place} +%= {self.number()};"
        if ty == "U":
            return f"{place} = .{{ .b = {self.rnd.randrange(9)} }};"
        return self.pick((3, f"{place}.inc();"), (2, f"{place}.n +%= 2;"), (1, f"{place}.a[1] = 9;"))

    def receiver(self) -> str:
        c = self.struct()
        return self.pick(
            (6, f"{c}.inc();"), (3, f"_ = {c}.add({self.number()});"), (2, f"{c}.add(1).inc();"),
            (2, f"{c}.any();"), (2, f"w.b = {c}.get();"), (2, f"w.b = {c}.val();"),
            (1, f"C.inc(&{c});"), (1, f"C.any(&{c});"))

    def initializer(self, place: str) -> str:
        """A value of type `C` from parts of `place`, where it is to be stored."""
        def part() -> str:
            return self.pick((3, f"{place}.n"), (3, f"{place}.a[{self.index(3)}]"), (1, f"({place}.o orelse 7)"),
                             (1, "w.c.n"), (1, self.number))

        def literal() -> str:
            fields = [f".n = {part()}", f".o = {part()}",
                      f".a = {self.pick((3, '.'), (1, '[3]u8'))}{{ {part()}, {part()}, {part()} }}"]
            fields = self.rnd.sample(fields, self.rnd.randrange(1, 4))
            return f"{self.pick((4, '.'), (2, 'C'))}{{ {', '.join(fields)} }}"

        label = self.name("l")
        return self.pick(
            (6, literal), (1, lambda: f"@as(C, {literal()})"), (2, lambda: self.branches(literal)),
            (1, lambda: self.branches(lambda: self.pick((1, literal), (1, self.struct)))),
            (1, lambda: f"C.maybe({self.number()}) orelse {literal()}"),
            (1, lambda: f"C.made({self.number()}) catch {literal()}"),
            (1, lambda: f"{label}: {{ defer {place}.n +%= 1; break :{label} {literal()}; }}"))

    def store(self) -> str:
        c, other = self.struct(), self.struct()
        q = self.name("q")
        return self.pick(
            (6, lambda: f"{c} = {self.initializer(c)};"), (1, lambda: f"w.o = {self.initializer('w.o.?')};"),
            (1, lambda: f"w.r = {self.initializer('(try w.r)')};"),
            (2, lambda: f"w.u = .{{ .c = {self.initializer('w.u.c')} }};"),
            (2, lambda: f"w = .{{ .c = {self.initializer('w.c')}, .b = w.c.n, .e = .{{ w.e[1], w.c }} }};"),
            (2, lambda: f"{c}.n, {c}.a[{self.index(3)}] = .{{ {c}.a[{self.index(3)}], {c}.n }};"),
            (1, lambda: f"{c}.n, const {q}, w.b = .{{ w.b, {c}.n, {c}.n }}; w.b +%= {q};"),
            (4, f"{c}.n = {self.number()};"), (3, f"{c}.n +%= {self.number()};"), (3, f"{c} = {other};"),
            (2, f"{c} = .{{ .n = {self.number()} }};"), (3, f"{c}.a[{self.index(3)}] = {self.number()};"),
            (2, f"{c}.a[1..][{self.index(2)}] = {self.number()};"),
            (2, f"const {q} = {c}.a[i..]; {q}[0] = {self.number()};"),
            (2, f"const {q} = &{c}; {q}.n = {self.number()};"), (2, f"{self.union()} = .{{ .c = {other} }};"),
            (2, f"for (&{c}.a) |*{q}| {q}.* +%= {self.number()};"),
            (2, f"const {q} = &@as(C, {c}); {self.change(c, 'C')} w.b +%= {q}.n;"),
            (1, f"std.mem.swap(u8, &{c}.n, &{other}.n);"), (1, f"{c}.o = null;"))

    def capture(self) -> str:
        q = self.name("q")
        by = self.pick((3, "*"), (1, ""))
        value = f"{q}.*" if by else q

        def body(ty: str) -> str:
            if by:
                return self.change(q if ty == "C" else value, ty)
            return {"C": f"w.b = {q}.n;", "u8": f"w.b +%= {q};", "U": f"w.u = {q};"}[ty]

        kind = self.rnd.randrange(11)
        if kind > 7:
            return self.numbers()
        if kind < 3:
            place, ty = self.optional()
            tail = self.pick((2, ""), (1, f" else {{ w.b = {self.number()}; }}"))
            return f"if ({place}) |{by}{q}| {{ {body(ty)} }}{tail}"
        if kind == 3:
            place, ty = self.optional()
            return f"while ({place}) |{by}{q}| {{ {body(ty)} break; }}"
        if kind == 4:
            place = self.pick((2, "w.r"), (1, f"C.made({self.number()})"), (1, lambda: self.branches(lambda: "w.r")))
            tail = f"else |e{q}| {{ if (e{q} == error.Gone) return e{q}; }}"
            if self.rnd.randrange(3) == 0:
                return f"while ({place}) |{by}{q}| {{ {body('C')} break; }} {tail}"
            return f"if ({place}) |{by}{q}| {{ {body('C')} }} {tail}"
        if kind == 5:
            place = self.pick((1, "w.e"), (1, f"{self.struct()}.a"))
            ty = "C" if place == "w.e" else "u8"
            return f"for ({'&' if by else ''}{place}, 0..) |{by}{q}, n{q}| {{ if (n{q} == i) continue; {body(ty)} }}"
        other = self.pick((2, f".b => |{by}{q}| {{ {body('u8')} }}, .v => {{}}"), (1, "else => {}"))
        return f"switch ({self.union()}) {{ .c => |{by}{q}| {{ {body('C')} }}, {other} }}"


def places(rnd: random.Random, kinds: tuple[tuple[int, str], ...], count: int = 30) -> Program:
    items, calls = [], []
    for i in range(count):
        g = Places(rnd)
        body = " ".join(
            getattr(g, rnd.choices([k for _, k in kinds], [n for n, _ in kinds])[0])()
            for _ in range(rnd.randrange(1, 5)))
        start = rnd.choice(["", "", "", "w.o = null; ", "w.r = error.Gone; ", "w.ou = null; ", "w.oo = @as(?C, null); "])
        start += rnd.choice(["", "w.n = .{ .x = 5 }; ", "w.n = .{ .y = 300 }; ", 'w.n = .{ .s = "text" }; ', 'w.n = .{ .p = "ptr" }; '])
        items.append(
            f"fn t{i}(i: usize, t: bool, c: C) anyerror!State {{ var w: W = .{{}}; var x: C = .{{ .n = 90 }}; "
            f"const k: C = .{{ .n = 91 }}; const ku: U = .{{ .b = 92 }}; const p = &w.e[1]; _ = .{{ i, t, c, k, ku, p, &x, &w }}; "
            f"const done = struct {{ fn f(v: *const W) State {{ var d: Dump = .{{}}; d.w(v.*); return d.s; }} }}.f; "
            f"{start}{body} w.b +%= x.n; return done(&w); }}")
        arguments = rnd.choice(["one, yes", "one - 1, yes", "one, !yes"])
        known = arguments.replace("one", "1").replace("!yes", "false").replace("yes", "true")
        calls.append(f'show({i}, "run", t{i}({arguments}, .{{ .n = 93 }})); show({i}, "comptime", comptime t{i}({known}, .{{ .n = 93 }}));')
    return Program(STATE, items, calls)


@topic("receivers")
def receivers(rnd: random.Random) -> Program:
    """Method calls whose receiver is a variable, a constant, a temporary, or a part of one, reached
    through `orelse`, `catch`, `try`, `.?`, and branches. Calls that change a constant are errors."""
    return places(rnd, ((5, "receiver"), (1, "store")))


@topic("captures")
def captures(rnd: random.Random) -> Program:
    """`if`, `while`, `for`, and `switch` whose captures point into their operand or copy it."""
    return places(rnd, ((5, "capture"), (1, "receiver")))


@topic("stores")
def stores(rnd: random.Random) -> Program:
    """Stores, compound assignments, slices, and addresses of the same places."""
    return places(rnd, ((5, "store"), (1, "capture")))


ORDER = """\
const State = struct { s: [96]u8 = @splat(0), n: usize = 0, r: usize = 0 };
const Trace = struct {
    s: State = .{},
    fn at(t: *Trace, k: u8, v: usize) usize { t.s.s[t.s.n] = k; t.s.n += 1; return v; }
    fn opt(t: *Trace, k: u8, v: ?usize) ?usize { _ = t.at(k, 0); return v; }
    fn err(t: *Trace, k: u8, v: usize) error{Zero}!usize { _ = t.at(k, 0); return if (v == 0) error.Zero else v; }
    fn pick(t: *Trace, k: u8) []const S { _ = t.at(k, 0); return &table; }
    fn none(t: *Trace, k: u8) void { _ = t.at(k, 0); }
    fn end(t: *Trace, r: usize) State { t.s.r = r; return t.s; }
};
const S = struct {
    a: [2]usize = .{ 1, 2 },
    b: [2][2]usize = .{ .{ 3, 4 }, .{ 5, 6 } },
    n: usize = 7,
    v: void = {},
    f: *const fn (usize) usize = &twice,
    fn get(s: S, i: usize) usize { return s.a[i & 1]; }
    fn sum(s: *const S, i: usize, k: usize) usize { return s.b[i & 1][k & 1]; }
    fn part(s: *S, t: *Trace, k: u8) *S { _ = t.at(k, 0); return s; }
    fn set(s: *S, i: usize, v: usize) *S { s.a[i & 1] = v; return s; }
};
fn twice(a: usize) usize { return a *% 2; }
const table = [2]S{ .{}, .{ .a = .{ 8, 9 } } };
fn sum(list: *const [2]S) usize {
    var r: usize = 0;
    for (list) |s| { for (s.a ++ s.b[0] ++ s.b[1] ++ .{s.n}) |x| r = r *% 31 +% x; }
    return r;
}
fn three(a: usize, b: usize, c: usize) usize { return a +% 3 *% b +% 5 *% c; }
fn show(id: u32, when: [:0]const u8, r: anyerror!State) void {
    const s = r catch unreachable;
    print(.{ id, when, s.s[0..s.n], s.r });
}"""


class Order:
    """Expressions whose operands each leave a mark when they are evaluated."""

    def __init__(self, rnd: random.Random):
        self.rnd = rnd
        self.marks = 0

    def pick(self, *weighted: tuple[int, Callable[[], str]]) -> str:
        return self.rnd.choices([f for _, f in weighted], [n for n, _ in weighted])[0]()

    def mark(self) -> str:
        self.marks += 1
        return str(self.marks)

    def leaf(self) -> str:
        return f"t.at({self.mark()}, {self.rnd.randrange(4)})"

    def index(self, depth: int) -> str:
        """0 or 1."""
        if depth <= 0 or self.rnd.randrange(3):
            return f"t.at({self.mark()}, {self.rnd.randrange(2)})"
        return f"{self.number(depth - 1)} & 1"

    def struct(self, depth: int) -> str:
        """An `S`, as a place or a value."""
        i = lambda: self.index(depth - 1)  # noqa: E731
        return self.pick(
            (3, lambda: f"local[{i()}]"), (3, lambda: f"table[{i()}]"), (2, lambda: f"slice[{i()}]"),
            (1, lambda: f"many[{i()}]"), (2, lambda: f"t.pick({self.mark()})[{i()}]"),
            (1, lambda: f"local[{i()}].part(t, {self.mark()})"), (1, lambda: f"slice[{i()}..][0]"),
            (1, lambda: f"local[{i()}].set({i()}, {self.number(depth - 1)})"),
            (1, lambda: f"(S{self.fields(depth)})"),
            (1, lambda: f"(if ({self.number(depth - 1)} > {self.leaf()}) table[{i()}] else local[{i()}])"))

    def fields(self, depth: int) -> str:
        """The initializers of some fields of an `S`, in any order."""
        n = lambda: self.number(depth - 1)  # noqa: E731
        fields = [f".n = {n()}", f".a = .{{ {n()}, {self.leaf()} }}", f".v = t.none({self.mark()})"]
        return f"{{ {', '.join(self.rnd.sample(fields, self.rnd.randrange(1, 4)))} }}"

    def array(self, depth: int) -> str:
        """Two numbers."""
        less = depth - 1
        return self.pick(
            (4, lambda: f"{self.struct(less)}.a"), (3, lambda: f"{self.struct(less)}.b[{self.index(less)}]"),
            (1, lambda: f"[2]usize{{ {self.number(less)}, {self.number(less)} }}"),
            (1, lambda: f"@as([2]usize, @splat({self.number(less)}))"),
            (1, lambda: f"@as(@Vector(2, usize), {self.struct(less)}.a)"))

    def number(self, depth: int = 3) -> str:
        if depth <= 0:
            return self.leaf()
        less = depth - 1
        n = lambda: self.number(less)  # noqa: E731
        return self.pick(
            (2, self.leaf), (2, lambda: f"({n()} {self.rnd.choice(['+%', '*%', '-%', '|', '^'])} {n()})"),
            (5, lambda: f"{self.array(less)}[{self.index(less)}]"), (1, lambda: f"{self.struct(less)}.n"),
            (1, lambda: f"three({n()}, {n()}, {n()})"), (1, lambda: f"{self.struct(less)}.get({n()})"),
            (1, lambda: f"{self.struct(less)}.sum({n()}, {n()})"), (1, lambda: f"{self.struct(less)}.f({n()})"),
            (1, lambda: f"@{self.rnd.choice(['max', 'min'])}({n()}, {n()}, {n()})"),
            (1, lambda: f"@as(usize, @intFromBool({n()} {self.rnd.choice(['==', '<', '>='])} {n()}))"),
            (1, lambda: f"(t.opt({self.mark()}, {self.rnd.choice(['null', '1'])}) orelse {n()})"),
            (1, lambda: f"(t.err({self.mark()}, {self.rnd.randrange(2)}) catch {n()})"),
            (1, lambda: f"(if ({n()} == {n()}) {n()} else {n()})"),
            (1, lambda: f"(switch ({n()}) {{ 0 => {n()}, 1, 2 => |v| v +% {n()}, else => |v| {n()} +% v }})"),
            (1, lambda: self.block(less)),
            (1, lambda: f"@shlWithOverflow({n()}, 1)[{self.index(less)}]"),
            (1, lambda: f".{{ {n()}, {n()} }}[{self.rnd.randrange(2)}]"))

    def block(self, depth: int) -> str:
        label = f"b{self.mark()}"
        return f"({label}: {{ {self.statement(depth)} break :{label} {self.number(depth)}; }})"

    def statement(self, depth: int = 3) -> str:
        less = depth - 1
        i, n = (lambda: self.index(less)), (lambda: self.number(less))
        place = lambda: self.pick(  # noqa: E731
            (2, lambda: f"local[{i()}].a[{i()}]"), (1, lambda: f"slice[{i()}].b[{i()}][{i()}]"),
            (1, lambda: f"local[{i()}].part(t, {self.mark()}).n"), (1, lambda: f"many[{i()}].n"))
        return self.pick(
            (4, lambda: f"r = r *% 3 +% {self.number(depth)};"), (3, lambda: f"{place()} = {n()};"),
            (2, lambda: f"{place()} {self.rnd.choice(['+%=', '^=', '*%='])} {n()};"),
            (1, lambda: f"{{ const x, const y = .{{ {n()}, {n()} }}; r +%= x -% y; }}"),
            (1, lambda: f"{{ {place()}, const x, {place()} = .{{ {n()}, {n()}, {n()} }}; r +%= x; }}"),
            (2, lambda: f"local[{i()}] = {self.pick((2, lambda: '.'), (1, lambda: 'S'))}{self.fields(less)};"),
            (1, lambda: f"local[{i()}].a = .{{ {n()}, {n()} }};"),
            (1, lambda: f"for ({self.struct(less)}.a[{i()}..], {n()}..) |x, k| r +%= x *% k;"),
            (1, lambda: f"@memcpy(local[{i()}].a[{i()}..][0..1], table[{i()}].a[{i()}..][0..1]);"),
            (1, lambda: f"{{ defer _ = {self.leaf()}; r +%= {n()}; }}"),
            (1, lambda: f"if ({n()} < {n()}) {{ r +%= {n()}; }} else {{ r ^= {n()}; }}"))


@topic("order")
def order(rnd: random.Random) -> Program:
    """Operands that leave marks: the order in which they are evaluated, each of them once."""
    items, calls = [], []
    while len(items) < 30:
        g = Order(rnd)
        body = " ".join(g.statement(rnd.randrange(1, 4)) for _ in range(rnd.randrange(1, 4)))
        if g.marks > 90:
            continue
        i = len(items)
        items.append(
            f"fn t{i}() State {{ var trace: Trace = .{{}}; const t = &trace; var local = [2]S{{ .{{}}, .{{ .n = 11 }} }}; "
            f"var r: usize = 0; const slice: []S = &local; const many: [*]S = &local; _ = .{{ t, &r, slice, many }}; "
            f"{body} return t.end(r +% sum(&local)); }}")
        calls.append(f'show({i}, "run", t{i}()); show({i}, "comptime", comptime t{i}());')
    return Program(ORDER, items, calls)


FLOW = """\
const Fault = error{ Zero, One };
const Trace = struct {
    s: [160]u8 = @splat(0),
    n: usize = 0,
    seed: u32,
    fn at(t: *Trace, k: u8) void { if (t.n < t.s.len) { t.s[t.n] = k; t.n += 1; } }
    fn flip(t: *Trace, k: u8) bool { t.at(k); t.seed = t.seed *% 69069 +% 1; return t.seed >> 16 & 1 == 1; }
    fn num(t: *Trace, k: u8) usize { return if (t.flip(k)) 1 else 2; }
    fn opt(t: *Trace, k: u8) ?usize { return if (t.flip(k)) null else 3; }
    fn err(t: *Trace, k: u8) Fault!usize { return if (!t.flip(k)) 4 else if (t.flip(k)) error.Zero else error.One; }
};
fn run(comptime f: fn (*Trace) Fault!usize, seed: u32) struct { Trace, Fault!usize } {
    @setEvalBranchQuota(100000);
    var t: Trace = .{ .seed = seed };
    const r = f(&t);
    return .{ t, r };
}
fn show(id: u32, when: [:0]const u8, x: struct { Trace, Fault!usize }) void {
    const marks = x[0].s[0..x[0].n];
    if (x[1]) |r| print(.{ id, when, marks, r }) else |e| print(.{ id, when, marks, @as([:0]const u8, @errorName(e)) });
}"""


@dataclasses.dataclass
class Target:
    """What a jump can leave: a labeled block, a loop, or a labeled switch."""
    label: str
    kind: str
    takes: bool     # whether a `break` has an operand
    used: bool = False


class Flow:
    """Jumps out of nested blocks, loops, and switches, with deferred expressions on the way."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.marks, self.targets, self.deferred = rnd, 0, [], False

    def pick(self, *weighted: tuple[int, Callable[[], str]]) -> str:
        return self.rnd.choices([f for _, f in weighted], [n for n, _ in weighted])[0]()

    def mark(self) -> int:
        self.marks += 1
        return self.marks

    def flip(self) -> str:
        return f"t.flip({self.mark()})"

    def jump(self, otherwise: Callable[[], str] | None = None) -> str:
        """An expression that yields no value, or `otherwise`, by default a mark, where none is
        valid. One in ten in a deferred expression leaves that, which is an error."""
        inside = self.deferred and self.rnd.randrange(10) > 0
        after = len(self.targets) - self.targets[::-1].index(None) if inside else 0
        targets = [x for x in self.targets[after:] if x]
        ways: list[tuple[Target | None, str]] = []
        for x in targets:
            ways.append((x, f"break :{x.label}{f' {self.value(0)}' if x.takes else ''}"))
            ways += [(x, f"continue :{x.label}")] if x.kind == "loop" else []
        if loops := [x for x in targets if x.kind == "loop"]:
            ways += [(None, f"break{f' {self.value(0)}' if loops[-1].takes else ''}"), (None, "continue")]
        if not inside:
            ways += [(None, f"return {self.value(0)}"), (None, f"return error.{self.rnd.choice(['Zero', 'One'])}")]
        if not ways:
            return otherwise() if otherwise else f"t.at({self.mark()})"
        target, text = self.rnd.choice(ways)
        if target:
            target.used = True
        return text

    def body(self, depth: int, target: Target | None = None) -> str:
        """The statements of a block; a label that they do not use gets a use."""
        self.targets += [target] if target else []
        out = [self.statement(depth - 1) for _ in range(self.rnd.randrange(1, 4))]
        if target:
            if not target.used and target.kind != "switch":
                out.append(f"if ({self.flip()}) break :{target.label}{f' {self.value(0)}' if target.takes else ''};")
            self.targets.pop()
        return " ".join(out)

    def ending(self) -> str:
        """Nothing or a jump, and rarely a statement that nothing reaches."""
        if self.rnd.randrange(4):
            return ""
        return f" {self.jump()};" + (f" t.at({self.mark()});" if self.rnd.randrange(12) == 0 else "")

    def deferral(self, depth: int) -> str:
        word = self.rnd.choice(["defer", "defer", "errdefer"])
        held, self.deferred, self.targets = (self.deferred, self.targets), True, [*self.targets, None]
        what = self.pick((3, lambda: f"t.at({self.mark()});"), (2, lambda: f"{{ {self.body(depth)} }}"),
                         (1, lambda: f"_ = t.err({self.mark()}) catch {self.jump(lambda: self.value(0))};"))
        self.deferred, self.targets = held
        return f"{word} {what}"

    def loop(self, depth: int, takes: bool) -> str:
        x = Target(f"l{self.mark()}", "loop", takes)
        head = self.rnd.choice([f"{x.label}: for (0..{self.rnd.randrange(1, 4)}) |_|", f"{x.label}: while ({self.flip()})"])
        text = f"{head} {{ {self.body(depth, x)} }}"
        if takes:
            return f"({text} else {self.value(depth - 1)})"
        return text + (f" else {{ {self.body(depth - 1)} }}" if self.rnd.randrange(3) == 0 else "")

    def value(self, depth: int) -> str:
        if depth <= 0:
            return f"t.num({self.mark()})"
        less = depth - 1

        def block() -> str:
            x = Target(f"l{self.mark()}", "block", True)
            return f"({x.label}: {{ {self.body(less, x)} break :{x.label} {self.value(less)}; }})"

        return self.pick(
            (2, lambda: self.value(0)), (3, block), (2, lambda: self.loop(less, True)),
            (2, lambda: f"(t.opt({self.mark()}) orelse {self.value(less)})"),
            (2, lambda: f"(t.err({self.mark()}) catch {self.value(less)})"),
            (2, lambda: f"(t.opt({self.mark()}) orelse {self.jump(lambda: self.value(0))})"),
            (1, lambda: f"(t.err({self.mark()}) catch |e| switch (e) {{ "
                        f"error.Zero => {self.jump(lambda: self.value(0))}, error.One => {self.value(less)} }})"),
            (0 if self.deferred and self.rnd.randrange(10) else 2, lambda: f"(try t.err({self.mark()}))"),
            (1, lambda: f"(if ({self.flip()}) {self.value(less)} else {self.value(less)})"))

    def statement(self, depth: int) -> str:
        if depth <= 0:
            return self.pick((2, lambda: f"t.at({self.mark()});"), (2, lambda: f"if ({self.flip()}) {self.jump()};"),
                             (1, lambda: f"defer t.at({self.mark()});"))

        def block() -> str:
            x = Target(f"l{self.mark()}", "block", False)
            return f"{x.label}: {{ {self.body(depth, x)}{self.ending()} }}"

        def switch() -> str:
            x = Target(f"l{self.mark()}", "switch", False, True)
            return (f"{x.label}: switch (t.num({self.mark()})) {{ 1 => {{ {self.body(depth, x)} continue :{x.label} 2; }}, "
                    f"else => {{ {self.body(depth, x)} }} }}")

        return self.pick(
            (2, lambda: self.statement(0)), (3, lambda: self.deferral(depth - 1)), (3, block), (1, switch),
            (3, lambda: self.loop(depth, False)), (4, lambda: f"r = r *% 3 +% {self.value(depth - 1)};"),
            (1, lambda: f"if ({self.flip()}) {{ {self.body(depth)}{self.ending()} }} else {{ {self.body(depth)} }}"))


@topic("flow")
def flow(rnd: random.Random) -> Program:
    """Nested blocks, loops, and switches with jumps out of them, and the deferred expressions
    that run on the way. Jumps out of a deferred expression and code after a jump are errors."""
    items, calls = [], []
    while len(items) < 24:
        g = Flow(rnd)
        body = " ".join(g.statement(rnd.randrange(1, 4)) for _ in range(rnd.randrange(2, 5)))
        if g.marks > 150:
            continue
        i = len(items)
        items.append(f"fn t{i}(t: *Trace) Fault!usize {{ var r: usize = 0; _ = &r; {body} return r; }}")
        # At comptime, Zig 0.17.1 takes a store in a prong of `catch |e| switch (e)` for one under a
        # run-time condition, and rejects it.
        when = {"run": ""} | ({} if "catch |e| switch" in body else {"comptime": "comptime "})
        calls.append(" ".join(f'show({i}, "{w}", {k}run(t{i}, {seed}));'
                              for seed in (rnd.randrange(1 << 20) for _ in range(3)) for w, k in when.items()))
    return Program(FLOW, items, calls)


class Variables:
    """Statements that store to comptime variables of a function that also runs at run time."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.count, self.level = rnd, 0, 0
        self.held = [("v0", 0)]         # the comptime variables with the level of each
        self.loops: list[bool] = []     # whether each loop around is `inline`

    def pick(self, *weighted: tuple[int, Callable[[], str]]) -> str:
        return self.rnd.choices([f for _, f in weighted], [n for n, _ in weighted])[0]()

    def new(self) -> int:
        self.count += 1
        return self.count

    def flip(self) -> str:
        return f"t.flip({self.new()})"

    def known(self) -> str:
        v = self.rnd.choice(self.held)[0]
        k = self.rnd.randrange(1, 9)
        return self.rnd.choice([v, f"{v} +% {k}", f"{v} *% {k}", f"{v} % {k}", f"(if ({v} % 2 == 0) {k} else {v})", str(k)])

    def value(self) -> str:
        """A known value, and rarely one of the run time."""
        return self.known() if self.rnd.randrange(30) else f"t.num({self.new()})"

    def target(self) -> str:
        """Most often a variable that is declared under the same run-time conditions."""
        here = [v for v, level in self.held if level == self.level]
        return self.rnd.choice(here if here and self.rnd.randrange(12) else [v for v, _ in self.held])

    def declared(self) -> str:
        v = f"v{self.new()}"
        text = f"comptime var {v}: usize = {self.known()}; {v} +%= {self.rnd.randrange(9)};"
        self.held.append((v, self.level))
        return text

    def store(self) -> str:
        v = self.target()
        return self.pick(
            (6, lambda: f"{v} {self.rnd.choice(['=', '+%=', '*%=', '^='])} {self.value()};"),
            (1, lambda: f"comptime {{ {v} +%= {self.known()}; }}"),
            (1, lambda: f"{{ const p = &{v}; p.* {self.rnd.choice(['=', '+%='])} {self.value()}; }}"),
            (1, lambda: f"{v}, {self.target()} = .{{ {self.value()}, {self.value()} }};"),
            (1, lambda: f"bump(&{v});"))

    def bytes(self) -> str:
        """An array of bytes with stores to one, several, the sentinel, and of undefined ones."""
        s, i, k, c = f"s{self.new()}", self.rnd.randrange(3), self.rnd.randrange(3), self.rnd.randrange(65, 91)
        j = i + self.rnd.randrange(1, 3)
        stores = [f"{s}[{i}] = @truncate({self.known()});", f"{s}[{i}] = undefined; {s}[{i}] = {c};",
                  f"{s}[{i}..{j}].* = {s}[{k}..{k + j - i}].*;", f"@memset({s}[{i}..{j}], {c});", f"{s}[{s}.len] = 0;",
                  f"comptime {{ var c: [2]u8 = undefined; c[{k % 2}] = {c}; {s}[{i}..{i + 2}].* = c; {s}[{i + 1 - k % 2}] = {c + 1}; }}"]
        text = " ".join(self.rnd.choice(stores) for _ in range(self.rnd.randrange(1, 4)))
        return f'comptime var {s}: [5:0]u8 = "abcde".*; {text} inline for ({s}) |b| {{ r = r *% 31 +% b; }}'

    def body(self, depth: int, at_run_time: bool, loop: bool | None = None) -> str:
        """The statements of a block; `loop` says whether it is one of an `inline` loop."""
        count, self.level = len(self.held), self.level + at_run_time
        self.loops += [] if loop is None else [loop]
        some = [self.declared()] if at_run_time and self.rnd.randrange(3) else []
        some += [self.statement(depth - 1) for _ in range(self.rnd.randrange(1, 4))]
        self.level -= at_run_time
        if loop is not None:
            self.loops.pop()
        del self.held[count:]
        return " ".join(some)

    def block(self, depth: int, value: str) -> str:
        """A labeled block with a value on the right side of an operator."""
        label = f"l{self.new()}"
        return f"{label}: {{ {self.body(depth, True)} break :{label} {value}; }}"

    def statement(self, depth: int) -> str:
        if depth <= 0:
            jumps = [(1, lambda: f"if ({self.condition()}) {self.rnd.choice(['break', 'break', 'continue'])};")] if self.loops else []
            return self.pick((5, self.store), (4, lambda: f"r = r *% 31 +% {self.known()};"), *jumps,
                             (1, lambda: f"if ({self.flip()}) return {self.known()};"))

        def left() -> str:
            label = f"l{self.new()}"
            before, after = self.body(depth, False), self.body(depth, False)
            return f"{label}: {{ {before} if ({self.condition()}) break :{label}; {after} }}"

        def counted() -> str:
            i = f"n{self.new()}"
            return f"comptime var {i}: usize = 0; inline while ({i} < 3) : ({i} += 1) {{ {self.body(depth, False, True)} }}"

        return self.pick(
            (3, lambda: self.statement(0)), (3, self.declared), (1, self.bytes), (2, left), (1, counted),
            (3, lambda: f"if ({self.flip()}) {{ {self.body(depth, True)} }} else {{ {self.body(depth, True)} }}"),
            (2, lambda: f"if ({self.known()} % 2 == 0) {{ {self.body(depth, False)} }} else {{ {self.body(depth, False)} }}"),
            (2, lambda: f"while ({self.flip()}) {{ {self.body(depth, True, False)} }}"),
            (1, lambda: f"for (0..2) |_| {{ {self.body(depth, True, False)} }}"),
            (2, lambda: f"inline for (0..3) |k{self.new()}| {{ r +%= k{self.count}; {self.body(depth, False, True)} }}"),
            (1, lambda: f"switch (t.num({self.new()})) {{ 1 => {{ {self.body(depth, True)} }}, else => {{ {self.body(depth, True)} }} }}"),
            (1, lambda: f"switch ({self.known()} % 3) {{ 1 => {{ {self.body(depth, False)} }}, else => {{ {self.body(depth, False)} }} }}"),
            (1, lambda: f"r +%= t.opt({self.new()}) orelse {self.block(depth, self.known())};"),
            (1, lambda: f"r +%= t.err({self.new()}) catch {self.block(depth, self.known())};"),
            (1, lambda: f"r +%= try t.err({self.new()});"),
            (1, lambda: f"if ({self.flip()} {self.rnd.choice(['and', 'or'])} {self.block(depth, 'true')}) t.at({self.new()});"),
            (1, lambda: f"defer {{ {self.store()} t.at(@truncate({self.known()})); }}"))

    def condition(self) -> str:
        return self.flip() if self.rnd.randrange(3) else f"{self.known()} % 3 == 0"


@topic("variables")
def variables(rnd: random.Random) -> Program:
    """Comptime variables of a function, with stores under conditions, in loops, and in blocks
    that jumps leave. A store that depends on the run time, or stores a value of it, is an error."""
    head = FLOW + "\ninline fn bump(p: *usize) void {\n    p.* +%= 5;\n}"
    items, calls = [], []
    while len(items) < 24:
        g = Variables(rnd)
        body = " ".join(g.statement(rnd.randrange(0, 3)) for _ in range(rnd.randrange(2, 7)))
        if g.count > 120:
            continue
        i = len(items)
        items.append(f"fn t{i}(t: *Trace) Fault!usize {{ var r = t.num(0); comptime var v0: usize = 1; "
                     f"r += v0; v0 += 1; {body} return r; }}")
        calls.append(" ".join(f'show({i}, "{w}", {k}run(t{i}, {seed}));' for seed in (rnd.randrange(1 << 20) for _ in range(3))
                              for w, k in (("run", ""), ("comptime", "comptime "))))
    return Program(head, items, calls)


COPIES = """\
var g: [8]u8 = "abcdefgh".*;
var numbers = [_]usize{ 0, 1, 2, 3, 4, 5, 6, 7, 8 };
fn at(i: usize) usize { return if (@inComptime()) i else numbers[i]; }
fn show(id: u32, when: [:0]const u8, s: [16]u8) void {
    print(.{ id, when, s });
}"""


class Copies:
    """`@memcpy`, `@memmove`, and `@memset` with operands of each kind, a few of which do not fit."""

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def rarely(self) -> bool:
        return self.rnd.randrange(16) == 0

    def end(self, name: str, start: int, count: int, const: bool) -> tuple[str, bool]:
        """`count` elements of the array `name` from `start` on, and whether the type has the length."""
        many = f"@as([*]{'const ' if const else ''}u8, &{name})"
        return self.rnd.choice([
            (f"{name}[{start}..{start + count}]", True), (f"{name}[{start}..][0..{count}]", True),
            (f"{name}[at({start})..at({start + count})]", True), (f"{name}[at({start})..][0..{count}]", True),
            (f"{many}[{start}..{start + count}]", True), (f"{many} + {start}", False), (f"@as([*c{many[6:]} + {start}", False)])

    def store(self) -> str:
        n, i = self.rnd.randrange(5), self.rnd.randrange(4)
        if self.rarely():
            return f"@memcpy(g[{i}..{i + 2}], g[{i + 1}..{i + 3}]);"
        dst = "c" if self.rarely() else self.rnd.choice("ab")
        to, has_length = self.end(dst, i, n, dst == "c")
        if self.rnd.randrange(4) == 0:
            return f"@memset({to}, {self.rnd.choice(['65', 'b[2]', 'undefined' if self.rarely() else '66'])});"
        move = self.rnd.randrange(3) == 0
        src = self.rnd.choice("abc")
        # Parts that overlap are an error at run time, and end the program.
        j = i + self.rnd.randrange(-i, 4 - i) if move or src != dst else (i + 4 if i + n <= 4 else max(0, i - n))
        n = n if move or src != dst or abs(i - j) >= n else 0
        to, has_length = self.end(dst, i, n, dst == "c")
        m = n + 1 if self.rarely() else n
        kind = self.rnd.randrange(8)
        if kind == 0 and has_length:
            source = f'"{"vwxyz"[:m]}"'
        elif kind == 1 and self.rarely():
            source = "&w"
        else:
            source, length = self.end(src, j, m, src == "c" or self.rnd.randrange(3) == 0)
            if not (length or has_length) and not self.rarely():
                source = f"{src}[{j}..{j + m}]"
        if m != n:
            # Only a length that is known to differ is an error of the compiler.
            to, source = f"{dst}[{i}..{i + n}]", f"{src}[{j}..{j + m}]"
        return f"@mem{'move' if move else 'cpy'}({to}, {source});"


@topic("copies")
def copies(rnd: random.Random) -> Program:
    """`@memcpy`, `@memmove`, and `@memset` of arrays, slices, and pointers with and without a
    length. Lengths and elements that do not fit, and stores to constants are errors."""
    items, calls = [], []
    for i in range(24):
        g = Copies(rnd)
        body = " ".join(g.store() for _ in range(rnd.randrange(1, 5)))
        items.append(f'fn t{i}() [16]u8 {{ var a: [8]u8 = "abcdefgh".*; var b: [8]u8 = "ABCDEFGH".*; const c: [8]u8 = "12345678".*; '
                     f"const w = [_]u16{{ 1, 2, 3, 4 }}; _ = .{{ &a, &b, &c, &w }}; {body} return a ++ b; }}")
        calls.append(f'show({i}, "run", t{i}()); show({i}, "comptime", comptime t{i}());')
    return Program(COPIES, items, calls)


PEERS = """\
const Bad = error{ Gone, Other };
const Worse = error{ Other, Third };
const En = enum { a, b };
const Un = union(En) { a: u8, b: u16 };
const S = struct { n: u8 = 1 };
fn show(id: u32, when: [:0]const u8, name: [:0]const u8) void {
    print(.{ id, when, name });
}
var yes = true;"""


class Peers:
    """Values of types that Zig joins, with their value known or not."""

    INTEGERS = [
        "u8", "i8", "u16", "i16", "u24", "u25", "i32", "u32", "u64", "i64", "usize", "u53", "i54", "u1",
        "c_char", "c_short", "c_int", "c_uint", "c_long", "c_ulong", "c_longlong",
    ]
    FLOATS = ["f16", "f32", "f64", "f80", "f128", "c_longdouble"]

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def variable(self, ty: str, value: str) -> str:
        """A value that is not known at comptime."""
        return f"(run: {{ var v: {ty} = {value}; _ = &v; break :run v; }})"

    def number(self) -> str:
        ty = self.rnd.choice(self.INTEGERS * 2 + self.FLOATS)
        value = "1" if ty == "u1" else str(self.rnd.randrange(1, 100))
        return self.rnd.choice([f"@as({ty}, {value})", self.variable(ty, value), self.variable(ty, value), value, f"{value}.5"])

    def pointer(self) -> str:
        n, ty = self.rnd.randrange(3), self.rnd.choice(["u8", "u8", "u16", "S"])
        value = "S{}" if ty == "S" else "7"
        elements = ", ".join([value.replace("S{}", ".{}")] * n)
        const, sentinel = self.rnd.choice(["const ", ""]), self.rnd.choice(["", "", ":0"]) if ty != "S" else ""
        array = f"[{n}{sentinel}]{ty}{{ {elements} }}" if n else f"[0{sentinel}]{ty}{{}}"
        slice_ = f"@as([{sentinel}]const {ty}, &{array})"
        return self.rnd.choice([
            f"&{array}", self.variable(f"*const [{n}{sentinel}]{ty}", f"&{array}"), slice_,
            self.variable(f"[{sentinel}]const {ty}", f"&{array}"), f'"{"ab"[:n]}"',
            f"@as([*{sentinel}]const {ty}, &{array})", f"@as([*c]const {ty}, &{array})",
            f"@as(*{const}{ty}, @ptrFromInt(64))", f"@as(*align(1) {const}{ty}, @ptrFromInt(64))",
            "&.{}", f"&.{{ {elements} }}", "@as(*allowzero u8, @ptrFromInt(8))"])

    def other(self) -> str:
        return self.rnd.choice([
            "null", "undefined", "error.Gone", "error.Third", "@as(Bad, error.Gone)", "@as(Worse, error.Other)",
            ".a", ".b", "En.a", "Un{ .a = 1 }", "true", "S{}", "{}", "u8", ".{}", ".{ 1, 2 }", ".{ @as(u8, 1), 2 }",
            self.variable("struct { u8, i16 }", ".{ 1, 2 }"), "@as([2]u8, .{ 1, 2 })", "@as([2]u16, .{ 1, 2 })",
            "@as(@Vector(2, u8), .{ 1, 2 })", self.variable("@Vector(2, u16)", ".{ 1, 2 }"), "@as([2:0]u8, .{ 1, 2 })"])

    def value(self, depth: int = 2) -> str:
        if depth and self.rnd.randrange(4) == 0:
            inner = self.value(depth - 1)
            return self.rnd.choice([
                f"@as(?@TypeOf({inner}), {inner})", f"@as(Bad!@TypeOf({inner}), {inner})",
                f"@as(?@TypeOf({inner}), null)", f"@as(Worse!@TypeOf({inner}), error.Other)"])
        return self.rnd.choice([self.number, self.number, self.pointer, self.other])()

    def group(self) -> list[str]:
        """Peers that often join: mostly of one kind."""
        kind = self.rnd.choice([self.number, self.number, self.pointer, self.pointer, self.value])
        peers = [kind() for _ in range(self.rnd.choice([2, 2, 2, 3, 3, 4]))]
        if self.rnd.randrange(3) == 0:
            peers[self.rnd.randrange(len(peers))] = self.value()
        return peers


@topic("peers")
def peers(rnd: random.Random) -> Program:
    """The type that `@TypeOf`, `if`, `switch`, `break`, and binary operators give to values of
    several types, some of which are known at comptime, and the conflicts between them."""
    items, calls = [], []
    for i in range(40):
        values = Peers(rnd).group()
        form = rnd.randrange(5)
        if form == 4 and len(values) == 2:
            merged = f"@TypeOf({values[0]} {rnd.choice(['+', '-', '*', '+%', '|', '&', '^', '<', '=='])} {values[1]})"
        elif form == 0 and len(values) == 2:
            merged = f"@TypeOf(if (yes) {values[0]} else {values[1]})"
        elif form == 1:
            prongs = ", ".join(f"{n} => {v}" for n, v in enumerate(values[:-1]))
            merged = f"@TypeOf(switch (@as(u8, @intFromBool(yes))) {{ {prongs}, else => {values[-1]} }})"
        else:
            merged = f"@TypeOf({', '.join(values)})"
        items.append(f"fn t{i}() [:0]const u8 {{ return @typeName({merged}); }}")
        calls.append(f'show({i}, "run", t{i}());')
    return Program(PEERS, items, calls)


CALLS = """\
fn zero() u32 { return 1; }
fn one(a: u32) u32 { return a +% 2; }
fn two(a: u32, b: u8) u32 { return a *% 3 +% b; }
fn typed(comptime T: type, a: T, b: anytype) u32 { return @as(u32, @intCast(a & 0xff)) +% @as(u32, b) *% 5; }
fn known(comptime a: u8, b: u32) u32 { return b << (a & 7); }
inline fn in_one(a: anytype) u32 { return @as(u32, a) +% 7; }
inline fn in_two(comptime a: u32, b: u32) u32 { return a -% b; }
const S = struct {
    n: u32 = 3,
    fn make(n: u32) S { return .{ .n = n }; }
    fn get(s: S) u32 { return s.n; }
    fn add(s: *const S, a: u32) u32 { return s.n +% a; }
    fn mixed(s: anytype, comptime a: u8, b: u32) u32 { return s.n *% a +% b; }
    inline fn times(s: S, a: u32) u32 { return s.n *% a; }
};
const Table = struct { call: *const fn (u32, u8) u32 = &two, s: S = .{} };
const table: Table = .{};
var moved: Table = .{};
const fixed: *const fn (u32) u32 = &one;
var held: *const fn (u32) u32 = &one;
var seed: u32 = 11;
fn show(id: u32, when: [:0]const u8, x: u32) void {
    print(.{ id, when, x });
}"""


class Calls:
    """Calls in the arguments of calls, some with an argument too many or too few."""

    # A function and its parameters: a number, a byte, a known number, a type, or the struct.
    FUNCTIONS = [("zero", ""), ("one", "n"), ("two", "nb"), ("typed", "tnn"), ("known", "kn"), ("in_one", "n"), ("in_two", "kn"),
                 ("S.get", "s"), ("S.add", "pn"), ("S.mixed", "skn"), ("S.mixed", "pkn"), ("S.times", "sn"), ("fixed", "n"),
                 ("table.call", "nb"), ("(&one)", "n"), ("held", "n"), ("moved.call", "nb")]
    MEMBERS = [("get", ""), ("add", "n"), ("mixed", "kn"), ("times", "n")]

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def number(self, depth: int) -> str:
        if depth <= 0 or self.rnd.randrange(4) == 0:
            return self.rnd.choice(["x", "x", "s.n", str(self.rnd.randrange(200))])
        return self.call(depth) if self.rnd.randrange(5) else f"({self.number(depth - 1)} +% {self.number(depth - 1)})"

    def struct(self, depth: int) -> str:
        return self.rnd.choice(["s", "p", "p.*", "table.s", "(S{})", f"S.make({self.number(depth - 1)})"])

    def given(self, params: str, depth: int) -> str:
        values = {"n": lambda: self.number(depth - 1), "b": lambda: self.rnd.choice(["7", f"@truncate({self.number(depth - 1)})"]),
                  "k": lambda: str(self.rnd.randrange(8)), "t": lambda: "u32", "s": lambda: "s", "p": lambda: self.rnd.choice(["p", "&s"])}
        given = [values[p]() for p in params]
        if self.rnd.randrange(25) == 0:
            at = self.rnd.randrange(len(given) + 1)
            given[at:at + self.rnd.randrange(2)] = self.rnd.choice([[], ["1"]])
        return ", ".join(given)

    def call(self, depth: int) -> str:
        if self.rnd.randrange(3) == 0:
            name, params = self.rnd.choice(self.MEMBERS)
            callee, given = f"{self.struct(depth)}.{name}", self.given(params, depth)
            # `@call` takes no method.
            return f"{callee}({given})" if self.rnd.randrange(60) else f"@call(.auto, {callee}, .{{{given}}})"
        name, params = self.rnd.choice(self.FUNCTIONS)
        if self.rnd.randrange(4):
            return f"{name}({self.given(params, depth)})"
        how = self.rnd.choice([".auto", ".auto", ".never_inline", ".always_inline"])
        return f"@call({how}, {name}, .{{{self.given(params, depth)}}})"


@topic("calls")
def calls(rnd: random.Random) -> Program:
    """Calls of functions, methods, and pointers to functions, and by `@call`, with known, generic,
    and other parameters, some with a wrong number of arguments."""
    items, calls = [], []
    for i in range(40):
        g = Calls(rnd)
        value = g.call(rnd.randrange(1, 4))
        items.append(f"fn t{i}(x: u32) u32 {{ const s: S = .{{ .n = x +% 4 }}; const p = &s; _ = .{{p}}; return {value}; }}")
        known = "" if re.search(r"\b(held|moved)\b", value) else f' show({i}, "comptime", comptime t{i}(5));'
        calls.append(f'show({i}, "run", t{i}(seed));{known}')
    return Program(CALLS, items, calls)


POINTERS = """\
const Bad = error{ Gone, Other };
const U = union(enum) { x: u8, y: u64 };
const P = packed struct { a: u3 = 1, b: u5 = 2, c: u16 = 3 };
const X = extern struct { a: u8 = 1, b: u32 align(1) = 2, c: u16 = 3 };
const C = struct {
    n: u8 = 1,
    m: u32 = 2,
    a: [3]u16 = .{ 1, 2, 3 },
    o: ?u32 = 4,
    r: Bad!u32 = 5,
    u: U = .{ .y = 6 },
    q: P = .{},
    x: X = .{},
};
var v: C align(16) = .{};
var w: C = .{};
const k: C = .{};
var ov: ?C align(32) = .{};
var rv: Bad!C align(32) = .{};
const ok: ?C align(32) = .{};
var list: [4]C align(16) = @splat(.{});
fn some() ?C { return .{}; }
fn made() Bad!C { return .{}; }
fn new() C { return .{}; }
fn show(id: u32, name: anyerror![:0]const u8) void {
    print(.{ id, @as([:0]const u8, "run"), name catch "error" });
}
var one: usize = 1;"""


class Pointers:
    """Places with the types of their values, and what takes their addresses."""

    PARTS = {"n": "u8", "m": "u32", "a": "[3]u16", "o": "?u32", "r": "Bad!u32", "u": "U", "q": "P", "x": "X"}

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def struct(self) -> str:
        """A place or a value of type `C`."""
        return self.rnd.choice([
            "v", "w", "k", "l", "lk", "c", "s[1]", "s[i]", "m[2]", "m[i]", "ck[1]", "p.*", "ap.*", "list[i]", "list[2]", "ov.?", "ok.?",
            "(ov orelse return error.Left)", "(rv catch return error.Left)", "(try rv)", "(some() orelse unreachable)",
            "(try made())", "new()", "(if (i == 1) v else w)", "(if (i == 1) v else k)", "(ov orelse w)", "(ov orelse k)",
            "(rv catch v)", "(ov orelse C{})", "(blk: { if (i == 1) break :blk list[1]; break :blk p.*; })"])

    def place(self) -> tuple[str, str]:
        c = self.struct()
        if self.rnd.randrange(4) == 0:
            return c, "C"
        part = self.rnd.choice(list(self.PARTS))
        expr, ty = f"{c}.{part}", self.PARTS[part]
        inner = {
            "[3]u16": [(f"{expr}[1]", "u16"), (f"{expr}[i]", "u16"), (expr, ty)],
            "?u32": [(f"{expr}.?", "u32"), (f"({expr} orelse unreachable)", "u32"), (expr, ty)],
            "Bad!u32": [(f"(try {expr})", "u32"), (f"({expr} catch unreachable)", "u32"), (expr, ty)],
            "U": [(f"{expr}.y", "u64"), (expr, ty)],
            "P": [(f"{expr}.a", "u3"), (f"{expr}.c", "u16"), (expr, ty)],
            "X": [(f"{expr}.b", "u32"), (f"{expr}.c", "u16"), (expr, ty)],
        }
        return self.rnd.choice(inner.get(ty, [(expr, ty)]))

    def captured(self) -> tuple[str, str]:
        """An expression of a pointer that a capture binds, and the code that returns its type."""
        c, name = self.struct(), "@typeName(@TypeOf(q))"
        optional = self.rnd.choice([f"{c}.o", "ov", "ok", "some()", "lo", "(if (i == 1) ov else lo)"])
        failing = self.rnd.choice([f"{c}.r", "rv", "made()", "lr"])
        return self.rnd.choice([
            (f"if ({optional}) |*q| q else unreachable", f"if ({optional}) |*q| return {name};"),
            (f"if ({failing}) |*q| q else |_| unreachable", f"if ({failing}) |*q| return {name} else |_| {{}}"),
            (f"while ({optional}) |*q| {{ break q; }} else unreachable", f"while ({optional}) |*q| return {name};"),
            (f"while ({failing}) |*q| {{ break q; }} else |_| unreachable", f"while ({failing}) |*q| return {name} else |_| {{}}"),
            (f"switch ({c}.u) {{ .x => unreachable, .y => |*q| q }}", f"switch ({c}.u) {{ .x => {{}}, .y => |*q| return {name} }}"),
            (f"for (&{c}.a) |*q| {{ break q; }} else unreachable", f"for (&{c}.a) |*q| return {name};"),
        ])


@topic("pointers")
def pointers(rnd: random.Random) -> Program:
    """The types of addresses, and of the pointers that captures bind, for places with alignments,
    constants, temporaries, and parts of them: as `@TypeOf` gives them and as code has them."""
    items, calls = [], []
    for i in range(40):
        g = Pointers(rnd)
        if rnd.randrange(3) == 0:
            operand, code = g.captured()
        else:
            operand = f"&{g.place()[0]}"
            code = f"const q = {operand}; return @typeName(@TypeOf(q));"
        body = f"return @typeName(@TypeOf({operand}));" if rnd.randrange(2) else f'{code} return "none";' if "const q" not in code else code
        items.append(
            f"fn t{i}(i: usize, c: C) anyerror![:0]const u8 {{ var l: C align(8) = .{{}}; const lk: C align(8) = .{{}}; var lo: ?C = .{{}}; "
            f"var lr: Bad!C = .{{}}; const s: []align(8) C = &list; const m: [*]const C = &list; const ck: [2]C = .{{ .{{}}, .{{}} }}; const p = &w; "
            f"const ap: *align(16) C = &v; _ = .{{ i, &l, &lk, &lo, &lr, s, m, &ck, p, ap }}; _ = &c; {body} }}")
        calls.append(f"show({i}, t{i}(one, .{{}}));")
    return Program(POINTERS, items, calls)


LAYOUTS = """\
const En = enum { a, b, c };
const Row = struct {
    v: [40]usize = @splat(0),
    n: usize = 0,
    fn add(r: *Row, x: usize) void { r.v[r.n] = x; r.n += 1; }
    fn of(r: *Row, comptime T: type) void {
        inline for (.{ T, ?T, anyerror!T, [2]T, struct { a: u8, b: T, c: u8 } }) |X| {
            r.add(@sizeOf(X));
            r.add(@alignOf(X));
        }
    }
};
fn apart(base: anytype, part: anytype) usize {
    return if (@inComptime()) 0 else @intFromPtr(part) - @intFromPtr(base);
}
fn show(id: u32, when: [:0]const u8, r: Row) void {
    print(.{ id, when, r.v[0..r.n] });
}"""


class Layouts:
    """Types of random fields."""

    INTEGERS = ["u8", "u16", "u32", "u64", "u128", "i7", "u24", "u40", "u65", "usize"]
    PLAIN = [*INTEGERS, "f16", "f32", "f64", "f80", "f128", "bool", "void", "*u8", "[]u8", "En", "anyerror"]
    EXTERN = [
        "u8", "u16", "u32", "u64", "f32", "f64", "bool", "*u8", "?*u8", "[3]u8", "[5]u16", "i128", "f16", "f128",
        "c_char", "c_long", "c_longdouble", "[2]c_longdouble", "enum(u16) { x }",
    ]

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def part(self, depth: int) -> str:
        """The type of a field."""
        if not depth or self.rnd.randrange(3):
            return self.rnd.choice(self.PLAIN)
        inner = self.part(depth - 1)
        scalar = self.rnd.choice(self.INTEGERS[:8])
        return self.rnd.choice([
            f"[{self.rnd.choice([0, 1, 3, 5, 9])}]{inner}", f"[3:0]{scalar}", f"?{inner}", f"anyerror!{inner}",
            f"@Vector({self.rnd.choice([2, 3, 4])}, {scalar})", self.type(depth - 1)[0], self.type(depth - 1)[0]])

    def type(self, depth: int = 2) -> tuple[str, int, bool]:
        """A type, the number of its fields f0, f1, ..., and whether it is a union."""
        n = self.rnd.randrange(1, 5)
        kind = self.rnd.choice(["struct"] * 3 + ["union(enum)"] * 3 + ["union(enum(u16))", "union(enum(u64))", "union",
                                "extern struct", "extern union", "packed struct"])
        if kind == "packed struct":
            fields = [f"f{i}: {self.rnd.choice(self.INTEGERS + ['bool', 'f32'])}" for i in range(n)]
        elif kind.startswith("extern"):
            fields = [f"f{i}: {self.rnd.choice(self.EXTERN)}{self.aligned()}" for i in range(n)]
        elif kind == "struct" and self.rnd.randrange(8) == 0:
            fields = [f"f{i}: [0]{self.part(depth)}{self.aligned()}" for i in range(n)]
        else:
            fields = [f"f{i}: {self.part(depth)}{self.aligned()}" for i in range(n)]
        return f"{kind} {{ {', '.join(fields)} }}", n, "union" in kind

    def aligned(self) -> str:
        return f" align({self.rnd.choice([1, 2, 4, 8, 16, 32])})" if self.rnd.randrange(8) == 0 else ""


@topic("layouts")
def layouts(rnd: random.Random) -> Program:
    """Sizes, alignments, and offsets of structs and unions, alone and in an optional, an error
    union, an array, and a struct."""
    items, calls = [], []
    for i in range(30):
        text, n, is_union = Layouts(rnd).type()
        body = [f"fn t{i}() Row {{ const T = {text}; var r: Row = .{{}}; r.of(T); var v: T = undefined; _ = &v;"]
        for k in range(n):
            if is_union:
                body.append(f"v = .{{ .f{k} = undefined }}; r.add(apart(&v, &v.f{k}));")
            else:
                body.append(f'r.add(@bitOffsetOf(T, "f{k}"));')
        items.append(" ".join([*body, "return r; }"]))
        calls.append(f'show({i}, "run", t{i}()); show({i}, "comptime", comptime t{i}());')
    return Program(LAYOUTS, items, calls)


UNALIGNED = """\
const Bad = error{ Gone, Other };
const In = struct {
    x: u32,
    y: u64,
    z: u16,
    fn sum(s: In) u64 { return s.x + s.y + s.z; }
    fn look(s: *align(1) const In) u64 { return s.y; }
    fn next(s: *align(1) In) void { s.y +%= 1; s.x = s.z; }
};
const Out = extern struct { a: u8, b: u32 align(1), c: [3]u16 align(1), d: u64 };
const Few = enum(u32) { one = 1, two = 70000, _ };
const Un = union(enum) { n: u64, v: [5]u16, s: In, z };
const Raw = extern union { n: u64, v: [3]u16, f: f32 };
const Pack = packed struct { a: u5, b: u27, c: i64, d: bool };
const Half = packed struct(u16) { a: u7, b: i9 };
const V3 = @Vector(3, u32);
const V4 = @Vector(4, f32);
const V9 = @Vector(9, bool);
const one: In = .{ .x = 1, .y = 2, .z = 3 };
var at: usize = 1;
const Sum = struct {
    v: u64 = 1,
    fn word(s: *Sum, x: u64) void { s.v = (s.v ^ x) *% 0x100000001b3; }
    fn add(s: *Sum, v: anytype) void {
        const T = @TypeOf(v);
        switch (@typeInfo(T)) {
            .int => |i| {
                var x: @Int(.unsigned, i.bits) = @bitCast(v);
                while (i.bits > 64) {
                    s.word(@truncate(x));
                    x >>= 64;
                    if (x == 0) return;
                }
                s.word(@truncate(x));
            },
            .comptime_int => s.word(v),
            .float => |f| s.add(@as(@Int(.unsigned, f.bits), @bitCast(v))),
            .bool => s.word(@intFromBool(v)),
            .@"enum" => s.add(@intFromEnum(v)),
            .error_set => s.word(if (v == error.Gone) 1 else 2),
            .optional => if (v) |x| s.add(x) else s.word(77),
            .error_union => if (v) |x| s.add(x) else |e| s.add(@as(Bad, e)),
            .array => for (v) |x| s.add(x),
            .vector => |i| inline for (0..i.len) |k| s.add(v[k]),
            .@"struct" => |i| inline for (i.field_names) |name| s.add(@field(v, name)),
            .@"union" => |i| if (i.tag_type == null) s.add(v.v) else switch (v) { inline else => |x| s.add(x) },
            .pointer => |p| if (p.size == .slice) { s.word(v.len); for (v) |x| s.add(x); } else s.add(v.*),
            .void => s.word(3),
            else => unreachable,
        }
    }
};
fn swap(comptime T: type, a: *align(1) T, b: *align(1) T) void { const t = a.*; a.* = b.*; b.* = t; }
fn pass(comptime T: type, v: T) T { return v; }"""
# The types of the places: two values, and below statements for a place `@` of the type.
UNALIGNED_TYPES = """\
u16 | 258 | 7
  @ ^= 5; h.add(@ +% 1);
  h.add(@byteSwap(@)); h.add(@as([2]u8, @bitCast(@)));
u24 | 70000 | 9
  @ +%= 1 << 20; h.add(@);
  h.add(@popCount(@)); h.add(@as(u8, @truncate(@)));
i32 | 5 | -70000
  @ = @ *% 3; h.add(-%@);
  switch (@) { 5 => h.add(1), 6...99 => h.add(2), else => h.add(3) }
  h.add(@ < 9); h.add(@ == 5 and @ != 6);
  h.add(@as(f32, @floatFromInt(@))); h.add(@abs(@));
  const r = @addWithOverflow(@, 1 << 30); h.add(r[0]); h.add(r[1]);
u64 | 1 << 40 | 3
  @ <<= 2; @ += 1; h.add(~@);
  h.add(@max(@, 9)); @ = @min(@, 99);
  h.add(([3]u8{ 1, 2, 3 })[@as(usize, @intCast(@ % 3))]);
  for (0..@ % 4) |x| h.add(x);
i128 | -5 | 1 << 100
  @ -%= 1; @ = @ *% 3; h.add(@);
  h.add(@ < 0); h.add(@as(i16, @truncate(@)));
  h.add(@divTrunc(@, 7)); h.add(@ >> 9);
  const r = @mulWithOverflow(@, @); h.add(r[0]); h.add(r[1]);
u200 | 1 << 150 | 77
  @ +%= 1; h.add(@ ^ 5);
  h.add(@clz(@)); h.add(@as(u64, @truncate(@ >> 90)));
  switch (@) { 77 => h.add(1), else => h.add(2) }
f16 | 1.5 | -0.25
  @ *= 3; h.add(-@); h.add(@ < 0);
  h.add(@as(f64, @floatCast(@)));
f32 | 1.5 | -0.25
  @ *= 3; h.add(-@); h.add(@ < 0);
  h.add(@as(i32, @trunc(@ * 100))); h.add(@abs(@));
f64 | 2.5 | 1e10
  @ /= 4; @ = -@; h.add(@ >= 2.5);
  h.add(@as(u128, @trunc(@abs(@)))); h.add(@max(@, 3));
f80 | 2.5 | -1e10
  @ += 4; @ = -@; h.add(@);
  h.add(@as(f32, @floatCast(@))); h.add(@ < 3);
f128 | 2.5 | -1e10
  @ *= 4; @ = -@; h.add(@);
  h.add(@as(f64, @floatCast(@))); h.add(@max(@, 3)); h.add(@abs(@));
bool | true | false
  @ = !@; h.add(@);
  if (@) h.add(5);
Few | .one | .two
  h.add(@intFromEnum(@)); h.add(@ == .two);
  switch (@) { .one => h.add(1), .two => h.add(2), _ => h.add(3) }
Bad | error.Gone | error.Other
  h.add(@ == error.Other); @ = error.Gone;
  switch (@) { error.Gone => h.add(1), error.Other => h.add(2) }
[5]u32 | .{ 1, 2, 3, 4, 5 } | @splat(9)
  h.add(@[k]); @[k] = 70; @[k] ^= 3; @[1] = @[k];
  for (@) |x| h.add(x);
  for (&@) |*x| x.* +%= 1;
  @ = .{ @[4], @[3], @[2], @[1], @[0] };
  @memset(@[0..2], 8); @memcpy(@[0..k], @[3..][0..k]);
  const s = @[k..]; h.add(s.len); h.add(s[0]); s[0] = 1; h.add(s);
  h.add(@[1..3].*); h.add(@[k..][0..2].*);
  const a, const b, _, _, _ = @; h.add(b); h.add(a);
[9]u64 | @splat(4) | .{ 1, 2, 3, 4, 5, 6, 7, 8, 9 }
  h.add(@[8]); @[k] = 1; const t = @; h.add(t);
  @memmove(@[1..5], @[0..4]);
[3][2]u16 | @splat(.{ 1, 2 }) | .{ .{ 1, 2 }, .{ 3, 4 }, .{ 5, 6 } }
  h.add(@[k][1]); @[1] = @[k]; @[2][k] = 9;
[3:0]u16 | .{ 1, 2, 3 } | .{ 4, 5, 6 }
  h.add(@[3]); const s: [:0]align(1) const u16 = &@; h.add(s[k]);
struct { u8, u64, u16 } | .{ 1, 2, 3 } | .{ 4, 5, 6 }
  h.add(@[1]); @[1] ^= 7;
  const a, const b, const c = @; h.add(b); h.add(a); h.add(c);
In | one | .{ .x = 4, .y = 5, .z = 6 }
  h.add(@.y); @.x ^= 1; h.add(@.sum());
  h.add(In.look(&@)); In.next(&@); h.add(@);
  @ = .{ .x = 9, .y = @.y, .z = @.z };
  @.z = @truncate(@.x); const y = &@.y; y.* += 1; h.add(y.*);
Out | .{ .a = 1, .b = 2, .c = .{ 3, 4, 5 }, .d = 6 } | .{ .a = 7, .b = 1 << 30, .c = @splat(8), .d = 1 << 40 }
  h.add(@.b); @.c[k] = 9; h.add(@.c); @.d +%= @.b;
  @.b = @truncate(@.d); const c = @; h.add(c);
Un | .{ .v = .{ 1, 2, 3, 4, 5 } } | .{ .s = one }
  switch (@) { .n => |x| h.add(x), .v => |x| h.add(x[k]), .s => |x| h.add(x.y), .z => h.add(1) }
  switch (@) { .n => |*x| x.* +%= 1, .v => |*x| x[k] = 9, .s => |*x| x.y = 5, .z => {} }
  h.add(@ == .v); @ = .{ .n = 1 << 40 }; h.add(@.n); @.n += 1;
  @ = .z; h.add(@tagName(@).len);
Raw | .{ .n = (1 << 40) + 5 } | .{ .v = .{ 1, 2, 3 } }
  h.add(@.v[k]); @.v[1] = 7; h.add(@.v);
  @.f = -1.5; h.add(@.f);
Pack | .{ .a = 1, .b = 2, .c = -3, .d = true } | .{ .a = 31, .b = 1 << 26, .c = 1 << 40, .d = false }
  h.add(@.c); @.b +%= 1 << 25; @.c = -9; @.a = 3;
  const q = &@.c; q.* -= 5; h.add(q.*); h.add(@ == @);
  h.add(@as(u97, @bitCast(@))); if (@.d) h.add(1);
Half | .{ .a = 1, .b = -2 } | .{ .a = 99, .b = 200 }
  h.add(@.b); @.a +%= 100; const q = &@.b; q.* = -7; h.add(q.*);
  switch (@) { Half{ .a = 1, .b = -2 } => h.add(1), else => h.add(2) }
[2]Pack | @splat(.{ .a = 1, .b = 2, .c = -3, .d = true }) | @splat(.{ .a = 9, .b = 8, .c = 7, .d = false })
  h.add(@[k].c); @[k].b = 5; h.add(@[1]);
?u64 | 5 | null
  if (@) |x| h.add(x);
  if (@) |*x| x.* += 1;
  h.add(@ orelse 9); h.add(@ == null); h.add(@ == 5); h.add(@ != @);
  while (@) |x| { h.add(x); @ = null; }
  if (@ != null) { @.? += 3; h.add(@.?); }
?[7]u16 | @splat(3) | null
  if (@) |x| h.add(x[k]); if (@) |*x| x[k] = 8;
  h.add(@ orelse @as([7]u16, @splat(7)));
?In | one | null
  if (@) |*x| { x.y += 1; h.add(x.sum()); } else @ = .{ .x = 7, .y = 8, .z = 9 };
  h.add(if (@) |x| x.y else 5);
?*const In | &one | null
  if (@) |p| h.add(p.y); h.add(@ == null); @ = &one;
Bad!u64 | 5 | error.Other
  if (@) |x| h.add(x) else |e| h.add(@as(Bad, e));
  h.add(@ catch 3); @ = error.Gone; h.add(@ catch |e| @as(u64, if (e == error.Gone) 4 else 5));
Bad!In | one | error.Gone
  if (@) |x| h.add(x.sum()) else |_| h.add(1);
  @ = .{ .x = 7, .y = 8, .z = 9 }; h.add(@);
[]const u16 | &.{ 1, 2, 3 } | &.{ 4, 5 }
  h.add(@.len); h.add(@[@.len - 1]); if (@.len > 1) @ = @[1..]; for (@) |x| h.add(x);
  h.add(@.ptr[0]); @.len = 1; h.add(@);
V3 | .{ 1, 2, 3 } | @splat(9)
  @ +%= @as(V3, @splat(1)); h.add(@[1]); @[2] = 8;
  h.add(@reduce(.Add, @)); h.add(@ *% @); h.add(@ == V3{ 2, 3, 4 });
  h.add(@shuffle(u32, @, undefined, @Vector(2, i32){ 2, 0 }));
V4 | .{ 1, 2, 3, 4 } | @splat(-1.5)
  @ *= @as(V4, @splat(0.5)); h.add(@ - V4{ 4, 3, 2, 1 }); h.add(@reduce(.Max, @));
  h.add(@select(f32, @ > V4{ 0, 5, 0, 5 }, @, V4{ 9, 9, 9, 9 }));
  h.add(@as(@Vector(4, i32), @trunc(@)));
V9 | @splat(true) | .{ true, false, true, false, true, false, true, false, true }
  h.add(@[8]); @[3] = !@[3]; h.add(@reduce(.Or, @));
[2]V3 | @splat(.{ 1, 2, 3 }) | @splat(@splat(7))
  @[k] +%= @[0]; h.add(@[1]); @[1][2] = 5;
[2]f80 | .{ 1.5, 2.5 } | @splat(-4)
  @[k] += @[0]; h.add(@[k]);
[2]Un | @splat(.{ .n = 5 }) | @splat(.z)
  switch (@[k]) { .n => |x| h.add(x), else => h.add(2) }
  @[k] = .{ .s = one }; h.add(@[k].s.y); @[0] = @[1];
"""


class Unaligned:
    """Places of random types with no alignment, and statements that use them."""

    def __init__(self, rnd: random.Random):
        self.rnd = rnd
        self.types: dict[str, tuple[list[str], list[str]]] = {}
        for line in UNALIGNED_TYPES.splitlines():
            if line.startswith("  "):
                self.types[name][1].append(line.strip())
            else:
                name, first, second = line.split(" | ")
                self.types[name] = [first, second], []

    def function(self, i: int) -> str:
        """A function with a few places, and their values at the end."""
        names = [self.rnd.choice(list(self.types)) for _ in range(self.rnd.randrange(1, 4))]
        fields, setup, places = ["lead: u8 = 1"], [], []
        for n, name in enumerate(names):
            values = self.types[name][0]
            value, other = self.rnd.sample(values, 2)
            aligned = f"align({self.rnd.choice([1, 1, 1, 2])})"
            fields.append(f"f{n}: {name} {aligned} = {value}")
            # What a pointer to bytes, an element of a slice, or a part of a struct in a struct names.
            kind, room = self.rnd.randrange(8), f"@ptrCast(bytes[{256 * n + self.rnd.randrange(8)}..])"
            if kind < 3:
                place = f"{self.rnd.choice(['o', 'l', 'g'])}.f{n}"
            elif kind == 3:
                setup.append(f"const p{n}: *align(1) {name} = {room}; p{n}.* = {value};")
                place = f"p{n}.*"
            elif kind == 4:
                setup.append(f"const s{n} = @as([*]align(1) {name}, {room})[0..2]; "
                             f"@memset(s{n}, {value}); s{n}[1] = {other};")
                place = f"s{n}[{self.rnd.choice(['0', '1', 'k'])}]"
            elif kind == 5:
                setup.append(f"const m{n}: [*]align(1) {name} = {room}; m{n}[k] = {value};")
                place = f"m{n}[k]"
            elif kind == 6:
                setup.append(f"var w{n}: struct {{ a: u8, n: struct {{ b: u8, f: {name} }} align(1) }} = "
                             f".{{ .a = 1, .n = .{{ .b = 2, .f = {value} }} }}; const q{n} = &w{n}; _ = .{{ q{n} }};")
                place = self.rnd.choice([f"w{n}.n.f", f"q{n}.n.f"])
            else:
                setup.append(f"const z{n}: *align(1) ?struct {{ b: u8, f: {name} }} = {room}; "
                             f"z{n}.* = .{{ .b = 2, .f = {value} }};")
                place = f"z{n}.*.?.f"
            places.append((name, place, other))
        body = [self.statement(*self.rnd.choice(places)) for _ in range(self.rnd.randrange(2, 7))]
        body += [f"h.add({place});" for _, place, _ in places]
        return (f"fn t{i}(k: usize) u64 {{ const S = struct {{ {', '.join(fields)}, var g: @This() = .{{}}; }}; const g = &S.g; "
                f"var l: S = .{{}}; const o = &l; var room: [1024]u8 align(32) = undefined; const bytes = room[1..]; "
                f"var h: Sum = .{{}}; _ = .{{ g, &l, o, bytes, k }}; {' '.join(setup)} {' '.join(body)} return h.v; }}")

    def statement(self, name: str, place: str, other: str) -> str:
        """A statement for the place of type `name`; `other` is a value of the type."""
        kind = self.rnd.randrange(8)
        if kind == 0:
            return f"{place} = {other};"
        if kind == 1:
            return f"{{ var t: {name} = {other}; swap({name}, &t, &{place}); h.add(t); }}"
        if kind == 2:
            return f"h.add(pass({name}, {place}));"
        if kind == 3:
            return f"{{ const t = [2]{name}{{ {place}, {other} }}; h.add(t[k ^ 1]); {place} = t[k]; }}"
        return "{ " + re.sub(r"@(?![A-Za-z_])", lambda _: place, self.rnd.choice(self.types[name][1])) + " }"


@topic("unaligned")
def unaligned(rnd: random.Random) -> Program:
    """Values of 40 types at addresses without their alignment: fields with `align(1)`, and what
    pointers and slices with `align(1)` point to, read, written, captured, passed, and compared."""
    items = [Unaligned(rnd).function(i) for i in range(40)]
    calls = [f'print(.{{ @as([:0]const u8, "{i} run"), t{i}(at) }});' for i in range(40)]
    return Program(UNALIGNED, items, calls)


ENDS = """\
const S = struct { a: u32 = 1, b: u32 = 2 };
const Row = struct {
    trace: u32 = 1, v: u32 = 0, s: S = .{}, arr: [4]u32 = .{ 1, 2, 3, 4 }, turns: u32 = 0, end: u32 = 0,
    fn note(r: *Row, n: u32) u32 { r.trace = r.trace *% 7 +% n; return n; }
    fn at(r: Row, end: u32) Row { var x = r; x.end = end; return x; }
    fn turn(r: *Row) bool { r.turns += 1; return r.turns < 3; }
    fn add(r: *Row, a: u32, b: u32) u32 { r.v +%= a; return b; }
};
fn one(a: u32) u32 { return a +% 1; }
fn two(a: u32, b: u32) u32 { return a +% 2 *% b; }
fn both(a: S, b: u32) S { return .{ .a = a.b, .b = b }; }
inline fn inl(a: u32, b: u32) u32 { return a ^ b; }
fn gen(a: anytype, comptime b: u32) u32 { return a +% b; }
fn fails(a: u32) error{Odd}!u32 { return if (a % 2 == 1) error.Odd else a; }
fn opt(a: u32) ?u32 { return if (a % 3 == 0) null else a; }
var held: *const fn (u32, u32) u32 = &two;
fn show(id: u32, name: [:0]const u8, r: Row) void {
    print(.{ id, name, r.trace, r.v, r.s.a, r.s.b, r.arr, r.turns, r.end });
}"""


class Ends:
    """Expressions with operands that do not complete: a `return`, a `break`, or a `continue`."""

    LEAVES = ["r.note(1)", "r.note(2)", "r.note(3)", "@as(u32, 4)", "r.v", "r.s.b"]
    FORMS = ["one(E)", "two(E, E)", "two(E, E)", "inl(E, E)", "gen(E, 3)", "held(E, E)", "r.add(E, E)", "Row.add(&r, E, E)",
             "@call(.auto, two, .{ E, E })", "(E +% E)", "(E ^ E)", "(E << 1)", "(~E)", "r.arr[E % 4]", "(S{ .a = E, .b = E }).b",
             "([2]u32{ E, E })[1]", "@as(S, .{ .b = E, .a = E }).a", "(&[2]u32{ E, E })[0]", "both(.{ .a = E, .b = E }, E).a", "(fails(E) catch E)",
             "(opt(E) orelse E)", "(if (E < E) E else E)", "(switch (E) { 1 => E, else => E })", "@addWithOverflow(E, E)[0]",
             "@as(u32, @min(E, E))", "@as(u32, @max(E, E, E))", "@as(u32, @popCount(E))", "@as(u32, @clz(E))", "@as(u32, @intFromBool(E < E))", "@as(u32, @truncate(@as(u64, E)))",
             "@reduce(.Xor, @as(@Vector(2, u32), .{ E, E }))", "@as(u32, @intCast(E))", "@divFloor(E, 3)", "@byteSwap(E)",
             "(blk: { break :blk E; })", "@as(u32, @bitCast(@as(i32, @bitCast(E))))"]
    STMTS = ["_ = E;", "_ = E;", "r.v = E;", "r.v +%= E;", "r.s = .{ .a = E, .b = E };", "r.s.a = E;", "r.arr[E % 4] = E;",
             "r.arr[E % 4] ^= E;", "r.s = both(r.s, E);", "const x: u32 = E; r.v = x;", "var x = [2]u32{ E, E }; r.v = x[0]; x[1] = E;",
             "if (E == E) { r.v = E; } else { r.s.b = E; }", "if (opt(E)) |x| { r.v = x; }", "if (fails(E)) |x| { r.v = x; } else |_| { r.v = E; }",
             "switch (E) { 0...2 => r.v = E, else => r.s.b = E }", "for (r.arr[0 .. E % 4]) |x| r.v +%= x +% E;",
             "defer r.v = r.v +% 1; _ = E;", "r.s, r.v = .{ .{ .a = E }, E };", "while (r.turn()) { _ = E; r.v +%= 1; }",
             "while (r.turn()) : (r.v = E) { r.s.a = E; }"]

    def __init__(self, rnd: random.Random):
        self.rnd, self.labels = rnd, 0

    def end(self, in_loop: bool) -> str:
        ends = [f"return r.at({self.rnd.randint(1, 9)})", "break :b", f"return r.at(one({self.rnd.randint(1, 9)}))"]
        return f"({self.rnd.choice(ends + ['continue', 'break'] * in_loop)})"

    def expr(self, depth: int, in_loop: bool) -> str:
        if depth == 0 or self.rnd.random() < 0.15:
            return self.end(in_loop) if self.rnd.random() < 0.18 else self.rnd.choice(self.LEAVES)
        return self.filled(self.rnd.choice(self.FORMS), depth - 1, in_loop)

    def filled(self, form: str, depth: int, in_loop: bool) -> str:
        self.labels += 1
        form = form.replace("blk", f"c{self.labels}")
        return re.sub(r"\bE\b", lambda _: self.expr(depth, in_loop), form)

    def stmt(self) -> str:
        form = self.rnd.choice(self.STMTS)
        return self.filled(form, self.rnd.randint(0, 2), form.startswith("while") and ":" not in form.split("{")[0])


@topic("ends")
def ends(rnd: random.Random) -> Program:
    """Operands that do not complete, in every form of expression and statement."""
    items, calls = [], []
    for i in range(60):
        stmts = " ".join(f"b: {{ {Ends(rnd).stmt()} }}" for _ in range(rnd.randint(1, 3)))
        items.append(f"fn t{i}() Row {{ var r: Row = .{{}}; {stmts} return r.at(90); }}")
        calls.append(f'show({i}, "run", t{i}());')
        if "held(" not in stmts:
            calls[-1] += f' show({i}, "comptime", comptime t{i}());'
    return Program(ENDS, items, calls)


ERASED = """\
var trace: u64 = 0;
var on = true;
fn mark(n: u64) void { trace = trace *% 31 +% n; }
fn run(n: u8) u8 { mark(n); return n; }
inline fn int(comptime n: u8) comptime_int { mark(n); return n; }
inline fn float(comptime n: u8) comptime_float { mark(n); return n; }
inline fn kind(comptime n: u8) type { mark(n); return if (n % 2 == 0) u8 else u16; }
inline fn none(comptime n: u8) @TypeOf(null) { mark(n); return null; }
inline fn word(comptime n: u8) @TypeOf(.a) { mark(n); return .a; }
inline fn nothing(comptime n: u8) void { mark(n); }
inline fn maybe(comptime n: u8) ?type { mark(n); return kind(n + 1); }
inline fn fault(comptime n: u8) error{Bad}!type { mark(n); return u8; }
inline fn pair(comptime n: u8) struct { type, u8 } { mark(n); return .{ kind(n + 1), n }; }
inline fn nested(comptime n: u8) comptime_int { mark(n); const x = int(n + 1); _ = kind(n + 2); return x + int(n + 3); }
inline fn late(comptime n: u8) comptime_int { defer mark(n); defer _ = kind(n + 1); return int(n + 2); }
inline fn loop(comptime n: u8) comptime_int { var i: u8 = 0; while (true) : (i += 1) { mark(n); if (i == 2) return n; } }
inline fn first(comptime n: u8) comptime_int { if (n % 2 == 0) return int(n); mark(n); return n; }
inline fn after(x: u8, comptime n: u8) comptime_int { mark(x); return n; }
const K = struct { comptime k: u8 = 5, v: u8 };
fn list(n: u8) [3]u8 { mark(n); return .{ n, 1, 2 }; }
fn part(n: u8) *const [2]u8 { mark(n); return "ab"; }
fn keyed(n: u8) K { mark(n); return .{ .v = n }; }
fn two(n: u8) struct { u8, u8 } { mark(n); return .{ n, 3 }; }
fn show(id: u32, state: u64) void { print(.{ id, state }); }"""


class Erased:
    """Statements with calls that leave marks and whose results are known without them: those that only comptime
    has, of inline functions, and lengths and comptime fields of what other functions return."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.marks, self.names = rnd, 0, 0

    def mark(self) -> int:
        self.marks += 1
        return self.marks * 4

    def name(self) -> str:
        self.names += 1
        return f"n{self.names}"

    def pick(self, *forms: tuple[int, Callable[[], str]]) -> str:
        return self.rnd.choices([f for _, f in forms], [w for w, _ in forms])[0]()

    def inside(self, value: Callable[[], str]) -> str:
        """`value` in an expression that passes it on."""
        label, text = self.name(), value()
        nosuspend = text if "nosuspend" in text else f"(nosuspend {text})"
        return self.pick((2, lambda: f"({text})"), (1, lambda: nosuspend),
                         (2, lambda: f"({label}: {{ {self.statement(0)} break :{label} {text}; }})"),
                         (1, lambda: f"({label}: {{ if (!on) return trace; break :{label} {text}; }})"),
                         (2, lambda: f"(if (on) {text} else return trace)"),
                         (1, lambda: f"(switch (on) {{ true => {text}, false => return trace }})"))

    def int(self, depth: int) -> str:
        call = lambda: f"{self.rnd.choice(['int', 'int', 'nested', 'late', 'loop', 'first'])}({self.mark() + self.rnd.randrange(2)})"  # noqa: E731
        less = lambda: self.int(depth - 1)  # noqa: E731
        if depth <= 0:
            return call()
        return self.pick((3, call), (1, lambda: str(self.rnd.randrange(9))), (1, lambda: f"after(run({self.mark()}), {self.mark()})"),
                         (2, lambda: f"({less()} {self.rnd.choice(['+', '-', '*'])} {less()})"), (1, lambda: f"-({less()})"),
                         (1, lambda: f"@as(comptime_int, {less()})"), (1, lambda: f"@{self.rnd.choice(['min', 'max'])}({less()}, {less()})"),
                         (2, lambda: self.inside(less)))

    def type(self, depth: int) -> str:
        call = lambda: f"kind({self.mark() + self.rnd.randrange(2)})"  # noqa: E731
        less = lambda: self.type(depth - 1)  # noqa: E731
        if depth <= 0:
            return call()
        return self.pick((3, call), (1, lambda: f"maybe({self.mark()}).?"), (1, lambda: f"pair({self.mark()})[0]"),
                         (1, lambda: f"(fault({self.mark()}) catch unreachable)"), (1, lambda: f"(maybe({self.mark()}) orelse u8)"),
                         (1, lambda: f"@as(type, {less()})"), (2, lambda: self.inside(less)))

    def known(self) -> str:
        """A number that the type of a call gives."""
        run = lambda: f"{self.rnd.choice(['list', 'part'])}({self.mark()})"  # noqa: E731
        return self.pick((3, lambda: f"{run()}.len"), (1, lambda: f"{run()}[0..{self.rnd.randrange(3)}].len"), (1, lambda: f"(&list({self.mark()})).len"),
                         (1, lambda: f"(list({self.mark()}) ++ part({self.mark()}).*).len"), (2, lambda: f"keyed({self.mark()}).k"),
                         (1, lambda: f"two({self.mark()}).len"), (1, lambda: f"(.{{ run({self.mark()}), {self.int(0)} }})[1]"),
                         (1, lambda: f"(.{{ .a = {self.int(0)}, .b = {self.type(0)}, .c = run({self.mark()}) }}).a"))

    def value(self, depth: int = 2) -> str:
        """A value of any of the types."""
        less = lambda: self.value(depth - 1)  # noqa: E731
        forms = [(3, lambda: self.int(depth)), (3, lambda: self.type(depth)), (2, self.known)]
        forms += [(1, lambda f=f: f"{f}({self.mark()})") for f in ("none", "word", "float", "pair", "maybe")]
        if depth > 0:
            forms += [(2, lambda: f".{{ {less()}, {less()} }}"), (1, lambda: f".{{ .a = {less()}, .b = {less()} }}"), (1, lambda: f"&{less()}"),
                      (1, lambda: f"[_]type{{ {self.type(0)}, {self.type(0)} }}"), (1, lambda: f".{{ {less()}, run({self.mark()}) }}")]
        return self.pick(*forms)

    def statement(self, depth: int = 2) -> str:
        v, s, name = (lambda: self.value(max(depth, 0))), (lambda: self.statement(depth - 1)), self.name()

        def type_of() -> str:
            text = v()  # badc rejects the type of `a ++ b` for run-time arrays of two lengths.
            return "" if "++" in text else f"_ = @TypeOf({text});"

        forms = [(9, lambda: f"_ = {v()};"), (2, lambda: f"const {name} = {v()}; _ = {name};"), (1, lambda: f"nothing({self.mark()});"),
                 (1, type_of), (1, lambda: f"mark(@intCast(@as(u64, @abs({self.int(0)}))));"),
                 (2, lambda: f"mark({self.known()});"),
                 (1, lambda: f"const {name}: u16 = {self.int(0)}; mark({name});"), (1, lambda: f"_ = nothing({self.mark()});")]
        if depth > 0:
            forms += [(1, lambda: f"for (0..2) |_| {{ {s()} }}"), (1, lambda: f"inline for (0..2) |_| {{ {s()} }}"),
                      (1, lambda: f"{{ defer {{ {s()} }} {s()} }}"), (1, lambda: f"{{ defer _ = {v()}; {s()} }}"),
                      (1, lambda: f"if (on) {{ {s()} }} else {{ {s()} }}"), (1, lambda: f"_ = if (on) {v()} else {v()};"),
                      (1, lambda: f"_ = switch (trace % 2) {{ 0 => {v()}, else => {v()} }};"),
                      (1, lambda: f"_ = {name}: {{ if (trace % 2 == 0) break :{name} {v()}; {s()} break :{name} {v()}; }};"),
                      (1, lambda: f"_ = for (0..2) |_| {{ {s()} }} else {v()};")]
        return self.pick(*forms)


@topic("erased")
def erased(rnd: random.Random) -> Program:
    """Calls whose results are known without them, as a type or the length of an array is, discarded and used
    in expressions, statements, loops, and `defer`. What a function does at run time has to remain."""
    items = []
    while len(items) < 30:
        g = Erased(rnd)
        body = " ".join(g.statement() for _ in range(rnd.randrange(1, 4)))
        if g.marks < 60:
            items.append(f"fn t{len(items)}() u64 {{ trace = 0; {body} return trace; }}")
    return Program(ERASED, items, [f"show({i}, t{i}());" for i in range(30)])


SAME = """\
const E = enum(u8) { a = 97, b, _ };
const S = struct { n: u8 = 3, b: [2]u8 = "ab".*, o: ?u16 = null };
const P = packed struct { a: u3, b: u5 };
const R = packed union { x: u8, y: P };
const U = union(enum) { x: u8, y: [2]u8, z };
fn Of(comptime x: anytype) type {
    return struct { const held = x; };
}
fn at(comptime x: anytype) *const @TypeOf(x) {
    return &x;
}
/// Counts the calls with one argument.
fn count(comptime x: anytype) u8 {
    const H = struct { const held = x; var n: u8 = 0; };
    H.n += 1;
    return H.n;
}
fn show(id: u32, state: [3]u8) void {
    print(.{ id, state });
}"""


@dataclasses.dataclass(frozen=True)
class Value:
    """A value of the type `ty`: a number, `None` for null and for undefined, the part that it holds with the
    name of its field, or a tuple of its parts."""

    ty: str
    of: object


class Same:
    """Expressions for one value, which make it in different ways."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.blocks = rnd, 0

    def value(self, depth: int = 2) -> Value:
        kind = self.rnd.randrange(12 if depth else 6)
        if kind < 3:
            ty = self.rnd.choice(["u8", "u8", "u16", "i8", "E", "P", "R", "f32"])
            return Value(ty, self.rnd.choice([0, 1, 97, 98, 100]))
        if kind == 3:
            return Value("S", (Value("u8", self.rnd.choice([3, 4])), self.bytes(2), self.optional("u16")))
        if kind == 4:
            field = self.rnd.choice(["x", "y", "z"])
            return Value("U", (field, {"x": Value("u8", 5), "y": self.bytes(2), "z": None}[field]))
        if kind == 5:
            return self.rnd.choice([Value("undefined " + self.rnd.choice(["u8", "[2]u8", "[2]u16", "S"]), None),
                                    self.bytes(self.rnd.randrange(4)), Value("?*const u8", None), Value("[*c]const u8", None)])
        held = self.value(depth - 1)
        if held.ty.startswith("undefined") or kind == 11 and held.ty.startswith("anyerror!"):
            return held
        if kind < 8:
            other = self.rnd.choice([held, held, self.changed(held)])
            return Value(f"[2]{held.ty}", (held, other))
        return Value({8: "?", 9: "*const ", 10: "*const ", 11: "anyerror!"}[kind] + held.ty, held)

    def bytes(self, n: int) -> Value:
        return Value(f"[{n}]u8", tuple(Value("u8", self.rnd.choice([97, 98])) for _ in range(n)))

    def optional(self, ty: str) -> Value:
        return Value(f"?{ty}", self.rnd.choice([None, Value(ty, self.rnd.choice([1, 97]))]))

    def changed(self, v: Value) -> Value:
        """Another value of the type, or the same."""
        if isinstance(v.of, int):
            return Value(v.ty, self.rnd.choice([0, 1, 97, 98, 100]))
        if isinstance(v.of, Value):
            return Value(v.ty, self.changed(v.of))
        if v.ty == "U":
            return Value("U", self.rnd.choice([v.of, ("x", Value("u8", 6)), ("z", None)]))
        if isinstance(v.of, tuple) and v.of:
            i = self.rnd.randrange(len(v.of))
            return Value(v.ty, (*v.of[:i], self.changed(v.of[i]), *v.of[i + 1:]))
        return v

    def stored(self, ty: str, stores: list[str]) -> str:
        """The value of a variable that starts undefined."""
        self.blocks += 1
        b = f"b{self.blocks}"
        lines = " ".join(store.replace("$", f"v{self.blocks}") + ";" for store in stores)
        return f"{b}: {{ var v{self.blocks}: {ty} = undefined; {lines} break :{b} v{self.blocks}; }}"

    def text(self, v: Value) -> str:
        """An expression of the type of `v`."""
        ty, of, pick = v.ty, v.of, self.rnd.choice
        if ty.startswith("undefined"):
            ty = ty.split()[1]
            parts = {"[2]u8": "[2]u8{ undefined, undefined }", "[2]u16": "@as([2]u16, @splat(undefined))",
                     "S": "S{ .n = undefined, .b = .{ undefined, undefined }, .o = undefined }"}
            return pick([f"@as({ty}, undefined)", parts.get(ty, f"@as({ty}, undefined)")])
        if of is None:
            zero = "@ptrFromInt(0)" if "*" in ty else "null"
            return pick([f"@as({ty}, null)", f"@as({ty}, {zero})", self.stored(ty, ["$ = null"])])
        if isinstance(of, int):
            return self.scalar(ty, of)
        if isinstance(of, Value):
            held = self.text(of)
            if ty.startswith("*"):
                # The address of a block is that of the variable which it gives.
                place = f"@as({of.ty}, {held})" if re.match(r"b\d+:", held) else held
                return pick([f"@as({ty}, &{place})", f"at({held})", f"@as({ty}, at({held}))"])
            return pick([f"@as({ty}, {held})", self.stored(ty, [f"$ = {held}"])])
        if ty == "S":
            fields = [(name, self.text(part)) for name, part in zip("nbo", of)]
            self.rnd.shuffle(fields)
            return pick(["S{ " + ", ".join(f".{n} = {t}" for n, t in fields) + " }",
                         self.stored("S", [f"$.{n} = {t}" for n, t in fields])])
        if ty == "U":
            field, part = of
            held = "{}" if part is None else self.text(part)
            made = f".{{ .{field} = {held} }}"
            return pick([f"U{made[1:]}", f"@as(U, {made})", self.stored("U", [f"$ = {made}"]), f"@as(U, .z)" if part is None else f"@as(U, {made})"])
        return self.listed(ty, of)

    def scalar(self, ty: str, n: int) -> str:
        pick = self.rnd.choice
        if ty == "E":
            named = {97: "E.a", 98: "@as(E, .b)"}.get(n, f"@as(E, @fromBackingInt({n}))")
            return pick([named, f"@as(E, @fromBackingInt({n}))"])
        if ty == "P":
            return pick([f"P{{ .a = {n & 7}, .b = {n >> 3} }}", f"@as(P, @bitCast(@as(u8, {n})))",
                         self.stored("P", [f"$ = .{{ .a = {n & 7}, .b = {n >> 3} }}"])])
        if ty == "R":
            return pick([f"R{{ .x = {n} }}", f"R{{ .y = {self.scalar('P', n)} }}", f"@as(R, @bitCast(@as(u8, {n})))"])
        if ty == "f32":
            return pick([f"@as(f32, {n})", f"@as(f32, {n}.0)", f"@as(f32, @floatCast(@as(f64, {n})))", f"@as(f32, @floatFromInt({n}))"])
        return pick([f"@as({ty}, {n})", f"@as({ty}, {n - 1} + 1)", f"@as({ty}, @intCast(@as(u32, {n})))", self.stored(ty, [f"$ = {n}"])])

    def listed(self, ty: str, parts: tuple[Value, ...]) -> str:
        texts = [self.text(part) for part in parts]
        ways = [f"{ty}{{ {', '.join(texts)} }}", f"@as({ty}, .{{ {', '.join(texts)} }})",
                self.stored(ty, [f"$[{i}] = {t}" for i, t in enumerate(texts)] or ["_ = &$"])]
        if len(parts) == 2:
            child = parts[0].ty
            ways.append(f"@as({ty}, [1]{child}{{{texts[0]}}} ++ [1]{child}{{{texts[1]}}})")
            if parts[0] == parts[1]:
                ways.append(f"@as({ty}, @splat({texts[0]}))")
            if child in ("u8", "u16", "i8", "f32"):
                ways.append(f"@as({ty}, @as(@Vector(2, {child}), .{{ {', '.join(texts)} }}))")
        if ty.endswith("]u8") and ty.count("[") == 1:
            string = "".join(chr(part.of) for part in parts)
            if string.isprintable():
                ways += [f'@as({ty}, "{string}".*)', f'@as({ty}, "x{string}"[1..].*)', f'@as({ty}, "{string}"[0..{len(parts)}].*)']
        return self.rnd.choice(ways)


@topic("same")
def same(rnd: random.Random) -> Program:
    """Whether two comptime values, each made in its own way, give one type and one instance of a function."""
    items = []
    for i in range(40):
        values = Same(rnd)
        a = values.value()
        b = rnd.choice([a, a, values.changed(a)])
        x, y = values.text(a), values.text(b)
        items.append(f"fn t{i}() [3]u8 {{ const eq = Of({x}) == Of({y}); "
                     f"return .{{ @intFromBool(eq), count(.{{ {i}, {x} }}), count(.{{ {i}, {y} }}) }}; }}")
    return Program(SAME, items, [f"show({i}, t{i}());" for i in range(40)])


PARTS = """\
const E = struct { v: u8 };
const N = struct { @NAMES@ };
/// The six elements from `n`, in an array that this call makes.
inline fn made(comptime T: type, comptime n: u8) *const [6]T {
    comptime {
        var all: [6]T = undefined;
        for (&all, 0..) |*x, i| x.* = if (T == E) .{ .v = n + i } else n + i;
        const done = all;
        return &done;
    }
}
inline fn text(comptime n: u8) *const [6:0]u8 {
    comptime {
        const done = made(u8, n).* ++ [0:0]u8{};
        return &done;
    }
}
fn sum(x: anytype) u32 {
    var r: u32 = @intCast(x.len);
    for (x) |e| r = r *% 31 +% if (@TypeOf(e) == E) e.v else e;
    return r;
}
fn show(id: u32, at_comptime: u32, at_run_time: u32) void {
    print(.{ id, at_comptime, at_run_time });
}""".replace("@NAMES@", ", ".join(f"{'abcdef'[a:b]}: u32 = {a * 7 + b}" for a in range(6) for b in range(a + 1, 7)))


class Parts:
    """A comptime string or array of six elements, and slices of it."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.ty = rnd, rnd.choice(["u8", "u8", "u32", "E"])

    def part(self) -> tuple[str, int, bool]:
        """An expression, its length, and whether it is a pointer to an array."""
        r, ty, n, is_array = self.rnd, self.ty, 6, True
        whole = [f"made({ty}, 97)", f"&made({ty}, 97).*"] + ['"abcdef"', "text('a')"] * (ty == "u8")
        e = r.choice(whole)
        for _ in range(r.choice([0, 1, 1, 1, 2, 2, 3])):
            if r.random() < 0.25:
                e, is_array = f"@as([]const {ty}, {e})", False
            a = r.randint(0, min(2, n))
            b = r.randint(max(a, n - 2), n)
            e, n = r.choice([(f"({e})[{a}..{b}]", b - a), (f"({e})[{a}..]", n - a), (f"({e})[{a}..][0..{b - a}]", b - a)])
            is_array = True
        return e, n, is_array

    def item(self, i: int) -> str:
        r = self.rnd
        (x, n, is_array), (y, m, _) = self.part(), self.part()
        uses = ["return sum(x);", "return sum(comptime x ++ y);", f"return sum(comptime x ++ x[0..{r.randint(0, n)}]);",
                f"comptime var r = 1; inline for (x) |e| r = r * 3 + sum(&[1]{self.ty}{{e}}); return r % 9999;",
                f"return @intFromBool(std.mem.eql({self.ty}, x, y));" if self.ty != "E" else "return x.len * 7 + y.len;"]
        if is_array:
            uses.append(f"const a: [{n}]{self.ty} = x.*; return sum(&a);")
            uses.append(f"return sum(comptime &(x.* ++ [1]{self.ty}{{y[0]}}));" if m else "return sum(&(x.*));")
            uses.append(f"const p = &x.*; return sum(&[1]{self.ty}{{p[{r.randrange(n)}]}});" if n else "return sum(&x.*);")
        if self.ty == "u8":
            uses += ["return @intFromBool(@hasField(N, x));"] + ["return @field(N{}, x);", "return @offsetOf(N, x);"] * (n > 0)
        use = r.choice(uses)
        second = f"const y = comptime {y}; " if re.search(r"\by\b", use) else ""
        return f"fn t{i}() u32 {{ const x = comptime {x}; {second}{use} }}"


@topic("parts")
def parts(rnd: random.Random) -> Program:
    """Slices of comptime strings and arrays, in `++`, copies, loops, comparisons, and as names of fields."""
    return Program(PARTS, [Parts(rnd).item(i) for i in range(40)], [f"show({i}, comptime t{i}(), t{i}());" for i in range(40)])


FORMATS = """\
const E = enum(u8) { a, bc, d = 9 };
const N = enum(u8) { one = 1, two, _ };
const S = struct { x: u32, y: ?i8 = null, z: [2]u8 = .{ 1, 2 } };
const T = struct { s: S, e: E = .bc, t: struct { u8, bool } = .{ 3, true }, n: []const u8 = "in" };
const U = union(enum) { i: i32, v, s: S };
const P = packed struct(u16) { a: u3, b: u13 };
const X = extern struct { a: u16, b: f32 };
const Er = error{ Bad, Worse };
const F = struct {
    v: u32,
    pub fn format(f: F, w: *std.Io.Writer) std.Io.Writer.Error!void { try w.print("F<{d}>", .{f.v}); }
};
var buf: [900]u8 = undefined;
fn say(id: u32, text: []const u8) void {
    _ = printf("%u <%.*s>\\n", id, @as(c_int, @intCast(text.len)), text.ptr);
}"""


class Formats:
    """Values with the conversions that `std.fmt` has for their types."""

    TEXTS = ["", "a", "abc", "hello world", "\\n\\t", "x\\x00y", "\\xff\\\\", "caf\\u{e9}", "{}"]
    FLOATS = ["0", "-0.0", "1", "-1.5", "0.1", "2.25", "1e10", "123456.789", "1e-7", "3e38", "6.1e-5", "0.0001", "99.995", "1e21",
              "comptime std.math.inf(F)", "comptime -std.math.inf(F)", "comptime std.math.nan(F)",
              "comptime std.math.floatMax(F)", "comptime std.math.floatMin(F)"]

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def value(self, depth: int = 2) -> tuple[str, str, list[str], str]:
        """A type, a value of it, its conversions, and the options they take: `n`umber, `a`lignment, or none."""
        r, kinds = self.rnd, ["int", "int", "int", "float", "float", "bool", "text", "text", "enum", "error", "struct", "void"]
        kind = r.choice(kinds + ["optional", "union", "list", "vector", "pointer", "format"] * (depth > 0))
        if kind == "int":
            signed, bits = r.random() < 0.5, r.choice([1, 2, 3, 7, 8, 8, 16, 21, 24, 32, 32, 63, 64, 65, 100, 128])
            low, high = (-(1 << (bits - 1)), (1 << (bits - 1)) - 1) if signed else (0, (1 << bits) - 1)
            v = r.choice([low, high, r.randint(low, high), max(low, min(high, r.randint(-9, 130)))])
            convs = ["", "d", "x", "X", "b", "o", "any"] + ["B", "Bi"] * (not signed and bits == 64)
            if not signed and bits == 8 and 32 <= v < 127:
                convs.append("c")
            if not signed and bits == 21 and (v < 0xD800 or 0xE000 <= v < 0x110000):
                convs.append("u")
            return f"{'i' if signed else 'u'}{bits}", str(v), convs, "n"
        if kind == "float":
            ty = r.choice(["f16", "f32", "f32", "f64", "f64", "f64", "f128"])
            values = [v for v in self.FLOATS if ty != "f16" or v not in ("1e10", "3e38", "123456.789", "1e21")]
            return ty, r.choice(values).replace("(F)", f"({ty})"), ["", "d", "e", "E", "any", "d"], "p"
        if kind == "bool":
            return "bool", r.choice(["true", "false"]), ["", "any"], "a"
        if kind == "text":
            text = r.choice(self.TEXTS)
            ty = r.choice(["[]const u8", "[]const u8", "[:0]const u8", "[*:0]const u8", "[*c]const u8"])
            if "[*" in ty:
                text = text.split("\\x00")[0]
            return ty, f'"{text}"', ["s", "s", "s", "x", "X", "q", "b64"], "s"
        if kind == "enum":
            ty, v = r.choice([("E", ".a"), ("E", ".d"), ("N", ".two"), ("N", "@fromBackingInt(77)")])
            return ty, v, ["", "d", "x", "any"] + ["t"] * (v[0] == "."), "t"
        if kind == "error":
            return r.choice(["Er", "anyerror"]), r.choice(["error.Bad", "error.Worse"]), ["", "t", "any"], "t"
        if kind == "void":
            return "void", "{}", ["", "any"], "a"
        if kind == "struct":
            n = r.randint(0, 99)
            ty, v = r.choice([("S", f".{{ .x = {n} }}"), ("S", f".{{ .x = {n}, .y = -3 }}"), ("T", f".{{ .s = .{{ .x = {n} }} }}"),
                              ("P", f".{{ .a = 5, .b = {n} }}"), ("X", f".{{ .a = {n}, .b = 1.5 }}"),
                              ("struct { u8, bool }", f".{{ {n}, true }}"), ("struct {}", ".{}")])
            return ty, v, ["", "any"], ""
        if kind == "union":
            return "U", r.choice([".{ .i = -4 }", ".v", ".{ .s = .{ .x = 1 } }"]), ["", "any", "t"], "t"
        if kind == "format":
            return "F", f".{{ .v = {r.randint(0, 99)} }}", ["f", "any", ""], ""
        ty, v, convs, opts = self.value(depth - 1)
        if kind == "optional":
            mark, whole = r.choice([("?", f"?{ty}"), ("!", f"Er!{ty}")])
            if mark == "!" and ty in ("Er", "anyerror"):
                return ty, v, convs, opts
            absent = r.random() < 0.3
            nested = [mark + c for c in convs if c != "any"]
            if "[*" not in ty:  # `any` prints such a pointer's address.
                nested.append("any")
            return whole, ("null" if mark == "?" else "error.Bad") if absent else v, nested, "" if absent and mark == "!" else opts
        if kind == "pointer":
            if ty not in ("S", "T", "U", "E"):
                return ty, v, convs, opts  # The text of another pointer is an address.
            return f"*const {ty}", f"&@as({ty}, {v})", ["any"], ""
        if kind == "vector":
            ty, v = r.choice([("u8", "7"), ("i32", "-7"), ("f32", "0.5"), ("bool", "true")])
            return f"@Vector(2, {ty})", f".{{ {v}, {v} }}", ["any", ""] + ["d"] * (ty != "bool"), ""
        if "[*" in ty:
            return ty, v, convs, opts  # A list of these prints their addresses.
        # An empty array in an error union can stop a program of Zig 0.17.1.
        n = r.randint(0, 3)
        whole = f"[]const {ty}" if n == 0 or r.random() < 0.5 else f"[{n}]{ty}"
        items = f".{{ {', '.join([v] * n)} }}" if n else ".{}"
        return whole, items if whole[1] != "]" else "&" + items, ["any"], ""

    def options(self, takes: str, conv: str) -> str:
        r = self.rnd
        if not takes or r.random() < 0.55 or conv.lstrip("?!") in ("x", "X", "q", "b64", "u", "any") and takes in "s":
            return ""
        if conv.lstrip("?!") in ("", "any", "u") and takes in "nt" and r.random() < 0.5 or takes == "t" and not conv.endswith("t"):
            return ""
        width = r.choice(["", "0", "1", "4", "9", "12"])
        fill = r.choice(["", "", "<", ">", "^", "0>", "*^", "-<", " >"]) if width else ""
        return ":" + fill + width + (r.choice(["", ".0", ".1", ".3", ".12"]) if takes == "p" else "")

    def item(self, i: int) -> tuple[str, str]:
        r, count = self.rnd, self.rnd.randint(1, 3)
        texts, decls, known = [], [], []
        order = list(range(count))
        style = r.choice(["", "", "index", "name"])
        if style:
            r.shuffle(order)
        parts = [""] * count
        for k in range(count):
            ty, v, convs, takes = self.value()
            conv = r.choice(convs)
            arg = {"": "", "index": str(k), "name": f"[a{k}]"}[style]
            parts[k] = "{" + arg + conv + self.options(takes, conv) + "}"
            decls.append(f"var a{k}: {ty} = {v}; _ = &a{k};")
            known.append(f"@as({ty}, {v})")
        for k in order:
            texts.append(r.choice(["", " ", "{{", "}}", "x=", ", "]) + parts[k])
        named = (lambda k, v: f".a{k} = {v}") if style == "name" else (lambda k, v: v)
        run = ", ".join(named(k, f"a{k}") for k in range(count))
        fmt = "".join(texts)
        body = f'{" ".join(decls)} return std.fmt.bufPrint(out, "{fmt}", .{{ {run} }}) catch "(long)";'
        constant = ", ".join(named(k, v) for k, v in enumerate(known))
        call = f"say({i}, t{i}(&buf));"
        if r.random() < 0.3 and "B" not in fmt:  # Zig 0.17.1's library rejects small sizes at comptime.
            body = f'_ = out; return std.fmt.comptimePrint("{fmt}", .{{ {constant} }});'
        return f"fn t{i}(out: []u8) []const u8 {{ {body} }}", call


@topic("formats")
def formats(rnd: random.Random) -> Program:
    """The bundled `std.fmt` with values of all kinds of types, their conversions, widths, and precisions."""
    pairs = [Formats(rnd).item(i) for i in range(60)]
    return Program(FORMATS, [item for item, _ in pairs], [call for _, call in pairs], bundled=True)


SORTS = """\
const sort = std.sort;
var compared: usize = 0;
/// Whether there were more comparisons than an O(n log n) sort needs, with those of its checks.
fn slow(len: usize) bool {
    return !@inComptime() and compared > 6 * len * (1 + std.math.log2_int(usize, len + 1));
}
fn Item(comptime K: type, comptime padding: usize) type {
    return struct {
        key: K,
        padding: [padding]u8 = @splat(3),
        place: u16,
        const Self = @This();
        const Key = K;
        fn less(down: bool, a: Self, b: Self) bool {
            if (!@inComptime()) compared += 1;
            return if (down) b.key < a.key else a.key < b.key;
        }
        fn order(key: K, item: Self) std.math.Order { return std.math.order(key, item.key); }
        fn below(key: K, item: Self) bool { return item.key < key; }
        fn of(n: u32) K { return if (@typeInfo(K) == .float) @as(K, @floatFromInt(n)) / 4 else if (K == i32) @as(i32, @intCast(n)) - 90 else @truncate(n); }
    };
}
fn Turns(comptime T: type) type {
    return struct {
        items: []T,
        pub fn lessThan(s: @This(), a: usize, b: usize) bool { return T.less(false, s.items[a], s.items[b]); }
        pub fn swap(s: @This(), a: usize, b: usize) void { std.mem.swap(T, &s.items[a], &s.items[b]); }
    };
}
fn fill(comptime T: type, items: []T, kind: u8, range: u32) void {
    var x: u32 = range *% 77 +% kind;
    const len: u32 = @intCast(items.len);
    for (items, 0..) |*item, place| {
        x = x *% 1664525 +% 1013904223;
        const i: u32 = @intCast(place);
        const n = switch (kind) {
            0 => i, 1 => len - i, 2 => @min(i, len - i), 3 => i % range, 4 => range,
            5 => if (x >> 28 == 0) (x >> 8) % range else i, 6 => if (x >> 30 == 0) (x >> 8) % range else range / 2,
            7 => (i % 32) * 9 + i / 32, else => (x >> 8) % range,
        };
        item.* = .{ .key = T.of(n), .place = @intCast(i) };
    }
}
const Sum = struct {
    n: u64 = 1,
    fn add(s: *Sum, x: anytype) void {
        const n: u64 = switch (@typeInfo(@TypeOf(x))) {
            .float => @intFromFloat(x * 4), .bool => @intFromBool(x), .optional => if (x) |y| return s.add(y) else 99999,
            .int => |i| if (i.signedness == .signed) @abs(x) * 2 + @intFromBool(x < 0) else @truncate(x), else => x,
        };
        s.n = (s.n ^ n) *% 0x9e3779b97f4a7c15;
        s.n ^= s.n >> 29;
    }
};
/// The keys in their order, and the places of the items that are not equal to a neighbor, or all.
fn result(comptime T: type, items: []const T, all: bool) u64 {
    var sum: Sum = .{};
    for (items, 0..) |item, i| {
        sum.add(item.key);
        const same = (i > 0 and items[i - 1].key == item.key) or (i + 1 < items.len and items[i + 1].key == item.key);
        if (all or !same) sum.add(item.place);
        for (item.padding) |byte| if (byte != 3) sum.add(byte);
    }
    return sum.n;
}"""


class Sorts:
    """Sorts of generated items, then searches in them."""

    def __init__(self, rnd: random.Random):
        self.rnd = rnd

    def function(self, i: int) -> str:
        r = self.rnd
        item = f"Item({r.choice(['u8', 'u16', 'i32', 'u64', 'u128', 'f32', 'f64'])}, {r.choice([0, 0, 1, 13, 90, 500, 2000])})"
        body = [f"fill(T, items, {r.randrange(9)}, {r.choice([1, 2, 3, 7, 30, 60, 255, 4000])});"]
        for _ in range(r.randint(1, 3)):
            down = r.choice(["false", "false", "true"])
            how = r.choice(["mem.sort", "mem.sort", "sort.block", "sort.insertion", "mem.sortUnstable", "sort.pdq", "sort.heap",
                            "sort.pdqContext", "sort.heapContext", "sort.insertionContext", "mem.sortUnstableContext"])
            if "Context" in how:
                body.append(f"{{ const a = items.len / {r.choice([2, 3, 9, 1000])}; const b = items.len - a / 2; std.{how}(a, b, Turns(T){{ .items = items }}); "
                            f"sum.add(result(T, items[a..b], {str('insertion' in how).lower()})); fill(T, items, {r.randrange(9)}, 20); }}")
                continue
            stable = how in ("mem.sort", "sort.block", "sort.insertion")
            if "insertion" not in how:
                body.append("if (!@inComptime()) compared = 0;")
            body.append(f"std.{how}(T, items, {down}, T.less); {'' if 'insertion' in how else 'sum.add(slow(len)); '}sum.add(result(T, items, {str(stable).lower()})); "
                        f"sum.add(sort.isSorted(T, items, {r.choice(['false', 'true'])}, T.less));")
            if not stable:  # The places of equal items are those of the implementation.
                body.append("for (items, 0..) |*item, i| item.place = @intCast(i);")
        for _ in range(r.randint(1, 4)):
            how = r.choice(["argMin", "argMax", "min", "max"])
            value = f"sort.{how}(T, items, {r.choice(['false', 'true'])}, T.less)"
            body.append(f"sum.add({value});" if "arg" in how else f"if ({value}) |x| {{ sum.add(x.key); sum.add(x.place); }}")
        body.append("std.mem.sort(T, items, false, T.less);")
        for _ in range(r.randint(1, 4)):
            how, key = r.choice(["binarySearch", "lowerBound", "upperBound", "equalRange", "partitionPoint"]), f"T.of({r.randrange(200)})"
            value = f"sort.{how}(T, items, {key}, {'T.below' if how == 'partitionPoint' else 'T.order'})"
            body.append(f"{{ const range = {value}; sum.add(range[0]); sum.add(range[1]); }}" if how == "equalRange" else f"sum.add({value});")
        return (f"fn t{i}(comptime len: usize) u64 {{ @setEvalBranchQuota(10_000_000); const T = {item}; "
                f"var all: [len]T = undefined; const items: []T = &all; var sum: Sum = .{{}}; {' '.join(body)} return sum.n; }}")

    def call(self, i: int) -> str:
        r = self.rnd
        run = r.choice([0, 1, 2, 3, 15, 16, 17, 18, 24, 25, 33, 64, 100, 129, 200, 300, 450])
        known = f'print(.{{ @as([:0]const u8, "{i} comptime"), comptime t{i}({r.choice([0, 1, 5, 17, 40, 70])}) }});'
        return f'print(.{{ @as([:0]const u8, "{i} run"), t{i}({run}) }});' + (known if r.random() < 0.3 else "")


@topic("sorts")
def sorts(rnd: random.Random) -> Program:
    """The bundled `std.sort` and the sorts of `std.mem` with items of several sizes in several
    orders, and the searches in what they sorted."""
    return Program(SORTS, [Sorts(rnd).function(i) for i in range(25)], [Sorts(rnd).call(i) for i in range(25)], bundled=True)


VISIBLE = """
const library = @import("library.zig");
fn named(comptime T: type, comptime name: []const u8) u32 { return @field(T, name); }
"""


class Visible:
    """A library of nested containers, where a declaration is public or not by chance, and uses of
    them. `self.types` has the path of each container, its kind, and the names of its declarations
    by what they are."""

    def __init__(self, rnd: random.Random):
        self.rnd, self.count = rnd, 0
        self.types: list[tuple[str, str, dict[str, list[str]]]] = []
        self.library = self.container("library", "file", 0)
        self.mine = [(f"M{i}", rnd.random() < 0.5) for i in range(4)]
        for name, _ in self.mine:
            self.library += f"pub fn peek{name}(comptime T: type) u32 {{ return T.{name.lower()} + T.Inner.deep; }}\n"
        self.head = VISIBLE + "\n".join(
            f"const {name} = struct {{ {'pub ' if shown else ''}const {name.lower()} = {i}; "
            f"pub const Inner = struct {{ {'pub ' if shown or i % 2 else ''}const deep = 5; }}; }};"
            for i, (name, shown) in enumerate(self.mine))

    def container(self, path: str, kind: str, depth: int) -> str:
        r, names, text = self.rnd, {}, []

        def add(what: str, body: str) -> str:
            self.count += 1
            name = f"{what}_{self.count}"
            names.setdefault(what, []).append(name)
            text.append(("pub " if r.random() < 0.65 else "") + body.replace("$", name).replace("#", str(r.randint(1, 99))))
            return name

        value = ".{ .n = # }" if kind == "struct" else ".a"
        wanted = ["c", "v", "f", *(["m", "o", "new"] if kind != "file" else [])]
        for what in r.sample(wanted, len(wanted)) + r.sample(wanted, 2):
            add(what, {
                "c": "const $: u32 = #;", "v": "var $: u32 = #;", "f": "fn $(x: u32) u32 { return x +% #; }",
                "m": "fn $(s: @This(), x: u32) u32 { return s.get() +% x +% #; }", "o": f"const $: @This() = {value};",
                "new": f"fn $(_: u32) @This() {{ return {value}; }}"}[what])
        self.types.append((path, kind, names))
        for _ in range(r.randint(2, 3) if depth < 2 else 0):
            inner = r.choice(["struct", "struct", "enum", "generic"])
            self.count += 1
            name = f"T{self.count}"
            shown = "pub " if r.random() < 0.8 else ""
            if inner == "generic":
                body = self.container(f"{path}.{name}(u8)", "struct", depth + 1)
                text.append(f"{shown}fn {name}(comptime _: type) type {{ return struct {{ n: u32 = 1, {body} }}; }}")
                continue
            body = self.container(f"{path}.{name}", inner, depth + 1)
            text.append(f"{shown}const {name} = {inner} {{ {'n: u32 = 1,' if inner == 'struct' else 'a, b,'} {body} }};")
            if r.random() < 0.3:
                held = next(names for of, _, names in self.types if of == f"{path}.{name}")
                text.append(f"pub const A{self.count} = {name};")
                self.types.append((f"{path}.A{self.count}", inner, held))
        get = {"struct": "s.n", "enum": "@intFromEnum(s)"}.get(kind)
        if get:
            text.append(f"pub fn get(s: @This()) u32 {{ return {get}; }}")
        every = [*names.get("c", []), *names.get("v", []), *(f"{f}(1)" for f in names.get("f", []))]
        text.append(f"pub fn all{self.count}() u32 {{ return {' +% '.join(every)}; }}")
        names["all"] = [f"all{self.count}"]
        return "\n".join(text) + "\n"

    def use(self) -> tuple[str, bool]:
        """Statements that add to `sum`, and whether they can run at comptime."""
        r = self.rnd
        if r.random() < 0.08:
            name, _ = r.choice(self.mine)
            return f"sum +%= library.peek{name}({name});", True
        path, kind, names = r.choice(self.types)
        what = r.choice(list(names))
        name, value = r.choice(names[what]), {"struct": ".{}", "enum": ".b"}.get(kind)
        T, before = path, ""
        if r.random() < 0.25:
            T, before = "Alias", f"const Alias = {path}; "
        if r.random() < 0.1:
            return before + f'sum +%= @intFromBool(@hasDecl({T}, "{name}"));', True
        of = [f"{T}.{name}", f'@field({T}, "{name}")']
        use = {
            "c": [*of, f'named({T}, "{name}")', f"(&{T}.{name}).*", f"@as(@TypeOf({T}.{name}), 3)"],
            "v": [*of, f"(&{T}.{name}).*"],
            "f": [f"{T}.{name}(sum)", f"@call(.auto, {T}.{name}, .{{sum}})", f'@field({T}, "{name}")(sum)'],
            "all": [f"{T}.{name}()"],
            "m": [f"x.{name}(sum)", f"(&x).{name}(sum)", f"{T}.{name}(x, 4)"],
            "o": [f"{T}.{name}.get()", f"@as({T}, .{name}).get()", f"@as(?{T}, .{name}).?.get()"],
            "new": [f"{T}.{name}(1).get()", f"@as({T}, .{name}(sum)).get()"],
        }[what]
        if what == "m":
            before += f"const x: {T} = {value}; "
        if what == "v" and r.random() < 0.3:
            return before + f"{T}.{name} +%= 1;", False
        return before + f"sum +%= {r.choice(use)};", what not in ("v", "all")

    def function(self, i: int) -> tuple[str, str]:
        uses = [self.use() for _ in range(self.rnd.choice([1, 1, 1, 2]))]
        body = " ".join(f"{{ {text} }}" for text, _ in uses)
        text = f'print(.{{ @as([:0]const u8, "{i} $"), # }});'
        call = text.replace("$", "run").replace("#", f"t{i}(1)")
        if all(known for _, known in uses):
            call += " " + text.replace("$", "comptime").replace("#", f"@as(u32, comptime t{i}(2))")
        return f"fn t{i}(start: u32) u32 {{ var sum = start; sum +%= 1; {body} return sum; }}", call


@topic("visible")
def visible(rnd: random.Random) -> Program:
    """Uses of the declarations of another file, where some lack `pub`: in containers, generic
    types, and aliases, by name, `@field`, method call, and declaration literal."""
    v = Visible(rnd)
    items, calls = zip(*(v.function(i) for i in range(60)))
    return Program(v.head, list(items), list(calls), library=v.library)


def self_test() -> None:
    """Without a compiler: each topic gives the same program for the same seed, and the parts of
    the tool that read messages and leave out statements."""
    for name, t in TOPICS.items():
        first, second, other = (t.make(random.Random(s)).text for s in ("1", "1", "2"))
        assert first == second and first != other, name
        assert t.make.__doc__, name
    source = Path("work") / "p1.zig"
    messages = "work/p1.zig:7:9: error: no\nwork/p1.zig:7:12: error: more\nwork/p1.zig:3:1: note: x\n"
    assert errors_at(messages, source, 1) == {7: "no"}, errors_at(messages, source, 1)
    assert errors_at("p1.zig:5:1: error: a [B2021]\nxp1.zig:6:1: error: b\n", source, 1) == {5: "a [B2021]"}
    messages = "lib/x.zig:2:3: error: in\nreferenced by:\n    t4: p1.zig:9:2\np1.zig:3:1: error: y\n"
    assert errors_at(messages, source, 5) == {9: "in"}, errors_at(messages, source, 5)
    program = Program("a\nb", ["fn t0() void {}", "fn t1() void {}"], ["t0();", "t1();"])
    lines = program.text.split("\n")
    assert [program.item_at(lines.index(s) + 1) for s in ("b", "fn t1() void {}", "t0();")] == [None, 1, 0]

    class Hangs:
        def reference(self, *_) -> subprocess.CompletedProcess:
            return subprocess.CompletedProcess([], 0, "", "")

        def ours(self, *_) -> subprocess.CompletedProcess:
            return subprocess.CompletedProcess([], 124, "", "error: it does not end")

    with tempfile.TemporaryDirectory(prefix="zig_fuzz") as work:
        found = Check(Hangs(), Path(work) / "p1.zig").difference(program)
    assert found and found.what == "badc: error: it does not end", found
    texts = [" ".join(t.split()) for t in smaller("fn f() { a(); if (b) { c(); } }")]
    assert "fn f() { if (b) { c(); } }" in texts and "fn f() { a(); }" in texts, texts

    class CallsC(Check):
        def difference(self, program: Program) -> Difference | None:
            return Difference("", program) if "c();" in program.text else None

    items = ["fn t0() { a(); b(); }", "fn t1() { a(); if (b) { a(); c(); } d(); }", "fn t2() { d(); }"]
    whole = Difference("", Program("a", items, ["t0();", "t1();", "t2();"]))
    least = reduced(CallsC(None, source), whole, 2).program
    assert [" ".join(i.split()) for i in least.items] == ["fn t1() { if (b) { c(); } }"], least.items
    print("zig_fuzz.py self-test ok")


def described() -> str:
    lines = []
    for name, t in TOPICS.items():
        words = " ".join((t.make.__doc__ or "").split())
        first = f"  {name:10} "
        while words:
            cut = words if len(words) <= 63 else words[: words.rindex(" ", 0, 64)]
            lines.append(first + cut)
            words, first = words[len(cut):].strip(), " " * 13
    return "\n".join(lines)


def seeds_of(args: argparse.Namespace) -> list[tuple[str, int]]:
    seeds = range(args.start, args.start + args.count)
    return [(name, seed) for name in args.topics or TOPICS for seed in seeds]


def fuzz(args: argparse.Namespace, compilers: Compilers) -> int:
    keep = Path(args.keep)
    found: dict[str, int] = {}
    skipped = 0

    def tried(job: tuple[str, int]) -> tuple[str, int, Difference | str | None]:
        name, seed = job
        place = compilers.work / f"{name}_{seed}"
        place.mkdir()
        check = Check(compilers, place / f"{name}_{seed}.zig")
        try:
            difference = check.difference(TOPICS[name].make(random.Random(f"{name}-{seed}")))
            if difference and args.reduce:
                difference = reduced(check, difference, args.jobs)
            return name, seed, difference
        except Skipped as why:
            return name, seed, str(why)
        finally:
            shutil.rmtree(place, ignore_errors=True)

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for name, seed, result in pool.map(tried, seeds_of(args)):
            if isinstance(result, str):
                skipped += 1
                print(f"{name} {seed}: skipped: {result}", flush=True)
            elif result:
                place = keep / f"{name}_{seed}" if result.program.library else keep
                shutil.rmtree(place, ignore_errors=True) if place != keep else None
                place.mkdir(parents=True, exist_ok=True)
                path = place / f"{name}_{seed}.zig"
                Check(compilers, path).write(result.program)
                found[name] = found.get(name, 0) + 1
                if found[name] <= args.show:
                    print(f"{name} {seed}: {path}: {result.what}", flush=True)
    total = len(seeds_of(args))
    print(f"zig_fuzz.py: {total} programs, {sum(found.values())} with a difference, {skipped} skipped")
    return 1 if found else 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(__doc__ or "") % {"topics": described()}, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("topics", nargs="*", metavar="topic", help="all without one")
    parser.add_argument("--badc", default="target/release/badc")
    parser.add_argument("--zig", default=os.environ.get("BADC_ZIG_REFERENCE", "zig"))
    parser.add_argument("--start", type=int, default=0, help="the first seed")
    parser.add_argument("--count", type=int, default=20, help="programs of each topic")
    parser.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    parser.add_argument("--keep", default="target/zig_fuzz", help="for the programs that differ")
    parser.add_argument("--show", type=int, default=3, help="differences to print for each topic")
    parser.add_argument("--reduce", action="store_true")
    parser.add_argument("--print", action="store_true", help="only write the programs to stdout")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    unknown = [name for name in args.topics if name not in TOPICS]
    if unknown:
        parser.error(f"no topic {', '.join(unknown)}")
    if args.self_test:
        self_test()
        return 0
    if args.print:
        for name, seed in seeds_of(args):
            print(TOPICS[name].make(random.Random(f"{name}-{seed}")).text)
        return 0
    if not os.environ.get(capped.INSIDE):
        return capped.run([sys.executable, *sys.argv], capped.MAX_GIB, capped.MAX_SECONDS)
    with tempfile.TemporaryDirectory(prefix="zig_fuzz") as work:
        return fuzz(args, Compilers(args, Path(work).resolve()))


if __name__ == "__main__":
    sys.exit(main())
