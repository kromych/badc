#!/bin/sh
# Check an installed badc package of the version $1 with its examples in $2: every command is on the
# PATH, leads to badx, and reports the version, and each language compiles and runs its hello.
set -eu
version=$1
commands="badc badz badh badf badc3 badm2 badr badx"
examples=$2
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT

fail() {
  echo "$1" >&2
  exit 1
}

for command in $commands; do
  path=$(command -v "$command") || fail "$command is not on the PATH"
  case $("$command" --version) in
    "badc $version "*) ;;
    *) fail "$command is not badc $version" ;;
  esac
  # Chocolatey makes programs that start badx, and no links.
  case $(uname -s) in
    Linux | Darwin) [ "$(basename "$(readlink -f "$path")")" = badx ] || fail "$command is not a link to badx" ;;
  esac
  for language in c c3 f90 ha mod rs zig; do
    "$command" -O "$examples/hello/hello.$language" -o "$out/hello.exe" 2>"$out/log" || fail "$(cat "$out/log")"
    # std.debug.print of Zig writes to the standard error.
    case $("$out/hello.exe" 2>&1) in
      Hello*123*) ;;
      *) fail "$command: hello.$language printed something else" ;;
    esac
    rm "$out/hello.exe"
  done
done
badx -O "$examples/perf/nqueens.c" -lm -o "$out/nqueens.exe" 2>"$out/log" || fail "$(cat "$out/log")"
"$out/nqueens.exe" > "$out/log" || fail "$(cat "$out/log")"
[ -f "$examples/playground/README.md" ] || fail "$examples has no playground"
echo "badc $version works as $commands"
