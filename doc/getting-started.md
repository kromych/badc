# Getting started

This page installs badc, builds a first program, and lists the options most
builds need. `badc --help` describes the rest.

## Contents

* [Install](#install)
* [First run](#first-run)
* [Compile for WebAssembly](#compile-for-webassembly)
* [Output modes](#output-modes)
* [Options](#options)
* [Diagnostics](#diagnostics)
* [Debugging](#debugging)
* [C as a script](#c-as-a-script)
* [Headers on disk](#headers-on-disk)

## Install

Each [release](https://github.com/kromych/badc/releases/latest) packages
[one archive per driver](languages.md) for Linux x86-64, Linux ARM64, macOS
ARM64, Windows x64, and Windows ARM64. The archive name gives the driver,
tag, and Rust target triple, for example `badz-v0.7.1-aarch64-apple-darwin.tar.gz`.
Each archive holds the executable, `README.md`, and `LICENSE`; those of `badr` and
`badx` also have `badr_cargo.py`, which [builds Cargo packages](../src/rust/README.md#use).
The all-language driver is called `badx` starting in 0.6.1 and `badc-x` in 0.6.0. The
headers, the C runtime, and the libraries of the other languages are built into the
binary; only Hare's standard library comes from its own tree.

The binaries run on Linux with glibc 2.34 or later (RHEL 9, Debian 12, Ubuntu 22.04),
on macOS 11 or later, and on Windows 10 or later. A release also carries `SHA256SUMS`,
and every archive and binary has a build-provenance attestation that ties it to the
release workflow's run: `gh attestation verify <file> --repo kromych/badc` checks it.

With Rust installed, build from a clone or from crates.io:

```sh
cargo install --path . --features full   # from a clone of this repository
cargo install badc --features full       # from crates.io
cargo install badc --features "full rust"
```

The `badc` binary requires the `full` feature. The default feature set builds
only the library: the compiler, the optimizer, the interpreter, and the JIT,
without the object writers and the linker.
Cargo names the result `badc` for any combination of features.
To build the named release drivers in `out/`, run
`python3 scripts/build_drivers.py`. Pass a list of names to select a subset,
for example `python3 scripts/build_drivers.py badz badm2`.

## First run

`hello.c`, which is in the root of the repository:

```c
#include <stdio.h>
#include <stdlib.h>

int main() {
    int a = 123;

    printf("Hello %d\n", a);
    return 0;
}
```

Compile it in memory and run it:

```sh
badc --jit hello.c
```

```console
Hello 123
```

Or write an optimized executable:

```sh
badc -O hello.c
./hello
```

```console
info: wrote file hello for target macos-aarch64
Hello 123
```

The executable goes next to the source and takes its name: `hello` for the
macOS and Linux targets, `hello.exe` for the Windows targets, and `hello.wasm`
for the WebAssembly targets. `-o <path>`
names another file, and `-q` drops the `info: wrote file` line.

A call to a standard library function that no header declared makes badc
include the header that declares it, so this `hello.c` builds as well:

```c
int main() {
    puts("Hello");
    return 0;
}
```

```console
info: auto-including <stdio.h> for undeclared `puts`
info: wrote file hello for target macos-aarch64
```

`-fno-builtin` turns this off.

## Compile for WebAssembly

To run the same `hello.c` in a WASI Preview 1 runtime, compile it with the
bundled startup code and C library.

```sh
badc --target=wasm32-wasi hello.c -o hello.wasm
```

For a module whose functions a host calls directly, use a freestanding
target and `--no-entry`. For example, save this as `add.zig`.

```zig
export fn add(a: i32, b: i32) i32 {
    return a +% b;
}
```

Use the release's `badz` or `badx` for [Zig](../src/zig/README.md), or use
`target/release/badc` after `cargo build --release --features "full zig"`.

```sh
badx --target=wasm32 --no-entry add.zig -o add.wasm
```

To call the exported function from Node.js, save this as `run.mjs` beside
`add.wasm` and run `node run.mjs`. It prints `42`.

```js
import { readFile } from "node:fs/promises";
const { instance } = await WebAssembly.instantiate(await readFile("add.wasm"));
console.log(instance.exports.add(20, 22));
```

For 64-bit pointers, use `wasm64-wasi` or `wasm64` with an engine that
supports 64-bit memories and tables. See [WebAssembly and WASI](native-compilation.md#webassembly-and-wasi).

## Output modes

| option | result |
|---|---|
| (none) | an executable: Mach-O, ELF, PE32+, or WebAssembly (`.wasm`) |
| `-c` | an object file per source: an ELF64 relocatable object for a native target, a relocatable WebAssembly module for a WebAssembly target |
| `-S` | an assembly listing for a native target or WebAssembly text (WAT) for a WebAssembly target |
| `--shared` | a shared library: `.dylib`, `.so` or `.dll` |
| `--ar -o <lib>.a <inputs>` | an archive of the compiled sources and the objects |
| `-E` | the preprocessed source, on stdout or to `-o` |
| `-fsyntax-only` | nothing; the source is only checked |
| `--jit` | compiles for the host in memory and calls `main` |
| `--interp` | runs the program in badc's SSA interpreter |

Two or more inputs, or any of `-c`, `-l`, and `-L`, go through badc's linker.
An input may be a `.c`, `.i`, `.s`, or `.S` source, a `.o` object, or a `.a`
archive; a PE link also takes a compiled resource file (`.res`) and a
module-definition file (`.def`). [`--interp` and `--jit`](interpreter.md) describes the two modes
that run the program.

## Options

| option | effect |
|---|---|
| `--target=<target>` | `macos-aarch64`, `linux-aarch64`, `linux-x64`, `windows-x64`, `windows-arm64`, `corgos-aarch64`, `corgos-x64`, `uefi-aarch64`, `uefi-x64`, `wasm32`, `wasm32-wasi`, `wasm64`, or `wasm64-wasi`; the default is the host |
| `-O` | run the SSA optimizer and define `__OPTIMIZE__`, not `NDEBUG`; `-O1` to `-O3`, `-Os`, `-Oz`, `-Ofast` and `-Og` mean the same, `-O0` turns it off |
| `-g` | write DWARF debug information |
| `-fsanitize=<checks>` | insert run-time checks for undefined behavior; `undefined` names every check badc implements ([the list](std-conformance.md#command-line-compatibility)) |
| `-fcrash-report` | have the program report a fatal signal, or an exception no handler takes, with its registers and frames |
| `-o <path>` | the output file |
| `-D NAME[=VALUE]`, `-U NAME` | define or undefine a macro |
| `-I <dir>`, `-iquote <dir>`, `-isystem <dir>`, `-include <file>` | header search and forced includes |
| `-L <dir>`, `-l <name>` | library search path and library |
| `-F <dir>`, `-framework <name>` | Search `<dir>/Name.framework/Headers` then `PrivateHeaders` for `#include <Name/Header.h>` after `-I`. The linker uses the same framework roots for `-framework`. |
| `-Wl,-rpath,<dir>` | name `<dir>` to the loader of an ELF or a Mach-O image, which looks there for the libraries |
| `-M`, `-MM`, `-MD`, `-MMD`, `-MF`, `-MT`, `-MQ`, `-MP` | make dependency rules; also `-Wp,-MD,<file>` and `-Wp,-MMD,<file>` |
| `-H`, `--show-includes` | print the path of every included header to stderr |
| `--gnu` | define the GNU C identity macros (`__GNUC__` and the rest); off by default |
| `-fgnuc-version=<v>` | define them claiming version `<v>`; `0` defines none |
| `--msvc` | Windows targets: define the MSVC identity macros (`_MSC_VER` and the rest), `__STDC_NO_ATOMICS__`, and `__STDC_NO_VLA__`, leave `__STDC__` undefined, and default to `-fpermissive`, as cl reports those diagnostics as warnings; off by default |
| `-flax-vector-conversions[=all\|integer\|none]` | let two vector types of one size convert implicitly: any two, or two integer ones; none by default, all under `--msvc` |
| `-ffreestanding` | compile for a freestanding implementation: `__STDC_HOSTED__` is 0 and `-fno-builtin` applies |
| `--freestanding` | link without badc's startup runtime; the program supplies its entry point |
| `--list-symbols` | print the built-in keywords, library calls and constants |
| `-q` | drop the `info: compiling` and `info: wrote file` lines |
| `-v` | print the version and configuration to stderr and go on with the build; `--version` prints them and exits |
| `--track-pointers`, `--trace` | interpreter options; `--interp` only |
| `@<file>` | the arguments `<file>` holds, in place, as GCC and clang read response files: nested files expand, an unreadable one stays an argument; the quoting is GNU's on every host, and `--rsp-quoting=windows` takes `CommandLineToArgvW`'s |

Options may come before or after the inputs. Under `--jit` and `--interp`,
every argument after the source goes to the program, as for `tcc -run`,
except that `--jit` links the object, archive, and shared library files right
after the source:
`badc --jit prog.c -v` passes `-v` to `prog.c`, and a script whose first line
is `#!/usr/bin/env -S badc --interp` receives its own options. `--` ends
badc's arguments: `badc --jit -- prog.c -v` does the same.

An option badc does not implement is an error, not a warning. Some build
settings that other compilers take as options come from `#pragma`s in the
source instead; see [headers and bindings](native-compilation.md#headers-and-bindings).

## Diagnostics

Every warning and error ends with its code and its name:

```sh
badc -Wall -c unit.c
```

```console
unit.c:3: warning: unused variable `x` [B2001] [-Wunused-variable]
    int x;
unit.c:8: error: bad expression: got `;` (in f) [B2020] [syntax]
    return 1 +;
```

`-W<name>`, `-Wno-<name>`, `-Werror=<name>`, and `-Wno-error=<name>` select a
diagnostic by its name or its code. `-Wall`, `-Wextra`, `-Wpedantic`,
`-Werror`, and `-w` select groups and severities. `#pragma GCC diagnostic`,
`#pragma clang diagnostic`, and MSVC's `#pragma warning(...)` apply from their
position in the source. `badc --explain <name>` describes one diagnostic, and
`badc --list-diagnostics` prints the catalog that
[diagnostics](diagnostics.md) also holds.

## Debugging

`-g` writes DWARF 4, which lldb, gdb, and the profilers read:

```sh
badc -g hello.c
lldb ./hello
```

```console
(lldb) b main
Breakpoint 1: where = hello`main + 12 at hello.c:5, address = 0x00000001000005fc
(lldb) run
Process 73937 stopped
* thread #1, queue = 'com.apple.main-thread', stop reason = breakpoint 1.1
    frame #0: 0x00000001000005fc hello`main at hello.c:5
   2    #include <stdlib.h>
   3
   4    int main() {
-> 5        int a = 123;
   6
   7        printf("Hello %d\n", a);
   8        return 0;
(lldb) n
Process 73937 stopped
* thread #1, queue = 'com.apple.main-thread', stop reason = step over
    frame #0: 0x0000000100000604 hello`main at hello.c:7
-> 7        printf("Hello %d\n", a);
(lldb) v
(int) a = 123
```

On macOS a `-g` link writes the DWARF to the image's dSYM bundle beside it
(`hello` gets `hello.dSYM`), in the layout `dsymutil` gives one; lldb and the
stack traces of Zig programs find it by the image's UUID.

On the Windows targets the DWARF sections are in the PE image, and a `-g` link
also writes the program database beside it (`hello.exe` gets `hello.pdb`),
which the image's debug directory names by its absolute path. The PDB holds
the CodeView types, the procedures with their locals relative to the frame or
stack pointer, the line tables, and the global and public symbols of every
unit the image carries DWARF for. `--strip-debug` (`-Wl,-S`) drops both. The
driver's own `-S` writes the assembly listing of the object `-c` would write.

On the WebAssembly targets `-g` writes DWARF 4 in the module's custom
sections, `--strip-debug` drops them, and `-S` writes the module as WAT
([WebAssembly and WASI](native-compilation.md#webassembly-and-wasi)).

Under `-O`, x86-64 code keeps no frame pointer: debuggers unwind through the
call-frame information, on Windows through the unwind codes, and a profiler
that follows frame-pointer chains needs `-fno-omit-frame-pointer`.

When the program is the suspect, `-fsanitize=undefined` reports undefined
behavior where it happens, and `-fcrash-report` prints the registers and the
frames of a crash.

These help when badc itself is the suspect:

* `--dump-ssa` prints each function's SSA IR and the register allocator's
  placement of each value to stderr before lowering.
* `--verify-ssa` checks the SSA form after each pass and stops at the first
  pass that breaks it. A debug build of badc always checks.
* `--backend-threads=N` runs a lowering's per-function work on at most N
  threads of the `--jobs` budget, even for a small unit, and
  `--backend-threads=1` keeps it on one. The output is the same for every N,
  so a difference between two counts is a defect.
* A badc built with the `codegen_test` feature prints each function's SSA
  after every pass whose name contains `BADC_DUMP_AFTER` (`all` for every
  pass), for the functions `BADC_DUMP_FN` names, comma-separated: the first
  pass whose output is wrong. With `BADC_CHECK_MARKS=<pass>`, by the end of
  the name, the program traps where a value does not fit its type although
  the pass leaves it marked as one that does. Either the program overflows,
  or a pass up to there is wrong.

## C as a script

badc skips a `#!` line at the start of a source file. With `badc` on `PATH`
and the file executable (`chmod +x script.c`), the line selects the mode:

| first line | `./script.c` |
|---|---|
| `#!/usr/bin/env -S badc --interp` | runs the program in the interpreter |
| `#!/usr/bin/env -S badc --jit` | runs the program as native code |
| `#!/usr/bin/env badc` | writes the executable `./script` without running it |

Under `--interp` and `--jit`, the arguments after `./script.c` go to the
program. `env -S` splits the rest of the line into arguments. Linux passes
everything after the interpreter path as a single argument (execve(2)), so
`#!/usr/bin/env badc --interp` works on macOS and fails on Linux.

## Headers on disk

The bundled headers, the C runtime source, and the sources of the Rust
library are built into the binary.
`badc --install [<dir>]` writes them under `<dir>`: by default
`$BADC_HOME`, else `~/.badc`.

A build reads the installed copies only when `--badc-home=<dir>` or
`$BADC_HOME` names the tree. An edit to an installed header, to
`lib/runtime.c`, or to a file in `lib/rust` then takes effect without
rebuilding badc. badc reads no
other location on its own, neither `~/.badc` nor the directory of the
executable, so the output depends only on the command line and the
environment. `--badc-home=` with an empty value ignores `$BADC_HOME`.

`badc --dump-headers` prints the embedded headers to stdout.
