#!/usr/bin/env python3
"""The tests and the examples of std, compiled by badc and run with its library.

  tests     std's own tests of `alloc` and `core`, the crates `alloctests` and `coretests` in
            its sources. Each file of them becomes a program with `--rust-test`. Many tests use
            what only a nightly compiler has, so an item with an error is taken out, until the
            rest of the file compiles.
  examples  the examples in std's documentation that need no feature, many in one program: they
            have to compile, and to end as the documentation says

The sources and the documentation are the components `rust-src` and `rust-docs` of a toolchain,
by default of the active one (`--sysroot`). That can be newer than the version that the library
follows, which `--rustc` has: what this one rejects or does in the same way is no difference.

These fail the run: a test that fails, an example that does not do what it should, and an item
that was taken out though std has what it lacks without a feature. `KNOWN` has the ones that show
no error of badc. `--badc-home` names the library of a badc that is not installed. The run and all
its processes have the limits of `capped.py` for memory and time.
"""
from __future__ import annotations

import argparse
import collections
import concurrent.futures
import dataclasses
import html
import os
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.parse
from pathlib import Path

import capped

COMPILE_SECONDS, RUN_SECONDS = 300, 60
LEVELS = ["-O0", "-O"]
# Tests, errors, and pages that show nothing wrong in badc, by the reason.
KNOWN = {name: why for why, names in {
    "which conversions reuse an allocation is not documented": [
        "collections::binary_heap::test_in_place_iterator_specialization", "cow_str::check_cow_clone_from",
        "c_str2::test_c_str_clone_into", "vec_deque::test_collect_from_into_iter_keeps_allocation"],
    "a searcher can split what does not match in any way": [
        "str::pattern::str_searcher_multibyte_haystack::fwd", "str::pattern::str_searcher_multibyte_haystack::bwd"],
    "the `Borrow` breaks its contract": [
        "str::test_join_inconsistent_borrow_shrink", "str::test_join_inconsistent_borrow_grow"],
    "which functions of an iterator or a value std calls is not documented": [
        "iter::traits::iterator::iter_try_collect_uses_try_fold_not_next",
        "iter::traits::iterator::test_iterator_min_max_by_key_use_lt",
        "iter::traits::iterator::test_iterator_min_max_use_ord_min_max",
        "iter::adapters::step_by::test_iterator_step_by_nth_overflow",
        "iter::adapters::step_by::test_iterator_step_by_nth_overflow_on_none"],
    "nothing is promised after a panic": ["iter::adapters::zip::test_nested_zip_panic_safety"],
    "it is about an unstable item, which can change": [
        "io::read_buf_data_and_error_buf", "io::util::empty_reads",
        "ascii_char::test_extend", "iter::range::test_ascii_char_range", "clone::test_const_clone",
        "num::nonzero::test_nonzero_from_int_on_err", "hint::select_unpredictable_drop", "intrinsics::fallback_cma",
        "iter::adapters::map_windows::test_too_large_array_size", "iter::adapters::skip::test_skip_unfused_advance_by",
        "iter::adapters::step_by::test_iterator_step_by_size_hint", "net::ip_addr::ipv4_properties",
        "net::ip_addr::ipv6_properties", "arc::Rc", "can't compare `&IntErrorKind` with `IntErrorKind`",
        "mismatched types: expected `&T`, found `&Value`"],
    "badc has no lints": ["attribute.deny.html", "attribute.warn.html"],
}.items() for name in names}
# These compare `usize::MAX` values without a size one by one, which only ends if no loop is left.
ENDLESS = ["_max_range_"]
# In the place of a macro that only std can use.
CONST_ASSERT = "macro_rules! const_assert { ($holds:expr, $text:expr, $($rest:tt)*) => { assert!($holds, $text) }; }\n"
# What the errors say that only code for a nightly compiler has.
NIGHTLY = re.compile(
    r"is private$|use of unstable|not yet stable as a const fn|cannot call non-const"
    r"|cannot be evaluated at compile-time|expected expression, found keyword `const`|unresolved import `test`")
