# vendor-deps bundle

Demos that pull a third-party library (`miniz`, `kissfft`,
`bzip2`, `sqlite3`, `stb`, `chibicc`, `tinycc`, `tweetnacl`,
`monocypher`, `bearssl`, `lua`, `curl`, `mbedtls`, `raylib`, `nasm`,
`picocom`, `screen`, `vim`, `simplevisor`, `nuklear`, `openssl`,
`symcrypt`, `systeminformer`, `coroutines`, `libdill`, `libmill`,
`harec`, `qbe`, `hare`, `c3c`, `gm2-suite`, `ack-m2`, `gm2-mc`, `gm2-libgm2`, `fcvs`, `f2c`, the
`demos/fortran` libraries, the `demos/zig`
libraries and Zig itself, `ghostty` with its packages, and `csmith` for
the fuzzer)
fetch the upstream
archive on first use. CI hitting the upstream hosts directly
produced `RemoteDisconnected` failures from the GitHub release
CDN and sourceware.org. To stop those, the upstream archives are
mirrored once on a `kromych/badc` GitHub release and each
demo's `setup.py` pulls from that single URL with a pinned
sha256 verified before extraction.

## Asset naming

```
<name>-<upstream-version>-<upstream-sha-short>.<ext>
```

`upstream-sha-short` is the first 8 hex chars of the upstream
project's identifier for the release:

| library    | source                                  | sha kind        |
|------------|-----------------------------------------|-----------------|
| miniz      | github richgel999/miniz tag commit      | git             |
| kissfft    | github mborgerding/kissfft tag commit   | git             |
| bzip2      | sourceware.org bzip2 release commit     | git             |
| sqlite     | `SQLITE_SOURCE_ID` Fossil release hash  | fossil          |
| stb        | github nothings/stb pinned commit       | git             |
| chibicc    | github rui314/chibicc last `main` commit| git             |
| tinycc     | github TinyCC/tinycc `mob` HEAD commit  | git             |
| ccc        | github anthropics/claudes-c-compiler `main` commit | git     |
| tweetnacl  | tweetnacl.cr.yp.to static `.c` page     | content-sha256  |
| monocypher | github LoupVaillant/Monocypher tag      | tarball-sha256  |
| bearssl    | bearssl.org release tarball             | tarball-sha256  |
| lua        | lua.org source + test-suite tarballs    | tarball-sha256  |
| tcl        | SourceForge tcl release tarball         | tarball-sha256  |
| curl       | curl.se release tarball                 | tarball-sha256  |
| mbedtls    | github Mbed-TLS release tarball         | tarball-sha256  |
| raylib     | github raysan5/raylib tag tarball       | tarball-sha256  |
| nasm       | www.nasm.us release tarball             | tarball-sha256  |
| python     | www.python.org release tarball          | tarball-sha256  |
| python-frozen | `Python/frozen_modules/` of a host build | file-sha256  |
| qemu       | git v11.1.2 tag; bundle assembled off   | git (assembled) |
| pc-bios-x86| qemu 11.1.2 release tarball `pc-bios/`  | tarball-sha256  |
| linux      | cdn.kernel.org release tarball          | tarball-sha256  |
| edk2-mdepkg| edk2-stable tag; MdePkg subset packed   | packed-sha256   |
| edk2-tree  | edk2-stable tag and its firmware submodules, packed | packed-sha256 |
| uemacs     | github torvalds/uemacs `master` commit  | git             |
| picocom    | github npat-efault/picocom tag tarball  | tarball-sha256  |
| screen     | ftp.gnu.org screen release tarball      | tarball-sha256  |
| vim        | github vim/vim tag tarball              | tarball-sha256  |
| simplevisor| github ionescu007/SimpleVisor commit    | git             |
| nuklear    | github Immediate-Mode-UI commit archive | tarball-sha256  |
| coroutines | github tsoding/coroutines commit archive| git             |
| libdill    | github sustrik/libdill commit archive   | git             |
| libmill    | github sustrik/libmill commit archive   | git             |
| csmith     | github csmith-project/csmith commit archive | git         |
| openssl    | openssl release tarball                 | tarball-sha256  |
| symcrypt   | github microsoft/SymCrypt tag archive   | tarball-sha256  |
| systeminformer | github winsiderss/systeminformer tag archive | tarball-sha256 |
| harec      | git.sr.ht/~sircmpwn/harec tag archive   | tarball-sha256  |
| qbe        | c9x.me/compile/release qbe tarball      | tarball-sha256  |
| hare       | git.sr.ht/~sircmpwn/hare tag archive    | tarball-sha256  |
| gm2-suite  | gcc release tarball; gm2 subset packed  | packed-sha256   |
| ack-m2     | github davidgiven/ack tag; subset packed| packed-sha256   |
| gm2-mc     | gcc release tarball; mc subset packed   | packed-sha256   |
| gm2-libgm2 | gcc release tarball; libgm2 packed      | packed-sha256   |
| fcvs       | NIST fcvs21.tar.Z (Wayback); repacked   | packed-sha256   |
| fortran-libs | four github commits, `build_fortran_libs.py` | packed-sha256 |
| f2c        | netlib src.tgz and libf2c.zip; packed   | packed-sha256   |
| c3c        | github c3lang/c3c commit (`master` or a release tag) | git |
| zig        | github ziglang/zig release commit archive | git           |
| zig libraries | github commit archives, `demos/zig/setup.py` | git        |
| zig-0.17.1 | as `zig`, for `demos/zig/fixpoint.py` and `demos/ghostty` | git |
| ghostty    | github ghostty-org/ghostty release commit archive | git     |
| ghostty-*  | the packages of Ghostty's terminal core, deps.files.ghostty.org | git, zig-package |
| kconfig-*  | `/boot/config` of a pinned cloud image  | file-sha256     |

