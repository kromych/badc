---
name: linux-vm
description: Creating, starting, stopping, and removing a Linux aarch64 VM on the macOS host (qemu with hvf, an Ubuntu cloud image) and setting it up as a gate lane or a throwaway test machine. Use when the physical Linux aarch64 box is missing, busy, or broken, or when a clean Linux aarch64 system is needed; it says when such a VM is the wrong choice.
---

# A Linux aarch64 VM on the macOS host

`scripts/vm.sh` makes and runs the VM; `scripts/guest.sh` installs what a Linux lane
needs in it. The physical box is the default lane (local-boxes skill).

## When not to use it

- The Mac's memory is shared. A 16 GB VM beside the Windows VM and the agents' builds
  ran the Mac out of memory. Before starting it, look at the free memory and at what
  else runs, and stop other heavy work or give it less with `MEM`.
- It has no nested virtualization: its emulators run under TCG, and the kernel step's
  boots take about 4 s each.
- Its timings move with the Mac's load, so take no performance numbers in it.

## Setting it up

The image is about 600 MB, and `guest` installs packages from Ubuntu, apt.llvm.org,
and rustup. Ask the user before downloading, and before editing `~/.ssh/config`.

```
D=target/ext/<dir>                       # not /tmp: a cleaner empties it
S=.claude/skills/linux-vm/scripts
$S/vm.sh create $D <name>                # PORT, CPUS, MEM, DISK, PUBKEY override
                                         # add the block it prints to ~/.ssh/config
$S/vm.sh start $D
$S/vm.sh pin $D                          # once cloud-init has printed the host keys
$S/vm.sh guest $D
```

- `create` checks the image against the directory's `SHA256SUMS`, makes a sparse
  150 GB disk, and seeds cloud-init with the user, the Mac's key, and a locked
  password. The qemu `virt` machine takes at most 8 CPUs with its default GICv2.
- `pin` compares the key ssh offers with the one the guest printed on its serial
  console, so the first login trusts nothing unchecked.
- `guest` can be run again. It adds a 16 GB swapfile, since the debug test build's
  parallel links ran a 16 GB guest out of memory, and LLVM 23, since `cli_listing`
  fails on Ubuntu's LLVM 18.

## Using it as a lane

```
git remote add <lane> <name>:~/src/compilers/badc/
git config remote.<lane>.badcHostVm true
```

- `badcHostVm` makes its lane hold the Mac's load lock, so timed tests on either side
  do not run against the other's load (pre-push-validation skill).
- Clone the repo at that path in the guest, then check the box as local-boxes says.
- The gate derives its lanes from the remotes: two Linux aarch64 remotes are two
  lanes. Pass `--box` for the one that is meant.
- In the guest, wrap every suite, demo run, and kernel build in `flock
  ~/.badc-heavy.lock`, as on the box with 7 GB: one unlocked measurement filled its
  memory and its swap.

## Stopping and removing it

`vm.sh stop $D` powers it down. The disk grows to 60 GB in a few days' use. Before
deleting the directory, which cannot be undone, ask the user and check that the guest
holds no unpushed work. Then remove its git remote, its block in `~/.ssh/config`, and
its key (`ssh-keygen -R <name>`).
