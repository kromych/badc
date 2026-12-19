# C3 frontend (`badc::c3`)

The C3 frontend lowers C3 sources onto `badc`'s SSA IR (`Program` and
`FunctionSsa`), so a C3 program runs under the interpreter (`--interp`), the
JIT (`--jit`), the SSA optimizer (`-O --verify-ssa`), and the five native
targets (`macos-aarch64`, `linux-x64`, `linux-aarch64`, `windows-x64`,
`windows-arm64`) without a C intermediate.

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
   methods), `const`, `tlocal`, attributes (`@cname`, `@extern`, `@export`,
   `@packed`, `@align`, `@init`, `@finalizer`, `@noreturn`, `@noinit`,
   `@private`, `@local`, `@test`, `@operator`/`@operator_s`/`@operator_r`,
   `@link`, whose libraries an emitted declaration requests as `-l` does),
   control flow (`if`/`while`/`do`/`for`/`foreach`/`foreach_r`/`switch` with
   ranges and `nextcase`, labeled `break`/`continue`), `defer` / `defer try` /
   `defer catch`, optional/fault operators (`T?`, `FAULT?`, `!`, `!!`, `??`,
   `try`, `catch`, `if (try x = opt)`, `if (catch err = opt)`), slicing
   (`a[lo..hi]`, `a[lo:len]`, `a[^1]`), typed varargs (`T...`, `any...`,
   `...splat`), named/default arguments, lambdas, SIMD vectors (`T[<N>]`) and
   swizzles, inline `asm`, and compile-time `$if` / `$for` / `$foreach` /
   `$switch` / `$assert` / `$sizeof` / `$alignof` / `$defined` / `$eval` /
   `$evaltype` / `$extnameof`.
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
   tables, and globals, parameters, and locals with their types), libc/libm
   `DylibSpec` bindings, and calls between C and C3 under the C ABI.
5. **Bundled on-demand stdlib (`stdlib.rs`)**: the core modules
   `std::core::builtin`, `std::core::types`, `std::core::test`,
   `std::core::mem`, `std::core::dstring` (`DString`), and `std::core::env`
   (the target's `OS_TYPE`, `ARCH_TYPE`, and feature constants), loaded unless
   the sources supply `std::core::builtin`; and, when imported, `std::io`,
   `std::io::file`, `std::math`, `std::sort`, `std::os`, `std::atomic`,
   `std::collections::list` (`List{T}`), `std::collections::map`
   (`HashMap{K, V}`), `libc`, `std::libc`, and `compiler_rt`.

## CLI usage

Files ending in `.c3` or `.c3i` (or passed after `-x c3` / `-x c3i`) route to
the C3 frontend automatically:

```sh
badc hello.c3 -o hello && ./hello
badc -O --verify-ssa app.c3 helper.c -o app
badc --c3-test tests.c3 -o runner && ./runner
badc --jit hello.c3
badc --interp hello.c3
badc -g -c module.c3 -o module.o
badc -c helper.c module.c3
badc --shared lib.c3 -o lib.so
badc -fsyntax-only module.c3
```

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

## Measured over the C3 tree

[`demos/c3/frontend_smoke.py`](../../demos/c3/) runs the frontend over the
pinned c3c tree with `--c3-stdlib lib/std` and fails when a count drops below
its floor. On macOS arm64, Linux x86_64 and Linux aarch64, 1041 of the 1045
`test/test_suite` files the suite expects to compile are accepted, and 739 of
the 745 it expects to fail are refused, 618 of them at every line their
`#error` directives name. The 21 `test/unit` directories build and pass (2226
tests on macOS, 2214 on Linux), and the 160 hosted `lib/std` modules build
and link. Windows x64 and arm64 give the same `test_suite` counts.

## Limitations

- On Windows a program that imports `lib/std` links, but what it writes to
  the standard streams is lost: `lib/std` takes them from
  `__acrt_iob_func`, which ucrtbase.dll exports, and writes with
  msvcrt.dll's `fwrite`, which does not take the UCRT's `FILE`
  (TODO(#2878)).
- On macOS, a program that imports `lib/std` stops at an undefined
  `__stdoutp` under `--interp`, and `--jit` refuses its `tlocal` storage.
  `$$syscall` calls the C library's `syscall`, which the interpreter does not
  provide.
- Of the `test_suite` files, three the suite expects to compile are refused
  because `FAULT~!!` is typed `void`, one (`feat_expr.c3t`) fails because the
  runner checks macos-x64 files as linux-x64, and six with `#error`
  directives are accepted.
