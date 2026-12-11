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
   `IEEE_ARITHMETIC`), and typed HIR generation.
4. **Module interface files (`modfile.rs`)**: Deterministic ASCII `.mod` files
   tagged with `!BADC_F90_MOD v1` so they never collide with Modula-2 `.mod`
   sources or other compilers' `.mod` files. Serializes derived types, scalar
   and array `PARAMETER` constants, module variables, procedure signatures,
   generics, defined operators, assignments, and private host-association
   context for separately compiled F2008 `SUBMODULE`s; controlled by `-J <dir>`
   (output) and `-I <dir>` (search).
5. **SSA lowering (`irgen/`)**: Direct `SsaBuilder` lowering onto `Program`
   with source-line tracking (`InstSrc`) and debug variable metadata for the
   interactive playground debugger and gfortran-compatible ABI:
   - External symbols mangled lowercase with trailing `_`; module procedures
     and globals mangled `__<mod>_MOD_<name>`; `BIND(C, NAME="...")` uses the
     exact C symbol name.
   - Pass-by-reference default with `VALUE` pass-by-value; hidden trailing
     `i64` character lengths; copy-in/copy-out for non-contiguous array
     sections passed to explicit/assumed-size dummies.
   - `COMPLEX(4)` / `COMPLEX(8)` returned via host-ABI `AggDesc` HFA/SSE
     registers (or hidden out-pointer on Windows x64); `CHARACTER` functions
     use leading `(res_ptr, res_len)`; derived types, allocatable arrays, and
     automatic arrays use a leading hidden out-pointer.
   - W^X-safe static-link wrapper thunks for internal `CONTAINS` procedures
     passed as actual procedure arguments or assigned to procedure pointers.
   - Zero-dependency runtime helpers synthesized directly into SSA IR on demand
     (formatted/list-directed/internal-file I/O over `libc`, string compare and
     space-padded copy, power helpers, RNG) using `libc`/`libm` bindings only.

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

* `-x fortran|f90|f95|f03|f08|f77|fortran-free|fortran-fixed|f90-cpp-input|f03-cpp-input|f08-cpp-input|f77-cpp-input`:
  override language/form detection (including `-` for stdin).
* `-ffree-form`, `-ffixed-form`, `--fortran-form=free|fixed`: force source form.
* `-ffixed-line-length-none`, `-ffixed-line-length-0`, `-ffixed-line-length-<N>`:
  configure fixed-form line length (default 72).
* `-fdefault-real-8`, `-fdefault-integer-8`: promote default `REAL` or
  `INTEGER` kind to 8 bytes (`-fdefault-double-8` is accepted as a no-op).
* `-fimplicit-none`: require explicit declarations everywhere.
* `-cpp` / `-nocpp`: enable or disable C preprocessing explicitly.
* `-J <dir>` / `-I <dir>`: module `.mod` output and search directories.

## Third-party project compatibility

Measured with `badc -O --verify-ssa` (zero external Fortran runtime;
`libgfortran` is not linked):

