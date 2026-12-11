# badc playground

badc compiled to WebAssembly (`wasm32-unknown-unknown`) and a static page that
drives it: C, Modula-2, Hare, C3 and Zig sources are compiled, run and
linked, and assembly sources assembled and linked, in the browser, with no server beyond
the one that serves the files. The
site is published at <https://badc.dev/playground/>.

## What it does

* **Editor:** a project of several files (`#include "local.h"` and `#embed`
  resolve among them), up to 256 KiB of source across all tabs, kept in `localStorage`;
  projects export and import as `.badc.json` or `.zip`, and a share link
  carries a project in the URL's fragment.
* **Languages:** a file's extension picks its compiler: C (`.c`), assembly
  (`.s`, `.S`, `.asm`), and badc's frontends for Modula-2 (`.mod`, `.def`,
  `.m2`, `.mi`), Hare (`.ha`), C3 (`.c3`, `.c3i`) and Zig (`.zig`). A language's files
  compile together into one program, which links with the C units.
* **Run:** the program runs in badc's interpreter in a Web Worker, with
  `--track-pointers` and `--trace` available and stdout and stderr streamed
  as it runs.
* **Debug:** an interactive source-level debugger over the SSA interpreter
  with breakpoints -- set from the gutter, with F9, or with the
  *Breakpoint* button for the cursor's line -- Continue / Step Over / Step
  Into / Step Out / Pause, selectable call stack frames, and typed inspection
  of parameters, locals, globals, structs, bitfields, arrays, strings, and
  pointers (including post-mortem inspection on runtime faults). The
  program compiles first and runs with the breakpoints set when it starts;
  stops, faults and breakpoint changes are announced to screen readers.
* **Assembly, SSA, `-E`:** the x86-64 or AArch64 listing of the object, with
  each instruction tied to its source line; the SSA after register
  allocation; the preprocessed text.
* **Binary:** an executable, shared library or object for any of the five
  targets -- including a freestanding ELF executable, a Mach-O bundle, and
  the PE subsystems (GUI, driver, native, UEFI) -- signed in the browser
  where the format takes a signature (ad hoc or CMS for Mach-O, Authenticode
  for PE), and downloaded.
* **Options:** the platform, output, binary kind and `-O` are menus; a
  command-line field takes badc's options and stays in step with them,
  including the frontends' `--m2-dialect=iso|pim|gm2-iso|gm2-pim`,
  `--m2-no-checks`, `--c3-no-checks`, `--zig-test`, `--zig-no-stdlib` and
  `--zig-mode=debug|release-safe|release-fast|release-small`.
* **Settings:** the color scheme -- dark, light, eleven named schemes and
  two high-contrast ones (WCAG AAA contrast), with *System* following the
  device's appearance and its increased-contrast preference -- the
  interface scale, the editor's font and size, and the time limit after
  which the worker is stopped, kept in `localStorage`. The page follows
  forced colors, and on a narrow screen the panes stack and the page
  scrolls. `node playground/check_themes.mjs` checks that each scheme sets
  every color and meets the contrast floors.

* **AI Assistant (opt-in):** click **AI** to connect directly from the browser
  to local OpenAI-compatible servers (Ollama, LM Studio, llama.cpp) or your own
  account/API key (OpenRouter OAuth PKCE or key, OpenAI, Anthropic, Gemini).
  Keys remain in RAM (or opt-in tab-scoped `sessionStorage`), never in share
  links; with tools enabled, the assistant edits files, runs `badc`, and offers
  one-click **Undo AI Edits**.
* **MCP Server (for external AI coding agents):** `playground/mcp_server.mjs`
  exposes the WebAssembly compiler, multi-file workspace, hierarchical examples,
  interactive SSA debugger, native binary builder, and `#v1z=` share links over
  the Model Context Protocol (`stdio` or Streamable HTTP `/mcp`), with optional
  live bidirectional browser sync.

## MCP Server

External AI agents (Antigravity, Claude Code, Claude Desktop, Cursor, Codex,
VS Code) can drive the playground directly with zero npm dependencies (Node 22+):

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

Pass `--serve 8099` to also serve the live playground UI at
<http://127.0.0.1:8099/> with real-time bidirectional browser sync (plus
Streamable HTTP MCP at `http://127.0.0.1:8099/mcp`), or `--http 8099` for
HTTP-only mode.