MISSING = re.compile(
    r"(?:no [\w ]+ named|unresolved import|cannot find [\w ,]+?) `(?:[^`]*::)?(\w+)`"
    r"|the trait bound `.*: (?:\w+::)*(\w+)(?:<.*>)?` is not satisfied")
DECLARED = re.compile(
    r"\b(?:(?:fn|struct|enum|union|trait|const|static|mod|type|macro_rules!) (\w+)|impl(?:<.*?>)? .*\bfor (\w+))")
ITEM = re.compile(
    r"(\s*)(?:pub(?:\(\w+\))? )?(?:(?:const |async |unsafe |extern \"C\" )*(?:fn|impl|trait)\b"
    r"|(?:const|static)(?: mut)? \w+: |(?:struct|enum|union|use|type|extern) |(mod) )")
MACRO = re.compile(r"(\s*)(\w+)! ?\w* ?[({]")


@dataclasses.dataclass
class Tools:
    badc: str
    home: str
    rustc: list[str]
    work: Path

    def run(self, command: list, seconds: int, where: Path | None = None) -> subprocess.CompletedProcess:
        environment = {**os.environ, **({"BADC_HOME": self.home} if self.home else {})}
        try:
            return subprocess.run([str(c) for c in command], capture_output=True, text=True, errors="replace",
                                  timeout=seconds, env=environment, stdin=subprocess.DEVNULL, cwd=where)
        except subprocess.TimeoutExpired:
            return subprocess.CompletedProcess(command, 124, "", "it does not end")

    def compile(self, source: Path, program: Path, *options: str) -> str:
        """The messages of badc. It worked if the program is there."""
        program.unlink(missing_ok=True)
        result = self.run([self.badc, *options, source, "-o", program], COMPILE_SECONDS)
        return result.stdout + result.stderr


def errors_in(messages: str) -> list[tuple[str, int, str]]:
    """The files, lines, and texts of badc's errors."""
    found = re.findall(r"^(\S+?):(\d+):\d+: error: (.*)$", messages, re.M)
    return [(file, int(line) - 1, text) for file, line, text in found]


# The tests.


def item_around(lines: list[str], at: int) -> tuple[int, int]:
    """The first and the last line of the smallest item with the line `at`. The sources are formatted:
    an item ends where the next line with its indentation closes a bracket."""

    def end_of(first: int, indentation: str) -> int:
        if re.search(r"(;|\})\s*(//.*)?$", lines[first]) and lines[first].count("{") == lines[first].count("}"):
            return first
        # `) -> T {`, and `) -> T` ahead of `where` or `{`, belong to the head of a function.
        is_end = re.compile(re.escape(indentation) + r"([}\]]|\)(?!.*\n\s*(where$|\{$)))(?!.*[({\[]\n)")
        numbers = range(first + 1, len(lines))
        return next((n for n in numbers if is_end.match("\n".join([*lines[n : n + 2], ""]))), first)

    def around(kind: re.Pattern, numbers: range) -> tuple[int, int, re.Match] | None:
        found = ((n, kind.match(lines[n])) for n in numbers)
        ends = ((n, end_of(n, start[1]), start) for n, start in found if start)
        return next((item for item in ends if item[1] >= at), None)

    found = around(ITEM, range(at, -1, -1))
    if not found or found[2][2]:
        # The call of a macro is an item, but no call inside of that.
        found = around(MACRO, range(found[0] + 1 if found else 0, at + 1)) or found
    if not found:
        return at, at
    first, last, _ = found
    indentation = re.match(r"\s*", lines[first])[0]
    while first and re.match(re.escape(indentation) + r"(#\[|//|\)+\])", lines[first - 1]):
        first -= 1
        while not re.match(re.escape(indentation) + r"(#\[|//)", lines[first]):
            first -= 1
    return first, last


