#!/usr/bin/env python3
"""Build a target of a Cargo package with badc's Rust frontend.

    python3 scripts/badr_cargo.py build --badc badr -p hello --bin hello -o hello
    python3 scripts/badr_cargo.py test --badc badr -p hello --lib -o hello-tests
    python3 scripts/badr_cargo.py test --badc badr -p hello --test cli --exe hello=./hello -o cli
    python3 scripts/badr_cargo.py check --badc badr -p hello --lib

badc compiles a crate and all crates that it depends on from their sources in
one run. Cargo knows what that takes: `cargo --unit-graph` lists the crates with
their features, editions, and names for each other, and `cargo check` runs the
build scripts, whose results it reports as JSON. This script turns both into
options of badc.

`cargo check` needs rustc, for the build scripts and the checks. It works in a
target directory of its own (`--target-dir`). With `--record DIR` the script
writes what Cargo said to DIR and builds nothing; with `--from-record DIR` it
builds from there without Cargo. A record of a `--workspace` serves for all its
targets, which `--list` prints:

    python3 scripts/badr_cargo.py test --workspace --exclude fuzz --record all
    python3 scripts/badr_cargo.py test --from-record all --list
    python3 scripts/badr_cargo.py test --from-record all --badc badr -p hello --lib -o tests

Options after `--` go to badc, before those that the script makes. badc runs in the
root of the workspace, as rustc does under Cargo.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Sequence
from pathlib import Path

try:
    import tomllib
except ImportError:  # before Python 3.11
    tomllib = None

LIB_KINDS = {"lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"}


def crate_name(name: str) -> str:
    return name.replace("-", "_")


def package_env(package: dict, target: dict) -> dict[str, str]:
    """The variables that Cargo sets for the compilation of a crate."""
    version, _, pre = package["version"].partition("+")[0].partition("-")
    numbers = (version.split(".") + ["0", "0", "0"])[:3]
    env = {
        "CARGO_PKG_VERSION": package["version"],
        "CARGO_PKG_VERSION_MAJOR": numbers[0],
        "CARGO_PKG_VERSION_MINOR": numbers[1],
        "CARGO_PKG_VERSION_PATCH": numbers[2],
        "CARGO_PKG_VERSION_PRE": pre,
        "CARGO_PKG_NAME": package["name"],
        "CARGO_PKG_DESCRIPTION": package.get("description") or "",
        "CARGO_PKG_AUTHORS": ":".join(package.get("authors") or []),
        "CARGO_PKG_HOMEPAGE": package.get("homepage") or "",
        "CARGO_PKG_REPOSITORY": package.get("repository") or "",
        "CARGO_PKG_LICENSE": package.get("license") or "",
        "CARGO_PKG_LICENSE_FILE": package.get("license_file") or "",
        "CARGO_PKG_RUST_VERSION": package.get("rust_version") or "",
        "CARGO_PKG_README": package.get("readme") or "",
        "CARGO_CRATE_NAME": crate_name(target["name"]),
        "CARGO_MANIFEST_DIR": str(Path(package["manifest_path"]).parent),
        "CARGO_MANIFEST_PATH": package["manifest_path"],
    }
    if set(target["kind"]) & {"bin", "example"}:
        env["CARGO_BIN_NAME"] = target["name"]
    return env


def script_features(out_dir: str) -> list[str] | None:
    """The features with which Cargo compiled the script that wrote to `out_dir`, a folder
    `<package>/<hash>/out`. Cargo's messages do not say them, but what it keeps about the run
    names the compiled script by a hash."""
    own = Path(out_dir).parent
    runs = own.glob("fingerprint/run-build-script-*.json")
    hashes = {dep[3] for run in runs for dep in json.loads(run.read_text(encoding="utf-8"))["deps"]}
    package = own.parent
    places = [package]
    if len(package.parents) > 3:
        # A script that runs for `--target` is compiled for the host, outside of the target's folder.
        places.append(package.parents[3] / package.relative_to(package.parents[2]))
    for script in (s for place in places for s in place.glob("*/fingerprint/build-script-*.json")):
        its_hash = bytes.fromhex(script.with_suffix("").read_text(encoding="utf-8"))
        if int.from_bytes(its_hash, "little") in hashes:
            return sorted(json.loads(json.loads(script.read_text(encoding="utf-8"))["features"]))
    return None


def tables(manifest: str, kind: str, parser: object = tomllib) -> list[dict]:
    """The table `[kind]` of a manifest, or each `[[kind]]`. Where Python has no parser of
    TOML, only the names and the `harness` keys are read."""
    if parser:
        found = parser.loads(manifest).get(kind, [])
        return [found] if isinstance(found, dict) else found
    found = []
    is_wanted = False
    for line in manifest.splitlines():
        header = re.match(r"\s*\[+\s*([^\[\]]+?)\s*\]+\s*(#.*)?$", line)
        entry = re.match(r"\s*(name|harness)\s*=\s*(\"[^\"]*\"|'[^']*'|true|false)", line)
        if header:
            is_wanted = header[1] == kind
            found += [{}] * is_wanted
        elif entry and is_wanted:
            word = entry[2]
            found[-1][entry[1]] = word == "true" if word in ("true", "false") else word[1:-1]
    return found


def platform_name(platform: str | None) -> str | None:
    """The name of a target as Cargo's folders have it. That of a file is without the extension."""
    return Path(platform).stem if platform and platform.endswith(".json") else platform


