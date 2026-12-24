#!/bin/bash
# What a Linux aarch64 lane needs, on Ubuntu 24.04; run in the guest by `vm.sh guest`.
# Running it again changes nothing that is already in place.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
llvm=23
key=/etc/apt/keyrings/apt.llvm.org.asc

# The debug test build's parallel links outgrow 16 GB without swap.
if [ ! -f /swapfile ]; then
    sudo fallocate -l 16G /swapfile
    sudo chmod 600 /swapfile
    sudo mkswap /swapfile > /dev/null
    echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab > /dev/null
fi
swapon --show | grep -q /swapfile || sudo swapon /swapfile

# Ubuntu's LLVM 18 does not decode every instruction the listing tests cover.
if [ ! -f $key ]; then
    curl -fsSL --proto '=https' https://apt.llvm.org/llvm-snapshot.gpg.key | sudo install -D -m 0644 /dev/stdin $key
fi
printf 'Types: deb\nURIs: https://apt.llvm.org/noble/\nSuites: llvm-toolchain-noble-%s\nComponents: main\nSigned-By: %s\n' $llvm $key \
    | sudo tee /etc/apt/sources.list.d/apt-llvm-org.sources > /dev/null
sudo apt-get update -qq
sudo apt-get install -y -qq git python3 util-linux build-essential gcc clang llvm \
    make flex bison bc libelf-dev libssl-dev cpio zstd \
    qemu-system-arm qemu-efi-aarch64 qemu-system-x86 ovmf \
    cmake ninja-build pkg-config libglib2.0-dev zlib1g-dev libfdt-dev \
    gdb csmith libcsmith-dev cvise creduce llvm-$llvm clang-$llvm > /tmp/apt.log 2>&1 \
    || { tail -20 /tmp/apt.log; exit 1; }

if [ ! -x "$HOME/.cargo/bin/rustup" ]; then
    curl --proto '=https' --tlsv1.2 -fsS https://sh.rustup.rs -o /tmp/rustup-init.sh
    sh /tmp/rustup-init.sh -y -q --default-toolchain stable --profile default
fi

# The gate runs `ssh HOST bash -s`: these lines go ahead of .bashrc's early return
# for a shell that is not interactive.
if ! grep -q "llvm-$llvm/bin" "$HOME/.bashrc"; then
    sed -i "1i . \"\$HOME/.cargo/env\"\nPATH=\"/usr/lib/llvm-$llvm/bin:\$PATH\"" "$HOME/.bashrc"
fi
. "$HOME/.cargo/env"
rustc --version
"/usr/lib/llvm-$llvm/bin/llvm-objdump" --version | grep -m1 version
