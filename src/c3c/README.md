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
   (`fn Ret Type.method(&self, ...)`), `macro` (including `@body(...)` trailing
   blocks and `$Type`/`$val`/`#expr`/`&ref` parameters), `struct` / `union`
   (including `inline` sub-structs, anonymous members, and interface lists),
   `enum` (backing types and scalar/aggregate associated values), `bitstruct`,
   `faultdef`, `alias`, distinct `typedef`, `interface` (with `@optional`
   methods), `const`, `tlocal`, attributes (`@cname`, `@extern`, `@export`,
   `@packed`, `@align`, `@init`, `@finalizer`, `@noreturn`, `@noinit`,
   `@private`, `@local`, `@test`, `@operator`/`@operator_s`/`@operator_r`),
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
   `Program` with full host C ABI aggregate classification (`abi.rs`: GP/FP
   registers, AAPCS64 HFA/HVA & `x8` indirect returns, System V MEMORY, and
   Win64 by-reference copies), full 128-bit integer arithmetic/division/casts
   (`int128.rs`), SIMD vector ops & swizzles (`vec.rs`), optional/fault
   propagation and conditional `defer` unwinding, bitfields, `tlocal` TLS
   segments, `@init`/`@finalizer` and `--c3-test` runner synthesis, inline
   `asm`, `$$builtin` intrinsics, DWARF `.debug_line` source locations (`-g`),
   libc/libm `DylibSpec` bindings, and seamless C/C3 ABI interop.
5. **Bundled on-demand stdlib (`stdlib.rs`)**: `std::io`, `std::io::file`,
   `std::core::mem`, `std::core::dstring` (`DString`), `std::math`,
   `std::sort`, `std::os`, `std::collections::list` (`List{T}`), and
   `std::collections::map` (`HashMap{K, V}`).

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
- `--c3-checks` / `--c3-no-checks`: enable or disable runtime `assert` and
  fixed-array bounds checks (on by default).
- `--c3-test`: synthesize a `main` test runner executing all `@test` functions.
- `-I <dir>`: add directories searched for imported `.c3` / `.c3i` modules.