class Scripts:
    """What the build scripts have reported, by package."""

    def __init__(self, messages: list[dict]) -> None:
        self.found: dict[str, list[dict]] = {}
        for message in messages:
            if message.get("reason") == "build-script-executed":
                runs = self.found.setdefault(message["package_id"], [])
                if message not in runs:
                    runs.append(message)

    def of(self, unit: dict) -> dict:
        """The run for the platform of the unit, with its features. Those of one kind differ in the
        profile alone."""
        runs = self.found.get(unit["pkg_id"], [])
        if len(runs) < 2:
            return (runs or [{}])[0]
        wanted = (platform_name(unit.get("platform")), sorted(unit["features"]))
        same = [run for run in runs if (run.get("platform"), run.get("features")) == wanted]
        if not same:
            platform = wanted[0] or "the host"
            sys.exit(f"badr_cargo: no run of the build script of {unit['pkg_id']} is for {platform} with {wanted[1]}")
        return same[-1]

    @staticmethod
    def link_args(run: dict, is_bin: bool, name: str) -> list[str]:
        """The arguments for the linker, which the messages do not have."""
        if not run.get("out_dir"):
            return []
        # The name of the file has changed between versions of Cargo.
        base = Path(run["out_dir"]).parent
        outputs = [p for p in (base / "output", base / "run" / "stdout") if p.is_file()]
        if not outputs:
            return []
        found = []
        for line in outputs[0].read_text(encoding="utf-8", errors="replace").splitlines():
            m = re.match(r"cargo::?rustc-(?:cdylib-)?link-arg(-bins|-bin|-tests|-examples)?=(.*)", line)
            if not m:
                continue
            kind, value = m[1], m[2]
            if kind == "-bin":
                wanted, _, value = value.partition("=")
                if not is_bin or wanted != name:
                    continue
            elif kind == "-bins" and not is_bin or kind in ("-tests", "-examples"):
                continue
            found.append(value)
        return found


