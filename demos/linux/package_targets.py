"""VM and serial targets, firmware, and boot console diagnostics."""

from __future__ import annotations

import os
import platform
import re
import shlex
import shutil
import socket
import termios
import threading
import time
from pathlib import Path

from package_common import (
    DATA_DRIVE, EFI_FIRMWARE, IMAGE_RELEASE_TAG, _fetch, die, log, run, sha256_of,
)

# --- vm ---------------------------------------------------------------------

# Machine the vm phase runs on. The selfhost stage compiles a kernel inside
# the guest and needs one that can; the gate's own sizes are unchanged.
VM_SIZE = {"vm_cpus": 2, "vm_mem": 2048, "vm_disk": "12G"}
VM_SIZE_SELFHOST = {"vm_mem": 6144, "vm_disk": "40G"}


def vm_size(selfhost: bool) -> dict:
    if not selfhost:
        return dict(VM_SIZE)
    return {**VM_SIZE, **VM_SIZE_SELFHOST,
            "vm_cpus": min(4, os.cpu_count() or 4)}


def ensure_image(args, arch) -> Path:
    """The cloud image, verified against a pinned sha256 in every path.

    An image that does not match is a hard failure: the gate's verdict has to
    be attributable to the kernel under test, not to whatever the mirror
    served that day.
    """
    spec = arch["image"]
    if args.image:
        if not args.image.is_file():
            die(f"no image at {args.image}")
        want = args.image_sha256 or spec["sha256"]
        got = sha256_of(args.image)
        if got != want:
            die(f"image {args.image} has sha256 {got}, expected {want} "
                f"(--image-sha256 states the digest of an ad-hoc image)")
        return args.image
    args.image_cache.mkdir(parents=True, exist_ok=True)
    dst = args.image_cache / spec["asset"]
    _fetch.fetch_and_verify(IMAGE_RELEASE_TAG, spec["asset"], dst,
                            spec["sha256"], log, fallback_url=spec["upstream"])
    return dst


def require_case_sensitive(workdir: Path) -> None:
    """The tree carries header pairs that differ only in case
    (`netfilter_ipv4/ipt_ECN.h` and `ipt_ecn.h`, the `xt_DSCP.h` /
    `xt_dscp.h` family), so extracting it on a case-insensitive
    filesystem -- a macOS APFS volume in its default format -- keeps one
    of each pair and the build then fails on a missing member rather
    than on the filesystem."""
    a, b = workdir / ".case-probe-A", workdir / ".case-probe-a"
    a.write_text("A")
    try:
        distinct = not b.exists()
    finally:
        a.unlink(missing_ok=True)
    if not distinct:
        die(f"{workdir} is on a case-insensitive filesystem; the kernel "
            f"tree needs a case-sensitive one (on macOS: a volume formatted "
            f"as Case-sensitive APFS, or a sparse image created with "
            f"`hdiutil create -fs 'Case-sensitive APFS' -size 40g -volname "
            f"kernel kernel.sparseimage` and attached)")


def free_port() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def make_seed(args) -> Path:
    key = args.workdir / "vm-key"
    if not key.is_file():
        run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", str(key)],
            check=True)
    pub = (args.workdir / "vm-key.pub").read_text().strip()
    seed_dir = args.workdir / "seed"
    seed_dir.mkdir(exist_ok=True)
    (seed_dir / "meta-data").write_text(
        f"instance-id: badc-{args.arch}\nlocal-hostname: badc-{args.arch}\n")
    (seed_dir / "user-data").write_text(f"""\
#cloud-config
users:
  - name: badc
    plain_text_passwd: badc
    lock_passwd: false
    shell: /bin/bash
    sudo: ALL=(ALL) NOPASSWD:ALL
    ssh_authorized_keys:
      - {pub}
ssh_pwauth: true
""")
    seed = args.workdir / "seed.iso"
    tool = next((t for t in ("genisoimage", "mkisofs", "xorriso")
                 if shutil.which(t)), None)
    if tool is None:
        die("no genisoimage/mkisofs/xorriso for the cloud-init seed")
    cmd = [tool, "-output", str(seed), "-volid", "cidata", "-joliet",
           "-rock", "user-data", "meta-data"]
    if tool == "xorriso":
        cmd = ["xorriso", "-as", "genisoimage", *cmd[1:]]
    run(cmd, cwd=seed_dir, check=True)
    return seed


