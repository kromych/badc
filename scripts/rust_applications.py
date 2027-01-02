#!/usr/bin/env python3
"""Check that badc builds large Rust applications and that they work.

    python3 scripts/rust_applications.py --badc target/release/badc --work DIR
    python3 scripts/rust_applications.py --badc target/release/badc --work DIR --app openvmm build boot
    python3 scripts/rust_applications.py --badc target/release/badc --work DIR report

The applications are cloud-hypervisor, Firecracker, OpenVMM with its build tool xflowey, and the
editor Zed, each at a commit that this file names. The steps, which all run unless some are given:

    fetch      gets the sources, those of the crates, and the images of the guests
    record     asks Cargo for the crates of the programs and of all tests (badr_cargo.py --record)
    reference  builds the program and the test programs of the workspace with rustc, and runs the tests
    build      builds the program with badc: at -O0 without and with parsed crates in the cache, and at -O
    start      runs badc's programs with options that print something and end, and compares that with
               what rustc's programs print
    packages   has the xflowey of rustc and those of badc restore the packages of OpenVMM, which have to
               be the same files. The build of OpenVMM takes them if it has none
    test       builds the test programs with badc at -O0 and at -O and runs them
    boot       boots Linux with badc's hypervisors under KVM, and has a shell in the guest compute
    windows    runs OpenVMM's own test that boots Windows Server 2022; only when it is named, see below
    report     prints the results, with the tests that differ from rustc's

What is in DIR from an earlier run is used again. Results are kept for each compiler, by the hash
of its file, so a run that was stopped goes on, and one with another compiler builds only what
depends on it. --again repeats what has failed.

The work is done in holds of --hold seconds. Each hold has the lock --lock if one is given, and
runs in a docker container (--container IMAGE, or --container APP=IMAGE) or else under
scripts/capped.py, with at most --gib of memory. The container has /dev/kvm, no other
privileges, and sees only DIR, this repository, and the folders of Cargo and rustup.
--dockerfile prints what an image with the libraries of all four is made from. Linux x86-64 only.

Only `fetch` and `packages` have a network. All others have the loopback device alone, so neither
a build, a program, nor a test reaches another machine. The images of the guests are checked
against their sha256. That of Windows has 32 GB; --windows DIR2 names a folder that has it, which
is only read.
What else is not source has to be there:

    DIR/given/webrtc            libwebrtc with its headers for Zed, which would fetch it otherwise
    DIR/given/pipette.exe       for `windows`: the agent in the guest; OpenVMM's guide has the build
"""

from __future__ import annotations

import argparse
import concurrent.futures
import contextlib
import dataclasses
import fcntl
import gzip
import hashlib
import io
import itertools
import json
import os
import pty
import re
import select
import shutil
import signal
import socket
import stat
import struct
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
import urllib.request
from collections.abc import Callable, Iterator
from pathlib import Path

import badr_cargo

REPO = Path(__file__).resolve().parents[1]
TOOLCHAIN = "1.101.0"
DOCKERFILE = """FROM fedora:45
RUN dnf install -y --setopt=install_weak_deps=False gcc gcc-c++ make cmake ninja-build clang \
clang-devel lld llvm git pkgconf-pkg-config perl-core python3 openssl-devel libzstd-devel \
libseccomp-devel libseccomp-static protobuf-compiler protobuf-devel dtc nasm acpica-tools iproute \
e2fsprogs dosfstools mtools qemu-img musl-gcc alsa-lib-devel fontconfig-devel glib2-devel \
libva-devel wayland-devel libxcb-devel libxkbcommon-x11-devel vulkan-loader sqlite-devel \
mesa-vulkan-drivers xorg-x11-server-Xvfb dejavu-sans-fonts bsdtar unzip bzip2 patchelf gh which \
procps-ng findutils diffutils xz jq && dnf clean all
"""
KERNEL = (
    "https://github.com/cloud-hypervisor/linux/releases/download/ch-release-v7.2.8-20261223/vmlinux-x86_64",
    "411c9a182248585659abd47edfdd5e385e712a2b6883353f7c0d594d0dfdff6c",
)
USERSPACE = (
    "https://dl-cdn.alpinelinux.org/alpine/v3.23/releases/x86_64/alpine-minirootfs-3.23.2-x86_64.tar.gz",
    "b50bf42e519420ca2be48dd0efa22aa087c708d0602b67d413406533bef9dab5",
)
# One of the images of Microsoft's public tests for OpenVMM.
WINDOWS = (
    "https://hvlitetestvhds.blob.core.windows.net/vhds/"
    "WindowsServer-2022-datacenter-core-smalldisk-g2-20348.1906.230803.vhd",
    "73a7c595105e239e16d4cb2401566380504c62bf011bdeeabb00bf25b6963a15",
)
WINDOWS_TEST = "multiarch::openvmm_uefi_x64_windows_datacenter_core_2022_x64_boot"

STEPS = ("fetch", "record", "reference", "build", "start", "packages", "test", "boot", "windows", "report")
ONLINE = ("packages",)  # the steps in holds that have a network
MORE = 75  # the exit status of a hold that has left work for the next one


@dataclasses.dataclass(frozen=True)
class Application:
    url: str
    commit: str
    package: str
    version: str
    exclude: tuple[str, ...] = ()  # packages whose tests are not in the record
    features: tuple[str, ...] = ()
    needs: str = ""  # a file that has to be there, in DIR
    # Tests of whole machines, which need images and privileges. They are built and do not run.
    machines: tuple[str, ...] = ()
    machine_flags: str = ""  # the flags for rustc with which the sources have them
    prints: tuple[str, ...] = ("--version", "--help")  # the options for `start`
    has_tests: bool = True  # False: those of another application have the ones of this
    # How to boot `{kernel}` with `{initrd}` and `{cmdline}`; `{config}` is a file with CONFIG.
    boot: tuple[str, ...] = ()
    stop: str = "poweroff -f"