class Plan:
    """The crates of one build and the options that they need."""

    def __init__(
        self,
        graph: dict,
        packages: dict[str, dict],
        scripts: Scripts,
        root: int,
        workspace: str | None = None,
        flag_cfgs: Sequence[str] = (),
    ) -> None:
        self.units, self.packages, self.scripts, self.root = graph["units"], packages, scripts, root
        self.workspace = workspace
        self.flag_cfgs = list(flag_cfgs)
        # With a target of its own, that is where Cargo uses the flags, and not for the host.
        self.has_target = any(unit.get("platform") for unit in self.units)
        self.crates: list[int] = []
        seen = {root}

        def visit(index: int) -> None:
            for dep in self.units[index]["dependencies"]:
                unit = self.units[dep["index"]]
                if dep["index"] in seen or unit["mode"] == "run-custom-build":
                    continue
                if not set(unit["target"]["kind"]) & LIB_KINDS:
                    continue
                seen.add(dep["index"])
                visit(dep["index"])
                self.crates.append(dep["index"])

        visit(root)
        self.keys = self.name_crates()

    def name_crates(self) -> dict[int, str]:
        """A name for each crate, with the version and a number where several share one."""
        by_name: dict[str, list[int]] = {}
        for index in self.crates:
            name = crate_name(self.units[index]["target"]["name"])
            by_name.setdefault(name, []).append(index)
        keys = {}
        for name, indexes in by_name.items():
            if len(indexes) == 1:
                keys[indexes[0]] = name
                continue
            taken: dict[str, int] = {}
            for index in indexes:
                version = self.package(index)["version"]
                key = f"{name}__v{re.sub(r'[^0-9A-Za-z]', '_', version)}"
                taken[key] = taken.get(key, 0) + 1
                keys[index] = key if taken[key] == 1 else f"{key}_{taken[key]}"
        return keys

    def package(self, index: int) -> dict:
        return self.packages[self.units[index]["pkg_id"]]

    def source(self, index: int) -> str:
        """The root file of a crate. Cargo names those in the workspace relative to its
        directory, in which it runs the compiler, so that `file!()` and panics do as well."""
        path = Path(self.units[index]["target"]["src_path"])
        if self.workspace and path.is_relative_to(self.workspace):
            return str(path.relative_to(self.workspace))
        return str(path)

    def cfgs(self, index: int) -> list[str]:
        unit = self.units[index]
        features = [f'feature="{name}"' for name in unit["features"]]
        flags = self.flag_cfgs if unit.get("platform") or not self.has_target else []
        return features + list(self.scripts.of(unit).get("cfgs", [])) + flags

    def env(self, index: int) -> dict[str, str]:
        unit = self.units[index]
        env = package_env(self.package(index), unit["target"])
        run = self.scripts.of(unit)
        if run.get("out_dir"):
            env["OUT_DIR"] = run["out_dir"]
        env.update(dict(run.get("env", [])))
        return env

    def dependencies(self, index: int) -> list[tuple[str, str]]:
        """The names that a crate has for others, with their keys."""
        found = []
        for dep in self.units[index]["dependencies"]:
            if dep["index"] in self.keys:
                found.append((dep["extern_crate_name"], self.keys[dep["index"]]))
        return found

    def options(self) -> list[str]:
        args: list[str] = []
        for index in self.crates:
            unit, key = self.units[index], self.keys[index]
            args += ["--extern", f"{key}={self.source(index)}"]
            name = crate_name(unit["target"]["name"])
            if name != key:
                args += ["--extern-crate-name", f"{key}:{name}"]
            args += ["--extern-edition", f"{key}:{unit['target']['edition']}"]
            for cfg in self.cfgs(index):
                args += ["--extern-cfg", f"{key}:{cfg}"]
            for name, value in self.env(index).items():
                args += ["--extern-env", f"{key}:{name}={value}"]
            args += self.names(key, index) + self.libraries(key, index)
        unit = self.units[self.root]
        args += self.names("", self.root) + self.libraries("", self.root)
        args += ["--edition", unit["target"]["edition"]]
        args += ["--crate-name", crate_name(unit["target"]["name"])]
        for cfg in self.cfgs(self.root):
            args += ["--cfg", cfg]
        return args

    def libraries(self, key: str, index: int) -> list[str]:
        """The native libraries that the build script of the package names, and where they are:
        other packages can have some of the same names. Cargo gives the libraries to the library
        crate of the package if it has one, and the folders to all of its crates."""
        unit = self.units[index]
        folders = [path for option, path in self.folders(unit) if option == "-L"]
        search = [word for path in folders for word in ("--extern-search", f"{key}:{path}")]
        kinds = {kind for target in self.package(index).get("targets", []) for kind in target["kind"]}
        if kinds & LIB_KINDS and not set(unit["target"]["kind"]) & LIB_KINDS:
            return search
        given = dict.fromkeys(self.scripts.of(unit).get("linked_libs", []))
        return [*(word for library in given for word in ("--extern-link", f"{key}:{library}")), *search]

    def folders(self, unit: dict) -> list[tuple[str, str]]:
        """The folders that the build script of the package names, each with the option for it."""
        found = []
        for path in self.scripts.of(unit).get("linked_paths", []):
            kind, separator, rest = path.partition("=")
            found.append(("-F" if separator and kind == "framework" else "-L", rest if separator else path))
        return list(dict.fromkeys(found))

    def names(self, key: str, index: int) -> list[str]:
        dependencies = self.dependencies(index)
        args = ["--extern-deps", f"{key}:{','.join(name for name, _ in dependencies)}"]
        for name, other in dependencies:
            if name != other:
                args += ["--extern-dep", f"{key}:{name}={other}"]
        return args

    def link_options(self) -> list[str]:
        """Where the native libraries are, and the arguments for the linker."""
        paths: list[str] = []
        extra: list[str] = []
        root = self.units[self.root]
        units = [self.units[i] for i in [*self.crates, self.root]]
        for unit in {unit["pkg_id"]: unit for unit in units}.values():
            paths += [option + path for option, path in self.folders(unit)]
        is_bin = "bin" in root["target"]["kind"]
        for argument in Scripts.link_args(self.scripts.of(root), is_bin, root["target"]["name"]):
            extra += [argument] if argument.startswith("-Wl,") else ["-Xlinker", argument]
        return [*dict.fromkeys(paths), *extra]

    def has_harness(self, index: int) -> bool:
        """Whether a test gets its `main` from the compiler. Only the manifest says so."""
        target = self.units[index]["target"]
        manifest = Path(self.package(index)["manifest_path"])
        if not manifest.is_file():
            return True
        kind = "lib" if set(target["kind"]) & LIB_KINDS else target["kind"][0]
        entries = tables(manifest.read_text(encoding="utf-8"), kind)
        same = [e for e in entries if kind == "lib" or e.get("name") == target["name"]]
        return all(entry.get("harness", True) for entry in same)

    def crates_of_macros(self) -> set[int]:
        """The crates whose code runs in the compiler: those of procedural macros and what they use."""
        found = {index for index in self.crates if "proc-macro" in self.units[index]["target"]["kind"]}
        work = list(found)
        while work:
            used = {dep["index"] for dep in self.units[work.pop()]["dependencies"]} & self.keys.keys()
            work += used - found
            found |= used
        return found

    def profile_options(self) -> list[str]:
        profile = self.units[self.root]["profile"]
        args = [] if str(profile["opt_level"]) == "0" else ["-O"]
        is_checked = profile["debug_assertions"] or profile["overflow_checks"]
        args.append("--rust-debug-assertions" if is_checked else "--rust-no-debug-assertions")
        if profile["panic"] == "abort":
            args.append("--rust-panic=abort")
        # The option is for all macros. A profile that optimizes one of their crates expects many calls.
        if any(str(self.units[index]["profile"]["opt_level"]) != "0" for index in self.crates_of_macros()):
            args.append("--rust-optimize-macros")
        return args


