# Ghostty's terminal core

`demos/ghostty/` compiles the terminal core of [Ghostty](https://github.com/ghostty-org/ghostty)
1.4.0, the library `libghostty-vt`, with badc and runs its unit tests: the
parser of escape sequences, the screen and its scrollback, reflow, selection,
search, the Kitty graphics and keyboard protocols, and the C interface of the
library. No other compiler takes part.

The demo supports macOS on ARM64. Linux and Windows are not supported yet, and
the gate does not run the demo there. For Linux the core has to be built and
tested on x86-64 and ARM64, and `--record` has to write their lists,
`expected/linux-x86_64.txt` and `expected/linux-aarch64.txt`.

## Setup and run

```sh
cargo build --release --features "full zig"
python3 demos/ghostty/setup.py -v
python3 demos/ghostty/smoke.py -v
```

`setup.py` unpacks Ghostty, the three packages that the core uses, and the
standard library of Zig 0.17.1, the version Ghostty 1.4.0 is built with, into
`demos/ghostty/src/` (gitignored). Each archive is checked against its sha256.

`smoke.py` takes the steps of Ghostty's `zig build test-lib-vt`:

1. It builds the three generators of the Unicode tables and runs them. Their
   output has to be what the official compiler's programs write.
2. It compiles `wuffs`, the C library that decodes images, to an object, and
   translates its header to a Zig module.
3. It builds the core as a static library and Ghostty's 24 C programs that show
   its use (`example/c-vt*`), and compares what they print with the output that
   the official compiler's library gives.
4. It builds the test program of the core with its C interface (`vt-c`) and runs
   it. With `--zig-library` it does the same for the core without the interface
   (`vt`), whose tests are among those of `vt-c`.

The build is optimized (`-O --verify-ssa`) and in Debug mode, where Ghostty
checks the integrity of its pages after each step; some of its tests compile in
no other mode. `-O0` leaves the optimizer out. The functions in C++ (SIMD) are
left out, as with the build's `-Dsimd=false`.

The smoke fails when a program does not build, a test fails, or a file has
fewer passing tests than `expected/<host>.txt` lists. `--record` writes the
host's list, and `--work <dir>` keeps the programs, which have a home folder of
their own there.

## The whole program

The terminal itself is not part of the demo, as it needs a window and C++
libraries. On macOS, with the command lines of Ghostty's build, badc compiles
the program, its complete test suite, and its C libraries; the system's compiler
takes the C++ sources and three C files that use `_Float16`. The test suite has
the results of the official compiler's build: of 4104 tests 4078 pass and 26 are
skipped. The command-line actions, such as `+show-config` and `+list-keybinds`,
print the same. For them the program is built through its C library, as the
macOS application does it: without an application runtime Ghostty's own `main`
uses `std.io`, which Zig 0.17.1 no longer has.