The full sha is recorded in `manifest.json` and in each
demo's `setup.py` constants (`UPSTREAM_SHA`).

## QEMU bundle (assembled)

`qemu` is the one asset that is not a plain upstream archive.
QEMU's build is driven by meson, which generates a large tree of
headers and sources that is not reproducible off-box, so the
demo needs that generated config captured alongside the source.
`build_qemu_bundle.py` assembles the bundle from a configured
QEMU build directory: it trims the source (dropping the git
history, test suite, docs, ROM/firmware blobs, the berkeley
float test data and Python bytecode -- none are compile inputs)
and captures the meson-generated build inputs
(`compile_commands.json`, the `*.rsp` response files, and every
generated `*.h`/`*.c`/`*.inc`/`*.def`). See that script's header
for the per-target capture + `--pack` flow. Pin the packed asset's sha256 in
`demos/qemu/setup.py` and upload it to the release. `manifest.json`
does not track it (it is not produced by `build_bundle.py`).

Each target is configured and built on a host of its own
architecture, in a directory beside a git clone of the release
tag named `qemu-rm` (the compile database names sources as
`../qemu-rm/...`), and built with `ninja -d keeprsp` so the
linker response files survive for the capture. The 11.1.2
bundle was configured with:

```sh
# aarch64
../qemu-rm/configure --target-list=aarch64-softmmu \
    --without-default-features --enable-fdt=system

# x86_64
../qemu-rm/configure --target-list=x86_64-softmmu \
    --without-default-features --enable-fdt=system \
    --enable-kvm --enable-mshv --enable-nitro --enable-tpm \
    --enable-plugins --enable-replication --enable-l2tpv3 \
    --enable-oss --enable-malloc-trim --enable-keyring \
    --enable-vhost-kernel --enable-vhost-net --enable-vhost-user \
    --enable-vhost-crypto --enable-vhost-vdpa \
    --enable-vhost-user-blk-server --enable-libvduse \
    --enable-vduse-blk-export --enable-slirp-smbd \
    --enable-tools --enable-guest-agent --enable-stack-protector \
    --enable-bochs --enable-cloop --enable-dmg --enable-qcow1 \
    --enable-vdi --enable-vhdx --enable-vmdk --enable-vpc \
    --enable-vvfat --enable-qed --enable-parallels \
    --enable-colo-proxy --enable-multiprocess --enable-hv-balloon
```

`--without-default-features` turns every auto-detected feature
off, so the host's installed packages decide only what no option
controls: `CONFIG_X11` (the libX11 headers), `CONFIG_IASL` (an
`iasl` on the path; only a qtest reads it) and the compiler
probes (`__int128`, AVX2, AVX-512BW), which `adapt_config` in
`demos/qemu/smoke.py` turns off. `--enable-fdt=system` needs the
libfdt headers (Fedora: `libfdt-devel`); the smoke links the
system `-lfdt`. A bump diffs each target's `config-host.h` and
`<arch>-softmmu-config-{target,devices}.h` against the previous
capture; what differs should be only what upstream changed.