def quoted(argument: str) -> str:
    """An argument as response files quote it."""
    return '"' + argument.replace("\\", "\\\\").replace('"', '\\"') + '"'


def feature_flags(args: argparse.Namespace) -> list[str]:
    flags = ["--features", args.features] if args.features else []
    flags += ["--no-default-features"] * args.no_default_features
    return flags + ["--all-features"] * args.all_features


def selection(args: argparse.Namespace) -> list[str]:
    flags = ["--manifest-path", args.manifest_path] if args.manifest_path else []
    if args.package:
        flags += ["-p", args.package]
    if args.workspace:
        flags += ["--workspace", *(f"--exclude={name}" for name in args.exclude)]
        flags += ["--tests"] * (args.action == "test")
    for kind in ("bin", "test", "example"):
        if getattr(args, kind):
            flags += [f"--{kind}", getattr(args, kind)]
    if args.lib:
        flags.append("--lib")
    flags += feature_flags(args)
    if args.profile:
        flags += ["--profile", args.profile]
    if args.cargo_target:
        flags += ["--target", args.cargo_target]
    return flags + ["--locked"] * args.locked + ["--offline"] * args.offline


def added_cfgs(given: str, plain: str) -> list[str]:
    """The predicates that the flags for rustc set (`RUSTFLAGS`), such as those of a program
    or the features of a processor, from what `--print cfg` says with and without them. What
    else describes the target or the build is up to badc's options."""
    known = {"debug_assertions", "overflow_checks", "panic", "ub_checks", "unix", "windows"}
    before = set(plain.splitlines())
    added = [line for line in given.splitlines() if line not in before]
    names = {c: c.partition("=")[0] for c in added}
    return [c for c, n in names.items() if n == "target_feature" or n not in known and not n.startswith("target_")]


def any_target(members: list[dict]) -> dict:
    """The options that select one target of a workspace: a library, if there is one."""
    targets = [(p["name"], t["name"], set(t["kind"])) for p in members for t in p["targets"]]
    for option, wanted in (("lib", LIB_KINDS), ("bin", {"bin"}), ("example", {"example"}), ("test", {"test"})):
        for package, name, kinds in targets:
            if kinds & wanted:
                return {"package": package, option: option == "lib" or name}
    sys.exit("badr_cargo: the workspace has no target")


