#!/usr/bin/env python3
"""Random Fortran programs, compiled by `badc` and by gfortran.

Each topic writes programs of one kind from a seed. A program is a list of
subroutines, each of which sets its variables, changes them, and prints them.
The tool compares what the program prints if gfortran builds it, and if `badc`
does at -O0 and -O.

The topics:

%(topics)s

A program with a difference is saved under `--keep`, and fails the run.
`--reduce` leaves out subroutines and statements first, while a difference
stays.

An expression in braces is one that has to be evaluated before the statement
stores anything. gfortran gets it as the argument of a function that returns a
copy, because gfortran 16 does not see some of the overlaps itself.

The reference is `--gfortran`, else `BADC_GFORTRAN_REFERENCE`, else gfortran on
PATH. The run and all its processes have 16 GiB of memory and one hour at most
(`capped.py`).
"""
from __future__ import annotations

import argparse
import concurrent.futures
import dataclasses
import os
import random
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

import capped

COMPILE_SECONDS, RUN_SECONDS = 120, 20


@dataclasses.dataclass(frozen=True)
class Item:
    """A subroutine: its statements are what a smaller program leaves out."""

    head: str
    statements: tuple[str, ...]
    tail: str
    call: str

    @property
    def text(self) -> str:
        return "\n".join([self.head, *self.statements, self.tail])


@dataclasses.dataclass(frozen=True)
class Program:
    module: str
    main: str
    items: tuple[Item, ...]

    @property
    def text(self) -> str:
        return self.marked.replace("{", "").replace("}", "")

    @property
    def reference(self) -> str:
        return self.marked.replace("{", "hold((").replace("}", "))")

    @property
    def marked(self) -> str:
        calls = [item.call for item in self.items]
        return "\n".join([self.module, *(item.text for item in self.items), "end module", self.main, *calls, "end program", ""])


TOPICS: dict[str, Callable[[random.Random], Program]] = {}


def topic(name: str) -> Callable:
    """Adds the function that writes the programs of a topic. Its docstring describes them."""

    def add(make):
        TOPICS[name] = make
        return make

    return add


class Skipped(Exception):
    """The reference cannot take part."""


@dataclasses.dataclass
class Difference:
    what: str
    program: Program


class Check:
    """The comparison of one program."""

    def __init__(self, args: argparse.Namespace, source: Path):
        self.args, self.source = args, source

    def run(self, command: list[str], seconds: int) -> subprocess.CompletedProcess:
        try:
            return subprocess.run(
                command, capture_output=True, text=True, errors="replace", timeout=seconds,
                cwd=self.source.parent, stdin=subprocess.DEVNULL)
        except subprocess.TimeoutExpired:
            return subprocess.CompletedProcess(command, 124, "", "error: it does not end")

    def output(self, compiler: list[str]) -> tuple[int, str] | str:
        """The exit status and the output of the program, or the message of the compiler."""
        program = self.source.with_suffix(".exe")
        result = self.run([*compiler, "-o", str(program), str(self.source)], COMPILE_SECONDS)
        if result.returncode:
            lines = (result.stderr + result.stdout).split("\n")
            return next((line for line in lines if "rror" in line), lines[0])[:300]
        ran = self.run([str(program)], RUN_SECONDS)
        program.unlink(missing_ok=True)
        return ran.returncode, ran.stdout

    def difference(self, program: Program) -> Difference | None:
        self.source.write_text(program.reference)
        want = self.output([self.args.gfortran, "-w", "-O0", "-ffree-line-length-none", "-J", str(self.source.parent)])
        self.source.write_text(program.text)
        if isinstance(want, str) or want[0]:
            raise Skipped(want if isinstance(want, str) else f"its program ends with {want[0]}")
        for level in ("-O0", "-O"):
            got = self.output([self.args.badc, "-q", "-j1", "--verify-ssa", level])
            if got == want:
                continue
            what = f"{level}: badc: {got}"
            if not isinstance(got, str):
                pairs = zip(want[1].split("\n"), got[1].split("\n"))
                theirs, mine = next(((a, b) for a, b in pairs if a != b), ("", f"it ends with {got[0]}"))
                what = f"{level}:\n  gfortran: {theirs[:300]}\n  badc:     {mine[:300]}"
            return Difference(what, program)
        return None


