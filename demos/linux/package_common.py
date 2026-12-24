"""Distribution and architecture settings, manifests, and host commands."""

from __future__ import annotations

import hashlib
import platform
import re
import shutil
import subprocess
import sys
from pathlib import Path

import exercise

LINUX_DIR = Path(__file__).resolve().parent
REPO_ROOT = LINUX_DIR.parents[1]

sys.path.insert(0, str(REPO_ROOT / "scripts" / "vendor_deps"))
import _fetch  # noqa: E402

# Cloud images are mirrored on this release rather than pulled from the
# distributions: Debian keeps only the last few dated cloud snapshots, so an
# upstream URL pinned to a snapshot stops resolving within weeks. `upstream`
# and `upstream_digest` record where each asset came from and the digest the
# distribution publishes for it, so the mirrored bytes stay auditable. An
# image the release does not carry yet is fetched from `upstream` and held to
# the same pinned sha256, so a run never depends on the mirror being complete.
IMAGE_RELEASE_TAG = "vendor-deps-v1"

# The packaging format and the cloud image are the distribution's, not the
# architecture's. `DISTROS[d]["images"][a]` is the image distribution `d`
# publishes for architecture `a`; an architecture the distribution has no
# image for is simply absent. `DISTROS[d]["kconfigs"][a]` is the sha256 of
# that image's own /boot/config, mirrored on the same release so a package
# build does not have to boot the image to read it.
DISTROS = {
    "debian": {
        "pkg": "deb",
        "images": {
            "x86_64": {
                "asset": "debian-13-genericcloud-amd64-20260803-2559.qcow2",
                "sha256": "d4c515da9031f6e79851de7ddbf50ec9320427f91a7ae99bd0c910d3676be9e1",
                "upstream": "https://cloud.debian.org/images/cloud/trixie/"
                            "20260803-2559/"
                            "debian-13-genericcloud-amd64-20260803-2559.qcow2",
                "upstream_digest":
                    "sha512:769562604ecaac26b661167891ef922f71f4d87d50a11423fc0"
                    "4e51444fda0d882c87996dd1181170d233627f4728e6722db2695c0ef7"
                    "53dad762c4ac4ed32e1",
            },
            "aarch64": {
                "asset": "debian-13-genericcloud-arm64-20260803-2559.qcow2",
                "sha256": "37f7b60e4128c33f5b4a94e30b9c4034e0aa2c567550b4d5cca2cf0437e9588f",
                "upstream": "https://cloud.debian.org/images/cloud/trixie/"
                            "20260803-2559/"
                            "debian-13-genericcloud-arm64-20260803-2559.qcow2",
                "upstream_digest":
                    "sha512:fa3c6a469deb88835871c04fa4ac5865de7947806c09bb49045"
                    "f4427ddf8e7a8763ba018526f380958784f6bcdc2786cc55fe58775fe1"
                    "b066f8ae7f3d9f9de6f",
            },
        },
    },
    "ubuntu": {
        "pkg": "deb",
        "images": {
            "x86_64": {
                "asset": "ubuntu-26.04-server-cloudimg-amd64.img",
                "sha256": "8196be9d7958059cb56c6c75c80fdf6cee8a8885bc149ea791d7db1c7ef93035",
                "upstream": "https://cloud-images.ubuntu.com/releases/26.04/"
                            "release-20260823/"
                            "ubuntu-26.04-server-cloudimg-amd64.img",
                "upstream_digest":
                    "sha256:8196be9d7958059cb56c6c75c80fdf6cee8a8885bc149ea79"
                    "1d7db1c7ef93035",
            },
            "aarch64": {
                "asset": "ubuntu-26.04-server-cloudimg-arm64.img",
                "sha256": "00e2d9f09373125eb9040952ae3b8d5553fe3df8f5004c08838473a1f61b74bf",
                "upstream": "https://cloud-images.ubuntu.com/releases/26.04/"
                            "release-20260823/"
                            "ubuntu-26.04-server-cloudimg-arm64.img",
                "upstream_digest":
                    "sha256:00e2d9f09373125eb9040952ae3b8d5553fe3df8f5004c088"
                    "38473a1f61b74bf",
            },
        },
        "kconfigs": {
            "x86_64": "b07d3cb0d53236b021d73038e315018801fa6b843529d53129ad94a2a5233bf6",
            "aarch64": "a61fbda882ae55d5321e55012f41d52e20c52f2a5de31808f89342eeb5d69cdc",
        },
    },
    "fedora": {
        "pkg": "rpm",
        "images": {
            "x86_64": {
                "asset": "Fedora-Cloud-Base-Generic-44-1.7.x86_64.qcow2",
                "sha256": "28680fe5b371a5a82ebf43a31926e086a168e59949d03969c5093e7071f90b7f",
                "upstream": "https://dl.fedoraproject.org/pub/fedora/linux/"
                            "releases/44/Cloud/x86_64/images/"
                            "Fedora-Cloud-Base-Generic-44-1.7.x86_64.qcow2",
                "upstream_digest":
                    "sha256:28680fe5b371a5a82ebf43a31926e086a168e59949d03969c"
                    "5093e7071f90b7f",
            },
            "aarch64": {
                "asset": "Fedora-Cloud-Base-Generic-44-1.7.aarch64.qcow2",
                "sha256": "55c60a3b80d3616a08705afd0459e75fe9f03c54aba7a46e4002a41a72fa0d5b",
                "upstream": "https://dl.fedoraproject.org/pub/fedora/linux/"
                            "releases/44/Cloud/aarch64/images/"
                            "Fedora-Cloud-Base-Generic-44-1.7.aarch64.qcow2",
                "upstream_digest":
                    "sha256:55c60a3b80d3616a08705afd0459e75fe9f03c54aba7a46e400"
                    "2a41a72fa0d5b",
            },
        },
        "kconfigs": {
            "x86_64": "1c0d2e478cdc33747fb3bdd9e332677c517b5791c8cbed0454d22e6e430042d5",
            "aarch64": "044be830f7df5cb19c1b38ea42383e1a770b3722efb2b375cc86ac2efcfb2530",
        },
    },
}

