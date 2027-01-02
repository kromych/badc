#!/bin/bash
# Archive the drivers of each target, and write the archives' checksums to SHA256SUMS.
#   archive_drivers.sh <tag> <folder with final-<target>/<driver>> <folder for the archives> <driver>...
set -euo pipefail
tag=$1 final=$2 out=$3
shift 3
mkdir -p "$out/stage"
out=$(cd "$out" && pwd)
for dir in "$final"/final-*/; do
  target=$(basename "$dir")
  target=${target#final-}
  case "$target" in *windows*) ext=.exe ;; *) ext="" ;; esac
  for name in "$@"; do
    stage="$name-$tag-$target"
    mkdir -p "$out/stage/$stage"
    cp "$dir$name$ext" README.md LICENSE* "$out/stage/$stage/"
    chmod +x "$out/stage/$stage/$name$ext"
    # Builds the packages of Cargo with the Rust frontend.
    case "$name" in badr|badx) cp scripts/badr_cargo.py "$out/stage/$stage/" ;; esac
    if [ -n "$ext" ]; then
      (cd "$out/stage" && zip -qr "../$stage.zip" "$stage")
    else
      tar czf "$out/$stage.tar.gz" -C "$out/stage" "$stage"
    fi
  done
done
cd "$out"
shopt -s nullglob
sha256sum -- *.tar.gz *.zip > SHA256SUMS
cat SHA256SUMS
