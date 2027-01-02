#!/usr/bin/env python3
"""Make badc-share-<tag>.tar.gz, the files of a release's packages that do not depend on the processor.

    python3 scripts/package_share.py --tag v0.7.0 --badx ./badx --out out
    python3 scripts/package_share.py --self-test

`man1/` has the manual page, made from what `badx --help` prints, and `examples/` the small program
of each language, the benchmark kernels, and the playground's examples, as they are at the tag. The
README files of the examples give the commands that build them. Each command is run with `badx`, and
one that fails stops the script.
"""

from __future__ import annotations

import argparse
import collections
import gzip
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from build_drivers import DRIVERS

REPO_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO_ROOT / "tests/perf"))
from frontend_bench import CASES, SUFFIX  # noqa: E402

LANGUAGES = {
    "asm": "Assembly", "c": "C", "c3": "C3", "fortran": "Fortran", "hare": "Hare", "modula2": "Modula-2",
    "rust": "Rust", "zig": "Zig",
}
# For each kind of binary that the playground builds: the options, and the suffix of the output.
KINDS = {
    "exe": ([], ".out"),
    "shared": (["--shared"], ".so"),
    "macos-bundle": (["-bundle"], ".bundle"),
    "freestanding": (["--freestanding", "--entry=_start"], ".elf"),
    "win-gui": (["-mwindows"], ".exe"),
    "win-driver": (["--subsystem=driver", "--entry=DriverEntry"], ".sys"),
    "efi-app": (["--subsystem=efi_application", "--entry=efi_main"], ".efi"),
}
PERF_OPTIONS = {"modula2": ["--m2-no-checks", "--m2-dialect=gm2-iso", "-Dbench=Kernel__bench", "-I", "perf/modula2"],
                "hare": ["-DHARE"]}


def split_option(line: str, column: int) -> tuple[str, str]:
    """An option and the start of its description, which begins at `column` if the option leaves room."""
    if line[column - 1:column] == " " and line[column:column + 1].strip():
        return line[:column].strip(), line[column:].strip()
    return line.strip(), ""


def parse_help(text: str) -> tuple[str, list[tuple[str, list]]]:
    """The usage lines, and the blocks after them: paragraphs, and headings with their options.

    An option is its spellings and its description."""
    usage, _, rest = text.partition("\n\n")
    blocks = []
    for block in re.split(r"\n\n+", rest.strip("\n")):
        lines = block.splitlines()
        indented = next((i for i, line in enumerate(lines) if line.startswith(" ")), len(lines))
        heading = " ".join(lines[:indented])
        indents = collections.Counter(len(line) - len(line.lstrip()) for line in lines[indented:])
        column = max((indent for indent in indents if indent > 8), key=indents.__getitem__, default=0)
        options: list[tuple[list[str], list[str]]] = []
        for line in lines[indented:]:
            indent = len(line) - len(line.lstrip())
            if indent > 8:
                options[-1][1].append(line.strip())
                continue
            option, description = split_option(line, column)
            # An option without a description shares that of the next one.
            if not options or options[-1][1]:
                options.append(([], []))
            options[-1][0].append(option)
            if description:
                options[-1][1].append(description)
        blocks.append((heading, options))
    return usage, blocks


def roff(text: str) -> str:
    text = text.replace("\\", "\\e").replace("-", "\\-")
    text = re.sub(r"`([^`]+)`", r"\\fB\1\\fR", text)
    return "\\&" + text if text[:1] in (".", "'") else text


