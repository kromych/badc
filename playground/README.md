# badc playground

The [playground](https://badc.dev/playground/) runs a WebAssembly build of
badc (`wasm32-unknown-unknown`) in the browser. It compiles C, Modula-2,
Hare, C3, Zig, Fortran, and Rust and assembles and links assembly files
locally.

Try [N-Queens in Zig](https://badc.dev/playground/?engine=wasm#ex=nqueens&l=zig)
to compile a program for `wasm32-wasi` and run it in the browser.
The [command-line example](../demos/zig/README.md#compiling-zig-to-webassembly)
shows how to save the same program as a `.wasm` file.

## What it does

* **Editor** -- A project holds up to 256 KiB of source in 32 files in
  `localStorage`. Local includes and `#embed` resolve among them. Export and
  import projects as `.badc.json` or `.zip`.
* **Large examples** -- Editing a larger example or one with downloaded data
  saves a new project. *Reset example* restores the original files and settings.
  The browser, JSON backups, and *Share* links keep the example's language and
  version, the changed files, and references to unchanged files. If the bundled
  source or data changes, the page reports the mismatch and keeps the saved
  edits available for download. Export a ZIP to keep all source files
  independently of the site's version. Downloaded data stays separate.
* **Links:** *Share* copies a link to the project. While the project holds
  a bundled example's files unchanged, the link names the example:
  `#ex=<example>&l=<language>`, where `<example>` is the example's directory
  under `examples/` (or the id of one defined in `site/starters.js`) and
  `<language>` is `c`, `modula2`, `hare`, `c3`, `zig`, `fortran`, `rust` or
  `asm`;
  without `l` the example opens in the first of these it comes in. `t`
  (platform, such as `windows-x64`), `m` (`run`, `debug`, `asm`, `ssa`, `pp`
  or `build`), `b` (binary kind, such as `shared`) and `f` (the command-line
  options) follow where they differ from the example's own. Any other
  project travels in the link: `#v1z=` (deflate-compressed JSON in
  base64url) or `#v1u=` (uncompressed), with its files and the same
  settings. The example menu's link button beside an example, or Ctrl+C or
  Cmd+C on its row, copies the example's link in the current language, or
  in the example's own when it has no version in it. An example opened from
  the menu or in another language has its link in the address bar, too, until
  the first edit; a reload opens the project it was loaded into. A link opens
  a preview that is not saved: an edit or *Save as project* saves it as a new
  project. An unknown example,
  language, key or value is reported and loads nothing. A `#v1` link
  carries someone else's code, so its program waits for *Run*; an example
  link opens only code bundled with the playground, so it runs as the
  example menu runs it.
* **Languages:** a file's extension picks its compiler: C (`.c`), assembly
  (`.s`, `.S`, `.asm`), and badc's frontends for Modula-2 (`.mod`, `.def`,
  `.m2`, `.mi`), Hare (`.ha`), C3 (`.c3`, `.c3i`), Zig (`.zig`), Fortran
  (`.f90`, `.f95`, `.f03`, `.f08`, `.f`, `.for`, `.f77`, `.ftn`; uppercase
  extensions run the preprocessor) and Rust (`.rs`). A language's files compile
  together into
  one program, which links with the C units. In Hare each directory is a
  module instead: `use a::b` names the project's directory `a/b`. A module
  that no other uses, such as the one with `main`, exports plain names, which
  C units and other modules reach as they are or by `@symbol`.
  A Rust crate starts at `main.rs` or `lib.rs`, and its `mod` items name the
  other files. It has `core`, `alloc` and `std`, and `use playground` for the
  graphics (`wasm/rust/playground.rs`); other crates are not available.
  An option goes to the languages that take it, such as `-fwrapv` to C and not
  to Hare; a warning names each one that no file of the project takes.
* **Run:** the program is compiled to WebAssembly and runs in a Web Worker,
  or runs there in badc's interpreter (see *Engines*), with stdout and stderr
  streamed as it runs.
* **Graphics:** a C program that includes `<playground.h>` draws on a canvas
  beside its output: pixel buffers and textures, 2D shapes, text and
  transforms, lit 3D meshes, GLSL ES 3.00 shaders and render targets, with
  keyboard and mouse input and sliders, checkboxes, buttons and menus on the
  page. `pg_frame()` ends a frame: the run stops until the page has drawn it,
  and continues with the input of the next. `pg_present()` also waits for the
  page's next frame, as a native swap waits for vertical sync. The page draws
  with WebGL2, or with Canvas2D (no 3D or shaders) where WebGL2 is
  unavailable.
* **Debug:** an interactive source-level debugger
  with breakpoints -- set from the gutter, with F9, or with the
  *Breakpoint* button for the cursor's line -- Continue / Step Over / Step
  Into / Step Out / Pause and selectable call stack frames. The default
  interpreter shows parameters, locals, globals, structs, bitfields, arrays,
  strings and pointers, including after runtime faults. The WebAssembly
  debugger supports downloaded data and shows memory-backed scalars. The
  program compiles first and runs with the breakpoints set when it starts;
  stops, faults and breakpoint changes are announced to screen readers.
* **Assembly, SSA, `-E`:** the x86-64 or AArch64 listing of the object, with
  each instruction tied to its source line; the SSA after register
  allocation; the preprocessed text.
* **Binary:** an executable, shared library or object for any of the five
  native targets -- including a freestanding ELF executable, a Mach-O bundle, and
  the PE subsystems (GUI, driver, native, UEFI) -- signed in the browser
  where the format takes a signature (ad hoc or CMS for Mach-O, Authenticode
  for PE), and downloaded.
* **Build downloads** -- After a WebAssembly run, *Download .wasm* saves
  the compiled program for `wasm32-wasi`. Graphics modules also need the
  `playground` imports. *Build ZIP* beside either a native binary or a WebAssembly
  module pairs its bytes with `badc-build.json`. This manifest records the
  compiler version, target, output kind, compiler flags, and SHA-256 hashes of
  the sources and output where Web Crypto is available. It lists WebAssembly
  imports and the paths and hashes of any downloaded data. The ZIP leaves out
  source files, data, program arguments, and signing keys. Use the project's
  own ZIP to save the corresponding sources.
* **Options:** the platform, output, binary kind and `-O` are menus; a
  command-line field takes badc's options and stays in step with them,
  including the frontends' `--m2-dialect=iso|pim|gm2-iso|gm2-pim`,
  `--m2-no-checks`, `--c3-no-checks`, `--zig-test`, `--zig-no-stdlib`,
  `--zig-mode=debug|release-safe|release-fast|release-small`,
  `--edition=2015|2018|2021|2024`, `--rust-test`, `--rust-no-checks`,
  `--rust-no-debug-assertions`, `-ffree-form`,
  `-ffixed-form`, `-fdefault-real-8`, `-fdefault-integer-8`,
  `-fimplicit-none` and `-cpp`. `-I`, `-iquote` and `-isystem` name a
  directory of the project, `.` for its root.
* **Settings:** the color scheme -- dark, light, eleven named schemes and
  two high-contrast ones, with text at WCAG AA contrast (4.5:1) in every
  scheme and AAA (7:1) in the high-contrast ones, and *System* following the
  device's appearance and its increased-contrast preference -- the
  interface scale, the editor's font and size, the time limit after which
  the worker is stopped, and the engine of a run, kept in `localStorage`. The page follows
  forced colors, and on a narrow screen the panes stack and the page
  scrolls. `node playground/check_themes.mjs` checks that each scheme sets
  every color and meets the contrast floors.
* **Color-scheme menu:** the button left of Settings shows a monitor for
  *System*, a sun for a light scheme and a moon for a dark one, and opens a
  menu of *System*, *Light* and *Dark*, with the active named scheme as a
  checked item, and *More schemes...*, which opens Settings. It changes the
  same setting as Settings; the keys are those of a WAI-ARIA menu button.
* **Saved data:** Settings lists what the page keeps in this browser -- the
  settings, the projects, the assistant's settings and presets in
  `localStorage`, and the API keys kept for the tab in `sessionStorage` --
  and *Clear saved data*, after a confirmation, deletes every key of either
  store that starts with `badc_playground_`, and no other key of the
  origin, and reloads the page with the defaults. A page served by the MCP
  server gets the server's projects and settings back on the reload: the
  server keeps them in its memory.

* **AI assistant:** **AI** opens a panel that sends prompts from the browser
  to a model server on the same computer (Ollama, LM Studio, llama.cpp, or
  another OpenAI-compatible server) or, with the user's key, to OpenRouter
  (by key or by signing in), OpenAI, Anthropic or Gemini. Nothing is sent
  until the user sends a prompt, fetches the models, tests the connection or
  signs in; with *Send project context* each prompt carries the project's
  files, up to 24,000 characters. A key is kept in the page's memory, or in `sessionStorage` for the
  tab with *Keep for tab*, and goes only to the endpoint it was entered for;
  presets, settings and share links hold no key. The page's
  `Content-Security-Policy` lets it connect only to its own origin,
  `127.0.0.1`, `localhost` and those four providers. With tools enabled the
  assistant reads and edits the project's files, compiles and runs them,
  drives the debugger, and **Undo AI Edits** restores the project.

## Engines

A run has two engines. Both print the same and draw the same frames for
every example, which `check_examples.mjs` and `check_gfx.mjs` check, except
where a program names its target.

* **WebAssembly:** the project is compiled for `wasm32-wasi` with its flags,
  linked with badc's WASI C library, and run by the browser. `long`, `size_t`
  and pointers have 32 bits and the predefined macros are those of WASI,
  whatever platform is selected; the line under the output says so. A wait in
  `pg_frame()`, `pg_present()` or a sleep suspends the program through
  JavaScript Promise Integration.
* **Interpreter:** the unoptimized SSA of the selected platform, with that
  platform's types and macros. It supports `--track-pointers` and `--trace`.

*Run programs* in Settings picks the engine, and `?engine=auto`, `wasm` or
`interp` in the page's address takes its place. *Automatic* uses WebAssembly
except in these cases, and the line under the output gives the reason:

* the browser has no `WebAssembly.Suspending`;
* the flags hold `--track-pointers`, `--trace` or `--interp`, or name a
  platform with `--target`; the platform selected in the page does not count;
* the program does not build for `wasm32-wasi`, such as one that needs a
  64-bit `long`.

*As WebAssembly* reports each of these as an error.

A program with an error can behave differently under WebAssembly:

* A read or write through a null pointer reaches memory at address 0 and is
  not reported, except by a function of `<playground.h>`.
* A double free or a use after free is not detected; `--track-pointers`
  detects a use after free.
* A stack overflow is reported as an access out of bounds. The stack has
  8 MiB, the interpreter's 256 KiB.
* A panic in Rust aborts, which runs no destructor and ends the program with
  the status 134. On the platforms of the interpreter it unwinds, and a
  program that does not catch it ends with 101.
* In C, C3, Fortran and Hare, the smallest value of a signed integer type
  divided by -1 may trap, where the interpreter gives that value. A floating
  value converted to an integer type that cannot hold it may give a result
  other than the interpreter's.

A sleep works under WebAssembly and is not implemented in the interpreter.

### Debugging a WebAssembly program

Open **Settings**, choose **As WebAssembly** under **Debug programs**, then
start Debug. This setting takes effect with the next session and is
independent of *Run programs*. The browser needs `WebAssembly.Suspending`.
Both debuggers disable optimizations. Choose the interpreter for null
pointer reads, double frees, stack overflow and inspection after a fault.

The worker reads the linked program's DWARF line table and inserts a
hook at each recorded user location after the function prologue. The
program tracks the call stack and checks breakpoints and step depth in
WebAssembly. Only a stop calls the JavaScript debugger. Pause and changes
to breakpoints take effect when the worker can receive commands, such as
at a graphics wait. Stop replaces the worker if a tight loop never yields.

The Variables panel reads scalar values from the selected frame's memory.
Parameters held in Wasm locals may appear as `<unavailable>`. The line
table can group several statements on one line. The current debug data
lacks lexical lifetime ranges, global variables and aggregate layouts.
The WebAssembly debugger supports up to 262,144 locations and 4,096
instrumented calls on the stack, subject to the browser's stack limit.

## MCP server

`mcp_server.mjs` serves the playground's module to Model Context Protocol
clients; it needs Node 22 or later and `site/badc_playground.wasm`, and no
packages:

```json
{
  "mcpServers": {
    "badc-playground": {
      "command": "node",
      "args": ["/path/to/badc/playground/mcp_server.mjs"]
    }
  }
}
```

Its tools manage the projects and their files, load examples and starters,
set the flags and target, check flags and explain diagnostics, compile, run,
and produce the listings, debug in the SSA interpreter, build, sign and
inspect binaries, report a target's predefined macros, make share links,
and open links of both forms; the resources are the state, the projects, the signing
identity, the examples, the limits and the project's files. The server reads
only the module and the site's files and runs no other program; projects and
signing keys stay in its memory.

`--serve PORT` adds an HTTP server on `127.0.0.1` beside stdio, and
`--http PORT` serves HTTP alone: MCP at `/mcp`, and the site, whose pages
show and change the server's state. A request whose `Host` is not a loopback
name or address, or a browser request from a page the server did not serve,
is refused.

## Running it locally

```sh
rustup target add wasm32-unknown-unknown
python3 playground/build.py           # writes site/badc_playground.wasm and site/examples.js
python3 -m http.server -d playground/site --bind 127.0.0.1 8080
```

Then open <http://127.0.0.1:8080/>. The page loads ES modules, a worker and
the `.wasm` by `fetch`, which a browser refuses from `file://`; `127.0.0.1` or
`localhost` is a secure context, which the SHA-256 of a built binary and the
clipboard need.

`build.py` first runs the host compiler to prepare the native and WASI
runtime archives. The WebAssembly module embeds them compressed, so the
first build for a target can link the runtime without compiling its C
sources in the browser or fetching extra files. To reuse matching archives
from a host build with Fortran enabled, set `BADC_RUNTIME_SETS` to the
directory passed to `badc --emit-runtime-sets`. Direct Cargo builds without
archives and links requiring a custom runtime ABI still use the sources.

`build.py` builds `wasm/` against the badc in this tree with fat LTO, at
`opt-level = "s"`, with an 8 MiB stack (`wasm/.cargo/config.toml`), and runs
`wasm-opt -Oz` when binaryen is installed (`--no-opt` skips it).

## Layout

* `wasm/` -- the crate the page calls: request parsing (`flags.rs`), the
  compile, link and run paths (`lib.rs`, `link.rs`), the interactive debugger
  session (`debug.rs`), the build of a WebAssembly run (`wasm_build.rs`),
  its optional debugger hooks (`debug_hooks.c`), the
  graphics of `<playground.h>` (`gfx.rs`) and their calls from such a run
  (`program.rs`), the Rust crate of a project (`rust.rs`), the crate
  `playground` that it can use (`rust/playground.rs`), and the JSON replies
  (`json.rs`).
* `site/` -- the page (`index.html`, `style.css`), the UI (`app.js`,
  `app_elements.js`, `project_context.js`, `source_view.js`, `debug_session.js`,
  `debugger_ui.js`, `example_picker.js`, `theme_menu.js`), the module worker that hosts the
  module (`worker.js`), the requests it sends the module (`protocol.js`), the
  host of a WebAssembly run (`program.js`) and its faults (`traps.js`),
  its debugger (`debug_wasm.js`, `debug_dwarf.js`, `debug_instrument.js`), the
  highlighter, the project store, share links, import and export, the
  starter programs, the Mach-O and PE signers, and the assistant
  (`app_assistant.js`, `ai_client.js`, `ai_ui.js`, `ai_bench.js`, and `text_edit.js`, which the
  MCP server shares).
* `mcp_server.mjs`, `mcp_core.mjs`, `mcp_wasm_worker.mjs` -- the MCP server,
  its tools, and the worker thread that runs the module; `cli_flags.mjs`
  edits a command line, and `binary_inspect.mjs` reads a built binary.
* `engines.mjs` -- the module in Node with both engines, for the checks.
* `worker_thread.mjs` -- `site/worker.js` in a Node worker thread, for the
  checks and other Node hosts.
* `examples/` -- one directory per example: `example.json` (its name, mode,
  `flags`, `flagsByLang`, the flags of a language's version in place of
  `flags`, and `group`, the path of groups the example menu lists it under,
  such as `["Windows", "Drivers"]`) and a directory per language it comes in
  (`c`, `modula2`, `hare`, `c3`, `zig`, `fortran`, `rust`, `asm`). `build.py` bundles
  them into `site/examples.js`, and a version past 256 KiB or 32 files into a file of its
  own under `site/examples/`, which the page reads when the example is opened.
* `data` in an `example.json` lists the files its program reads, each with its
  `path` (`/data/<name>`), its `url` beside the page, its `size` and `sha256`,
  the `downloadSize` the progress bar counts to, a `label`, and the `license`
  the page links to beside it. The file may be
  compressed with gzip; `size` and `sha256` are those of the unpacked one. The
  page (`site/data.js`) downloads them at the first run, before the time limit
  starts, and keeps them in the browser's cache. The program can only read
  `/data`; the files it creates in `/tmp` it can open again, rename and delete,
  and they last until it ends. In a program without `data`, opening a file that
  exists fails under both engines: the interpreter has no files but those of
  `tmpfile()`, and a program behaves the same under each. One with `data` runs
  and debugs as WebAssembly only. The interpreter and a browser without
  `WebAssembly.Suspending` explain the limitation.
* `links` in an `example.json` lists pages of the example, such as its source
  and its licenses, each with a `label` and a `url`. The page shows them above
  the editor while the example is open.

The pages workflow builds the module, runs the checks, and publishes `site/`
at `/playground/`.

The branch of this repository pushed last, other than `master`, is published at
<https://badc.dev/playground-dev/> (`.github/workflows/playground-dev.yml`). The
page shows its branch and commit. `stage_dev.py` gives it storage keys of its
own, since both pages are served from one origin. A fork's branches are not
published.

## Checks

`check_examples.mjs`, `check_gfx.mjs` and `check_program.mjs` run programs as
WebAssembly and need Node 26.

* `node playground/check_examples.mjs` -- every example in every language,
  under both engines.
* `node playground/check_program.mjs` -- the WebAssembly engine: WASI, the
  calls of `<playground.h>`, faults, the choice of the engine, and
  `worker.js` under each engine.
* `node playground/check_themes.mjs` -- the color schemes and their contrast.
* `node playground/check_debugger.mjs` -- debug sessions through the module's
  exports and through `worker.js` in a worker thread. Node 26 also tests
  stepping, data and graphics waits under WebAssembly.
* `node playground/check_host.mjs` -- what a host other than the page
  uses (see *Hosts*).
* `node playground/check_gfx.mjs` -- the frames the module encodes for
  `<playground.h>`, runs that stop at each frame in the module and in
  `worker.js`, the debugger across `pg_frame()`, the resource limits, and the
  page's renderers over mock contexts; each run is repeated as WebAssembly.
* `node playground/check_projects.mjs` -- example edits, backups, share links,
  size limits, and changes to the original files.
* `node playground/check_ui.mjs [--shots DIR] [--example-projects]` -- the debugger's page in a
  headless Chromium-based browser (`$CHROME`, or one installed in the usual
  place): keyboard operation and focus, the live region, the stop fallback,
  the editor lock, touch target sizes, forced colors, the 150% scale, the
  example menu, the assistant's panel, a run's waits under both engines, the
  color-scheme menu, clearing the saved data, saved projects that cannot
  open, and examples in files of their own and with downloaded data.
  The glyph atlas check reads pixels from WebGL2. In CI the headless
  browser uses SwiftShader so the check can run without a GPU.
  Use `--example-projects` to run only the example project and build download checks.
  Needs Node 22 or later.
* `node playground/check_mcp.mjs` -- the MCP server over stdio and HTTP,
  the `Host` and `Origin` checks, and the sync with a page in the headless
  browser.

### Measuring WebAssembly debugger overhead

After building the playground and a CLI with `--features full`, run
`node playground/debug_probe/run.mjs` with Node 26. Set `BADC` to choose
a compiler other than `target/release/badc`.

The probe compiles the C wave simulation at `-O0 -g` and uses the page's
DWARF reader, debugger and hooks. It pauses once at line 22 of
`drop_ripple` through `WebAssembly.Suspending`, reads `x = 36` and `y = 42`
from the live frame, and resumes. It checks every frame, both output
streams and the exit status against an uninstrumented run.

To measure a larger program, run `python3 demos/doom/setup.py` once to
prepare the [headless benchmark](../demos/doom/README.md), then run
`node playground/debug_probe/run.mjs --large`. The probe uses the same
translation units, resolution and input data as the native smoke test.
It replays the first demo, checks the frame hashes and game state, and
stops at the first pixel in `hash_frame` to read the loop index and
64-bit accumulator. The benchmark inputs stay local.

The JSON report compares module sizes and frame times with the guards
disabled. Both builds keep the same host imports and omit debug sections.
Ten alternating runs per build measure 64 frame intervals each and omit
the first eight from timing. The suspended run is separate. The probe
reads frame-backed values and does not track promoted locals, lexical
lifetimes or individual statements sharing a source line.

## Hosts

A program other than the page -- an editor extension, for one -- loads
`site/worker.js` (in Node, through `worker_thread.mjs`) or the module
itself, and uses what the page does and also:

* `wasm_set_limits(max_source_bytes, max_project_files)`: the project caps
  of the instance, up to 16 MiB and 2048 files; `0` restores the page's.
  `worker.js` calls it with the `limits` (`{ maxSourceBytes,
  maxProjectFiles }`) of its `init` message, and again for an instance that
  replaces a trapped one.
* A project path is relative, up to 256 bytes, and its segments take
  letters, digits, spaces and `._+-`.
* A `check` request takes each unit through its front end, as
  `-fsyntax-only` does: nothing is emitted or run, no entry point is needed,
  and the reply carries every unit's diagnostics. `-fsyntax-only` in the
  flags of a run or view request makes it a check; `-E` takes precedence.
* A `debug_start` worker message defaults to the interpreter. Set
  `engine: "wasm"` for WebAssembly and pass any downloaded files as
  `dataFiles`, as for a run. After `ready`, send `begin` with the
  breakpoints and start action. Use `frame_vars` while paused to read
  scalar values and their linear memory addresses in the selected frame.
* The debug command `breakable_lines` answers the lines of each file a
  breakpoint verifies on (`{ ok, lines: { file: [line, ...] } }`), from the
  session's start; a host offers them as breakpoint locations.
* The module imports `host_gfx_submit(ptr, len)` beside `host_write`: a
  frame of `<playground.h>` commands, which a host without a canvas ignores.
  `wasm_run_start(request)` runs as `wasm_run` does, but a run that reaches
  `pg_frame()` or `pg_present()` replies with `suspended: true` and
  `suspend_tag` 1 or 2 and stays in the instance;
  `wasm_run_resume(input)` continues it with the input of the next frame
  (`encodeInputSnapshot` in `site/protocol.js`: the canvas size, the time,
  the keys, mouse and events, the controls' values, and a stop flag), and
  `wasm_run_stop()` ends it. `worker.js` replies to a `run` that suspends
  with `gfx_frame` and `run_suspended` messages, continues on `gfx_tick` and
  ends on `run_stop`. A debug session stops at a frame with the status
  `host_suspended`, its frames arrive as `debug_gfx_frame`, and the command
  `resume_frame` continues it.
* A `run` message to `worker.js` with `engine` set to `auto` or `wasm` runs
  the program as WebAssembly and answers with the same messages; without it
  the interpreter runs the program. With `exportProgram: true`, the worker
  also sends `wasm_program` before execution with the compiled `binary`,
  its `target`, `imports`, and compiler `version`. A host that calls the module itself asks
  for the mode `run-auto` or `run-wasm`; a reply whose `engine` is `wasm`
  carries the program's module, which `ProgramHost` in `site/program.js`
  runs. The module's imports `host_program_size`, `host_program_read` and
  `host_program_write` reach that program's memory;
  `ProgramHost.moduleImports()` supplies them.
* `tokenizeCode(src, lang)` in `site/highlight.js` returns the tokens
  `highlightCode` renders, as `{ kind, start, end }` offsets into `src`, with
  `kind` one of `TOKEN_KINDS`; an editor colors them as semantic tokens.

## Limits

* `site/limits.js` has the limits the page, the module and the MCP server
  share. A compile takes at most 4 MiB of source in 512 files. A link carries
  up to 256 KiB in 32 files. For large examples it omits unchanged files and
  the matching start and end of each edited file. Local saves keep the full
  changed files within the browser's remaining storage quota. A run stops
  after 20 s unless Settings or the MCP server set another limit, from 1 to
  120 s. In the page this limit applies to each frame of a graphics program.
* While the canvas has the focus, Tab, the arrows, Page Up, Page Down, Space
  and F1 to F10 go to the program and not to the browser. Escape goes to the
  program and leaves the canvas, from where Tab goes on as on any page; the
  toolbar says so while the canvas has the focus. A program that uses Escape
  for something else gets the key, and needs a click on the canvas before it
  gets the next one. The browser keeps F11, F12, and its combinations with
  Ctrl, Alt or Cmd, such as Ctrl+W, which closes the tab. Only Space and the arrows go to the program with Ctrl or Alt held.
* A program's static storage is bounded at 64 MiB and a
  line's macro expansion at 2^20 tokens, both refused past the bound, and the
  program's memory at 512 MiB, past which an allocation returns a null
  pointer: the module's memory is the tab's.
* A `<playground.h>` canvas is at most 2048 by 2048 pixels, and a frame at
  most 65,536 commands in 24 MiB. A program holds at most 128 textures in
  64 MiB, 256 meshes in 64 MiB, 64 shaders, 16 render targets and 64
  controls. A resource past its limit is not created (its handle is 0), a
  control past it keeps its default value and is not shown, and a command
  past the frame's limit is dropped, with one warning on stderr. A frame's
  polygon fills may sum their squared vertex counts to 2^22 and its text to
  64 KiB, past which the fill or text is dropped, with one warning; the page
  rasterizes at most 512 new glyphs a frame, and the rest of a string
  appears in the frames after it.
* Hare's standard library is not bundled: a Hare program calls the C library
  through `@symbol` declarations, and an abort or a failed bounds check is
  reported by the library's runtime fallback. Modula-2, C3 and Zig use their
  bundled libraries.
