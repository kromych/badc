# The Rust frontend

The `rust` feature adds a frontend for Rust. The default edition is 2024. The
Rust Reference decides what a program means, and the behavior of rustc 1.100 where
the Reference is silent.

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
dependency can name; without it, a crate can name all of them. `--extern-link`
names a native library in the form of rustc's `-l`, which is linked if the
program uses the crate. `--extern-search` names a folder where the libraries of
that crate are, before those of `-L`: two crates can have libraries of one name.

With `-c`, `-S`, or `--ar`, a crate without `main` and without `#![no_main]` is a library, and
its object has what other crates can use of it: the `pub` functions and statics that they can
name, the `pub` methods of the types of which they can have a value, and the methods in the impls
of traits. What has type parameters or `#[inline]` is left out, as rustc leaves it out, since each
crate that uses it makes its own. A `const fn` is there like any other function. Their symbols are
mangled like those of rustc (`_RNvC3geo4area` for `geo::area`), with the name of the crate but no
hash of it: `--crate-name` tells two crates with the same name apart. A program has only what
`main` and the functions with `#[no_mangle]` or `#[export_name]` need. So has a shared library,
unless `--export-all` asks for the others.

`scripts/badr_cargo.py`, which is also in the release archives of `badr` and `badx`, does
that for the packages of Cargo: it asks Cargo for the crates of a target and for the
results of their build scripts, and runs badc once. It needs Cargo with rustc, and
Python 3.9 or later.

```sh
python3 scripts/badr_cargo.py build
python3 scripts/badr_cargo.py test --badc badr -p hello --lib -o hello-tests
```

The first command builds the program of the package, into the current directory. If there
is more than one, the script lists the options that select each. Without `--badc` it takes
`badr` or `badx` from the `PATH` or from its own folder.

Procedural macros are built without optimization, as Cargo builds them, unless the
profile of the project optimizes one of their crates. In a program with thousands
of macro calls `--rust-optimize-macros` saves about half of the time to parse; each
crate of macros takes about twice as long to build, once.

On macOS, badc starts itself again with `MallocLargeCache=0` for a program that
depends on 32 or more crates, unless the variable is set. The system's allocator then
returns freed memory, which lowers the peak by a third for large programs.

| Variable | Effect |
| --- | --- |
| `BADC_RUST_STATS` | Prints the time and the memory of each stage |
| `BADC_PROC_MACRO_CACHE` | The directory for the programs of procedural macros and for parsed crates, in place of the user's cache |
| `BADC_RUNTIME_SETS_DIR` | The directory for the parsed library, in place of the user's cache |
| `BADC_RUNTIME_SOURCE` | Parses the sources of the library in each run |
| `BADC_HOME` | Reads the library from an installed tree, see [Getting started](../../doc/getting-started.md) |

## Stages

| Stage | Source | Result |
| --- | --- | --- |
| Lexer | `lexer.rs`, `span.rs` | Tokens. All texts of a compilation share one position space |
| Scan | `parser/scan.rs`, `macro_names.rs` | The macros and the imports of each module, so that the parser can resolve macro names in any order. Macros that make items, attribute macros and derives among them, are expanded here |
| Parser | `parser/`, `macros/`, `hygiene.rs` | The syntax tree. The other macros are expanded while parsing |
| Names | `sema/scope.rs`, `sema/collect.rs` | A table for each namespace of each module |
| Check | `sema/typeck/` | The types of each body, checked once with its parameters left abstract |
| Borrows | `sema/typeck/{flow,borrows}/` | Errors in the lifetimes and the borrows of each body of the crate that is compiled |
| Roots | `sema/roots.rs`, `sema/mangling.rs` | What is made although nothing refers to it, and the symbols of what other crates can use of a library. The later stages go by the symbols (`LinkName`) |
| Lowering | `sema/lower/` | HIR of each instance that the program needs |
| Layouts | `types/{layout,enums,niche}.rs`, `sema/declare.rs` | Sizes and the places of fields and of the tags of enums, by the rules of rustc, computed when something asks for them |
| Constants | `sema/interpret/`, `sema/constant.rs` | Values, computed when something asks for them |
| Destructors | `sema/drops/` | Drop flags, and the calls of destructors |
| Coroutines | `sema/async_lower/` | A struct and a function for each `async` body |
| Code | `irgen/` | SSA for the shared passes and backends |