def reduced(check: Check, found: Difference, jobs: int) -> Difference:
    """A smaller program with a difference, as far as leaving out parts of it leads."""

    def tried(job: tuple[int, Program]) -> Difference | None:
        i, program = job
        with tempfile.TemporaryDirectory(dir=check.source.parent) as own:
            try:
                return Check(check.args, Path(own) / f"p{i}.f90").difference(program)
            except Skipped:
                return None

    def programs(p: Program) -> list[Program]:
        alone = [dataclasses.replace(p, items=(item,)) for item in p.items if len(p.items) > 1]
        return alone or [
            dataclasses.replace(p, items=(dataclasses.replace(
                p.items[0], statements=p.items[0].statements[:i] + p.items[0].statements[i + 1:]),))
            for i in range(len(p.items[0].statements))]

    with concurrent.futures.ThreadPoolExecutor(jobs) as pool:
        while smaller := next((d for d in pool.map(tried, enumerate(programs(found.program))) if d), None):
            found = smaller
    return found


SIZE = 6
# Sets and prints: the values are small, so that all arithmetic is exact.
ARRAYS = """\
module m
implicit none
type pair
  integer :: k, l
end type
type parts
  integer :: v(6), w(6)
  integer, allocatable :: h(:)
  type(pair) :: q(6)
end type
integer, parameter :: c3(6) = [4, 1, -6, 0, 9, 2], c4(6) = [0, 5, 3, 8, -2, 7]
integer :: ma(6), mb(6)
integer, target :: mt(8)
type(parts) :: mx
interface hold
  module procedure hold_integers, hold_grids, hold_reals, hold_logicals, hold_pairs, hold_texts
end interface
contains
function hold_integers(x) result(y)
  integer, intent(in) :: x(:)
  integer :: y(size(x))
  y = x
end function
function hold_grids(x) result(y)
  integer, intent(in) :: x(:, :)
  integer :: y(size(x, 1), size(x, 2))
  y = x
end function
function hold_reals(x) result(y)
  real(8), intent(in) :: x(:)
  real(8) :: y(size(x))
  y = x
end function
function hold_logicals(x) result(y)
  logical, intent(in) :: x(:)
  logical :: y(size(x))
  y = x
end function
function hold_pairs(x) result(y)
  type(pair), intent(in) :: x(:)
  type(pair) :: y(size(x))
  y = x
end function
function hold_texts(x) result(y)
  character(*), intent(in) :: x(:)
  character(len(x)) :: y(size(x))
  y = x
end function
elemental integer function twice(x)
  integer, intent(in) :: x
  twice = 2*x + 1
end function
elemental integer function shifted(x)
  integer, intent(in) :: x
  shifted = x + ma(1) + mt(2) + mx%v(3)
end function
function turned(x)
  integer, intent(in) :: x(:)
  integer :: turned(size(x)), k
  do k = 1, size(x)
    turned(k) = x(size(x) + 1 - k)
  end do
end function
subroutine set(x, k)
  integer, intent(out) :: x(:)
  integer, intent(in) :: k
  integer :: i
  do i = 1, size(x)
    x(i) = modulo(i*i*k + 7*i + k, 31) - 9
  end do
end subroutine
subroutine show(name, x)
  character(*), intent(in) :: name
  integer, intent(in) :: x(:)
  write (*, '(a, 40i5)') name, x
end subroutine"""
HEAD = """\
subroutine s{id}(i, j, n, da, db, sa, sb, ta, tb)
  integer, intent(in) :: i, j, n
  integer :: da(n), db(n), sa(:), sb(:)
  integer, target :: ta(:), tb(:)
  integer :: a(n), b(6), g(n, 6), e1(8), e2(8), e3(6), c1(6), c2(6)
  integer, target :: t(6)
  integer, pointer :: p(:), q(:)
  integer, allocatable :: h(:), o(:)
  real(8) :: r(6), d(n)
  logical :: y(6)
  character(3) :: s(6), u(6)
  type(parts) :: x
  integer :: z
  equivalence (e1(3), e2(1)), (c1(4), e3(1))
  common /blk/ c1, c2
  allocate (h(6), o({other}), x%h(6))
  call set(da, 1); call set(db, 2); call set(sa, 3); call set(sb, 4); call set(ta, 5); call set(tb, 6)
  call set(a, 7); call set(b, 8); call set(e1, 9); call set(e2, 10); call set(c1, 11); call set(c2, 12)
  call set(t, 13); call set(h, 14); call set(o, 15); call set(x%v, 16); call set(x%w, 17); call set(x%h, 18)
  call set(ma, 19); call set(mb, 20); call set(mt, 21); call set(mx%v, 22); call set(mx%w, 23)
  do z = 1, 6
    call set(g(:, z), 23 + z)
    r(z) = 2*z - 5; d(z) = 9 - 3*z; y(z) = modulo(z*z, 3) == 1
    s(z) = achar(96 + z) // achar(103 + z) // achar(64 + z); u(z) = achar(70 + z) // 'x' // achar(80 + z)
    x%q(z)%k = 3*z; x%q(z)%l = 20 - z; mx%q(z)%k = z; mx%q(z)%l = -z
  end do
  allocate (mx%h(6)); call set(mx%h, 24)
  p => {p}; q => {q}"""
