# DOOM demo

Build [doomgeneric](https://github.com/ozkl/doomgeneric) -- DOOM with its
platform layer cut down to five functions -- with the reference C compiler
and with badc, play the attract-mode demos of Freedoom: Phase 1 headless, and
compare the two builds frame by frame. A frame is the whole 320x200 screen,
hashed, so a wrong value anywhere in the game logic or the renderer shows up
as the first frame that differs.

The sources are **not committed**: `setup.py` fetches them from the
`kromych/badc` vendor-deps release, verifies each sha256, and extracts them
under `demos/doom/.cache/`:

* `doomgeneric-20261011-e257a095.tar.gz`, a `git archive` of
  `ozkl/doomgeneric` commit e257a095 (GPL-2.0);
* `freedoom-0.13.0-3f9b264f.zip`, the Freedoom 0.13.0 release
  (BSD-3-Clause), of which only `freedoom1.wad` is used.

## Files

| File         | Tracked? | Purpose                                                              |
|--------------|:--------:|----------------------------------------------------------------------|
| `setup.py`   | yes      | Fetch and extract the pinned sources and the IWAD. Idempotent.       |
| `smoke.py`   | yes      | Build four ways, run, compare the frames.                            |
| `headless.c` | yes      | The platform layer: no window, no sound, a simulated clock.          |
| `heap.c`     | yes      | An arena at a fixed address for the game's allocations.              |
| `heap.h`     | yes      | Renames the game's malloc family calls to `heap.c`'s functions.      |
| `.cache/`    | no       | Archives, extracted tree, and the PPM frames of the last mismatch.   |

## Workflow

```sh
python demos/doom/setup.py                  # fetches into demos/doom/.cache/
python demos/doom/smoke.py                  # 24200 frames, four builds
python demos/doom/smoke.py --frames 3000    # a shorter run
```

It honors `BADC=path/to/badc`.

## What the smoke does

1. Compiles the 79 units of doomgeneric's Makefile, without its platform
   backend, plus `headless.c` and `heap.c`, at 320x200
   (`-DDOOMGENERIC_RESX=320 -DDOOMGENERIC_RESY=200`), four ways: the
   reference compiler at -O0 and -O2 (`cc -fwrapv` on POSIX, MSVC's `cl`
   with `/Od` and `/O2` on Windows), and badc at -O0 and -O with
   `--gnu -fwrapv`. `--gnu` gives badc the identity `cc` reports, under
   which doomgeneric packs its WAD structures; `-fwrapv` defines the signed
   overflow DOOM's arithmetic performs. Every unit but `heap.c` takes
   `heap.h` ahead of its text (`-include`, `/FI`).
2. Runs each image for 24200 frames, one attract cycle: the title page to
   frame 170, DEMO1 (E1M6) to 7324, the credits, DEMO2 (E2M4) to 14680, a
   page, DEMO3 (E3M9) to 20996, and DEMO4 (E4M6) to 24169. Each frame
   appends a line to `hashes.txt`: the frame index, a 64-bit FNV-1a hash of
   the screen, and the game state, demo sequence, map and gametic.
3. Compares the reference's two levels with each other: if they differ,
   the reference is nondeterministic and the smoke fails saying so. Then
   compares each badc build with the reference -O2 build. The first
   differing frame is reported with its demo, map and gametic, and both
   images are run again up to that frame to write it as
   `.cache/mismatch/<build>/frame_<n>.ppm`.

## Determinism

The clock is simulated: it starts at 1000 ms and advances one tic per drawn
frame and by the requested amount per sleep, so the game sees the same times
on every host. There is no input and no sound.

DOOM's column renderer reads one byte past the end of some texture columns,
into the header of the next block of its zone allocator. What it reads
depends on the addresses the allocator returned, and the system allocators
randomize those. `heap.h`, included ahead of every unit after `<stdlib.h>`,
renames the game's calls to `malloc`, `calloc`, `realloc`, and `free` to
`heap.c`'s functions, which serve them from a zero-filled arena reserved at a
fixed address (`mach_vm_allocate` with `VM_FLAGS_FIXED` on macOS, `mmap` with
`MAP_FIXED_NOREPLACE` on Linux, `VirtualAlloc` on Windows). Every address the
game sees then depends only on the sequence of its own allocations.

The C library's allocations stay on the system heap. Replaced by name, the
malloc family would serve them too, and they differ between C runtimes: on
Windows the printf of badc's runtime caches a numeric locale with `malloc` on
its first call, where the UCRT allocates inside its DLL. Measured with that
design, badc's zone started 0x30 bytes above `cl`'s and two pixels of frame
1569 differed.
