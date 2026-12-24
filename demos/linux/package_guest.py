"""In-guest kernel probes, core capture, and self-hosting checks."""

from __future__ import annotations

import os
import re
import shlex
import shutil
import time
from pathlib import Path

import diags
import exercise
from package_common import (
    DATA_DRIVE, DISK_BUSES, DMESG_SEVERE, DMESG_WARN, LINUX_DIR, log,
    model_sense_pattern, names_badc, read_manifest, run,
)
from package_targets import (
    Target, TargetError, VM,
)

# Core file directory and pattern. A plain file pattern (not the distro's
# systemd-coredump pipe) makes cores land as extractable files; the sweep
# also checks coredumpctl in case a pipe pattern is still in force.
CORE_DIR = "/var/crash"
CORE_PATTERN = f"{CORE_DIR}/core.%e.%p.%t"


def configure_core_capture(vm: Target) -> dict:
    """Turn on core dumps and make the settings survive the reboot into the
    badc kernel: a sysctl.d file for the pattern, a limits.d file and a
    systemd drop-in for the size limit (so service / udev / modprobe crashes
    dump too). Applied on the stock system after the baseline, then verified
    again on the badc system. Returns the live core_pattern for the record."""
    script = (
        f"set -e; sudo mkdir -p {CORE_DIR}; sudo chmod 1777 {CORE_DIR}; "
        f"printf 'kernel.core_pattern={CORE_PATTERN}\\nkernel.core_uses_pid=1\\n' "
        "| sudo tee /etc/sysctl.d/99-badc-cores.conf >/dev/null; "
        f"sudo sysctl -w kernel.core_pattern='{CORE_PATTERN}' >/dev/null; "
        "printf '* soft core unlimited\\n* hard core unlimited\\n' "
        "| sudo tee /etc/security/limits.d/99-badc-core.conf >/dev/null; "
        "sudo mkdir -p /etc/systemd/system.conf.d; "
        "printf '[Manager]\\nDefaultLimitCORE=infinity\\n' "
        "| sudo tee /etc/systemd/system.conf.d/99-badc-core.conf >/dev/null; "
        "sudo systemctl daemon-reexec 2>/dev/null || true"
    )
    vm.ssh(script, timeout=120)
    return {"core_pattern": vm.ssh("cat /proc/sys/kernel/core_pattern").stdout.strip()}


def sweep_cores(args, vm: Target, phase: str,
                findings: list[str]) -> list[dict]:
    """After a validation phase, collect any core dumps: pull each core, the
    crashed binary and /proc/version out of the VM into the box scratch, and
    take a first-pass backtrace on the box. A core from a badc-compiled binary
    is a finding; every core is reported."""
    cores_dir = args.workdir / "cores" / f"{args.arch}-{phase}"
    listing = vm.ssh(
        f"sudo sh -c 'ls -1 {CORE_DIR}/core.* 2>/dev/null'").stdout.split()
    have_cdctl = vm.ssh("command -v coredumpctl").returncode == 0
    cdctl = []
    if have_cdctl:
        cdctl = [l for l in vm.ssh(
            "coredumpctl list --no-legend --no-pager 2>/dev/null"
        ).stdout.splitlines() if l.strip()]
    if not listing and not cdctl:
        return []
    cores_dir.mkdir(parents=True, exist_ok=True)
    vm.ssh(f"cat /proc/version | sudo tee {CORE_DIR}/proc_version >/dev/null")
    vm.pull(f"{CORE_DIR}/proc_version", cores_dir / "proc_version")
    found: list[dict] = []

    # coredumpctl-managed cores: export the core and the executable path.
    for i, line in enumerate(cdctl):
        exe = line.split()[-1]
        core = cores_dir / f"cdctl-{i}.core"
        vm.ssh(f"sudo sh -c 'coredumpctl dump --output={CORE_DIR}/e{i}.core "
               f"{i} >/dev/null 2>&1'")
        vm.pull(f"{CORE_DIR}/e{i}.core", core)
        binp = cores_dir / f"cdctl-{i}.bin"
        vm.pull(exe, binp)
        found.append(analyze_core(core, binp, exe, phase, findings))

    # File-pattern cores.
    for path in listing:
        core = cores_dir / Path(path).name
        vm.pull(path, core)
        exe = Path(path).name.split(".")[1] if "." in Path(path).name else ""
        which = vm.ssh(f"command -v {exe} 2>/dev/null").stdout.strip() or f"/usr/bin/{exe}"
        binp = cores_dir / f"{exe}.bin"
        vm.pull(which, binp)
        found.append(analyze_core(core, binp, which, phase, findings))

    for f in found:
        log(f"core [{phase}]: {f['exe']} -> {f['bt_first']}")
    return found


