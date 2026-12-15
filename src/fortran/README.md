# Fortran 90 frontend (`badc::fortran`)

The Fortran frontend compiles ISO Fortran 90 (with Fortran 77 fixed-form
compatibility and key Fortran 2003/2008 extensions) directly onto `badc`'s SSA
IR (`Program` and `FunctionSsa`) with no C intermediate. Compiled programs run
under the interpreter (`--interp`), the host JIT (`--jit`), the SSA optimizer
(`-O --verify-ssa`), and all five native targets (`macos-aarch64`, `linux-x64`,
`linux-aarch64`, `windows-x64`, `windows-arm64`), with no external Fortran
runtime library (`libgfortran` is not required).

It is the opt-in `fortran` Cargo feature, part of neither `default` nor `full`
(`cargo build --release --features "full fortran"`). The library builds under
`--no-default-features --features fortran` (`no_std + alloc`).

## Architecture

1. **Lexer (`token.rs`, `lexer.rs`, `span.rs`)**: Both free-form (`.f90`,
   `.f95`, `.f03`, `.f08`, `.F90`..`.F08`) and fixed-form (`.f`, `.for`,
   `.f77`, `.ftn`, `.F`..`.FTN`) scanning, including column 1--5 statement
   labels, column 6 continuation, 72-column truncation (configurable via
   `-ffixed-line-length-*`), `D`/`E` double/single exponents, `_kind` suffixes,
   BOZ literals, Hollerith constants, relational/logical dot operators, and
   `!`/`C`/`*` comments. Uppercase extensions (or `-cpp`) run through the
   frontend's built-in C-style preprocessor (`preprocess.rs`, including C
   `/* ... */` block comments) before lexing.
2. **Parser (`ast.rs`, `parser/`)**: `PROGRAM`, `MODULE`, `SUBMODULE`,
   `SUBROUTINE`, `FUNCTION`, `BLOCK DATA`, `CONTAINS`, `USE` (`ONLY`, renames),
   `IMPLICIT` / `IMPLICIT NONE`, `INTERFACE` / `ABSTRACT INTERFACE` (generics,
   `OPERATOR(...)`, `ASSIGNMENT(=)`), `TYPE` derived types, `PROCEDURE(...)`
   declarations and procedure pointers, `COMMON`, `EQUIVALENCE`, `DATA`
   (including implied-DO and repeat counts), `PARAMETER` (including F2008
   implied-shape `a(*)`), `SAVE`, `DIMENSION`, `ALLOCATABLE`, `POINTER`,
   `TARGET`, `OPTIONAL`, `VALUE`, `INTENT`, `BIND(C)`, assumed-rank dummies
   `A(..)`, `DO` / `DO WHILE` / `DO CONCURRENT`, `[name:] BLOCK ... END BLOCK`,
   `[name:] ASSOCIATE (...) ... END ASSOCIATE`, `SELECT CASE`, `WHERE` /
   `ELSEWHERE`, `FORALL`, arithmetic `IF`, computed/assigned `GOTO`, alternate
   returns (`*`), `ENTRY`, statement functions, array constructors (`(/.../)`,
   `[...]`, implied-DO), array sections, substrings, `STOP` / `ERROR STOP`
   (with F2018 `QUIET=`), `NAMELIST`, and formatted/list-directed/unformatted/
   namelist and internal-file I/O (`OPEN`, `CLOSE`, `READ`, `WRITE`, `PRINT`,
   `REWIND`, `BACKSPACE`, `ENDFILE`, `FLUSH`, `INQUIRE`).
3. **Semantic analyzer (`types.rs`, `hir.rs`, `sema/`)**: Implicit typing,
   constant folding (inquiry intrinsics including `STORAGE_SIZE`, `RANK`,
   `NEW_LINE`, `TRANSFER`, `COMPILER_VERSION`/`COMPILER_OPTIONS`, elemental
   folding over `PARAMETER` arrays, `RESHAPE`, `SELECTED_INT_KIND`/
   `SELECTED_REAL_KIND`), overload and defined-operator resolution,
   `COMMON`/`EQUIVALENCE`/`DATA` byte layout, host-associated `CONTAINS`
   capture analysis, intrinsic modules (`ISO_FORTRAN_ENV`, `ISO_C_BINDING`,
   `IEEE_ARITHMETIC`, and the flag constants of `IEEE_EXCEPTIONS`), and typed
   HIR generation.
4. **Module interface files (`modfile/`)**: Deterministic ASCII `.mod` files
   tagged with `!BADC_F90_MOD v1` so they never collide with Modula-2 `.mod`
   sources or other compilers' `.mod` files. Serializes derived types, scalar
   and array `PARAMETER` constants, module variables, procedure signatures,
   generics, defined operators, assignments, and private host-association
   context for separately compiled F2008 `SUBMODULE`s; controlled by `-J <dir>`
   (output) and `-I <dir>` (search).