def probe_accel(args, arch, name: str) -> bool:
    """True when qemu starts a guest under `name`."""
    pidfile = args.workdir / f"{name}probe.pid"
    machine = (["-M", f"virt,accel={name}"] if args.arch == "aarch64"
               else ["-machine", f"accel={name}"])
    r = run([arch["qemu"], *machine, "-cpu", "host", "-S", "-display",
             "none", "-nodefaults", "-pidfile", str(pidfile), "-daemonize"],
            timeout=30)
    if r.returncode != 0:
        return False
    try:
        os.kill(int(pidfile.read_text()), 15)
    except (OSError, ValueError):
        pass
    return True


def probe_kvm(args, arch) -> bool:
    if not os.access("/dev/kvm", os.R_OK | os.W_OK):
        return False
    return probe_accel(args, arch, "kvm")


def probe_hvf(args, arch) -> bool:
    """macOS's hypervisor framework, the host-virtualization accelerator
    where /dev/kvm does not exist."""
    if platform.system() != "Darwin":
        return False
    return probe_accel(args, arch, "hvf")


def resolve_accel(args, arch) -> str:
    """The accelerator the vm phase will use.

    `--accel kvm` / `--accel hvf` fail when that accelerator is unusable
    rather than running the same validation an order of magnitude slower
    under a different execution engine; `auto` reports the substitution it
    makes. kvm is probed first, so a Linux host resolves exactly as before.
    """
    if args.accel == "tcg":
        return "tcg"
    if args.accel == "hvf":
        if probe_hvf(args, arch):
            return "hvf"
        die("--accel hvf: no usable hypervisor framework on this host")
    if probe_kvm(args, arch):
        return "kvm"
    if args.accel == "kvm":
        die("--accel kvm: no usable /dev/kvm on this host")
    if probe_hvf(args, arch):
        return "hvf"
    log("no usable /dev/kvm: running under tcg (--accel kvm to require kvm)")
    return "tcg"


class TargetError(Exception):
    """A step against the machine under test failed. Recorded as a run
    failure; the run still releases the machine and writes its report."""


# Seconds of console silence after the machine starts that mean the
# firmware never ran.
FIRMWARE_CONSOLE_GRACE = 90

# ssh and scp options shared by every target: a lab machine's host key is
# not pinned, and a run must never stop at a prompt.
SSH_OPTS = ["-o", "StrictHostKeyChecking=no",
            "-o", "UserKnownHostsFile=/dev/null",
            "-o", "ConnectTimeout=10", "-o", "LogLevel=ERROR"]

# qemu's i440fx caps memory below the 4 GiB boundary at 0xe0000000 and
# places the rest above it. SeaBIOS boots an nvme disk only while the
# guest stays under that split; at or above it the machine starts and
# the firmware writes nothing at all. virtio and ahci are unaffected,
# as is a direct `-kernel` boot at any size. EFI has no such limit, which
# is why it is the default where firmware is installed.
SEABIOS_NVME_MEM_LIMIT = 3584


def find_firmware(arch: str, exists=None) -> tuple[str, str | None] | None:
    """The first installed EFI firmware entry for `arch`: (code, vars), with
    vars None when no variable store accompanies the image."""
    exists = exists or (lambda p: Path(p).is_file())
    for code, vars_ in EFI_FIRMWARE.get(arch, ()):
        if exists(code):
            return code, (vars_ if vars_ and exists(vars_) else None)
    return None