ARCHES = {
    "x86_64": {
        "target": "linux-x64",
        "make_target": "bzImage",
        "qemu": "qemu-system-x86_64",
        "distro": "debian",
        # The corpus defconfig builds these as modules; sit pulls ip_tunnel
        # and tunnel4, so the load also exercises depmod dependency data.
        "modprobe": ["sit", "xt_mark", "nf_log_syslog"],
        # Floors just under the measured defconfig unit counts (2953 and
        # 10489 at the 7.1.6 pin); make skips current objects, so a build
        # that compiled nothing must not pass.
        "expect_units": 2900,
    },
    "aarch64": {
        "target": "linux-aarch64",
        "make_target": "Image",
        "qemu": "qemu-system-aarch64",
        "distro": "fedora",
        "modprobe": ["fuse", "btrfs"],
        "expect_units": 10000,
    },
}


def resolve_arch(name: str, distro: str | None) -> dict:
    """The architecture's settings with the distribution's folded in, so
    every consumer keeps reading `arch["pkg"]` / `arch["image"]` /
    `arch["distro"]`. Without `--distro` the result is the architecture's
    own default distribution."""
    arch = dict(ARCHES[name])
    if distro:
        arch["distro"] = distro
    images = DISTROS[arch["distro"]]["images"]
    if name not in images:
        die(f"{arch['distro']} publishes no {name} cloud image "
            f"(have: {', '.join(sorted(images))})")
    arch["pkg"] = DISTROS[arch["distro"]]["pkg"]
    arch["image"] = images[name]
    arch["kconfig"] = DISTROS[arch["distro"]].get("kconfigs", {}).get(name)
    return arch

# Storage controllers the guest disks ride on, with the kernel driver the
# booted system must then show on the root disk's device chain. `virtio` is
# the paravirtual block device; the rest are emulated controllers -- NVMe,
# an ICH9 AHCI SATA controller, a MegaRAID SAS and an LSI 53C895A SCSI HBA --
# whose drivers the badc-built kernel has to bring up itself.
DISK_BUSES = {
    "virtio": "virtio_blk",
    "nvme": "nvme",
    "ahci": "ahci",
    "megasas": "megaraid_sas",
    "lsi53c895a": "sym53c8xx",
}

# The drive id, and so the serial, of the disk `--vm-data-bus` attaches.
DATA_DRIVE = "x0"

# NIC models and the driver the booted system must bind them to.
NICS = {
    "virtio-net-pci": "virtio_net",
    "e1000e": "e1000e",
    "e1000": "e1000",
    "rtl8139": "8139cp",
    "igb": "igb",
}

# What a controller model answers on any kernel, keyed by bus: the SCSI host
# name its driver registers and the sense lines it logs there. qemu's megasas
# rejects every pass-through frame with no SGE (megasas_map_sgl), so the sd
# probe's TEST UNIT READY returns Hardware Error / Internal target failure on
# a gcc-built megaraid_sas as well; write-cache=off in bus_args is the same
# rejection on SYNCHRONIZE CACHE. Reported, not asserted.
MODEL_SENSE = {
    "megasas": ("Avago SAS based MegaRAID driver",
                r"Sense Key : Hardware Error|"
                r"Add\. Sense: Internal target failure"),
}


def model_sense_pattern(dmesg: str, buses) -> re.Pattern | None:
    """The lines the models in `buses` answer with, on the SCSI hosts their
    drivers registered in `dmesg`; None when no such host is registered."""
    alts = []
    for bus in dict.fromkeys(buses):
        if bus in MODEL_SENSE:
            name, sense = MODEL_SENSE[bus]
            for host in sorted(set(re.findall(
                    rf"scsi host(\d+): {re.escape(name)}", dmesg))):
                alts.append(rf"\bsd {host}:\d+:\d+:\d+: \[\w+\] (?:{sense})")
    return re.compile("|".join(alts)) if alts else None