TAIL = """\
  call show('da', da); call show('db', db); call show('sa', sa); call show('sb', sb)
  call show('ta', ta); call show('tb', tb); call show('a', a); call show('b', b); call show('e1', e1); call show('e2', e2)
  call show('c1', c1); call show('c2', c2); call show('e3', e3); call show('t', t); call show('h', [lbound(h), h]); call show('o', [lbound(o), o])
  call show('x', [x%v, x%w, x%h]); call show('xq', [x%q%k, x%q%l]); call show('ma', ma); call show('mb', mb); call show('mt', mt)
  call show('mx', [mx%v, mx%w, mx%h]); call show('mq', [mx%q%k, mx%q%l]); call show('g', [(g(:, z), z = 1, 6)])
  call show('r', int(4*r)); call show('d', int(4*d)); call show('y', merge(1, 0, y))
  write (*, '(12a5)') s, u
  deallocate (mx%h)
contains
  elemental integer function seen(x)
    integer, intent(in) :: x
    seen = x + a(2) + da(3) + h(1) + t(4)
  end function
end subroutine"""
MAIN = """\
program main
use m
implicit none
integer :: w(6, 4)
integer, target :: v(12)"""


class Arrays:
    """Assignments of array expressions whose operands may be parts of the assigned variable."""

    INTEGERS = ("da", "db", "sa", "sb", "ta", "tb", "a", "b", "e1", "e2", "e3", "c1", "c2", "t", "p", "q", "h", "ma", "mb",
                "mt", "x%v", "x%w", "x%h", "mx%v", "mx%h", "x%q%k", "x%q%l", "mx%q%l")

    # The names in a group can have elements in common, by EQUIVALENCE and COMMON or through pointers.
    RELATED = (("e1", "e2"), ("e3", "c1", "c2"), ("p", "q", "t", "ta", "tb", "mt"))
    # The variables that a function reads on its own.
    READ = {"shifted": ("ma", "mt", "mx%v"), "seen": ("a", "da", "h", "t")}

    def __init__(self, rnd: random.Random):
        self.rnd = rnd
        names = rnd.choice((self.INTEGERS, rnd.choice(self.RELATED)))
        self.favorites = rnd.sample(names, min(3, len(names)))

    def pick(self, *weighted: tuple[int, Callable[[], str] | str]) -> str:
        found = self.rnd.choices([f for _, f in weighted], [n for n, _ in weighted])[0]
        return found if isinstance(found, str) else found()

    def number(self, value: int) -> str:
        """An integer with this value: `i` is 2, `j` is 3, and `n` is 6."""
        name, known = self.rnd.choice((("i", 2), ("j", 3), ("n", 6)))
        offset = value - known
        return self.pick((4, str(value)), (3, f"{name}{offset:+d}" if offset else name))

    def section(self, count: int, is_longer: bool = False) -> str:
        """A subscript that selects `count` of the first 6 elements, or of 6 if there are no more."""
        step = self.rnd.choice([s for s in (1, 1, 1, 2, -1, -2) if abs(s) * (count - 1) < SIZE])
        low = self.rnd.randint(1, SIZE - abs(step) * (count - 1))
        ends = [low, low + abs(step) * (count - 1)]
        first, last = ends if step > 0 else ends[::-1]
        if count == SIZE and step == 1 and not is_longer and self.rnd.random() < 0.7:
            return ":"
        bounds = f"{self.number(first)}:{self.number(last)}"
        return bounds if step == 1 else f"{bounds}:{step}"

    def selected(self, name: str, count: int) -> str:
        is_longer = name in ("e1", "e2", "mt")
        if count == SIZE and not is_longer and self.rnd.random() < 0.5:
            return name
        section = self.section(count, is_longer)
        if name.count("%") == 2:
            variable, array, part = name.split("%")
            return f"{variable}%{array}({section})%{part}"
        return f"{name}({section})"

    def integers(self, count: int) -> str:
        """A variable or a part of one with `count` elements."""
        return self.pick(
            (6, lambda: self.selected(self.rnd.choice(self.favorites), count)),
            (3, lambda: self.selected(self.rnd.choice(self.INTEGERS), count)),
            (2, lambda: f"g({self.section(count)}, {self.number(self.rnd.randint(1, 6))})"),
            (1, lambda: f"g({self.number(self.rnd.randint(1, 6))}, {self.section(count)})"))

    def scalar(self) -> str:
        name = self.rnd.choice(self.favorites).replace("%q%", f"%q({self.number(self.rnd.randint(1, 6))})%")
        element = name if "%q(" in name else f"{name}({self.number(self.rnd.randint(1, 6))})"
        return self.pick((3, str(self.rnd.randint(-3, 9))), (2, element), (1, "j"))

    def value(self, count: int, depth: int) -> str:
        """An integer expression with `count` elements."""
        if depth == 0:
            constant = lambda: self.selected(self.rnd.choice(("c3", "c4")), count)
            return self.pick((6, lambda: self.integers(count)), (1, constant))
        part = lambda: self.value(count, self.rnd.randrange(depth))
        other = lambda: self.pick((3, part), (2, self.scalar))
        subscripts = lambda: ", ".join(str(self.rnd.randint(1, 6)) for _ in range(count))
        listed = lambda: self.pick(
            (1, lambda: f"{self.rnd.choice(('b', 'ma', 't'))}([{subscripts()}])"),
            (1, lambda: f"[{', '.join(self.scalar() for _ in range(count))}]"))
        return self.pick(
            (8, lambda: f"{part()} {self.rnd.choice('+-')} {other()}"),
            (3, lambda: f"({other()}) * ({part()})"),
            (2, lambda: f"(-({part()}))"),
            (2, lambda: f"{self.rnd.choice(('max', 'min'))}({part()}, {other()})"),
            (2, lambda: f"merge({part()}, {other()}, {self.condition(count, 0)})"),
            (2, lambda: f"{self.rnd.choice(('twice', *self.READ))}({part()})"),
            (2, lambda: f"int({self.reals(count, depth - 1)})"),
            (1, lambda: f"turned({part()})"),
            (1, lambda: f"cshift({part()}, 1)"),
            (2, lambda: listed() if count else part()),
            (1, lambda: f"{part()} + sum({part()})"),
            (1, lambda: f"iand({part()}, {other()})"))

    def reals(self, count: int, depth: int) -> str:
        if depth <= 0:
            return self.selected(self.rnd.choice("rd"), count)
        part = lambda: self.reals(count, self.rnd.randrange(depth))
        return self.pick(
            (4, lambda: f"{part()} {self.rnd.choice('+-')} {part()}"),
            (2, lambda: f"{self.rnd.choice(('0.5d0', '2', 'i'))} * ({part()})"),
            (2, lambda: f"abs({part()})"),
            (2, lambda: f"real({self.value(count, depth - 1)}, 8)"))

    def condition(self, count: int, depth: int) -> str:
        return self.pick(
            (3, lambda: f"{self.value(count, depth)} {self.rnd.choice(('>', '<=', '=='))} {self.scalar()}"),
            (1, lambda: self.selected("y", count)),
            (1, lambda: f".not. {self.selected('y', count)}"))

    def texts(self, count: int) -> str:
        one = lambda: self.selected(self.rnd.choice("su"), count)
        section = lambda: self.selected(self.rnd.choice("su"), count) if count < SIZE else self.rnd.choice(("s(:)", "u(6:1:-1)"))
        return self.pick(
            (2, one),
            (2, lambda: f"{section()}(2:3)"),
            (2, lambda: f"{one()} // {one()}"),
            (1, lambda: f"'<' // {one()}"),
            (1, lambda: f"s({self.number(self.rnd.randint(1, 6))}) // {one()}"),
            (1, lambda: f"adjustr({one()})"),
            (1, lambda: f"merge({one()}, {one()}, {self.condition(count, 0)})"))

    def read_by_function(self, count: int) -> str:
        reader = self.rnd.choice(tuple(self.READ))
        return f"{self.selected(self.rnd.choice(self.READ[reader]), count)} = {{{reader}({self.value(count, 1)})}}"

    def columns(self, count: int) -> str:
        """An assignment to a column of `g`, mostly from the same one with its number in another form."""
        k = self.rnd.randint(1, 6)
        others = [self.rnd.choice((k, k, self.rnd.randint(1, 6))) for _ in range(2)]
        columns = [f"g({self.section(count)}, {self.number(n)})" for n in (k, *others)]
        return f"{columns[0]} = {{{columns[1]} - {self.rnd.choice((columns[2], '1'))}}}"

    def store(self, count: int, depth: int) -> str:
        return self.pick(
            (8, lambda: f"{self.integers(count)} = {{modulo({self.value(count, depth)}, 97)}}"),
            (3, lambda: f"{self.integers(count)} = {{{self.integers(count)}}}"),
            (2, lambda: self.columns(count)),
            (2, lambda: self.read_by_function(count)),
            (2, lambda: f"{self.selected(self.rnd.choice('rd'), count)} = {{{self.reals(count, depth)}}}"),
            (1, lambda: f"{self.selected('y', count)} = {{{self.condition(count, depth)}}}"),
            (1, lambda: f"{self.selected(self.rnd.choice('su'), count)} = {{{self.texts(count)}}}"))

    def statement(self) -> str:
        count, depth = self.rnd.choice((6, 6, 5, 4, 3, 2, 0)), self.rnd.randint(1, 3)
        # The sections need the shape of all arrays but `o`.
        whole, size = self.rnd.choice((("h", SIZE), ("o", count), ("x%h", SIZE)))
        permuted = ", ".join(map(str, self.rnd.sample(range(1, 7), count)))
        selector = self.rnd.choice(("a", "b", "h", "ma", "x%v", "c1"))
        return self.pick(
            (12, lambda: self.store(count, depth)),
            (4, lambda: f"where ({{{self.condition(count, 1)}}}) {self.store(count, depth)}"),
            (1, lambda: f"where ({{{self.condition(count, 1)}}})\n  {self.store(count, depth)}\n"
                        # gfortran evaluates both branches first if each has one assignment.
                        f"elsewhere\n  {self.store(count, depth)}\n  {self.store(count, depth)}\nend where"),
            (3, lambda: f"{whole} = {{modulo({self.value(size, depth)}, 97)}}"),
            (1, lambda: f"{whole} = {{{whole} + {self.scalar()}}}"),
            (1, lambda: f"b([{permuted}]) = {{modulo({self.value(count, depth)}, 97)}}" if count else "continue"),
            (1, lambda: f"x%q({self.section(count)}) = {{x%q({self.section(count)})}}"),
            (1, lambda: f"associate (z => {selector})\n  z({self.section(count)}) = {{{selector}({self.section(count)}) "
                        f"+ z({self.section(count)})}}\nend associate"),
            (1, lambda: f"g({self.section(count)}, :) = {{g({self.section(count)}, {self.section(6)}) + 1}}"),
            (1, lambda: f"{self.rnd.choice('pq')} => {self.target()}"))

    def target(self) -> str:
        return self.rnd.choice(("t", "t(6:1:-1)", "ta", "tb", "mt(1:6)", "mt(3:8)", "mt(8:3:-1)"))


