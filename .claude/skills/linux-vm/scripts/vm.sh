#!/bin/bash
# A Linux aarch64 VM on the macOS host, for the linux-vm skill.
#   vm.sh create DIR NAME   disk, UEFI variables, and cloud-init seed in DIR
#   vm.sh start DIR         boot it in the background, ssh on 127.0.0.1:PORT
#   vm.sh pin DIR           check the ssh host key against the serial log and pin it
#   vm.sh guest DIR         install a Linux lane's packages in the running VM
#   vm.sh stop DIR          ACPI power-down, SIGTERM after STOP_WAIT seconds
# create reads PORT (10022), CPUS (8), MEM (16G), DISK (150G), PUBKEY, and records
# them in DIR/vm.conf. It downloads the image unless DIR/dl holds it already.
set -euo pipefail
cmd=${1:?usage: vm.sh create|start|pin|guest|stop DIR}
dir=${2:?directory}
share=${QEMU_SHARE:-/opt/homebrew/share/qemu}
img=noble-server-cloudimg-arm64.img
url=https://cloud-images.ubuntu.com/noble/current
die() { echo "vm.sh: $*" >&2; exit 1; }
running() { [ -f "$dir/vm.pid" ] && kill -0 "$(cat "$dir/vm.pid")" 2>/dev/null; }

if [ "$cmd" = create ]; then
    name=${3:?name}
    pub=${PUBKEY:-$HOME/.ssh/id_ed25519.pub}
    [ -f "$pub" ] || die "no public key at $pub (set PUBKEY)"
    [ ! -e "$dir/disk.qcow2" ] || die "$dir/disk.qcow2 exists"
    mkdir -p "$dir/dl" "$dir/seed"
    dir=$(cd "$dir" && pwd)
    if [ ! -f "$dir/dl/$img" ]; then
        curl -fsS -o "$dir/dl/SHA256SUMS" "$url/SHA256SUMS"
        curl -fS -o "$dir/dl/$img" "$url/$img"
    fi
    (cd "$dir/dl" && /usr/bin/grep " \*$img\$" SHA256SUMS | shasum -a 256 -c -) || die "checksum mismatch"
    qemu-img convert -O qcow2 "$dir/dl/$img" "$dir/disk.qcow2"
    qemu-img resize -q "$dir/disk.qcow2" "${DISK:-150G}"
    # Older qemu packages name the variable store after 32-bit Arm.
    vars=$share/edk2-aarch64-vars.fd
    [ -f "$vars" ] || vars=$share/edk2-arm-vars.fd
    cp "$vars" "$dir/vars.fd"
    printf 'instance-id: %s-1\nlocal-hostname: %s\n' "$name" "$name" > "$dir/seed/meta-data"
    cat > "$dir/seed/user-data" <<EOF
#cloud-config
hostname: $name
users:
  - name: $(id -un)
    groups: [sudo]
    shell: /bin/bash
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    lock_passwd: true
    ssh_authorized_keys:
      - $(cat "$pub")
ssh_pwauth: false
disable_root: true
growpart:
  mode: auto
  devices: ["/"]
EOF
    rm -f "$dir/seed.iso"
    hdiutil makehybrid -quiet -iso -joliet -iso-volume-name cidata \
        -joliet-volume-name cidata -o "$dir/seed.iso" "$dir/seed"
    printf 'name=%s\nport=%s\ncpus=%s\nmem=%s\n' "$name" "${PORT:-10022}" "${CPUS:-8}" "${MEM:-16G}" > "$dir/vm.conf"
    printf 'created %s. For ~/.ssh/config:\n\nHost %s\n  HostName 127.0.0.1\n  Port %s\n  User %s\n  IdentityFile %s\n  HostKeyAlias %s\n' \
        "$dir" "$name" "${PORT:-10022}" "$(id -un)" "${pub%.pub}" "$name"
    exit 0
fi

[ -f "$dir/vm.conf" ] || die "$dir has no vm.conf: run create first"
dir=$(cd "$dir" && pwd)
. "$dir/vm.conf"

case $cmd in
start)
    if running; then echo "already running: pid $(cat "$dir/vm.pid")"; exit 0; fi
    rm -f "$dir/qmp.sock"
    qemu-system-aarch64 -name "$name" -M virt -accel hvf -cpu host -smp "$cpus" -m "$mem" \
        -drive if=pflash,format=raw,readonly=on,file="$share/edk2-aarch64-code.fd" \
        -drive if=pflash,format=raw,file="$dir/vars.fd" \
        -drive if=none,id=hd0,format=qcow2,file="$dir/disk.qcow2",cache=writeback,discard=unmap,detect-zeroes=unmap \
        -device virtio-blk-pci,drive=hd0 \
        -drive if=none,id=cd0,format=raw,readonly=on,file="$dir/seed.iso" \
        -device virtio-blk-pci,drive=cd0 \
        -netdev user,id=n0,hostfwd=tcp:127.0.0.1:"$port"-:22 -device virtio-net-pci,netdev=n0 \
        -device virtio-rng-pci -display none -monitor none -serial file:"$dir/serial.log" \
        -qmp unix:"$dir/qmp.sock",server=on,wait=off -pidfile "$dir/vm.pid" -daemonize
    echo "started $name: pid $(cat "$dir/vm.pid"), ssh port $port"
    ;;
pin)
    # The console ends its lines with CR, and ssh-keyscan prints a comment line first.
    key=$(/usr/bin/grep -a "^ssh-ed25519 .* root@$name" "$dir/serial.log" | tail -1 | tr -d '\r' | awk '{print $1" "$2}' || true)
    scan=$(ssh-keyscan -p "$port" -t ed25519 127.0.0.1 2>/dev/null | /usr/bin/grep -v '^#' | awk '{print $2" "$3}' || true)
    [ -n "$key" ] || die "no host key in serial.log yet: cloud-init prints it at the end of the first boot"
    [ "$key" = "$scan" ] || die "the key ssh offers is not the one in serial.log"
    if ssh-keygen -F "$name" > /dev/null; then die "known_hosts already has $name: remove the old entry first"; fi
    echo "$name $key" >> "$HOME/.ssh/known_hosts"
    echo "pinned $name"
    ;;
guest)
    ssh -o BatchMode=yes "$name" bash -s < "$(dirname "$0")/guest.sh"
    ;;
stop)
    if ! running; then echo "not running"; exit 0; fi
    pid=$(cat "$dir/vm.pid")
    printf '{"execute":"qmp_capabilities"}\n{"execute":"system_powerdown"}\n' \
        | nc -U -w 2 "$dir/qmp.sock" > /dev/null 2>&1 || true
    for ((i = 0; i < ${STOP_WAIT:-120}; i++)); do
        kill -0 "$pid" 2>/dev/null || break
        sleep 1
    done
    if kill -0 "$pid" 2>/dev/null; then
        echo "no power-down after ${STOP_WAIT:-120} s: SIGTERM to $pid"
        kill "$pid"
    fi
    rm -f "$dir/vm.pid" "$dir/qmp.sock"
    echo "stopped"
    ;;
*) die "unknown command $cmd" ;;
esac
