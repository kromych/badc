# libplayground

`<playground.h>` (`include/playground.h`, the header the playground's module
embeds) over SDL2 and OpenGL 3.3 core, so that a program written in the
playground builds and runs natively.

- GLSL ES 3.00 shaders (`#version 300 es`, `precision` statements) are
  translated to GLSL 3.30.
- The controls (`pg_slider_f`, `pg_slider_i`, `pg_checkbox`, `pg_button`,
  `pg_select`) are drawn in a strip along the canvas's bottom edge.
- `PG_HEADLESS=1` runs without a window, and `PG_MAX_FRAMES=N` ends the
  run after N frames; `libplayground_headless.a`, built with
  `-DPG_HEADLESS_ONLY=1`, needs neither SDL2 nor OpenGL.

## Building

SDL2 (`brew install sdl2`, `apt install libsdl2-dev`) for the windowed
library; nothing for the headless one. The Makefile builds on macOS and
Linux.

```sh
make          # libplayground.a and libplayground.dylib (Linux: .so)
make test     # smoke and smoke_headless, headless
```

## Linking a program

With badc, against the shared library:

```sh
badc -Iinclude -O ../../playground/examples/gfx-wave-pde/c/main.c -L. -lplayground -o wave_pde
DYLD_LIBRARY_PATH=. ./wave_pde   # Linux: LD_LIBRARY_PATH=. ./wave_pde
```

With the system's compiler, against the static library:

```sh
cc -Iinclude ../../playground/examples/gfx-wave-pde/c/main.c libplayground.a \
   $(pkg-config --libs sdl2) -framework OpenGL -lm -o wave_pde
./wave_pde
```
