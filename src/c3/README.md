# C3 frontend (`badc::c3`)

The C3 frontend lowers C3 sources onto `badc`'s SSA IR (`Program` and
`FunctionSsa`) with no C intermediate. A C3 program can run under the
interpreter (`--interp`) or host JIT (`--jit`). The SSA optimizer
(`-O --verify-ssa`) works for the five native targets (`macos-aarch64`,
`linux-x64`, `linux-aarch64`, `windows-x64`, `windows-arm64`) and for
[WebAssembly](../../doc/native-compilation.md#webassembly-and-wasi),
freestanding or with WASI Preview 1.

It is the opt-in `c3` Cargo feature, part of neither `default` nor `full`
(`cargo build --release --features "full c3"`). The library builds under
`--no-default-features --features c3` (`no_std + alloc`).

## Architecture

1. **Lexer (`token.rs`, `lexer.rs`)**: C3 lexical identifier classes (`ident`,
   `TypeIdent`, `CONST_IDENT`, `$ct`, `@macro`, `#expr`, `$$builtin`), nested
   block comments, `<* ... *>` doc comments, integer/float literals with `_`
   separators and width suffixes, raw strings, and `x"..."` / `b64"..."` byte
   literals.
2. **Parser (`ast.rs`, `parser/`)**: Multi-section `module` files, generic
   modules (`module foo{Type};`), `import`, functions, methods
   (`fn Ret Type.method(&self, ...)`), `macro` (including `@body(...)` trailing
   blocks and `$Type`/`$val`/`#expr`/`&ref` parameters), `struct` / `union`
   (including `inline` sub-structs, anonymous members, and interface lists),
   `enum` (backing types and scalar/aggregate associated values), `bitstruct`,
   `faultdef`, `alias`, distinct `typedef`, `interface` (with `@optional`
   methods), `const`, `tlocal`, attributes (`@cname`, `@export`,
   `@packed`, `@align`, `@init`, `@finalizer`, `@noreturn`, `@noinit`,
   `@private`, `@local`, `@test`, `@operator`/`@operator_s`/`@operator_r`,
   `@link`, whose libraries an emitted declaration requests as `-l` does),
   control flow (`if`/`while`/`do`/`for`/`foreach`/`foreach_r`/`switch` with
   ranges and `nextcase`, labeled `break`/`continue`), `defer` / `defer try` /
   `defer catch`, optional/fault operators (`T?`, `FAULT?`, `!`, `!!`, `??`,
   `try`, `catch`, `if (try x = opt)`, `if (catch err = opt)`), slicing
   (`a[lo..hi]`, `a[lo:len]`, `a[^1]`), typed varargs (`T...`, `any...`,
   `...splat`), named/default arguments, lambdas, SIMD vectors (`T[<N>]`) and
   swizzles, inline `asm`, compile-time `$if` / `$for` / `$foreach` /
   `$switch` / `$assert` / `$defined` / `$eval` / `$Typeof` / `$Typefrom` /
   `$vaarg`, and type properties (`Type::size`, `Type::kind`).
3. **Semantic analyzer (`types.rs`, `hir.rs`, `sema/`)**: Multi-module symbol
   resolution with `@private`/`@local` visibility enforcement, interface
   conformance checking and dynamic dispatch, `@operator` overloading,
   on-demand generic module monomorphization, hygienic macro and `@body`
   expansion, target-aware layout, constant evaluation (including aggregate
   enum associated values and static initializers), and HIR construction.
4. **SSA lowering (`irgen/`)**: Lowers HIR directly through `SsaBuilder` onto
   `Program` with the host C ABI's aggregate classification (`abi.rs`: GP/FP
   registers, AAPCS64 HFA/HVA & `x8` indirect returns, System V MEMORY, and
   Win64 by-reference copies), 128-bit integer arithmetic, division and casts
   (`int128.rs`), SIMD vector ops & swizzles (`vec.rs`), optional/fault
   propagation and conditional `defer` unwinding, bitfields, `tlocal` TLS
   segments, `@init`/`@finalizer` and `--c3-test` runner synthesis, `asm`
   blocks (operands destination first on every target, each variable a block
   names bound read-write, and the registers its instructions write
   clobbered), `$$builtin` intrinsics, DWARF debug information (`-g`: line
   tables, functions under their declared names with their symbols as
   linkage names, and globals, parameters, and locals with their types),
   libc/libm `DylibSpec` bindings, and calls between C and C3 under the C
   ABI.
