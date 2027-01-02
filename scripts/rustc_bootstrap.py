#!/usr/bin/env python3
"""Bootstrap rustc from a rustc that badc has compiled, and run rustc's UI tests with it.

    python3 scripts/rustc_bootstrap.py --badc target/release/badc --llvm-config <path>
    python3 scripts/rustc_bootstrap.py --badc target/release/badc --llvm-config <path> --stages ui-badc,ui

These are the stages. Without `--stages` those run that have not passed with this badc:

  source      fetches the sources of rustc 1.100.1 and checks their sha256
  record      Cargo lists the crates of rustc and runs their build scripts (`badr_cargo.py`)
  compile     badc compiles and links rustc, which then compiles a program
  control     rustc's own build with the official rustc as the stage 0 compiler, up to stage 3
  badc        the same with the rustc that badc has compiled
  compare     stages 2 and 3 of both, and stage 3 with stage 2, file by file
  ui-control  the tests in tests/ui with stage 2 of `control`
  ui-badc     the same with the rustc that badc has compiled in the place of that one
  ui          the tests whose results differ
  ui-stage2   the tests that have failed, with stage 2 of `control` and of `badc` in their places

`compare` and `ui` fail if something differs, and `ui-stage2` fails if a test does. The stages
after them still run. Each of the four runs of rustc's build has a stage 0 compiler in
`<work>/stage0`. Those of the UI tests are made of the same sources and have the same LLVM and the
same standard library. A build writes its directory into the results, so all use `<work>/build`,
which has the name of its run while another one is at work.

The script needs macOS or Linux, the toolchain 1.100.1 of rustup, and an LLVM that rustc supports,
with its shared library.

Each step has the limits of `capped.py`: 20 GiB, or those of `--gib`, and one hour. The logs, and
`report.json` with the time and the memory of each step, are in the directory of `--work`. Options
after `--` go to badc; `--backend-threads=2` lowers the memory that it needs.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERSION, COMMIT, DATE = "1.100.1", "20ddd01716a87c0fcf06ae4752d85a4abc15bcdf", "2026-11-25"
NAME = f"rustc-{VERSION}-src"
URL = f"https://static.rust-lang.org/dist/{NAME}.tar.xz"
SHA256 = "0478d9d8c0e462dfc51bc277c77dab80de8f93d83a39ad8f258bf92e6678a5ad"
LIBRARY_PATH = "DYLD_LIBRARY_PATH" if sys.platform == "darwin" else "LD_LIBRARY_PATH"
TEST = re.compile(r"^test \[ui\] (\S+) \.\.\. (ok|FAILED|ignored)\b", re.M)
PEAK = re.compile(r"^capped: rc=(-?\d+) (\d+)s peak=([\d.]+)GiB", re.M)
HELLO = 'fn main() { println!("{}", std::env::args().count()); }\n'


def say(text: str) -> None:
    print(f"[rustc_bootstrap] {text}", flush=True)


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def tree_digests(root: Path, digest: Callable[[Path], str] = digest) -> dict[str, str]:
    """The sha256 of each file, and the target of each link."""
    found = {}
    for path in sorted(p for p in root.rglob("*") if p.is_symlink() or p.is_file()):
        found[path.relative_to(root).as_posix()] = f"-> {path.readlink()}" if path.is_symlink() else digest(path)
    return found


def digest_in_stage(path: Path) -> str:
    """The sha256 of a file. In a library, the crate `cc` has put the hash of an object's directory
    before its name, and the directory has the number of the stage. This hash is left out."""
    names = rb"(?<=\n)[0-9a-f]{16}(?=-)" if path.suffix == ".rlib" else rb"(?!)"
    return hashlib.sha256(re.sub(names, b"", path.read_bytes())).hexdigest()


def total(files: dict[str, str]) -> str:
    return hashlib.sha256(json.dumps(files, sort_keys=True).encode()).hexdigest()


def differences(one: dict[str, str], other: dict[str, str]) -> list[str]:
    return sorted(name for name in one.keys() | other.keys() if one.get(name) != other.get(name))


def only(files: dict[str, str], root: Path, *patterns: str) -> Callable[[str, list[str]], set[str]]:
    """For `copytree` of `root`: ignores the files that are not in `files` or that fit a pattern."""
    fitting = shutil.ignore_patterns(*patterns)

    def ignored(folder: str, names: list[str]) -> set[str]:
        others = [path for path in map(Path(folder).joinpath, names) if path.is_symlink() or not path.is_dir()]
        return fitting(folder, names) | {p.name for p in others if p.relative_to(root).as_posix() not in files}

    return ignored


def test_results(log: str) -> dict[str, str]:
    """What the log of `tests/ui` says of each test, by its name with the revision."""
    return {name.removeprefix("tests/ui/"): result for name, result in TEST.findall(log)}


def failed(*runs: dict[str, str]) -> list[str]:
    """The files of the tests that have failed in one of the runs."""
    names = {name.partition("#")[0] for run in runs for name, result in run.items() if result == "FAILED"}
    return [f"tests/ui/{name}" for name in sorted(names)]


def counts(results: dict[str, str]) -> str:
    """The number of tests, and of each result."""
    each = [f"{list(results.values()).count(kind)} {kind}" for kind in ("ok", "FAILED", "ignored")]
    return f"{len(results)} tests: {', '.join(each)}"


class Run:
    def __init__(self, options: argparse.Namespace) -> None:
        self.options, self.work = options, options.work
        self.source = self.work / "src" / NAME
        self.report_file = self.work / "report.json"
        self.report = json.loads(self.report_file.read_text()) if self.report_file.is_file() else {"stages": {}}
        about = self.ask("rustc", f"+{VERSION}", "-vV")
        self.host = re.search(r"^host: (\S+)$", about, re.M)[1]
        if f"commit-hash: {COMMIT}" not in about:
            sys.exit(f"rustc_bootstrap: `rustc +{VERSION}` is not that of {COMMIT}")

    @staticmethod
    def ask(*command: str) -> str:
        return subprocess.run(command, stdout=subprocess.PIPE, text=True, check=True).stdout.strip()

    def save(self) -> None:
        self.report_file.write_text(json.dumps(self.report, indent=2) + "\n", encoding="utf-8")

    def step(self, name: str, command: list, env: dict[str, str] | None = None, may_fail: bool = False) -> str:
        """Runs a command in the sources with the limits, and returns its log."""
        log = self.work / "logs" / f"{name}.log"
        log.parent.mkdir(parents=True, exist_ok=True)
        limit = ["--gib", str(self.options.gib), "--"]
        capped = [sys.executable, str(ROOT / "scripts/capped.py"), *limit, *map(str, command)]
        with log.open("wb") as out:
            code = subprocess.run(
                capped, cwd=self.source, env=env, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.STDOUT
            ).returncode
        text = log.read_text(encoding="utf-8", errors="replace")
        ends = PEAK.findall(text)
        seconds, peak = (int(ends[-1][1]), float(ends[-1][2])) if ends else (0, 0.0)
        self.report.setdefault("steps", {})[name] = {"rc": code, "seconds": seconds, "peak_gib": peak}
        self.save()
        say(f"{name}: rc={code} in {seconds} s, at most {peak} GiB")
        if code and not may_fail:
            sys.exit(f"rustc_bootstrap: {name} failed, see {log}")
        return text

    def environment(self) -> dict[str, str]:
        """What rustc's own build gives to the crates and the build scripts. The version is that of
        the official rustc, because a compiler only reads the libraries of its own version."""
        return clean_environment() | {
            "RUSTC_BOOTSTRAP": "1",
            "RUSTUP_TOOLCHAIN": VERSION,
            "CFG_RELEASE": VERSION,
            "CFG_RELEASE_CHANNEL": "stable",
            "CFG_VERSION": f"{VERSION} ({COMMIT[:9]} {DATE})",
            "CFG_VER_DATE": DATE,
            "CFG_VER_HASH": COMMIT,
            "CFG_DISABLE_UNSTABLE_FEATURES": "1",
            "CFG_DEFAULT_CODEGEN_BACKEND": "llvm",
            "CFG_LIBDIR_RELATIVE": "lib",
            "CFG_COMPILER_HOST_TRIPLE": self.host,
            "CFG_VIRTUAL_RUST_SOURCE_BASE_DIR": f"/rustc/{COMMIT}",
            "CFG_VIRTUAL_RUSTC_DEV_SOURCE_BASE_DIR": f"/rustc-dev/{COMMIT}",
            "RUSTC_INSTALL_BINDIR": "bin",
            "REAL_LIBRARY_PATH_VAR": LIBRARY_PATH,
            "LLVM_CONFIG": str(self.options.llvm_config),
            "LLVM_LINK_SHARED": "1",
        }

    def stage_source(self) -> bool:
        archive = self.options.archive or self.work / f"{NAME}.tar.xz"
        if not archive.is_file():
            say(f"fetching {URL}")
            part = archive.with_suffix(".part")
            with urllib.request.urlopen(URL) as response, part.open("wb") as out:
                shutil.copyfileobj(response, out)
            part.rename(archive)
        if digest(archive) != SHA256:
            sys.exit(f"rustc_bootstrap: {archive} does not have the sha256 {SHA256}")
        shutil.rmtree(self.source, ignore_errors=True)
        with tarfile.open(archive) as tar:
            tar.extractall(self.source.parent, filter="data")
        # rustc's build links files of its stage 0 compiler into its own directory. The copy is
        # without components that a toolchain can have or not.
        toolchain = Path(self.ask("rustc", f"+{VERSION}", "--print", "sysroot"))
        self.install("control", toolchain, shutil.ignore_patterns("share", "src"))
        return True

    def stage0(self, run: str) -> Path:
        return self.work / "stage0" / run

    def install(self, run: str, original: Path, ignored: Callable, rustc: Path | None = None) -> None:
        """Makes the stage 0 compiler of a run: a copy of another one, with its own `bin/rustc`.
        What an earlier one has built for the run goes."""
        home = self.stage0(run)
        for old in (home, self.build_of(run)):
            shutil.rmtree(old, ignore_errors=True)
        shutil.copytree(original, home, symlinks=True, ignore=ignored)
        if rustc:
            shutil.copy2(rustc, home / "bin/rustc")

    def cargo(self, *arguments: object) -> list:
        return [sys.executable, ROOT / "scripts/badr_cargo.py", "build", *arguments]

    def stage_record(self) -> bool:
        # The features are those that rustc's own build gives.
        features = ["--features", "llvm max_level_info"]
        package = ["-p", "rustc-main", *features, "--profile", "release", "--locked", "--offline"]
        places = ["--target-dir", self.work / "cargo", "--record", self.work / "record"]
        self.step("record", self.cargo(*package, *places), self.environment())
        return True

    def stage_compile(self) -> bool:
        program = self.work / "rustc-badc"
        program.unlink(missing_ok=True)
        what = ["--from-record", self.work / "record", "-p", "rustc-main", "--bin", "rustc-main"]
        badc = ["--badc", self.options.badc, "-o", program, "--", *self.options.badc_options]
        self.step("compile", self.cargo(*what, *badc), self.environment())
        if sys.platform == "darwin":
            self.name_llvm(program)
        self.install("badc", self.stage0("control"), shutil.ignore_patterns("librustc_driver*"), program)
        hello = self.work / "hello.rs"
        hello.write_text(HELLO)
        command = [self.stage0("badc") / "bin/rustc", "-O", hello, "-o", hello.with_suffix("")]
        self.step("hello", command, clean_environment())
        if self.ask(str(hello.with_suffix("")), "x") != "2":
            sys.exit("rustc_bootstrap: the compiled program does not work")
        say(f"rustc of badc: {program.stat().st_size} bytes, sha256 {digest(program)}")
        return True

    def name_llvm(self, program: Path) -> None:
        """Names LLVM's library with its version. `DYLD_LIBRARY_PATH` has the directory of the
        official one, which has the same name without it."""
        loaded = re.search(r"^\t(\S+)/libLLVM\.dylib ", self.ask("otool", "-L", str(program)), re.M)
        if loaded:
            major = self.ask(str(self.options.llvm_config), "--version").partition(".")[0]
            old, new = (f"{loaded[1]}/libLLVM{suffix}.dylib" for suffix in ("", f"-{major}"))
            subprocess.run(["install_name_tool", "-change", old, new, str(program)], check=True)

    def build_of(self, run: str) -> Path:
        """The directory of the build of `run`, which is `build` while it is at work."""
        build = self.work / "build"
        mark = build / "of-run"
        return build if mark.is_file() and mark.read_text() == run else self.work / f"build-{run}"

    def enter(self, run: str) -> Path:
        """Gives the build of `run` the name `build`, and the one that has it its own."""
        build, own = self.work / "build", self.build_of(run)
        if own != build:
            if build.is_dir():
                build.rename(self.work / f"build-{(build / 'of-run').read_text()}")
            if own.is_dir():
                own.rename(build)
            build.mkdir(exist_ok=True)
            (build / "of-run").write_text(run)
        return build

    def bootstrap(self, run: str, name: str, *arguments: str, may_fail: bool = False) -> str:
        """Runs rustc's `x.py` with the stage 0 compiler of `run`."""
        rustc, cargo = self.stage0(run) / "bin/rustc", self.stage0("control") / "bin/cargo"
        settings = self.work / f"{run}.toml"
        text = configuration(self.enter(run), rustc, cargo, self.options.llvm_config, self.host)
        settings.write_text(text, encoding="utf-8")
        command = [sys.executable, "x.py", *arguments, "--config", settings, "--jobs", str(self.options.jobs)]
        return self.step(name, command, clean_environment(), may_fail)

    def build_stages(self, chain: str) -> bool:
        for number in (1, 2, 3):
            self.bootstrap(chain, f"{chain}-stage{number}", "build", "--stage", str(number), "library")
            stage = self.work / "build" / self.host / f"stage{number}"
            files, in_stage = tree_digests(stage), tree_digests(stage, digest_in_stage)
            text = json.dumps({"files": files, "in_stage": in_stage}, indent=1)
            (self.work / f"{chain}-stage{number}.json").write_text(text, encoding="utf-8")
            say(f"{chain}: stage {number} has {len(files)} files, sha256 of all {total(files)}")
        return True

    def stage_control(self) -> bool:
        return self.build_stages("control")

    def stage_badc(self) -> bool:
        return self.build_stages("badc")

    def stage_compare(self) -> bool:
        same = True
        for one, other, kind in (
            ("control-stage2", "badc-stage2", "files"),
            ("control-stage3", "badc-stage3", "files"),
            ("badc-stage2", "badc-stage3", "in_stage"),
        ):
            first, second = (json.loads((self.work / f"{name}.json").read_text()) for name in (one, other))
            different = differences(first[kind], second[kind])
            say(f"{one} and {other}: {len(first[kind])} files, {len(different)} differ")
            for name in different:
                say(f"  {name}: {first[kind].get(name)} {second[kind].get(name)}")
            for name in set(differences(first["files"], second["files"])) - set(different):
                say(f"  {name}: only the names of objects differ, by the hash of their directory")
            for name, value in first["files"].items():
                if re.fullmatch(r"bin/rustc|lib/librustc_driver.*", name):
                    say(f"  {name}: sha256 {value}, and {second['files'].get(name)}")
            same = same and not different
        return same

    def ui_tests(self, chain: str) -> bool:
        # The build of stage 3 has added rustc's own crates to the libraries of stage 2.
        files = json.loads((self.work / "control-stage2.json").read_text(encoding="utf-8"))["files"]
        built, ignored, rustc = self.build_of("control") / self.host / "stage2", [], None
        if chain == "badc":
            ignored, rustc = ["librustc_driver*"], self.work / "rustc-badc"
        self.install(f"ui-{chain}", built, only(files, built, *ignored), rustc)
        # Apple's linker does not take a library that `llvm-objcopy` 21 has stripped.
        tool, control = f"lib/rustlib/{self.host}/bin/rust-objcopy", self.stage0("control")
        script = self.stage0(f"ui-{chain}") / tool
        script.unlink()
        library_path, official = shlex.quote(f"{control}/lib"), shlex.quote(f"{control}/{tool}")
        script.write_text(f'#!/bin/sh\n{LIBRARY_PATH}={library_path} exec {official} "$@"\n')
        script.chmod(0o755)
        arguments = ["test", "--stage", "0", "--no-fail-fast", "tests/ui"]
        results = test_results(self.bootstrap(f"ui-{chain}", f"ui-{chain}", *arguments, may_fail=True))
        if not results:
            sys.exit(f"rustc_bootstrap: no tests ran, see {self.work / 'logs' / f'ui-{chain}.log'}")
        (self.work / f"ui-{chain}.json").write_text(json.dumps(results, indent=1), encoding="utf-8")
        say(f"{chain}: {counts(results)}")
        return True

    def stage_ui_control(self) -> bool:
        return self.ui_tests("control")

    def stage_ui_badc(self) -> bool:
        return self.ui_tests("badc")

    def stage_ui(self) -> bool:
        control, badc = (json.loads((self.work / f"ui-{chain}.json").read_text()) for chain in ("control", "badc"))
        different = differences(control, badc)
        say(f"stage 2 of the control: {counts(control)}")
        say(f"rustc by badc:          {counts(badc)}")
        say(f"{len(different)} tests differ")
        for name in different:
            say(f"  {name}: {control.get(name, 'absent')}, with badc {badc.get(name, 'absent')}")
        return not different

    def stage_ui_stage2(self) -> bool:
        both = [json.loads((self.work / f"ui-{chain}.json").read_text()) for chain in ("control", "badc")]
        again = failed(*both)
        passed = True
        for chain in ("control", "badc") if again else ():
            arguments = ["test", "--stage", "2", "--no-fail-fast", "--force-rerun", *again]
            results = test_results(self.bootstrap(chain, f"{chain}-failed", *arguments, may_fail=True))
            say(f"{chain}, stage 2: {counts(results)}")
            passed = passed and set(results.values()) == {"ok"}
        return passed