def analyze_core(core: Path, binp: Path, exe: str, phase: str,
                 findings: list[str]) -> dict:
    """First-pass backtrace on the box; flag a badc-compiled binary."""
    bt = ""
    if core.exists() and binp.exists() and shutil.which("gdb"):
        r = run(["gdb", "-batch", "-nx", "-ex", "bt", str(binp), str(core)],
                timeout=120)
        bt = (r.stdout + r.stderr)
    top = next((l.strip() for l in bt.splitlines()
                if l.lstrip().startswith("#")), bt.strip()[:200] or "no bt")
    # A badc-compiled ELF carries badc's producer string in .comment; distro
    # binaries carry GCC/Clang. This is the badc-artifact test the report needs.
    is_badc = False
    if binp.exists():
        c = run(["sh", "-c",
                 f"strings -a {shlex.quote(str(binp))} | grep -i badc | head -1"])
        is_badc = bool(c.stdout.strip())
    if is_badc:
        findings.append(f"core dump from a badc-compiled binary ({exe}) in the "
                        f"{phase} phase: {top}")
    return {"exe": exe, "core": str(core), "bt_first": top,
            "badc_built": is_badc, "phase": phase}


def grub_entry(vm: Target, release: str) -> str | None:
    """The `submenu>entry` title path of the grub.cfg entry that loads
    vmlinuz-<release>, in the form `grub-reboot` takes."""
    titles: list[str] = []
    for line in vm.ssh("cat /boot/grub/grub.cfg", sudo=True).stdout.splitlines():
        s = line.strip()
        m = re.match(r"(?:submenu|menuentry)\s+'([^']*)'.*\{$", s)
        if m:
            titles.append(m.group(1))
        elif s == "}":
            if titles:
                titles.pop()
        elif (m := re.match(r"linux\S*\s+(\S+)", s)) and m.group(1).endswith(
                f"/vmlinuz-{release}"):
            return ">".join(titles)
    return None


# Every driver bound between a block device and the bus it sits on. The SCSI
# disk driver alone names no controller, so the chain is what a storage model
# is checked against.
DRIVER_CHAIN = (
    "d=/sys/class/block/$dev/device; c=''; for _ in $(seq 16); do "
    'r=$(readlink -f $d) || break; [ "$r" = / ] && break; '
    '[ -e $d/driver ] && c="$c $(basename $(readlink -f $d/driver))"; '
    "d=$d/..; done")

ROOT_DEV = (
    "src=$(findmnt -no SOURCE / | sed 's/\\[.*//'); "
    'dev=$(lsblk -no PKNAME "$src" | head -1); '
    '[ -n "$dev" ] || dev=$(basename "$src")')

DATA_MOUNT = "/mnt/badc-data"


def data_disk_dev(listing: str, serial: str) -> tuple[str, str] | None:
    """The block device carrying the drive `serial` names, with its driver
    chain, from one `<name>:<serial>:<chain>` line per whole disk. Found by
    the serial the harness gave the drive, not by driver: on the root's bus
    the seed image binds the same driver and enumerates first."""
    for line in listing.splitlines():
        name, _, rest = line.partition(":")
        ser, _, chain = rest.partition(":")
        if name.strip() and ser.strip() == serial:
            return name.strip(), chain.strip()
    return None


def probe_data_disk(vm: Target, bus: str) -> dict:
    """Bind, format, write, re-read and check a filesystem on the disk the
    `bus` controller carries. A controller the firmware cannot boot from is
    still a driver the badc-built kernel has to bring up; this is how that
    driver is exercised when it cannot carry the root."""
    driver = DISK_BUSES[bus]
    root_dev = vm.ssh(f"{ROOT_DEV}; echo $dev", check=True).stdout.strip()
    listing = vm.ssh(
        "for dev in $(lsblk -dno NAME); do "
        "case $dev in zram*|sr*|loop*|fd*) continue;; esac; "
        "s=$(lsblk -dno SERIAL /dev/$dev 2>/dev/null); "
        '[ -n "$s" ] || s=$(cat /sys/block/$dev/serial 2>/dev/null); '
        f'{DRIVER_CHAIN}; echo "$dev:$s:$c"; done').stdout
    found = data_disk_dev(listing, DATA_DRIVE)
    out = {"bus": bus, "expect_driver": driver, "root_dev": root_dev,
           "listing": listing.split(), "dev": found[0] if found else None}
    if found is None:
        out["io_ok"] = False
        return out
    dev, out["driver"] = found
    if driver not in out["driver"].split():
        out["io_ok"] = False
        out["error"] = f"bound to {out['driver']!r}, expected {driver}"
        return out
    # One `sh -c` under sudo: `sudo` elevates the command it is given, not
    # the rest of a `;`-separated line.
    script = (
        f"set -e; mkfs.ext4 -q -F /dev/{dev}; mkdir -p {DATA_MOUNT}; "
        f"mount /dev/{dev} {DATA_MOUNT}; "
        f"dd if=/dev/urandom of={DATA_MOUNT}/probe bs=1M count=64 "
        f"conv=fsync 2>/dev/null; sha256sum {DATA_MOUNT}/probe; "
        f"umount {DATA_MOUNT}; echo 3 > /proc/sys/vm/drop_caches; "
        f"mount /dev/{dev} {DATA_MOUNT}; sha256sum {DATA_MOUNT}/probe; "
        f"umount {DATA_MOUNT}; e2fsck -fn /dev/{dev} >/dev/null")
    r = vm.ssh("sh -c " + shlex.quote(script), sudo=True, timeout=900)
    sums = re.findall(r"^([0-9a-f]{64}) ", r.stdout, re.M)
    out["io_ok"] = (r.returncode == 0 and len(sums) == 2
                    and sums[0] == sums[1])
    if not out["io_ok"]:
        out["error"] = (r.stderr or r.stdout).strip()[-300:]
    return out