def ask_cargo(args: argparse.Namespace) -> dict:
    """The unit graph, the packages, and the results of the build scripts."""
    flags = selection(args)
    env = dict(os.environ)
    if args.target_dir:
        env["CARGO_TARGET_DIR"] = str(Path(args.target_dir).resolve())
    command = "test" if args.action == "test" else "build"

    def run(cmd: list[str], extra: dict[str, str]) -> str:
        done = subprocess.run(cmd, env={**env, **extra}, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        if done.returncode:
            sys.exit(f"badr_cargo: `{' '.join(cmd)}` failed")
        return done.stdout

    # The graph is an unstable option, which changes nothing that is built.
    graph = run(["cargo", command, "--unit-graph", "-Zunstable-options", *flags], {"RUSTC_BOOTSTRAP": "1"})
    metadata = ["cargo", "metadata", "--format-version", "1", *feature_flags(args)]
    if args.manifest_path:
        metadata += ["--manifest-path", args.manifest_path]
    metadata += ["--locked"] * args.locked + ["--offline"] * args.offline
    described = json.loads(run(metadata, {}))
    tests = ["--profile", "test"] if command == "test" and not args.profile else []
    checked = run(["cargo", "check", "--message-format=json", *flags, *tests], {})
    messages = [json.loads(line) for line in checked.splitlines() if line.startswith("{")]
    kept = [m for m in messages if m.get("reason") == "build-script-executed"]
    targets = {platform_name(unit.get("platform")) for unit in json.loads(graph)["units"]} - {None}
    for message in kept:
        message["features"] = script_features(message["out_dir"])
        message["platform"] = next(iter(targets & set(Path(message["out_dir"]).parts)), None)
    if args.workspace:
        # The flags for rustc are the same for all, and this asks about one target.
        members = [p for p in described["packages"] if p["id"] in set(described["workspace_members"])]
        flags = selection(argparse.Namespace(**vars(args) | {"workspace": False} | any_target(members)))
    ask = ["cargo", "rustc", "--print", "cfg", "-Zunstable-options", *flags]
    given = run(ask, {"RUSTC_BOOTSTRAP": "1"})
    # An empty list of flags takes the place of all others.
    plain = run(ask, {"RUSTC_BOOTSTRAP": "1", "CARGO_ENCODED_RUSTFLAGS": ""})
    return {
        "graph": json.loads(graph),
        "packages": described["packages"],
        "workspace": described["workspace_root"],
        "messages": kept,
        "cfgs": added_cfgs(given, plain),
    }


def compiler(given: str | None, folder: Path = Path(__file__).resolve().parent) -> str:
    """The path of the compiler: the one given, or `badr` or `badx`. One without a folder is on the
    PATH, or in the folder of this script, as in a release archive."""
    names = [given] if given else ["badr", "badx"]
    for name in names:
        beside = shutil.which(name, path=str(folder)) if not os.path.dirname(name) else None
        if found := shutil.which(name) or beside:
            return str(Path(found).resolve())
    sys.exit(f"badr_cargo: cannot find the compiler {' or '.join(f'`{name}`' for name in names)} (--badc names it)")


def is_mode(unit: dict, action: str) -> bool:
    return unit["mode"] == ("test" if action == "test" else "build")


def selections(graph: dict, action: str, packages: dict[str, dict], roots: list[int] | None = None) -> list[str]:
    """The options that select each target of a record, or each of `roots`."""
    found = []
    for unit in (graph["units"][index] for index in roots or graph["roots"]):
        kinds, name = set(unit["target"]["kind"]), unit["target"]["name"]
        kind = "--lib" if kinds & LIB_KINDS else f"--{min(kinds)} {name}"
        if is_mode(unit, action):
            found.append(f"-p {packages[unit['pkg_id']]['name']} {kind}")
    return found


def find_root(graph: dict, args: argparse.Namespace, packages: dict[str, dict]) -> int:
    """The unit to build: the only root that is asked for. A build without a choice is that of
    the only program. A record of tests also has the programs that its integration tests run."""
    found, units = [], graph["units"]
    named = [i for i, u in enumerate(units) if args.bin and u["target"]["name"] == args.bin and u["mode"] == "build"]
    for index in dict.fromkeys([*graph["roots"], *named]):
        unit = units[index]
        kinds, name = set(unit["target"]["kind"]), unit["target"]["name"]
        wanted = [
            args.bin and "bin" in kinds and name == args.bin,
            args.test and "test" in kinds and name == args.test,
            args.example and "example" in kinds and name == args.example,
            args.lib and bool(kinds & LIB_KINDS),
            not (args.bin or args.test or args.example or args.lib),
        ]
        is_package = not args.package or packages[unit["pkg_id"]]["name"] == args.package
        if any(wanted) and is_mode(unit, args.action) and is_package:
            found.append(index)
    programs = [i for i in found if "bin" in graph["units"][i]["target"]["kind"]]
    if args.action == "build" and len(found) > 1 and len(programs) == 1:
        found = programs
    if len(found) != 1:
        choices = selections(graph, args.action, packages, found)
        sys.exit("\n    ".join(["badr_cargo: select one target:", *choices]))
    return found[0]


def output_name(unit: dict, action: str, target: str | None) -> str | None:
    """The name for a program without `-o`, in the current directory. badc would put it beside
    the source file, under its name."""
    name = unit["target"]["name"]
    if action == "test":
        name += "-tests"
    elif action != "build" or not set(unit["target"]["kind"]) & {"bin", "example"}:
        return None
    system = target or ("windows" if os.name == "nt" else "")
    suffix = ".exe" if system.startswith("windows") else ".wasm" if system.startswith("wasm") else ""
    return name + suffix


def build(args: argparse.Namespace, record: dict) -> int:
    packages = {p["id"]: p for p in record["packages"]}
    root = find_root(record["graph"], args, packages)
    workspace = record.get("workspace")
    scripts, cfgs = Scripts(record["messages"]), record.get("cfgs", [])
    plan = Plan(record["graph"], packages, scripts, root, workspace, cfgs)
    unit = plan.units[root]
    options = [*args.badc_options, *plan.profile_options()]
    if args.target:
        options.append(f"--target={args.target}")
    if args.action == "test":
        # `cfg(test)` holds for both.
        options += ["--rust-test"] if plan.has_harness(root) else ["--cfg", "test"]
    if args.action == "check":
        options.append("-fsyntax-only")
    if out := args.out or "-c" not in args.badc_options and output_name(unit, args.action, args.target):
        options += ["-o", str(Path(out).resolve())]
    options += [*plan.options(), plan.source(root)]
    if args.action != "check" and "-c" not in args.badc_options:
        options += plan.link_options()
    env = {**os.environ, **plan.env(root)}
    if "test" in unit["target"]["kind"]:
        env["CARGO_TARGET_TMPDIR"] = tempfile.gettempdir()
    for exe in args.exe:
        name, _, path = exe.partition("=")
        env[f"CARGO_BIN_EXE_{name}"] = str(Path(path).resolve())
    badc = str(Path(args.badc).resolve()) if os.path.dirname(args.badc) else args.badc
    text = "\n".join(map(quoted, options)) + "\n"
    with tempfile.NamedTemporaryFile("w", suffix=".rsp", encoding="utf-8", delete=False) as file:
        file.write(text)
    if args.keep:
        Path(args.keep).write_text(text, encoding="utf-8")
    if args.verbose:
        print(f"badr_cargo: {len(plan.crates)} crates, options in {args.keep or file.name}", file=sys.stderr)
    try:
        return subprocess.run([badc, f"@{file.name}"], env=env, cwd=workspace).returncode
    finally:
        os.unlink(file.name)


def self_test() -> None:
    def unit(name: str, kind: str, deps: list[tuple[int, str]], mode: str = "build", version: str = "1.0.0") -> dict:
        target = {"kind": [kind], "name": name, "src_path": f"/{name}-{version}.rs", "edition": "2021"}
        dependencies = [{"index": i, "extern_crate_name": n} for i, n in deps]
        profile = {"opt_level": "3", "debug_assertions": False, "overflow_checks": False, "panic": "abort"}
        return {"pkg_id": f"{name} {version}", "target": target, "features": ["std"], "mode": mode,
                "dependencies": dependencies, "profile": profile}

    units = [
        unit("app", "bin", [(1, "a_b"), (2, "old"), (4, "build_script_build")]),
        unit("a-b", "lib", [(3, "c")]),
        unit("c", "lib", [], version="0.1.0"),
        unit("c", "lib", [], version="0.2.0"),
        unit("app", "custom-build", [], mode="run-custom-build"),
    ]
    packages = {
        u["pkg_id"]: {"name": u["target"]["name"], "version": u["pkg_id"].split()[1], "manifest_path": "/m/Cargo.toml"}
        for u in units
    }
    message = {
        "reason": "build-script-executed", "package_id": "app 1.0.0", "cfgs": ["fast"], "env": [["K", "a\nb"]],
        "linked_libs": ["static=z", "framework=Metal", "static=z"],
        "linked_paths": ["native=/lib", "framework=/F", "/other", "all=/lib"], "out_dir": "",
    }
    plan = Plan({"units": units, "roots": [0]}, packages, Scripts([message]), 0)
    assert plan.source(1) == str(Path("/a-b-1.0.0.rs"))
    within = Plan({"units": units, "roots": [0]}, packages, Scripts([]), 0, str(Path("/")))
    assert within.source(1) == "a-b-1.0.0.rs"
    assert selections({"units": units, "roots": [0, 1]}, "build", packages) == ["-p app --bin app", "-p a-b --lib"]
    assert selections({"units": units, "roots": [0, 1]}, "test", packages) == []
    choice = dict.fromkeys(("bin", "test", "example", "package")) | {"lib": False, "action": "build"}
    of_app = {u["pkg_id"]: packages[u["pkg_id"]] | {"name": "app"} for u in units}
    both = {"units": units, "roots": [1, 0]}
    assert find_root(both, argparse.Namespace(**choice), of_app) == 0
    assert find_root(both, argparse.Namespace(**choice | {"lib": True}), of_app) == 1
    assert find_root({"units": units, "roots": [1]}, argparse.Namespace(**choice | {"bin": "app"}), of_app) == 0
    try:
        find_root(both, argparse.Namespace(**choice | {"action": "check"}), of_app)
        raise AssertionError("no choice was asked for")
    except SystemExit as e:
        assert str(e.code).splitlines()[1:] == ["    -p app --lib", "    -p app --bin app"], e.code
    assert [output_name(units[0], a, "linux-x64") for a in ("build", "test", "check")] == ["app", "app-tests", None]
    assert output_name(units[0], "build", "windows-x64") == "app.exe" and output_name(units[1], "build", None) is None
    options = plan.options()
    text = " ".join(options)
    assert "--extern c__v0_1_0=/c-0.1.0.rs" in text and "--extern a_b=/a-b-1.0.0.rs" in text, text
    assert "--extern-deps a_b:c --extern-dep a_b:c=c__v0_2_0" in text, text
    assert "--extern-deps :a_b,old --extern-dep :old=c__v0_1_0" in text, text
    assert '--cfg feature="std" --cfg fast' in text, text
    units[0]["platform"] = "some-target"
    flagged = Plan({"units": units, "roots": [0]}, packages, Scripts([]), 0, None, ['way="soft"'])
    assert flagged.cfgs(0) == ['feature="std"', 'way="soft"'] and flagged.cfgs(1) == ['feature="std"']
    plain = 'panic="unwind"\ntarget_os="linux"\nunix\n'
    given = 'fast\npanic="abort"\ntarget_abi="x"\ntarget_feature="avx2"\ntarget_os="linux"\nunix\nway="soft"\n'
    assert added_cfgs(given, plain) == ["fast", 'target_feature="avx2"', 'way="soft"']
    assert plan.env(0)["K"] == "a\nb" and "OUT_DIR" not in plan.env(0)
    assert plan.link_options() == ["-L/lib", "-F/F", "-L/other"]
    assert text.count("--extern-link") == 2 and "--extern-link :static=z --extern-link :framework=Metal" in text
    packages["app 1.0.0"]["targets"] = [{"kind": ["bin"]}, {"kind": ["lib"]}]
    assert plan.libraries("k", 0) == ["--extern-search", "k:/lib", "--extern-search", "k:/other"]
    assert plan.profile_options() == ["-O", "--rust-no-debug-assertions", "--rust-panic=abort"]
    with_macros = [unit("app", "bin", [(1, "m")]), unit("m", "proc-macro", [(2, "syn")]), unit("syn", "lib", [])]
    no_packages = dict.fromkeys(u["pkg_id"] for u in with_macros)
    of_macros = Plan({"units": with_macros, "roots": [0]}, no_packages, Scripts([]), 0)
    for level, options in (("0", []), ("3", ["--rust-optimize-macros"])):
        with_macros[1]["profile"]["opt_level"], with_macros[2]["profile"]["opt_level"] = "0", level
        assert of_macros.profile_options()[3:] == options
    assert quoted('a "b" \\') == '"a \\"b\\" \\\\"'
    program = {"name": "p", "targets": [{"kind": ["custom-build"], "name": "b"}, {"kind": ["bin"], "name": "tool"}]}
    library = {"name": "q", "targets": [{"kind": ["cdylib", "rlib"], "name": "q"}]}
    assert any_target([program]) == {"package": "p", "bin": "tool"}
    assert any_target([program, library]) == {"package": "q", "lib": True}
    with tempfile.TemporaryDirectory() as folder:
        for run, script, features in (("1", "2", ["a", "b"]), ("3", "4", [])):
            compiled = [1, "build_script_build", False, 256 + int(script)]
            for kind, own, text in (
                ("run-build-script-build-script-build", run, {"deps": [compiled]}),
                ("build-script-build-script-build", script, {"features": json.dumps(features), "deps": []}),
            ):
                kept = Path(folder) / own / "fingerprint"
                kept.mkdir(parents=True)
                (kept / f"{kind}.json").write_text(json.dumps(text))
                (kept / kind).write_text((256 + int(own)).to_bytes(8, "little").hex())
        assert script_features(f"{folder}/1/out") == ["a", "b"] and script_features(f"{folder}/3/out") == []
        assert script_features(f"{folder}/5/out") is None
        # The same run in the folder of a target, whose script is in that of the host.
        host, target = (Path(folder) / p / "debug/build/app" for p in (".", "some-target"))
        for own, place in (("1", target), ("2", host)):
            place.mkdir(parents=True)
            (Path(folder) / own).rename(place / own)
        assert script_features(str(target / "1/out")) == ["a", "b"]
    runs = [
        message | {"features": features, "platform": platform, "out_dir": out_dir}
        for features, platform, out_dir in (
            (["std"], "some-target", "/1"), (["std", "x"], "some-target", "/2"), (["std"], None, "/3"),
        )
    ]
    built = Plan({"units": units, "roots": [0]}, packages, Scripts(runs), 0)
    assert built.env(0)["OUT_DIR"] == "/1"
    units[0]["platform"] = None
    assert built.env(0)["OUT_DIR"] == "/3"
    units[0]["platform"] = "/targets/other.json"
    try:
        found = built.env(0)
    except SystemExit as error:
        assert "is for other with ['std']" in str(error), error
    else:
        raise AssertionError(found)
    units[0]["platform"] = "some-target"
    with tempfile.TemporaryDirectory() as folder:
        manifest = Path(folder) / "Cargo.toml"
        manifest.write_text('[lib]\n[[test]]\nname = "own"\nharness = false\n[[test]]\nname = "other"\n')
        targets = (("own", "test"), ("other", "test"), ("own", "lib"))
        tests = [unit(name, kind, [], mode="test") for name, kind in targets]
        of_tests = {u["pkg_id"]: packages["app 1.0.0"] | {"manifest_path": str(manifest)} for u in tests}
        plan = Plan({"units": tests, "roots": [0]}, of_tests, Scripts([]), 0)
        assert [plan.has_harness(i) for i in range(3)] == [False, True, True]
        text = manifest.read_text() + "[package] # own\nname = 'app'\nharness = false\n"
        for parser in {tomllib, None}:
            tests = [(t.get("name"), t.get("harness")) for t in tables(text, "test", parser)]
            assert tests == [("own", False), ("other", None)], tests
            assert tables(text, "lib", parser) == [{}] and tables(text, "bin", parser) == []
    with tempfile.TemporaryDirectory() as folder:
        own = Path(folder).resolve() / ("badx.exe" if os.name == "nt" else "badx")
        own.write_text("")
        own.chmod(0o755)
        assert compiler(str(own)) == str(own)
        if not shutil.which("badr") and not shutil.which("badx"):
            assert compiler(None, own.parent) == compiler("badx", own.parent) == str(own)
        try:
            compiler("no-such-badc", own.parent)
            raise AssertionError("a compiler that is not there")
        except SystemExit as e:
            assert "`no-such-badc`" in str(e.code)
    for name in ("output", "run/stdout"):
        with tempfile.TemporaryDirectory() as folder:
            output = Path(folder) / name
            output.parent.mkdir(exist_ok=True)
            output.write_text("cargo::rustc-link-arg=-x\ncargo:rustc-link-arg-bin=app=-y\nother\n")
            run = {"out_dir": f"{folder}/out"}
            assert Scripts.link_args(run, True, "app") == ["-x", "-y"]
            assert Scripts.link_args(run, False, "app") == ["-x"]


def arguments(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("action", choices=["build", "test", "check"])
    parser.add_argument("--badc", help="the compiler (default: badr or badx, on the PATH or beside this script)")
    parser.add_argument("--manifest-path")
    parser.add_argument("-p", "--package")
    parser.add_argument("--workspace", action="store_true", help="with --record: all packages")
    parser.add_argument("--exclude", action="append", default=[], metavar="NAME", help="but not this one")
    parser.add_argument("--list", action="store_true", help="print the targets of the record")
    parser.add_argument("--lib", action="store_true")
    parser.add_argument("--bin")
    parser.add_argument("--test")
    parser.add_argument("--example")
    parser.add_argument("--features")
    parser.add_argument("--no-default-features", action="store_true")
    parser.add_argument("--all-features", action="store_true")
    parser.add_argument("--profile")
    parser.add_argument("--target", help="badc's name of the target, such as linux-x64")
    parser.add_argument("--cargo-target", help="Cargo's name of the target")
    parser.add_argument("--target-dir", help="Cargo's directory for the build scripts and the checks")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--locked", action="store_true", help="fail if Cargo.lock would have to change")
    parser.add_argument("--record", help="write what Cargo says to this directory")
    parser.add_argument("--from-record", help="read it from there instead of asking Cargo")
    parser.add_argument("--keep", help="write the options for badc to this file")
    parser.add_argument(
        "--exe",
        action="append",
        default=[],
        metavar="NAME=PATH",
        help="a program of the package, for its integration tests",
    )
    parser.add_argument("-o", dest="out")
    parser.add_argument("-v", "--verbose", action="store_true")
    split = argv.index("--") if "--" in argv else len(argv)
    args = parser.parse_args(argv[:split])
    args.badc_options = argv[split + 1 :]
    return args


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return 0
    args = arguments(sys.argv[1:])
    if not args.record and not args.list:
        args.badc = compiler(args.badc)
    if args.from_record:
        record = json.loads((Path(args.from_record) / "cargo.json").read_text(encoding="utf-8"))
    else:
        record = ask_cargo(args)
    if args.record:
        Path(args.record).mkdir(parents=True, exist_ok=True)
        (Path(args.record) / "cargo.json").write_text(json.dumps(record), encoding="utf-8")
        return 0
    if args.list:
        packages = {p["id"]: p for p in record["packages"]}
        print("\n".join(selections(record["graph"], args.action, packages)))
        return 0
    return build(args, record)


if __name__ == "__main__":
    sys.exit(main())