def resolve_firmware(arch: str, choice: str, found) -> tuple[str, str]:
    """The firmware `--vm-firmware choice` resolves to -- "uefi" or "bios" --
    and the reason to log when the run did not get what it asked for.
    Raises ValueError when the choice cannot be honored on this host."""
    efi_only = arch != "x86_64"
    if choice == "bios":
        if efi_only:
            raise ValueError(f"--vm-firmware bios: {arch} guests have no "
                             f"non-EFI firmware")
        return "bios", ""
    if found:
        return "uefi", ""
    pkg = ("edk2-aarch64 / qemu-efi-aarch64" if efi_only
           else "edk2-ovmf / ovmf")
    if choice == "uefi" or efi_only:
        raise ValueError(f"no {arch} EFI firmware found: install {pkg}"
                         + ("" if efi_only else ", or --vm-firmware bios"))
    return "bios", f"no EFI firmware found ({pkg} installs it): booting SeaBIOS"


def pflash_format(path: str) -> str:
    return "qcow2" if path.endswith(".qcow2") else "raw"


def firmware_args(found: tuple[str, str | None], workdir: Path) -> list[str]:
    """qemu arguments for `found`: the read-only code image plus a per-run
    copy of the variable store, which the firmware writes."""
    code, vars_ = found
    if vars_ is None:
        return ["-bios", code]
    copy = workdir / ("efivars" + Path(vars_).suffix)
    shutil.copyfile(vars_, copy)
    return ["-drive", f"if=pflash,format={pflash_format(code)},unit=0,"
                      f"readonly=on,file={code}",
            "-drive", f"if=pflash,format={pflash_format(vars_)},unit=1,"
                      f"file={copy}"]


def seabios_nvme_blocked(firmware: str, bus: str, mem: int) -> bool:
    """True for the one machine SeaBIOS cannot boot: an nvme system disk at
    or above the memory split."""
    return firmware == "bios" and bus == "nvme" and mem >= SEABIOS_NVME_MEM_LIMIT


EFI_EXCEPTION = re.compile(
    r"!!!! (?:X64|IA32) Exception Type[^\r\n]*|"
    r"!!!! Synchronous Exception[^\r\n]*")


def efi_fault(console: str) -> str | None:
    """The first line of EDK2's exception dump, which it prints when a UEFI
    image faults. The machine stops there rather than resetting."""
    m = EFI_EXCEPTION.search(console)
    return m.group(0).strip() if m else None