# The unit types a boot starts by itself, for `systemctl show`'s patterns.
UNIT_GLOBS = "'*.service' '*.socket' '*.mount' '*.swap' '*.path' '*.timer'"


def parse_unit_states(text: str) -> dict[str, dict]:
    """`systemctl show`'s blocks as unit -> state, for the units started in
    this boot: one that never left `inactive` has no entry."""
    out: dict[str, dict] = {}
    for block in text.split("\n\n"):
        kv = dict(l.split("=", 1) for l in block.splitlines() if "=" in l)
        if kv.get("Id") and kv.get("InactiveExitTimestampMonotonic", "0") != "0":
            out[kv["Id"]] = {"active": kv.get("ActiveState", ""),
                             "result": kv.get("Result", "")}
    return out


def failed_units(vm: Target) -> list[dict]:
    """The failed units, each with what it said: `systemctl --failed` names
    a unit and not its reason."""
    listing = vm.ssh("systemctl --failed --no-legend --plain").stdout
    out = []
    for name in [l.split()[0] for l in listing.splitlines() if l.split()]:
        q = shlex.quote(name)
        status = vm.ssh(f"systemctl status {q} --no-pager -l -n 0",
                        sudo=True).stdout.strip()
        journal = vm.ssh(f"journalctl -b -u {q} --no-pager -o short-monotonic "
                         f"-n 60", sudo=True, timeout=300).stdout.strip()
        out.append({"unit": name, "status": status[-2000:],
                    "journal": journal[-6000:]})
    return out


def judge_failed_units(vm: Target, base: dict, cur: dict, result: dict,
                       failures: list[str], settle: int = 20) -> None:
    """Each unit that failed under the kernel under test, against the same
    unit under the stock kernel. One that failed there too is the image's
    own. One that ran clean there fails the boot. One that did not run there
    has no baseline -- a timer with a randomized delay starts its service in
    one boot and not in the other -- so it is started once more, and fails
    the boot if it fails again. The record keeps each unit's status and
    journal with the verdict. `restart` returns once a service has started,
    which is before one that fails a moment later has: the unit is watched
    for `settle` seconds.

    The stock boot's state comes from its probe for a unit still loaded then,
    and from the previous boot's journal for one that ran and was unloaded,
    as a finished oneshot service is."""
    before = base.get("units", {})
    judged = result.setdefault("failed_units", [])
    for unit in cur.get("failed_units", []):
        name = unit["unit"]
        q = shlex.quote(name)
        said = (unit["journal"].splitlines() or [unit["status"][-200:]])[-1]
        stock = before.get(name)
        if stock:
            stock_failed = stock["active"] == "failed"
        else:
            past = vm.ssh(f"journalctl -b -1 -u {q} --no-pager "
                          f"-o short-monotonic -n 40", sudo=True,
                          timeout=300).stdout
            past = "\n".join(l for l in past.splitlines()
                             if l.strip() and not l.startswith("--"))
            unit["stock_journal"] = past[-3000:]
            stock = bool(past)
            stock_failed = bool(re.search(
                r"Failed with result|Failed to start", past))
        if stock and stock_failed:
            verdict, fails = "it failed under the stock kernel as well", False
        elif stock:
            verdict, fails = "it ran clean under the stock kernel", True
        else:
            vm.ssh(f"systemctl restart {q}", sudo=True, timeout=900)
            until = time.monotonic() + settle
            while True:
                again = vm.ssh(f"systemctl is-failed {q}").stdout.strip()
                if again == "failed" or time.monotonic() >= until:
                    break
                time.sleep(2)
            unit["retry"] = vm.ssh(
                f"journalctl -b -u {q} --no-pager -o short-monotonic -n 20",
                sudo=True, timeout=300).stdout.strip()[-3000:]
            fails = again == "failed"
            verdict = ("it did not run under the stock kernel, and "
                       + ("failed again" if fails else "passed")
                       + " when started once more")
            if fails:
                said = (unit["retry"].splitlines() or [said])[-1]
        judged.append({**unit, "verdict": verdict})
        line = f"{name} failed under the kernel under test; {verdict}: {said}"
        if fails:
            failures.append(line)
        else:
            log(line)


