# libplayground

Native C11 backend for the `badc` playground graphics API (`include/playground.h`).
Programs written against `<playground.h>` in the browser playground compile and
link natively without modification against `libplayground.a` over SDL2 and
OpenGL 3.3 Core.

## Features

- Shares the single canonical `include/playground.h` embedded in `badc`'s WASM
  playground (Tier 1 pixels/textures, Tier 2 accelerated 2D + text, Tier 3A
  lit/unlit/wireframe 3D meshes, Tier 3B custom shaders + offscreen FBO render
  targets, scientific colormaps and 2D plotting helpers, and interactive
  controls).
- Automatically translates GLSL ES 3.00 shaders (`#version 300 es` and
  `precision ...;` qualifiers) to desktop OpenGL 3.30 Core so browser shaders
  run natively.
- Renders declarative controls (`pg_slider_f`, `pg_slider_i`, `pg_checkbox`,
  `pg_button`, `pg_select`) in an interactive on-canvas bottom HUD strip.
- Supports headless execution (`PG_HEADLESS=1` and `PG_MAX_FRAMES=N`, or
  building `libplayground_headless.a` with `-DPG_HEADLESS_ONLY=1`) for CI and
  automated testing without a display server.

## Build & Test

Requires SDL2 (`brew install sdl2` on macOS, `apt install libsdl2-dev` on
Debian/Ubuntu) for windowed rendering, or none for `libplayground_headless.a`.

```sh
make          # builds libplayground.a and libplayground.dylib (or .so)
make test     # builds and runs smoke + smoke_headless
```

## Linking a Playground Program Natively

With `badc` (directly emitting a native executable linked against the shared library):

```sh
badc -Iinclude -O ../../playground/examples/gfx-wave-pde/c/main.c -L. -lplayground -o wave_pde
DYLD_LIBRARY_PATH=. ./wave_pde   # Linux: LD_LIBRARY_PATH=. ./wave_pde
```

With host `cc`:

```sh
cc -Iinclude ../../playground/examples/gfx-wave-pde/c/main.c libplayground.a \
   $(pkg-config --libs sdl2) -framework OpenGL -lm -o wave_pde
./wave_pde
```