@topic("arrays")
def arrays(rnd: random.Random) -> Program:
    """Assignments of array expressions, with operands that are parts of the assigned
    variable or reach it by another name, with `where`, and to allocatable variables."""
    items = []
    for k in range(12):
        write = Arrays(rnd)
        # A dummy argument that is a target may be a part of another.
        first, second = rnd.choice((("v(1:6)", "v(7:12)"), ("v(1:6)", "v(1:6)"), ("v(1:6)", "v(3:8)"), ("v(8:3:-1)", "v(1:6)")))
        actuals = rnd.choice(("w(:, 1), w(:, 2), w(:, 3), w(:, 4)", "w(:, 4), w(:, 2), w(6:1:-1, 3), w(:, 1)"))
        items.append(Item(
            HEAD.format(id=k, other=rnd.randint(1, 6), p=write.target(), q=write.target()),
            tuple("\n".join("  " + line for line in write.statement().split("\n")) for _ in range(rnd.randint(2, 7))),
            TAIL,
            f"write (*, '(a)') 's{k}'\ncall s{k}(2, 3, 6, {actuals}, {first}, {second})"))
    return Program(ARRAYS, MAIN, tuple(items))


def seeds_of(args: argparse.Namespace) -> list[tuple[str, int]]:
    return [(name, seed) for name in args.topics or TOPICS for seed in range(args.start, args.start + args.count)]