# What OpenVMM's own CI leaves out of its unit tests, and the tests of whole machines.
OPENVMM_EXCLUDE = (
    "cca_tests guest_test_uefi inspect_derive mesh_derive pal_async_test save_restore_derive "
    "test_with_tracing_macro vmm_test_macros vmm_tests xtask_fuzz fuzz_chipset fuzz_disk_layered "
    "fuzz_firmware_uefi fuzz_guestmem fuzz_ide fuzz_inspect fuzz_mesh_protobuf fuzz_mesh_ttrpc "
    "fuzz_nvme_driver fuzz_pcie fuzz_scsi_buffers fuzz_sparse_mmap fuzz_storvsp fuzz_ucs2 fuzz_x86emu"
)
APPLICATIONS = {
    "cloud-hypervisor": Application(
        "https://github.com/cloud-hypervisor/cloud-hypervisor.git",
        "96bd3afd6d618102dcd4ca4782276468bb62f3ab",
        "cloud-hypervisor",
        "55.0",
        boot=("--kernel", "{kernel}", "--initramfs", "{initrd}", "--cmdline", "{cmdline}", "--cpus", "boot=2",
              "--memory", "size=512M", "--serial", "tty", "--console", "off"),
        machines=("-p cloud-hypervisor --test integration", "-p cloud-hypervisor --test integration_cvm"),
        machine_flags="--cfg devcli_testenv",
    ),
    "firecracker": Application(
        "https://github.com/firecracker-microvm/firecracker.git",
        "2877ca690fcb45557ec9322bd5cca36a5883d941",
        "firecracker",
        "1.19.0",
        boot=("--no-api", "--config-file", "{config}"),
        stop="reboot -f",
    ),
    "xflowey": Application(
        "https://github.com/microsoft/openvmm.git",
        "f5fbeb5b0eacb8540bdf2a7103d747e756260b65",
        "flowey_hvlite",
        "of OpenVMM 0.6.0",
        has_tests=False,
    ),
    "openvmm": Application(
        "https://github.com/microsoft/openvmm.git",
        "f5fbeb5b0eacb8540bdf2a7103d747e756260b65",
        "openvmm",
        "0.6.0",
        exclude=tuple(OPENVMM_EXCLUDE.split()),
        features=("--all-features",),
        # It does not see this kernel's power-off, and has no keyboard controller for `reboot=k`.
        boot=("--kernel", "{kernel}", "--initrd", "{initrd}", "--cmdline", "{cmdline} reboot=a", "--processors", "2",
              "--memory", "512MB", "--com1", "console", "--guest-reset-action", "exit"),
        stop="reboot -f",
        machines=("-p vmm_tests --test tests",),
    ),
    "zed": Application(
        "https://github.com/zed-industries/zed.git",
        "19a29e344f5a187606f8ee865563b26dd458bfc3",
        "zed",
        "1.35.0 (development)",
        needs="given/webrtc/lib/libwebrtc.a",
        prints=("--help", "--system-specs", "--printenv", "--dump-all-actions", "--no-such-option"),
    ),
}
CMDLINE = "console=ttyS0 reboot=k panic=1 rdinit=/init"
CONFIG = {
    "boot-source": {"kernel_image_path": "{kernel}", "initrd_path": "{initrd}", "boot_args": "{cmdline} pci=off"},
    "drives": [],
    "machine-config": {"vcpu_count": 2, "mem_size_mib": 512},
}
# Where the system's native libraries are, which the build scripts name.
OPTIONS = ("--sysroot=/",)
INIT = """#!/bin/sh
mount -t proc proc /proc
mount -t sysfs sys /sys
mount -t devtmpfs dev /dev
echo "guest: ready"
exec /bin/sh
"""
# The shell computes this, and so does `boot`.
COUNT = 200000
COMMANDS = f'echo "guest: $(uname -sr), $(nproc) processors, sum $(seq 1 {COUNT} | sha256sum | cut -c1-16)"'


@dataclasses.dataclass
class Done:
    status: int | None  # None: the time was up
    text: str
    seconds: float
    peak_mib: int