STAGES: dict[str, Callable[[Run], bool]] = {
    "source": Run.stage_source, "record": Run.stage_record, "compile": Run.stage_compile,
    "control": Run.stage_control, "badc": Run.stage_badc, "compare": Run.stage_compare,
    "ui-control": Run.stage_ui_control, "ui-badc": Run.stage_ui_badc, "ui": Run.stage_ui,
    "ui-stage2": Run.stage_ui_stage2,
}
# What another badc changes.
OF_BADC = ("compile", "badc", "compare", "ui-badc", "ui", "ui-stage2")


def clean_environment() -> dict[str, str]:
    """The environment without what changes a build by Cargo or rustc."""
    kept = ("CARGO_HOME", "RUSTUP_HOME")
    return {k: v for k, v in os.environ.items() if k in kept or not k.startswith(("CARGO", "RUST", "CFG_", "LLVM_"))}


def configuration(build: Path, rustc: Path, cargo: Path, llvm_config: Path, host: str) -> str:
    """The options of rustc's own build. Without a description, its compilers have the version of
    the official one, and read the same libraries."""
    return f"""change-id = "ignore"
[build]
build-dir = {json.dumps(str(build))}
rustc = {json.dumps(str(rustc))}
cargo = {json.dumps(str(cargo))}
local-rebuild = true
full-bootstrap = true
compiletest-allow-stage0 = true
vendor = true
description = ""
docs = false
submodules = false
[llvm]
download-ci-llvm = false
link-shared = true
[rust]
codegen-tests = false
deny-warnings = false
verbose-tests = true
[target.{host}]
llvm-config = {json.dumps(str(llvm_config))}
"""


