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
   `IEEE_ARITHMETIC`, and the flag constants of `IEEE_EXCEPTIONS`, which
   `IEEE_ARITHMETIC` also makes public), and typed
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

* The constructs the frontend does not implement, and how it rejects them, are
  listed under [Deviations from the standard](#deviations-from-the-standard).
* `REAL(16)` (quad precision) maps to IEEE 754 `f64` (`real128 = 8`).
* Internal `CONTAINS` procedures passed as direct call arguments save and
  restore their static-link slot across re-entrant calls; closures escaped into
  long-lived procedure pointers share a per-procedure static-link slot.

## Deviations from the standard

The rules are F2018's (J3/18-007r1); gfortran 16 is the reference for the
choices the standard leaves to the processor.

### Not implemented

A construct the frontend does not implement is a compile-time error. These
are rejected by name:

* Parameterized derived types, `TYPE :: t(k)` (7.5.3): "parameterized derived
  types are not supported".
* Type-bound procedures, `CONTAINS` in a type definition (7.5.5): "type-bound
  procedures are not supported".
* Type extension, `EXTENDS` and `ABSTRACT` types (7.5.7): "type extension
  (ABSTRACT, EXTENDS) is not supported".
* `CLASS` declarations (7.3.2.3): "polymorphic entities (CLASS) are not
  supported", and the `SELECT TYPE` construct (11.1.11): "SELECT TYPE is not
  supported".
* Enumerations, `ENUM, BIND(C)` (7.6): "enumerations (ENUM) are not supported".
* The `SELECT RANK` construct (11.1.10): "SELECT RANK is not supported".
  Assumed-rank dummy arguments are implemented.
* Coarrays, `x[*]` and `CODIMENSION` (5.4.7, 8.5.6), and the image control
  statements `SYNC ALL`, `SYNC IMAGES`, `SYNC MEMORY`, `CRITICAL`, `LOCK`, and
  `UNLOCK` (11.6, 11.1.6): "coarrays are not supported".
* Defined derived-type input/output (12.6.4.8): the generic interfaces
  `INTERFACE READ(FORMATTED)`, `WRITE(FORMATTED)`, `READ(UNFORMATTED)`, and
  `WRITE(UNFORMATTED)`, and the `DT` edit descriptor (13.7.6): "defined
  derived-type input/output is not supported". The type-bound generic
  bindings are type-bound procedures.
* The intrinsic module procedures outside those implemented: "the
  ISO_C_BINDING procedure C_FUNLOC is not supported".
  - `ISO_C_BINDING` (18.2.3): `C_F_PROCPOINTER`, `C_FUNLOC`, and `C_SIZEOF`;
    `C_LOC`, `C_ASSOCIATED`, and `C_F_POINTER` are implemented.
  - `IEEE_EXCEPTIONS` (17.10): every procedure. Its flags are `INTEGER`
    constants; the types `IEEE_FLAG_TYPE`, `IEEE_MODES_TYPE`, and
    `IEEE_STATUS_TYPE` are not provided.
  - `IEEE_ARITHMETIC` (17.11): every procedure but `IEEE_IS_NAN`,
    `IEEE_IS_FINITE`, `IEEE_VALUE`, `IEEE_COPY_SIGN`, and the `IEEE_SUPPORT_`
    inquiries other than `IEEE_SUPPORT_ROUNDING` and `IEEE_SUPPORT_SUBNORMAL`.
    Its classes are `INTEGER` constants; the types `IEEE_CLASS_TYPE` and
    `IEEE_ROUND_TYPE` are not provided.
* The complex part designators `%RE` and `%IM` (9.4.4): "the complex part
  designator %RE is not supported". `REAL` and `AIMAG` give the parts.
* An I/O specifier outside these: "X= is not supported".
  - Data transfer: `UNIT=`, `FMT=`, `NML=`, `ADVANCE=` as a constant, `REC=`,
    `IOSTAT=`, `IOMSG=`, `ERR=`, `END=`, and the modes `BLANK=`, `DECIMAL=`,
    `DELIM=`, `PAD=`, `ROUND=`, `SIGN=`. `EOR=`, `SIZE=`, `POS=`,
    `ASYNCHRONOUS=`, and `ID=` are rejected.
  - `OPEN`: `UNIT=`, `NEWUNIT=`, `FILE=`, `STATUS=`, `FORM=`, `ACCESS=`,
    `ACTION=`, `POSITION=`, `RECL=`, the modes, `IOSTAT=`, `IOMSG=`, `ERR=`.
  - `CLOSE`: `UNIT=`, `STATUS=`, `IOSTAT=`, `IOMSG=`, `ERR=`.
  - `INQUIRE`: `UNIT=`, `FILE=`, `EXIST=`, `OPENED=`, `SIZE=`, `IOSTAT=`,
    `IOMSG=`, `ERR=`.
  - `BACKSPACE`, `ENDFILE`, `REWIND`, `FLUSH`: `UNIT=`, `IOSTAT=`, `IOMSG=`,
    `ERR=`.

### Processor-dependent behavior

* IOSTAT values (12.11.5): an error the operating system reports gives its
  `errno` and IOMSG its `strerror` text, as gfortran's do for OPEN. A failed
  OPEN reads "cannot open file '<name>': <reason>". The frontend's own
  conditions take gfortran's numbers: 5002 for a bad mode value or a re-OPEN
  that changes the connection, 5006 for a format error, 5007 for a transfer the
  connection's `ACTION=` excludes (12.5.6.4: "unit connected for reading only"
  or "for writing only"; gfortran's ENDFILE there gives 22), 5010 for a bad
  input value, 5011 for an integer input value outside its kind, 5014 when
  memory runs out or an output field needs more than the engine's limit, 5016
  for an input list longer than its record.
* List-directed and namelist input in the decimal mode COMMA separate values
  with a semicolon only (13.10.2): a comma between values is a bad value, IOSTAT
  5010, where gfortran 16 takes it as a value separator.
* A blank L input field is IOSTAT 5010; gfortran 16 reads on past the field.
* Stream errors (12.11.2): a WRITE, READ, FLUSH, CLOSE, ENDFILE, REWIND, or
  BACKSPACE whose stream reports an error is an error condition of the
  statement. gfortran 16 built with `-fno-backtrace` reports 0 for WRITE, FLUSH,
  and CLOSE past a file size limit and exits 0; with its default options its
  runtime takes SIGXFSZ and the program ends on the signal. PRINT and the `*`
  unit forms check their stream only with `IOSTAT=` or `ERR=`; without them an
  error can only end the program, and it comes out at the next statement on the
  unit that checks, at its CLOSE, or at termination, which 12.11.1 p1 leaves to
  the processor. Under `--interp` the streams write through, so a WRITE meets
  the error that a native unit's buffer defers to FLUSH, CLOSE, or termination.
* Termination (12.5.7.1 p6, 12.11.2 p2): normal termination closes each
  connected unit and flushes standard output. A failure there, such as standard
  output on a closed pipe with SIGPIPE ignored or a full device, is an error
  termination: exit status 2 and "Fortran runtime error: <reason>". gfortran 16
  exits 0 and the output is lost. Under ERROR STOP the failure is reported and
  the ERROR STOP code stays the exit status. An I/O condition that no specifier
  handles also exits with status 2 and "Fortran runtime error: <message>",
  without gfortran's source location.
* A transfer after the endfile record (12.8.3 p2, 12.3.4.4 p1) is not
  diagnosed: a READ ends the file again (IOSTAT -1) and a WRITE adds a record,
  where gfortran gives 5001.
* Sequential unformatted records (12.2.3) carry a four-byte length before and
  after, the default of gfortran and ifort. A record longer than 2147483647
  bytes, and a file of subrecords (a negative length), are error conditions,
  IOSTAT 1; gfortran writes and reads subrecords.
* ENDFILE, and the end a sequential WRITE gives a file (12.3.4.3 p4), cut only
  a regular file: on a device or a pipe the statement ends nothing and gives 0.
  gfortran 16's ENDFILE there gives 22, the EINVAL of its `ftruncate`.
* OPEN without `FILE=` of a status other than `'SCRATCH'` connects the unit to
  `fort.<unit>` in the current directory, as gfortran and ifort do (12.5.6.10
  leaves the file to the processor). A transfer on a unit that was never
  opened is an error condition, "unit not connected", where gfortran connects
  the unit to `fort.<unit>` on its first use (TODO(#2938)).