5. **SSA lowering (`irgen/`)**: Direct `SsaBuilder` lowering onto `Program`
   with source lines (`InstSrc`) and variable metadata for `-g` and the
   debuggers, following gfortran's ABI:
   - External symbols mangled lowercase with trailing `_`; module procedures
     and globals mangled `__<mod>_MOD_<name>`; `BIND(C, NAME="...")` uses the
     exact C symbol name.
   - Pass-by-reference default with `VALUE` pass-by-value; hidden trailing
     `i64` character lengths; copy-in/copy-out for non-contiguous array
     sections passed to explicit/assumed-size dummies.
   - `COMPLEX(4)` / `COMPLEX(8)` returned via host-ABI `AggDesc` HFA/SSE
     registers, except `COMPLEX(8)` on Windows x64, which takes a hidden
     out-pointer; `CHARACTER` functions
     use leading `(res_ptr, res_len)`; derived types, allocatable arrays, and
     automatic arrays use a leading hidden out-pointer.
   - W^X-safe static-link wrapper thunks for internal `CONTAINS` procedures
     passed as actual procedure arguments or assigned to procedure pointers.
   - Zero-dependency runtime helpers synthesized directly into SSA IR on demand
     (list-directed/internal-file I/O over `libc`, string compare and
     space-padded copy, power helpers, RNG) using `libc`/`libm` bindings, and
     on Windows kernel32's `SetHandleInformation`, which keeps a scratch
     file's handle from child processes.
   - Formatted input and output, list-directed and namelist output, and the
     values of list-directed and namelist input, through
     `libc/lib/fortran_fmt.c`, a C library source the link joins: it parses a
     constant and a run-time format alike, edits each value from its exact
     decimal expansion, and converts each input field to the nearest value by
     the rounding mode with exact integer arithmetic (F2018 13.7), so neither
     depends on the platform's `printf` or `strtod`. List-directed and namelist
     output take gfortran's layout, which F2018 13.10.4 and 13.11.4 leave to
     the processor. The compile-time check of a constant format follows the
     same grammar. The connection modes (BLANK=, DECIMAL=, DELIM=, PAD=,
     ROUND=, SIGN=) of an OPEN are kept per unit in `__badc_f90_unit_conn`, and
     a data transfer statement's take precedence over them (F2018 12.5.2);
     `libc/lib/fortran_unit.c` decides whether an OPEN of a connected unit names
     its file (12.5.6.1). `scripts/fortran_format_diff.py` (with `--list` and
     `--namelist`) and `scripts/fortran_input_diff.py` compare the output and
     the input with gfortran's.

## CLI usage

```sh
badc hello.f90 -o hello && ./hello
badc -O --verify-ssa -J build -c mod.f90 -o build/mod.o
badc --ar rcs build/libmod.a build/mod.o
badc -O -I build main.f90 build/libmod.a -o app
badc --shared build/*.o -o build/libmod.dylib
badc -O driver.c fortran_lib.f90 -o mixed
badc --jit hello.f90
badc --interp hello.f90
```

### Fortran-specific options

* `-x fortran|f90|f95|f03|f08|f77|fortran-free|fortran-fixed|f90-cpp-input|f95-cpp-input|f03-cpp-input|f08-cpp-input|fortran-cpp-input|f77-cpp-input|fortran-fixed-cpp-input`:
  override language/form detection (including `-` for stdin).
* `-ffree-form`, `-ffixed-form`, `--fortran-form=free|fixed`: force source form.
* `-ffixed-line-length-none`, `-ffixed-line-length-0`, `-ffixed-line-length-<N>`:
  configure fixed-form line length (default 72).
* `-fdefault-real-8`, `-fdefault-integer-8`: promote default `REAL` or
  `INTEGER` kind to 8 bytes (`-fdefault-double-8` is accepted as a no-op).
* `-fimplicit-none`: require explicit declarations everywhere.
* `-cpp` / `-nocpp`: enable or disable C preprocessing explicitly.
* `-J <dir>` / `-I <dir>`: module `.mod` output and search directories.

## Upstream libraries

[`demos/fortran`](../../demos/fortran/README.md) builds and checks upstream
Fortran libraries with the frontend and lists the further projects it was
measured against.

## Limits

* Object-oriented Fortran 2003 features (`EXTENDS`, `ABSTRACT`, `CLASS(*)`,
  type-bound procedures, dynamic dispatch, derived-type I/O) and parameterized
  derived types are not implemented.
* Fortran 2003/2008/2018 constructs not yet implemented include `ENUM`,
  `SELECT RANK`, coarrays, and `ASYNC` I/O.
* `REAL(16)` (quad precision) maps to IEEE 754 `f64` (`real128 = 8`).
* Internal `CONTAINS` procedures passed as direct call arguments save and
  restore their static-link slot across re-entrant calls; closures escaped into
  long-lived procedure pointers share a per-procedure static-link slot.
