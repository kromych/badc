# Hare Frontend (`badc::hare`)

`badc::hare` is a Hare 0.26.3 frontend that compiles Hare modules directly
through `badc`'s SSA middle end, optimizer, interpreter (`Vm`), host JIT, and
backends for native code (ELF64, Mach-O, and PE/COFF) and
[WebAssembly](../../doc/native-compilation.md#webassembly-and-wasi),
without invoking `harec` or QBE.
Together with `badc`'s built-in assembler and linker (`badc --ld`), it forms a
single-binary Hare toolchain capable of compiling, assembling, and linking
multi-module Hare programs and cross-compiling from any host.

Hare support is behind the `hare` Cargo feature and is **not** included in
`default` or `full`. With it, `badc::hare` works in `--no-default-features` /
`no_std + alloc` builds too, where parsing, type checking, `.td` emission, SSA
lowering, and `Vm` execution work without `std`. Without it, a `.ha` input is an
unrecognized input file and `--hare` an unknown option, as a `.mod` input is
without `modula2`.

```sh
cargo build --features full,hare --bin badc
cargo test --features full,hare --lib hare::
cargo test --features full,hare --test cli_hare_smoke
```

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

# macOS and Windows take the standard library with demos/hare/patches applied
badc --hare build -O --target=windows-x64 -L /path/to/patched/hare -o app.exe ./cmd/app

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
- `-l <name>`: link the named library. With Hare's runtime it links the C
  library and adds the `libc` tag, as `hare build` does; on Linux that link
  is refused, as the runtime's linker script is an `INSERT` script, which a
  link with the C library does not take (TODO(#3018)).

A module's `hare.ini` is read as `hare build` reads it: per build-tag section,
`sources` lists the module's files in place of the directory's, `def NAME =
expr` defines a constant, and `libs` gives `-l` and `-L` flags, which link
the libraries as `-l` does.
- `-N <ns>`: namespace of the root module (default: none).
- `-t`, `--target=<t>`: select target (`linux-x64`, `linux-aarch64`,
  `macos-aarch64`, `windows-x64`, `windows-aarch64`, `wasm32`, `wasm32-wasi`,
  `wasm64`, `wasm64-wasi`).
- `-a <arch>`: select target architecture (`x86_64`, `aarch64`, `wasm32`, `wasm64`).
- `-O` / `-O0`: enable or disable SSA optimization.
- `-g` / `-g0`: emit or disable DWARF debug info.
- `--verify-ssa`: verify SSA invariants before and after optimization.
- `--strict-const`: reject mutations to `const` bindings and `const` slices.
- `-W<name>`, `-Wno-<name>`, `-Werror=<name>`, `-Werror`, `-w`: set the level
  of a cataloged diagnostic, as for C ([`doc/diagnostics.md`](../../doc/diagnostics.md)).
- `-v`: print each module as it is compiled, with its count of `.ha` and `.s`
  files.

### Single-Module (`harec`-Compatible) Mode

For direct single-module compilation, typedef emission, JIT/VM execution, or
custom build pipelines:

```sh
# Emit a relocatable object and module typedefs (.td)
badc --hare -N foo::bar -a x86_64 -O -c -t bar.td -o bar.o bar/*.ha

# Run a standalone Hare file in the host JIT or SSA interpreter
badc --hare --jit -O hello.ha
badc --hare --interp hello.ha

# Compile a standalone module for WASI Preview 1 or a freestanding Wasm object
badc --hare -O --target=wasm32-wasi hello.ha -o hello.wasm
badc --hare -c --target=wasm32 mod.ha -o mod.o

# Check syntax and types only (also accepts '-' for stdin)
badc --hare -fsyntax-only mod.ha
printf 'export fn main() void = void;\n' | badc --hare -fsyntax-only -

# Emit an assembly listing or inspect lowered SSA
badc --hare -S -O -o - hello.ha
badc --hare --dump-ssa -c -o /dev/null hello.ha
```

Single-module options:

- `-N <ns>`: module namespace (e.g. `-N encoding::json`).
- `-t <file.td>`: write exported module typedefs (`.td`) to `<file.td>`.
- `-T`: include `@test` functions in the compiled module.
- `-D <ident=expr>`: override a constant declaration.
- `-m <sym>`: entry symbol name (default: `main`).
- `-M <path>`: module path prefix stripped from abort strings and diagnostics.
- `-c`, `-S`, `--shared`, `-fsyntax-only`, `--jit`, `--interp` / `--vm`: select
  output or execution mode; without one, the module is linked into an
  executable. `--shared` links a shared library with the `export`ed functions.
- `--track-pointers`, `--trace`: with `--interp`, report the use of freed
  memory, and print each executed instruction.
- `-fdiagnostics-color=<always|never|auto>`: color the diagnostics.
- `-l <name>`: link the named library into the executable.
- `-a <arch>`, `--target=<t>`, `-o <path>`, `-O`/`-O0`, `-g`/`-g0`,
  `--verify-ssa`, `--dump-ssa` (under `--jit` and `--interp` too),
  `--strict-const`, and the `-W` options above. `--target` takes badc's
  target names, a triple, or an architecture.
- Uses `harec`-compatible diagnostic exit codes (`2` lex, `3` parse, `4`
  type-check).

## Rust Library Usage

```rust
use badc::hare::{CheckOptions, compile, compile_source};
use badc::{NativeOptions, OutputKind, Target, Vm, emit_native_with_options, jit_run};

// `main` returns `void`; the exit status comes from the C library's `exit`.
let src = r#"
@symbol("exit") fn c_exit(status: int) never;

export fn main() void = {
    let sum = 0;
    for (let i = 1; i <= 10; i += 1) {
        sum += i;
    };
    c_exit(sum);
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
assert!(out.typedefs.contains("fn demo::main() void;"));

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
  - Hare 0.26.3 lexer and recursive-descent parser with a depth guard. The
    parser stops at the first syntax error; the checker goes on past a
    function body that fails and reports each such error. A diagnostic quotes
    its source line with a caret.
  - Type system and checker: primitives, nullable/non-nullable pointers, slices,
    bounded/unbounded/contextual/expandable arrays, tuples, structs (`@packed`
    and embedded fields), unions, tagged unions (auto-flattening, subset/superset
    casts, `is`/`as`, `match`), error types (`!T`, `?`, `!`), enums, recursive
    indirect types, compile-time evaluation (CTFE), `static assert`, `@defined`,
    and `-D` overrides.
  - Typedef (`.td`) emitter and cross-module importer with cyclic import checks.
- **Lowering and Runtime (`src/hare/lower/`)**:
  - Lowers HIR directly through `SsaBuilder` into `badc::Program`.
  - The calling conventions of SysV AMD64, AAPCS64, Darwin ARM64, Windows x64,
    and Windows ARM64, including aggregate `vaarg` (HFA, register-pair, and
    by-reference), `@packed` unaligned accesses, and `defer` / labeled `break` /
    `continue` / `yield` unwinding.
  - `@threadlocal` storage split across `.tdata` and `.tbss` with `PT_TLS` and
    local-exec TLS relocations in `badc --ld`.
  - `@init`, `@fini`, and `@test` linker-array sections matching `rt/hare.sc`.
  - DWARF debug information (`-g`): line tables over the module's files, and
    the globals, parameters, and locals with their types.

## The Hare Toolchain

The results below are from `demos/hare/smoke.py` on Linux x86_64 and aarch64,
macOS arm64, and Windows x64 and arm64, as the gate runs it on each lane.

| What | Result |
|---|---|
| `harec` 0.26.3 (20 C units) and QBE 1.3 (32 C units) built by badc at `-O0` and `-O` | output identical to the host compiler's build over QBE's 76 tests for 4 targets and harec's 39 tests for 2 architectures |
| harec's 39 tests and the `hare` 0.26.3 driver, from harec's output | assembled and linked by badc for `x86_64` and `aarch64` |
| harec's 39 tests for `aarch64-darwin`, compiled by harec and QBE built by badc at `-O0` and at `-O`, with `demos/hare/patches` applied | assembled and linked by badc; 39 pass on macOS arm64 |
| harec's 39 tests, compiled by `badc --hare --verify-ssa -O` | 39 built for each Linux target; 39 pass on each of the five |
| `cmd/hare` (48 modules), compiled by `badc --hare` | built module by module and by `badc --hare build`, for `x86_64` and `aarch64` |
| the standard library modules with `@test` functions, through `badc --hare test` | all 91 pass on Linux, 631 tests on x86_64 and 622 on aarch64; all 89 on macOS arm64, 620 tests, where their test binaries also build for `linux-x64` and `linux-aarch64`; 84 on Windows, 621 tests on x64 and 612 on arm64, with `unix::passwd`, `unix::signal`, `wordexp` and `net::unix` skipped by name |
| a program over TCP and UDP on the loopback interface and a socket pair, through `badc --hare build` | passes on each of the five |

## Limitations and Notes

- **Non-exhaustive `match`**: a `match` with no default case whose cases leave
  a type of the matching expression unselected (specification 6.7.46.8) is
  reported as `match-not-exhaustive` (B3035), a warning, since `harec` does
  not check it; at run time a value of such a type ends in the abort
  `no match case selects the value's type` at the matched expression, where
  `harec` gives the runtime's unreachable-code abort, which the standard
  library's runtime words `execution reached unreachable code (compiler bug)`.
  A switch value that no case matches, such as an enum value converted from
  an integer, ends in `no switch case matches the value`.
  `-Werror=match-not-exhaustive` makes it an error. The 0.26.3 standard
  library and `cmd/` tools leave a type to the abort in 37 matches; build them
  with `-Wno-match-not-exhaustive` to silence those.
- **Tagged-union case types**: a `match` case, `is` test or `as` assertion
  whose type is a tagged union that is not a member of the matching
  expression's type selects the values that type can be assigned from
  (specification 6.7.46.4): those whose type is one of its members, held
  directly or in a member that is itself a tagged union. `harec` 0.26.3
  instead selects through the one member the case type is assignable to: with
  `type fe = (a | b | c)` and a match on `(a | b | fe | str)`, its
  `case (a | b)` takes a `c` held in `fe` (TODO(#3013)) and leaves an `a`
  held directly to no case, which aborts (TODO(#3014)).
- **Type tests against a member's type**: an `is` test, `as` assertion or
  `match` case whose type is not a tagged union selects the member equal to
  it once both are dealiased, and is refused when no member or two members
  are (specification 6.7.36.14, 6.7.46.3); `harec` 0.26.3 selects the member
  the type is assignable to, and accepts `x is f32` with `x: (f64 | str)`.
- **Type hints through branches**: an `if`, `for`, `switch` or `match`
  given a type hint tests every branch for assignability to it, which
  promotes a flexible constant branch to the hint's type, and takes the hint
  as its result type only when every branch is assignable; otherwise its
  result type is the reduction of the branch types (specification 6.7.43.11,
  6.7.44.19, 6.7.45.10, 6.7.46.12). With `r: i32`, `(if (r < 0) 0 else r): u32`
  and `(if (r >= 0) r else 0): u32` both cast an `(i32 | u32)`. `harec`
  0.26.3 takes the hint as the result type of a `switch` or `match` outright
  and refuses a case not assignable to it, takes the one type of all a
  `match`'s cases, `never` included, without the hint, and refuses a `match`
  whose cases yield `null` under a nullable pointer hint inside `is` or `as`
  (TODO(#3295)); it tests the branches of an `if` or `for` only until one is
  not assignable, so it refuses `(if (r >= 0) r else 0): u32` (TODO(#3304));
  its reduction gives a constant beside `never` its default type, so it
  refuses `0u32 + (if (c) 200 else abort())` (TODO(#3322)); and for a cast
  of an `if` or `for` whose branches all end it emits a store QBE refuses
  (TODO(#3323)).
- **Blocks yielding `null`**: a block whose yields are all `null` has the
  type null (specification 6.10); `harec` 0.26.3 refuses it as an ambiguous
  null (TODO(#3305)).
- **`return` of a labeled block**: `return :l { ... }` returns the block's
  value (specification 6.7.51.5); `harec` 0.26.3 parses it as a `return`
  without a value followed by a syntax error (TODO(#3306)).
- **Literals above the maximum of `i64`**: an unsuffixed integer literal
  is a flexible integer up to 18446744073709551615 (specification 6.7.10,
  6.6.10.4), so `-9223372036854775808` is assignable to `i64` (6.7.35.3).
  `harec` 0.26.3 types such a literal as `u64` and refuses the negation as
  an `i64` (TODO(#3302)).
- **`null` and a non-nullable pointer**: `p == null` with `p` of type `*T`
  is refused (`incompatible pointer comparison`), as the null type promotes
  to nullable pointer types only (specification 6.7.41.6, 6.8.8); `harec`
  0.26.3 accepts it (TODO(#3015)).
- **Deleting a subslice of a for-each subject**: `delete(s[i..j])` inside
  `for (let x .. s)` is refused, as using delete on the slice being iterated
  (specification 6.7.44.15); `harec` 0.26.3 refuses `delete(s[i])` there but
  not the slicing form.
- **Shift amounts**: a shift takes its amount modulo the width it is done
  at, 32 bits for values up to 32 bits and 64 otherwise, both in constant
  evaluation and at run time, the implementation-defined result of an amount
  at or past the type's width (specification 6.7.39.3, 6.7.39.4); a negative
  amount of a signed type shifts the other way (6.7.39.2). `harec` 0.26.3
  folds a constant shift past the width to 0 while its run time takes the
  amount modulo the width, does not reverse a negative amount, and stops on a
  constant shift by a signed amount.
- **Shift result types**: the operands of a shift promote as those of
  arithmetic do (specification 6.8), as `harec` 0.26.3 types them and the
  standard library relies on: `(x: u8) << (n: u32)` is a `u32`, a flexible
  first operand takes the amount's type, and operands of different signedness
  are refused. The specification gives a shift its first operand's type
  (6.7.39.1), under which the standard library's byte assembly
  `buf[0] << 24u32` yields 0.
- **Operands read when evaluated**: an aggregate call argument and a `str`
  operand of `==` or `!=` hold the value they had when evaluated, before a
  later operand runs (specification 6.7.23.6, 6.7.41.11, 5.4.7.2): with
  `bump` setting `s` to `"xyz"`, `s == bump(&s)` compares `"abc"`. `harec`
  0.26.3 reads such an operand at the call or comparison, after the later
  operands, unless the argument converts to the parameter's type.
- **Float-to-integer conversions**: a float outside the integer type's
  range converts by truncation saturated to the 64-bit signed or unsigned
  range, a NaN giving 0, and the result wraps to the type's width, in
  constant evaluation and at run time alike, badc's implementation-defined
  result (specification 6.7.36.11): `1.0e300: i32` is -1, `-1.0: u8` is 0.
  `harec` 0.26.3 gives the target instruction's result, which on aarch64
  saturates a conversion to `i32` to 32 bits: `1.0e300: i32` is 0x7fffffff.
- **Casts of flexible constants**: a flexible integer cast to a float or
  `rune`, and a flexible float cast to an integer, convert from the value's
  default type, as `harec` 0.26.3 does and the standard library relies on.
  The specification's text admits a cast of a flexible value only if its
  promotion succeeds (6.7.36.7), which takes a flexible integer to integer
  types only and a flexible float to float types only (6.11.7, 6.11.9).
- **Enums and their storage**: an enum type is an alias of its storage type
  (specification 6.12.6.1), so an enum value is assignable to what its
  storage type is assignable to (the alias rows of the table in 6.7.47): a
  `rune` enum to `rune` and not to `u32`. `harec` 0.26.3 counts every enum
  as an integer, so it accepts a `rune` enum as `u32` and refuses it as
  `rune`. A value of the storage type that is not a constant is not
  assignable to the enum, as in `harec`, although the table's alias row
  admits it.
- **Language target**: `badc::hare` tracks Hare 0.26.3 (`harec` 0.26.3). Older
  codebases written for Hare 0.24/0.25 that use removed syntax (`@offset`,
  `let @symbol(...)`) or omit `nomem` error handling require upstream updates to
  compile with Hare 0.26.
- **Host/target runtime**: `badc --hare` emits objects, listings, and binaries
  for the five native targets and WebAssembly and executes standalone Hare via `--jit` /
  `--interp`. Upstream Hare's standard library targets Linux and the BSDs;
  with `demos/hare/patches` applied it targets macOS and Windows as well, on
  the C library there (`demos/hare/README.md`).
- **Without Hare's runtime**: a single module run under `--interp` or `--jit`,
  or built as an executable, links the library's fallback for the runtime
  functions the lowering calls and the module does not define
  (`hare::RUNTIME_ENTRY_POINTS`: `hare::runtime_fallback_source`,
  `CheckOptions::runtime_fallback`), through the C library: the aborts write
  the runtime's `Abort: path:line:col: message` line and call `abort`, the
  copies and fills call `memcpy` / `memmove` / `memset`, an allocation calls
  `malloc` / `free`, and a slice grows with `realloc`; an executable links the
  target's C library through badc's C driver, as `badc --hare build` links a
  program without `rt`.
- **Toolchain self-hosting demo**: see [`demos/hare/README.md`](../../demos/hare/README.md)
  for the C-based `harec` + QBE + `hare` self-hosting smoke test alongside the
  `badc --hare` builds it makes.