def take_out(text: str, errors: list[tuple[int, str]]) -> tuple[str, list[tuple[str, str]]]:
    """The text without the items at the errors, and these: what each declares, and its error. Only
    the name goes from a list of imports."""
    lines, gone, taken = text.split("\n"), set(), []
    for at, why in errors:
        first, last = item_around(lines, at)
        name = re.match(r"unresolved import `(?:.*::)?(\w+)`", why)
        in_list = re.compile(rf"[{{,]\s*{name[1]}\b|^\s*{name[1]}," if name else "(?!)")
        listed = [n for n in range(first, last + 1) if in_list.search(lines[n])]
        if listed:
            own = re.compile(rf"\b{name[1]}\b(?!::)(?: as (\w+))?\s*,?\s*")
            taken.append((own.search(lines[listed[0]])[1] or name[1], why))
            lines[listed[0]] = own.sub("", lines[listed[0]], count=1)
        elif first not in gone:
            code = [line for line in lines[first : last + 1] if not re.match(r"\s*(//|#\[)", line)]
            declared = DECLARED.search("\n".join(code))
            taken.append((declared[1] or declared[2] if declared else code[0].strip(), why))
            gone.update(range(first, last + 1))
    return "\n".join(line for n, line in enumerate(lines) if n not in gone), taken


def stable_names(library: Path, version: tuple[int, int]) -> set[str]:
    """The names that std has declared without a feature since `version`, and none with one."""
    marks = collections.defaultdict(set)
    declared = re.compile(r"\s*(?:pub |const |unsafe |async |auto |macro )*"
                          r"(?:fn|struct|enum|union|trait|mod|type|static|const|macro|macro_rules!) (\w+)")
    for source in (path for part in ("core", "alloc", "std") for path in (library / part / "src").rglob("*.rs")):
        mark = None
        for line in source.read_text(encoding="utf-8").split("\n"):
            if found := re.match(r"\s*#\[(unstable|stable)\((?:.*since = \"(\d+)\.(\d+))?", line):
                is_known = found[1] == "stable" and (int(found[2] or 1), int(found[3] or 0)) <= version
                mark = "stable" if is_known else "unstable"
            elif mark and (found := declared.match(line)):
                marks[found[1]].add(mark)
                mark = None
    return {name for name, all_ in marks.items() if all_ == {"stable"}}