## EDK II MdePkg subset (`edk2-mdepkg`)

`demos/edk2` builds against `License.txt`, `MdePkg/MdePkg.dec`, the
whole `MdePkg/Include` tree and the top-level sources of the seven
libraries its application links, not the 200 MB tree.
`build_edk2_subset.py` packs that subset from the GitHub archive of an
`edk2-stable<YYYYMM>` tag into a reproducible tarball; the asset name
carries the tag's `YYYYMM` and the first 8 hex digits of the packed
file's own sha256, which `demos/edk2/setup.py` pins:

```sh
curl -LO https://github.com/tianocore/edk2/archive/refs/tags/edk2-stable202608.tar.gz
python3 scripts/vendor_deps/build_edk2_subset.py \
    --archive edk2-stable202608.tar.gz --version 202608 --out /tmp/edk2
```

The `202502` assets predate the packer and are kept for the commits
that name them.

## EDK II tree (`edk2-tree`)

`demos/edk2/build_ovmf.py` and `build_badc_selfhost.py`, which builds CI's
OVMF and AAVMF, build from the whole tree of their `edk2-stable` tag with the
seven submodules the firmware DSCs read. `build_edk2_tree.py` packs a
checkout of the tag with those submodules initialized, without `.git` and
without the submodules' tests, fuzzers, documentation, programs and non-C
bindings, which no `.inf`, `.dsc`, `.dec`, `.fdf` or BaseTools makefile
names. The asset name carries the tag's `YYYYMM` and the first 8 hex digits
of the packed file's own sha256, which `build_ovmf.py` pins:

```sh
git clone --depth 1 --branch edk2-stable202508 \
    https://github.com/tianocore/edk2.git edk2
git -C edk2 submodule update --init --depth 1 <each submodule the packer lists>
python3 scripts/vendor_deps/build_edk2_tree.py --tree edk2 \
    --version 202508 --out /tmp/edk2
```

## Modula-2 sources (`gm2-suite`, `ack-m2`, `gm2-mc`, `gm2-libgm2`)

`demos/modula2` runs gcc's gm2 testsuite and libraries and the
Amsterdam Compiler Kit's Modula-2 library and programs through badc's
Modula-2 front end, not the gcc and ACK trees, and builds gm2's
Modula-2 to C translator mc. `build_m2_subset.py` packs each subset
into a reproducible tarball: from a gcc release tarball,
`gcc/testsuite/gm2`, `gcc/m2/gm2-libs`, `gcc/m2/gm2-libs-iso` and the
licenses; from the GitHub archive of an ACK release tag,
`lang/m2/libm2`, `lang/m2/test`, `examples/hilo.mod` and `Copyright`;
for mc, from a gcc release tarball, `gcc/m2/mc`, its C++ translation
`gcc/m2/mc-boot`, the C runtimes `gcc/m2/mc-boot-ch` and
`gcc/m2/gm2-libs-ch`, the parser generator ppg, the library modules mc,
ppg and gcc's `MC-LIB-DEFS` / `MC-LIB-MODS` import, `gcc/m2/init`, the
licenses and an ATTRIBUTION; for gm2's run-time library, `libgm2`, the
licenses and an ATTRIBUTION. The asset name carries the upstream
version and the first 8 hex digits of the packed file's own sha256,
which `demos/modula2/setup.py` pins:

```sh
curl -LO https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/gcc-14.2.0.tar.xz
python3 scripts/vendor_deps/build_m2_subset.py gm2 \
    --archive gcc-14.2.0.tar.xz --version 14.2.0 --out /tmp/m2
curl -L -o ack.tar.gz https://github.com/davidgiven/ack/archive/refs/tags/release-6-0-pre-5.tar.gz
python3 scripts/vendor_deps/build_m2_subset.py ack \
    --archive ack.tar.gz --version 6.0pre5 --out /tmp/m2
curl -LO https://ftp.gnu.org/gnu/gcc/gcc-16.2.0/gcc-16.2.0.tar.xz
python3 scripts/vendor_deps/build_m2_subset.py mc \
    --archive gcc-16.2.0.tar.xz --version 16.2.0 --out /tmp/m2 \
    --url https://ftp.gnu.org/gnu/gcc/gcc-16.2.0/gcc-16.2.0.tar.xz \
    --retrieved 2026-12-13
python3 scripts/vendor_deps/build_m2_subset.py libgm2 \
    --archive gcc-14.2.0.tar.xz --version 14.2.0 --out /tmp/m2 \
    --url https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/gcc-14.2.0.tar.xz \
    --retrieved 2026-12-22
```

