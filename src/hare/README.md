# Hare Frontend (`badc::hare`)

`badc::hare` is a Hare 0.26.3 frontend that compiles Hare modules directly
through `badc`'s SSA middle end, optimizer, interpreter (`Vm`), host JIT, and
native backends (ELF64, Mach-O, and PE/COFF), without invoking `harec` or QBE.
Together with `badc`'s built-in assembler and linker (`badc --ld`), it forms a
single-binary Hare toolchain capable of compiling, assembling, and linking
multi-module Hare programs and cross-compiling from any host.

`badc::hare` is always compiled into the `badc` library and binary (including
`--no-default-features` / `no_std + alloc` builds, where parsing, type checking,
`.td` emission, SSA lowering, and `Vm` execution work without `std`).

## CLI Usage

The `badc` driver selects the Hare frontend automatically when:

- invoked with `--hare` (`badc --hare ...`),
- invoked via a `harec` (or `harec.exe`) symlink or binary name, or
- given `.ha` input files directly (`badc hello.ha --jit`,
  `badc -c mod.ha -o mod.o`).

### Built-in Multi-Module Driver (`build` / `run` / `test`)

`badc --hare build`, `badc --hare run`, and `badc --hare test` provide a
built-in dependency-resolving driver comparable to `hare build` / `run` /
`test`:

```sh
# Build a multi-module Hare program for Linux x86-64 or AArch64 from any host
badc --hare build -O --target=linux-aarch64 -L /path/to/hare -o app ./cmd/app
badc --hare build -O --target=linux-x64 -L /path/to/hare -o app ./cmd/app

# Build and run a single file or module directory on the host
badc --hare run -O hello.ha -- arg1 arg2

# Build and run @test functions (or pass -o to emit a standalone test binary)
badc --hare test -O -L /path/to/hare ./my/mod
badc --hare test -O --target=linux-aarch64 -L /path/to/hare -o mod_test ./my/mod
```

Driver options (`build` / `run` / `test`):

- `-o <path>`: output executable path (for `test`, emits the test binary
  without running it).
- `-L <dir>`: prepend `<dir>` to the module search path (`HAREPATH`).
- `-T <^|+tag|-tag>`: modify Hare build tags (`^` clears defaults, e.g.
  `-T +debug-libc`).
- `-D <ident=expr>`: override a `def` constant declaration in the root module.
- `-t`, `--target=<t>`: select target (`linux-x64`, `linux-aarch64`,
  `macos-aarch64`, `windows-x64`, `windows-aarch64`).
- `-a <arch>`: select target architecture (`x86_64`, `aarch64`).
- `-O` / `-O0`: enable or disable SSA optimization.
- `-g` / `-g0`: emit or disable DWARF debug info.
- `--verify-ssa`: verify SSA invariants before and after optimization.
- `--strict-const`: reject mutations to `const` bindings and `const` slices.
- `-v`: print resolved modules, build tags, and link steps.

### Single-Module (`harec`-Compatible) Mode

For direct single-module compilation, typedef emission, JIT/VM execution, or
custom build pipelines:

```sh
# Emit a relocatable object and module typedefs (.td)
badc --hare -N foo::bar -a x86_64 -O -c -t bar.td -o bar.o bar/*.ha

# Run a standalone Hare file in the host JIT or SSA interpreter
badc --hare --jit -O hello.ha
badc --hare --interp hello.ha

# Check syntax and types only (also accepts '-' for stdin)
badc --hare -fsyntax-only mod.ha
printf 'export fn main() void = void;\n' | badc --hare -fsyntax-only -

# Emit an assembly listing or inspect lowered SSA
badc --hare -S -O -o - hello.ha
badc --hare --dump-ssa -fsyntax-only hello.ha
```

Single-module options:

- `-N <ns>`: module namespace (e.g. `-N encoding::json`).
- `-t <file.td>`: write exported module typedefs (`.td`) to `<file.td>`.
- `-T`: include `@test` functions in the compiled module.
- `-D <ident=expr>`: override a constant declaration.
- `-m <sym>`: entry symbol name (default: `main`).
- `-M <path>`: module path prefix stripped from abort strings and diagnostics.
- `-c`, `-S`, `-fsyntax-only`, `--jit`, `--interp` / `--vm`: select output or
  execution mode.
- `-a <arch>`, `--target=<t>`, `-o <path>`, `-O`/`-O0`, `-g`/`-g0`,
  `--verify-ssa`, `--dump-ssa`, `--strict-const`.
- Uses `harec`-compatible diagnostic exit codes (`2` lex, `3` parse, `4`
  type-check).

## Rust Library Usage

