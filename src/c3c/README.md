# C3 frontend (`badc::c3c`)

A native C3 language frontend lowering directly onto `badc`'s SSA IR (`Program`
and `FunctionSsa`) so C3 programs run on the `badc` VM (`--interp`), JIT
(`--jit`), SSA optimizer (`-O --verify-ssa`), and all five native backends
(`macos-aarch64`, `linux-x64`, `linux-aarch64`, `windows-x64`, `windows-arm64`)
with zero C intermediate step.

Gated behind the `c3c` Cargo feature (included in `full`; works standalone under
`--no-default-features --features c3c` in `no_std + alloc`).

## Architecture

1. **Lexer (`token.rs`, `lexer.rs`)**: C3 lexical identifier classes (`ident`,
   `TypeIdent`, `CONST_IDENT`, `$ct`, `@macro`, `#expr`, `$$builtin`), nested
   block comments, `<* ... *>` doc comments, integer/float literals with `_`
   separators and width suffixes, raw strings, and `x"..."` / `b64"..."` byte
   literals.
2. **Parser (`ast.rs`, `parser/`)**: Multi-section `module` files, generic
   modules (`module foo{Type};`), `import`, functions, methods
   (`fn Ret Type.method(&self, ...)`), `macro`, `struct` / `union` (including
   `inline` sub-structs and anonymous members), `enum` (backing types and
   associated values), `bitstruct`, `faultdef`, `alias`, distinct `typedef`,
   `interface`, `const`, `tlocal`, attributes (`@cname`, `@extern`, `@export`,
   `@packed`, `@align`, `@init`, `@finalizer`, `@noreturn`, `@noinit`),
   control flow (`if`/`while`/`do`/`for`/`foreach`/`foreach_r`/`switch` with
   ranges and `nextcase`, labeled `break`/`continue`), `defer` / `defer try` /
   `defer catch`, optional/fault operators (`T?`, `FAULT?`, `!`, `!!`, `??`,
   `try`, `catch`, `if (try x = opt)`, `if (catch err = opt)`), slicing
   (`a[lo..hi]`, `a[lo:len]`, `a[^1]`), named/default arguments, lambdas, and
   compile-time `$if` / `$assert` / `$sizeof` / `$alignof` / `$defined`.
3. **Semantic analyzer (`types.rs`, `hir.rs`, `sema/`)**: Multi-module symbol
   resolution, on-demand generic module monomorphization, hygienic macro
   expansion, target-aware layout, constant evaluation, and HIR construction.
4. **SSA lowering (`irgen/`)**: Lowers HIR directly through `SsaBuilder` onto
   `Program` with target ABI parameter placement, 128-bit integer arithmetic
   (using native `Mulhu`), optional/fault propagation and conditional `defer`
   unwinding, bitfields, `tlocal` TLS segments, `@init`/`@finalizer` execution,
   `$$builtin` intrinsics, libc/libm `DylibSpec` bindings, and direct C object
   interoperability (`extern fn` / `@export` / `@cname`).
5. **Bundled on-demand stdlib (`stdlib.rs`)**: `std::io`, `std::core::mem`,
   `std::math`, `std::sort`, `std::os`, and generic `std::collections::list`.

## CLI usage

Files ending in `.c3` or `.c3i` (or passed after `-x c3` / `-x c3i`) route to
the C3 frontend automatically:

```sh
badc hello.c3 -o hello && ./hello
badc -O --verify-ssa app.c3 helper.c -o app
badc --jit hello.c3
badc --interp hello.c3
badc -c module.c3 -o module.o
badc -fsyntax-only module.c3
```

Additional flags:
- `--c3-no-stdlib`: disable bundled on-demand `std::*` modules.
- `--c3-checks` / `--c3-no-checks`: enable or disable runtime `assert` and
  fixed-array bounds checks (on by default).
- `-I <dir>`: add directories searched for imported `.c3` / `.c3i` modules.
