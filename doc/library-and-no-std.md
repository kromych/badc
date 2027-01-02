# Using badc as a library, and `no_std`

```rust
use badc::{Compiler, NativeOptions, Target, Vm, emit_native_with_options, jit_run};

let program = Compiler::new(source).compile()?;
let image = emit_native_with_options(&program, Target::LinuxX64, NativeOptions::new().with_optimize())?;
let status = jit_run(&program, &[String::from("prog")])?;
let status = Vm::new(program).with_pointer_tracking().run()?;
```

`Compiler::new(source).compile()` returns a `Program`;
`Compiler::with_options(source, target, options)` compiles for another target
with `CompileOptions`. From a `Program`:

* `emit_native` and `emit_native_with_options` return the image as bytes;
* `jit_run` and `jit_run_with_options` run it in-process on the host. Its memory
  is unmapped when `main` has returned, unless the program starts a thread, gives
  the system a function to call later, or looks functions up by their names;
* `jit_load` maps it into the process and runs its constructors without
  running `main`; the `JitModule` it returns gives the address of each
  function and object the program defines with external linkage
  (`symbol`, `symbols`) and its machine code (`code`), and dropping it runs
  the program's destructors and the handlers that the program gave to `atexit`,
  on any thread, as `dlclose` does. A program without `main` is compiled
  with `CompileOptions::with_no_entry_point(true)`;
* `Vm::new(program).run()` runs it in the interpreter, and
  `with_pointer_tracking`, `with_trace`, `with_args`,
  `with_sve_vector_bits` (128 bits by default), and `with_memory_limit` (4
  GiB by default; an allocation past it returns a null pointer) configure the
  run;
* `VmDebugger::new(program)` runs it in the interpreter under control:
  breakpoints on statement lines, stepping over, into, and out of calls, a
  step budget per resume, the call stack, and each frame's parameters,
  locals, and globals.

With the `assembler` feature, `assemble` reads a standalone assembly unit
and returns a `Program` for the object writer. For a preprocessed `.S` file,
pass the expanded text with its line markers so diagnostics point back to
the original source.

```rust
use badc::{AssemblerOptions, Target, assemble};

let mut options = AssemblerOptions::new(Target::LinuxX64);
options.source_label = "answer.s".into();
let program = assemble(".text\n.globl answer\nanswer:\nmovl $42, %eax\nret\n", options)?;
```

`CompileOptions::with_static_storage_limit` refuses a definition that takes
the unit's static storage past a byte count, and
`CompileOptions::with_macro_expansion_limit` replaces the 2^24 tokens a
line's macro expansion may hold.

`NativeOptions::new().with_optimize()` runs the SSA optimizer during
`emit_native_with_options` or `jit_run_with_options`, in a build with the
`optimizer` feature; there is no separate optimization step.

A failed `compile` returns `C5Error::Compile`, which holds the diagnostics of
the phase that failed in the order they were reported, ending with the error
that stopped it. `C5Error::diagnostics()` returns them. A successful compile
leaves its warnings in `Program::warnings`. A `Diagnostic` displays as the
driver prints it, and its `code` names a row of the catalog that
`badc --list-diagnostics` prints.

`examples/jit_symbols.rs` calls into a program loaded with the default
features; `examples/emit_image.rs` writes an executable for any target.

## Features

| feature | adds |
|---|---|
| `std` (default) | the lexer, preprocessor, compiler, interpreter and in-process JIT; the `StdHost` adapter for files, environment and standard streams |
| `headers` | the bundled C library and compiler headers; without it an `#include` searches the include path alone |
| `optimizer` | the SSA optimization passes `NativeOptions::optimize` runs; without it a lowering that asks for them fails |
| `target-aarch64`, `target-x86_64` | the backend of an architecture other than the host's, which is always built; without it a lowering for that architecture fails |
| `target-wasm` | the [WebAssembly backend](native-compilation.md#webassembly-and-wasi) for `Target::Wasm32`, `Target::Wasm64`, `Target::Wasm32Wasi`, and `Target::Wasm64Wasi` |
| `inline-asm` | `asm` statements; without it the compiler refuses one |
| `assembler` | Standalone assembly and file-scope `asm` with GNU as directives, sections and macros. Requires `inline-asm`. |
| `native-emit` | `emit_native` and the Mach-O, ELF, PE, and (with `target-wasm`) WebAssembly writers. Requires `std`. A call to a C library function binds through the bundled header that declares it (`headers`), or, with `linker`, by its name |
| `listing` | assembly listings and, with `target-wasm`, WebAssembly text (WAT). Requires `native-emit` |
| `debuginfo` | the DWARF and PDB writers `NativeOptions::debug_info` runs; requires `native-emit`; without it a lowering that asks for them fails |
| `linker` | objects, archives, the native object readers and the linker, and the runtime they compile on demand; requires `native-emit` and `headers` |
| `full` | every feature above; the `badc` binary requires it |
| `codegen_test` | register-allocator limits for tests (`BADC_MAX_GPR`, `BADC_MAX_FPR`), and the SSA after the passes `BADC_DUMP_AFTER` names, for the functions `BADC_DUMP_FN` names, and a check in the program of the marks that the pass `BADC_CHECK_MARKS` names leaves |

The six [language frontends](languages.md) below are opt-in features outside
`default` and `full`. Each lowers sources to `badc::Program`. All but the one for
Rust build under `no_std + alloc`. For example, `full` includes the WebAssembly backend and
linker, and `full zig` also accepts Zig sources.

| feature | adds |
|---|---|
| `modula2` | the [Modula-2 frontend](../src/m2/README.md) (`badc::m2`) for ISO and PIM sources |
| `hare` | the [Hare frontend](../src/hare/README.md) (`badc::hare`) and the `badc --hare` driver |
| `c3` | the [C3 frontend](../src/c3/README.md) (`badc::c3`) and the driver's `.c3` and `.c3i` inputs |
| `zig` | the [Zig frontend](../src/zig/README.md) (`badc::zig`), including comptime evaluation, the bundled `std` subset, and the driver's `.zig` inputs and `--zig-test` runner |
| `fortran` | the [Fortran frontend](../src/fortran/README.md) (`badc::fortran`) for free- and fixed-form sources and `.mod` module interfaces |
| `rust` | the [Rust frontend](../src/rust/README.md) (`badc::rust`), including the bundled `core` and `std`, procedural macros, and the driver's `.rs` inputs; it needs `std` |

## `no_std`

The library builds without `std`:

```sh
cargo build --no-default-features --lib
```

Without `std` there is no `StdHost` and no image writer, and `jit_run`
returns an error. The lexer, preprocessor, compiler, optimizer, and
interpreter run on `alloc`. A caller
supplies its own `Host` implementation and creates the interpreter with
`Vm::with_host(program, host)`.

The command-line compiler needs `std` and `full`; see
[getting started](getting-started.md).
