# Booting badc kernels on real hardware: Apple Silicon

The distribution's own kernel tree, built by badc and booted on an M2 Mac
mini in place of the distribution's build of the same tree.

## What the machine is

| | |
|---|---|
| Model | Mac mini (Mac14,3, board J473), Apple M2 (t8112), 8 cores |
| Distribution | Fedora Linux Asahi Remix 45, kernel 7.2.12-402.asahi.fc45.aarch64+16k |
| Pages | 16 KiB (`CONFIG_ARM64_16K_PAGES`) |
| Boot chain | m1n1, then U-Boot, then GRUB with BLS entries and `GRUB_DEFAULT=saved` |
| Storage | Apple NVMe (`nvme-apple`) |
| Console | none reachable; netconsole over the built-in Ethernet (`tg3`) |

The box is reached over ssh with key authentication and password-less sudo.

## The tree and the build

The source RPM's `%prep` is three inputs: the upstream tarball, the
distribution's patch (`patch-7.2-redhat.patch`, which carries the platform
drivers), and `Makefile.rhelver`, which the patched Makefile includes. The
configuration is the machine's `/boot/config-<release>` with
`CONFIG_LOCALVERSION="-badc+16k"` and debug info off. The x86_64 build host
cross-builds it:

```sh
export ARCH=arm64 CROSS_COMPILE=aarch64-linux-gnu-
python3 demos/linux/packages.py --arch aarch64 --distro fedora --pkg rpm \
  --tarball linux-7.2.12-asahi.tar --config config-badc --linker badc \
  --phases tree,build,package \
  --real-cc aarch64-linux-gnu-gcc --real-ld aarch64-linux-gnu-ld
```

At badc 058717547a that compiled 23645 units and linked 7533 objects, none
falling back to the reference compiler, into a 146 MiB package carrying
5854 modules.

`olddefconfig` moves 90 options; none of them is a compiler decision:

| cause | options lost |
|---|---|
| no Rust toolchain in the build | the GPU (`DRM_ASAHI`), the AOP, PMP and SEP coprocessor drivers, the AOP audio and sensors, the DRM panic QR code |
| debug info off, so no BTF | `SCHED_CLASS_EXT`, `NET_SCH_BPF`, `IO_URING_BPF_OPS`; modversions fall back to genksyms |
| the host's GNU as 2.42 answers the Kconfig assembler probes | `ARM64_LSUI` (binutils 2.45 adds the extension) |
| the host's OpenSSL | the ML-DSA module-signing key types |

## Installing without touching the boot loader's device trees

m1n1, not GRUB, hands the kernel its device tree, and it reads the trees
from its own payload. The distribution's `kernel-install` hooks
`10-devicetree.install` and `15-update-m1n1.install` rebuild that payload
from the newest installed kernel's trees, and a `-badc` release sorts as
the newest. Installing through the package's scriptlets would therefore
hand the badc build's trees to every later boot, the stock kernel's
included.

The trees are built by the host toolchain (`$(HOSTCC) -E`, then dtc), not by
badc, and all 110 Apple trees in the package are byte-identical to the
stock kernel's. Even so, the install bypasses `kernel-install`:

```sh
V=7.2.12-badc+16k
rpm -ivh --noscripts --nosignature kernel-7.2.12_badc+16k-2.aarch64.rpm
depmod -a $V
for f in vmlinuz System.map config; do cp /lib/modules/$V/$f /boot/$f-$V; done
dracut --kver $V /boot/initramfs-$V.img
grubby --add-kernel=/boot/vmlinuz-$V --initrd=/boot/initramfs-$V.img \
  --title="... ($V) badc" --copy-default --args=panic=30
grub2-reboot <the new entry's id>   # one boot; the default stays stock
```

Nothing is signed: the stock kernel does not enforce module signatures
(`module.sig_enforce` is off) and lockdown is `none`, and the build signs
its modules with its own generated key.

## Results

Four boots, two kernels under two command lines:

| kernel | command line | taint | `late IOMMU probe` warning | gate steps |
|---|---|---|---|---|
| stock | `rhgb quiet` | 4 (S) | no | all pass |
| stock | `loglevel=7`, no `rhgb quiet` | 516 (S, W) | yes | `dmesg-gate` fails on it |
| badc | `loglevel=7`, no `rhgb quiet` | 516 (S, W) | yes | `dmesg-gate` fails on it |
| badc | `rhgb quiet` | 4 (S) | no | all pass |

The S taint (`CPU_OUT_OF_SPEC`) is the stock kernel's on this machine too.
The warning is `iommu.c:656` for the audio DMA controller. Under the verbose
console the IOMMU drivers register at 4.9 s instead of 2.0 s on either
kernel, and the controller's deferred probe then binds between the DART's
registration and its bus replay. It follows the command line, not the
compiler. TODO(#2428): the hw phase boots the kernel under test verbose and
the baseline quiet.

Under the badc kernel the root filesystem (btrfs on NVMe), Ethernet, Wi-Fi,
Bluetooth, HDMI, the speakers' codec, `apple-cpufreq` on all 8 CPUs, the SMC
(hwmon, RTC, GPIO) and the USB-C PD controllers all bind. The gate steps are
`exercise.GATE_STEPS`: sockets, storage, crypto, kunit and dmesg. Compared
with the stock kernel after the same steps:

- `asahi`, the Rust GPU driver, is absent, and with it the render node;
  display output is the C display-coprocessor driver (`appledrm`).
- 154 crypto algorithms register against stock's 155. The missing one,
  `x962(ecdsa-nist-p256)`, is a template instance created when the
  distribution's IMA CA certificate is verified at boot. The spec embeds
  that certificate and `binrpm-pkg` does not. `ecdsa-nist-p256` itself
  registers and passes its self-tests.
- The package ships the kunit modules, which the distribution splits into a
  package this machine does not have. The crypto and kunit steps load them,
  and their dependencies (`vkms`, `rxrpc`, `coresight`, ...) appear in
  `lsmod`. `CONFIG_KUNIT_DEFAULT_ENABLED` is off, so the suites do not run.
- `systemd-growfs-root` and `systemd-growfs@home` fail under both kernels.
