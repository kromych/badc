#!/usr/bin/env python3
"""Make the packages of a release from its archives and the templates in packaging/.

    gh release download v0.7.0 --pattern 'badx-*' --pattern SHA256SUMS --dir assets
    python3 scripts/packages.py --tag v0.7.0 --assets assets --out out
    python3 scripts/packages.py --tag v0.7.0 --assets assets --out out recipes
    python3 scripts/packages.py --self-test

Each run makes badc-share-<tag>.tar.gz, with the manual page and the examples (package_share.py), for
which the repository has to have the tag. `recipes` writes what Homebrew, Chocolatey, and WinGet read.
`deb` and `rpm` write the packages for Linux, with dpkg-deb and rpmbuild. Without a name, all three
are made.
"""

from __future__ import annotations

import argparse
import hashlib
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

import package_share
from build_drivers import DRIVERS, NEWEST_GLIBC

TEMPLATES = Path(__file__).resolve().parents[1] / "packaging"
RECIPES = ("chocolatey", "homebrew", "winget")
# The name of each architecture of Linux in Rust's targets and RPM, and in Debian.
LINUX = {"x86_64": "amd64", "aarch64": "arm64"}
TARGETS = [f"{arch}-unknown-linux-gnu" for arch in LINUX] + [
    "aarch64-apple-darwin", "aarch64-pc-windows-msvc", "x86_64-pc-windows-msvc",
]


# The other drivers' names, under which the packages install badx as well.
LINKS = [name for name in DRIVERS if name != "badx"]


def archive_name(version: str, target: str) -> str:
    return f"badx-v{version}-{target}" + (".zip" if "windows" in target else ".tar.gz")


def template_values(version: str, sums: str) -> dict[str, str]:
    """The version and the commands, and under the name of each target the SHA-256 of its archive."""
    by_name = {name.lstrip("*"): digest for digest, name in (line.split() for line in sums.splitlines())}
    commands = ["badx", *LINKS]
    values = {"VERSION": version, "LINKS": " ".join(LINKS), "COMMANDS": "\n".join(f"- {name}" for name in commands)}
    for target in TARGETS:
        name = archive_name(version, target)
        if not re.fullmatch("[0-9a-f]{64}", by_name.get(name, "")):
            sys.exit(f"packages: SHA256SUMS has no checksum of {name}")
        values[target] = by_name[name]
        # WinGet rejects a path that occurs twice, so each command has another spelling of it.
        path = name.removesuffix(".zip") + r"\badx.exe"
        values[f"aliases-{target}"] = "\n".join(
            f"  - RelativeFilePath: {dots}{path}\n    PortableCommandAlias: {command}"
            for dots, command in zip((".\\" * count for count in range(len(commands))), commands)
        )
    return values


def render(text: str, values: dict[str, str]) -> str:
    return re.sub(r"@([\w-]+)@", lambda m: values[m[1]], text)


def make_share(assets: Path, values: dict[str, str], tag: str, out: Path) -> Path:
    """Make the archive of the shared files with the release's badx for this system."""
    system = {"Linux": "unknown-linux-gnu", "Darwin": "apple-darwin"}.get(platform.system())
    target = f"{platform.machine().replace('arm64', 'aarch64')}-{system}"
    if target not in TARGETS:
        sys.exit(f"packages: a release has no badx that runs on {platform.system()} {platform.machine()}")
    archive = check_archive(assets, values, target)
    with tempfile.TemporaryDirectory() as folder, tarfile.open(archive) as tar:
        tar.extract(f"{archive.name.removesuffix('.tar.gz')}/badx", folder, filter="data")
        return package_share.make(tag, next(Path(folder).glob("*/badx")), out)


def unpack_share(share: Path, folder: Path) -> Path:
    with tarfile.open(share) as tar:
        tar.extractall(folder, filter="data")
    return folder / share.name.removesuffix(".tar.gz")


def write_recipes(share: Path, values: dict[str, str], out: Path) -> None:
    for kind in RECIPES:
        for template in sorted((TEMPLATES / kind).rglob("*")):
            if template.is_file():
                path = out / template.relative_to(TEMPLATES)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(render(template.read_text(), values), newline="\n")
    # Chocolatey's package has the examples in it. WinGet installs the files of the archive alone.
    with tempfile.TemporaryDirectory() as folder:
        examples = unpack_share(share, Path(folder)) / "examples"
        shutil.copytree(examples, out / "chocolatey/examples", dirs_exist_ok=True)