def pending(done: dict[str, dict], badc: str, wanted: list[str]) -> list[str]:
    """The stages to run: those wanted, or all that have not passed with this compiler."""
    if wanted:
        return [name for name in STAGES if name in wanted]
    return [n for n in STAGES if n not in done or n in OF_BADC and done[n]["badc"] != badc]


def self_test() -> None:
    log = (
        "test [ui] tests/ui/a.rs ... ok\ntest [ui] tests/ui/b.rs#old ... FAILED\n"
        "test [ui] tests/ui/c.rs ... ignored, only executed on wasm\nerror: test [ui] x.rs ... ok\n"
    )
    results = test_results(log)
    assert results == {"a.rs": "ok", "b.rs#old": "FAILED", "c.rs": "ignored"}, results
    assert failed(results, {"a.rs": "FAILED"}) == ["tests/ui/a.rs", "tests/ui/b.rs"]
    assert counts(results) == "3 tests: 1 ok, 1 FAILED, 1 ignored"
    assert differences(results, {"a.rs": "ok", "b.rs#old": "ok", "d.rs": "ok"}) == ["b.rs#old", "c.rs", "d.rs"]
    assert PEAK.findall("x\ncapped: rc=0 61s peak=19.5GiB\n") == [("0", "61", "19.5")]
    assert pending({}, "x", ["ui", "source"]) == ["source", "ui"]
    done = {name: {"badc": "x"} for name in STAGES if name != "ui"}
    assert pending(done, "x", []) == ["ui"] and tuple(pending(done, "y", [])) == OF_BADC
    text = configuration(Path("b"), Path("r"), Path("c"), Path("l"), "some-host")
    assert '[target.some-host]\nllvm-config = "l"\n' in text and 'rustc = "r"\n' in text
    with tempfile.TemporaryDirectory() as folder:
        run = Run.__new__(Run)
        run.work = Path(folder)
        for name in ("one", "other"):
            (run.enter(name) / "of").write_text(name)
        assert run.build_of("one").name == "build-one" and run.build_of("other").name == "build"
        assert (run.enter("one") / "of").read_text() == "one" and run.build_of("other").name == "build-other"
        run.install("one", run.build_of("other"), shutil.ignore_patterns("of-run"))
        library, program = Path(folder, "l.rlib"), Path(folder, "program")
        for path in (library, program):
            path.write_bytes(b"#1/20 `\n0185f84cf996772c-a.o")
        one = digest_in_stage(library), digest_in_stage(program)
        for path in (library, program):
            path.write_bytes(b"#1/20 `\n62b68bfc77437370-a.o")
        other = digest_in_stage(library), digest_in_stage(program)
        assert one[0] == other[0] and one[1] != other[1] and other[1] == digest(program)
        assert not run.build_of("one").exists() and (run.stage0("one") / "of").read_text() == "other"
        built = Path(folder, "stage2")
        (built / "lib").mkdir(parents=True)
        for name in ("lib/a.rlib", "lib/driver.so"):
            (built / name).write_text("")
        files = tree_digests(built)
        (built / "lib/later.rmeta").write_text("")
        run.install("ui", built, only(files, built, "driver*"))
        assert list(tree_digests(run.stage0("ui"))) == ["lib/a.rlib"]
    os.environ |= {"CARGO_TARGET_DIR": "x", "CARGO_HOME": "h", "RUSTFLAGS": "-g"}
    assert clean_environment().keys() & {"CARGO_TARGET_DIR", "CARGO_HOME", "RUSTFLAGS"} == {"CARGO_HOME"}


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return 0
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--badc", type=Path, default=ROOT / "target/release/badc")
    parser.add_argument("--llvm-config", type=Path, default=shutil.which("llvm-config"))
    parser.add_argument("--work", type=Path, default=ROOT / "target/rustc-bootstrap")
    parser.add_argument("--archive", type=Path, help=f"a local {NAME}.tar.xz")
    parser.add_argument("--stages", default="", metavar="NAME,...", help="only these, even if they have passed")
    parser.add_argument("--jobs", type=int, default=min(8, os.cpu_count() or 1))
    parser.add_argument("--gib", type=float, default=20, help="the memory that a step can take")
    argv = sys.argv[1:]
    split = argv.index("--") if "--" in argv else len(argv)
    options = parser.parse_args(argv[:split])
    options.badc_options = argv[split + 1 :]
    wanted = [name for name in options.stages.split(",") if name]
    if unknown := set(wanted) - STAGES.keys():
        parser.error(f"no stage {', '.join(sorted(unknown))}, of: {', '.join(STAGES)}")
    if not options.llvm_config:
        parser.error("no llvm-config (--llvm-config names it)")
    options.work, options.badc = options.work.resolve(), options.badc.resolve()
    options.llvm_config = options.llvm_config.absolute()
    options.work.mkdir(parents=True, exist_ok=True)
    run, badc, code = Run(options), digest(options.badc), 0
    for name in pending(run.report["stages"], badc, wanted):
        run.report["stages"].pop(name, None)
        begin = time.monotonic()
        passed = STAGES[name](run)
        say(f"{name}: {'passed' if passed else 'failed'} in {time.monotonic() - begin:.0f} s")
        if passed:
            run.report["stages"][name] = {"badc": badc}
        else:
            code = 1
        run.save()
    return code


if __name__ == "__main__":
    sys.exit(main())
