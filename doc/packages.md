# Packages

Each release is also made into packages for package managers. This page says what they
hold, how they are made and checked, and what each registry needs before the first
package goes there. [Getting started](getting-started.md#install) says how to install badc.

## Contents

There is one package, `badc`, on every system. It installs the driver with all languages,
`badx`, and on the `PATH` the names of the [other drivers](languages.md) (`badc`, `badz`,
`badh`, `badf`, `badc3`, `badm2`, `badr`) as symbolic links to it. With Chocolatey the names
are programs that start `badx`. Under each name it compiles all languages.
Besides, a package has these files, in `/usr/share` on Linux and in `share` of Homebrew's
prefix:

* `badc/examples/hello`: the small program of each language;
* `badc/examples/perf`: the 21 benchmark kernels in each language;
* `badc/examples/playground`: the playground's examples. The graphics examples are there
  in C alone, as only the playground has the module for the other languages;
* `badc/badr_cargo.py`, which [builds Cargo packages](../src/rust/README.md#use);
* `man/man1`: a manual page for all commands, made from `badx --help`.

Chocolatey's package has the examples in its own folder, `lib\badc`, and `badr_cargo.py`
beside the executable. WinGet installs only what is in the release's archive. The
binaries are those of the release's archives, so their
[requirements](getting-started.md#install) are the same.
No package has files for macOS on Intel processors, as the releases have none.

| Package manager | Template | Result |
| --- | --- | --- |
| apt (Ubuntu, Debian) | `packaging/deb/` | `badc_<version>-1_<amd64 or arm64>.deb` |
| dnf (Fedora, RHEL) | `packaging/rpm/` | `badc-<version>-1.<x86_64 or aarch64>.rpm`, and a source package for Copr |
| Homebrew | `packaging/homebrew/` | a formula |
| Chocolatey | `packaging/chocolatey/` | the source of a package that downloads the archive |
| WinGet | `packaging/winget/` | the manifests of `kromych.badc` |

## Making them

`scripts/packages.py` fills in the version and the checksums from the release's
`SHA256SUMS`. The `.deb` and `.rpm` files take `dpkg-deb` and `rpmbuild`; `recipes`
makes only the others, on Linux or macOS. `scripts/package_share.py`, which it uses, makes
`badc-share-<tag>.tar.gz` with the examples and the manual page. The `README.md` files of
the examples give the commands that build them, and the script runs each:

```sh
gh release download v0.7.1 --pattern 'badx-*' --pattern SHA256SUMS --dir assets
python3 scripts/packages.py --tag v0.7.1 --assets assets --out out recipes
```

`.github/workflows/build-packages.yml` makes all of them, installs them in containers of
Ubuntu, Debian, AlmaLinux, and Fedora, with Homebrew on macOS, and with Chocolatey on
Windows, and runs `packaging/check.sh` there, which builds and runs a program in each
language. WinGet's manifests are installed only by the checks of its registry.
CI calls it with a `badx` of the commit that it tests, if the commit
[changes the packages](testing.md#ci). For each tag, `release.yml` calls
`packages.yml`, which checks the packages of the release in the same way and publishes
them if they pass. For a release that exists, start it by hand:

```sh
gh workflow run packages.yml -f tag=v0.7.1 -f publish=false
```

## Registries

With `publish`, the `.deb` and `.rpm` files and `badc-share-<tag>.tar.gz` are attached to the release, with attestations.
The other steps run only if the repository has their secret:

| Registry | Secret | Before the first package | Command for users |
| --- | --- | --- | --- |
| Homebrew tap | `HOMEBREW_TAP_DEPLOY_KEY`: a deploy key with write access | the public repository `kromych/homebrew-tap` with one commit | `brew install kromych/tap/badc` |
| Chocolatey | `CHOCOLATEY_API_KEY` | an account on community.chocolatey.org; moderators review the package | `choco install badc` |
| WinGet | `WINGET_TOKEN`: a classic GitHub token with the scope `public_repo` | a signed contributor license agreement, in the first pull request | `winget install kromych.badc` |
| Copr | `COPR_CONFIG`: the file that copr.fedorainfracloud.org/api shows | a Fedora account, and the project `badc` with the chroots of both processors | `dnf copr enable kromych/badc && dnf install badc` |

homebrew-core, which needs no tap, accepts a formula from the author of a project only
if the repository has 90 forks, 90 watchers, or 225 stars.