The files are in `src/rust`. The driver's part is in `src/cli/rust*.rs`: files, the environment, and
procedural macros. The macros of a crate are compiled into a program that runs
on the host and answers the parser through a pipe. The `cfg`s in that crate,
and in the crates that only macros use, are about the host. The programs stay
in the cache until a source or an option changes.

The build of a program begins when its crate has been parsed, and the parse of the
other crates goes on. If each crate has a list of the crates that it uses
(`--extern-deps`, as `scripts/badr_cargo.py` writes it), those that macros are made of
are parsed first, and those that use macros last.

Beside each program lies a record. It has the names of the macros, and the files and
the environment variables that the parse of their crates has read, with digests. If
all of these are the same, and the program is there, badc takes the macros from the
record. It parses neither their crate nor any crate that only macros are made of.

A release binary has the parsed form of `core`, `alloc`, and `std` for its own system
(`image/`). For another target badc makes one at the first use. A program reads from it the
parts that it uses. The user's cache, which also has the programs of macros, is
`~/Library/Caches/badc` on macOS, `$XDG_CACHE_HOME/badc` or `~/.cache/badc` on Linux, and
`%LOCALAPPDATA%\badc\cache` on Windows. Files that were not used for a month are removed.

The crates that a program uses are parsed on several threads (`cli/rust_crates.rs`), each
into two images (`image/crates.rs`). One has what others can know of its macros and names,
and is all that a thread reads of the crates before the one that it parses. The other one
has the items. The images go to the user's cache, too, with a digest of everything that the
parse has read. A crate is parsed again only if one of its files or variables is different,
or the macros and names of a crate that it uses: the body of a function in one does not
matter to the others.

An error in the body of a function or the value of a constant is kept in the image
(`parser/later.rs`). So a syntax error in a part that nothing uses, or that a `cfg`
removes, is reported only when that crate itself is compiled.

The functions of the finished HIR are lowered to SSA on several threads, too
(`irgen/context.rs`). A thread gives numbers of its own to the constants and library
functions that a function needs, and the module gives them their places afterwards, in
the order of the functions. So the output does not depend on the number of threads.

Functions with the same code become one before the optimizer; many instances of
generic functions are alike. With `-g` they stay apart, since a debugger shows the
types of each.

## Build times

OpenVMM has 475 crates with about 2.9 million lines. Its program, without debug
information, on Linux x86-64 with an i7-8700 (6 cores, 12 threads):

| | Cargo with rustc 1.101 | `badr_cargo.py` with badc |
|---|---|---|
| debug build, the first one | 47 s | 45 s |
| after a change in the crate of the program | 1.1 s | 32 s |
| after a change in a crate that 100 others use | 5.5 s | 32 s |
| optimized (`release` without LTO, `-O`) | 107 s | 61 s, with the parsed crates in the cache |

rustc compiles each crate by itself, and keeps what it has found out about the functions
that did not change. badc takes only the parsed crates and the programs of macros from its
cache. It checks and compiles all functions that the program uses in each build.

## The borrow checker

The check guarantees that safe code never uses a reference after what it points to
was moved, dropped, or changed in another way. A borrow is needed as long as a value
that can hold a reference made from it can still be used, and an access that
conflicts with a borrow that is still needed is an error.

- **Types** in the checker have no lifetimes. Without them, subtyping is equality
  (Reference, `subtype.kinds`), so inference and trait selection do not depend on
  them. A type with its lifetimes is such a type and a list with one lifetime for
  each position (`positions.rs`), whose variance is computed once per type. What
  function pointers and objects in a type bind is its form (`forms.rs`), which
  equality leaves out. It tells `for<'a> fn(&'a u8)` from `fn(&'static u8)` where that
  matters: for `TypeId`, for instances, and between two impls. Which lifetimes a type
  binds is never a matter of inference: its form tells it, also after a projection has
  been replaced by the type that it stands for. The form of the pointer in a `Pin` never
  changes, because the promise of the `Pin` is about one impl of `Deref`.