class Target:
    """A machine a kernel is installed on and booted. The boot probes, the
    core sweep and the exercise stage need only what is defined here: shell
    commands over ssh, file transfer both ways, a console log and a wait for
    the next boot. An emulated guest and a physical box differ in how they
    are started, watched and released, not in any of that."""

    # Seconds of console silence after a reset that mean the machine never
    # began to boot, and seconds to let a reset take effect before polling.
    silence_grace = FIRMWARE_CONSOLE_GRACE
    reset_grace = 10
    # Controller models the machine carries (`MODEL_SENSE` keys), and the
    # lines they answered with in the booted kernel's log.
    models: tuple[str, ...] = ()
    dmesg_ignore: re.Pattern | None = None

    def __init__(self, dest: str, port: int, key: Path | None, console: Path):
        self.dest, self.port, self.key, self.console = dest, port, key, console
        # Console bytes already written when the current wait began; silence
        # is judged past this point, not from an empty file.
        self.console_mark = 0

    def ssh_opts(self) -> list[str]:
        return [*(["-i", str(self.key)] if self.key else []), *SSH_OPTS]

    def ssh(self, cmd: str, timeout=120, check=False, sudo=False):
        if sudo:
            cmd = "sudo " + cmd
        r = run(["ssh", "-p", str(self.port), *self.ssh_opts(), self.dest,
                 cmd], timeout=timeout)
        if check and r.returncode != 0:
            raise TargetError(f"target command {cmd!r} exited {r.returncode}: "
                              f"{(r.stderr or r.stdout).strip()[-400:]}")
        return r

    def scp(self, paths: list[Path], dest: str) -> None:
        r = run(["scp", "-q", "-P", str(self.port), *self.ssh_opts(),
                 *map(str, paths), f"{self.dest}:{dest}"], timeout=600)
        if r.returncode != 0:
            raise TargetError(f"scp onto the target exited {r.returncode}: "
                              f"{(r.stderr or '').strip()[-300:]}")

    def pull(self, remote: str, dest: Path) -> bool:
        r = run(["scp", "-q", "-P", str(self.port), *self.ssh_opts(),
                 f"{self.dest}:{remote}", str(dest)], timeout=600)
        return r.returncode == 0

    def console_bytes(self) -> int:
        """Bytes the machine has written to its console so far."""
        return self.console.stat().st_size if self.console.exists() else 0

    def console_fault(self) -> str | None:
        """The firmware exception the machine stopped at, if any. Never
        one from before the current wait: a console captured continuously
        keeps an earlier boot's dump in its tail."""
        try:
            size = self.console.stat().st_size
            with open(self.console, "rb") as f:
                f.seek(max(self.console_mark, size - 4096))
                return efi_fault(f.read().decode("utf-8", "replace"))
        except OSError:
            return None

    def console_since(self, offset: int) -> str:
        """Console text written past `offset`, which is what a report has to
        explain when a boot nobody watched did not come back."""
        try:
            with open(self.console, "rb") as f:
                f.seek(offset)
                return f.read().decode("utf-8", "replace")
        except OSError as e:
            return f"(cannot read {self.console}: {e})"

    def gone(self) -> str | None:
        """Why the machine is no longer running, when the host can tell."""
        return None

    def console_stop(self) -> str | None:
        """A console marker meaning this boot will not reach ssh: a panic,
        an emergency shell, a firmware that found nothing to boot."""
        _, verdict, at = console_stop(self.console_since(self.console_mark))
        return f"{verdict}: {at}" if verdict else None

    def silence_reason(self) -> str:
        """What console silence means on this kind of machine."""
        return "the machine never started"

    def wait_ssh(self, timeout: int, expect_boot_id: str | None = None,
                 watch_console: bool = True) -> str:
        """Wait until ssh answers; with expect_boot_id, until a new boot."""
        deadline = time.time() + timeout
        # Firmware writes to the console within seconds of the machine
        # starting. Silence past that is a machine that never began to
        # boot, not a slow guest, and waiting out the full timeout hides
        # which of the two happened.
        silent_by = time.time() + self.silence_grace if watch_console else 0
        while time.time() < deadline:
            if reason := self.gone():
                raise TargetError(f"{reason} (console: {self.console})")
            fault = self.console_fault()
            if fault:
                raise TargetError(f"the machine faulted in the firmware or in "
                                  f"a boot image it started: {fault} "
                                  f"(console: {self.console})")
            if stop := self.console_stop():
                raise TargetError(f"the boot stopped before it could answer "
                                  f"ssh: {stop} (console: {self.console})")
            if silent_by and time.time() > silent_by:
                if self.console_bytes() <= self.console_mark:
                    raise TargetError(
                        f"no console output {self.silence_grace}s after "
                        f"the machine started: {self.silence_reason()} "
                        f"(console: {self.console})")
                silent_by = 0
            r = self.ssh("cat /proc/sys/kernel/random/boot_id", timeout=20)
            bid = r.stdout.strip()
            if r.returncode == 0 and bid and bid != expect_boot_id:
                return bid
            time.sleep(5)
        raise TargetError(f"target ssh not reachable within {timeout}s "
                          f"(console: {self.console})")

    def reboot(self, timeout: int, boot_id: str) -> str:
        self.ssh("reboot", sudo=True)
        # The markers and the silence check read the console from here on,
        # so nothing the previous boot wrote is attributed to this one.
        self.console_mark = self.console_bytes()
        time.sleep(self.reset_grace)
        return self.wait_ssh(timeout, expect_boot_id=boot_id)

    def stop(self) -> None:
        """Release the machine at the end of the run."""