def probes(vm: Target) -> dict:
    out: dict = {}
    out["uname"] = vm.ssh("uname -r", check=True).stdout.strip()
    out["proc_version"] = vm.ssh("cat /proc/version").stdout.strip()
    # The digest of the image the guest will boot next, which identifies the
    # build where the release cannot: `sha256sum` prints "<hex>  <path>".
    out["boot_image_sha256"] = vm.ssh(
        f"sha256sum /boot/vmlinuz-{out['uname']} 2>/dev/null "
        f"|| sha256sum /boot/Image-{out['uname']} 2>/dev/null"
    ).stdout.strip().split(" ")[0]
    # Not `head -1`: only x86_64 prints the version banner first. arm64
    # opens with the CPU-identification line.
    out["dmesg_banner"] = vm.ssh(
        "dmesg | grep -m1 'Linux version'", sudo=True).stdout.strip()
    out["cmdline"] = vm.ssh("cat /proc/cmdline").stdout.strip()
    for _ in range(60):
        state = vm.ssh("systemctl is-system-running").stdout.strip()
        if state and state != "starting":
            break
        time.sleep(5)
    out["systemd_state"] = state
    out["multi_user"] = vm.ssh(
        "systemctl is-active multi-user.target").stdout.strip()
    out["units"] = parse_unit_states(vm.ssh(
        f"systemctl show {UNIT_GLOBS} --no-pager -p Id -p ActiveState "
        f"-p Result -p InactiveExitTimestampMonotonic", timeout=300).stdout)
    out["failed_units"] = failed_units(vm)
    lsmod = vm.ssh("lsmod", check=True).stdout.splitlines()[1:]
    out["modules"] = sorted(l.split()[0] for l in lsmod if l.split())
    out["taint"] = vm.ssh("cat /proc/sys/kernel/tainted").stdout.strip()
    dmesg = vm.ssh("dmesg", sudo=True).stdout
    vm.dmesg_ignore = ignore = model_sense_pattern(dmesg, vm.models)
    out["dmesg_ignore"] = ignore.pattern if ignore else None
    out["dmesg_model"] = [l for l in dmesg.splitlines()
                          if ignore and ignore.search(l)]
    out["dmesg_severe"] = exercise.severe_lines(dmesg.splitlines(), ignore)
    out["dmesg_warn"] = sum(1 for l in dmesg.splitlines()
                            if DMESG_WARN.search(l))
    # Everything the kernel logged at KERN_ERR or worse. The severity
    # vocabulary above is the set of faults named in advance; this is the net
    # for a driver fault nobody wrote a pattern for, and the stock boot of the
    # same image is what says which of these lines are the image's own.
    err = vm.ssh("dmesg --level=emerg,alert,crit,err", sudo=True, timeout=120)
    out["dmesg_err"] = (sorted(set(exercise.normalize_log(err.stdout)))
                        if err.returncode == 0 else None)
    out["net_route"] = vm.ssh(
        "ip -o route show default").stdout.strip()
    out["net_driver"] = vm.ssh(
        "ls -l /sys/class/net/*/device/driver 2>/dev/null | "
        "sed 's/.*\\///' | sort -u | tr '\\n' ' '").stdout.strip()
    out["blk"] = vm.ssh("lsblk -dno NAME,SIZE,TRAN | tr '\\n' ' '").stdout.strip()
    out["disk_driver"] = vm.ssh(
        f"{ROOT_DEV}; {DRIVER_CHAIN}; echo $c").stdout.strip()
    disk = vm.ssh(
        "dd if=/dev/urandom of=io-probe bs=1M count=64 conv=fsync 2>/dev/null"
        " && sha256sum io-probe && sudo sh -c 'echo 3 > /proc/sys/vm/"
        "drop_caches' && sha256sum io-probe && rm io-probe", timeout=300)
    sums = re.findall(r"^([0-9a-f]{64}) ", disk.stdout, re.M)
    out["disk_rw"] = (disk.returncode == 0 and len(sums) == 2
                      and sums[0] == sums[1])
    return out


# --- selfhost ---------------------------------------------------------------

# What a kernel build needs beyond what a cloud image ships: the host compiler
# kbuild builds its own tools with, the assembler and linker behind badc, the
# Kconfig and certificate prerequisites, and the distribution's packaging
# tools. Installed while the stock kernel is still running, so the badc kernel
# carries the build alone and no part of it depends on the network.
SELFHOST_TOOLS = {
    "deb": ["build-essential", "bc", "bison", "flex", "libssl-dev",
            "libelf-dev", "cpio", "kmod", "rsync", "xz-utils", "debhelper",
            "dpkg-dev", "python3"],
    "rpm": ["gcc", "make", "binutils", "bc", "bison", "flex", "openssl-devel",
            "elfutils-libelf-devel", "cpio", "kmod", "rsync", "xz",
            "rpm-build", "python3"],
}