def check_archive(assets: Path, values: dict[str, str], target: str) -> Path:
    archive = assets / archive_name(values["VERSION"], target)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != values[target]:
        sys.exit(f"packages: {archive} does not match SHA256SUMS")
    return archive


def stage_deb(archive: Path, share: Path, arch: str, values: dict[str, str], tree: Path) -> None:
    """Lay out the tree that dpkg-deb packs."""
    files = {
        "badx": ("usr/bin/badx", 0o755),
        "badr_cargo.py": ("usr/share/badc/badr_cargo.py", 0o644),
        "README.md": ("usr/share/doc/badc/README.md", 0o644),
        "LICENSE": ("usr/share/doc/badc/copyright", 0o644),
    }
    with tarfile.open(archive) as tar:
        for name, (place, mode) in files.items():
            path = tree / place
            path.parent.mkdir(parents=True, exist_ok=True)
            with tar.extractfile(f"{archive.name.removesuffix('.tar.gz')}/{name}") as source, path.open("wb") as copy:
                shutil.copyfileobj(source, copy)
            path.chmod(mode)
    for name in LINKS:
        (tree / "usr/bin" / name).symlink_to("badx")
    with tempfile.TemporaryDirectory() as folder:
        shared = unpack_share(share, Path(folder))
        shutil.copytree(shared / "man1", tree / "usr/share/man/man1", symlinks=True)
        shutil.copytree(shared / "examples", tree / "usr/share/badc/examples")
    size = sum(path.lstat().st_size for path in tree.rglob("*") if path.is_file() and not path.is_symlink())
    control = tree / "DEBIAN/control"
    control.parent.mkdir()
    fields = {"ARCH": arch, "SIZE": str(-(-size // 1024)), "GLIBC": ".".join(map(str, NEWEST_GLIBC))}
    control.write_text(render((TEMPLATES / "deb/control").read_text(), values | fields))
    for folder in [tree, *(path for path in tree.rglob("*") if path.is_dir())]:
        folder.chmod(0o755)


def build_debs(assets: Path, share: Path, values: dict[str, str], out: Path) -> None:
    for machine, arch in LINUX.items():
        archive = check_archive(assets, values, f"{machine}-unknown-linux-gnu")
        with tempfile.TemporaryDirectory() as tree:
            stage_deb(archive, share, arch, values, Path(tree))
            package = out / f"badc_{values['VERSION']}-1_{arch}.deb"
            # Before version 1.21.18, dpkg does not read zstd, the default of Ubuntu's dpkg-deb.
            subprocess.run(["dpkg-deb", "--root-owner-group", "-Zxz", "--build", tree, package], check=True)


def build_rpms(assets: Path, share: Path, values: dict[str, str], out: Path) -> None:
    with tempfile.TemporaryDirectory() as top:
        for source in [*(check_archive(assets, values, f"{machine}-unknown-linux-gnu") for machine in LINUX), share]:
            (Path(top) / source.name).symlink_to(source.resolve())
        spec = Path(top) / "badc.spec"
        spec.write_text(render((TEMPLATES / "rpm/badc.spec").read_text(), values))
        places = {
            "_topdir": top, "_sourcedir": top, "_rpmdir": out.resolve(), "_srcrpmdir": out.resolve(),
            "_rpmfilename": "%%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm",
        }
        rpmbuild = ["rpmbuild", "--quiet"]
        for name, value in places.items():
            rpmbuild += ["--define", f"{name} {value}"]
        for machine in LINUX:
            subprocess.run([*rpmbuild, "-bb", "--target", f"{machine}-linux", spec], check=True)
        # For build services, which make the packages from the source package.
        subprocess.run([*rpmbuild, "-bs", spec], check=True)


def self_test() -> int:
    sums = "".join(f"{i:064x}  {archive_name('1.2.3', target)}\n" for i, target in enumerate(TARGETS))
    values = template_values("1.2.3", sums)
    try:
        template_values("1.2.4", sums)
        raise AssertionError("a version without archives was accepted")
    except SystemExit as error:
        assert "badx-v1.2.4-x86_64-unknown-linux-gnu.tar.gz" in str(error)
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder)
        files = out / "badc-share-v1.2.3"
        for name in ("man1/badx.1", "examples/hello/hello.c"):
            (files / name).parent.mkdir(parents=True)
            (files / name).write_text(name)
        (files / "man1/badr.1").symlink_to("badx.1")
        share = out / f"{files.name}.tar.gz"
        package_share.write_archive(files, share, 1)
        values["share"] = f"{99:064x}"
        write_recipes(share, values, out / "recipes")
        text = {path.relative_to(out / "recipes").as_posix(): path.read_text()
                for path in (out / "recipes").rglob("*") if path.is_file()}
        assert not [name for name, body in text.items() if re.search(r"@[\w-]+@", body)]
        assert f'commands="{" ".join(DRIVERS)}"' in (TEMPLATES / "check.sh").read_text()
        # Each recipe that names an archive gives the checksum of that archive.
        for name, targets in {
            "homebrew/badc.rb": [*TARGETS[:3], "share"],
            "chocolatey/tools/chocolateyInstall.ps1": TARGETS[3:],
            "winget/kromych.badc.installer.yaml": TARGETS[3:],
        }.items():
            for target in targets:
                found = re.search(rf"bad\S+{target}.*?([0-9a-f]{{64}})|'{target}'.*?([0-9a-f]{{64}})", text[name], re.DOTALL)
                assert found and (found[1] or found[2]) == values[target], (name, target)

        archive = out / archive_name("1.2.3", TARGETS[0])
        content = out / "content"
        for name in ("badx", "badr_cargo.py", "README.md", "LICENSE"):
            content.write_text(name * 300)
            with tarfile.open(archive.with_suffix(""), "a") as tar:
                tar.add(content, f"{archive.name.removesuffix('.tar.gz')}/{name}")
        archive.with_suffix("").rename(archive)
        tree = out / "tree"
        tree.mkdir()
        stage_deb(archive, share, "amd64", values, tree)
        control = (tree / "DEBIAN/control").read_text()
        assert "Version: 1.2.3-1\nArchitecture: amd64\n" in control and "@users.noreply" in control
        assert re.search(r"^Installed-Size: [1-9]\d*$", control, re.MULTILINE)
        assert (tree / "usr/share/man/man1/badr.1").read_text() == "man1/badx.1"
        assert (tree / "usr/share/badc/examples/hello/hello.c").exists()
        commands = {path.name: path.resolve() for path in (tree / "usr/bin").iterdir()}
        assert commands == dict.fromkeys(DRIVERS, (tree / "usr/bin/badx").resolve())
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("kinds", nargs="*", metavar="recipes|deb|rpm", help="default: all three")
    parser.add_argument("--tag", help="the tag of the release, as v0.7.0")
    parser.add_argument("--assets", type=Path, help="the folder with SHA256SUMS and the archives of badx")
    parser.add_argument("--out", type=Path, default=Path("out/packages"))
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    if not args.tag or not args.assets:
        parser.error("--tag and --assets are required")
    if not (version := re.fullmatch(r"v(\d+\.\d+\.\d+)", args.tag)):
        parser.error(f"{args.tag} is not the tag of a release, v<major>.<minor>.<patch>")
    makers = {
        "recipes": lambda: write_recipes(share, values, args.out),
        "deb": lambda: build_debs(args.assets, share, values, args.out),
        "rpm": lambda: build_rpms(args.assets, share, values, args.out),
    }
    if unknown := set(args.kinds) - set(makers):
        parser.error(f"unknown: {' '.join(sorted(unknown))}")
    values = template_values(version[1], (args.assets / "SHA256SUMS").read_text())
    args.out.mkdir(parents=True, exist_ok=True)
    share = make_share(args.assets, values, args.tag, args.out)
    values["share"] = hashlib.sha256(share.read_bytes()).hexdigest()
    for kind in args.kinds or makers:
        makers[kind]()
    return 0


if __name__ == "__main__":
    sys.exit(main())