def bus_args(bus: str, ctl: str, drives: list[tuple[str, str, str]],
             boot_first: bool) -> list[str]:
    """qemu arguments attaching `drives` -- (id, drive spec, `hd`/`cd`) --
    to one controller of `bus`. The first drive takes `bootindex=0` when
    `boot_first`: without it the firmware probes the emulated controllers in
    its own order and may try the seed image, or the data disk, first. Every
    device carries `serial=<id>`, which is how the guest tells the data disk
    from the seed image when both ride the root's bus."""
    boot = ["bootindex=0" if boot_first else "", *[""] * (len(drives) - 1)]
    out: list[str] = []
    if bus == "virtio":
        for i, (did, spec, _) in enumerate(drives):
            out += ["-drive", f"if=none,id={did},{spec}",
                    "-device",
                    f"virtio-blk-pci,drive={did},serial={did},{boot[i]}"
                    .rstrip(",")]
        return out
    if bus == "nvme":
        for i, (did, spec, _) in enumerate(drives):
            out += ["-drive", f"if=none,id={did},{spec}",
                    "-device",
                    f"nvme,drive={did},serial={did},{boot[i]}".rstrip(",")]
        return out
    if bus == "ahci":
        out += ["-device", f"ahci,id={ctl}"]
        for i, (did, spec, kind) in enumerate(drives):
            out += ["-drive", f"if=none,id={did},{spec}",
                    "-device",
                    f"ide-{kind},drive={did},bus={ctl}.{i},serial={did},"
                    f"{boot[i]}".rstrip(",")]
        return out
    # megasas emulates a RAID controller: a raw disk lands on the physical
    # channel, which the MegaRAID firmware only serves in JBOD mode. Without
    # it the driver binds, the disk enumerates, and every command to it comes
    # back DID_BAD_TARGET -- on a gcc-built kernel as well.
    opts = ",use_jbod=on" if bus == "megasas" else ""
    # megasas's JBOD path answers SYNCHRONIZE CACHE with an internal target
    # failure, which fails every flush the filesystem issues. A drive that
    # reports no write cache is not asked to flush one.
    dopts = ",write-cache=off" if bus == "megasas" else ""
    out += ["-device", f"{bus},id={ctl}{opts}"]
    for i, (did, spec, kind) in enumerate(drives):
        out += ["-drive", f"if=none,id={did},{spec}",
                "-device",
                f"scsi-{kind},drive={did},bus={ctl}.0,scsi-id={i},"
                f"serial={did}{dopts},{boot[i]}".rstrip(",")]
    return out