# Built-in objects the `units` scope compiles: the subsystems the build load
# itself runs through.
SELFHOST_UNIT_DIRS = ["init/", "kernel/", "mm/", "lib/", "fs/"]

# Minimum badc-compiled units per scope, floors just under the measured
# counts (805 for `units` at the x86_64 defconfig pin, 2953 for the whole
# tree). A scope that compiled a fraction of its corpus must not pass.
SELFHOST_EXPECT = {"units": 750, "image": 2900, "package": 2900}

SELFHOST_DIR = "/home/badc/selfhost"

# Written to /dev/kmsg on either side of the in-guest build, so what the
# kernel logged while building is separable from what it logged while booting.
SELFHOST_MARK = "badc-selfhost-{}"

OOM_KILL = re.compile(r"oom-kill:|Out of memory: Killed process|"
                      r"invoked oom-killer")


def selfhost_make_targets(scope: str, arch: dict) -> list[str]:
    """The make targets the in-guest build runs. `units` produces object
    files only, `image` links the kernel and builds its modules, `package`
    runs the distribution's packaging target, which builds both and stages
    them."""
    if scope == "units":
        return list(SELFHOST_UNIT_DIRS)
    if scope == "package":
        return ["bindeb-pkg" if arch["pkg"] == "deb" else "binrpm-pkg"]
    return [arch["make_target"], "modules"]


def selfhost_script(args, arch, targets: list[str], mark: str) -> str:
    """The build script the guest runs detached. Every variable the shims
    read is set here, so the in-guest build and the host build differ in
    nothing but the machine they run on."""
    ld = f"LD={SELFHOST_DIR}/ldshim.py" if args.linker == "badc" else ""
    return f"""\
set -u
cd {SELFHOST_DIR}/linux-{args.tree_version} || exit 1
export BADC={SELFHOST_DIR}/badc
export BADC_REAL_CC=gcc BADC_LD_REAL=ld
export BADC_TARGET={arch['target']}
export BADC_MANIFEST={SELFHOST_DIR}/manifest.txt
export BADC_LD_MANIFEST={SELFHOST_DIR}/ld-manifest.txt
export BADC_WARN_LOG={SELFHOST_DIR}/warnings.txt
export BADC_TIMEOUT={args.unit_timeout}
echo '{mark} begin' | sudo tee /dev/kmsg > /dev/null
make -j{args.selfhost_jobs} CC={SELFHOST_DIR}/buildcc.py {ld} {' '.join(targets)}
rc=$?
echo '{mark} end' | sudo tee /dev/kmsg > /dev/null
echo $rc > {SELFHOST_DIR}/rc
"""


def kmsg_window(dmesg: str, mark: str) -> list[str] | None:
    """The kernel log between the build's two markers. None when the opening
    marker is gone: the ring buffer wrapped and no window is attributable."""
    lines = dmesg.splitlines()
    start = next((i for i, l in enumerate(lines) if f"{mark} begin" in l), None)
    if start is None:
        return None
    end = next((i for i, l in enumerate(lines) if f"{mark} end" in l),
               len(lines))
    return lines[start + 1:end]


def scan_kmsg(lines: list[str]) -> dict:
    return {"lines": len(lines),
            "severe": [l for l in lines if DMESG_SEVERE.search(l)],
            "warn": [l for l in lines if DMESG_WARN.search(l)],
            "oom": [l for l in lines if OOM_KILL.search(l)]}


def manifest_regressions(host: dict, guest: dict) -> list[str]:
    """Units badc compiled on the build host and could not compile in the
    guest. The guest builds a subset of the host's corpus, so only units both
    runs reached are compared; a difference there is the kernel under the
    build, not a corpus difference."""
    ok = {u.split("\t")[0] for u in host["badc"]}
    return sorted({u.split("\t")[0] for u in guest["fail"]} & ok)


def sample_evenly(items: list[str], n: int) -> list[str]:
    """`n` items spread across the list, so a sample covers the build rather
    than its first seconds."""
    if n <= 0 or not items:
        return []
    if len(items) <= n:
        return list(items)
    step = len(items) / n
    return [items[int(i * step)] for i in range(n)]