def man_page(help_text: str, version: str, date: str) -> str:
    usage, blocks = parse_help(help_text)
    words = usage.split() + [word for heading, options in blocks for word in heading.split() + [
        word for option, description in options for word in " ".join(option + description).split()]]
    assert words == help_text.split(), "the manual page would leave out a part of the help"
    links = [name for name in DRIVERS if name != "badx"]
    out = [
        f'.TH BADX 1 "{date}" "badc {version}" "User Commands"',
        ".SH NAME", f"badx, {', '.join(links)} \\- "
        "compilers for C, C3, Fortran, Hare, Modula\\-2, Rust, and Zig, with an assembler and a linker",
        ".SH SYNOPSIS", ".nf", *(roff(line[7:]) for line in usage.splitlines()), ".fi",
        ".SH DESCRIPTION",
        roff("The name of each input selects its language. The packages install one compiler for all languages, "
             "`badx`; the other names are links to it and take the same options and inputs. The release archives "
             "with these names hold compilers for C and at most one other language."),
        ".PP",
        roff("Each of the commands also builds from assembly, alone or together with sources in other languages, "
             "objects, and archives, for all targets but WebAssembly. A `.s` file is assembled as it is, and a `.S` "
             "file is preprocessed first; `-x assembler` and `-x assembler-with-cpp` select the same for files with "
             "other names and for the standard input. The syntax is that of GNU as: on x86-64 AT&T's, or Intel's "
             "after `.intel_syntax noprefix`. With `-S`, the output is a listing to read, and not a source that can "
             "be assembled."),
    ]
    for heading, options in blocks:
        if not options:
            out += [".PP", roff(heading)]
            continue
        if ".SH OPTIONS" not in out:
            out.append(".SH OPTIONS")
        out.append(f'.SS "{roff(heading.rstrip(":"))}"')
        for spellings, description in options:
            for i, spelling in enumerate(spellings):
                out += [".TQ" if i else ".TP", f"\\fB{roff(spelling)}\\fR"]
            if description:
                out.append(roff(" ".join(description)))
    out += [
        ".SH ENVIRONMENT", ".TP", "\\fBBADC_HOME\\fR",
        roff("The tree of headers and libraries that `--install` writes, and that a build reads instead of the "
             "built-in ones."),
        ".TP", "\\fBHAREPATH\\fR", roff("The directories with Hare's modules, as for `hare`."),
        ".SH FILES", ".TP", "\\fI<prefix>/share/badc/examples\\fR", "Programs in each language.",
        ".SH EXAMPLES", ".nf", roff("badx -O hello.rs -o hello && ./hello"), roff("badx --jit hello.zig"),
        roff("badx -O --target=windows-x64 hello.c -o hello.exe"), roff("badx main.c sum.S -o sum"),
        roff("badx --target=linux-aarch64 --freestanding --entry=_start start.s -o start"), ".fi",
        ".SH SEE ALSO", "https://badc.dev/",
    ]
    return "\n".join(out) + "\n"


def sources(folder: Path, language: str) -> list[Path]:
    """The files of a program that the command names: those that no other one includes or imports."""
    files = sorted(path for path in folder.iterdir() if path.suffix not in (".h", ".def", ".glsl"))
    if language in ("rust", "zig"):
        text = "\n".join(path.read_text() for path in files)
        files = [path for path in files if path.suffix not in (".rs", ".zig") or not re.search(
            rf'@import\("{re.escape(path.name)}"\)|^\s*(pub )?mod {path.stem};', text, re.MULTILINE)]
    return files


def example_commands(root: Path, example: dict, name: str, language: str) -> list[list[str]]:
    """The commands that build an example of the playground, from the folder `root` with all of them."""
    kind, suffix = KINDS[example.get("binaryKind", "exe")]
    if example.get("target", "").startswith("windows") and suffix == ".out":
        suffix = ".exe"
    flags = example.get("flagsByLang", {}).get(language, example["flags"]).split()
    target = [f"--target={example['target']}"] if "target" in example else []
    files = [path.relative_to(root).as_posix() for path in sources(root / name / language, language)]
    if language == "modula2":
        flags += ["-I", f"{name}/{language}"]
    if name.startswith("gfx-"):
        return [["badx", *flags, "-DPG_HEADLESS_ONLY=1", "-I", "libplayground", *files,
                 "libplayground/libplayground.c", "-lm", "-o", name + suffix]]
    if "--track-pointers" in flags:
        return [["badx", "--interp", *flags, *files]]
    if example["mode"] == "asm":
        return [["badx", *target, "-S", *flags, *files, "-o", name + ".s"]]
    # The options for Hare and the runtime of Rust are for programs, so the link is a command of its own.
    if (language, suffix) in (("hare", ".so"), ("hare", ".bundle"), ("rust", ".elf")):
        return [["badx", *target, *flags, "-c", *files, "-o", name + ".o"],
                ["badx", *target, *kind, name + ".o", "-o", name + suffix]]
    return [["badx", *target, *kind, *flags, *files, "-o", name + suffix]]


def add_playground(tree: Path, folder: Path) -> list[list[list[str]]]:
    """Copy the playground's examples and write their README. Returns the commands in it."""
    shutil.copytree(tree / "playground/examples", folder)
    library = tree / "tools/libplayground"
    (folder / "libplayground").mkdir()
    for file in (library / "libplayground.c", library / "include/playground.h"):
        shutil.copy(file, folder / "libplayground")
    examples = {path.parent.name: json.loads(path.read_text()) for path in folder.glob("*/example.json")}
    everything = []
    readme = ["# The examples of the playground", "",
              "These are the examples of https://badc.dev/playground/. Run the commands in a copy of this folder.",
              "An example for another system is built on any, and runs on that one. The graphics examples open no",
              "window here: PG_MAX_FRAMES=3 in the environment ends one after three frames. With SDL2 and OpenGL,",
              "build libplayground.c without -DPG_HEADLESS_ONLY=1 for one."]
    for name, example in sorted(examples.items(), key=lambda item: (item[1]["group"][0], item[1]["order"])):
        readme += ["", f"## {example['name']}", "", "```sh"]
        for language in LANGUAGES:
            if not (folder / name / language).is_dir():
                continue
            # Only the playground has the module for its graphics in the languages other than C, and
            # the Hare driver does not take --track-pointers.
            if (name.startswith("gfx-") and language != "c") or (name, language) == ("track-pointers", "hare"):
                shutil.rmtree(folder / name / language)
                continue
            commands = example_commands(folder, example, name, language)
            readme += [" ".join(command) for command in commands]
            everything.append(commands)
        readme.append("```")
        (folder / name / "example.json").unlink()
    (folder / "README.md").write_text("\n".join(readme) + "\n")
    return everything


