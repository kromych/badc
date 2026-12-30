#!/usr/bin/env python3
"""Build the vendor-deps release bundle for badc demos.

Demos that pull a third-party library (miniz, kissfft, bzip2,
sqlite3) fetch the upstream archive on first use. CI hitting
the upstream hosts directly turned out to be flaky -- see the
`RemoteDisconnected` failures on macos runners. To fix that we
mirror the upstream archives once on a `kromych/badc` GitHub
release and have each `setup.py` pull from that single URL,
verifying a pinned sha256 before unpacking.

This script is the one-shot that produces the assets:

  - download every upstream archive into a working directory
    (an asset with no upstream -- a distribution kernel config
    taken out of a cloud image -- has to be placed there first,
    and the script says which command produces it),
  - resolve the upstream commit SHA (or Fossil hash for sqlite)
    so each filename embeds enough provenance to retrace where
    it came from,
  - compute the sha256 of each archive,
  - write a manifest.json next to the assets, and
  - print the `gh release create` command to upload them.

Run it locally when bumping a library version, then upload the
output and bump the matching constants in each demo's
`setup.py`. CI itself does NOT run this script -- it only ever
fetches the already-uploaded assets.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import shutil
import subprocess
import sys
import urllib.request
from dataclasses import dataclass
from pathlib import Path

DEFAULT_RELEASE_TAG = "vendor-deps-v1"
DEFAULT_REPO = "kromych/badc"


@dataclass
class Source:
    name: str
    ext: str
    upstream_sha: str
    sha_kind: str  # "git", "fossil", "tarball-sha256", "file-sha256" or "zig-package"
    version: str = ""
    url: str = ""  # empty for an asset produced here rather than downloaded
    produced_by: str = ""  # the command that produces such an asset

    @property
    def asset_name(self) -> str:
        stem = f"{self.name}-{self.version}" if self.version else self.name
        return f"{stem}-{self.upstream_sha[:8]}{self.ext}"


SOURCES = [
    Source(
        name="miniz",
        version="3.1.2",
        url="https://github.com/richgel999/miniz/releases/download/3.1.2/miniz-3.1.2.zip",
        ext=".zip",
        upstream_sha="77d0dce8627735138c51770d1799a1ef48f2117d",
        sha_kind="git",
    ),
    Source(
        name="kissfft",
        version="131.2.0",
        url="https://github.com/mborgerding/kissfft/archive/refs/tags/131.2.0.zip",
        ext=".zip",
        upstream_sha="7bce4153c6bc8aba2db0e889e576f9d00505cbe1",
        sha_kind="git",
    ),
    Source(
        name="bzip2",
        version="1.0.8",
        url="https://sourceware.org/pub/bzip2/bzip2-1.0.8.tar.gz",
        ext=".tar.gz",
        upstream_sha="6a8690fc8d26c815e798c588f796eabe9d684cf0",
        sha_kind="git",
    ),
    Source(
        name="sqlite-amalgamation",
        version="3540100",
        url="https://www.sqlite.org/2026/sqlite-amalgamation-3540100.zip",
        ext=".zip",
        upstream_sha="555e07ef33f69a0957d24d8e555b702464a131d6f1607f4c3c1e4551e8e6ca76",
        sha_kind="fossil",
    ),
    Source(
        # stb is a collection of single-file public-domain headers
        # with no versioned releases -- pin to a commit instead.
        # Version uses the commit's author date so the asset name
        # carries enough provenance to retrace a bump.
        name="stb",
        version="20261023",
        url="https://github.com/nothings/stb/archive/003501f6d7a8668ce8b6d875e34dd97ad0d5d5b5.zip",
        ext=".zip",
        upstream_sha="003501f6d7a8668ce8b6d875e34dd97ad0d5d5b5",
        sha_kind="git",
    ),
    Source(
        # chibicc -- Rui Ueyama's small self-hosting C compiler.
        # No versioned releases; the project's last commit on `main`
        # is the canonical "release". Version embeds the commit's
        # author date for provenance.
        name="chibicc",
        version="20201207",
        url="https://github.com/rui314/chibicc/archive/90d1f7f199cc55b13c7fdb5839d1409806633fdb.zip",
        ext=".zip",
        upstream_sha="90d1f7f199cc55b13c7fdb5839d1409806633fdb",
        sha_kind="git",
    ),
    Source(
        # tinycc -- Fabrice Bellard's TCC, pinned to the `mob` branch
        # because the last release tag (release_0_9_27, 2017). Version
        # embeds the commit's author date.
        name="tinycc",
        version="20261016",
        url="https://github.com/TinyCC/tinycc/archive/e23dabed154a8495f3ac1ff3cc9d04fa1c207893.zip",
        ext=".zip",
        upstream_sha="e23dabed154a8495f3ac1ff3cc9d04fa1c207893",
        sha_kind="git",
    ),
    Source(
        # Claude's C Compiler (ccc), a reference leg of the perf table built
        # by tests/perf/build_ccc.py. No releases; pinned to the `main` head,
        # author-date version. The asset is the upstream GitHub archive of
        # the commit.
        name="claudes-c-compiler",
        version="20260205",
        url="https://github.com/anthropics/claudes-c-compiler/archive/6f1b99acb2f4ec2414592136c2009fe7713deec3.tar.gz",
        ext=".tar.gz",
        upstream_sha="6f1b99acb2f4ec2414592136c2009fe7713deec3",
        sha_kind="git",
    ),
    Source(
        # TweetNaCl -- the auditable NaCl implementation. Upstream
        # ships only `tweetnacl.c` + `tweetnacl.h` on a static web
        # page, no tarball, no VCS. Pinned by the sha256 of
        # `tweetnacl.c` (the canonical content identifier); the
        # mirror wraps the two files in a single tar.gz so each
        # demo can fetch with one URL and one sha256.
        name="tweetnacl",
        version="20140427",
        url="https://tweetnacl.cr.yp.to/20140427/tweetnacl.c",
        ext=".tar.gz",
        upstream_sha="02e65bc3013ff2168983365e55906bc783c4c7e0a60d8100f17bb303a17175c4",
        sha_kind="content-sha256",
    ),
    Source(
        # MonoCypher -- modern auditable crypto in two files (plus
        # an optional SHA-512 + RFC 8032 Ed25519 module). The
        # upstream sha is the sha256 of the released tarball
        # itself (github does not expose a stable commit sha for
        # the tag download).
        name="monocypher",
        version="4.0.3",
        url="https://github.com/LoupVaillant/Monocypher/archive/refs/tags/4.0.3.tar.gz",
        ext=".tar.gz",
        upstream_sha="a7cbae546fbdc489bca632c3747e1ceb8ca3d4bd39e2706a0916f28ccd280e50",
        sha_kind="tarball-sha256",
    ),
    Source(
        # BearSSL -- full TLS 1.0-1.2 stack in portable C99. The
        # vendored archive is the upstream `bearssl-0.6.tar.gz`;
        # the demo extracts a focused hash / MAC / KDF subset.
        name="bearssl",
        version="0.6",
        url="https://bearssl.org/bearssl-0.6.tar.gz",
        ext=".tar.gz",
        upstream_sha="6705bba1714961b41a728dfc5debbe348d2966c117649392f8c8139efc83ff14",
        sha_kind="tarball-sha256",
    ),
    Source(
        # CPython 3.15.1 source distribution from www.python.org.
        # Pinned by the sha256 of the released .tgz (the vendored asset
        # is that file renamed to the `name-version-sha8` convention).
        name="python",
        version="3.15.1",
        url="https://www.python.org/ftp/python/3.15.1/Python-3.15.1.tgz",
        ext=".tar.gz",
        upstream_sha="133d85e118dc32621cda1d9d1d7d9694fe0c5e82bc339a7d528c109fe8b36387",
        sha_kind="tarball-sha256",
    ),
    Source(
        # Lua 5.5.0 -- the interpreter source distribution from
        # www.lua.org. Pinned by the sha256 of the released tarball
        # (Lua is published as standalone tarballs, with no public
        # VCS or commit identifier).
        name="lua",
        version="5.5.1",
        url="https://www.lua.org/ftp/lua-5.5.1.tar.gz",
        ext=".tar.gz",
        upstream_sha="1c4b4068d67061f2a2231ad2b5422e77acea1487ea9890f6320af614f4373dce",
        sha_kind="tarball-sha256",
    ),
    Source(
        # curl 8.23.0 -- HTTP client library. Standalone release
        # tarball from curl.se with no VCS identifier in the download
        # name, so pinned by the tarball sha256.
        name="curl",
        version="8.23.0",
        url="https://curl.se/download/curl-8.23.0.tar.gz",
        ext=".tar.gz",
        upstream_sha="e3de77cfa6367083c776a26647fc9f633b538c06c3baa73d931a252ac8f72b49",
        sha_kind="tarball-sha256",
    ),
    Source(
        # Mbed TLS 3.6.7 (LTS) -- the curl demo's TLS backend. The release
        # archive published with the tag, pinned by its sha256.
        name="mbedtls",
        version="3.6.7",
        url="https://github.com/Mbed-TLS/mbedtls/releases/download/mbedtls-3.6.7/mbedtls-3.6.7.tar.bz2",
        ext=".tar.bz2",
        upstream_sha="a7e8bcbec0e6f761b4af24f25677626b35f762f68eef79c08677a363212d11f6",
        sha_kind="tarball-sha256",
    ),
    Source(
        # raylib 6.2 -- the asset is the upstream GitHub archive of the
        # 6.2 tag (commit 02566453880e06bec97f5b8160fa6fe1e98397ca),
        # pinned by its own sha256.
        name="raylib",
        version="6.2",
        url="https://github.com/raysan5/raylib/archive/refs/tags/6.2.tar.gz",
        ext=".tar.gz",
        upstream_sha="df7a13129b1bec9e73a6962efff170beba310ee6eab8f94cd000b7316b4db5ee",
        sha_kind="tarball-sha256",
    ),
    Source(
        # NASM 3.02 -- the www.nasm.us release tarball, which ships the
        # generated instruction tables and the golden suite. No VCS
        # identifier in the download, so pinned by the tarball sha256.
        name="nasm",
        version="3.02",
        url="https://www.nasm.us/pub/nasm/releasebuilds/3.02/nasm-3.02.tar.xz",
        ext=".tar.xz",
        upstream_sha="87336eba53b4acfe917424ab5d500d2b0054d9f5148d35c2273ccf2cfb712f0d",
        sha_kind="tarball-sha256",
    ),
    Source(
        # Lua 5.5.0 official test suite -- published as a separate
        # tarball at www.lua.org/tests/. Same pin model as the
        # interpreter source: sha256 of the tarball.
        name="lua-tests",
        version="5.5.1",
        url="https://www.lua.org/tests/lua-5.5.1-tests.tar.gz",
        ext=".tar.gz",
        upstream_sha="da07b543872dc0bb2ff12aabd0c248578d78df3eb6b67efdc537a46d455c7f31",
        sha_kind="tarball-sha256",
    ),
    Source(
        # Tcl 8.6.18 -- the interpreter source distribution from
        # SourceForge. Published as a standalone tarball with no public
        # commit identifier, so it is pinned by the tarball sha256. The
        # distribution carries its own `tests/` directory (the suite the
        # demo runs), so no separate test asset is needed.
        name="tcl",
        version="8.6.18",
        url="https://prdownloads.sourceforge.net/tcl/tcl8.6.18-src.tar.gz",
        ext=".tar.gz",
        upstream_sha="14f9af32b1767ff718477a8f974ad03c34341097e6b43f4ce54644ee974e268e",
        sha_kind="tarball-sha256",
    ),
    Source(
        # QuickJS -- Fabrice Bellard's JavaScript engine. No versioned
        # release tarball; pin to the github commit. Version embeds the
        # release date from the upstream VERSION file for provenance.
        name="quickjs",
        version="20260604",
        url="https://github.com/bellard/quickjs/archive/3d5e064e9dd67c70f7962836505a7fa067bf0a4e.tar.gz",
        ext=".tar.gz",
        upstream_sha="3d5e064e9dd67c70f7962836505a7fa067bf0a4e",
        sha_kind="git",
    ),
    Source(
        # Linux kernel source, the defconfig sweep corpus pinned in
        # demos/linux/setup.py. Published as a standalone tarball on
        # cdn.kernel.org, so pinned by the tarball sha256.
        name="linux",
        version="7.2.9",
        url="https://cdn.kernel.org/pub/linux/kernel/v7.x/linux-7.2.9.tar.xz",
        ext=".tar.xz",
        upstream_sha="b4c5dfbe51a364a6c7f03869200f88c8e1f77403539005f14b7fc6bc91b8d8ba",
        sha_kind="tarball-sha256",
    ),
    Source(
        # libmill -- Go-style CSP coroutines in C. No release since
        # 2017; pin to the master head. Version embeds the commit's
        # author date. The demo currently fetches this archive from
        # upstream directly; the mirror entry keeps the bump workflow
        # uniform.
        name="libmill",
        version="20210209",
        url="https://github.com/sustrik/libmill/archive/e8937e624757663f5379018cae3f2b3e916afb6c.tar.gz",
        ext=".tar.gz",
        upstream_sha="e8937e624757663f5379018cae3f2b3e916afb6c",
        sha_kind="git",
    ),
    Source(
        # libdill -- structured concurrency in C. Same pin model as
        # libmill: master head, author-date version.
        name="libdill",
        version="20220810",
        url="https://github.com/sustrik/libdill/archive/32d0e8b733416208e0412a56490332772bc5c6e1.tar.gz",
        ext=".tar.gz",
        upstream_sha="32d0e8b733416208e0412a56490332772bc5c6e1",
        sha_kind="git",
    ),
    Source(
        # tsoding/coroutines -- minimal coroutine library whose context
        # switch is hand-written SysV AMD64 asm in naked functions.
        # No releases; pin to the main head, author-date version.
        name="coroutines",
        version="20250823",
        url="https://github.com/tsoding/coroutines/archive/7d50b7162a58a1d7f136145de0cc9d46fb82a7f8.tar.gz",
        ext=".tar.gz",
        upstream_sha="7d50b7162a58a1d7f136145de0cc9d46fb82a7f8",
        sha_kind="git",
    ),
    Source(
        # MicroEMACS -- Linus Torvalds' uemacs. No releases; pin to the
        # master head, author-date version. The asset is the upstream
        # GitHub archive of the commit.
        name="uemacs",
        version="20210330",
        url="https://github.com/torvalds/uemacs/archive/1c1b25ef723c952ca557cb5ff6d8db159ef1d4bc.tar.gz",
        ext=".tar.gz",
        upstream_sha="1c1b25ef723c952ca557cb5ff6d8db159ef1d4bc",
        sha_kind="git",
    ),
    Source(
        # picocom -- serial terminal emulator. The asset is the upstream
        # GitHub archive of the 3.1 tag, pinned by its own sha256.
        name="picocom",
        version="3.1",
        url="https://github.com/npat-efault/picocom/archive/refs/tags/3.1.tar.gz",
        ext=".tar.gz",
        upstream_sha="e6761ca932ffc6d09bd6b11ff018bdaf70b287ce518b3282d29e0270e88420bb",
        sha_kind="tarball-sha256",
    ),
    Source(
        # GNU Screen -- terminal multiplexer. The asset is the upstream
        # release tarball, pinned by its own sha256.
        name="screen",
        version="5.0.2",
        url="https://ftp.gnu.org/gnu/screen/screen-5.0.2.tar.gz",
        ext=".tar.gz",
        upstream_sha="ca9a2c7e240919bc7ac12124593ae4529bb4eb5f7349d8857829b7e3f0b3b332",
        sha_kind="tarball-sha256",
    ),
    Source(
        # Vim -- the editor. The asset is the upstream GitHub archive of
        # the v9.2.1226 tag, pinned by its own sha256.
        name="vim",
        version="9.2.1226",
        url="https://github.com/vim/vim/archive/refs/tags/v9.2.1226.tar.gz",
        ext=".tar.gz",
        upstream_sha="c23d04422e829ed43beadd2ece18715580184a7340e5ec5abb569cd202a440d0",
        sha_kind="tarball-sha256",
    ),
    Source(
        # SimpleVisor -- Alex Ionescu's Intel VT-x hypervisor. No
        # versioned releases; pinned to the master head, author-date
        # version. The asset is the upstream GitHub archive of the commit.
        name="simplevisor",
        version="20181209",
        url="https://github.com/ionescu007/SimpleVisor/archive/989d33b1bc6569965d7aad3bd50a8d35fa4c359e.zip",
        ext=".zip",
        upstream_sha="989d33b1bc6569965d7aad3bd50a8d35fa4c359e",
        sha_kind="git",
    ),
    Source(
        # Nuklear -- immediate-mode GUI. The asset is the upstream GitHub
        # archive of commit a7353204d0, four past v4.13.3 (whose
        # demo/gdi/main.c does not compile), pinned by its own sha256.
        name="nuklear",
        version="a7353204d0",
        url="https://github.com/Immediate-Mode-UI/Nuklear/archive/a7353204d0f76fa38df9e9a2c02247b52c3bc878.tar.gz",
        ext=".tar.gz",
        upstream_sha="fc259d261f0a0065bbb0805625ae18c0955a01cf1530646dec5e3334eb6dc8bf",
        sha_kind="tarball-sha256",
    ),
    Source(
        # OpenSSL -- the release tarball, pinned by the sha256 the release
        # publishes beside it.
        name="openssl",
        version="4.1.0",
        url="https://github.com/openssl/openssl/releases/download/openssl-4.1.0/openssl-4.1.0.tar.gz",
        ext=".tar.gz",
        upstream_sha="50c17baf54cb008f6ce42d50deb4b28050a1aad711636cabd4b241c7e90cc2fd",
        sha_kind="tarball-sha256",
    ),
    Source(
        # harec -- the Hare bootstrap compiler (C11). Tag 0.26.3 archive from
        # SourceHut, pinned by its own sha256.
        name="harec",
        version="0.26.3",
        url="https://git.sr.ht/~sircmpwn/harec/archive/0.26.3.tar.gz",
        ext=".tar.gz",
        upstream_sha="524473dd26b27dd9b0ce895d4658d3969ffd646ae7fbc0164b36d6cbe5b5a94e",
        sha_kind="tarball-sha256",
    ),
    Source(
        # QBE -- the C99 compiler backend harec targets. Release 1.3 tarball,
        # pinned by its own sha256.
        name="qbe",
        version="1.3",
        url="https://c9x.me/compile/release/qbe-1.3.tar.xz",
        ext=".tar.xz",
        upstream_sha="d587905d620dc5e1d2bfa7c2cc642b9b837aa89a3188c6e37b53d756cf66e320",
        sha_kind="tarball-sha256",
    ),
    Source(
        # hare -- the Hare standard library and build driver (pure Hare). Tag
        # 0.26.3 archive from SourceHut, pinned by its own sha256.
        name="hare",
        version="0.26.3",
        url="https://git.sr.ht/~sircmpwn/hare/archive/0.26.3.tar.gz",
        ext=".tar.gz",
        upstream_sha="dcf1d7153df834715fd9a18cfc5fabf2eb2076db9c46833668d57f2622f8eb19",
        sha_kind="tarball-sha256",
    ),
    Source(
        # c3c -- the C3 language compiler (no-LLVM C-backend build), release
        # 0.8.7 at its tagged commit.
        name="c3c",
        version="0.8.7",
        url="https://github.com/c3lang/c3c/archive/90de6bbabdd68f80fc3f558fdfae95faec69ca88.tar.gz",
        ext=".tar.gz",
        upstream_sha="90de6bbabdd68f80fc3f558fdfae95faec69ca88",
        sha_kind="git",
    ),
    # Distribution kernel configurations, one per (distribution, architecture)
    # cloud image pinned in demos/linux/package_common.py. They are not published
    # anywhere upstream: each is /boot/config-$(uname -r) taken out of the
    # booted image, so the image digest is what pins them and the file's own
    # sha256 is what names the asset. The version field is empty because the
    # distribution release is the image's, not the config's.
    *[
        Source(
            name=f"kconfig-{distro}-{arch}",
            ext=".config",
            upstream_sha=sha,
            sha_kind="file-sha256",
            produced_by=(f"python3 demos/linux/packages.py --arch {arch} "
                         f"--distro {distro} --phases config "
                         f"--config from-vm"),
        )
        for distro, arch, sha in (
            ("fedora", "x86_64",
             "1c0d2e478cdc33747fb3bdd9e332677c517b5791c8cbed0454d22e6e430042d5"),
            ("fedora", "aarch64",
             "044be830f7df5cb19c1b38ea42383e1a770b3722efb2b375cc86ac2efcfb2530"),
            ("ubuntu", "x86_64",
             "b07d3cb0d53236b021d73038e315018801fa6b843529d53129ad94a2a5233bf6"),
            ("ubuntu", "aarch64",
             "a61fbda882ae55d5321e55012f41d52e20c52f2a5de31808f89342eeb5d69cdc"),
        )
    ],
    # demos/zig: the GitHub archives of the nine libraries' pinned commits,
    # which demos/zig/setup.py fetches, and of Zig 0.15.2's release commit,
    # which demos/zig/bootstrap_zig.py builds. The version is the commit's
    # author date, or the release it tags.
    *[
        Source(
            name=name,
            version=version,
            url=f"https://github.com/{repo}/archive/{sha}.tar.gz",
            ext=".tar.gz",
            upstream_sha=sha,
            sha_kind="git",
        )
        for name, repo, sha, version in (
            ("uuid-zig", "r4gus/uuid-zig", "e9baee2dfd30f6b73ceb501294ed406cd5ade40a", "20261020"),
            ("zig-toml", "sam701/zig-toml", "9a208ed4793f7eed243194aa8e189265dd9e8f74", "20261203"),
            ("zig-string", "JakubSzark/zig-string", "dd08a9de08da371831797b06d330e14d2338a416", "20260624"),
            ("zmath", "zig-gamedev/zmath", "43250209495cfb8a1a8d56c2977c563139c6eafe", "20261021"),
            ("mvzr", "mnemnion/mvzr", "7fa5930dc069b9294e686b1c96cca0aad3247f5a", "20261125"),
            ("zig-args", "ikskuh/zig-args", "ad3c89ecdb2979b8b5d52b43b78e79bf51293235", "20260708"),
            ("zig-clap", "Hejsil/zig-clap", "d7b9b5727f2ad156144a889141b14bbfc45de687", "20261110"),
            ("zalgebra", "kooparse/zalgebra", "b5ebfef29a76fffdf1bc5424ac4c9f49fe323df2", "20261014"),
            ("zig-datetime", "frmdstryr/zig-datetime", "f0533643245419b5b967679365ab8d56a472c40e", "20260309"),
            ("zig", "ziglang/zig", "e4cbd752c8c05f131051f8c873cff7823177d7d3", "0.15.2"),
        )
    ],
    # demos/ghostty: the release's tagged commit, the source of the Zig it is
    # built with, whose standard library the demo takes, and the packages of
    # the terminal core, from the addresses in Ghostty's build.zig.zon files.
    *[
        Source(
            name=name,
            version=version,
            url=url,
            ext=".tar.gz",
            upstream_sha=sha,
            sha_kind=kind,
        )
        for name, version, sha, kind, url in (
            ("ghostty", "1.4.0", "83fb95624b0439ee660c2679b43b38c8b63769cd", "git",
             "https://github.com/ghostty-org/ghostty/archive/83fb95624b0439ee660c2679b43b38c8b63769cd.tar.gz"),
            ("zig-0.17.1", "", "be248cc1fdc3cc654f9ec8ba68514bcb93b204fe", "git",
             "https://github.com/ziglang/zig/archive/be248cc1fdc3cc654f9ec8ba68514bcb93b204fe.tar.gz"),
            ("ghostty-uucode", "0.2.0", "ea62149739404a73c202b48a33bf6dd2af4bd9b0", "git",
             "https://deps.files.ghostty.org/uucode-ea62149739404a73c202b48a33bf6dd2af4bd9b0.tar.gz"),
            ("ghostty-wuffs", "", "7411f488fe2e2c205c3d3b3d28638b7356522930", "git",
             "https://deps.files.ghostty.org/wuffs-7411f488fe2e2c205c3d3b3d28638b7356522930.tar.gz"),
            # The Zig package hash, a multihash with the prefix 1220.
            ("ghostty-pixels", "", "7ff340169c7d40c570b4b6a97db614fe47e0d83b5801a932dcd44917424c8806", "zig-package",
             "https://deps.files.ghostty.org/"
             "pixels-12207ff340169c7d40c570b4b6a97db614fe47e0d83b5801a932dcd44917424c8806.tar.gz"),
        )
    ],
]


def fetch(url: str, dst: Path, log) -> None:
    log(f"fetching {url}")
    with urllib.request.urlopen(url) as resp, dst.open("wb") as out:
        shutil.copyfileobj(resp, out)


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def fail(msg: str) -> int:
    print(f"build_bundle: {msg}", file=sys.stderr)
    return 1


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument(
        "--out",
        default="vendor-deps-bundle",
        help="output directory for the assets + manifest (default: ./vendor-deps-bundle)",
    )
    p.add_argument(
        "--tag",
        default=DEFAULT_RELEASE_TAG,
        help=f"release tag to print in the upload command (default: {DEFAULT_RELEASE_TAG})",
    )
    p.add_argument(
        "--repo",
        default=DEFAULT_REPO,
        help=f"GitHub repo for the upload command (default: {DEFAULT_REPO})",
    )
    p.add_argument("-v", "--verbose", action="store_true")
    args = p.parse_args(argv)

    def log(msg: str) -> None:
        if args.verbose:
            print(msg, file=sys.stderr)

    out_dir = Path(args.out).resolve()
    out_dir.mkdir(parents=True, exist_ok=True)

    manifest: dict[str, dict[str, str]] = {}
    asset_paths: list[Path] = []

    for src in SOURCES:
        asset = out_dir / src.asset_name
        if asset.is_file():
            log(f"already present: {asset.name}")
        elif src.url:
            fetch(src.url, asset, log)
        else:
            return fail(f"{src.asset_name} has no upstream to fetch; produce "
                        f"it with `{src.produced_by}` and copy it into "
                        f"{out_dir}")
        digest = sha256_of(asset)
        manifest[src.name] = {
            "asset": src.asset_name,
            "version": src.version,
            "upstream_sha": src.upstream_sha,
            "upstream_sha_kind": src.sha_kind,
            "upstream_url": src.url,
            "produced_by": src.produced_by,
            "sha256": digest,
        }
        asset_paths.append(asset)
        print(f"{src.asset_name}  sha256={digest}")

    manifest_path = out_dir / "manifest.json"
    manifest_path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(f"\nmanifest -> {manifest_path}")

    rel_paths = " \\\n    ".join(str(p) for p in asset_paths + [manifest_path])
    print(
        "\nUpload with:\n"
        f"  gh release create {args.tag} \\\n"
        f"    --repo {args.repo} \\\n"
        f'    --title "vendor deps for demo smokes" \\\n'
        '    --notes "Mirror of upstream miniz / kissfft / bzip2 / sqlite '
        "amalgamation archives. Filenames embed upstream version + short "
        "commit/fossil SHA. sha256 of each asset is in manifest.json and "
        "pinned in each demo's setup.py.\" \\\n"
        f"    {rel_paths}\n"
        f"\nIf the tag already exists use `gh release upload {args.tag} --repo {args.repo} --clobber <files>` instead."
    )

    if shutil.which("gh") is None:
        print(
            "\n(note: `gh` was not found on PATH -- install GitHub CLI to run the upload command)",
            file=sys.stderr,
        )
    else:
        # Light hint that the user is logged in -- doesn't auto-upload, just diagnostics.
        try:
            subprocess.run(
                ["gh", "auth", "status"],
                check=True,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        except subprocess.CalledProcessError:
            print(
                "(note: `gh auth status` failed -- run `gh auth login` before the upload command above)",
                file=sys.stderr,
            )

    return 0


if __name__ == "__main__":
    sys.exit(main())
