# Modula-2 sources through badc's Modula-2 front end

`smoke.py` runs two bodies of Modula-2 code through the opt-in Modula-2
front end (`--features modula2`) and fails when a file listed in
`expected/<host>.txt` misses what its suite expects:

- gcc 14.2.0's gm2 testsuite (`gcc/testsuite/gm2`) and the PIM and ISO
  libraries gm2 ships (`gm2-libs`, `gm2-libs-iso`);
- the Amsterdam Compiler Kit 6.0pre5's Modula-2 library (`lang/m2/libm2`)
  and test programs (`lang/m2/test`).

The smoke runs `setup.py` first, which fetches both, with gcc 14.2.0's
gm2 run-time library `libgm2`, sha256-checked, as packed subsets from the
vendor-deps mirror (`scripts/vendor_deps/build_m2_subset.py` packs them)
into `src/`.

```sh
cargo build --release --features "full modula2"
python3 demos/modula2/smoke.py          # BADC=<path> picks another badc
python3 demos/modula2/smoke.py --record # writes expected/<host>.txt
```

Each check gives each file a verdict, whether it does what the suite
expects:

| Kind | Expected |
|---|---|
| `lib` | an implementation module compiles with `badc -c`, its definition modules found through `-I` |
| `syntax` | a program the suite expects to compile passes `-fsyntax-only` |
| `refuse` | a program the suite expects to be rejected is refused under `-Werror` |
| `run` | a program the suite expects to run exits 0 under `--jit` within 30 s; a module its directory's `.exp` only compiles to an object, as `pim/run/pass` `sys.mod` and `constdef.mod`, compiles with `-c` |

`pim/run/pass` also executes five implementation modules with matching
definitions. The smoke supplies a program that imports each module so its
initialization and finalization run under `--jit`. A nonzero exit during
initialization fails the check.

The smoke runs `badc -x c -E -P` on `iso/pass/realbitscast.mod`, which uses
the `-fcpp` option in `iso-pass.exp`, and on ACK's `Terminal.mod`, which
starts with `#`. It keeps the original directory on the module search path.
For ACK, it also copies the definition files into a temporary include
directory under their declared module names. This restores the truncated
names `Conversions`, `RealConversions` and `TableHandler` and lets the syntax
checks use ACK's library interfaces without building their implementations.

gm2's testsuite has no `.exp` for `run/pass`, so gm2 runs none of its
programs, and two of them expect what their sources contradict:
`line.mod` checks `__LINE__` for 11 on its line 27, and `testparam.mod`
checks `HIGH` of a 20-element array for 20, where its `pim/run/pass` copy
checks for 19. badc gives 27 and 19, and both miss.

The gm2 libraries are compiled in the plain dialects and in the gm2
dialects (`--m2-dialect=gm2-iso`, `gm2-pim`). The `gm2-libs-iso@gm2` check
also passes `-fextended-opaque`, as libgm2 does when building `libm2iso`.
Each library check searches its own directory first, then the other
library for shared definitions. For example, PIM's `RTint.mod` imports
`RTco.def` from the ISO library. Compiling that object needs only the
definition, so it works without libgm2's C++ implementation of `RTco`.
The testsuite runs in the gm2 dialect of its directory, and ACK's
sources in PIM. Each file's key
is its check's name and its path under the check's directory, and
`expected/<host>.txt`, `<host>` the badc target of the machine, lists the
keys that pass there, one per line, sorted. A listed file that misses fails
the smoke and is named; a file that passes and is not listed is printed as
newly passing, and the commit that made it pass adds it; a host without a
list fails the smoke. A file that passed in over half the 30 s limit is printed,
so a verdict the host's load decides is visible. The smoke prints each
check's passed/total. `--record` writes the host's list from the run. A
failed fetch, or a badc built without `modula2`, fails it.

## gm2's PIM library and libgm2

The gm2-pim testsuite checks other than `refuse` run once more as
`<check>@gm2-libs`, with gm2's PIM library (`-I m2/gm2-libs`) ahead of
badc's bundled modules. `extensions/pass@gm2-libs` explicitly supplies
gm2's `libc.def` so that `SysStorage` can import the allocator. The ordinary
`extensions/pass` check uses the fixture's `libc.def`, which declares just
`write` and `exit`.

That library imports definition modules that
libgm2 implements in C++ (`errno`, `termios`, `wrapc`, `SysExceptions`,
`ldtoa`, `dtoa`). `libgm2.py` builds those files with the host's C++
compiler -- `$CXX`, else `c++`, `clang++` or `g++`; on Windows MSVC's cl,
found as `demos/_win_kits.py` finds it -- with `libgm2/config.h` in place
of configure's results, and links each run program with them and with a
generated bridge (`python3 demos/modula2/libgm2.py --bridge`). badc binds a
procedure of a plain definition module to `<module>__<procedure>`, where
libgm2 defines `m2pim_<module>_<procedure>`; the bridge forwards every
procedure of the modules the programs reach, typed from its definition
module, and a program that calls one the bridge cannot type fails to link
with the procedure named.

A run program is not run, and its key is not judged, when:

- no C++ compiler builds the helpers on the host;
- it reaches, by its imports at any depth, a module libgm2 implements only
  with a header the host lacks: `termios`, which needs `<termios.h>`, on
  Windows. gm2's `IO` imports it, and 41 of the 182 run programs reach it.

The summary counts and names those keys with the reason. A run program
that leaves a procedure of a definition module without an implementation
module undefined fails the smoke. `$BADC_M2_REQUIRE_LIBGM2=1` makes helpers
that are not built a failure; the gate's lanes (Apple clang on macOS, g++
on Linux, cl on Windows) and CI's frontends runners set it.

## gm2's ISO library

The ISO run checks keep the bundled modules. With gm2's ISO library,
13 programs reach `RTco`, whose libgm2 implementation includes libgcc's
`gthr.h`, absent from the archive. They are `except2`, `except4`, `except5`,
`except7` and `except8` in `iso/run/pass`, and `arraycons`, `arraycons2`,
`exceptiontest`, `intconv`, `raise`, `raise2`, `tiny2` and `tiny3` in
`isolib/run/pass`.

The eight programs that reached the opaque channel types in `IOLink.mod`
pass `-fsyntax-only` with `--m2-dialect=gm2-iso -fextended-opaque` over
gm2's ISO library. They are `adraddress`, `hello`, `int8field`, `simplelarge`,
`testclock` and `testclock2` in `iso/run/pass`, and `hello` and `insert`
in `isolib/run/pass`.