def fuzz(args: argparse.Namespace, work: Path) -> int:
    counts = {"same": 0, "skipped": 0, "different": 0}

    def one(job: tuple[str, int]) -> tuple[str, int, Difference | str | None]:
        name, seed = job
        own = work / f"{name}_{seed}"
        own.mkdir()
        check = Check(args, own / "program.f90")
        try:
            found = check.difference(TOPICS[name](random.Random(f"{name}-{seed}")))
        except Skipped as why:
            return name, seed, str(why)
        return name, seed, reduced(check, found, 2) if found and args.reduce else found

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for name, seed, found in pool.map(one, seeds_of(args)):
            kind = "different" if isinstance(found, Difference) else "skipped" if found else "same"
            counts[kind] += 1
            if kind == "skipped" and counts[kind] <= args.show:
                print(f"{name} {seed}: skipped: {found}")
            if isinstance(found, Difference):
                keep = Path(args.keep)
                keep.mkdir(parents=True, exist_ok=True)
                saved = keep / f"{name}_{seed}.f90"
                saved.write_text(found.program.text)
                if counts[kind] <= args.show:
                    print(f"{name} {seed}: {found.what}\n  {saved}")
                    if args.reduce:
                        print("\n".join(s for item in found.program.items for s in item.statements))
    print(", ".join(f"{n} {kind}" for kind, n in counts.items()))
    return 1 if counts["different"] or not counts["same"] else 0