def selfhost_provision(args, arch, vm: VM, result: dict) -> None:
    """Stage what the in-guest build needs while the stock kernel is still
    running: the tool set from the distribution's mirror, then badc, the shims
    and the kernel tarball pushed in from the host."""
    tools = SELFHOST_TOOLS[arch["pkg"]]
    if arch["pkg"] == "deb":
        # The image's own periodic apt units may still hold the lock this
        # early after boot; the timeout waits for them instead of failing.
        apt = "apt-get -qq -o DPkg::Lock::Timeout=600"
        cmd = (f"export DEBIAN_FRONTEND=noninteractive; {apt} update && "
               f"{apt} -y install " + " ".join(tools))
    else:
        cmd = "dnf -q -y install " + " ".join(tools)
    log(f"selfhost: installing {len(tools)} build packages in the guest")
    r = vm.ssh("sh -c " + shlex.quote(cmd), sudo=True,
               timeout=args.install_timeout)
    if r.returncode != 0:
        raise TargetError(f"selfhost tool install exited {r.returncode}: "
                      f"{(r.stdout + r.stderr).strip()[-400:]}")
    vm.ssh(f"mkdir -p {SELFHOST_DIR}", check=True)
    log(f"selfhost: pushing badc, the shims and {args.tarball.name}")
    vm.scp([args.badc, LINUX_DIR / "buildcc.py", LINUX_DIR / "ldshim.py",
            args.tarball], SELFHOST_DIR)
    vm.ssh(f"chmod +x {SELFHOST_DIR}/badc {SELFHOST_DIR}/buildcc.py "
           f"{SELFHOST_DIR}/ldshim.py", check=True)
    ver = vm.ssh(f"{SELFHOST_DIR}/badc --version", check=True).stdout.strip()
    if not names_badc(ver):
        raise TargetError(f"the pushed badc does not run in the guest: "
                          f"{ver[:200]}")
    result["badc_version"] = ver.splitlines()[0]
    result["tools"] = tools
    log(f"selfhost: guest badc: {result['badc_version']}")


def selfhost_prepare_tree(args, arch, vm: VM, result: dict) -> None:
    """Extract and configure the tree under the badc kernel; the extract
    alone is tens of thousands of file creations against the page cache."""
    t0 = time.time()
    r = vm.ssh(f"cd {SELFHOST_DIR} && tar xf {args.tarball.name}",
               timeout=args.selfhost_timeout)
    if r.returncode != 0:
        raise TargetError(f"tarball extract in the guest exited "
                          f"{r.returncode}: "
                      f"{(r.stderr or '').strip()[-300:]}")
    result["extract_s"] = round(time.time() - t0, 1)
    tree = f"{SELFHOST_DIR}/linux-{args.tree_version}"
    target = "defconfig"
    if args.selfhost_config == "host":
        vm.scp([args.host_config], f"{tree}/.config")
        target = "olddefconfig"
    t0 = time.time()
    r = vm.ssh(f"cd {tree} && make -j{args.selfhost_jobs} "
               f"CC={SELFHOST_DIR}/buildcc.py {target} "
               f"> {SELFHOST_DIR}/config.log 2>&1",
               timeout=args.selfhost_timeout)
    result["config_s"] = round(time.time() - t0, 1)
    result["config_target"] = target
    if r.returncode != 0:
        raise TargetError(f"make {target} in the guest exited "
                          f"{r.returncode}: " +
                      vm.ssh(f"tail -n 20 {SELFHOST_DIR}/config.log").stdout)
    log(f"selfhost: tree extracted in {result['extract_s']}s, "
        f"{target} in {result['config_s']}s")


def selfhost_stats(vm: VM) -> dict:
    """Load, memory, fault and per-disk I/O counters as the guest reports
    them, one `key value` line each."""
    out = vm.ssh(
        "printf 'loadavg %s\\n' \"$(cut -d' ' -f1-3 /proc/loadavg)\"; "
        "grep -E '^(MemTotal|MemAvailable|Committed_AS):' /proc/meminfo | "
        "tr -d ':' | awk '{print $1, $2}'; "
        "grep -E '^(pgfault|pgmajfault|pswpin|pswpout|oom_kill) ' "
        "/proc/vmstat; "
        "for s in /sys/block/*/stat; do d=${s%/stat}; "
        "echo \"io_${d##*/} $(awk '{print $3, $7}' $s)\"; done").stdout
    stats: dict = {}
    for line in out.splitlines():
        key, _, value = line.partition(" ")
        value = value.strip()
        stats[key] = int(value) if value.isdigit() else value
    return stats


def selfhost_watch(args, vm: VM, result: dict) -> int:
    """Poll the guest until the detached build records its status. Each poll
    is a fresh ssh on a short timeout, so a kernel that stops scheduling is
    reported as a guest that stopped answering rather than stalling an open
    connection for the whole build."""
    deadline = time.time() + args.selfhost_timeout
    silent_since, last = None, -1
    peak = {"units": 0, "load": 0.0, "mem_used_kb": 0}
    while time.time() < deadline:
        time.sleep(30)
        r = vm.ssh(f"cut -d' ' -f1 /proc/loadavg; "
                   f"wc -l < {SELFHOST_DIR}/manifest.txt 2>/dev/null || echo 0; "
                   f"awk '/^MemTotal:/{{t=$2}} /^MemAvailable:/{{a=$2}} "
                   f"END{{print t-a}}' /proc/meminfo; "
                   f"cat {SELFHOST_DIR}/rc 2>/dev/null || echo -", timeout=90)
        if r.returncode != 0:
            silent_since = silent_since or time.time()
            if vm.pid() is None:
                raise TargetError("qemu exited during the in-guest build "
                              f"(console: {vm.console})")
            silent = round(time.time() - silent_since)
            if silent > args.vm_timeout:
                raise TargetError(f"the guest stopped answering ssh for "
                                  f"{silent}s "
                              f"during the in-guest build")
            continue
        silent_since = None
        fields = r.stdout.split()
        if len(fields) < 4:
            continue
        peak["load"] = max(peak["load"], float(fields[0]))
        peak["units"] = max(peak["units"], int(fields[1]))
        peak["mem_used_kb"] = max(peak["mem_used_kb"], int(fields[2]))
        if peak["units"] != last:
            log(f"selfhost: {peak['units']} units, load {fields[0]}, "
                f"{int(fields[2]) >> 10} MiB used")
            last = peak["units"]
        if fields[3] != "-":
            result["peak"] = peak
            return int(fields[3])
    raise TargetError(f"the in-guest build did not finish within "
                  f"{args.selfhost_timeout}s")