```rust
use badc::hare::{CheckOptions, compile, compile_source};
use badc::{NativeOptions, OutputKind, Target, Vm, emit_native_with_options, jit_run};

let src = r#"
export fn main() int = {
    let sum = 0;
    for (let i = 1; i <= 10; i += 1) {
        sum += i;
    };
    return sum;
};
"#;

// Compile a single source string for the host target and execute via VM or JIT
let prog = compile_source(src, Target::host()).expect("compile");
assert_eq!(Vm::new(prog.clone()).run().expect("vm"), 55);
assert_eq!(jit_run(&prog, &[]).expect("jit"), 55);

// Multi-subunit module compilation with typedef (.td) output
let mut opts = CheckOptions::new(Target::LinuxAarch64);
opts.ns = vec![String::from("demo")];
opts.read_env_tds = false;
let out = compile(&[("demo.ha", src)], opts).expect("compile");
assert!(out.typedefs.contains("export fn demo::main"));

// Emit a native relocatable object
let nopts = NativeOptions {
    output_kind: OutputKind::Relocatable,
    ..NativeOptions::default()
};
let obj = emit_native_with_options(&out.program, Target::LinuxAarch64, nopts).expect("emit");
assert!(!obj.is_empty());
```

## Architecture and Feature Coverage

- **Frontend (`src/hare/`)**:
  - Complete Hare 0.26.3 lexer, recursive-descent parser with depth guard, and
    multi-error recovery with source-excerpt caret diagnostics.
  - Type system and checker: primitives, nullable/non-nullable pointers, slices,
    bounded/unbounded/contextual/expandable arrays, tuples, structs (`@packed`
    and embedded fields), unions, tagged unions (auto-flattening, subset/superset
    casts, `is`/`as`, `match`), error types (`!T`, `?`, `!`), enums, recursive
    indirect types, compile-time evaluation (CTFE), `static assert`, `@defined`,
    and `-D` overrides.
  - Typedef (`.td`) emitter and cross-module importer with cyclic import checks.
- **Lowering and Runtime (`src/hare/lower/`)**:
  - Lowers HIR directly through `SsaBuilder` into `badc::Program`.
  - Target ABI fidelity across SysV AMD64, AAPCS64, Darwin ARM64, Windows x64,
    and Windows ARM64, including aggregate `vaarg` (HFA, register-pair, and
    by-reference), `@packed` unaligned accesses, and `defer` / labeled `break` /
    `continue` / `yield` unwinding.
  - `@threadlocal` storage split across `.tdata` and `.tbss` with `PT_TLS` and
    local-exec TLS relocations in `badc --ld`.
  - `@init`, `@fini`, and `@test` linker-array sections matching `rt/hare.sc`.
  - DWARF debug information (`-g`) with multi-file source line mapping.

## Notable Codebases

`badc --hare` is validated against upstream Hare's own compiler test suite, the
full Hare 0.26.3 standard library and toolchain, and eleven notable third-party
Hare libraries, applications, and operating-system codebases.

### Upstream Hare Compiler and Standard Library

