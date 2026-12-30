#!/usr/bin/env python3
"""Build the release drivers. Each invocation of Cargo selects its own frontends."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import platform
import re
import shutil
import struct
import subprocess
import sys

from frontend_checks import FEATURES

DRIVERS = {
    "badc": "full",
    "badz": "full zig",
    "badh": "full hare",
    "badf": "full fortran",
    "badc3": "full c3",
    "badm2": "full modula2",
    "badr": "full rust",
    "badx": FEATURES,
}
# The newest glibc that a driver may ask for, that of RHEL 9. Debian 12 and Ubuntu 22.04 have a later one.
NEWEST_GLIBC = (2, 34)
# Functions of later versions that Rust's std names weakly, and does without where they are missing.
# The reference alone asks for glibc 2.39, so the link defines them as null, for the program itself.
WEAK_IN_STD = ("pidfd_spawnp", "pidfd_getpid")


def link_flags(system: str, target_dir: Path) -> list[str]:
    """Flags for rustc with which a driver starts on systems other than the one that builds it."""
    if system == "linux-gnu":
        hidden = target_dir.resolve() / "hidden.map"
        hidden.parent.mkdir(parents=True, exist_ok=True)
        hidden.write_text(f"{{ local: {' '.join(f'{name};' for name in WEAK_IN_STD)} }};\n")
        options = [f"--defsym={name}=0" for name in WEAK_IN_STD] + [f"--version-script={hidden}"]
        return [f"-Clink-arg=-Wl,{option}" for option in options]
    if system == "windows-msvc":
        # Windows has the C library, which programs in the JIT share, but not Microsoft's runtime library.
        options = ["/NODEFAULTLIB:libucrt.lib", "/DEFAULTLIB:ucrt.lib"]
        return ["-Ctarget-feature=+crt-static", *(f"-Clink-arg={option}" for option in options)]
    return []


def imported_dlls(image: bytes) -> list[str]:
    """The names in the import directory of a 64-bit PE image."""
    u16 = lambda at: struct.unpack_from("<H", image, at)[0]
    u32 = lambda at: struct.unpack_from("<I", image, at)[0]
    header = u32(0x3C)
    first_section = header + 24 + u16(header + 20)
    sections = [first_section + 40 * i for i in range(u16(header + 6))]

    def offset(rva: int) -> int:
        at = next(s for s in sections if u32(s + 12) <= rva < u32(s + 12) + max(u32(s + 8), u32(s + 16)))
        return rva - u32(at + 12) + u32(at + 20)

    names = []
    entry = offset(u32(header + 24 + 112 + 8))
    while u32(entry + 12):
        at = offset(u32(entry + 12))
        names.append(image[at : image.index(0, at)].decode())
        entry += 20
    return names


def excess_need(driver: Path, system: str) -> str | None:
    """What a driver needs that not every supported system has."""
    if system == "linux-gnu":
        env = {**os.environ, "LC_ALL": "C"}
        listed = subprocess.run(["readelf", "-V", driver], env=env, capture_output=True, text=True, check=True).stdout
        needed = max((int(a), int(b)) for a, b in re.findall(r"Name: GLIBC_(\d+)\.(\d+)", listed))
        return f"glibc {needed[0]}.{needed[1]}" if needed > NEWEST_GLIBC else None
    if system == "windows-msvc":
        dlls = [name for name in imported_dlls(driver.read_bytes()) if name.upper().startswith("VCRUNTIME")]
        return ", ".join(dlls) or None
    return None


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("drivers", nargs="*", help="default: " + " ".join(DRIVERS))
    parser.add_argument("--target")
    parser.add_argument("--target-dir", type=Path, default=Path("target/drivers"))
    parser.add_argument("--out", type=Path, default=Path("out"))
    parser.add_argument("--profile", choices=["dev", "release", "dist"], default="release")
    parser.add_argument("--sets", type=Path, help="directory containing runtime-sets and runtime-sets-x")
    args = parser.parse_args()
    names = args.drivers or list(DRIVERS)
    for name in names:
        if name not in DRIVERS:
            parser.error(f"unknown driver {name!r}")
    args.out.mkdir(parents=True, exist_ok=True)
    if args.sets:
        # Only the badc with all frontends writes the parsed library of Rust.
        for image in (args.sets / "runtime-sets-x").glob("*/*.img"):
            shutil.copy2(image, args.sets / "runtime-sets" / image.parent.name)
    target = ["--target", args.target] if args.target else []
    windows = "windows" in args.target if args.target else os.name == "nt"
    suffix = ".exe" if windows else ""
    if args.target:
        system = "-".join(args.target.split("-")[-2:])
    else:
        system = "windows-msvc" if windows else "linux-gnu" if platform.libc_ver()[0] == "glibc" else ""
    profile_dir = "debug" if args.profile == "dev" else args.profile
    binary = args.target_dir / (args.target or "") / profile_dir / ("badc" + suffix)
    for name in names:
        features = DRIVERS[name]
        env = os.environ.copy()
        given = env.get("CARGO_ENCODED_RUSTFLAGS", "\x1f".join(env.get("RUSTFLAGS", "").split()))
        flags = [flag for flag in given.split("\x1f") if flag] + link_flags(system, args.target_dir)
        if flags:
            env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
        if args.sets:
            # Fortran is the only optional frontend with additional runtime units.
            pool = "runtime-sets-x" if "fortran" in features.split() else "runtime-sets"
            env["BADC_RUNTIME_SETS"] = str((args.sets / pool).resolve())
        subprocess.run([
            "cargo", "build", "--locked", "--bin", "badc", "--features", features,
            "--profile", args.profile, "--target-dir", args.target_dir, *target,
        ], env=env, check=True)
        driver = args.out / (name + suffix)
        shutil.copy2(binary, driver)
        if excess := excess_need(driver, system):
            sys.exit(f"{driver} needs {excess}, which not every supported system has")
        if args.sets:
            subprocess.run([driver.resolve(), "--verify-runtime-sets"], check=True)


if __name__ == "__main__":
    main()