class VM(Target):
    def __init__(self, args, arch, disk: Path, seed: Path, accel: str):
        self.args, self.arch, self.disk, self.seed = args, arch, disk, seed
        self.accel = accel
        # `host` passes the machine's own features through; under tcg there is
        # no host to pass through, so the model is the emulator's maximum.
        self.cpu = args.vm_cpu or ("host" if accel in ("kvm", "hvf") else "max")
        found = find_firmware(args.arch)
        try:
            self.firmware, reason = resolve_firmware(
                args.arch, args.vm_firmware, found)
        except ValueError as e:
            die(str(e))
        if reason:
            log(reason)
        self.efi = found if self.firmware == "uefi" else None
        if seabios_nvme_blocked(self.firmware, args.vm_disk_bus, args.vm_mem):
            die(f"SeaBIOS cannot boot an nvme disk with {args.vm_mem} MiB of "
                f"guest memory ({SEABIOS_NVME_MEM_LIMIT} MiB and up): install "
                f"EFI firmware, or pass --vm-disk-bus virtio, or lower "
                f"--vm-mem")
        super().__init__("badc@127.0.0.1", args.ssh_port,
                         args.workdir / "vm-key",
                         args.workdir / f"console-{args.arch}.log")
        self.pidfile = args.workdir / f"vm-{args.arch}.pid"
        self.spares: list[Path] = []
        self.data_disk: Path | None = None
        self.devices: list[str] = []
        self.models = tuple(b for b in (args.vm_disk_bus, args.vm_data_bus)
                            if b)

    def start(self) -> None:
        args, arch = self.args, self.arch
        accel, cpu = self.accel, self.cpu
        if args.arch == "aarch64":
            machine = ["-M", f"virt,accel={accel}"]
        elif self.firmware == "uefi":
            # OVMF runs on q35, not on the i440fx qemu defaults to.
            machine = ["-machine", f"q35,accel={accel}"]
        else:
            machine = ["-machine", f"accel={accel}"]
        if self.efi:
            machine += firmware_args(self.efi, args.workdir)
        cmd = [arch["qemu"], *machine, "-cpu", cpu, "-smp", str(args.vm_cpus),
               "-m", str(args.vm_mem), "-display", "none", "-daemonize",
               "-pidfile", str(self.pidfile),
               "-serial", f"file:{self.console}",
               *self.disk_args(),
               "-netdev",
               f"user,id=n0,hostfwd=tcp:127.0.0.1:{args.ssh_port}-:22",
               "-device", f"{args.vm_nic},netdev=n0",
               *shlex.split(args.qemu_args)]
        log(f"qemu ({accel}): {' '.join(cmd)}")
        # Kept for the report: which controllers and NIC models the machine
        # actually carried is what a result has to be read against, and the
        # console is not that record -- a distribution whose kernel messages
        # do not reach the serial line prints none of it.
        self.devices = [a for f, a in zip(cmd, cmd[1:])
                        if f in ("-device", "-drive")]
        self.pidfile.unlink(missing_ok=True)
        run(cmd, check=True, timeout=60)

    def disk_args(self) -> list[str]:
        """The system disk, the cloud-init seed and any spare disks on
        `--vm-disk-bus`, plus the data disk `--vm-data-bus` asks for on a
        controller of its own."""
        drives = [("d0", f"format=qcow2,file={self.disk}", "hd"),
                  ("d1", f"format=raw,readonly=on,file={self.seed}", "cd")]
        drives += [(f"d{i + 2}", f"format=qcow2,file={p}", "hd")
                   for i, p in enumerate(self.spares)]
        out = bus_args(self.args.vm_disk_bus, "ctl0", drives, True)
        if self.data_disk:
            out += bus_args(self.args.vm_data_bus, "ctl1",
                            [(DATA_DRIVE,
                              f"format=qcow2,file={self.data_disk}", "hd")],
                            False)
        return out

    def pid(self) -> int | None:
        try:
            pid = int(self.pidfile.read_text())
            os.kill(pid, 0)
            return pid
        except (OSError, ValueError):
            return None

    def gone(self) -> str | None:
        return None if self.pid() else "qemu exited while waiting for ssh"

    def silence_reason(self) -> str:
        return (f"the firmware never ran (firmware={self.firmware}, "
                f"bus={self.args.vm_disk_bus}, vm_mem={self.args.vm_mem})")

    def stop(self) -> None:
        pid = self.pid()
        if pid is None:
            return
        self.ssh("poweroff", sudo=True)
        for _ in range(60):
            if self.pid() is None:
                return
            time.sleep(2)
        os.kill(pid, 15)


# --- hardware target --------------------------------------------------------

# A physical machine takes longer than an emulated one to leave firmware:
# POST, the boot menu's timeout and a real disk all sit before the kernel.
HW_CONSOLE_GRACE = 180
HW_RESET_GRACE = 20