5. **Bundled on-demand stdlib (`stdlib.rs`)**: the core modules
   `std::core::builtin`, `std::core::types`, `std::core::string`, `std::core::test`,
   `std::core::mem`, `std::core::dstring` (`DString`), and `std::core::env`
   (the target's `OS_TYPE`, `ARCH_TYPE`, and feature constants), loaded unless
   the sources supply `std::core::builtin`; and, when imported, `std::io`,
   `std::io::file`, `std::math`, `std::sort`, `std::os`, `std::atomic`,
   `std::collections::list` (`List{T}`), `std::collections::map`
   (`HashMap{K, V}`), `libc`, `std::libc`, and `compiler_rt`.
   The distinct types `String` and `ZString` print as text with `%s`. For
   `char[]`, `%s` prints the elements. For `char*`, it prints the address.

## Builtin coverage

`$$DATE` and `$$TIME` describe one UTC instant for the whole invocation.
Set `SOURCE_DATE_EPOCH` to a Unix timestamp to reproduce it. For example,
`951827696` gives `2000-02-29` and `12:34:56`. Library callers can use
`CompileOptions::with_translation_time`. The compiler reports
`$$COMPILER_OPT_LEVEL` as 0 at `-O0` and 2 at `-O`. Its backend uses no
LLVM, so `$$LLVM_VERSION` is 0.

`$$BUILD_HASH` identifies the compiler's own Git commit when available.
`$$BUILD_DATE` uses the compiler build's `SOURCE_DATE_EPOCH`, then the
commit timestamp, falling back to `1970-01-01` for an undated source archive.

The core prelude makes `@in` available without an import. It tests membership
at compile time. For example, `@in(3, 1, 3, 5)` is true and `@in(3)` is false.
The needle and every candidate must be constant.

These are the public `@builtin` names in c3c 0.8.7's
`lib/std/core/builtin.c3`. The bundled library and the compiler provide the
first three rows by default. For the remaining names, pass
`--c3-stdlib=/path/to/c3c/lib/std`.

| Provided by | Names |
| --- | --- |
| Bundled library | `@catch`, `@in`, `@likely`, `@ok`, `@swap`, `@try`, `@try_catch`, `@unlikely`, `swizzle`, `swizzle2` |
| Bundled library | `CAPACITY_EXCEEDED`, `NOT_FOUND`, `NOT_IMPLEMENTED`, `NO_MORE_ELEMENT`, `TIMEOUT`, `TYPE_MISMATCH` |
| Compiler | `bitcast` |
| External library | `@addr`, `@as_char_view`, `@bitsizeof`, `@clz`, `@expect`, `@prefetch`, `@rnd`, `@scope`, `@syscall`, `@typeid` |
| External library | `any_make`, `anycast`, `bitsizeof`, `enum_by_name`, `may_member_eq`, `member_eq` |
| External library | `@str_camelcase`, `@str_capitalize`, `@str_constantcase`, `@str_find`, `@str_hash`, `@str_lower`, `@str_pascalcase`, `@str_replace`, `@str_snakecase`, `@str_uncapitalize`, `@str_upper` |

The bundled `std::core::builtin` module also exposes the following names
that c3c 0.8.7 does not mark as public builtins in that module. Code using
them without an import may need changes when compiled with c3c.

| Provided by | Additional names |
| --- | --- |
| badc only | `OVERFLOW`, `UNDERFLOW`, `INVALID_ARG`, `OUT_OF_BOUNDS`, `FORMAT_ERROR`, `IO_ERROR`, `MALFORMED_UTF8` |
| badc only | `mem`, `tmem`, `min`, `max`, `@min`, `@max`, `@volatile_load`, `@volatile_store`, `tmalloc`, `tcalloc`, `@pool` |

The `bundled_builtin_inventory` test checks both tables against the bundled
declarations. When the pinned c3c tree from
[`demos/c3/setup.py`](../../demos/c3/setup.py) is present, it compares public
names in both directions and checks the signatures of the shared macros.

## CLI usage

Files ending in `.c3` or `.c3i` (or passed after `-x c3` / `-x c3i`) route to
the C3 frontend automatically:

```sh
badc hello.c3 -o hello && ./hello
badc -O --target=wasm32-wasi hello.c3 -o hello.wasm
badc -O --verify-ssa app.c3 helper.c -o app
badc --c3-test tests.c3 -o runner && ./runner
badc --jit hello.c3
badc --interp hello.c3
badc -g -c module.c3 -o module.o
badc -c helper.c module.c3
badc --shared lib.c3 -o lib.so
badc -fsyntax-only module.c3
```

A `.c3i` file declares what another object defines: its variables and its
functions without a body take the symbols of those definitions.

Additional flags:
- `--c3-no-stdlib`: disable bundled on-demand `std::*` modules.
- `--c3-stdlib=<dir>`: load the standard library from `<dir>` (for example the
  `lib/std` tree of the C3 distribution) instead of the bundled modules.
- `--c3-lib=<path>`: attach a `.c3l` library directory with an optional
  `manifest.json`.
- `--c3-project=<path>` and `--c3-target=<name>`: build or run a target of a
  `project.json` project.
- `--compiler-rt-module=<name>`: the compiler runtime module, as c3c's option
  of that name.
- `--c3-checks` / `--c3-no-checks`: enable or disable runtime `assert` and
  fixed-array bounds checks, and, with a standard library that defines
  `std::core::builtin::panic` (`--c3-stdlib`), C3's safe-mode checks (on by
  default).