## FORTRAN 77 test suite (`fcvs`)

`demos/fortran` runs NIST's FORTRAN 77 Compiler Validation System,
FCVS 2.1. NIST no longer serves it; the Wayback Machine holds the
archive NIST published, `fcvs21.tar.Z`, compressed by compress(1).
`build_fcvs.py` decodes it, checks its sha256, and packs the 201
files unmodified with an ATTRIBUTION into a reproducible tarball
named after its own sha256, which `demos/fortran/setup.py` pins:

```sh
curl -o fcvs21.tar.Z \
    http://web.archive.org/web/20140908212831id_/http://www.itl.nist.gov/div897/ctg/suites/fcvs21.tar.Z
python3 scripts/vendor_deps/build_fcvs.py --archive fcvs21.tar.Z \
    --retrieved 2026-12-13 --out /tmp/fcvs
```

## FORTRAN 77 to C translator (`f2c`)

netlib serves the translator f2c as `src.tgz` and its run-time library
libf2c as `libf2c.zip`. `build_f2c.py` checks both, and netlib's README,
against the sha256s it records, and packs their files unmodified under
`f2c/src/` and `f2c/libf2c/` with an ATTRIBUTION into a reproducible
tarball named after its own sha256:

```sh
for f in src.tgz libf2c.zip README; do curl -LO https://www.netlib.org/f2c/$f; done
python3 scripts/vendor_deps/build_f2c.py --dir . --retrieved 2026-12-13 --out /tmp/f2c
```

## Licenses and attribution

Each asset carries its upstream license files or an ATTRIBUTION naming
the origin, the retrieval date, the version and the license:

| asset | source | sha kind | license | attribution |
|-------|--------|----------|---------|-------------|
| `gm2-mc-16.2.0-bbc78dd9.tar.gz` | https://ftp.gnu.org/gnu/gcc/gcc-16.2.0/gcc-16.2.0.tar.xz, retrieved 2026-12-13 | packed-sha256 | GPL-3.0-or-later; the gm2 libraries with the GCC Runtime Library Exception 3.1 | `ATTRIBUTION`, `COPYING3`, `COPYING.RUNTIME`; `gm2-mc-16.2.0-bbc78dd9.ATTRIBUTION` |
| `gm2-libgm2-14.2.0-256a5536.tar.gz` | https://ftp.gnu.org/gnu/gcc/gcc-14.2.0/gcc-14.2.0.tar.xz, retrieved 2026-12-22 | packed-sha256 | GPL-3.0-or-later with the GCC Runtime Library Exception 3.1 | `ATTRIBUTION`, `COPYING3`, `COPYING.RUNTIME`; `gm2-libgm2-14.2.0-256a5536.ATTRIBUTION` |
| `fcvs-2.1-3dde0db8.tar.gz` | NIST ITL, http://www.itl.nist.gov/div897/ctg/suites/fcvs21.tar.Z (Last-Modified 1999-09-27), through its Wayback capture of 2014-09-08, retrieved 2026-12-13 | packed-sha256 | US government work, not subject to copyright in the US (17 U.S.C. 105); NIST's licensing statement for its software | `ATTRIBUTION`, quoting https://www.nist.gov/open/license; `fcvs-2.1-3dde0db8.ATTRIBUTION` |
| `f2c-20240504-29b810f1.tar.gz` | https://www.netlib.org/f2c/src.tgz (Last-Modified 2025-03-03) and https://www.netlib.org/f2c/libf2c.zip (Last-Modified 2024-01-31), retrieved 2026-12-13 | packed-sha256 | the AT&T, Lucent and Bellcore permission notice | `ATTRIBUTION`, quoting `src/Notice`, which `libf2c/Notice` repeats; `f2c-20240504-29b810f1.ATTRIBUTION` |
| `c3c-0.8.7-90de6bba.tar.gz` | https://github.com/c3lang/c3c/archive/90de6bbabdd68f80fc3f558fdfae95faec69ca88.tar.gz (tag v0.8.7), retrieved 2026-12-13 | git | MIT (`LICENSE`), except the compiler sources under `src/`, LGPL-3.0 (`LICENSE_SRC`) | upstream `LICENSE`, `LICENSE_SRC`, `README.md` "Licensing"; `c3c-0.8.7-90de6bba.ATTRIBUTION` |