def baud_constant(baud: int) -> int:
    """The termios speed constant for `baud`."""
    try:
        return getattr(termios, f"B{baud}")
    except AttributeError:
        raise ValueError(f"termios has no B{baud}; supported: " + ", ".join(
            n[1:] for n in sorted(dir(termios))
            if re.fullmatch(r"B\d+", n))) from None


class SerialConsole:
    """Reads a serial port into a log file byte for byte, giving a physical
    machine the console a qemu `-serial file:` guest has, so the same
    scanners read both.

    The line settings are applied to the descriptor that does the reading.
    An open() resets a port's termios on macOS, so a speed set by a separate
    `stty` call is gone before the first byte arrives and the line then
    delivers plausible-looking garbage rather than silence. The port carries
    a console, and on this lane a root shell, so nothing is written to it
    except an explicit SysRq request."""

    def __init__(self, device: str, baud: int, path: Path):
        self.device, self.baud, self.path = device, baud, path
        self.speed = baud_constant(baud)
        self.fd = -1
        self.reopens = 0
        self.bytes = 0
        self._stop = threading.Event()
        self._thread: threading.Thread | None = None

    def _open(self) -> None:
        self.fd = os.open(self.device, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        attrs = termios.tcgetattr(self.fd)
        cc = list(attrs[6])
        cc[termios.VMIN], cc[termios.VTIME] = 0, 1
        # 8N1, receiver on, modem lines ignored, no input, output or line
        # processing: the log is to hold what the wire carried.
        termios.tcsetattr(self.fd, termios.TCSANOW,
                          [0, 0, termios.CS8 | termios.CREAD | termios.CLOCAL,
                           0, self.speed, self.speed, cc])
        termios.tcflush(self.fd, termios.TCIFLUSH)

    def _close(self) -> None:
        if self.fd >= 0:
            try:
                os.close(self.fd)
            except OSError:
                pass
            self.fd = -1

    def _pump(self) -> None:
        with open(self.path, "wb", buffering=0) as sink:
            while not self._stop.is_set():
                try:
                    data = os.read(self.fd, 4096)
                except BlockingIOError:
                    data = b""
                except OSError:
                    # The adapter re-enumerated or was unplugged. Reopening
                    # keeps the rest of the boot on record.
                    self._close()
                    self.reopens += 1
                    time.sleep(1)
                    try:
                        self._open()
                    except OSError:
                        pass
                    continue
                if data:
                    sink.write(data)
                    self.bytes += len(data)
                else:
                    time.sleep(0.05)

    def start(self) -> None:
        self._open()
        self._thread = threading.Thread(target=self._pump, daemon=True)
        self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        if self._thread:
            self._thread.join(timeout=5)
        self._close()

    def sysrq(self, keys: str) -> None:
        """Magic SysRq over the serial line: a BREAK puts the port in SysRq
        mode and the next character is the command. Best-effort -- it needs
        a kernel that still services interrupts and a `kernel.sysrq` mask
        that permits the command -- but it is the only remote reset a
        machine with a battery has."""
        if self.fd < 0:
            raise OSError(f"{self.device} is not open")
        for k in keys:
            termios.tcsendbreak(self.fd, 0)
            time.sleep(0.3)
            os.write(self.fd, k.encode())
            time.sleep(1.0)

    def stats(self) -> dict:
        return {"device": self.device, "baud": self.baud,
                "bytes": self.bytes, "reopens": self.reopens,
                "log": str(self.path)}


class HwTarget(Target):
    """A physical machine reached over ssh, with its console read from a
    serial port on the host. It has no remote power cut -- the box under
    test is a laptop -- so recovery rests on the standing boot default and
    the chipset watchdog, and every kernel under test is selected for one
    boot only."""

    silence_grace = HW_CONSOLE_GRACE
    reset_grace = HW_RESET_GRACE

    def __init__(self, args, console: Path,
                 serial: SerialConsole | None = None):
        super().__init__(args.hw_host, args.hw_port, args.hw_key, console)
        self.args, self.serial = args, serial

    def silence_reason(self) -> str:
        if self.serial is None:
            return "no serial console was attached to observe the reset"
        return (f"the machine did not restart, or {self.serial.device} "
                f"stopped delivering")

    def reboot(self, timeout: int, boot_id: str) -> str:
        # The console is captured continuously, so silence after a reset is
        # measured from where the log stood when the reset was ordered.
        self.console_mark = self.console_bytes()
        return super().reboot(timeout, boot_id)


# Console text kept in the report when a boot has to be explained from the
# wire alone.
HW_CONSOLE_TAIL = 8000

# SysRq sequence for a reset that gives the filesystems a chance: sync,
# remount read-only, boot.
SYSRQ_RESET = "sub"

# What a boot puts on a serial console, in the order it reaches them. The
# furthest one seen names the stage a boot that never returned died in.
BOOT_STAGES = (
    ("firmware", re.compile(r"BdsDxe|UEFI Interactive Shell|"
                            r"Press \S+ to enter")),
    ("bootloader", re.compile(r"GNU GRUB|Booting `|Loading Linux ")),
    ("earlycon", re.compile(r"earlycon:")),
    ("kernel", re.compile(r"Linux version \d")),
    ("initramfs", re.compile(r"[Uu]npacking initramfs|dracut-|"
                             r"Reached target .*[Ii]nitrd")),
    ("userspace", re.compile(r"systemd\[1\]:|Welcome to ")),
    ("multi-user", re.compile(r"login:|"
                             r"Reached target .*[Mm]ulti-?[- ]?[Uu]ser")),
)

# What the kernel says when something went wrong, whether or not the boot
# continued past it.
BOOT_FAULT = re.compile(r"Kernel panic[^\r\n]*|BUG: [^\r\n]*|"
                        r"Oops[:#][^\r\n]*|Internal error:[^\r\n]*|"
                        r"Unable to mount root fs[^\r\n]*")

# How a boot ends when it ends badly, as a named outcome with the verdict it
# carries. These are distinct results, not variants of "ssh never returned":
# each says something different about where to look. A failed boot leaves no
# journal -- emergency mode never flushes one -- so the console is the only
# record any of them has.
BOOT_STOPS = (
    ("emergency",
     "the boot dropped to the initramfs emergency shell: the root "
     "filesystem was not mounted",
     re.compile(r"Entering emergency mode[^\r\n]*|"
                r"Cannot open access to console[^\r\n]*|"
                r"emergency\.target|Emergency Mode")),
    ("panic", "the kernel panicked",
     re.compile(r"Kernel panic - not syncing[^\r\n]*")),
    ("dracut-shell", "the boot stopped in the dracut shell",
     re.compile(r"dracut:/#")),
    ("no-boot-device", "the firmware found no boot device",
     re.compile(r"BdsDxe: No bootable option or device was found[^\r\n]*")),
)


def console_stop(text: str) -> tuple[str, str, str]:
    """The named outcome that ended this boot, its verdict and the console
    text that said so. The earliest marker wins, so a panic is not reported
    as the emergency shell that followed it."""
    best = None
    for name, verdict, rx in BOOT_STOPS:
        m = rx.search(text)
        if m and (best is None or m.start() < best[0]):
            best = (m.start(), name, verdict, m.group(0).strip())
    return best[1:] if best else ("", "", "")


def console_stage(text: str) -> dict:
    """How far a boot got on the console, the first fault it reported, and
    the named outcome that ended it."""
    reached = [name for name, rx in BOOT_STAGES if rx.search(text)]
    fault = BOOT_FAULT.search(text)
    outcome, verdict, at = console_stop(text)
    return {"stage": reached[-1] if reached else "none", "reached": reached,
            "fault": fault.group(0).strip() if fault else "",
            "outcome": outcome, "verdict": verdict, "stopped_at": at}