def selfhost_objects(args, arch, vm: VM, tree: str, units: dict,
                     result: dict, failures: list[str]) -> None:
    """Rebuild a sample of the objects badc just produced and require the
    bytes to repeat. badc is deterministic for a fixed command line, so a
    difference is the kernel losing or corrupting what the compiler wrote."""
    sources = [u for u in units["badc"] if u.endswith(".c")]
    cands = [s[:-2] + ".o"
             for s in sample_evenly(sources, args.selfhost_sample * 4)]
    # kbuild compiles some sources into a directory other than the source's,
    # so a manifest entry does not name its object. Keep the ones it does.
    present = vm.ssh("cd %s && ls -1 %s 2>/dev/null" % (
        tree, " ".join(shlex.quote(o) for o in cands))).stdout.split()
    objs = sample_evenly(present, args.selfhost_sample)
    if not objs:
        return
    names = " ".join(shlex.quote(o) for o in objs)
    before = vm.ssh(f"cd {tree} && sha256sum {names}", timeout=300)
    r = vm.ssh(f"cd {tree} && rm -f {names} && "
               f"BADC={SELFHOST_DIR}/badc BADC_REAL_CC=gcc "
               f"BADC_TARGET={arch['target']} "
               f"make -j{args.selfhost_jobs} CC={SELFHOST_DIR}/buildcc.py "
               f"{names} > {SELFHOST_DIR}/remake.log 2>&1",
               timeout=args.selfhost_timeout)
    after = vm.ssh(f"cd {tree} && sha256sum {names}", timeout=300)
    same = (r.returncode == 0 and before.returncode == 0
            and before.stdout == after.stdout)
    result["reproduced"] = {"sampled": len(objs), "identical": same}
    if not same:
        detail = vm.ssh(f"tail -n 5 {SELFHOST_DIR}/remake.log").stdout
        failures.append(f"the in-guest rebuild of {len(objs)} objects did not "
                        f"reproduce the bytes (rc={r.returncode}): "
                        f"{detail.strip()[-300:]}")
    else:
        log(f"selfhost: {len(objs)} rebuilt objects reproduced byte for byte")


def selfhost_packages(args, arch, vm: VM, tree: str,
                      failures: list[str]) -> list[dict]:
    """Shape of what the in-guest packaging target produced: the archive
    listing, and a kernel image inside it."""
    if args.selfhost_scope != "package":
        return []
    if arch["pkg"] == "deb":
        found = vm.ssh(f"ls -1 {SELFHOST_DIR}/linux-image-*.deb "
                       f"2>/dev/null").stdout.split()
        lister = "dpkg-deb -c"
    else:
        found = vm.ssh(f"find {tree}/rpmbuild/RPMS -name 'kernel-*.rpm' "
                       f"2>/dev/null").stdout.split()
        lister = "rpm -qlp"
    out: list[dict] = []
    for p in [p for p in found if "-dbg" not in p]:
        size = vm.ssh(f"stat -c %s {shlex.quote(p)}").stdout.strip()
        listing = vm.ssh(f"{lister} {shlex.quote(p)}", timeout=300).stdout
        entries = listing.splitlines()
        out.append({"name": Path(p).name, "bytes": int(size or 0),
                    "entries": len(entries),
                    "kernel_image": any(
                        re.search(r"/boot/(vmlinuz|Image|vmlinux)", l)
                        for l in entries)})
        log(f"selfhost: package {out[-1]['name']} "
            f"({out[-1]['bytes'] >> 20} MiB, {out[-1]['entries']} entries)")
        if not out[-1]["kernel_image"]:
            failures.append(f"the in-guest package {out[-1]['name']} carries "
                            f"no kernel image")
    if not out:
        failures.append("the in-guest packaging target produced no package")
    return out


