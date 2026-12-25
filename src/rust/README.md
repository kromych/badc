# The Rust frontend

The `rust` feature adds a frontend for Rust. The default edition is 2024. The
Rust Reference and the behavior of rustc 1.100 decide what a program means.

badc compiles a crate and the crates it depends on from their sources, as one
unit. There are no compiled crates and no metadata files.

## Use

```sh
badc hello.rs -o hello
badc -O main.rs --extern util=util/src/lib.rs -o main
badc --rust-test util/src/lib.rs -o util-tests && ./util-tests
```

`badc --help` lists the options. A build tool passes each dependency with
`--extern`, and its edition, predicates, and variables with `--extern-edition`,
`--extern-cfg`, and `--extern-env`. `--extern-deps` says which crates a
dependency can name; without it, a crate can name all of them.

Procedural macros are built without optimization, as Cargo builds them. In a
program with thousands of macro calls `--rust-optimize-macros` saves about 40% of
the time to parse; each crate of macros takes about twice as long to build, once.

On macOS, badc starts itself again with `MallocLargeCache=0` for a program of 32 or
more crates, unless the variable is set. The system's allocator then returns freed
memory, which lowers the peak by a third for large programs.

| Variable | Effect |
| --- | --- |
| `BADC_RUST_STATS` | Prints the time and the memory of each stage |
| `BADC_PROC_MACRO_CACHE` | The directory for the programs of procedural macros |
| `BADC_HOME` | Reads the library from an installed tree, see [Getting started](../../doc/getting-started.md) |

## Stages

| Stage | Source | Result |
| --- | --- | --- |
| Lexer | `lexer.rs`, `span.rs` | Tokens. All texts of a compilation share one position space |
| Scan | `parser/scan.rs`, `macro_names.rs` | The macros and the imports of each module, so that the parser can resolve macro names in any order |
| Parser | `parser/`, `macros/`, `hygiene.rs` | The syntax tree. Macros are expanded while parsing |
| Names | `sema/scope.rs`, `sema/collect.rs` | A table for each namespace of each module |
| Check | `sema/typeck/` | The types of each body, checked once with its parameters left abstract |
| Lowering | `sema/lower/` | HIR of each instance that the program needs |
| Layouts | `types/{layout,enums,niche}.rs`, `sema/declare.rs` | Sizes and the places of fields and of the tags of enums, by the rules of rustc, computed when something asks for them |
| Constants | `sema/interpret/`, `sema/constant.rs` | Values, computed when something asks for them |
| Destructors | `sema/drops/` | Drop flags, and the calls of destructors |
| Coroutines | `sema/async_lower/` | A struct and a function for each `async` body |
| Code | `irgen/` | SSA for the shared passes and backends |

The files are in `src/rust`. The driver's part is in `src/cli/rust*.rs`: files, the environment, and
procedural macros. The macros of a crate are compiled into a program that runs
on the host and answers the parser through a pipe. The programs stay in the
cache until a source or an option changes.

## The library

`sema/core_prelude` and `sema/std_prelude` hold the sources that stand for
`core`, `alloc`, and `std`. They are Rust, checked like any other crate. The
compiler reaches their items through a root that no source text can name
(`names::LIBRARY`), so a type of a program is never taken for one of the library
because of its name.

A stability attribute marks a function that rustc does not have on its stable
channel; a call of it needs the feature.

## Rules for changes

- No decision depends on the name of a crate, or on the name of a type or a
  function that a program can declare.
- Names that the compiler makes contain `$` (`names.rs`). The lexer accepts it in
  no identifier.
- A state that must not occur has no representation: an enum instead of a flag
  with a field that is valid only sometimes, and one list instead of two that
  have to agree.
- A body is checked once. An instance takes its types from that check and never
  infers any.

## Tests

`tests/rust/<topic>.txt` holds programs with the output or the first error that
they must give, and `tests/rust_programs.rs` describes the format. The unit tests
are in `src/rust/tests`.

An expected result comes from the reference compiler, not from badc:

```sh
BADC_RUST_REFERENCE=$(rustup which rustc --toolchain 1.100.1) \
    cargo test --release --features full,rust --test rust_programs
```

## What is missing

- **Lifetimes and borrows.** Lifetimes are parsed and not checked. Uses of moved or
  uninitialized variables and writes to immutable ones are errors.
- **Unwinding.** `catch_unwind` returns the payload of a panic, but the destructors
  between the panic and the call do not run.
- **Errors that rustc reports and badc does not.** Among them: borrow errors, traits
  that are not dyn compatible (E0038), generic parameters with the name of an outer
  one (E0403), and language features without their feature gate (E0658). Errors in
  the declarations of a dependency are not reported either.
- **Library.** Allocator parameters of collections, `VaList`, backtraces, and the
  vector functions of x86-64.
- **`gen` blocks** run to their end when they are created.

[The log of the bring-up](../../doc/rust-frontend-progress.md) describes earlier designs,
among them a type checker that no longer exists.