def add_kernels(tree: Path, folder: Path) -> list[list[list[str]]]:
    """Copy the benchmark kernels that need no other project, and their ports. Returns the commands for them."""
    perf = tree / "tests/perf"
    folder.mkdir()
    shutil.copy(perf / "bench_clock.h", folder)
    shutil.copy(perf / "frontends/driver.c", folder)
    everything = []
    for language, suffix in SUFFIX.items():
        for name in CASES:
            file = f"{name}.{suffix}"
            if language == "c":
                shutil.copy(perf / file, folder)
                everything.append([["badx", "-O", f"perf/{file}", "-lm", "-o", name]])
                continue
            (folder / language).mkdir(exist_ok=True)
            whole_program = perf / language / "loops" / file
            shutil.copy(whole_program if whole_program.exists() else perf / language / file, folder / language)
            everything.append([["badx", "-O", *PERF_OPTIONS.get(language, []), "perf/driver.c",
                                f"perf/{language}/{file}", "-lm", "-o", name]])
    for module in ("modula2/Heap.def", "modula2/Kernel.def", "modula2/MathC.def", "rust/jacobi.rs", "zig/common/jacobi.zig"):
        (folder / module).parent.mkdir(exist_ok=True)
        shutil.copy(perf / module, folder / module)
    return everything


def kernels_readme() -> str:
    rows = [f"| {name} | {argument} |" for name, (argument, *_) in CASES.items()]
    special = [" ".join(["badx", "-O", *PERF_OPTIONS[language], "perf/driver.c",
                         f"perf/{language}/nbody.{SUFFIX[language]}", "-lm", "-o", "nbody"]) for language in PERF_OPTIONS]
    return "\n".join([
        "# The benchmark kernels", "",
        "These are the kernels of https://badc.dev/performance/. Run the commands in a copy of the folder above.",
        "A kernel in C is a whole program, which prints its time:", "",
        "```sh", "badx -O perf/nbody.c -lm -o nbody && ./nbody", "```", "",
        "The others are functions that driver.c calls. The program takes the argument of the kernel and the",
        "number of calls, and prints the result:", "",
        "```sh", f"badx -O perf/driver.c perf/rust/nbody.rs -lm -o nbody && ./nbody {CASES['nbody'][0]} 1", "```", "",
        "Modula-2 and Hare take some more options:", "", "```sh", *special, "```", "",
        "| Kernel | Argument |", "| --- | --- |", *rows]) + "\n"


def add_examples(tree: Path, folder: Path) -> list[list[list[str]]]:
    (folder / "hello").mkdir(parents=True)
    hellos = sorted(tree.glob("hello.*"))
    for path in hellos:
        shutil.copy(path, folder / "hello")
    (folder / "README.md").write_text("\n".join([
        "# Examples", "", "Copy this folder to one of your own, and run the commands there.", "",
        "* `hello/` has a small program in each language: `badx -O hello/hello.rs -o hello.out && ./hello.out`.",
        "* `perf/` has benchmark kernels in each language ([commands](perf/README.md)).",
        "* `playground/` has the examples of the playground ([commands](playground/README.md)).", ""]))
    commands = [[["badx", "-O", f"hello/{path.name}", "-o", "hello.out"]] for path in hellos]
    commands += add_kernels(tree, folder / "perf")
    (folder / "perf/README.md").write_text(kernels_readme())
    return commands


def run_all(programs: list[list[list[str]]], folder: Path, badx: Path) -> None:
    """Run the commands of each program in a folder of its own, which links to what is in `folder`."""
    def run(commands: list[list[str]]) -> str | None:
        with tempfile.TemporaryDirectory() as place:
            for path in folder.iterdir():
                (Path(place) / path.name).symlink_to(path)
            for command in commands:
                done = subprocess.run([badx, *command[1:]], cwd=place, capture_output=True, text=True, timeout=120)
                # The example of --track-pointers is a program with an error for it to find.
                if done.returncode != 0 and not ("--track-pointers" in command and "use-after-free" in done.stderr):
                    return f"{' '.join(command)}\n{done.stderr}"
        return None

    with ThreadPoolExecutor(os.cpu_count()) as pool:
        failures = [failure for failure in pool.map(run, programs) if failure]
    if failures:
        sys.exit(f"package_share: {len(failures)} programs fail, among them:\n" + "\n".join(failures[:10]))