Tools exposed (31):
- **Projects:** `playground_list_projects`, `playground_create_project`, `playground_switch_project`, `playground_rename_project`, `playground_delete_project`, `playground_export_project` (`.json`/backup/`.zip`), `playground_import_project`
- **File tabs, starters & examples:** `playground_get_state`, `playground_list_examples`, `playground_load_example`, `playground_load_starter` (C, Asm, Zig, C3, Hare, Modula-2, drivers, UEFI, freestanding), `playground_read_file`, `playground_edit_file` (surgical search-and-replace), `playground_write_file`, `playground_rename_file`, `playground_delete_file`
- **CLI, target probing & diagnostics:** `playground_set_config`, `playground_update_cli` (add/remove/replace flags, guest `argv` after `--`, toggle CLI bar, WASM validation), `playground_cli_help` (searchable full `badc` CLI reference + flag validator), `playground_explain_diagnostic` (`--explain <B-code|name>`), `playground_probe_target` (live `-E` predefined ABI/ISA macros + bundled header availability checks)
- **Code signing & binary forensics:** `playground_configure_signing` (Mach-O CMS & PE32+ Authenticode self-signed RSA-2048 generation or existing RSA/ECDSA PEM import; keys stay in RAM), `playground_inspect_binary` (pure-JS ELF64, Mach-O 64-bit, and PE32+ structural inspector: sections, imports/exports, Windows `.pdata` SEH `RUNTIME_FUNCTION` + `EHANDLER`/`UHANDLER` counts, Authenticode & Mach-O CMS signature verification)
- **Compile, run, debug, UI & share:** `playground_compile_or_run` (auto-signs built binaries; emits `asm_line_map`/`ssa_line_map` and optional `annotate_lines` `; @ file:line` comments), `playground_quick_run`, `playground_debug_start` (supports `{ file, line }` and `{ function }` breakpoints synced to live browsers), `playground_debug_step` (`continue`/`step_over`/`step_into`/`step_out`/`set_breakpoints`/`frame_vars`/`expand`/`stop`), `playground_debug_get_state`, `playground_set_ui` (live browser theme, scale, font size, AI drawer toggle), `playground_share_url`, `playground_load_share_url`

Resources (8 + 1 template): `playground://state`, `playground://projects`, `playground://cli`, `playground://signing`, `playground://examples`, `playground://capabilities`, `playground://headers`, `playground://benchmarks`, and `playground://file/{name}`. Prompts (5): `debug_current_project`, `port_to_target`, `explain_generated_asm`, `build_signed_binary`, `run_benchmark_task`.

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

`build.py` builds `wasm/` against the badc in this tree with fat LTO, at
`opt-level = "s"`, with an 8 MiB stack (`wasm/.cargo/config.toml`), and runs
`wasm-opt -Oz` when binaryen is installed (`--no-opt` skips it).

## Layout

* `wasm/` -- the crate the page calls: request parsing (`flags.rs`), the
  compile, link and run paths (`lib.rs`, `link.rs`), the interactive debugger
  session (`debug.rs`), and the JSON replies (`json.rs`).
* `site/` -- the page (`index.html`, `style.css`), the UI (`app.js`,
  `debugger_ui.js`), the module worker that hosts the module (`worker.js`),
  the requests it sends the module (`protocol.js`), the highlighter, the
  project store, share links, import and export, the starter programs, and
  the Mach-O and PE signers.
* `examples/` -- one directory per example: `example.json` (its name, optional
  `group` path such as `["Windows", "Drivers"]`, mode, `flags`, and
  `flagsByLang`, the flags of a language's version in place of `flags`) and a
  directory per language it comes in (`c`, `modula2`, `hare`, `c3`, `zig`,
  `asm`). `build.py` bundles them into `site/examples.js`.

The pages workflow builds the module, runs the checks, and publishes `site/`
at `/playground/`.

## Checks

* `node playground/check_examples.mjs` -- every example in every language.
* `node playground/check_themes.mjs` -- the color schemes and their contrast.
* `node playground/check_debugger.mjs` -- debug sessions through the module's
  exports and through `worker.js` in a worker thread.
* `node playground/check_ui.mjs [--shots DIR]` -- the debugger's page in a
  headless Chromium-based browser (`$CHROME`, or one installed in the usual
  place): keyboard operation and focus, the live region, the stop fallback,
  the editor lock, touch target sizes, forced colors, the 150% scale, the
  hierarchical example picker, and the AI coding assistant.
  Needs Node 22 or later.
* `node playground/check_mcp.mjs` -- the MCP server over `stdio`, Streamable
  HTTP (`/mcp`), timeout-killed infinite-loop worker recovery, interactive SSA
  debugging, PE32+ driver build, share URL round-trip, and live bidirectional
  browser sync in headless Chromium.

## Limits

* A request holds at most 256 KiB of source across all tabs, and the default
  execution time limit is 20 s (configurable 1..120 s in Settings and via MCP
  `playground_set_ui` / `timeout_ms`). A program's static storage is
  bounded at 64 MiB and a line's macro expansion at 2^20 tokens, both refused
  past the bound, and the interpreter's memory at 512 MiB, past which an
  allocation returns a null pointer: the module's memory is the tab's.
* Hare's standard library is not bundled: a Hare program calls the C library
  through `@symbol` declarations, and an abort or a failed bounds check is
  reported by the library's runtime fallback. Modula-2, C3 and Zig use their
  bundled libraries.