## x86 ROM set (`pc-bios-x86`)

The trimmed source drops `pc-bios/` because those prebuilt blobs
are not compile inputs, but an emulator linked without a data
directory still loads them at run time: QEMU's `pc` / `q35`
machines want the firmware (SeaBIOS) plus the option ROMs for the
APIC helper, the `-kernel` loader and the VGA BIOS. The kernel
lane boots a badc-built image under a self-linked emulator and
passes `-L` at this set, and the qemu demo's QMP shutdown check
gives it to its q35 machine. It is packed straight from an upstream
release tarball, so no build directory is involved:

```sh
curl -O https://download.qemu.org/qemu-11.1.2.tar.xz
python3 scripts/vendor_deps/build_qemu_bundle.py \
    --pack-pc-bios qemu-11.1.2.tar.xz --out /tmp/roms
```

The blob list is `PC_BIOS_X86` in that script; the asset name
carries the release version and the first 8 hex digits of the
release tarball's sha256. Pin the packed asset's sha256 in
`demos/qemu/setup.py` (`PC_BIOS_SHA256`) and upload it to the
release. `manifest.json` does not track it either.

## Distribution kernel configs (`kconfig-<distro>-<arch>`)

These four have no upstream URL: each is the `/boot/config-$(uname -r)`
that a pinned distribution cloud image ships, so the image digest is
what pins it and the file's own sha256 names the asset. Produce one
with `demos/linux/packages.py --phases config --config from-vm`, copy
it into the bundle directory, then run `build_bundle.py`, which hashes
it like any other asset. It refuses to run rather than guessing when a
config it lists is not there, and prints the command that makes it.
`packages.py --config vendor` is the consumer: it resolves
`(distribution, architecture)` to the asset and verifies the same
digest before the build uses it.

## Refreshing the bundle

When bumping a library version (or rotating the bundle for
any reason):

1. Update the `Source` entry in `build_bundle.py` (URL,
   version, upstream SHA) for the lib that changed. For a
   `kconfig-*` entry there is no URL: re-extract the config and
   update its sha256.
2. Run `python3 scripts/vendor_deps/build_bundle.py -v`. It
   downloads each archive, computes sha256, writes
   `vendor-deps-bundle/manifest.json`, and prints the
   `gh release` command to upload the assets.
3. Run that printed `gh release` command. The default tag is
   `vendor-deps-v1`; bump to `vendor-deps-v2` if you want a
   clean cut without `--clobber`-ing the existing assets, and
   pass `--tag vendor-deps-v2` to the script in step 2 so the
   printed command matches.
4. Update each demo's `setup.py` to point at the new asset:
   - `VERSION`, `UPSTREAM_SHA`, `SHA256` (and `RELEASE_TAG`
     if you cut a new tag in step 3).
   The `ASSET` and `URL` constants are derived from those.
5. Commit + push. CI fetches from the new release on the
   next run.

Local `setup.py` runs use the same code path: cached
archives in `demos/<lib>/.cache/` are reused on a sha256
hit, refetched on a miss.

## Auth model (`_fetch.py`)

Each demo's `setup.py` calls into `_fetch.py`, which has two
download paths:

* **`GITHUB_TOKEN` / `GH_TOKEN` set** -- look the asset up by
  name on the tagged release via `api.github.com`, then GET its
  asset URL with `Accept: application/octet-stream`. GitHub
  redirects to a short-lived signed CDN URL; urllib follows.
  Works for private and public repos.
* **No token** -- hit the public
  `https://github.com/<repo>/releases/download/<tag>/<name>`
  URL anonymously. Works once the repo is public; while the
  repo is private GitHub returns 404 to anyone unauthenticated
  (it does not distinguish 401 from 404 to avoid leaking repo
  existence).

The token is sent to `api.github.com` over TLS and nowhere
else; it stays out of error messages and off disk. CI's
auto-provisioned `secrets.GITHUB_TOKEN` is mapped into env in
`.github/workflows/ci.yml`; once the repo is public that
mapping (and any local `export GITHUB_TOKEN=$(gh auth token)`)
becomes unnecessary, and external contributors can run the
smokes without a token.

Local cheat-sheet for a private-repo run:

```sh
export GITHUB_TOKEN=$(gh auth token)
python3 demos/sqlite3/smoke.py    # or any other demo's smoke
```