def write_archive(tree: Path, archive: Path, time: int) -> None:
    """The same files at the same commit time give the same archive, whose checksum the formula names."""
    def reset(info: tarfile.TarInfo) -> tarfile.TarInfo:
        info.uid = info.gid = 0
        info.uname = info.gname = "root"
        info.mtime = time
        info.mode = 0o755 if info.isdir() else 0o777 if info.issym() else 0o644
        return info

    with archive.open("wb") as raw, gzip.GzipFile("", "wb", mtime=0, fileobj=raw) as packed:
        with tarfile.open(fileobj=packed, mode="w") as tar:
            for path in [tree, *sorted(tree.rglob("*"))]:
                tar.add(path, path.relative_to(tree.parent), recursive=False, filter=reset)


def make(tag: str, badx: Path, out: Path) -> Path:
    git = ["git", "-C", str(REPO_ROOT)]
    time, date = subprocess.run([*git, "log", "-1", "--format=%ct %cs", tag], capture_output=True, text=True,
                                check=True).stdout.split()
    with tempfile.TemporaryDirectory() as folder:
        source, tree = Path(folder) / "source", Path(folder) / f"badc-share-{tag}"
        files = subprocess.run([*git, "archive", "--format=tar", tag, "--", ":(glob)hello.*", "LICENSE", "tests/perf",
                                "playground/examples", "tools/libplayground"], capture_output=True, check=True).stdout
        with tarfile.open(fileobj=io.BytesIO(files)) as tar:
            tar.extractall(source, filter="data")
        (tree / "man1").mkdir(parents=True)
        shutil.copy(source / "LICENSE", tree)
        help_text = subprocess.run([badx, "--help"], capture_output=True, text=True, check=True).stdout
        (tree / "man1/badx.1").write_text(man_page(help_text, tag.removeprefix("v"), date))
        for name in DRIVERS:
            if name != "badx":
                (tree / "man1" / f"{name}.1").symlink_to("badx.1")
        examples = tree / "examples"
        run_all(add_examples(source, examples), examples, badx)
        run_all(add_playground(source, examples / "playground"), examples / "playground", badx)
        archive = out / f"{tree.name}.tar.gz"
        write_archive(tree, archive, int(time))
    return archive


def self_test() -> int:
    text = """usage: badc [options] <input>
       badc -

Inputs are `.c` sources.

Output mode:
  --jit                    Run it, and
                           exit.
  -bundle, -flat_namespace One space before the text.
  --first <name>
  --second <name>
                           Both.
"""
    usage, blocks = parse_help(text)
    assert usage.splitlines()[1].strip() == "badc -" and blocks[0] == ("Inputs are `.c` sources.", [])
    assert blocks[1] == ("Output mode:", [
        (["--jit"], ["Run it, and", "exit."]),
        (["-bundle, -flat_namespace"], ["One space before the text."]),
        (["--first <name>", "--second <name>"], ["Both."]),
    ])
    page = man_page(text, "1.2.3", "2027-01-01")
    assert ".TP\n\\fB\\-\\-first <name>\\fR\n.TQ\n\\fB\\-\\-second <name>\\fR\nBoth.\n" in page
    assert "Inputs are \\fB.c\\fR sources." in page and roff(".c") == "\\&.c"
    shared = {"mode": "build", "binaryKind": "shared", "flags": "-O"}
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for name, body in {"zig/api.zig": '@import("hash.zig")', "zig/hash.zig": "", "hare/a.ha": "", "c/a.c": "",
                           "c/a.h": ""}.items():
            (root / "lib" / name).parent.mkdir(parents=True, exist_ok=True)
            (root / "lib" / name).write_text(body)
        assert example_commands(root, shared, "lib", "c") == [
            ["badx", "--shared", "-O", "lib/c/a.c", "-o", "lib.so"]]
        assert example_commands(root, shared, "lib", "zig")[0][3:] == ["lib/zig/api.zig", "-o", "lib.so"]
        assert example_commands(root, shared, "lib", "hare")[1] == ["badx", "--shared", "lib.o", "-o", "lib.so"]
        first, second = root / "1", root / "2"
        write_archive(root / "lib", first, 1)
        write_archive(root / "lib", second, 1)
        assert first.read_bytes() == second.read_bytes()
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--tag")
    parser.add_argument("--badx", type=Path, help="the release's badx for this system")
    parser.add_argument("--out", type=Path, default=Path("out/packages"))
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not args.tag or not args.badx:
        parser.error("--tag and --badx are required")
    args.out.mkdir(parents=True, exist_ok=True)
    print(make(args.tag, args.badx.resolve(), args.out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