def phase_selfhost(args, arch, vm: VM, failures: list[str]) -> dict:
    """Build the kernel again, with badc, inside the VM running the badc
    kernel. The build is the load; the kernel is what is under test."""
    result: dict = {"scope": args.selfhost_scope, "jobs": args.selfhost_jobs,
                    "config": args.selfhost_config,
                    "expect_units": args.selfhost_expect}
    tree = f"{SELFHOST_DIR}/linux-{args.tree_version}"
    selfhost_prepare_tree(args, arch, vm, result)
    targets = selfhost_make_targets(args.selfhost_scope, arch)
    result["targets"] = targets
    mark = SELFHOST_MARK.format(os.getpid())
    script = args.workdir / f"selfhost-build-{args.arch}.sh"
    script.write_text(selfhost_script(args, arch, targets, mark))
    vm.scp([script], f"{SELFHOST_DIR}/build.sh")
    result["taint_before"] = vm.ssh(
        "cat /proc/sys/kernel/tainted").stdout.strip()
    result["stats_before"] = selfhost_stats(vm)
    log(f"selfhost: make {' '.join(targets)} -j{args.selfhost_jobs} in the "
        f"guest")
    t0 = time.time()
    vm.ssh(f"rm -f {SELFHOST_DIR}/rc; setsid sh {SELFHOST_DIR}/build.sh "
           f"> {SELFHOST_DIR}/build.log 2>&1 < /dev/null &", check=True)
    rc = selfhost_watch(args, vm, result)
    result["build_s"] = round(time.time() - t0, 1)
    result["build_rc"] = rc
    result["build_tail"] = vm.ssh(
        f"tail -n 40 {SELFHOST_DIR}/build.log").stdout.strip()[-4000:]
    result["stats_after"] = selfhost_stats(vm)
    result["taint_after"] = vm.ssh(
        "cat /proc/sys/kernel/tainted").stdout.strip()

    # The kernel's own record of the build window.
    window = kmsg_window(vm.ssh("dmesg", sudo=True, timeout=300).stdout, mark)
    if window is None:
        result["kmsg"] = {"wrapped": True}
        failures.append("the kernel ring buffer wrapped during the in-guest "
                        "build; no window is attributable to it")
    else:
        scan = scan_kmsg(window)
        result["kmsg"] = scan
        log(f"selfhost: {scan['lines']} kernel log lines during the build "
            f"({len(scan['severe'])} severe, {len(scan['warn'])} warning, "
            f"{len(scan['oom'])} oom)")
        if scan["severe"]:
            failures.append(f"kernel log during the in-guest build: "
                            f"{scan['severe'][:3]}")
        if scan["warn"]:
            failures.append(f"kernel warnings during the in-guest build: "
                            f"{scan['warn'][:3]}")
        if scan["oom"]:
            failures.append(
                f"{len(scan['oom'])} OOM kill records during the in-guest "
                f"build at --vm-mem {args.vm_mem}: {scan['oom'][:2]}")
    if result["taint_after"] != result["taint_before"]:
        failures.append(f"kernel taint moved from {result['taint_before']} to "
                        f"{result['taint_after']} during the in-guest build")

    manifest = args.workdir / f"selfhost-manifest-{args.arch}.txt"
    vm.pull(f"{SELFHOST_DIR}/manifest.txt", manifest)
    warns = args.workdir / f"selfhost-warnings-{args.arch}.txt"
    vm.pull(f"{SELFHOST_DIR}/warnings.txt", warns)
    units = read_manifest(manifest)
    result["units"] = {k: len(v) for k, v in units.items()}
    counts, _ = diags.summary(warns)
    result["diagnostics"] = [[list(k), n] for k, n in counts.most_common()]
    log(f"selfhost: units badc={len(units['badc'])} "
        f"fallback={len(units['fallback'])} fail={len(units['fail'])} "
        f"in {result['build_s']}s")
    if rc != 0:
        failures.append(f"the in-guest build exited {rc}: "
                        f"{result['build_tail'][-400:]}")
    if units["fail"]:
        named = ", ".join(u.split("\t")[0] for u in units["fail"][:5])
        failures.append(f"units badc could not compile in the guest: "
                        f"{len(units['fail'])} ({named})")
    if len(units["badc"]) < args.selfhost_expect:
        failures.append(f"in-guest units compiled: {len(units['badc'])}, "
                        f"expected at least {args.selfhost_expect}")

    host_units = read_manifest(args.manifest)
    result["host_units"] = len(host_units["badc"])
    if host_units["badc"]:
        result["regressed"] = manifest_regressions(host_units, units)
        if result["regressed"]:
            failures.append(
                f"{len(result['regressed'])} units badc compiled on the build "
                f"host and failed in the guest: "
                f"{', '.join(result['regressed'][:5])}")
        else:
            log(f"selfhost: no unit regressed against the host build's "
                f"{result['host_units']}")
    else:
        log("selfhost: no host manifest in the workdir; unit outcomes are "
            "not compared")

    if rc == 0:
        selfhost_objects(args, arch, vm, tree, units, result, failures)
        result["packages"] = selfhost_packages(args, arch, vm, tree, failures)
    result["cores"] = sweep_cores(args, vm, "selfhost", failures)
    return result
