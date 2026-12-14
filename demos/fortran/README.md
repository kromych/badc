# Popular Fortran libraries through badc's Fortran 90 frontend

`smoke.py` builds, archives (`badc --ar`), links, and numerically verifies five
upstream Fortran libraries through the opt-in Fortran frontend
(`--features fortran`) with `-O --verify-ssa` and no external Fortran compiler
or `libgfortran`:

- **Reference BLAS** (`Reference-LAPACK/lapack`, `BLAS/SRC` + `BLAS/TESTING`):
  all 169 Fortran 77/90 source files compiled into `libblas.a`, plus all 12
  official Netlib test suites (`sblat1..3`, `dblat1..3`, `cblat1..3`,
  `zblat1..3`).
- **Reference LAPACK** (`Reference-LAPACK/lapack`, `SRC` + `INSTALL`): 80
  transitive source files compiled into `liblapack.a` and linked against
  `libblas.a`, verifying `DGESV`, `ZGESV`, `DPOTRF`/`DPOTRS`, `DGEQRF`/`DORGQR`,
  `DSYEV`, and `DGESVD` (all residuals `< 1e-12`), plus mixed C17 + Fortran
  calling `dgemm_` and `dgesv_`.
- **MINPACK** (`fortran-lang/minpack`): full library archived into
  `libminpack.a`, plus all 5 upstream examples (`example_hybrd`,
  `example_hybrd1`, `example_lmdif1`, `example_lmder1`, `example_primes`) and
  all 6 official test suites (`test_chkder`, `test_hybrd`, `test_hybrj`,
  `test_lmder`, `test_lmdif`, `test_lmstr`).
- **FFTPACK** (`fortran-lang/fftpack`): all 59 source files (including 7 F2008
  submodules and `DO CONCURRENT` kernels) archived into `libfftpack.a`,
  verifying `zfft*`, `dfft*`, `dzfft*`, `dsint*`, `dcost*`, `dcosq*`, and
  modernized `fft`/`ifft`/`rfft`/`irfft`/`dct`/`idct`/`fftfreq`/`rfftfreq`/
  `fftshift`/`ifftshift`.
- **QUADPACK** (`jacobwilliams/quadpack`): `quadpack_double.F90` and
  `quadpack_single.F90` archived into `libquadpack.a`, plus both official
  82-benchmark quadrature test suites (`quadpack_tests_double`,
  `quadpack_tests_single`).

## Additional third-party projects checked

Beyond the five automated smoke suites above, the following upstream Fortran
projects were checked directly with `badc -O --verify-ssa`:

| Project | Compile (`-c`) | Link / run | Notes |
| --- | --- | --- | --- |
| [Reference LAPACK](https://github.com/Reference-LAPACK/lapack) (full tree) | 3,628 / 3,628 (100%) | Full `liblapack.a` (2,140 `SRC` objs) + `libblas.a` (169 objs) archive cleanly; smoke suite verifies BLAS + LAPACK drivers | 100% of `BLAS/SRC`, `SRC`, `DEPRECATED`, `INSTALL`, `MATGEN`, `EIG`, `LIN` |
| [Modern Minpack](https://github.com/fortran-lang/minpack) | 13 / 13 (100%) | 5/5 examples + 6/6 official tests pass | Includes `src/minpack_capi.f90` |
| [Legacy Minpack](https://github.com/scipy/scipy/tree/f797ac7721310c7bd98bae416be1bed9975b4203/scipy/optimize/minpack) | 23 / 23 (100%) | Object-level compile check (`-O --verify-ssa`) | Fixed-form `RECURSIVE` prefixes and implicit F77 dummy procedures |
| [dftatom](https://github.com/certik/dftatom) | 23 / 23 `src/`, 28 / 28 `tests/` (100%) | `libdftatom.a` + 23/23 default CTest programs pass (`rc=0`) | `conv_lda 1` and `conv_rlda 1` match NIST atomic energies to `< 1e-9` Hartree |
| [SNAP](https://github.com/lanl/SNAP) (serial `MPI=no OPENMP=no`, `-cpp`) | 27 / 27 (100%) | Links `gsnap` and runs `qasnap/sample/inp` (`rc=0`, `Success! Done in a SNAP!`) | Matches LANL reference `qasnap/sample/out` (`No. Outers= 4`, `No. Inners= 44`, `Dfmxo= 3.5528E-01`, exact 3D mid-plane flux table) |
| [SciPy](https://github.com/scipy/scipy) (`v1.12.0` Fortran packages; `main` has 2/2) | 405 / 405 (100%) | Object-level compile check (`-O --verify-ssa`) | 100% across all Fortran packages (`odepack`, `quadpack`, `dop`, `fitpack`, `linalg/src/id_dist`, `optimize/*`, `odrpack`, `sparse/linalg`, `special/*`, `stats/mvndst.f`, `io`) |
| [fastGPT](https://github.com/certik/fastGPT) (`src/`, `app/`, `tests/`) | 10 / 10 (100%) | Links all 5/5 executables; `driver::load_input` passes runtime check on `input` | Exercises F2018 assumed-rank `A(..)`, positional `NAMELIST` `READ`, and `ACCESS='stream'` I/O |
| [PRIMA](https://github.com/libprima/prima) (`fortran/`) | 55 / 55 modern + 50 / 50 classical (100%) | Links full library + all 10/10 solver examples (`bobyqa`, `cobyla`, `lincoa`, `newuoa`, `uobyqa`) pass (`rc=0`) | Exercises C `/* ... */` preprocessor comments, F2008 `STORAGE_SIZE`, and F2003 `NEW_LINE` |
| [POT3D](https://github.com/predsci/POT3D) (`src/`) | 2 / 2 (100% with `mpi`/`hdf5` interface stubs) | Object-level compile check (`-O --verify-ssa`) | Both `psi_io.f90` and `pot3d.F90` compile cleanly; full link requires external MPI and HDF5 libraries |
| [stdlib](https://github.com/fortran-lang/stdlib) (`stdlib-fpm` `src/`, `-cpp -I include`) | 40 / 40 pure non-OOP closure (100%; 40 / 202 total) | Object-level compile check (`-O --verify-ssa`) | All non-OOP modules compile cleanly; remaining 162/202 use or transitively `USE` 22 F2003 OOP modules (`CLASS`, `EXTENDS`, type-bound procedures, DTIO) |
| [fpm](https://github.com/fortran-lang/fpm) (`src/`, `-cpp`) | 6 / 6 pure non-OOP closure (100% with `shlex_module` stub; 6 / 57 total) | Object-level compile check (`-O --verify-ssa`) | All 6 pure non-OOP modules compile cleanly; remaining 51/57 use or transitively `USE` F2003 OOP modules |

## Running

```sh
cargo build --release --features "full fortran"
python3 demos/fortran/smoke.py
```

`smoke.py` fetches the four libraries at the commits
`scripts/vendor_deps/build_fortran_libs.py` pins, from the vendor-deps mirror
(`setup.py` fetches them and FCVS). Set `BADC=<path>` to override the `badc`
binary, or `FORTRAN_LIBS_DIR=<dir>` to build other checkouts. With a `badc`
built without `fortran`, `smoke.py` prints a skip and exits 0.