- **Declarations** (`lifetimes.rs`, `declared.rs`, `implied.rs`): elision, default
  bounds of objects, and what a well-formed type implies. Whoever relies on a
  well-formed type has it demanded.
- **Bounds**: the type check finds that a bound holds, and this check finds for which
  lifetimes: it looks for the impl or the stated bound that is the reason
  (`borrows/bounds.rs`). A bound for which it finds none is an error, not a bound for
  all lifetimes.
- **Bodies**: `flow/` makes a graph of the points of a body with its accesses, ends,
  and drops. Each value that goes somewhere adds flows between lifetimes: the longer
  one has to outlive the shorter one.
- **Closures**: the body of a closure is checked for all lifetimes in its signature.
  What it demands of them is demanded at each use. The type of a closure names the
  lifetimes of its result, so that `F::Output` is one type.
- **Generic items**: an item with the bound `T: 'a` takes what `T` gives, such as
  `T::Item`, to outlive `'a`, too. The types of closures, futures, and function items
  name lifetimes that they do not have to outlive themselves, those of what a call
  gives. So when something uses an item with such a type, a second check of the item
  finds what it concludes in that way (`borrows/relied.rs`), and the use has to show
  that. Generic code passes it on to its own users. An impl brings the conclusions of
  the impls that its supertraits and associated types take, and a value that becomes
  an object those of all functions that the object has.
- **Solving** (`borrows/solve.rs`): a first pass that does not look at the order of
  the flows clears most borrows. For the others, `borrows/exact.rs` finds which
  lifetimes hold the borrow at which point. That accepts a function that returns a
  borrow on one branch and uses the variable on the other.

Where that differs from rustc, the comments and the tests follow the Reference.

## The library

`sema/core_prelude` and `sema/std_prelude` hold the sources that stand for
`core`, `alloc`, and `std`. They are Rust, checked like any other crate.

The compiler writes paths to their items itself, such as the one of `Clone` for a
derive and those of the functions behind `format_args!`. A program can have a
`core` or an `Option` of its own, so these paths do not begin with `core`, but
with `names::LIBRARY`. That is the text `$.`, which no program can write: the lexer
accepts `$` in no identifier, and in a procedural macro `Ident::new` panics for it.
So the path always leads to the library, whatever names the program has.

A stability attribute marks a function that rustc does not have on its stable
channel; a call of it needs the feature.

Panics and backtraces do not use the unwinder of the platform. The code generator writes a
table of the frames behind the code (`badc_codegen/ssa/frame_table.rs`), in which
`std_prelude/frames.rs` finds the caller of each function, the cleanup of a call, and the
names, files, and lines for a backtrace. A backtrace names functions as they are declared,
with their type parameters, and ends at the first frame that is not of a Rust function.

`arch_x86.rs` and `arch_neon.rs` are the modules of `core::arch`. `scripts/gen_x86.py` and
`scripts/gen_neon.py` make them with the names, the signatures, the features, and the ranges
of the constants that the reference has. A compilation reads only the functions that its
program names, and what these need (`arch_items.rs`). Most functions have no body: their
attribute is the instruction, which a call becomes (`sema/lower/instruction.rs`).

## Where badc and rustc differ

The Reference decides these cases, and the soundness of safe code. Programs for them are in
`tests/rust/unlike_rustc.txt`, with what badc makes of each, and in `tests/cli_rust.rs` for the
impls that take several crates.

badc accepts:

- a function that returns a borrow on one branch and uses the variable on the other;
- a borrow beside a future that holds the variable and that nothing uses any more;
- a closure with each trait that its body allows, whatever the first bound on it asks for, and an
  `async` closure that borrows from its captures as `Fn`;
- a closure that returns a reference that it has captured, also if it states the type of its
  result without a lifetime;
- a closure that names a variable and does not use its value, as a function pointer;
- functions of different generality in the arms of a `match`;
- a constant as a pattern for a reference to its type, like a literal;
- `self: &Alias` for an alias of the type, lifetimes in the type of `self`, and a named lifetime
  that is the only one of the parameters, as what gives an elided lifetime of the result;
