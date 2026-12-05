# badc playground

badc compiled to WebAssembly (`wasm32-unknown-unknown`) and a static page that
drives it: C sources are compiled, run and linked, and assembly sources
assembled and linked, in the browser, with no server beyond the one that
serves the files. The
site is published at <https://badc.dev/playground/>.

## What it does

* **Editor:** a project of several files (`#include "local.h"` and `#embed`
  resolve among them), up to 32 KiB of source, kept in `localStorage`;
  projects export and import as `.badc.json` or `.zip`, and a share link
  carries a project in the URL's fragment.
* **Run:** the program runs in badc's interpreter in a Web Worker, with
  `--track-pointers` and `--trace` available and stdout and stderr streamed
  as it runs.
* **Assembly, SSA, `-E`:** the x86-64 or AArch64 listing of the object, with
  each instruction tied to its source line; the SSA after register
  allocation; the preprocessed text.
* **Binary:** an executable, shared library or object for any of the five
  targets -- including a freestanding ELF executable, a Mach-O bundle, and
  the PE subsystems (GUI, driver, native, UEFI) -- signed in the browser
  where the format takes a signature (ad hoc or CMS for Mach-O, Authenticode
  for PE), and downloaded.
* **Options:** the platform, output, binary kind and `-O` are menus; a
  command-line field takes badc's options and stays in step with them.

## Running it locally

```sh
rustup target add wasm32-unknown-unknown
python3 playground/build.py           # writes playground/site/badc_playground.wasm
python3 -m http.server -d playground/site --bind 127.0.0.1 8080
```

Then open <http://127.0.0.1:8080/>. The page loads ES modules, a worker and
the `.wasm` by `fetch`, which a browser refuses from `file://`; `127.0.0.1` or
`localhost` is a secure context, which the SHA-256 of a built binary and the
clipboard need.

`build.py` builds `wasm/` against the badc in this tree with fat LTO, at
`opt-level = "s"`, with an 8 MiB stack (`wasm/.cargo/config.toml`), and runs
`wasm-opt -Oz` when binaryen is installed (`--no-opt` skips it).

## Layout

* `wasm/` -- the crate the page calls: request parsing (`flags.rs`), the
  compile, link and run paths (`lib.rs`, `link.rs`), and the JSON replies
  (`json.rs`).
* `site/` -- the page (`index.html`, `style.css`), the UI (`app.js`), the
  worker that hosts the module (`worker.js`), the highlighter, the project
  store, share links, import and export, the starter programs, and the
  Mach-O and PE signers.

The pages workflow builds the module and publishes `site/` at
`/playground/`.

## Limits

* The interpreter calls `<math.h>` functions through the host's C library,
  which a browser does not provide; under **Run**, a program that calls one
  stops at the call. TODO: the interpreter supplies `<math.h>` where the
  host has no dynamic loader.
* Each request is capped at 32 KiB of source; the compiler's own limits are
  those of a native build.
* TODO: Hare, Modula-2 and C3 sources, through the frontends' features;
  the highlighter already knows the three languages.
