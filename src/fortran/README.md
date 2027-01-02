# Fortran 90 frontend (`badc::fortran`)

The Fortran frontend compiles ISO Fortran 90 and 95, Fortran 77 fixed form,
and the Fortran 2003, 2008, and 2018 features under
[Compatibility](#compatibility) directly onto `badc`'s SSA IR (`Program` and
`FunctionSsa`) with no C intermediate. Compiled programs run under the
interpreter (`--interp`) or host JIT (`--jit`). The SSA optimizer
(`-O --verify-ssa`) works for the five native targets (`macos-aarch64`,
`linux-x64`, `linux-aarch64`, `windows-x64`, `windows-arm64`) and for
[WebAssembly](../../doc/native-compilation.md#webassembly-and-wasi).
For programs that use Fortran I/O, choose `wasm32-wasi` or `wasm64-wasi`
to link the bundled C library. No target requires `libgfortran`.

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
3. **Semantic analyzer (`types.rs`, `kinds.rs`, `arith.rs`, `hir.rs`,
   `sema/`)**: Implicit typing, the supported kinds, the default kinds, and
   the `ISO_C_BINDING` kinds from the C frontend's data model of the target,
   constant folding with the run-time arithmetic of `arith.rs` (inquiry
   intrinsics including `STORAGE_SIZE`, `RANK`, `NEW_LINE`, `TRANSFER`,
   `COMPILER_VERSION`/`COMPILER_OPTIONS`, elemental folding over `PARAMETER`
   arrays, `RESHAPE`, `SELECTED_INT_KIND`/`SELECTED_REAL_KIND`), overload and defined-operator resolution,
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
   - One loop nest for an array expression of elementwise operations, intrinsics,
     and elemental functions, which stores each element in the assigned variable.
     An allocatable one keeps its storage if it has the shape. The value goes to a
     temporary array first if a store could change what the loop reads later
     (F2018 10.2.1.3): other elements of the variable, pointers and targets, the
     members of `EQUIVALENCE` and `COMMON`, and what an elemental function can read
     by another name. A `.mod` file has the word `OWN` with a variable that no other
     name reaches.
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
badc -O --target=wasm32-wasi hello.f90 -o hello.wasm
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
* `-fdefault-real-8`, `-fdefault-integer-8`: promote default `REAL` and
  `COMPLEX`, or default `INTEGER` and `LOGICAL`, to kind 8, which the
  specific intrinsic names follow (`-fdefault-double-8` is accepted as a
  no-op).
* `-fimplicit-none`: require explicit declarations everywhere.
* `-cpp` / `-nocpp`: enable or disable C preprocessing explicitly.
* `-J <dir>` / `-I <dir>`: module `.mod` output and search directories.

## Compatibility

What the frontend accepts and how it relates to gfortran 16. The exceptions
are listed under [Deviations from the standard](#deviations-from-the-standard).

### Source forms

* Free form: `.f90`, `.f95`, `.f03`, `.f08`. Fixed form: `.f`, `.for`, `.f77`,
  `.ftn`, 72 columns unless `-ffixed-line-length-*` says otherwise, with
  tab-formatted lines and Hollerith constants. The uppercase extensions are
  preprocessed first, as gfortran's are; `-x`, `-ffree-form`, and
  `-ffixed-form` override the extension.

### Language

* Fortran 90 and 95, and the Fortran 77 constructs they keep or mark
  obsolescent: `COMMON`, `EQUIVALENCE`, `ENTRY`, statement functions,
  alternate returns, arithmetic `IF`, and assigned and computed `GOTO`.
* From Fortran 2003: `ISO_C_BINDING` with `BIND(C)` and `VALUE`, procedure
  pointers and `PROCEDURE` declarations, `ABSTRACT INTERFACE` and `IMPORT`,
  `ASSOCIATE`, allocatable components, dummy arguments, and results, with
  reallocation on assignment, deferred-length `CHARACTER`, `ALLOCATE` with
  `SOURCE=` and a type specification, `MOVE_ALLOC`, `VOLATILE`, `[...]` array
  constructors, stream access, `IOMSG=`, the `DECIMAL=`, `ROUND=`, and `SIGN=`
  modes, `ISO_FORTRAN_ENV`, and the part of `IEEE_ARITHMETIC` the deviations
  name.
* From Fortran 2008: `SUBMODULE`, `BLOCK`, `DO CONCURRENT`, `CONTIGUOUS`,
  implied-shape `PARAMETER` arrays, `ALLOCATE` with `MOLD=`, `NEWUNIT=`,
  `ERROR STOP`, `EXIT` from a named construct, pointer initialization,
  `IMPURE ELEMENTAL`, internal procedures as actual arguments and pointer
  targets, and the unlimited format item `*(...)`.
* From Fortran 2018: assumed-rank dummy arguments `A(..)`, `STOP` and
  `ERROR STOP` with a variable code and `QUIET=`, `IMPLICIT NONE (TYPE,
  EXTERNAL)`, and the `EX` edit descriptor, which gfortran 16 does not take.

### Intrinsic procedures

* Every Fortran 90 and 95 intrinsic procedure, with the Fortran 77 specific
  names (`DSQRT`, `CDABS`, `AMAX1`, ...).
* From Fortran 2003 and 2008: `COMMAND_ARGUMENT_COUNT`,
  `GET_COMMAND_ARGUMENT`, `GET_ENVIRONMENT_VARIABLE`, `EXECUTE_COMMAND_LINE`,
  `IS_IOSTAT_END`, `IS_IOSTAT_EOR`, `NEW_LINE`, `STORAGE_SIZE`, `HYPOT`, `ERF`,
  `ERFC`, `GAMMA`, `LOG_GAMMA`, `LEADZ`, `TRAILZ`, `POPCNT`, `SHIFTL`,
  `SHIFTR`, `SHIFTA`, `COMPILER_VERSION`, and `COMPILER_OPTIONS`; from
  Fortran 2018, `RANK`.
* gfortran's `ISNAN`, `IARGC`, `GETARG`, `GETENV`, `ETIME`, `DFLOAT`, and
  `DREAL`.

### Input and output

* Formatted, list-directed, namelist, and unformatted transfers over
  sequential, direct (`REC=`), and stream access, and internal files. Units 5
  and 6 are standard input and output, and unit 0 is standard error, as in
  gfortran.
* The edit descriptors `I`, `B`, `O`, `Z`, `F`, `E`, `EN`, `ES`, `EX`, `D`,
  `G` (with `G0`), `L`, `A`, character strings and `H`, and the controls `P`,
  `X`, `T`, `TL`, `TR`, `/`, `:`, `S`, `SP`, `SS`, `BN`, `BZ`, `RU`, `RD`,
  `RZ`, `RN`, `RC`, `RP`, `DC`, and `DP`.
* List-directed and namelist output take gfortran's layout, and sequential
  unformatted records gfortran's record markers, so each compiler reads the
  other's unformatted files. `scripts/fortran_format_diff.py`,
  `scripts/fortran_input_diff.py`, and `scripts/fortran_unformatted_interop.py`
  compare them with gfortran's.

### gfortran

* The options under [Fortran-specific options](#fortran-specific-options) are
  gfortran's. Other gfortran options are refused as unknown, among them
  `-std=f2008`, `-fcheck=`, `-fopenmp`, `-frecursive`, `-fbackslash`,
  `-fno-range-check`, and `-ffree-line-length-*` (TODO(#3025)).
* Procedures follow gfortran's ABI, so an object gfortran compiled links into
  a badc program when it makes no call into libgfortran, which badc does not
  provide. Module files are badc's own: a module only gfortran compiled is
  "cannot find module".

### Targets and run modes

* The five native targets, the interpreter (`--interp`), and the JIT
  (`--jit`), at `-O0` and `-O`; `-g` gives line tables and variable locations
  as for C.

### Libraries

* [`demos/fortran`](../../demos/fortran/README.md) builds Reference BLAS and
  LAPACK, MINPACK, FFTPACK, and QUADPACK at `-O --verify-ssa` and runs their
  tests, on every platform of the pre-push gate, and lists the further
  projects the frontend was measured against.

## Limits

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
  - `ISO_C_BINDING` (18.2.3): `C_F_PROCPOINTER`, `C_FUNLOC`, and `C_SIZEOF`
    (TODO(#2724)); `C_LOC`, `C_ASSOCIATED`, and `C_F_POINTER` are
    implemented.
  - `IEEE_EXCEPTIONS` (17.10): every procedure. Its flags are `INTEGER`
    constants; the types `IEEE_FLAG_TYPE`, `IEEE_MODES_TYPE`, and
    `IEEE_STATUS_TYPE` are not provided.
  - `IEEE_ARITHMETIC` (17.11): every procedure but `IEEE_IS_NAN`,
    `IEEE_IS_FINITE`, `IEEE_VALUE`, `IEEE_COPY_SIGN`, and the `IEEE_SUPPORT_`
    inquiries other than `IEEE_SUPPORT_ROUNDING` and `IEEE_SUPPORT_SUBNORMAL`.
    Its classes are `INTEGER` constants; the types `IEEE_CLASS_TYPE` and
    `IEEE_ROUND_TYPE` are not provided.
* The complex part designators `%RE` and `%IM` (9.4.4): "the complex part
  designator %RE is not supported". `REAL` and `AIMAG` give the parts
  (TODO(#2906)).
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

These are compile-time errors that do not name the construct, such as
"expected attribute specifier before `::`"; gfortran 16 compiles all but one
(TODO(#3023)):

* The `PROTECTED` and `ASYNCHRONOUS` attributes (8.5.15, 8.5.4).
* The `GENERIC` statement (15.4.3.3).
* The `NON_RECURSIVE` prefix (15.6.2.1), which gfortran 16 refuses too.
* Procedure pointer components, `PROCEDURE(f), POINTER, NOPASS :: p` in a type
  definition (7.5.4.1).
* Pointer assignment with bounds remapping, `q(1:2, 1:2) => a` (10.2.2.3):
  "left-hand side of pointer assignment must be a modifiable POINTER".
* The locality specifications of `DO CONCURRENT`, `LOCAL(t)` and the others
  (11.1.7.2).
* The `WAIT` statement (12.7.2) and `INQUIRE(IOLENGTH=)` (12.10.3).

These constant expressions (10.1.12) are "PARAMETER `a` initializer is not a
constant expression"; gfortran 16 evaluates them:

* A reference to an intrinsic function other than `KIND`, the numeric
  inquiries, `SELECTED_INT_KIND`, `SELECTED_REAL_KIND`, `LEN`, `LEN_TRIM`,
  `TRIM`, `REPEAT`, `ICHAR`, `IACHAR`, `CHAR`, `ACHAR`, the type conversions,
  `ABS`, `SQRT` of a `REAL`, `EXP`, `LOG`, `LOG10`, `SIN`, `COS`, `TAN`,
  `ASIN`, `ACOS`, `ATAN`, `ATAN2`, `MAX`, `MIN`, `MOD`, `MODULO`, `SIGN`,
  `IAND`, `IOR`, `IEOR`, `NOT`, `ISHFT`, `MERGE`, `RESHAPE`, `TRANSFER`, and
  `SIZE`: `ibset(0, 3)`, where gfortran 16 gives 8 (TODO(#2725)), and `SINH`,
  `AINT`, `DIM`, `BTEST`, `INDEX`, `SUM`, `LBOUND`, `LOGICAL`, and `SQRT` of a
  `COMPLEX`, among 50 of 54 references probed.
* An array section or vector subscript of a named constant: `a(4:0:-2)`,
  `m(2,:)`, `s(:)(4:5)`, and `a([3,1])`.
* An expression that takes more than 262144 evaluation steps, such as a
  30000-element implied-DO array constructor; the name it would define is then
  undeclared. gfortran 16 accepts up to 65535 elements.

These are errors whose message names another cause; gfortran 16 accepts them:

* `SELECTED_INT_KIND` and `SELECTED_REAL_KIND` with a nonconstant argument
  (16.9): "invalid arguments for inquiry intrinsic".
* `COMPLEX` arguments of `TAN`, `SINH`, `COSH`, `TANH`, `ASIN`, `ACOS`, and
  `ATAN` (16.9): "`tan` requires a REAL argument".
* In fixed form, blanks inside a keyword or a name (6.3.3.2): `I F (J .E Q.
  3)` is "unrecognized statement starting with `i`", and `DOUBLE PRECISION
  TOTAL SUM` is "unexpected trailing token".

The intrinsic procedures outside those under
[Intrinsic procedures](#intrinsic-procedures) are not provided (16.9), among
them `ACOSH`, `ASINH`, `ATANH`, `ATAN` with two arguments, `BESSEL_J0` and the
other Bessel functions, `BGE`, `BGT`, `BLE`, `BLT`, `DSHIFTL`, `DSHIFTR`,
`ERFC_SCALED`, `FINDLOC`, `GET_COMMAND`, `IALL`, `IANY`, `IPARITY`,
`IS_CONTIGUOUS`, `MASKL`, `MASKR`, `MERGE_BITS`, `NORM2`, `OUT_OF_RANGE`,
`PARITY`, `POPPAR`, `RANDOM_INIT`, `REDUCE`, `SELECTED_CHAR_KIND`, and the
coarray, atomic, and collective procedures. A reference to one is a reference
to an external procedure of the name: "undeclared function `acosh`" under
`IMPLICIT NONE`, otherwise "undefined reference to `acosh_`" at link time.
`ATAN` with two arguments is "too many arguments in `atan`" (TODO(#3024)).

### Not diagnosed

* An integer literal constant outside its kind (7.4.3.1): `2147483648` is
  `INTEGER(8)`, and `3000000000_4` wraps to -1294967296. gfortran 16 reports
  "Integer too big for its kind".
* An invalid operation in a constant expression (10.1.12): `sqrt(-1.0)` is a
  NaN, `huge(1) + 1` wraps, `log(0.0)` is -Infinity, and `int(1.0e20)` is -1;
  `1 / 0` is "not a constant expression". gfortran 16 reports each.
* An array constructor without a type-spec whose items differ in type, kind,
  or length (C7110): `[1, 2.5]` and `['ab', 'cde']` are promoted. gfortran 16
  rejects them.
* A `USE ... ONLY` list may name an entity the module does not have (14.2.2):
  the name is ignored. gfortran 16 reports "Symbol 'c_bogus' referenced at (1)
  not found" (TODO(#2720)).

### Debug information

Not governed by the standard; gfortran 16 is the reference.

* A procedure's DWARF `DW_AT_name` is its symbol, `____fortran_main_int_fib`
  for the internal function `fib` of the main program, where gfortran names it
  `fib` (TODO(#2726)).
* Line rows carry column 0 (TODO(#2759)).

### Processor-dependent behavior and differences from gfortran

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
* The kinds (7.4): `INTEGER` and `LOGICAL` 1, 2, 4, and 8, `REAL` and
  `COMPLEX` 4 and 8, and `CHARACTER` 1. Another kind value is "unsupported
  REAL kind (16)". `REAL128` is -1, and `SELECTED_INT_KIND(19)` and
  `SELECTED_REAL_KIND(30)` are -1. gfortran 16 also has `INTEGER(16)` and
  the binary128 `REAL(16)`, and on x86-64 the 80-bit `REAL(10)`.
* The `ISO_C_BINDING` kinds (18.2.2) are the sizes of the C types on the
  target: `C_LONG` is 4 on Windows and wasm32; `C_SIZE_T`, `C_INTPTR_T`, and
  `C_PTRDIFF_T` are 4 on wasm32; `C_INT_FAST16_T` is 2 on macOS, 4 on Windows
  and wasm32, and 8 on Linux. `C_LONG_DOUBLE` and `C_LONG_DOUBLE_COMPLEX` are
  -3 on Linux and WebAssembly, where `long double` has the precision and range
  of no `REAL` kind; gfortran's are 10 on x86-64 and 16 on aarch64.
* An elementary function in a constant expression (10.1.12) folds with badc's
  own libm port, and at run time calls the platform libm; neither is correctly
  rounded. Under `-O` a call whose arguments the optimizer finds to be constant
  is its correctly rounded value. Of 360 references to `SIN`, `COS`, `TAN`,
  `EXP`, `LOG`, `LOG10`, `ASIN`, `ACOS`, and `ATAN` of `REAL(8)` arguments, 27
  fold to other bits than run time gives on macOS arm64; gfortran 16 folds them
  correctly rounded and differs from its run time in 18. Arithmetic,
  conversions, `MOD`, `MODULO`, `MAX`, and `MIN` fold to the run-time bits.
* List-directed and namelist input in the decimal mode COMMA separate values
  with a semicolon or blanks (13.10.2), and a comma is the decimal symbol: of
  `1 , 2` read into two reals the lone comma is a bad value, IOSTAT 5010, and
  of `1 ,2` the second value is 0.2. gfortran 16 takes the comma after a blank
  as a value separator, so the second value of both is null and IOSTAT 0.
* A blank L input field (13.7.3) is IOSTAT 5010. gfortran 16 reads on past the
  field, and past the end of an internal file, to the first nonblank byte:
  `read(t(1:2), '(L2)')` of `t = '   T    '` gives T and IOSTAT 0.
* Real input is correctly rounded by the rounding mode (13.7.2.3.8), RC away
  from zero on a tie. gfortran 16 rounds a tie to even under RC, and rounds
  other fields otherwise than the mode gives in 1 of the 2000 cases of
  `scripts/fortran_input_diff.py` at seed 1. A field with an exponent of 10000
  or more takes the value the mode gives, an infinity, `HUGE`, or zero;
  gfortran 16 refuses it, IOSTAT 5010.
* Real output under RU and RD (13.7.2.3.8) gives the nearest value of the
  field above or below: `RU,F6.2` of 4.9d-23 is 0.01. gfortran 16 prints 0.00
  for a value that far below the field's last digit.
* `Zw.0` and `Ow.0` output (13.7.2.4) is blank only for a zero value: `Z20.0`
  of 1.5d0 is `3FF8000000000000`. gfortran 16 prints blanks for every real(8)
  value.
* `EN` output (13.7.2.3.4) of a value just below a power of ten has the digits
  of the value: `EN26.14` of the real(4) value 999.99993896484375 is
  `999.99993896484375E+00`, where gfortran 16 prints
  `999.99993896484400E+00`.
* A real(4) signaling NaN is quiet once a variable holds it, as the IR carries
  a real(4) value as binary64: `Z9` (13.7.2.4) of `FF8E176F` prints
  `FFCE176F`, where gfortran 16 prints `FF8E176F`.
* A namelist WRITE to an internal file ends at the record a value overflows
  (12.11.2), IOSTAT -2, and leaves the later records as they were. gfortran 16
  writes on into the later records, leaving out the values, with the same
  IOSTAT.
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