- a bound on a projection as a bound on the type that it is equal to;
- an alignment for an enum without variants;
- a cast from a pointer to a struct that ends in an object to a pointer to the object;
- a generic associated type of an impl that does not repeat the where clause of the trait;
- a call of an `Fn` through any number of references, such as `f()` for `f: &&mut F`;
- a name in a format string whose accents are characters of their own, as in all other places.

badc rejects:

- types and borrows with which safe code can use a value after its end. The issues with the label
  [`upstream`](https://github.com/kromych/badc/issues?q=label%3Aupstream) describe them;
- a closure, a future, or a function item as the `T` of an item with the bound `T: 'a`, if the item
  takes what the call of `T` gives to outlive `'a`, too, and it does not;
- an impl of a trait of another crate for an associated type of a parameter, such as `T::Part`,
  before the first type of the own crate: another crate can have an impl for the same type;
- a place behind a pointer that has no value, such as `let _ = node.next` after a move of `node`;
- a result with the lifetime of another parameter if `self` is a reference, also one to an alias;
- a variable that turns out to be an `f32` as a variable argument, where C reads a `double`.

At run time:

- Values are dropped in the order of the Reference: the elements of an array from the first one
  on, also if some were moved, and variables in the reverse order of an array pattern with `..`.
- A value that leaves a scope is dropped if a destructor on the way panics. rustc loses it.
- The elements of `vec![...]` need no room on the stack.
- The place of an output of `asm!` is evaluated once, before the operands behind it.
- The object of a library has its small `pub` functions with `-O`, too, where rustc leaves them to
  the crates that call them. It has no private function that only a generic one or one with
  `#[inline]` calls: there is no metadata by which another crate could use those.
- Most futures are smaller, because variables whose values are not needed at the same time share
  memory.
- With debug assertions, `ptr::read`, `ptr::write`, and `transmute` to an enum check their
  arguments in each form in which they can be called.

## Rules for changes

- No decision depends on the name of a crate, or on the name of a type or a
  function that a program can declare.
- Names that the compiler makes contain `$` (`names.rs`). The lexer accepts it in
  no identifier.
- A state that must not occur has no representation: an enum instead of a flag
  with a field that is valid only sometimes, and one list instead of two that
  have to agree.
- The size of an address comes from the target: `Word` in `types.rs`. The library asks
  for `target_pointer_width`.
- A body is checked once. An instance takes its types from that check and never
  infers any.

## Tests

`tests/rust/<topic>.txt` holds programs with the output or the errors that
they must give, and `tests/rust_programs.rs` describes the format. The unit tests
are in `src/rust/tests`. The programs also run for `wasm32-wasi` if there is `node`:
this is the target with 4-byte pointers and without unwinding.

An expected result comes from the reference compiler, not from badc:

```sh
BADC_RUST_REFERENCE=$(rustup which rustc --toolchain 1.100.1) \
    cargo test --release --features full,rust --test rust_programs
```

With the feature `codegen_test` there are aids for work on the checks:

| Variable | Effect |
| --- | --- |
| `BADC_RUST_SURVEY=1` | Checks the declarations and the bodies of all crates, used or not, and prints a line for each body and each error |
| `BADC_BORROWS_DUMP=<name>` | Prints the points, the lifetimes, and the borrows of the functions whose paths end with the name |
| `BADC_BORROWS_PAIRS=1` | Prints the flows that lead to each lifetime error |

## What is missing

- **Errors that rustc reports and badc does not.** Among them: most lints. The borrows of
  a `#[thread_local]` static do not end with the thread. Errors in the declarations of a
  dependency are not reported either, but for an impl that the orphan rules forbid.
  Lints are for the crate that is compiled, and not for its dependencies, as with Cargo.
- **Library.** `Rc`, `Arc`, and the collections other than `Vec` have no parameter for an
  allocator, which is unstable in std. With `-O`, backtraces do not list calls that were
  inlined.
- **WebAssembly.** A panic ends the program; there are no exceptions of WebAssembly
  that could run destructors. `core::arch::wasm32` has no vectors and no atomics, and
  WASI has no `std::net` but the addresses.
