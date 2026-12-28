# badc for VS Code

The extension gives VS Code the languages badc compiles, and runs the
playground's WebAssembly build of badc (`playground/site/`) in Node worker
threads: no compiler needs to be installed.

## Languages

| Language | Id | Files |
|---|---|---|
| C | `c` (VS Code's) | `.c`, `.h` |
| Modula-2 | `badc-modula2` | `.mod`, `.def`, `.m2`, `.mi` |
| Hare | `badc-hare` | `.ha` |
| C3 | `badc-c3` | `.c3`, `.c3i` |
| Zig | `badc-zig` | `.zig` |
| Fortran, free form | `badc-fortran` | `.f90`, `.f95`, `.f03`, `.f08` |
| Fortran, fixed form | `badc-fortran-fixed` | `.f`, `.for`, `.f77`, `.ftn` |
| Rust | `rust` (VS Code's) | `.rs` |
| Assembly | `badc-asm` | `.s`, `.S`, `.sx`, `.asm` |
| badc SSA | `badc-ssa` | `.ssa` |

VS Code has the grammars of C and Rust. Each of the others has a TextMate
grammar and a language configuration here (comments, brackets, auto-closing
pairs, and for free-form Fortran the indentation of its block constructs). The upper-case Fortran extensions, which badc
preprocesses, map to the same languages. The fixed-form grammar follows
badc's reading of a line: `C`, `c`, `*`, `!` or `D` in column 1 make a
comment line, columns 1-5 hold the label, a character in column 6 continues
the previous line, and text past column 72 is a comment;
`-ffixed-line-length-N` does not reach the grammar.

Snippets cover C (`#pragma dylib`, `binding`, `entrypoint` and `subsystem`),
Modula-2, Hare, C3, Zig, Fortran, and Rust.

Over the grammars, semantic tokens from the playground's highlighter
(`tokenizeCode` in `site/highlight.js`) color a file as the page does:
comments, keywords, types, functions, macros, strings and their escape
sequences, numbers and operators; a C preprocessor line, an assembler
directive and a Modula-2 pragma as macros, a Hare, C3, or Rust attribute as a
decorator, a Zig builtin as a function. `badc.semanticHighlighting.enable`
(on) turns them off; C and Rust, which other extensions color, get them with
`badc.semanticHighlighting.includeC` and
`badc.semanticHighlighting.includeRust`. Fixed-form Fortran keeps its grammar:
the highlighter reads Fortran as free form.

## Projects

A request sends the active file with the files beside it
(`badc.projectScope`: `directory`, the default; `singleFile`; or
`workspace`, every source in the workspace folder), unsaved editor text in
place of the file's. The files they reference are added: C's `#include` and
`#embed` (also in preprocessed Fortran and assembly), Fortran's `INCLUDE`
line, and Zig's `@import` and `@embedFile` of a path. A directory of
`badc.includePaths` outside the project is sent as `__badc_inc_<k>` with
`-I __badc_inc_<k>`. A `.mod` file that does not start like a Modula-2
module, such as a Fortran compiler's module file, is not sent. A project
holds up to 512 files and 16 MiB; a run names the files the caps left out.

A Rust file is part of a crate, and the request compiles the crate from its
root: the file itself if it is a `main.rs` or `lib.rs`, else the nearest one
in its directory or above whose modules reach the file, else the file. The
request has the files that the root reaches and no other `.rs` file: those of
`mod name;` (`name.rs` or `name/mod.rs`, in the directories of the modules
around it, or where `#[path]` says), and what `include!`, `include_str!`, and
`include_bytes!` name. So a program that is one file beside others compiles
alone, and the file of a module compiles with its crate. There is no Cargo:
a program has `core`, `alloc`, and `std`, and its own files.

## Run

**badc: Run** (Ctrl+Alt+R, Cmd+Alt+R on macOS; the editor title's play
button; the lens above an entry point) runs the project in badc's
interpreter, as `badc --interp` does, and writes its output and exit status
to the *badc Run* terminal. Ctrl+C there, or **badc: Stop Run**, stops it;
`badc.runTimeoutSeconds` (20) stops it too. **badc: Run with Pointer
Tracking** adds `--track-pointers`. Assembly does not run in the
interpreter. Runs have a worker thread of their own, so other requests
do not wait for a program to end.

Entry points: C's `main`, a Modula-2 program module, Hare's `export fn
main`, C3's `fn ... main`, Zig's and Rust's `fn main`, and a Fortran
`PROGRAM`. A Fortran main program without a `PROGRAM` statement runs but has
no lens.

The status bar shows the target (`badc.target`, five: Linux x64 and
AArch64, macOS AArch64, Windows x64 and ARM64) and `-O` or `-O0`
(`badc.optimize`); clicking either changes it for the session. Every
request carries `badc.flags` (`-Wall`). Options that need the host
filesystem are refused, except `-I`, `-iquote` and `-isystem` with a
directory of the project.

## Debug

The `badc` debugger runs the project in badc's interpreter under the
playground's debugger, in a worker thread of its own. F5 needs no
`launch.json`: it debugs the active file's project for the status bar's
target and `-O`, as does **badc: Debug** (the editor's context menu, the
lens above an entry point); **badc: Debug with Pointer Tracking** adds
`--track-pointers`, which stops the program at a heap access out of
bounds or after a free, or a bad `free`, its stack intact. An unsaved buffer is debugged as
it is.

A `launch.json` entry of type `badc` takes `program` (`${file}`), `files`,
`cwd`, `target`, `flags`, `args`, `stopOnEntry`, `trackPointers`,
`projectScope` and `includePaths`; what it leaves out comes from the
settings. Breakpoints go on the lines the debugger can stop on (VS Code
shows them); one on a line without code moves to the next line with
code. Stepping, the stack, parameters, locals and globals with structs,
arrays and pointers expanded on demand, and the program's output in the
Debug Console are as the page has them. Hover and watch expressions are
a name (`x`, a module's `M.x` or `m::x`) followed by members, elements
and `*` and `&`: `p->next->val`, `arr[1]`, `*p`, `&x`. Memory is not
readable through the adapter.

`node vscode/src/dapServer.mjs` serves the same adapter to any DAP client
on stdin and stdout.

## Binaries

The `wasm` build backend runs the compiler in WebAssembly. **Build Binary**
targets Linux, macOS, or Windows. To compile a Zig program to WebAssembly,
run the release CLI in a terminal with
`badx --target=wasm32-wasi main.zig -o main.wasm`.

**badc: Build Binary** (the editor's context menu, the Command Palette)
builds the active file's project for the status bar's target. It asks for
a binary kind the target has -- an executable, a shared library, a
relocatable object, a freestanding Linux executable, a macOS bundle, a
Windows GUI, native or driver image, a UEFI image -- for a signature when
the image is Mach-O or PE, and for the file to write; diagnostics go to
the Problems panel. `badc.build.backend` chooses what builds it:

* `wasm`, the default: the playground's module, which needs no toolchain
  and takes unsaved text. It links the `badc.libraries` (`-l`) the target
  describes -- its C library and, on Windows, the system DLLs -- and
  refuses `badc.libraryPaths`, as it reads no host directory.
* `cli`: a badc executable on the files on disk, the project's unsaved
  files saved first, with `-I` for `badc.includePaths`, `-L` for
  `badc.libraryPaths` and `-l` for `badc.libraries`. `badc.cli.path`
  names it; empty, a project of C and assembly runs `badc` and one with
  another language `badx`, the release's compiler with all front ends.
  A kind is `--shared`, `-c`, `--freestanding`, `-bundle` or
  `--subsystem=<kind>`. The CLI takes a driver's, a native image's, a UEFI
  image's or a freestanding image's entry from `#pragma entrypoint` or
  `--entry=` in `badc.flags`, where the module looks for `DriverEntry`,
  `NtProcessStartup`, `efi_main` or `_start`; its `-c` writes one unit's
  object, where the module merges the project's.

A signature is a new self-signed certificate, or a PEM certificate and
private key (RSA, ECDSA P-256 or P-384): Authenticode SHA-256 for PE,
CMS for Mach-O, as the page signs.

The `badc` task type builds the same way from `binaryKind` and,
optionally, `target`, `backend`, `program`, `output`, `flags`,
`libraries`, `libraryPaths`, `sign` (`none`, `selfSigned`, or `pem` with
`certificate` and `privateKey`) and `commonName`; **Tasks: Run Build
Task** offers one for each kind of the status bar's target. The `$badc`
problem matcher reads `file:line[:column]: severity: message` with an
optional `[Bxxxx]` code and `[name]`, a drive letter included.

## Playground

**badc: New Project from Playground Example** writes one of the page's
examples, in the language picked, to a new folder `<example>-<language>`
and opens it. An example made for one target makes it the status bar's;
flags the page passes that `badc.flags` lacks (`-luser32`,
`--track-pointers`) can be added to the workspace's `badc.flags`.

**badc: Copy Playground Link** puts a link to the active file's project --
its files, target and flags -- on the clipboard, under
`https://badc.dev/playground/`. **badc: Export Playground Project**
writes the project as a `.badc.json` file the page imports, and **badc:
Import Playground Project** writes a `.badc.json`, a project of a backup,
or a `.zip` from the page to a new folder.

The page saves and links 32 files and 256 KiB, and takes file names of letters,
digits and `._+-` that differ apart from case. A project outside those is
refused with the reasons rather than trimmed, and a file already in the
destination stops an import. The page's importer skips a refused or
repeated name in a `.badc.json`; an import names the files it skipped.

## Diagnostics

A check request (as `-fsyntax-only` does: each unit through its front
end, nothing emitted or run) reports the diagnostics of the active file's
project in the Problems panel, each in its file. `badc.diagnostics.mode`
says when: `onSave` (the default) when a file is opened or saved, also
`onType` as the text changes, or `off`. A change of target or `-O`
checks again, and a run's diagnostics are shown too. A diagnostic in a
file outside the project, such as a bundled header, is shown on the
first line of the active file, naming its file and line.

The **Explain** quick fix on a badc diagnostic, and **badc: Explain
Diagnostic** with a code or name, open its catalog entry as
`badc --explain` prints it.

## Views

**badc: Show Assembly** (`-S`), **badc: Show SSA** and **badc: Show
Preprocessed** (`-E`), in the editor's context menu, open the project's
output beside the source as a read-only document, for the status bar's
target and `-O`. A view is compiled again when a file of its project is
edited or saved and when the target or `-O` changes. In an assembly or
SSA view, the lines produced for the cursor's source line are
highlighted, and the cursor on a view's line highlights the source line
it came from, in whichever file of the project it is. The preprocessed
view exists for C, Fortran and assembly, as `-E` does, and has the
source's language; a failed compile shows its diagnostics in the view.

## Walkthrough

**Get Started with badc**, under **Welcome: Open Walkthrough...**, has a
step each for running, debugging, the generated code, diagnostics and
builds, with a button for the step's command; a step is done once that
command has run. `walkthrough/*.md` holds the steps' text.

## Building

    python3 vscode/build.py          # stage vscode/runtime/, check the manifest
    python3 vscode/build.py --vsix   # and write vscode/dist/badc-vscode-<version>.vsix
    code --install-extension vscode/dist/badc-vscode-0.5.3.vsix

`build.py` copies `playground/worker_thread.mjs` and the files of
`playground/site/` the extension loads into `vscode/runtime/`, running
`playground/build.py` first when the module is missing (or with
`--rebuild-wasm`). From the repository the extension loads
`playground/` directly; `vscode/.vscode/launch.json` starts an Extension
Development Host on the `vscode/` directory.

## Tests

    node vscode/test/run_tests.mjs [group...]

Each `test/<group>.test.mjs` is a group; the runner prints each test and
the counts. Groups other than `manifest` and `project` run the playground's
module, so `playground/build.py` must have built it. `test/mock_vscode.mjs`
stands in for the VS Code API.

* `manifest`: the files the manifest names, that every grammar and
  configuration regex compiles, that each extension maps to the language
  the playground's highlighter gives it, the scopes of a sample line in
  each language, that a menu offers a command only in the languages
  that serve its request, and that the walkthrough's steps name the
  extension's commands.
* `project`: the files a request sends, entry points, `-O` handling.
* `package`: the runtime that `build.py` stages for a package, away from the
  repository.
* `run`: requests in order with streamed output, the host's caps, timeouts
  and stops, and the Run command in the mock.
* `semanticTokens`: tokens split at line ends, each language's sample,
  the examples' tokens within their lines, the languages served.
* `views`: line maps; highlighting from source to assembly and back
  across two files; refresh on edit, save and target; the preprocessed
  view's language and the languages that have one.
* `debug`: through the stdio framing: C breakpoints, the stack,
  variables, evaluation and stepping; stepping across files; a use after
  free under `--track-pointers`; Modula-2, C3, Zig, Fortran, Hare, and Rust
  sessions; pausing a loop; program arguments; a compile error; the
  server as a process; and F5, the commands, the lens and the inline
  adapter on an unsaved buffer in the mock.
* `diagnostics`: each file's diagnostics, an unsaved buffer's, a bundled
  header's; on save, on type, off, and on a change of target; Explain;
  Run's diagnostics.
* `build`: the kinds against the page's and the task type's; CLI
  diagnostics in the C, Fortran and Zig forms and with a drive letter;
  on POSIX, a stub CLI's arguments and diagnostics; a PE image built and
  signed; the task's terminal, a failed build, and its refusals.
* `playground`: the page's caps; a share link decoded back; a refused
  project; export and import, with files kept, skipped names and a
  backup's projects; an example's files, target and flags.