| Codebase | Scope / Mode | Result | Notes |
|---|---|---:|---|
| [`harec` 0.26.3](https://git.sr.ht/~sircmpwn/harec) test suite | 39 `.ha` tests (runtime + negative `rt::compile`) | **39 / 39 (100%)** | All 39 pass natively on macOS ARM64 (`-O0` & `-O`) and in Linux QEMU (`aarch64` & `x86_64`, `-O0` & `-O`), with 0 negative-diagnostic mismatches |
| [`hare` 0.26.3](https://git.sr.ht/~sircmpwn/hare) stdlib + tools | 123 Linux modules (851 files, 137,901 LOC), `--verify-ssa` | **123 / 123 (100%)** | Clean across all 6 configurations (`x86_64` & `aarch64` at `-O0`, `-O`, and `-O -T`), covering `crypto`, `sys`/`os`/`unix`, `net`/`encoding`/`strconv`, `math`/`time`, `hare::*`, `debug`, `cmd/hare`, and `cmd/haredoc` |
| [`hare` 0.26.3](https://git.sr.ht/~sircmpwn/hare) Linux QEMU `@test` + tools | Self-contained stdlib `@test` suites + 48-mod `cmd/hare` & `cmd/haredoc` | **85 / 85 suites + 2 tools** | Built via `badc --hare` + `badc --ld` and executed under Hare's real `test` + `debug` runner in Linux QEMU (`aarch64` & `x86_64` `-O`); 51 / 51 pure-Hare stdlib suites (446 `@test` functions) also pass natively on macOS ARM64 (`-O0` & `-O`) |

### Real-World Projects, Libraries, and OS Kernels

All Hare 0.26 libraries and applications below are built end-to-end with
`badc --hare build` / `badc --hare test -O --verify-ssa` against the Hare 0.26.3
standard library, and all 13 library `@test` ELF64 binaries are executed on
real Linux kernels (`aarch64` and `x86_64` `-O`) under QEMU.

| Repository | Files | LOC | Build / Parse Result | Linux QEMU Execution | Notes |
|---|---:|---:|---|---|---|
| [`~sircmpwn/hare-json`](https://git.sr.ht/~sircmpwn/hare-json) | 12 | 1,581 | `encoding::json` test built | **PASS** (`aarch64` & `x86_64` `-O`) | Recursive JSON `value`/`object` codec and tests |
| [`~sircmpwn/hare-xml`](https://git.sr.ht/~sircmpwn/hare-xml) | 6 | 1,209 | `format::xml` test built | **PASS** (`aarch64` & `x86_64` `-O`) | Streaming XML parser and test suite |
| [`~sircmpwn/hare-compress`](https://git.sr.ht/~sircmpwn/hare-compress) | 15 | 34,654 | **3 / 3** suites built (`flate`, `gzip`, `zlib`) | **3 / 3 PASS** (`aarch64` & `x86_64`, `-O0` & `-O`) | Deflate, gzip, and zlib decompressors + Huffman tables |
| [`~sircmpwn/hare-ev`](https://git.sr.ht/~sircmpwn/hare-ev) | 40 | 6,391 | **10 / 10** targets built (`ev` test + 9 CLI cmds) | **PASS** (`ev` test on `aarch64` & `x86_64` `-O`) | Async event loop (`epoll`), sockets, timers, signals, and all 9 `cmd/*` binaries (`child`, `dnsclient`, `hget`, `signal`, `tcpclient`, `tcpserv`, `timer`, `udpclient`, `udpserv`) |
| [`~sircmpwn/hare-ssh`](https://git.sr.ht/~sircmpwn/hare-ssh) | 30 | 3,991 | **4 / 5** targets built (`format::ssh`, `net::ssh`, `cmd/ssh`, `cmd/sshkey`) | **2 / 2 PASS** (`aarch64` & `x86_64` `-O`) | Pure-Hare SSH protocol/client; `cmd/ssh-agent` has an upstream pre-0.26 `*void` signal handler signature also rejected by `harec` 0.26.3 |
| [`~sircmpwn/himitsu`](https://git.sr.ht/~sircmpwn/himitsu) | 34 | 5,389 | **8 / 8** targets built (4 suites + 4 binaries) | **4 / 4 PASS** (`aarch64` & `x86_64` `-O`) | Secret store daemon and CLI (`secstore`, `himitsu::query`, `himitsu::prompt`, `crypto::argon2bug`, `himitsud`, `hiq`, `himitsu-store`, `hiprompt-tty`; `hiq -h` verified in QEMU) |
| [`~sircmpwn/hare-wayland`](https://git.sr.ht/~sircmpwn/hare-wayland) | 11 | 2,296 | `wayland::scanner` test + `cmd/scanner` built | **PASS** (`aarch64` & `x86_64` `-O`) | Wayland protocol scanner (`cmd/dumpkb` and `cmd/window` require `wayland::wl` generated from external XML) |
| [`~sircmpwn/hautils`](https://git.sr.ht/~sircmpwn/hautils) | 23 | 2,404 | **17 / 22** POSIX utilities built | Smoke verified (`true`, `basename`, `dirname`, `uname -a`) | Remaining 5 (`cut`, `env`, `ls`, `nl`, `touch`) predate Hare 0.26 `nomem` error return types |
| [`~sebsite/hare-c`](https://git.sr.ht/~sebsite/hare-c) | 46 | 37,778 | **46 / 46 (100%)** parse clean; `c` test built | -- | C frontend written in Hare; CLI tools predate Hare 0.26 `nomem` returns or depend on external `made` |
| [`~sircmpwn/bunnix`](https://git.sr.ht/~sircmpwn/bunnix) | 1,006 | 139,561 | **976 / 1,006 (97.0%)** parse clean | -- | Unix-like OS in Hare; remaining 30 files use pre-0.25 `let @symbol(...)` placement or `nomem` as an identifier |
| [`~sircmpwn/helios`](https://git.sr.ht/~sircmpwn/helios) | 305 | 22,302 | **262 / 305 (85.9%)** parse clean | -- | Microkernel OS in Hare; remaining 43 files use pre-0.25 `@offset(...)` and `let @symbol(...)` syntax removed in Hare 0.25+ |

## Limitations and Notes

- **Language target**: `badc::hare` tracks Hare 0.26.3 (`harec` 0.26.3). Older
  codebases written for Hare 0.24/0.25 that use removed syntax (`@offset`,
  `let @symbol(...)`) or omit `nomem` error handling require upstream updates to
  compile with Hare 0.26.
- **Host/target runtime**: `badc --hare` emits objects, listings, and binaries
  for all five `badc` targets (`linux-x64`, `linux-aarch64`, `macos-aarch64`,
  `windows-x64`, `windows-aarch64`) and executes standalone Hare via `--jit` /
  `--interp`. Upstream Hare's own standard library (`rt`, `sys`, `os`) targets
  POSIX/Linux, so full stdlib programs target Linux (native or cross-compiled).
- **Toolchain self-hosting demo**: see [`demos/hare/README.md`](../../demos/hare/README.md)
  for the C-based `harec` + QBE + `hare` self-hosting smoke test alongside the
  direct `badc --hare` parity check.