- `--c3-test`: synthesize a `main` test runner executing all `@test` functions.
- `-D <name>` / `-U <name>`: set or remove a feature that `$feat` and `@feat`
  test. A program declares its features with `$featdef`; testing an undeclared
  feature warns (`undeclared-feature`, in the `deprecated` group), as does a
  `-D` naming one (`unknown-feature`), unless the build has sources the C
  preprocessor runs over, for which it defines a macro. A `-D` or `-U`
  naming a built-in feature is an error, except in such a build, where it is
  left to C.
- `-I <dir>`: add directories searched for imported `.c3` / `.c3i` modules.

An exported declaration links under c3c's external name, `a_b__f` for `f`
of `module a::b` (`demos/c3/extern_names.py` records c3c's). An exported
`main` keeps `main` as the entry and is exported as `a_b__main` beside it.

## Measured over the C3 tree

[`demos/c3/frontend_smoke.py`](../../demos/c3/) runs the frontend over the
pinned c3c tree with `--c3-stdlib lib/std` and fails when a count drops below
its floor. On each of the five hosts, 1044 of the 1045 `test/test_suite` files
the suite expects to compile are accepted, and 739 of the 745 it expects to
fail are refused, 618 of them at every line their `#error` directives name.
The 21 `test/unit` directories build and pass (2226 tests on macOS, 2214 on
Linux, 2200 on Windows x64 and 2183 on Windows arm64), and the 160 hosted
`lib/std` modules build and link.

## Limitations

- On macOS, a program that imports `lib/std` stops at an undefined
  `__stdoutp` under `--interp`, and `--jit` refuses its `tlocal` storage.
  `$$syscall` calls the C library's `syscall`, which the interpreter does not
  provide.
- Of the `test_suite` files, one the suite expects to compile
  (`feat_expr.c3t`) fails because the runner checks macos-x64 files as
  linux-x64, and six with `#error` directives are accepted.
