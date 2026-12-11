# badc for VS Code

A zero-toolchain VS Code extension built directly on badc's WebAssembly
playground infrastructure (`playground/wasm/` and `playground/site/`). It
brings syntax highlighting, one-click Run Now, interactive source-level SSA
debugging, live diagnostics, Compiler Explorer-style Assembly / SSA / `-E`
split views, cross-platform native binary builds with code signing, and
playground interoperability for C, Modula-2, Hare, C3, and Assembly.

## Features

* **Highlighters and language support:** TextMate grammars, language
  configurations (comments, brackets, auto-closing pairs, indentation), and
  snippets for Modula-2 (`.mod`, `.def`, `.m2`, `.mi`), Hare (`.ha`), C3
  (`.c3`, `.c3i`), Assembly (`.s`, `.S`, `.sx`, `.asm`), and badc SSA IR
  (`.ssa`), plus a semantic token provider driven directly by
  `playground/site/highlight.js`'s single-pass O(n) tokenizer (accurately
  handling nested `(* ... *)` and `/* ... */` comments, attributes, registers,
  and statement-start mnemonics).
* **Run Now:** Editor title Play button, `Ctrl+Alt+R` / `Cmd+Alt+R`, inline
  CodeLens (`Run | Debug`) above `main()` and `MODULE` entry points, and a
  dedicated ANSI Pseudoterminal streaming stdout and stderr live from a Node
  `worker_threads` worker. Press `Ctrl+C` or click Stop to terminate a runaway
  program immediately; `--track-pointers` is one click away.
* **Interactive Source-Level Debugger (DAP):** Full VS Code Debug Adapter
  Protocol integration over `VmDebugger` for C, Modula-2, Hare, and C3:
  zero-config `F5` launch, verified/resolved breakpoints, `breakpointLocations`,
  Continue / Step Over / Step Into / Step Out / Pause, call stack frames,
  Parameters / Locals / Globals scopes, lazy pointer / struct / array expansion,
  hover / watch / console expression evaluation (`p->val`, `arr[2]`, `*p`, `&x`),
  live stdout/stderr, and post-mortem inspection on runtime faults (including
  `--track-pointers` use-after-free and bounds violations). Also ships a
  standalone stdio DAP server (`src/dapServer.mjs`).
* **Live Diagnostics & `--explain`:** Passive `check` mode compiles units on
  save (or on type) without executing guest code, populating the Problems panel
  with badc diagnostic codes and names plus Quick Fix actions that open
  `badc --explain <code>`.
* **Live Split Views (Assembly `-S`, SSA IR, Preprocessed `-E`):** Side-by-side
  read-only views that update automatically on edit and target / `-O` changes,
  with bidirectional cursor line highlighting powered by `asm_line_map` and
  `ssa_line_map`.
* **Interactive After-Install Trainer & Walkthrough:** Ships a native VS Code
  Getting Started Walkthrough (`Get Started with badc`) and an interactive
  5-lesson hands-on trainer (`badc: Start Interactive Trainer`) that opens
  isolated scratch lessons for Run Now, SSA debugging + `--track-pointers`,
  live Assembly/SSA inspection, diagnostics + `--explain`, and native builds.
* **Cross-Platform Native Binary Builds, `-I` / `-L` Paths & Signing:** Build
  executables, shared libraries, relocatable objects, freestanding ELF
  binaries, Mach-O bundles, and Windows PE GUI / driver / NT native / UEFI
  binaries for all five targets (`linux-x64`, `linux-aarch64`, `macos-aarch64`,
  `windows-x64`, `windows-arm64`), using either the bundled zero-toolchain WASM
  backend or a local `badc` CLI executable (`badc.native.cliPath`) with
  configured `-I` include paths (`badc.native.includePaths`, also virtually
  mounted for WASM Run/Debug/Diagnostics/Assembly/Build!), `-L` library paths
  (`badc.native.libraryPaths`), `-l` libraries (`badc.native.libraries`),
  interactive configuration commands (`Configure Include Paths (-I)...`,
  `Configure Library Paths (-L)...`, `Configure Linked Libraries (-l)...`),
  optional Mach-O CMS / PE Authenticode signing via `playground/site/sign.js`,
  and a `badc` Task Provider + `$badc` problem matcher.
* **Playground Interoperability:** Scaffold any example from
  `playground/examples/` in any language, copy shareable
  `https://badc.dev/playground/#v1z=...` links via `share.js`, and export or
  import `.badc.json` / `.zip` projects via `transfer.js`.

## Building and Installing

```sh
rustup target add wasm32-unknown-unknown
python3 vscode/build.py --vsix
```

`vscode/build.py` builds `playground/site/badc_playground.wasm` and
`playground/site/examples.js` (if not already built), stages the shared
playground modules into `vscode/runtime/`, validates the manifest and grammars,
and writes an installable `.vsix` archive at `vscode/dist/badc-vscode-<version>.vsix`.

Install into VS Code:

```sh
code --install-extension vscode/dist/badc-vscode-0.5.2.vsix
```

Or open `vscode/` in VS Code and press `F5` to launch an Extension Development
Host directly (with zero `npm install` required).

## Checks

```sh
node vscode/test/run_tests.mjs
```

Runs end-to-end tests covering:
* manifest, TextMate grammar, language config, and snippet validation;
* `tokenizeCode` / `highlightCode` parity and VS Code semantic token encoding
  across C, Modula-2, Hare, C3, and Assembly;
* `BadcWasmClient`: multi-language execution, `check` mode, >32 KiB projects
  via `wasm_set_limits`, `-S` / SSA line maps, `-E`, `--explain`, native
  cross-compilation and Mach-O/PE signing, and infinite-loop cancellation;
* `BadcDapSession` and `dapServer.mjs` over framed DAP JSON-RPC across C,
  Modula-2, Hare, and C3 (breakpoints, `breakpointLocations`, stepping,
  multi-file debugging, lazy pointer/array expansion, `evaluate`, post-mortem
  `--track-pointers` fault inspection, pause & terminate);
* `projectCollector`: directory/singleFile/workspace scoping, dirty editor
  overlays, `#include` discovery, and CodeLens entry-point detection;
* full VS Code extension activation and command tests (Runner, CodeLens,
  Diagnostics + QuickFix `--explain`, Split Assembly/SSA views + bidirectional
  highlighting, Target/`-O` status bar, Task Provider, Share Link & Example
  scaffolding);
* `.vsix` package generation and archive integrity.