class Suite:
    """One of the crates with tests, in a copy that loses the items with errors."""

    def __init__(self, tools: Tools, library: Path, crate: str):
        self.tools, self.crate, self.folder = tools, crate, tools.work / crate / "tests"
        shutil.copytree(library / crate, tools.work / crate, copy_function=shutil.copyfile)
        for source in self.folder.rglob("*.rs"):
            source.write_text(source.read_text(encoding="utf-8").replace("core::panic::const_assert!", "const_assert!"))
        self.root = (self.folder / "lib.rs").read_text(encoding="utf-8")
        self.files = [name for name in re.findall(r"^(?:pub )?mod (\w+);", self.root, re.M) if name != "testing"]
        self.options = ["--edition", "2024", "--rust-test", "--crate-name", crate]
        for source in sorted((library / "vendor").glob("rand*")):
            name = source.name.rsplit("-", 1)[0]
            self.options += ["--extern", f"{name}={source}/src/lib.rs", "--extern-edition", f"{name}:2021"]
        self.options += ["--extern-cfg", 'rand:feature="alloc"']

    def check(self, name: str, stable: set[str]) -> tuple[collections.Counter, list[str]]:
        """Runs the tests of the file `name`. Returns how many pass, fail, and were taken out, and what
        is wrong."""
        main, program = self.folder / f"one_{name}.rs", self.tools.work / f"{self.crate}-{name}"
        others = re.compile(r"^(?:#\[[^\n]*\]\n)*(?:pub )?mod (\w+);\n", re.M)
        text = others.sub(lambda found: found[0] if found[1] in (name, "testing") else "", self.root)
        text = re.sub(r"^(?=mod |pub mod )", lambda _: CONST_ASSERT, text, count=1, flags=re.M)
        main.write_text("#![allow(warnings)]\n" + text)
        taken: list[tuple[str, str]] = []
        for _ in range(60):
            messages = self.tools.compile(main, program, *self.options, LEVELS[0])
            if program.exists():
                break
            files = collections.defaultdict(list)
            for file, line, why in errors_in(messages):
                files[Path(file)].append((line, why))
            if not files or not all(file.is_relative_to(self.folder.parent) for file in files):
                return collections.Counter(), [f"{self.crate}/{name}: no program: {messages[:400]}"]
            for file, errors in files.items():
                text, gone = take_out(file.read_text(encoding="utf-8"), errors)
                file.write_text(text)
                taken += gone
        # What is left can use an item that was taken out, or be a part of the text for a macro.
        gone = re.compile("|".join([r"^unclosed|^no rules expected|^unexpected end",
                                    *(rf"\b{re.escape(item)}\b" for item, _ in taken)]))
        wrong, known = [], {test.rsplit("::", 1)[-1] for test in KNOWN}
        for item, why in taken:
            found = MISSING.search(why)
            lacks = found and next(filter(None, found.groups()))
            is_open = not NIGHTLY.search(why) and not gone.search(why) and why not in KNOWN and item not in known
            if is_open and (not lacks or lacks in stable):
                wrong.append(f"{self.crate}/{name}: `{item}` does not compile: {why}")
        counts = collections.Counter({"taken out": len(taken)})
        for level in LEVELS:
            if level != LEVELS[0]:
                messages = self.tools.compile(main, program, *self.options, level)
            if not program.exists():
                wrong.append(f"{self.crate}/{name} {level}: no program: {messages[:400]}")
                continue
            command = [program, "--test-threads", "2", *(f"--skip={name}" for name in ENDLESS)]
            result = self.tools.run(command, RUN_SECONDS * 4, self.tools.work)
            total = re.findall(r"^test result: .*? (\d+) passed; (\d+) failed", result.stdout, re.M)
            if not total:
                wrong.append(f"{self.crate}/{name} {level}: ends with {result.returncode}: {result.stderr[-300:]}")
            for passed, _ in total:
                counts[f"{level} passed"] += int(passed)
            for test in re.findall(r"^test (\S+)(?: - .*)? \.\.\. FAILED$", result.stdout, re.M):
                counts[f"{level} {'known' if test in KNOWN else 'failed'}"] += 1
                if test not in KNOWN:
                    why = re.search(rf"^thread '{re.escape(test)}'[^\n]*\n([^\n]*(?:\n +[^\n]*)*)", result.stdout, re.M)
                    wrong.append(f"{self.crate}/{name} {level}: {test}: {why[1] if why else 'failed'}")
        program.unlink(missing_ok=True)
        return counts, wrong


# The examples.


@dataclasses.dataclass
class Example:
    page: str
    text: str
    edition: str
    fails: bool
    panics: bool
    # Whether std's own run of its examples runs it, too.
    is_run: bool
    number: int = 0

    @property
    def is_alone(self) -> bool:
        """Whether it needs a crate of its own."""
        whole = r"#!\[(?!allow)|global_allocator|no_mangle|export_name|panic_handler|macro_export|\bcrate::|asm!"
        return self.fails or self.edition != "2024" or bool(re.search(whole, self.text))


def squeezed(text: str) -> str:
    """The text without spaces, comments, and the function that rustdoc puts around an example."""
    text = re.sub(r"//[^\n]*", "", text).replace("#![allow(unused)]", "")
    return re.sub(r"\s+", "", text).removeprefix("fnmain(){").removesuffix("}")


def fences(library: Path) -> dict[str, set[str]]:
    """The examples in the sources: the words behind the quotes of each."""
    found = {}
    for source in (path for part in ("core", "alloc", "std") for path in (library / part / "src").rglob("*.rs")):
        words, block = "", None
        for line in source.read_text(encoding="utf-8").split("\n"):
            comment = re.match(r"\s*//[/!] ?(.*)", line)
            text = comment[1] if comment else line
            if not text.strip().startswith("```"):
                if block is not None:
                    block.append(re.sub(r"^\s*#(?: |$)", "", text))
            elif block is None:
                words, block = text.strip()[3:], []
            else:
                found[squeezed("fn main() {" + "\n".join(block) + "}")] = set(re.split(r"[,\s]+", words))
                found[squeezed("\n".join(block))] = set(re.split(r"[,\s]+", words))
                block = None
    return found