def described() -> str:
    return "\n".join(f"  {name}: {' '.join((make.__doc__ or '').split())}" for name, make in TOPICS.items())


def self_test() -> None:
    for name, make in TOPICS.items():
        first, again = (make(random.Random(f"{name}-0")).text for _ in range(2))
        assert first == again, f"{name}: a seed has two programs"
        assert first.isascii() and "end program" in first


def main() -> int:
    parser = argparse.ArgumentParser(
        description=(__doc__ or "") % {"topics": described()}, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("topics", nargs="*", metavar="topic", help="all without one")
    parser.add_argument("--badc", default="target/release/badc")
    parser.add_argument("--gfortran", default=os.environ.get("BADC_GFORTRAN_REFERENCE", "gfortran"))
    parser.add_argument("--start", type=int, default=0, help="the first seed")
    parser.add_argument("--count", type=int, default=20, help="programs of each topic")
    parser.add_argument("--jobs", type=int, default=max(1, (os.cpu_count() or 2) // 2))
    parser.add_argument("--keep", default="target/fortran_fuzz", help="for the programs that differ")
    parser.add_argument("--show", type=int, default=3, help="differences to print")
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
            print(TOPICS[name](random.Random(f"{name}-{seed}")).text)
        return 0
    if not os.environ.get(capped.INSIDE):
        return capped.run([sys.executable, *sys.argv], capped.MAX_GIB, capped.MAX_SECONDS)
    args.badc = str(Path(args.badc).resolve())
    with tempfile.TemporaryDirectory(prefix="fortran_fuzz") as work:
        return fuzz(args, Path(work).resolve())


if __name__ == "__main__":
    sys.exit(main())