def run(command: list[str], seconds: float, cwd: Path | None = None, env: dict[str, str] | None = None) -> Done:
    """Runs a command in a session of its own, which ends with it. The peak is that of its largest process."""
    start = time.monotonic()
    with tempfile.TemporaryFile() as output:
        child = subprocess.Popen(
            command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, stdout=output, stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        pid, status, usage = 0, 0, None
        while not pid and time.monotonic() - start < seconds:
            pid, status, usage = os.wait4(child.pid, os.WNOHANG)
            time.sleep(0 if pid else 0.05)
        try:
            os.killpg(child.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):  # macOS refuses for a group that has ended
            pass
        is_late = not pid
        if is_late:
            _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        output.seek(0)
        text = output.read().decode("utf-8", "replace")
    return Done(None if is_late else child.returncode, text, time.monotonic() - start, usage.ru_maxrss // 1024)


# The results of tests.

def statuses(text: str) -> dict[str, str]:
    """What the output of a test program says about each test."""
    found = re.findall(r"^test (.+?)(?: - should panic(?: .*)?)? \.\.\. (ok|FAILED|ignored)", text, re.M)
    return {name: {"FAILED": "failed"}.get(how, how) for name, how in found}


def listed(text: str) -> list[str]:
    return re.findall(r"^(\S.*): test$", text, re.M)


def programs_of(tests: Path) -> list[str]:
    """The programs of its package that the integration tests in a folder run."""
    texts = (file.read_text(encoding="utf-8") for file in tests.rglob("*.rs"))
    return sorted({exe for text in texts for exe in re.findall(r"\bCARGO_BIN_EXE_([\w-]+)", text)})


def run_tests(program: Path, cwd: Path, env: dict[str, str], has_harness: bool, retries: int = 60) -> dict[str, str]:
    """The result of each test. One that fails, or has no result since the program ended early,
    runs again in a process of its own."""
    if not has_harness:
        done = run([str(program)], 300, cwd, env)
        return {"main": "ok" if done.status == 0 else "failed" if done.status is not None else "timeout"}
    names = listed(run([str(program), "--list"], 60, cwd, env).text)
    done = run([str(program), "--test-threads=4"], 600, cwd, env)
    found = statuses(done.text)
    results = {}
    for name in names:
        how = found.get(name, "failed")
        if how == "failed" and retries:
            retries -= 1
            alone = run([str(program), "--exact", name, "--test-threads=1"], 120, cwd, env)
            if alone.status is None:
                how = "timeout"
            elif alone.status == 0 and statuses(alone.text).get(name, "ok") == "ok":
                how = "ok alone"
        results[name] = how
    if not names and done.status != 0:
        results["(program)"] = "failed"
    return results


def compare(ours: dict[str, str], theirs: dict[str, str] | None) -> dict[str, list[str]]:
    """The tests of a program by what badc's and rustc's builds of it do."""
    groups: dict[str, list[str]] = {"passed": [], "ignored": [], "failed": [], "both": []}
    for name, how in ours.items():
        other = (theirs or {}).get(name)
        if how == "ignored":
            groups["ignored"].append(name)
        elif how.startswith("ok"):
            groups["passed"].append(name)
        elif other is not None and not other.startswith("ok"):
            groups["both"].append(name)
        else:
            groups["failed"].append(name)
    groups["unlike"] = sorted(set(theirs) ^ set(ours)) if theirs is not None else []
    return groups


def key_of(package: str, target: dict) -> str:
    """The options of badr_cargo.py for a target, as it lists them."""
    kinds = set(target["kind"])
    kind = "--lib" if kinds & badr_cargo.LIB_KINDS else f"--{min(kinds)} {target['name']}"
    return f"-p {package} {kind}"


def compiler_stats(text: str) -> dict[str, int]:
    """The number of crates and of functions, from `badr_cargo.py -v` and `BADC_RUST_STATS`."""
    found = {}
    if m := re.search(r"^badr_cargo: (\d+) crates", text, re.M):
        found["crates"] = int(m[1])
    if m := re.search(r"prune=.*?fns=(\d+)/", text):
        found["functions"] = int(m[1])
    return found


def unordered(text: str) -> str:
    """The text, or if it is JSON, its value with sorted lists: those that come from a hash table
    have another order in each run."""
    def ordered(value: object) -> object:
        if isinstance(value, dict):
            return {key: ordered(value[key]) for key in sorted(value)}
        return sorted(map(ordered, value), key=json.dumps) if isinstance(value, list) else value

    try:
        return json.dumps(ordered(json.loads(text)))
    except ValueError:
        return text


def errors(text: str) -> list[str]:
    told = [line for line in text.splitlines() if not line.startswith(("rust-stats", "rust-sema-phase"))]
    lines = [line for line in told if re.search(r"\berror\b|^badc: |panicked|undefined", line)]
    return [line[:400] for line in (lines or told[-3:])[:5]]


def outcome(done: Done) -> dict:
    status = "timeout" if done.status is None else done.status
    result = {"rc": status, "seconds": round(done.seconds, 1), "peak_mib": done.peak_mib}
    told = errors(done.text)
    if done.status and not 0 < done.status < 192:  # badr_cargo.py gives a signal of badc as its own status
        told.insert(0, f"ended by signal {-done.status % 256}, which is 9 if the memory was not enough")
    return result | ({"errors": told} if status else {})


NO_PROGRAM = {"rc": 1, "seconds": 0, "errors": ["a program to run is not built"]}
Jobs = Iterator[tuple[str, Callable[[], "dict | None"]]]


class Work:
    """The folders of a run, its results, and the steps that a hold does."""

    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.folder = args.work
        self.tag = digest(args.badc)[:12]
        self.levels = [level.strip("-") for level in args.level]
        self.stop = time.monotonic() + args.hold
        self.results: dict[tuple[str, str, str], dict] = {}
        (self.folder / "results").mkdir(parents=True, exist_ok=True)
        for file in (self.file("rustc"), self.file(self.tag)):
            for line in file.read_text(encoding="utf-8").splitlines() if file.exists() else []:
                result = json.loads(line)
                self.results[result["step"], result["app"], result["key"]] = result

        # How each step makes its jobs, and how many of them run at once.
        self.kinds: dict[str, tuple[Callable[[str], Jobs], int]] = {
            "record": (self.records, 1), "programs": (self.programs, 1), "reference": (self.reference, 2),
            "build": (self.builds, 1), "start": (self.starts, 1), "packages": (self.packages, 1),
            "test": (self.tests, args.jobs), "boot": (self.boots, 1), "windows": (self.windows, 1),
        }

    def file(self, tag: str) -> Path:
        return self.folder / "results" / f"{tag}.jsonl"

    def source(self, name: str) -> Path:
        return self.folder / "src" / name

    def record(self, name: str, what: str) -> Path:
        return self.folder / "record" / f"{name}-{what}"

    def done(self, step: str, name: str, key: str) -> bool:
        """Whether a result is there. One of the preparations counts only if it is good."""
        result = self.results.get((step, name, key))
        is_needed = step == "record" or key == "all" or self.args.again
        is_bad = result is not None and (result["rc"] or "failed" in result.get("tests", {}).values())
        return result is not None and not (is_needed and is_bad)

    def add(self, step: str, name: str, key: str, result: dict) -> None:
        result = {"step": step, "app": name, "key": key, **result}
        self.results[step, name, key] = result
        is_ours = step not in ("record", "programs", "reference") and key != "rustc"
        with self.file(self.tag if is_ours else "rustc").open("a") as file:
            file.write(json.dumps(result) + "\n")
        tests = result.get("tests")
        said = f"{sum(h.startswith('ok') for h in tests.values())} of {len(tests)} tests" if tests else ""
        why = "" if not result["rc"] else f" rc {result['rc']} {' | '.join(result.get('errors', []))[:400]}"
        print(f"{time.strftime('%H:%M')} {name} {step} {key}: {result['seconds']:.0f} s {said}{why}", flush=True)

    def cache(self, name: str) -> Path:
        """Where badc keeps the parsed crates of an application."""
        return self.folder / "cache" / self.tag / name

    def env(self, name: str, **extra: str) -> dict[str, str]:
        """The environment of Cargo, badc, and the tests, with what `.cargo/config.toml` adds."""
        env = {
            **os.environ, "CARGO_TARGET_DIR": str(self.source(name) / "target"), "CARGO_INCREMENTAL": "0",
            "CARGO_TERM_COLOR": "never", "CARGO_BUILD_JOBS": str(self.args.threads), "RUSTUP_TOOLCHAIN": TOOLCHAIN,
            "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_PROFILE_RELEASE_DEBUG": "0", "RUST_BACKTRACE": "0",
            "CARGO_NET_OFFLINE": "true", "XDG_CACHE_HOME": str(self.cache(name)), "BADC_RUST_STATS": "1",
            "LK_CUSTOM_WEBRTC": str(self.folder / "given/webrtc"),  # for the crate webrtc-sys
        }
        config = self.source(name) / ".cargo" / "config.toml"
        if config.exists():
            for key, value in tomllib.loads(config.read_text(encoding="utf-8")).get("env", {}).items():
                if isinstance(value, dict):
                    text = value["value"]
                    value = str(self.source(name) / text) if value.get("relative") else text
                env.setdefault(key, value)
        return env | extra

    def badr_cargo(self, name: str, *words: str, limit: float = 840, **extra: str) -> Done:
        command = [sys.executable, str(REPO / "scripts/badr_cargo.py"), *words]
        done = run(command, limit, self.source(name), self.env(name, **extra))
        if done.status:
            log = self.folder / "log" / self.tag / f"{name}-{time.time_ns()}.log"
            log.parent.mkdir(parents=True, exist_ok=True)
            log.write_text(f"{' '.join(command)}\n{done.text}", encoding="utf-8")
        return done

    def cargo(self, name: str, what: str = "tests") -> dict:
        return json.loads((self.record(name, what) / "cargo.json").read_text(encoding="utf-8"))

    # The steps. Each gives its work as names with functions, which return a result, or None if
    # the time was up and the next hold goes on.

    def records(self, name: str) -> Jobs:
        app = APPLICATIONS[name]
        manifest = ["--manifest-path", str(self.source(name) / "Cargo.toml"), "--locked"]

        def ask(what: str, words: list[str], **extra: str) -> Callable[[], dict | None]:
            def job() -> dict | None:
                done = self.badr_cargo(name, *words, *manifest, "--record", str(self.record(name, what)), **extra)
                return None if done.status is None else outcome(done)
            return job

        program = ["build", "-p", app.package, "--bin", app.package]
        yield "dev", ask("dev", [*program, "--profile", "dev"])
        yield "release", ask("release", [*program, "--profile", "release"])
        if not app.has_tests:
            return
        left_out = [word for package in app.exclude for word in ("--exclude", package)]
        yield "tests", ask("tests", ["test", "--workspace", *left_out, *app.features])
        flags = {"RUSTFLAGS": app.machine_flags} if app.machine_flags else {}
        for number, options in enumerate(app.machines):
            yield f"machines-{number}", ask(f"machines-{number}", ["test", *options.split()], **flags)

    def programs(self, name: str) -> Jobs:
        """rustc's builds: the program, whose time counts, since only what the record has needed
        is there, and the test programs, which stay where Cargo puts them."""
        app = APPLICATIONS[name]

        def program(profile: str) -> dict:
            command = ["cargo", "build", "-p", app.package, "--bin", app.package, "--profile", profile, "--locked",
                       "--message-format=json"]
            env = self.env(name, CARGO_PROFILE_RELEASE_LTO="off")
            done = run(command, self.args.build_limit, self.source(name), env)
            return outcome(done) | {"program": (re.findall(r'"executable":"([^"]+)"', done.text) or [""])[-1]}

        def job() -> dict | None:
            left_out = [word for package in app.exclude for word in ("--exclude", package)]
            command = ["cargo", "test", "--workspace", "--tests", "--no-run", "--locked",
                       "--message-format=json", *left_out, *app.features]
            done = run(command, 840, self.source(name), self.env(name))
            if done.status is None:
                return None
            messages = [json.loads(line) for line in done.text.splitlines() if line.startswith('{"reason"')]
            packages = {p["id"]: p["name"] for p in self.cargo(name)["packages"]}
            built = [m for m in messages if m["reason"] == "compiler-artifact" and m.get("executable")]
            built = [m for m in built if m["profile"]["test"]]
            tests = {key_of(packages[m["package_id"]], m["target"]): m["executable"] for m in built}
            return outcome(done) | {"built": tests}

        yield "dev", lambda: program("dev")
        yield "release", lambda: program("release")
        if app.has_tests:
            yield "all", job

    def targets(self, name: str) -> Iterator[tuple[str, Path, dict[str, str], bool]]:
        """The test programs of a record: the options that select each, the folder in which it
        runs, its variables, and whether it has the harness of the compiler."""
        record = self.cargo(name)
        packages = {p["id"]: p for p in record["packages"]}
        plan = badr_cargo.Plan(record["graph"], packages, badr_cargo.Scripts([]), record["graph"]["roots"][0])
        for index in record["graph"]["roots"]:
            unit = record["graph"]["units"][index]
            package = packages[unit["pkg_id"]]
            key = key_of(package["name"], unit["target"])
            if unit["mode"] == "test" and self.args.only in key:
                env = badr_cargo.package_env(package, unit["target"])
                yield key, Path(package["manifest_path"]).parent, env, plan.has_harness(index)

    def reference(self, name: str) -> Jobs:
        if not APPLICATIONS[name].has_tests:
            return
        built = self.results["programs", name, "all"]["built"]
        for key, cwd, env, has_harness in self.targets(name):
            def job(key: str = key, cwd: Path = cwd, env: dict = env, has: bool = has_harness) -> dict:
                start = time.monotonic()
                # The tests of a crate of macros need the libraries of rustc, as Cargo gives them.
                libraries = run(["rustc", "--print", "target-libdir"], 60, None, self.env(name)).text.strip()
                extra = {"LD_LIBRARY_PATH": f"{libraries}:{Path(libraries).parents[2]}"}
                tests = run_tests(Path(built[key]), cwd, self.env(name, **env, **extra), has)
                return {"rc": 0, "seconds": round(time.monotonic() - start, 1), "tests": tests}

            if key in built:
                yield key, job

    def program(self, name: str, key: str) -> Path:
        return self.folder / "out" / self.tag / f"{name}-{key.split()[0]}"

    def compile(self, name: str, record: str, level: str, output: Path, *words: str) -> Done:
        """Builds a target of a test record with badc."""
        return self.badr_cargo(
            name, *words, "-v", "--from-record", str(self.record(name, record)), "--badc", str(self.args.badc),
            "-o", str(output), "--", *OPTIONS, *self.args.option, *["-O"] * (level == "-O"), limit=self.args.build_limit,
        )

    def builds(self, name: str) -> Jobs:
        package = APPLICATIONS[name].package
        for key, what, is_cold in (("O0 first", "dev", True), ("O0", "dev", False), ("O", "release", False)):
            def job(what: str = what, is_cold: bool = is_cold, key: str = key) -> dict:
                output = self.program(name, key)
                output.parent.mkdir(parents=True, exist_ok=True)
                words = ["build", "-v", "-p", package, "--bin", package, "--from-record", str(self.record(name, what)),
                         "--badc", str(self.args.badc), "-o", str(output), "--", *OPTIONS, *self.args.option]
                if is_cold:
                    shutil.rmtree(self.cache(name), ignore_errors=True)
                done = self.badr_cargo(name, *words, limit=self.args.build_limit)
                return outcome(done) | compiler_stats(done.text)

            if f"-{key.split()[0]}" in self.args.level:
                yield key, job

    def starts(self, name: str) -> Jobs:
        """What the program prints for some options, beside that of rustc's build."""
        app = APPLICATIONS[name]

        def said(program: str, option: str, folder: str) -> tuple[int | None, str]:
            link = Path(folder) / app.package
            link.unlink(missing_ok=True)
            link.symlink_to(program)  # a program can print its own name
            done = run([str(link), option], 60, self.source(name), self.env(name))
            return done.status, unordered(re.sub(r"\b\d{4}-\d\d-\d\dT[\d:.]+", "(time)", done.text))

        def job(key: str, profile: str) -> dict:
            theirs = self.results.get(("programs", name, profile), {}).get("program")
            if not theirs or not self.program(name, key).exists():
                return NO_PROGRAM
            start = time.monotonic()
            with tempfile.TemporaryDirectory() as folder:
                unlike = [option for option in app.prints
                          if said(str(self.program(name, key)), option, folder) != said(theirs, option, folder)]
            result = {"rc": 1 if unlike else 0, "seconds": round(time.monotonic() - start, 1)}
            return result | ({"errors": [f"another result than rustc's with {' '.join(unlike)}"]} if unlike else {})

        for key, profile in (("O0", "dev"), ("O", "release")):
            if key in self.levels:
                yield key, lambda key=key, profile=profile: job(key, profile)

    def packages(self, name: str) -> Jobs:
        """What xflowey restores, as the hash of all names and contents."""
        source = self.source(name)

        def job(key: str) -> dict:
            for folder in (".packages", "flowey-persist", "flowey-out"):
                shutil.rmtree(source / folder, ignore_errors=True)
            theirs = self.results.get(("programs", name, "dev"), {}).get("program")
            program = theirs if key == "rustc" else self.program(name, key)
            done = run([str(program), "pipeline", "run", "restore-packages"], 840, source, self.env(name))
            files = sorted(path for path in (source / ".packages").rglob("*") if path.is_symlink() or path.is_file())
            kinds = [f"{f.relative_to(source)} {os.readlink(f) if f.is_symlink() else digest(f)}" for f in files]
            result = outcome(done) | {"files": len(files), "hash": hashlib.sha256("\n".join(kinds).encode()).hexdigest()}
            expected = self.results.get(("packages", name, "rustc"), result)
            if not result["rc"] and (not files or expected["hash"] != result["hash"]):
                result |= {"rc": 1, "errors": [f"{len(files)} files, not the {expected['files']} of rustc's build"]}
            packages = self.source("openvmm") / ".packages"
            if not result["rc"] and not packages.exists():
                shutil.copytree(source / ".packages", packages, symlinks=True)
            return result

        for key in ("rustc", *self.levels) if name == "xflowey" else ():
            yield key, lambda key=key: job(key)

    def tests(self, name: str) -> Jobs:
        if not APPLICATIONS[name].has_tests:
            return
        for level, (key, cwd, env, has_harness) in ((l, t) for l in self.args.level for t in self.targets(name)):
            def job(level: str = level, key: str = key, cwd: Path = cwd, env: dict = env, has: bool = has_harness) -> dict:
                # Some programs look for files from the folder in which they are.
                folder = self.source(name) / "target/badc" / level.strip("-")
                output = folder / re.sub(r"\W+", "-", key).strip("-")
                output.parent.mkdir(parents=True, exist_ok=True)
                given = []
                for exe in programs_of(cwd / "tests") if " --test " in key else ():
                    program = output.with_suffix(".programs") / exe
                    program.parent.mkdir(exist_ok=True)
                    given += ["--exe", f"{exe}={program}"]
                    done = self.compile(name, "tests", level, program, "build", *key.split()[:2], "--bin", exe)
                    if done.status != 0:
                        return outcome(done)
                done = self.compile(name, "tests", level, output, "test", *key.split(), *given)
                result = outcome(done) | compiler_stats(done.text)
                if not result["rc"]:
                    result["tests"] = run_tests(output, cwd, self.env(name, **env), has)
                    if all(how.startswith("ok") or how == "ignored" for how in result["tests"].values()):
                        output.unlink()
                        shutil.rmtree(output.with_suffix(".programs"), ignore_errors=True)
                return result

            yield f"{level} {key}", job
        for level in self.args.level:
            for number, options in enumerate(APPLICATIONS[name].machines if self.args.only in "machines" else ()):
                yield f"{level} machines {options}", lambda l=level, n=number: self.machine(name, n, l.strip("-"))[0]

    def machine(self, name: str, number: int, key: str) -> tuple[dict, Path]:
        """Builds a test program for whole machines, and gives its path."""
        program = self.folder / "out" / self.tag / f"{name}-machines-{number}-{key}"
        program.parent.mkdir(parents=True, exist_ok=True)
        options = APPLICATIONS[name].machines[number].split()
        done = self.compile(name, f"machines-{number}", f"-{key}", program, "test", *options)
        return outcome(done) | compiler_stats(done.text) | ({} if done.status else {"tests": {}}), program

    def boots(self, name: str) -> Jobs:
        for key in self.levels:
            if APPLICATIONS[name].boot:
                yield key, lambda key=key: self.boot(name, self.program(name, key))

    def boot(self, name: str, program: Path) -> dict:
        app, boot = APPLICATIONS[name], self.folder / "boot"
        if not program.exists():
            return NO_PROGRAM
        kernel, initrd = place(KERNEL, boot), boot / "initramfs.gz"
        initrd.write_bytes(initramfs(place(USERSPACE, boot).read_bytes()))
        values = {"kernel": str(kernel), "initrd": str(initrd), "cmdline": CMDLINE}
        config = boot / "config.json"
        config.write_text(fill(json.dumps(CONFIG), values), encoding="utf-8")
        command = [str(program), *(fill(word, values | {"config": str(config)}) for word in app.boot)]
        start = time.monotonic()
        talk = Console(command)
        result: dict = {"rc": 1}
        if talk.wait_for(r"^guest: ready", 60):
            ready = round(time.monotonic() - start, 1)
            talk.send(COMMANDS)
            total = hashlib.sha256("".join(f"{i}\n" for i in range(1, COUNT + 1)).encode()).hexdigest()[:16]
            if found := talk.wait_for(rf"^guest: (Linux \S+, \d+ processors), sum {total}", 60):
                result = {"rc": 0, "guest": found[1], "ready": ready}
            talk.send(app.stop)
        result |= {"exit": talk.close(20), "seconds": round(time.monotonic() - start, 1)}
        if result["exit"] != 0:
            result["rc"] = 1
        (boot / f"{program.name}-{self.tag}.log").write_text(talk.text, encoding="utf-8")
        return result | ({"errors": talk.text.splitlines()[-5:]} if result["rc"] else {})

    def windows(self, name: str) -> Jobs:
        """A test of OpenVMM, both built by badc: Windows starts, and the agent in it answers.
        The test keeps what the guest writes in memory."""
        def job(key: str) -> dict:
            if not self.program(name, key).exists():
                return NO_PROGRAM
            program = self.folder / "out" / self.tag / f"{name}-machines-0-{key}"
            built = {"rc": 0} if program.exists() else self.machine(name, 0, key)[0]
            if built["rc"]:
                return built
            content = self.folder / "windows" / key
            images = self.args.windows or self.folder / "given"
            for file, place in ((self.program(name, key), "x86_64-unknown-linux-gnu/openvmm"),
                                (self.folder / "given/pipette.exe", "x86_64-pc-windows-msvc/pipette.exe")):
                (content / place).parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(file, content / place)
            (content / "out").mkdir(exist_ok=True)
            env = self.env(name, VMM_TESTS_CONTENT_DIR=str(content), TEST_OUTPUT_PATH=str(content / "out"),
                           VMM_TEST_IMAGES=str(images), NEXTEST_EXECUTION_MODE="process-per-test")
            done = run([str(program), "--exact", WINDOWS_TEST], 600, self.source(name), env)
            (content / f"{self.tag}.log").write_text(done.text, encoding="utf-8")
            result = outcome(done)
            # The output of the program is between the name of the test and its result.
            if not result["rc"] and "test result: ok. 1 passed" not in done.text:
                result |= {"rc": 1, "errors": ["the test did not run"]}
            return result

        for key in self.levels if name == "openvmm" else ():
            yield key, lambda key=key: job(key)

    def hold(self) -> int:
        """Does the steps until the time is over. Gives MORE if something is left."""
        wanted = [k for k in self.kinds if k in self.args.steps or k == "programs" and "reference" in self.args.steps]

        def one(key: str, job: Callable[[], dict | None]) -> tuple[str, dict | None]:
            return key, None if time.monotonic() > self.stop else job()

        for name, step in ((name, step) for name in self.args.app for step in wanted):
            jobs, count = self.kinds[step]
            todo = [work for work in jobs(name) if not self.done(step, name, work[0])]
            is_left = False
            with concurrent.futures.ThreadPoolExecutor(count) as pool:
                for done in concurrent.futures.as_completed([pool.submit(one, *work) for work in todo]):
                    key, result = done.result()
                    if result is None:
                        is_left = True
                        continue
                    self.add(step, name, key, result)
                    if result["rc"] and (step == "record" or key == "all") and not result.get("built"):
                        pool.shutdown(cancel_futures=True)
                        return 1
            if is_left:
                return MORE
        return 0

    def report(self) -> int:
        """Prints the results, and what is not as it should be."""
        is_good = True
        for name in self.args.app:
            app = APPLICATIONS[name]
            print(f"{name} {app.version} ({app.commit[:10]})")
            for (step, of, key), result in self.results.items():
                is_program = step == "programs" and key != "all"
                if of != name or step not in ("build", "start", "packages", "boot", "windows") and not is_program:
                    continue
                is_good &= not result["rc"]
                facts = ("crates", "functions", "files", "guest", "exit")
                about = ", ".join(f"{k} {result[k]}" for k in facts if k in result)
                more = f", {result['peak_mib'] / 1024:.1f} GiB" if "peak_mib" in result else ""
                how = f"{result['seconds']:.0f} s{more}, {about}" if not result["rc"] else f"FAILED {result['errors']}"
                print(f"  {'rustc' if is_program else step} {key}: {how}")
            for level in ("-O0", "-O"):
                ours = {k[2].partition(" ")[2]: r for k, r in self.results.items()
                        if k[:2] == ("test", name) and k[2].startswith(level + " ")}
                total, lines = self.summary(name, ours)
                built = sum(not r["rc"] for r in ours.values())
                is_good &= built == len(ours) and not total["failed"]
                if ours:
                    print(f"  tests {level}: {built} of {len(ours)} programs built, {total['passed']} tests passed, "
                          f"{total['failed']} failed, {total['both']} failed with rustc too, {total['ignored']} ignored")
                    print("".join(f"    {line}\n" for line in lines), end="")
            for line in self.missing(name):
                is_good = False
                print(f"  NO RESULT: {line}")
        return 0 if is_good else 1

    def missing(self, name: str) -> Iterator[str]:
        """The steps that have not run to their end, `windows` only if it is one of this run."""
        for step, (jobs, _) in self.kinds.items():
            if step == "windows" and step not in self.args.steps:
                continue
            try:
                keys = [key for key, _ in jobs(name)]
            except (KeyError, FileNotFoundError):  # a step that it builds on has no result
                yield step
                continue
            left = [key for key in keys if (step, name, key) not in self.results]
            left += [key for key in keys if step == "record" and self.results.get((step, name, key), {}).get("rc")]
            if left:
                yield f"{step}: {len(left)} of {len(keys)}, such as {left[0]}"

    def summary(self, name: str, ours: dict[str, dict]) -> tuple[dict[str, int], list[str]]:
        """The numbers of tests in each group, and a line for each that needs a look."""
        total = {"passed": 0, "ignored": 0, "failed": 0, "both": 0}
        lines = []
        said = {"failed": "fails with badc", "both": "fails with rustc too", "unlike": "is in one of the two programs"}
        for key, result in sorted(ours.items()):
            if result["rc"]:
                lines.append(f"{key}: NOT BUILT {' | '.join(result['errors'])[:300]}")
                continue
            groups = compare(result["tests"], self.results.get(("reference", name, key), {}).get("tests"))
            for group in total:
                total[group] += len(groups[group])
            lines += [f"{key}: {test} {what}" for group, what in said.items() for test in groups[group]]
        return total, lines


class Console:
    """A program on a terminal of its own, as the hypervisors want it for a serial port."""

    def __init__(self, command: list[str]) -> None:
        self.master, slave = pty.openpty()
        self.child = subprocess.Popen(command, stdin=slave, stdout=slave, stderr=slave, start_new_session=True)
        os.close(slave)
        self.text = ""

    def read(self, seconds: float) -> bool:
        """Reads what is there. False: the other side is closed."""
        if not select.select([self.master], [], [], seconds)[0]:
            return True
        try:
            data = os.read(self.master, 65536)
        except OSError:
            return False
        self.text += data.decode("utf-8", "replace").replace("\r", "")
        return bool(data)

    def wait_for(self, pattern: str, seconds: float) -> re.Match[str] | None:
        end = time.monotonic() + seconds
        is_open = True
        while not (found := re.search(pattern, self.text, re.M)) and is_open and time.monotonic() < end:
            is_open = self.read(0.5)
        return found

    def send(self, line: str) -> None:
        os.write(self.master, line.encode() + b"\n")

    def close(self, seconds: float) -> int | str:
        """The exit status, or `killed` if the program does not end by itself."""
        end = time.monotonic() + seconds
        while self.child.poll() is None and time.monotonic() < end:
            if not self.read(0.2):
                time.sleep(0.2)
        status = self.child.poll()
        if status is None:
            os.killpg(self.child.pid, signal.SIGKILL)
            self.child.wait()
        os.close(self.master)
        return "killed" if status is None else status


def fill(text: str, values: dict[str, str]) -> str:
    for name, value in values.items():
        text = text.replace("{" + name + "}", value)
    return text


def digest(path: Path) -> str:
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def place(image: tuple[str, str], folder: Path) -> Path:
    return folder / image[0].rsplit("/", 1)[1]


def download(image: tuple[str, str], folder: Path, seconds: float = 600) -> None:
    """Gets a file, whose hash is checked once, when it arrives."""
    (url, sha256), path = image, place(image, folder)
    folder.mkdir(parents=True, exist_ok=True)
    if not path.exists():
        part = path.with_name(path.name + ".part")
        end = time.monotonic() + seconds
        with urllib.request.urlopen(url, timeout=60) as source, part.open("wb") as file:
            while data := source.read(1 << 20):
                file.write(data)
                if time.monotonic() > end:
                    raise TimeoutError(url)
        if (found := digest(part)) != sha256:
            raise SystemExit(f"rust_applications: {url} has sha256 {found}")
        part.rename(path)


def initramfs(userspace: bytes) -> bytes:
    """The files of a distribution's archive with INIT as the first program."""
    sys.path.insert(0, str(REPO / "demos/linux"))
    from initramfs import cpio_newc

    entries = []
    with tarfile.open(fileobj=io.BytesIO(userspace), mode="r:gz") as archive:
        for member in archive:
            name = member.name.removeprefix("./")
            if member.isdir() and name != ".":
                entries.append((name, stat.S_IFDIR | member.mode, b""))
            elif member.issym():
                entries.append((name, stat.S_IFLNK | 0o777, member.linkname.encode()))
            elif member.isfile() and name != "init":
                entries.append((name, stat.S_IFREG | member.mode, archive.extractfile(member).read()))
    entries.append(("init", stat.S_IFREG | 0o755, INIT.encode()))
    return gzip.compress(cpio_newc(entries), mtime=0)


def fetch(args: argparse.Namespace, name: str) -> None:
    app, folder = APPLICATIONS[name], args.work / "src" / name
    if app.boot:
        download(KERNEL, args.work / "boot")
        download(USERSPACE, args.work / "boot")
    if name == "openvmm" and "windows" in args.steps and not args.windows:
        download(WINDOWS, args.work / "given", 3000)
    fetch_sources(app, folder)
    # The crates of all platforms, since the lock file is for all. This runs nothing of them.
    env = {**os.environ, "RUSTUP_TOOLCHAIN": TOOLCHAIN}
    done = subprocess.run(["cargo", "fetch", "-q", "--locked"], cwd=folder, env=env)
    if done.returncode:
        raise SystemExit(f"rust_applications: cannot get the crates of {name}")


def fetch_sources(app: Application, folder: Path) -> None:
    def git(*words: str) -> str:
        done = subprocess.run(["git", "-C", str(folder), *words], stdout=subprocess.PIPE, text=True)
        return done.stdout.strip() if done.returncode == 0 else ""

    folder.mkdir(parents=True, exist_ok=True)
    if (folder / ".git").exists() and git("rev-parse", "-q", "--verify", "HEAD") == app.commit:
        return
    git("init", "-q")
    git("fetch", "-q", "--depth", "1", app.url, app.commit)
    git("checkout", "-q", "--detach", app.commit)
    if git("rev-parse", "-q", "--verify", "HEAD") != app.commit:
        raise SystemExit(f"rust_applications: cannot get {app.commit} of {app.url}")


def leave_network(is_container: bool) -> None:
    """Takes the network from this process and all that it starts, but for the loopback device. A
    container has been started without one."""
    if not is_container:
        user, group = os.getuid(), os.getgid()
        try:
            os.unshare(os.CLONE_NEWUSER | os.CLONE_NEWNET)
            Path("/proc/self/setgroups").write_text("deny")
            Path("/proc/self/uid_map").write_text(f"{user} {user} 1")
            Path("/proc/self/gid_map").write_text(f"{group} {group} 1")
            with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as any_socket:
                # SIOCSIFFLAGS with IFF_UP
                fcntl.ioctl(any_socket, 0x8914, struct.pack("16sH22x", b"lo", 1))
        except OSError as error:
            sys.exit(f"rust_applications: this system gives no namespace without a network ({error}); use --container")
    if others := [name for _, name in socket.if_nameindex() if name != "lo"]:
        sys.exit(f"rust_applications: there is a network: {', '.join(others)}")


def container(args: argparse.Namespace, image: str, is_online: bool) -> list[str]:
    """The command that runs another one in the container."""
    homes = {"CARGO_HOME": ".cargo", "RUSTUP_HOME": ".rustup"}
    homes = {name: Path(os.environ.get(name, Path.home() / folder)).resolve() for name, folder in homes.items()}
    home = args.work / "home"
    words = ["docker", "run", "--rm", f"--memory={args.gib}g", f"--memory-swap={args.gib + args.swap}g",
             f"--cpus={args.threads}", f"--user={os.getuid()}:{os.getgid()}", "--security-opt=label=disable",
             # The default filter has no io_uring, which OpenVMM needs.
             "--security-opt=seccomp=unconfined", f"--env=HOME={home}", f"--volume={args.work}:{args.work}",
             f"--volume={REPO}:{REPO}:ro", f"--volume={args.badc.parent}:{args.badc.parent}:ro",
             f"--env=PATH={homes['CARGO_HOME']}/bin:/usr/bin:/usr/sbin"]
    words += [] if is_online else ["--network=none"]
    words += [word for name, path in homes.items() for word in (f"--env={name}={path}", f"--volume={path}:{path}")]
    if os.path.exists("/dev/kvm"):
        words += ["--device=/dev/kvm", f"--group-add={os.stat('/dev/kvm').st_gid}"]
    if args.windows:
        words.append(f"--volume={args.windows}:{args.windows}:ro")
    return [*words, image, "timeout", "-k", "10"]


def image_of(given: list[str], name: str) -> str:
    """The image for an application: the last of `IMAGE` and `APP=IMAGE` that is for it."""
    fitting = [word.rpartition("=")[2] for word in given if "=" not in word or word.startswith(name + "=")]
    return fitting[-1] if fitting else ""


def outer(args: argparse.Namespace) -> int:
    """Runs the holds, one after the other, until no work is left."""
    if "fetch" in args.steps:
        for name in args.app:
            fetch(args, name)
    steps = [step for step in args.steps if step not in ("fetch", "report")]
    needed = {APPLICATIONS[name].needs for name in args.app}
    if "boot" in steps and any(APPLICATIONS[name].boot for name in args.app):
        needed |= {str(place(image, Path("boot"))) for image in (KERNEL, USERSPACE)}
    if "windows" in steps and "openvmm" in args.app:
        needed |= {"given/pipette.exe"} | (set() if args.windows else {str(place(WINDOWS, Path("given")))})
    if steps and (missing := [file for file in sorted(needed) if not (args.work / file).exists()]):
        sys.exit(f"rust_applications: {args.work} has no {', '.join(missing)}; see --help")
    worst = 0
    for name in args.app:
        for group in split_steps(name, steps):
            if status := holds(args, image_of(args.container, name), name, group):
                worst = max(worst, status)
                break
    return worst


def split_steps(name: str, steps: list[str]) -> list[list[str]]:
    """The steps for an application, those with a network apart from the others."""
    steps = [step for step in STEPS if step in steps and (step != "packages" or name == "xflowey")]
    return [list(group) for _, group in itertools.groupby(steps, lambda step: step in ONLINE)]


def holds(args: argparse.Namespace, image: str, name: str, steps: list[str]) -> int:
    limit = args.hold + args.build_limit + 600
    options = ["--badc", args.badc, "--work", args.work, "--hold", args.hold, "--jobs", args.jobs,
               "--threads", args.threads, "--build-limit", args.build_limit, f"--only={args.only}",
               *(f"--level={level}" for level in args.level), *(f"--option={option}" for option in args.option),
               f"--app={name}", *(["--windows", args.windows] if args.windows else []),
               *(["--in-container"] if image else [])]
    limits = [*container(args, image, steps[0] in ONLINE), str(limit)] if image else [
        sys.executable, str(REPO / "scripts/capped.py"), "--gib", str(args.gib), "--seconds", str(min(limit, 3600)), "--"]
    command = [*limits, "nice", "-n", "10", "python3", str(Path(__file__).resolve()), "--inside", *map(str, options)]
    again = ["--again"] * args.again
    (args.work / "home").mkdir(exist_ok=True)
    while True:
        with open(args.lock or os.devnull, "a") as lock:
            if args.lock:
                fcntl.flock(lock, fcntl.LOCK_EX)
            status = subprocess.run([*command, *again, *steps]).returncode
        if status != MORE:
            return status
        again = []  # what fails again is not repeated in the next hold
        time.sleep(5)  # others can take the lock


def self_test() -> None:
    text = "\n".join([
        "running 5 tests", "test a::b ... ok", "test c - should panic ... ok", "test d ... FAILED",
        "test e ... ignored, needs a network", "test f ... ",
    ])
    assert statuses(text) == {"a::b": "ok", "c": "ok", "d": "failed", "e": "ignored"}
    assert listed("a::b: test\nc d: test\nx: bench\n\n2 tests, 1 benchmark\n") == ["a::b", "c d"]
    ours = {"a": "ok", "b": "failed", "c": "failed", "d": "ignored", "e": "ok alone", "f": "timeout"}
    groups = compare(ours, {"a": "failed", "b": "ok", "c": "timeout", "d": "ignored", "f": "ok alone", "g": "ok"})
    assert groups == {"passed": ["a", "e"], "ignored": ["d"], "failed": ["b", "f"], "both": ["c"], "unlike": ["e", "g"]}
    assert compare({"a": "failed"}, None)["failed"] == ["a"]
    assert key_of("p-q", {"kind": ["lib"], "name": "p_q"}) == "-p p-q --lib"
    assert key_of("p", {"kind": ["test"], "name": "cli"}) == "-p p --test cli"
    assert errors("one\nerror: two\n") == ["error: two"] and errors("one\n") == ["one"]
    assert unordered('{"b": [2, 1], "a": [{"x": 1}, {}]}') == '{"a": [{"x": 1}, {}], "b": [1, 2]}'
    assert unordered("b a") == "b a"
    stats = "badr_cargo: 12 crates, options in x\nrust-stats: prune=6.1ms(rss=2MiB fns=30/31) lower=7ms\n"
    assert compiler_stats(stats) == {"crates": 12, "functions": 30}
    assert json.loads(fill(json.dumps(CONFIG), {"kernel": "/k"}))["boot-source"]["kernel_image_path"] == "/k"
    assert all(re.fullmatch(r"[0-9a-f]{40}", app.commit) for app in APPLICATIONS.values())
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w:gz") as archive:
        link = tarfile.TarInfo("./bin/sh")
        link.type, link.linkname = tarfile.SYMTYPE, "/bin/busybox"
        archive.addfile(link)
    image = gzip.decompress(initramfs(raw.getvalue()))
    assert b"bin/sh\0" in image and b"/bin/busybox" in image and INIT.encode() in image
    images = ["common", "zed=other"]
    assert [image_of(images, name) for name in ("zed", "openvmm")] == ["other", "common"] and not image_of([], "zed")
    every = ["windows", "record", "build", "packages", "test"]
    assert split_steps("xflowey", every) == [["record", "build"], ["packages"], ["test", "windows"]]
    assert split_steps("zed", every) == [["record", "build", "test", "windows"]]
    given = argparse.Namespace(
        work=Path(tempfile.gettempdir()), badc=Path(__file__), windows=None, gib=1, swap=0, threads=1)
    assert ["--network=none" in container(given, "image", online) for online in (False, True)] == [True, False]
    killed = outcome(Done(247, "badr_cargo: 12 crates\n", 1, 1))
    assert "signal 9," in killed["errors"][0] and "errors" not in outcome(Done(0, "", 1, 1))
    assert outcome(Done(1, "error: a\n", 1, 1))["errors"] == ["error: a"]
    done = run([sys.executable, "-c", "print('x'); raise SystemExit(3)"], 60)
    assert (done.status, done.text.strip()) == (3, "x") and run(["sleep", "60"], 0.1).status is None
    with tempfile.TemporaryDirectory() as folder:
        Path(folder, "a.rs").write_text('run(env!("CARGO_BIN_EXE_p-q")); let CARGO_BIN_NAME;\n', encoding="utf-8")
        assert programs_of(Path(folder)) == ["p-q"] and programs_of(Path(folder, "none")) == []
    with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()) as said:
        args = argparse.Namespace(badc=Path(__file__), work=Path(folder), hold=1, jobs=1, only="", app=["xflowey"],
                                  steps=["report"], level=["-O"])
        work = Work(args)
        assert work.report() == 1 and list(work.missing("zed"))[2:4] == ["reference", "build: 1 of 1, such as O"]
        for step, key in (("record", "dev"), ("record", "release"), ("programs", "dev"), ("programs", "release"),
                          ("build", "O"), ("start", "O"), ("packages", "rustc"), ("packages", "O")):
            assert list(work.missing("xflowey"))
            work.add(step, "xflowey", key, {"rc": 0, "seconds": 1})
        assert work.report() == 0 and "NO RESULT: build: 1 of 1, such as O" in said.getvalue()
        assert Work(args).report() == 0


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        self_test()
        return 0
    if sys.argv[1:] == ["--dockerfile"]:
        print(DOCKERFILE, end="")
        return 0
    cores = os.cpu_count() or 1
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("steps", nargs="*", metavar="STEP", help=", ".join(STEPS))
    parser.add_argument("--badc", type=Path, required=True)
    parser.add_argument("--work", type=Path, required=True, help="the folder for sources, records, programs, and results")
    parser.add_argument("--app", action="append", choices=list(APPLICATIONS), help="only this one; can be repeated")
    parser.add_argument("--only", default="", help="only the test programs whose options have this text")
    parser.add_argument("--level", action="append", choices=["-O0", "-O"], help="only this level of badc (both)")
    parser.add_argument("--option", action="append", default=[], help="one more option for badc; can be repeated")
    parser.add_argument("--again", action="store_true", help="repeat what has failed")
    parser.add_argument("--jobs", type=int, default=max(1, cores // 4), help="test programs at once (%(default)s)")
    parser.add_argument("--threads", type=int, default=cores, help="processors to use (%(default)s)")
    parser.add_argument("--gib", type=int, default=20, help="the limit for the memory (%(default)s)")
    parser.add_argument("--swap", type=int, default=0, help="GiB of swap that a container has besides")
    parser.add_argument("--hold", type=int, default=420, help="seconds after which a hold starts nothing more")
    parser.add_argument("--build-limit", type=int, default=840, help="seconds for one run of badc (%(default)s)")
    parser.add_argument("--lock", type=Path, help="a file to lock during each hold")
    parser.add_argument("--container", action="append", default=[], metavar="[APP=]IMAGE", help="run in docker")
    parser.add_argument("--windows", type=Path, metavar="DIR2", help="the folder with what `windows` needs")
    parser.add_argument("--inside", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--in-container", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    if unknown := set(args.steps) - set(STEPS):
        parser.error(f"no such step: {', '.join(sorted(unknown))}")
    args.steps = args.steps or [step for step in STEPS if step != "windows"]
    args.app, args.level = args.app or list(APPLICATIONS), args.level or ["-O0", "-O"]
    args.badc, args.work = args.badc.resolve(), args.work.resolve()
    args.windows = args.windows and args.windows.resolve()
    if args.inside:
        if not set(args.steps) & set(ONLINE):
            leave_network(args.in_container)
        return Work(args).hold()
    args.work.mkdir(parents=True, exist_ok=True)
    status = outer(args)
    return Work(args).report() or status if "report" in args.steps else status


if __name__ == "__main__":
    sys.exit(main())