def documented_examples(docs: Path, library: Path) -> list[Example]:
    known, seen = fences(library), {}
    pattern = re.compile(r'<div class="example-wrap([^"]*)">(?:(?!<div class="example-wrap).)*?'
                         r'class="test-arrow"[^>]*href="[^"?]*\?([^"]*)"', re.S)
    for page in sorted((docs / "std").rglob("*.html")):
        name = page.relative_to(docs / "std").as_posix()
        for kinds, query in pattern.findall(page.read_text(encoding="utf-8")):
            values = urllib.parse.parse_qs(html.unescape(query))
            text, edition = values["code"][0], values.get("edition", ["2015"])[0]
            words = known.get(squeezed(text))
            if "#![feature" in text or "ignore" in kinds or words and any(w.startswith("ignore") for w in words):
                continue
            # Those that work on files, the network, or processes only run if std's own run has them.
            is_local = not re.match(r"(fs|net|process|os|env|io|path|thread)/|index\.html", name)
            is_run = "no_run" not in words if words else is_local
            example = Example(name, text, edition, "compile_fail" in kinds, "should_panic" in kinds, is_run)
            seen.setdefault((text, kinds), example)
    for number, example in enumerate(seen.values()):
        example.number = number
    return list(seen.values())


class Batch:
    """Examples in the modules of one program, whose argument tells which one to run."""

    HEAD = ["#![allow(warnings)]", "use std::process::{ExitCode, Termination};",
            "fn show<T: Termination>(t: T) -> ExitCode { t.report() }"]

    def __init__(self, tools: Tools, examples: list[Example], level: str):
        self.tools, self.examples, self.level = tools, examples, level
        self.source = tools.work / f"examples{examples[0].number}{level}.rs"

    def write(self) -> list[int]:
        """Writes the program, and returns the line where each example starts, and then that of each call."""
        lines, starts, calls = list(self.HEAD), [], []
        for example in self.examples:
            text = re.sub(r"^\s*#!\[allow\([^\n]*\)\]$", "", example.text, flags=re.M)
            text = re.sub(r"^(\s*)((?:async )?fn main\(\))", r"\1pub \2", text, count=1, flags=re.M)
            starts.append(len(lines))
            lines += [f"mod e{example.number} {{", *text.split("\n"), "}"]
            calls.append(f'Some("{example.number}") => show(e{example.number}::main()),')
        lines += ["fn main() -> ExitCode { match std::env::args().nth(1).as_deref() {"]
        starts += range(len(lines), len(lines) + len(calls))
        lines += [*calls, "_ => ExitCode::FAILURE } }"]
        self.source.write_text("\n".join(lines) + "\n")
        return starts

    def differences(self) -> list[tuple[Example, str]]:
        """The examples that do not do what they should, also not in a program of their own."""
        program, failed = self.source.with_suffix(".exe"), []
        while self.examples:
            starts = self.write()
            messages = self.tools.compile(self.source, program, "--edition", "2024", self.level)
            if program.exists():
                break
            at = {max((n for n, start in enumerate(starts) if start <= line), default=0) % len(self.examples)
                  for _, line, _ in errors_in(messages)}
            failed += [self.examples.pop(n) for n in sorted(at or {0}, reverse=True)]
        failed += [example for example in self.examples
                   if example.is_run and ending(self.tools, [program, str(example.number)], example)]
        program.unlink(missing_ok=True)
        return [pair for example in failed for pair in check_alone(self.tools, example, self.level)]


