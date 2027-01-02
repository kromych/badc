# Zig frontend (`badc::zig`)

The Zig frontend lowers Zig 0.17.1 onto `badc`'s SSA IR (`Program` and
`FunctionSsa`), so a Zig program takes the path a C program takes: the SSA
optimizer (`-O --verify-ssa`), the interpreter (`--interp`), the JIT (`--jit`),
DWARF (`-g`), archives (`--ar`), and shared libraries (`--shared`). It emits
native code for `macos-aarch64`, `linux-x64`, `linux-aarch64`, `windows-x64`,
and `windows-arm64`, for [CorgOS and UEFI](../../doc/native-compilation.md#targets),
and [WebAssembly](#webassembly) for 32- and 64-bit targets, with no C
intermediate.

It is the opt-in `zig` Cargo feature, part of neither `default` nor `full`
(`cargo build --release --features "full zig"`). The library builds under
`--no-default-features --features zig` (`no_std + alloc`).

## Architecture

1. **Lexer (`token.rs`, `lexer.rs`)**: multiline string literals (`\\...`),
   `@"..."` identifiers, `@builtin` tokens, integer and float literals with `_`
   separators in binary, octal, decimal and hexadecimal, and the wrapping
   (`+%`, `-%`, `*%`) and saturating (`+|`, `-|`, `*|`, `<<|`) operators.
2. **Parser (`ast.rs`, `parser.rs`)**: file-level structs; `struct`, `packed
   struct`, `extern struct`, `enum`, `union(enum)` and `union(Tag)`
   containers; pointers and slices with sentinel, `align`, `const`,
   `volatile` and `allowzero`; optionals, error sets and error unions;
   labeled blocks, loops and switches with captures; `inline for` and
   `inline while`; `comptime` blocks, variables and parameters; `defer` and
   `errdefer`; destructuring assignment; anonymous struct and tuple literals;
   and `test` declarations. A container that names a
   member twice is an error. `locals.rs` makes AstGen's checks on names,
   locals and labels in every declaration of a file analysis reaches: a name
   that names no local, declaration or primitive, a local, parameter or
   capture neither used nor discarded, a
   discard of one that is used, a `var` never evaluated by reference, a name
   that shadows a local or a declaration, an unused or redefined label, a
   discarded switch or error capture, a jump out of a deferred expression,
   and code after an expression that yields no value.
3. **Semantic analysis and comptime evaluation (`types.rs`, `hir.rs`,
   `sema/`)**: lazy declaration resolution, container layout including
   packed fields and explicitly tagged unions, with a layout that needs
   itself reported as a dependency loop and field defaults evaluated once
   the layout is final, a mutable comptime heap, whose variables take known
   values only and no store that depends on the run time,
   generic containers and functions instantiated per argument set, result
   locations, peer type resolution, the reflection builtins (`@typeInfo`,
   `@Struct`, `@Enum`, `@Union`, `@Tuple`, `@Int`, `@Pointer`, `@Fn`,
   `@FieldType`, `@field`, `@hasDecl`, `@hasField`, `@fieldParentPtr`),
   unrolling of `inline for` and `inline while`, the body of an inline call
   analyzed in the caller, `comptime` branch elimination, and `defer` and
   `errdefer` on every exit. As in Zig
   0.17.1, an assignment stores the parts of a `.{ ... }` one after another,
   and a `T{ ... }` once it is complete: `a, b = .{ b, a }` and
   `x = .{ .a = x.b, .b = x.a }` give both parts the old `b`, and
   `x = T{ .a = x.b, .b = x.a }` swaps them. badc 0.6.1 swapped with the
   first form, and with the second at comptime, but not with the third at
   run time.
4. **Lowering (`irgen/`)**: HIR onto `Program` through `SsaBuilder`, with the
   target's C calling convention for `export` and `extern` functions
   (`abi.rs`), the other x86-64 one (`x86_64_win` on Linux, `x86_64_sysv`
   on Windows), and `naked` functions with no frame. Other calling
   conventions are rejected. C variadic calls and definitions use the
   target's `VaList` with `@cVaStart`, `@cVaArg`, `@cVaCopy`, and `@cVaEnd`.
   An address holds the alignment that its place has (`addr.rs`), which each
   access through it states: `-mstrict-align` and `p: *align(1) u32` give
   loads and stores of single bytes. Integer arithmetic past 64 bits
   (`wide_int.rs`), `@Vector` operations (`@splat`, `@shuffle`, `@select`,
   `@reduce`, lane arithmetic),
   saturating and `*WithOverflow` arithmetic, packed field access, optionals
   and error unions, inline `asm`, the `--zig-test` runner, and DWARF line
   and variable information: a unit of `DW_LANG_Zig`, each function under
   its declaration's name, and a call's row at its `(`, as in Zig. Debug
   and ReleaseSafe make Zig's run-time safety checks, a bare union's tag
   and a slice's sentinel among them, and store `undefined` as 0xaa bytes.
5. **Bundled modules (`stdlib.rs`, `std/`, `compiler_rt/`)**: `builtin`, generated for the target,
   the build mode and whether tests are built, and a `std` written in Zig,
   laid out as Zig's own: `std/std.zig` lists its namespaces, each of which
   has a file. The analysis parses such a file when the program first needs
   it, so that a program pays only for what it uses. The program begins in
   `std.start`, which calls the root's `main` without an argument, with a
   `std.process.Init`, or with its `Minimal` part.

## CLI usage

A `.zig` input, or an input after `-x zig`, is the root source of a Zig
build; the build reaches its other sources through `@import`:

```sh
badc hello.zig -o hello && ./hello
badc -O --verify-ssa app.zig helper.c -o app
badc --zig-test -O --verify-ssa lib.zig -o runner && ./runner
badc --zig-test --zig-test-filter=parse lib.zig -o runner && ./runner
badc --jit hello.zig
badc --interp hello.zig
badc -g -c module.zig -o module.o
badc --ar module.zig -o libmodule.a
badc --shared module.zig -o libmodule.so
badc -fsyntax-only module.zig
```

A second `.zig` input is an error, except under `-c` without `-o`, which
builds each one on its own. `-c -o` does not take C inputs beside Zig ones.

- `--zig-test` builds a runner for the reachable `test` declarations.
  Semantic analysis reports errors across the suite without the usual
  32-error limit. `--zig-test-filter=<text>` selects named tests containing
  the text and keeps unnamed tests. The [upstream behavior suite](../../demos/zig/README.md#zigs-behavior-suite)
  runs directly under `--zig-test` with Zig 0.17.1's standard library
  and test runner.
- `--zig-test-runner=<path>`: the root module of a `--zig-test` build, which
  runs the tests through `builtin.test_functions`; with `--zig-std`, Zig's
  `compiler/test_runner.zig` is the default.
- `--zig-module=<name>=<path>`: the module `<name>` rooted at `<path>`.
- `--zig-dep=<name>=<path>`: `@import("<name>")` in the files of the module
  the last `--zig-module` names, or of the root module before any, is the
  module rooted at `<path>`; a `.h` path is the C header's translation, made
  under the C options. It imports the modules `c_builtins` and `helpers`
  when its module depends on both, as a build's translation step writes it,
  else `std.zig.c_translation`.
- `--zig-translate-c`: print each C input's declarations and macros as the
  Zig module `zig translate-c` writes.
- `--zig-std=<dir>`: `@import("std")` is `<dir>/std.zig`, or `<dir>` when it
  is a file, instead of the bundled `std`. It expects Zig 0.17.1's `std`,
  whose declarations the generated `builtin` module names.
- `--zig-no-stdlib`: leave the bundled `std` out.
- `--zig-mode=debug|release-safe|release-fast|release-small`: the mode, which
  `@import("builtin").mode` reports as `.debug`, `.safe`, `.fast`, or `.small`;
  `debug` by default, `release-fast` with `-O`. A release mode implies `-O`
  unless an `-O` option names the level.

`@embedFile` takes the root file of the module's dependency of that name, of
any type, or a file relative to the source that embeds it. A dependency is
read as Zig only where a file imports it.

## WebAssembly

Use `badz` or `badx` from a release, or `target/release/badc` from the build above.
For a command with a `pub fn main`, or a runner for Zig tests, choose
`wasm32-wasi` or `wasm64-wasi`. Run the resulting module in a WASI Preview 1
runtime.

```sh
badx -O --target=wasm32-wasi hello.zig -o hello.wasm
badx --zig-test --target=wasm32-wasi lib.zig -o tests.wasm
```

For a [freestanding module](../../doc/getting-started.md#compile-for-webassembly),
use `wasm32` or `wasm64` with `--no-entry`. The host calls functions declared
with `export fn`. A declaration such as `extern "env" fn log(n: i32) void;`
imports `log` from the host's `env` module when called.

In `@import("builtin")`, `cpu.arch` is `.wasm32` or `.wasm64`, and `os.tag`
is `.freestanding` or `.wasi`. See [WebAssembly and WASI](../../doc/native-compilation.md#webassembly-and-wasi)
for the linker options and runtime requirements.

## Limitations

- A 16-byte `@atomicLoad` uses compare-exchange and requires writable
  storage at run time. A load from a known constant folds at compile time.
- Required tail calls do not support variadic functions.
- `f80` and `f128` objects hold their storage formats, and `c_longdouble`
  is the target's C `long double`. Run-time arithmetic, comparisons,
  conversions and the rounding builtins round once to the type's format,
  x87 extended or binary128, through compiler-rt's routines, which the
  runtime supplies where the platform does not. Comptime arithmetic
  rounds once to the operation's type, `comptime_float` being binary128.
  `@sin`, `@cos`, `@tan`, `@exp`, `@exp2`, `@log`, `@log2` and `@log10`
  run Zig 0.17.1 compiler-rt's routines of the operand's format, bundled
  as one `compiler_rt.zig` module from [`compiler_rt/`](./compiler_rt/), at run time and at comptime.
- Of two equal floats, `@min`, `@max`, and `@reduce(.Min)` and `.Max`
  return the first, so of -0.0 and +0.0 the first one, at comptime and at
  run time. Zig leaves the choice unspecified.
- A weak `@extern` symbol's address is null when no definition is linked,
  so `if`, `orelse`, `.?`, and `== null` test it at run time and comptime
  does not decide them. A Mach-O link rejects such a symbol unless a
  dynamic library defines it. Zig 0.17.1 folds the test to non-null, and a
  program that calls through an absent weak symbol faults.
- Two `@extern` of one symbol give pointers that compare equal at
  comptime, as their addresses are. Zig 0.17.1 compares them unequal.
- `@export`'s `.section` places a function as `linksection` does. Zig
  0.17.1 drops it for a function.
- Comptime calls nest as deep as the compile thread's stack holds: 12483
  levels in a release build of the driver, which reserves 1 GiB, and
  1000 where a library caller's stack is not known.
- At comptime an undefined value reads as zero, where Zig 0.17.1 reports
  its use.
- The bundled `std` is a subset of Zig's: what it lacks is a compile error.
  `std.fmt` and `std.Io.Writer` print as Zig's do. `std.math` calls the C
  library, so its results follow the platform's libm.
- `std.mem.sortUnstable` and the `pdq` and `heap` of `std.sort` can leave equal
  elements in another order than Zig's. The stable sorts do not check `lessThan`
  in Debug, where Zig stops at one that gives `a < b` and `b < a`.
- `--interp` runs programs with the bundled `std`. A program that Zig's own
  `std` starts (`--zig-std`) calls system functions that the interpreter
  does not have.
- The VM debugger names a function by its link name
  (`__zig_f<N>_<name>` for a function that is neither `export` nor
  `extern`).