# EFI firmware per architecture, first match wins: a (code, vars) pflash
# pair, or a single -bios image where the entry names no variable store.
EFI_FIRMWARE = {
    "aarch64": [
        ("/usr/share/AAVMF/AAVMF_CODE.fd", "/usr/share/AAVMF/AAVMF_VARS.fd"),
        ("/usr/share/edk2/aarch64/QEMU_EFI.fd", None),
        ("/opt/homebrew/share/qemu/edk2-aarch64-code.fd",
         "/opt/homebrew/share/qemu/edk2-aarch64-vars.fd"),
        ("/opt/homebrew/share/qemu/edk2-aarch64-code.fd",
         "/opt/homebrew/share/qemu/edk2-arm-vars.fd"),
    ],
    "x86_64": [
        ("/usr/share/edk2/ovmf/OVMF_CODE.fd",
         "/usr/share/edk2/ovmf/OVMF_VARS.fd"),
        ("/usr/share/OVMF/OVMF_CODE_4M.fd", "/usr/share/OVMF/OVMF_VARS_4M.fd"),
        ("/usr/share/OVMF/OVMF_CODE.fd", "/usr/share/OVMF/OVMF_VARS.fd"),
        ("/usr/share/edk2/x64/OVMF_CODE.4m.fd",
         "/usr/share/edk2/x64/OVMF_VARS.4m.fd"),
        ("/usr/share/edk2/ovmf/OVMF_CODE_4M.qcow2",
         "/usr/share/edk2/ovmf/OVMF_VARS_4M.qcow2"),
        ("/opt/homebrew/share/qemu/edk2-x86_64-code.fd",
         "/opt/homebrew/share/qemu/edk2-i386-vars.fd"),
    ],
}

DEB_TOOL_RPMS = ["dpkg", "dpkg-dev", "dpkg-perl", "debhelper", "libmd"]

# The dmesg severity vocabulary is the exercise stage's: both the boot
# probes and the stage judge a kernel log by the same patterns.
DMESG_SEVERE = exercise.DMESG_SEVERE
DMESG_WARN = exercise.DMESG_WARN

# badc's one-line identification: `badc <version> (gcc-compatible, GNU C
# <v>)`. It is both the `--version` first line the kernel records as
# CONFIG_CC_VERSION_TEXT and the `.comment` producer string in every
# object badc writes.
BADC_ID = re.compile(r"badc \S+ \(gcc-compatible, GNU C [^)]+\)")


def names_badc(text: str) -> bool:
    return bool(BADC_ID.search(text or ""))


def log(m: str) -> None:
    print(f"linux packages: {m}", flush=True)


def die(m: str) -> None:
    print(f"linux packages: FAIL: {m}", flush=True)
    sys.exit(1)


def tail(path: Path, lines: int = 60) -> str:
    # A build log written on a runner is gone with the runner, so a failure
    # reproduces from the run output alone.
    try:
        text = path.read_text(errors="replace").splitlines()
    except OSError as e:
        return f"\n  (cannot read {path}: {e})"
    if not text:
        return f"\n  ({path} is empty)"
    # A parallel make prints the first failure well above its last lines.
    first = next((i for i, line in enumerate(text)
                  if "error:" in line or "*** " in line), None)
    lead = ""
    if first is not None and first < len(text) - lines:
        lead = (f"\n--- first error, line {first + 1} of {path} ---\n"
                + "\n".join(text[max(0, first - 2):first + 3]))
    head = f"\n--- last {min(lines, len(text))} lines of {path} ---\n"
    return lead + head + "\n".join(text[-lines:])


def host_arch() -> str:
    m = platform.machine().lower()
    return {"arm64": "aarch64", "amd64": "x86_64"}.get(m, m)


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def run(cmd, cwd=None, env=None, timeout=None, capture=True, check=False):
    # The executable is looked up on the PATH `env` carries, not the
    # caller's: a macOS host puts GNU make ahead of the BSD one there.
    if env is not None and cmd and "/" not in str(cmd[0]):
        cmd = [shutil.which(str(cmd[0]), path=env.get("PATH")) or cmd[0], *cmd[1:]]
    # A timeout is reported as an exit status, not an exception: every caller
    # already handles a non-zero status, and an escaping TimeoutExpired would
    # end the run without writing the report.
    try:
        r = subprocess.run(cmd, cwd=cwd, env=env, timeout=timeout, text=True,
                           stdin=subprocess.DEVNULL,
                           capture_output=capture)
    except subprocess.TimeoutExpired as e:
        def text_of(b) -> str:
            return b.decode(errors="replace") if isinstance(b, bytes) else b or ""
        r = subprocess.CompletedProcess(
            cmd, 124, text_of(e.stdout),
            text_of(e.stderr) + f"\ntimed out after {timeout}s")
    if check and r.returncode != 0:
        tail = (r.stderr or r.stdout or "").strip().splitlines()[-8:]
        die(f"{' '.join(map(str, cmd))} exited {r.returncode}\n" +
            "\n".join(tail))
    return r


def read_manifest(path: Path) -> dict[str, list[str]]:
    out = {"badc": [], "fallback": [], "fail": []}
    if path.exists():
        for line in path.read_text(errors="replace").splitlines():
            verdict, _, rest = line.partition("\t")
            if verdict in out:
                out[verdict].append(rest)
    return out