def ending(tools: Tools, command: list, example: Example) -> str:
    """What is wrong with the end of a program."""
    with tempfile.TemporaryDirectory(dir=tools.work) as where:
        result = tools.run(command, RUN_SECONDS, Path(where))
    wanted = 101 if example.panics else 0
    return "" if result.returncode == wanted else f"ends with {result.returncode}: {result.stderr[-300:].strip()}"


def check_alone(tools: Tools, example: Example, level: str) -> list[tuple[Example, str]]:
    source = tools.work / f"example{example.number}{level}.rs"
    program = source.with_suffix(".exe")
    source.write_text(example.text)
    messages = tools.compile(source, program, "--edition", example.edition, level)
    why = ""
    if example.fails == program.exists():
        why = "compiles, and must not" if example.fails else messages[:300]
    elif example.is_run and not example.fails:
        why = ending(tools, [program], example)
    program.unlink(missing_ok=True)
    return [(example, why)] if why else []


def is_of_reference(tools: Tools, example: Example) -> bool:
    """Whether the reference does what the documentation says."""
    source = tools.work / f"reference{example.number}.rs"
    program = source.with_suffix(".exe")
    source.write_text(example.text)
    tools.run([*tools.rustc, "--edition", example.edition, "-Awarnings", source, "-o", program], COMPILE_SECONDS)
    if not program.exists() or example.fails:
        return example.fails and not program.exists()
    return not example.is_run or not ending(tools, [program], example)


def check_examples(tools: Tools, args: argparse.Namespace, docs: Path, library: Path) -> list[str]:
    examples = [e for e in documented_examples(docs, library) if not args.only or any(o in e.page for o in args.only)]
    alone = [e for e in examples if e.is_alone]
    joined = [e for e in examples if not e.is_alone]
    wrong = []
    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        for level in LEVELS:
            batches = [Batch(tools, joined[n : n + 60], level) for n in range(0, len(joined), 60)]
            work = [pool.submit(batch.differences) for batch in batches]
            work += [pool.submit(check_alone, tools, example, level) for example in alone]
            found = [pair for done in work for pair in done.result() if pair[0].page not in KNOWN]
            kept = [(e, why) for e, why in found if is_of_reference(tools, e)]
            print(f"examples {level}: {len(examples)}, {len(kept)} differ, "
                  f"{len(found) - len(kept)} as the reference", flush=True)
            wrong += [f"{e.page} {level}: {why}\n{e.text}" for e, why in kept]
    return wrong


def check_tests(tools: Tools, args: argparse.Namespace, library: Path) -> list[str]:
    version = tools.run([*tools.rustc, "--version"], RUN_SECONDS).stdout
    major, minor = re.search(r"(\d+)\.(\d+)", version).groups()
    stable, wrong, total = stable_names(library, (int(major), int(minor))), [], collections.Counter()

    def show(what: str, counts: collections.Counter) -> None:
        text = ", ".join(f"{kind} {n}" for kind, n in sorted(counts.items()) if n)
        print(f"{what}: {text or 'no tests'}", flush=True)

    with concurrent.futures.ThreadPoolExecutor(args.jobs) as pool:
        suites = [Suite(tools, library, crate) for crate in ("alloctests", "coretests")]
        work = {f"{suite.crate}/{name}": pool.submit(suite.check, name, stable)
                for suite in suites for name in suite.files if not args.only or name in args.only}
        for name, done in work.items():
            counts, found = done.result()
            show(name, counts)
            total += counts
            wrong += found
    show(f"tests, {len(work)} files", total)
    return wrong