| Project | Compile (`-c`) | Link / run | Notes |
| --- | --- | --- | --- |
| [Reference LAPACK](https://github.com/Reference-LAPACK/lapack) (`BLAS/SRC`, `SRC`, `DEPRECATED`, `INSTALL`, `TESTING`) | 3,628 / 3,628 (100%) | `libblas.a` (169 objs) + 12/12 Netlib BLAS suites (13,539 tests, 0 failures); full `liblapack.a` (2,140 `SRC` objs); `DGESV`, `ZGESV`, `DPOTRF`/`DPOTRS`, `DGEQRF`/`DORGQR`, `DSYEV`, `DGESVD` + mixed C17 pass | 100% of `BLAS/SRC` (169/169), `SRC` (2,140/2,140), `DEPRECATED` (44/44), `INSTALL` (29/29), `MATGEN` (74/74), `EIG` (387/387), `LIN` (785/785) |
| [Modern Minpack](https://github.com/fortran-lang/minpack) | 13 / 13 (100%) | `libminpack.a` + 5/5 examples + 6/6 official tests pass | Includes `src/minpack_capi.f90` |
| [Legacy Minpack](https://github.com/scipy/scipy/tree/f797ac7721310c7bd98bae416be1bed9975b4203/scipy/optimize/minpack) | 23 / 23 (100%) | Object-level compile check (`-O --verify-ssa`) | Fixed-form `RECURSIVE` prefixes and implicit F77 dummy procedures |
| [dftatom](https://github.com/certik/dftatom) | 23 / 23 `src/`, 28 / 28 `tests/` (100%) | `libdftatom.a` + 23/23 default CTest programs pass (`rc=0`) | Includes `lapack.f90`, `interpolation.f90`, `c_dftatom.f90`; `conv_lda 1` and `conv_rlda 1` match NIST energies to `< 1e-9` Hartree |
| [SNAP](https://github.com/lanl/SNAP) (`src/`, serial `MPI=no OPENMP=no`, `-cpp`) | 27 / 27 (100%) | Links `gsnap` and runs `qasnap/sample/inp` (`rc=0`, `Success! Done in a SNAP!`) | Matches LANL reference `qasnap/sample/out` (`No. Outers= 4`, `No. Inners= 44`, `Dfmxo= 3.5528E-01`, exact 3D mid-plane flux table) |
| [SciPy](https://github.com/scipy/scipy) (`v1.12.0` Fortran packages; `main` has 2/2 remaining Fortran files) | 405 / 405 (100%) | Object-level compile check (`-O --verify-ssa`) | 100% across `odepack`, `quadpack`, `dop`, `fitpack`, `linalg/src/id_dist`, `optimize/{minpack,minpack2,cobyla,lbfgsb_src,slsqp}`, `odrpack`, `sparse/linalg` (ARPACK+PROPACK), `special/{amos,cdflib,mach,specfun}`, `stats/mvndst.f`, `io` |
| [fastGPT](https://github.com/certik/fastGPT) (`src/`, `app/`, `tests/`) | 10 / 10 (100%) | Links all 5/5 executables (`app/gpt2`, `app/chatgpt2`, `tests/test_*`); `driver::load_input` passes runtime check on `input` | Exercises F2018 assumed-rank `A(..)`, positional `NAMELIST` `READ`, and `ACCESS='stream'` I/O |
| [PRIMA](https://github.com/libprima/prima) (`fortran/`) | 55 / 55 modern + 50 / 50 classical (100%) | Links full library + all 10/10 solver examples (`bobyqa`, `cobyla`, `lincoa`, `newuoa`, `uobyqa`) pass (`rc=0`) | Exercises C `/* ... */` preprocessor comments, F2008 `STORAGE_SIZE`, and F2003 `NEW_LINE` |
| [POT3D](https://github.com/predsci/POT3D) (`src/`) | 2 / 2 (100% with `mpi`/`hdf5` interface stubs) | Object-level compile check (`-O --verify-ssa`) | Both `psi_io.f90` and `pot3d.F90` compile cleanly (`FLUSH`, `NAMELIST`, `COMPILER_VERSION`/`COMPILER_OPTIONS`); full link requires external MPI and HDF5 libraries |
| [stdlib](https://github.com/fortran-lang/stdlib) (`stdlib-fpm` pre-expanded `src/`, `-cpp -I include`) | 40 / 40 pure non-OOP closure (100%; 40 / 202 total) | Object-level compile check (`-O --verify-ssa`) | All non-OOP modules (including `stdlib_hash_*`, `stdlib_quadrature_gauss`, `stdlib_specialfunctions_legendre`, `stdlib_blas*`, `stdlib_lapack_extended*`, `stdlib_io_mm`, `stdlib_io_npy`) compile; remaining 162/202 use or transitively `USE` 22 F2003 OOP modules (`CLASS`, `EXTENDS`, type-bound procedures, DTIO) |
| [fpm](https://github.com/fortran-lang/fpm) (`src/`, `-cpp`) | 6 / 6 pure non-OOP closure (100% with `shlex_module` stub; 6 / 57 total) | Object-level compile check (`-O --verify-ssa`) | `fpm_strings.f90`, `fpm/error.F90`, `fpm_environment.f90`, `fpm_os.F90`, `fpm_filesystem.F90`, `fpm_pkg_config.f90` compile (`FLUSH`, `NEW_LINE`, `STOP QUIET`, `EXECUTE_COMMAND_LINE`, `IS_IOSTAT_EOR`); remaining 51/57 use or transitively `USE` F2003 OOP modules |
| [FFTPACK](https://github.com/fortran-lang/fftpack) | 59 / 59 (100%) | `libfftpack.a` + F77 & F90/F2008 FFT/RFFT/DCT/shift checks pass | Exercises 7 F2008 submodules and `DO CONCURRENT` kernels |
| [QUADPACK](https://github.com/jacobwilliams/quadpack) | 4 / 4 (100%) | `libquadpack.a` + double (82 cases) and single (82 cases) suites pass | 0 failures |

See [`demos/fortran/README.md`](../../demos/fortran/README.md) for the automated
smoke suite.

## Limits

* Object-oriented Fortran 2003 features (`EXTENDS`, `ABSTRACT`, `CLASS(*)`,
  type-bound procedures, dynamic dispatch, derived-type I/O) and parameterized
  derived types are not implemented.
* Fortran 2003/2008/2018 constructs not yet implemented include `ENUM`,
  `SELECT RANK`, coarrays, and `ASYNC` I/O.
* Direct-access record I/O and complex `FORMAT` edit descriptors beyond
  `I`/`F`/`E`/`D`/`G`/`ES`/`EN`/`L`/`A`/`X`/`T`/`/`/`P` and repeat groups
  are partial.
* `REAL(16)` (quad precision) maps to IEEE 754 `f64` (`real128 = 8`).
* Per-statement DWARF line tables (`-g`) are not emitted for native Fortran
  objects yet (source-line tracking and typed variable inspection are wired for
  the SSA interpreter and playground debugger).
* Internal `CONTAINS` procedures passed as direct call arguments save and
  restore their static-link slot across re-entrant calls; closures escaped into
  long-lived procedure pointers share a per-procedure static-link slot.