def self_test() -> None:
    lines = ["#[test]", "fn a() {", "    let x = 1;", "    x.b();", "}", "", "mod m {", "    #[cfg(any(", "        x,",
             "    ))]", "    fn c() {", "        d();", "    }", "}", "use e::{F, G};"]
    assert item_around(lines, 3) == (0, 4) and item_around(lines, 11) == (7, 12) and item_around(lines, 6) == (6, 13)
    calls = ["mod m {", "    test! {", "        a(", "            const { b },", "        );", "    }", "}"]
    assert item_around(calls, 3) == (1, 5) and item_around(calls, 0) == (0, 6)
    heads = ["fn f<T>(", "    a: T,", ") -> T {", "    a", "}", "fn g(", "    a: u8,", ") -> u8", "where"]
    heads += ["    u8: Copy,", "{", "}"]
    assert item_around(heads, 3) == item_around(heads, 0) == (0, 4) and item_around(heads, 6) == (5, 11)
    parts = ["fn f() {", "    impl A for B {", "        c", "    }", "    {", "        d", "    }", "}"]
    assert item_around(parts, 2) == (1, 3) and item_around(parts, 5) == (0, 7)
    errors = [(3, "no method named `b` found"), (14, "unresolved import `e::F`")]
    text, taken = take_out("\n".join(lines), errors)
    assert text.split("\n") == [*lines[5:14], "use e::{G};"], text
    assert taken == [("a", "no method named `b` found"), ("F", "unresolved import `e::F`")], taken
    assert take_out("use a::{B as C, D};", [(0, "unresolved import `a::B`")])[0] == "use a::{D};"
    assert take_out("use a::B::{B, D};", [(0, "unresolved import `a::B::B`")])[0] == "use a::B::{D};"
    for why, name in (("no method named `b` found for `X`", "b"), ("cannot find type `a::B` in this scope", "B"),
                      ("the trait bound `Vec<u8>: x::Y<u8>` is not satisfied", "Y"), ("unresolved import `a::c`", "c")):
        found = MISSING.search(why)
        assert found and name in found.groups(), why
    assert squeezed("#![allow(unused)]\nfn main() {\n    a(); // b\n}") == squeezed("a();\n") == "a();"
    example = Example("p", "fn main() { assert!(true); }", "2024", False, False, True, 7)
    with tempfile.TemporaryDirectory() as folder:
        batch = Batch(Tools("badr", "", ["rustc"], Path(folder)), [example], "-O")
        assert batch.write() == [3, 7] and "mod e7 {\npub fn main()" in batch.source.read_text()
    print("rust_std_tests.py self-test ok")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("part", nargs="?", choices=["tests", "examples"], help="one of those above (default: both)")
    parser.add_argument("only", nargs="*", metavar="NAME", help="the files with tests, or parts of the names of pages")
    parser.add_argument("--badc", default="badr", help="the compiler, with the Rust frontend")
    parser.add_argument("--badc-home", default="", help="the folder with its library")
    parser.add_argument("--rustc", default=os.environ.get("BADC_RUST_REFERENCE", "rustc"))
    parser.add_argument("--sysroot", help="the toolchain with the sources and the documentation")
    parser.add_argument("--keep", metavar="FOLDER", help="a new folder for the tests as they were compiled")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--gib", type=float, default=capped.MAX_GIB, help="the limit for memory")
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not args.inside:
        return capped.run([sys.executable, __file__, "--inside", *sys.argv[1:]], args.gib, 3600)
    if not args.sysroot:
        found = subprocess.run(["rustc", "--print", "sysroot"], capture_output=True, text=True, check=True)
        args.sysroot = found.stdout.strip()
    library, docs = Path(args.sysroot) / "lib/rustlib/src/rust/library", Path(args.sysroot) / "share/doc/rust/html"
    for folder, component in ((library / "alloctests", "rust-src"), (docs / "std", "rust-docs")):
        if not folder.is_dir():
            sys.exit(f"rust_std_tests.py: no {folder}: `rustup component add {component}`, or --sysroot")
    wrong = []
    with tempfile.TemporaryDirectory(prefix="rust_std_tests") as folder:
        if args.keep:
            folder = args.keep
            Path(folder).mkdir(parents=True)
        tools = Tools(shutil.which(args.badc) or args.badc, args.badc_home, args.rustc.split(), Path(folder).resolve())
        if args.part != "examples":
            wrong += check_tests(tools, args, library)
        if args.part != "tests":
            wrong += check_examples(tools, args, docs, library)
    for text in wrong:
        print(f"--- {text}")
    return int(bool(wrong))


if __name__ == "__main__":
    sys.exit(main())
