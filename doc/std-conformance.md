# Standard conformance

badc implements C17 (ISO/IEC 9899:2018, C11 with its corrections). Without
`-std=` it compiles C17: `__STDC_VERSION__` is `201710L`. `-std=` selects C90,
C99, or C11 instead, or C23, of which badc implements part. Where this document
says nothing, badc follows C17. It records:

- the implementation-defined choices badc makes;
- the divergences, where badc departs from C17, or from gcc and clang where
  the standard leaves the choice open;
- the C11 features badc implements, and its extensions: C23 features, POSIX
  interfaces, and the GCC, MSVC, and badc-specific ones.

## Contents

- [Implementation-defined choices](#implementation-defined-choices)
  - [Types and sizes](#types-and-sizes)
  - [`long double`](#long-double)
  - [Accesses to volatile objects](#accesses-to-volatile-objects)
  - [Floating-point contraction](#floating-point-contraction)
  - [`_Atomic` objects](#_atomic-objects)
  - [Standard predefined macros](#standard-predefined-macros)
  - [Translation and the library](#translation-and-the-library)
- [Divergences](#divergences)
  - [Features not implemented](#features-not-implemented)
  - [An inline definition serves the calls of its unit](#an-inline-definition-serves-the-calls-of-its-unit)
  - [gcc options badc does not implement are refused](#gcc-options-badc-does-not-implement-are-refused)
  - [ELF imports take their versions from a pinned manifest](#elf-imports-take-their-versions-from-a-pinned-manifest)
  - [Argument passing the ABI documents leave open](#argument-passing-the-abi-documents-leave-open)
- [Command-line compatibility](#command-line-compatibility)
- [Extensions implemented](#extensions-implemented)
  - [C11 and C23](#c11-and-c23)
  - [POSIX](#posix)
  - [GCC](#gcc)
  - [Intrinsic headers](#intrinsic-headers)
  - [MSVC](#msvc)
  - [badc-specific](#badc-specific)
- [Roadmap](#roadmap)

## Implementation-defined choices

### Types and sizes

Each target follows its platform ABI: LP64 on macOS, Linux, `wasm64`, and
`wasm64-wasi`, LLP64 on Windows, and ILP32 on `wasm32` and `wasm32-wasi`
(C99 6.2.5, 6.7.2). Sizes are in bytes, and the `__SIZEOF_*__` predefines
report the same values.

| type          | macos-aarch64 | linux-x64 | linux-aarch64    | windows-x64, windows-arm64 | wasm32, wasm32-wasi | wasm64, wasm64-wasi |
|---------------|---------------|-----------|------------------|----------------------------|---------------------|---------------------|
| `char`        | 1, signed     | 1, signed | 1, unsigned      | 1, signed                  | 1, signed           | 1, signed           |
| `short`       | 2             | 2         | 2                | 2                          | 2                   | 2                   |
| `int`         | 4             | 4         | 4                | 4                          | 4                   | 4                   |
| `long`        | 8             | 8         | 8                | 4                          | 4                   | 8                   |
| `long long`   | 8             | 8         | 8                | 8                          | 8                   | 8                   |
| pointer       | 8             | 8         | 8                | 8                          | 4                   | 8                   |
| `float`       | 4             | 4         | 4                | 4                          | 4                   | 4                   |
| `double`      | 8             | 8         | 8                | 8                          | 8                   | 8                   |
| `long double` | 8             | 16        | 16               | 8                          | 16                  | 16                  |
| `wchar_t`     | 4, `int`      | 4, `int`  | 4, `unsigned int`| 2, `unsigned short`        | 4, `int`            | 4, `int`            |

The signedness of plain `char` (C99 6.2.5p15) follows the platform C ABI.
`__CHAR_UNSIGNED__` is defined where `char` is unsigned, and the signedness
decides how a `char` value widens. `-funsigned-char` and `-fsigned-char`
override it. `-fshort-wchar` makes `wchar_t` a 2-byte `unsigned short`, as in
gcc.

Byte order is little-endian on every target: `__BYTE_ORDER__` is
`__ORDER_LITTLE_ENDIAN__` and `__LITTLE_ENDIAN__` is defined.

### `long double`

`long double` is stored in the format of the target ABI; C99 6.2.5p10 allows
any format at least as wide as `double`. `sizeof`, `_Alignof`, struct offsets,
array stride, static initializers, `<float.h>`, and the `__LDBL_*` and
`__SIZEOF_LONG_DOUBLE__` predefines all follow it:

| target                                    | format              | size / align |
|-------------------------------------------|---------------------|--------------|
| linux-x64                                 | x87 80-bit extended | 16 / 16      |
| linux-aarch64, the WebAssembly targets    | IEEE binary128      | 16 / 16      |
| macos-aarch64, windows-x64, windows-arm64 | IEEE binary64       | 8 / 8        |

An object has the platform's layout and encoding, so a struct, an array, or a
`.data` object shared with code built by the platform toolchain agrees byte for
byte. A floating constant with the `L` suffix rounds once from its digits to
the format, in a static initializer and in code alike.

A `long double` value is held in its format, and each operation rounds once
in the dynamic rounding direction. On linux-aarch64 arithmetic, comparisons,
and conversions call libgcc's binary128 (TF) routines (`__addtf3`, `__lttf2`,
`__extenddftf2`, `__fixtfdi`, ...). On linux-x64 the arithmetic, the
comparisons, and the conversions to and from `float`, `double`, and the
64-bit integers are x87 instructions, as gcc emits them, under the precision
control the psABI sets; the conversions to and from `__int128` call libgcc's
x87 extended (XF) routines (`__floattixf`, `__fixxfti`, ...). A link that
supplies none of these routines takes badc's own, offered on demand, which
raise the IEEE flags as libgcc's do. badc's also include compiler-rt's XF
routines (`__addxf3`, `__ltxf2`, ...), which compute as the x87 unit does;
`--interp` runs them in place of the instructions. The quiet comparisons of
C99 7.12.14 raise no flag on a NaN.

Calls follow the platform convention, so the type crosses calls to code built
by the platform toolchain, `printf("%Lf", x)` and `strtold` included:

- System V AMD64 passes a `long double`, and an aggregate whose only member is
  one, in memory as its x87 image, 16-byte aligned, fixed or variadic. It
  returns one in `st(0)`.
- A function with `ms_abi` on an x86-64 target whose `long double` is the x87
  format takes one by reference, fixed or variadic, and returns it through the
  hidden pointer, as with gcc. clang agrees for MinGW, and returns it in
  `st(0)` elsewhere.
- AAPCS64 passes and returns binary128 in a whole vector register, fixed or
  variadic. An aggregate of up to four is a homogeneous floating-point
  aggregate.
- The WebAssembly Basic C ABI, as clang implements it, passes binary128 as
  two `i64` parameters, 16-byte aligned in a variadic call's buffer, and
  returns it through a hidden pointer. The arithmetic calls compiler-rt's
  binary128 routines.

**Precision.** `long double` arithmetic has the significand of the format,
64 bits on linux-x64 and 113 on linux-aarch64, as with gcc and clang:
`LDBL_MAX` is finite, and `(unsigned long long)(long double)((1ULL<<63)+1)`
round-trips. On Linux, `<math.h>` binds C99 7.12's `l` functions to libm's
`l` entry points, which compute in the full format. The classification
macros read the fields of the format. Under [`--interp`](interpreter.md),
the `l` functions use software arithmetic and `printf` rounds the exact
decimal expansion of the target's `long double` for `%Lf`, `%Le`, and `%Lg`.

On `wasm32-wasi` and `wasm64-wasi`, the bundled C library formats the full
113-bit significand for the `printf` family's `L` conversions. For example,
`printf("%.30Lf", 1.0L / 3)` prints `0.333333333333333333333333333333`.
`strtold` and `wcstold` round decimal and hexadecimal input directly to
binary128, including subnormal values.

### Accesses to volatile objects

A read or a write of an object through a volatile lvalue is an access (C17
6.7.3p7), and badc performs each as the program does. A vectorized loop over one
member of an array of structures may also read the member between two that it
needs, even if that one is volatile, as with gcc and clang, and drops the value.

### Floating-point contraction

`#pragma STDC FP_CONTRACT` is on by default (C99 6.5p8, 7.12.2). Under `-O`,
badc fuses a multiply with the add or subtract that uses it into one fused
multiply-add when both are in one expression and the pragma is on, except for a
sum that a loop carries from one iteration to the next. Without `-O` nothing is
fused. `-ffp-contract=off` disables fusion.
`-ffp-contract=fast` ignores the pragma and also fuses across expressions when
the product has no other use.

`#pragma STDC FENV_ACCESS` is off by default (C17 7.6.1p2 leaves the default
to the implementation): code that tests the floating-point status flags or
changes a control mode does so under the pragma, and without it `-O` may
evaluate floating arithmetic on constants at translation time, move a loop's
invariant floating arithmetic and conversions ahead of the loop, and remove a
floating operation nothing reads. In a function any part of which is
translated with the pragma on, a floating operation is performed where the
program performs it: none is folded, removed, merged with another, or moved,
so each raises its flags and reads the rounding mode in effect there (C17
F.8.4, F.9.1). `#pragma STDC CX_LIMITED_RANGE` is accepted and has no
effect.

The relational operators `<`, `>`, `<=`, and `>=` on floating operands raise
`FE_INVALID` for an unordered operand, as IEC 60559's signaling predicates do
(C99 F.3) and gcc's code does; `==`, `!=`, and the 7.12.14 comparison macros
are quiet, raising it only for a signaling NaN.

### `_Atomic` objects

`_Atomic` qualifies a type (C17 6.7.2.4, 6.7.3), so `_Atomic int` and `int`
are different types: a pointer to one does not convert to a pointer to the
other without a cast, as under gcc and clang. Reading an `_Atomic` object,
assigning to it, `++`, `--`, and compound assignment are seq_cst atomic
operations (C17 6.2.6.1p9, 6.5.2.4p2, 6.5.16.2p3). They take the lowering of
the `<stdatomic.h>` functions ([C11 and C23](#c11-and-c23)):

- An object of 1, 2, 4, or 8 bytes, a structure included, is aligned to its
  size. A read is a load (`mov` on x86-64, `ldar` on AArch64) and an assignment
  a store (`xchg`, `stlr`). `++`, `--`, `+=`, `-=`, `&=`, `|=`, and `^=` on an
  integer or a pointer are one locked instruction or one LSE instruction. Any
  other update is a compare-exchange retried after a load: `*=`, `/=`, `%=`, a
  shift, a floating object, a `_Bool`, and an operation carried out in a
  floating type.
- An object of 16 bytes takes the paired compare-exchange (`cmpxchg16b`,
  `casp`) on Linux and macOS.
- Other sizes take the layout and the access of the target's system compiler.
  The layout follows when the type is complete; `sizeof` and `_Alignof` report
  it.

  | target | layout | access |
  |---|---|---|
  | Linux (gcc) | the type's size and alignment | `__atomic_load`, `__atomic_store`, `__atomic_exchange` and `__atomic_compare_exchange`, gcc's and clang's generic functions. A libatomic on the link line supplies them, or else badc's runtime does: it holds one of 1024 spin locks, chosen by the object's address, around each copy |
  | macOS (clang) | a size below 16 rounds up to a power of two, which the instructions above access; a larger one keeps its size | above 16 bytes, as on Linux |
  | Windows (MSVC) | `round_up(n, 4) + 4` bytes aligned to at least 4: a 4-byte lock word follows the value, as in `struct { T v; int lock; }`. 16 bytes take this layout too | the code badc emits spins on the lock word |

A unit compiled with `-ffreestanding` or `-fno-hosted` takes the Windows
layout and access on every target, so a freestanding image needs no runtime
function for its atomic objects. A freestanding unit and a hosted one lay out
such an object differently and cannot share it. MSVC does not document the
values of its lock word, so an `_Atomic` object of a size other than 1, 2, 4,
or 8 bytes cannot be shared with code MSVC compiled.

A lock word starts clear in a static object (zero-initialized), an automatic
object, a compound literal, and a parameter, and `atomic_init` clears it
without taking it, so an object in allocated storage becomes valid through
`atomic_init` (C17 7.17.2.2). A copy of an atomic object's bytes, by `memcpy`
or by assigning a structure holding one, copies its lock word, which is clear
unless another thread holds the lock during the copy. No array type and no
bit-field is `_Atomic`. A member of an atomic structure or union is not
accessed atomically (C17 6.5.2.3p5); badc refuses the access.

### Standard predefined macros

| macro                                   | value                                                                     |
|-----------------------------------------|---------------------------------------------------------------------------|
| `__STDC__`                              | `1`; undefined under `--msvc`                                             |
| `__STDC_HOSTED__`                       | `1`; `0` under `-ffreestanding` or `-fno-hosted`, and `-fhosted` restores `1` |
| `__STDC_VERSION__`                      | `201710L`; `-std=` selects another ([Command-line compatibility](#command-line-compatibility)) |
| `__DATE__`, `__TIME__`                  | the time of translation in UTC; `SOURCE_DATE_EPOCH` fixes it |
| `__STDC_NO_COMPLEX__`, `__STDC_NO_THREADS__` | `1`                                                                  |
| `__STDC_UTF_16__`, `__STDC_UTF_32__`    | `1`                                                                       |
| `__STDC_IEC_559__`                      | not defined                                                               |
| `__STDC_NO_ATOMICS__`, `__STDC_NO_VLA__` | not defined; `1` under `--msvc`                                          |

`-ffreestanding` also implies `-fno-builtin`, which keeps library calls such as
`strlen` calls; their `__builtin_` spellings still fold. Without it a
`memcpy`, `memmove`, or `memset` of a constant size the unit does not define
expands inline at every optimization level.
`--freestanding`, the link
option that leaves out the startup runtime, does not change
`__STDC_HOSTED__`. `__STDC_NO_ATOMICS__` is undefined: `_Atomic` objects are
atomic ([`_Atomic` objects](#_atomic-objects)). Under `--msvc` it and
`__STDC_NO_VLA__` are `1`, as cl's C17 mode defines them.

### Translation and the library

- Trigraphs (5.2.1.1) are replaced under an ISO dialect before C23
  (`-std=c89` through `-std=c17`, `-std=iso9899:*`) and under `-trigraphs` or
  `-ftrigraphs`; `-fno-trigraphs` turns them off. The default dialect, the
  GNU dialects, and C23, which removed them, keep `??` sequences as written.
- A source is read as UTF-8 (5.2.1). A byte that is not part of a UTF-8
  character is passed over in a comment, and is kept as it is in a string
  literal or a character constant, as with gcc and clang.
- Translation limits (5.2.4.1): blocks, parenthesized expressions,
  declarators and initializer lists nest 512 deep together, where the
  standard asks for 127 and 63. An expression's tree is at most 65,536
  levels deep however it is written: a chain of one operator adds a level
  a term, two for an `int` addition. An object type holds at most
  2^47 - 1 bytes, the lower half of a 48-bit address space, where the
  standard asks for 65,535; gcc and clang take array types up to
  `PTRDIFF_MAX` and 2^61 bytes. A type has at most 49 levels of pointer,
  where the standard asks for 12. Each level can carry `const`, `volatile`,
  `restrict`, and `_Atomic` qualifiers. A unit can use up to 131,072 distinct
  combinations with a qualifier beyond the fourth pointer level.
  The macro expansion of one line holds at most 2^24 tokens. A unit past a
  limit is refused with B4002.
- `MB_LEN_MAX` is the C library's: 16 on Linux, 6 on macOS, 5 on Windows and
  WebAssembly.
- `<uchar.h>` (7.28) on every target. glibc defines its conversions; on macOS
  and Windows badc's runtime defines them over `mbrtowc` and `wcrtomb`. A
  character outside the Basic Multilingual Plane has no multibyte form on
  Windows, whose code pages hold none.
- `timespec_get` with `TIME_UTC` (7.27.2.5), `quick_exit` and `at_quick_exit`
  (7.22.4.3, 7.22.4.7) on every target, from badc's runtime on Windows.
- `aligned_alloc` (7.22.3.1) on every target. On Windows it takes the
  alignments up to 16, those msvcrt's `malloc` provides and `free` releases;
  a wider one fails with `EINVAL`, as 7.22.3.1p3 allows.
- `math_errhandling` (7.12p9) is `MATH_ERREXCEPT` on every target: a math
  function reports a domain, pole or range error by raising the
  floating-point exception. `sqrt`, `fabs`, `floor`, `ceil` and `trunc`
  lower to one instruction and leave `errno` alone; the platform library's
  other functions may also set it, as 7.5p3 permits.

## Divergences

### Features not implemented

- The optional complex types (6.10.8.3): `_Complex`, `_Imaginary`, and
  `<complex.h>`. `__STDC_NO_COMPLEX__` is `1`.
- The optional `<threads.h>` (7.26): `__STDC_NO_THREADS__` is `1`.
  `_Thread_local` is implemented.
- Most of C23. `-std=c23` sets the version macro and makes `bool`, `true`,
  `false`, and `constexpr` keywords, and the C23 features under
  [C11 and C23](#c11-and-c23) are available in every dialect. Not implemented:
  `nullptr`, `auto` type inference, `_BitInt`,
  digit separators, `u8` character constants, the
  `alignas`, `alignof`, and `thread_local` keywords, a label before a
  declaration, `unreachable`, one-argument `va_start`, and `<stdbit.h>`.

In the same areas, these are implemented: digraphs (C99 6.4.6); universal
character names in literals (6.4.3) and in identifiers, where 6.4.2.1 limits
them to the Annex D ranges and the UTF-8 spelling of a character names the
same identifier; and K&R identifier-list function definitions (6.11.7). A call to a `_Noreturn`
function ends control flow for the reachability analysis behind
`-Wreturn-type` (B3003), which reports a non-`void` function other than `main`
that can reach its end. That warning is off by default and enabled by `-Wall`;
clang enables its counterpart by default.

### An inline definition serves the calls of its unit

This applies to the ELF and Mach-O targets. A function whose file-scope
declarations all say `inline` and none says `extern` has an inline
definition, which provides no external definition (C99 6.7.4p7), and badc
emits none. gcc and clang without optimization leave a call to such a function
undefined, for another unit's external definition to satisfy. badc gives the
body internal linkage and binds the unit's calls to it, which 6.7.4p7 permits.
Taking the address, with `&f` or by passing `f`, still references the external
symbol, so the link fails when no unit defines it. The
PE targets use MSVC's inline linkage instead ([MSVC](#msvc)).

### gcc options badc does not implement are refused

badc implements a subset of gcc's options. Any other option is an error.
Options that fail this way include `-static`, `-nostdlib`, `-nostartfiles`,
and `-pipe`. `-S` writes a
listing of the object rather than assembler source. A build that passes
another compiler's full flag set has to filter it. [Command-line compatibility](#command-line-compatibility) lists
the options badc accepts with a narrower meaning than gcc's, and those it
accepts and does not apply.

### ELF imports take their versions from a pinned manifest

A GNU linker takes each import's symbol version from the shared library on its
link path, so the image depends on the C library of the build machine. badc
reads the versions from `src/badc_backend/versions/elf-<arch>.txt` instead. Each entry is
the newest version at or below a glibc 2.17 floor, or the symbol's oldest
version where the floor predates it. `src/badc_backend/versions/minimums.txt` lists the
symbols whose floor definition behaves differently from the current one,
states which interface the bundled headers declare, and raises the version
where only the newer definition implements it. A library named with `-l`
supplies its own version data, so `-L <sysroot>/lib -lc` takes that sysroot's
versions on any host. An import the manifest gives no version stays
unversioned.

### Argument passing the ABI documents leave open

In the cases below the ABI document gives no rule, and gcc and clang place the
value differently. badc follows one of them, so a call to or from code built by
the other compiler finds the value in a different place. The Microsoft x64
convention places each of these shapes by size and is not affected.

**System V AMD64: an unnamed bit-field is classified INTEGER.** The psABI
(3.2.3) does not say whether an unnamed bit-field takes part in classifying an
eightbyte. badc follows gcc. In a structure, the bytes a non-zero width spans
are INTEGER. In a union, the leading bytes its width spans are, and a zero
width covers the first byte. An anonymous member's unnamed bit-fields count at
the member's offset. clang gives an unnamed bit-field no class:

| argument                                         | badc and gcc                                              | clang                                         |
|--------------------------------------------------|-----------------------------------------------------------|-----------------------------------------------|
| `struct { int :32; int :32; double d; }`         | first eightbyte in `rdi`, `d` in `xmm0`, next integer in `rsi` | `d` in `xmm0`, next integer in `rdi`     |
| `struct { float a; int :8; float b; }`           | eightbyte of `a` in `rdi`, `b` in `xmm0`, next integer in `rsi` | `a` in `xmm0`, `b` in `xmm1`, next integer in `rdi` |
| `union { int :0; double d; }`                    | `rdi`                                                     | `xmm0`                                        |
| `struct { char c[5]; union { int :24; char x; } u; float f[2]; }` | memory                                   | `rdi` and `xmm0`                              |

The last row comes from the union: gcc types a union's bit-field, named or
not, as the narrowest integer mode that holds its width, and an aggregate whose
union sits off that mode's alignment is MEMORY class. AAPCS64 passes these
structures in general-purpose registers under either compiler.

**System V AMD64: a misaligned member past an array's first element.** The
psABI sends an aggregate with an unaligned field to memory without saying how
array elements count. badc follows gcc, which examines an array's first
element only: `struct { struct __attribute__((packed)) { int x; char c; } a[2]; }`
passes in `rdi` and `rsi`. clang finds `a[1].x` at offset 5 and passes the
structure in memory.

**System V AMD64: a floating-point vector of one element.** The psABI classes
`__m64`, `__m128`, and the wider vector types. A `float` or `double` vector of
its own width is none of them. badc follows gcc: such a vector is MEMORY class,
alone or as a member of a struct, union, or array, so it is passed on the stack
and returned through the pointer the caller passes in `rdi`. clang passes the
`float` vector, and a struct holding it, in a general-purpose register, and
returns a lone `double` vector in `xmm0`. The compilers therefore disagree on
`float __attribute__((vector_size(4)))`, alone or in an aggregate, as an
argument or a result, and on a lone `double __attribute__((vector_size(8)))`
result. AAPCS64 passes a struct holding the `float` vector in general-purpose
registers and the `double` vector in `d0` under either compiler.

**AAPCS64: a vector narrower than 8 bytes.** AAPCS64 (6.4.2) defines short
vectors of 8 and 16 bytes and has no rule for a narrower one. badc follows
clang on every AArch64 target. Such a vector is passed as a 32-bit integer: in
the low word of the next general-purpose register, else in the stack slot an
`int` takes, which is 4 bytes at a 4-byte boundary for a named argument on
macOS and 8 bytes elsewhere. It is returned in `v0`.
`float __attribute__((vector_size(4)))` and a one-element vector occupy the
low bytes (`s0`, `h0`, or `b0`). A vector of several integer elements has each
element widened to an equal lane of `d0`: 16-bit lanes for four `char`s,
32-bit lanes for two `short`s or two `char`s. gcc on Linux passes the `float`
vector, and the arguments after it, on the stack, and returns it and the
integer vectors in `w0`. A struct holding such a vector is passed in
general-purpose registers under either compiler.

**AAPCS64: an `_Atomic` member of a homogeneous aggregate.** AAPCS64 does not
say whether an `_Atomic` floating type is a homogeneous aggregate's base type.
gcc takes `_Atomic` as a qualifier and keeps `struct { _Atomic float a; float
b; }`, and an `_Atomic` struct of such members, homogeneous, in `s0` and `s1`;
clang takes no `_Atomic` type as a base and passes them in general-purpose
registers. badc follows clang on macOS arm64 and gcc on Linux.

**AArch64: a named homogeneous aggregate on the stack.** AAPCS64 places one at
a multiple of its natural alignment, 8 or 16 (6.8.2, stage C.4), for which an
`_Alignas` of a member counts, and so do gcc, clang, and badc on Linux. The
platforms with a convention of their own have other rules. On macOS arm64 it is
at a multiple of its element's alignment, 4 for `struct { _Alignas(16) float
f[4]; }`, as clang places it. On Windows arm64 it is at a multiple of 8, one of
16-byte vectors too, as MSVC places it. clang for Windows aligns those vectors
to 16, so the two disagree on `struct { float32x4_t v[2]; }` past an odd number
of 8-byte slots.

## Command-line compatibility

badc accepts these gcc options with a narrower meaning than gcc's:

| options | what badc does |
|---------|----------------|
| `-O1`, `-O2`, `-O3`, `-Os`, `-Oz`, `-Ofast`, `-Og` | Select badc's one optimization level, as `-O` does. `-O0` turns it off. |
| `-g`, `-g1` to `-g3`, `-ggdb`, `-ggdb0` to `-ggdb3` | Select badc's one level of debug information. |
| `-gdwarf`, `-gdwarf-<n>`, `-gdwarf32`, `-gdwarf64`, `-gstrict-dwarf`, `-gno-strict-dwarf` | badc writes DWARF version 4 in the 32-bit format. A request for another version from 2 to 5, or for the 64-bit format, is reported as `dwarf-output` (B7011) with what is written instead, and the compile continues. A version outside 2 to 5, a level above 3 or a non-integer version is refused with gcc's message. |
| `-gsplit-dwarf`, `-gz`, `-gline-tables-only` | Refused. |
| `-mcpu=<part>[+mod...]`, `-march=<arch>[+mod...]` on AArch64 | Select the extensions whose `__ARM_FEATURE_*` macros are predefined; `-march=` overrides `-mcpu=`'s extensions. They select no scheduling model, and the instructions stay the [baseline](./native-compilation.md#instruction-set-baseline). A modifier enabling an extension whose intrinsics badc lacks is refused. |
| `-march=<cpu>`, `-m<ext>`, `-mno-<ext>` on x86-64 | Select the extensions whose feature macros (`__AVX2__`, `__AVX512F__`, ...) are predefined, each with the extensions it implies. `-m<ext>` takes the extensions whose intrinsics the headers carry and refuses any other; see [native compilation](./native-compilation.md). A CPU without x86-64-v3, such as `-march=x86-64`, is not applied and is reported as `unsupported-option` (B7007), the extensions left as without `-march=`. `-mno-<ext>` of an extension of x86-64-v3 is refused, except a vector extension after `-mno-sse`. |
| `-fsanitize=<check>[,...]`, `-fno-sanitize=`, `-fsanitize-trap[=...]`, `-fno-sanitize-trap[=...]`, `-fsanitize-undefined-trap-on-error`, `-fsanitize-recover[=...]`, `-fno-sanitize-recover[=...]` | Insert the runtime checks of the UndefinedBehaviorSanitizer that badc implements, which the group `undefined` names: `signed-integer-overflow`, for a signed `+`, `-`, `*`, compound `+=`, `-=` and `*=`, `++`, `--`, unary `-`, and `/`, `%`, `/=` or `%=` of the type's minimum by -1; `shift-exponent` and `shift-base` (the group `shift`), for a shift (`<<`, `>>`, `<<=`, `>>=`) by a negative amount or the width or more, and a signed left shift of a negative value or past the sign bit, which `-fwrapv` defines and leaves unchecked as gcc and clang do; `integer-divide-by-zero`, for `/`, `%`, `/=` and `%=`; `bounds` (also `array-bounds`), for a subscript of an array of known bound past it, the address one past the last element excepted, but for a trailing member reached through a pointer that `-fstrict-flex-arrays` lets extend past its bound, which `bounds-strict` checks as well; `bool`, for a `_Bool` loaded whose byte is neither 0 nor 1; `null` and `alignment`, for a load or store through a null address or one not aligned for the accessed type (C17 6.5.3.2p4, 6.3.2.3p7) -- `*`, a subscript of a pointer and a member, reported at the `*`, the subscript's pointer operand or the member name, a member access through the structure's address first, with the alignment the structure's and the member offset's give; an assignment, a compound assignment, `++` and `--` store, an aggregate copy is checked as a load, the operand of `&` is not accessed (C17 6.5.3.2p3), a named object's address is not null and is aligned unless a cast gave the `*` its type, and neither a volatile access nor the structure address of a `->` that is a constant (the `&((T *)0)->m` shape, an `offsetof`) is checked; `object-size`, for a `*` of an object's address with fewer bytes left than the access reads or writes (`*(T *)&obj` of an `obj` smaller than `T`), reported at the `*` through the same handler; `pointer-overflow`, for pointer arithmetic from or to a null pointer, or whose result wraps around the address space or whose index's scaling to bytes overflows (C17 6.5.6p8) -- `+`, `-`, a subscript, `+=`, `-=`, `++` and `--`, at the operator or the subscript's pointer operand; an offset that folds to 0 takes no check; `float-cast-overflow`, for a floating value converted to an integer type it lies outside the range of, its fraction discarded (C17 6.3.1.4p1) -- by a cast, reported at its `(`, implicitly, at the value, and by a compound assignment, at its operator; `vla-bound`, for a variable-length array bound that is not positive (C17 6.7.6.2p5) -- an object's, outermost or inner, and a pointer's to such an array, whose type is evaluated where it is declared; `unreachable`, for a `__builtin_unreachable()` reached, whose handler ends the program whatever the recovery; `builtin`, for `__builtin_clz` or `__builtin_ctz`, or a wider form, of 0, reported at the operand -- an operation's at its operator; `nonnull-attribute`, for a null argument of a direct call to a pointer parameter a `nonnull` attribute names -- the function's numbered list, its bare form naming every pointer parameter, a parameter's own, on any declaration of the function -- reported at the argument with the attribute as the note; `returns-nonnull-attribute`, for a null a function declared `returns_nonnull` returns, reported at the `return` with the attribute as the note; `function`, for a call through a pointer to a function type not compatible with the called function's (C17 6.3.2.3p8), reported at the callee with the pointer's type and the function's address -- a function compiled under the check is preceded by 8 bytes, a signature and a hash of its type, which the call reads ahead of its target; the hash leaves out what C17 6.7.6.3p15 and 6.2.7 do not compare (the return's and each parameter's own qualifiers, an enumerated type against its integer type, array bounds), and a call through a pointer to a type without a prototype is not checked, nor a call to a function compiled without the check or with no-ops ahead of its entry (`-fpatchable-function-entry`), whose bytes there hold no signature; `return`, which inserts nothing: in C only a use of the value is undefined (C17 6.9.1p12); and `enum`, which inserts nothing: a C enumeration holds every value of its compatible integer type (C17 6.7.2.2p4). The group `undefined` leaves out `bounds-strict`. `unsigned-integer-overflow` reports an unsigned `+`, `-`, `*`, compound `+=`, `-=` and `*=`, `++`, `--` and unary `-` whose value wraps, defined as it is (C17 6.2.5p9); `undefined` leaves it out, and the group `integer` names it with `signed-integer-overflow`, `shift`, `integer-divide-by-zero` and the implicit truncations below. `implicit-unsigned-integer-truncation` and `implicit-signed-integer-truncation` (the groups `implicit-integer-truncation`, `implicit-integer-conversion` and `implicit-conversion`, of whose checks badc implements these two; `implicit-integer-arithmetic-value-change` names the signed one) report an implicit conversion of an integer to a narrower type that changes the value -- an initializer, constant or not, an assignment, an argument, a returned value, and the result of a compound assignment or `++` / `--` computed in the promoted type -- at the converted expression or the compound operator, through `__ubsan_handle_implicit_conversion`; `undefined` leaves them out, the conversion being defined (C17 6.3.1.3). An explicit cast is not checked. Each applies to operations performed in a type of `int` rank or above, and a compound shift's report names the promoted type it is performed in. A failed check calls the UBSan runtime's handler (`__ubsan_handle_add_overflow`, ...) with its data layout; a native image links the bundled runtime, which reports each site once, with a summary line; `-fsanitize-trap` traps instead, and `-fno-sanitize-recover` calls the `_abort` handler, which ends the program after its report. Enabling a name that is neither a check nor a group is an error that lists them. `all` names every check, `bounds-strict` included, where checks are turned off, trapped or recovered, as a bare `-fsanitize-trap` or `-fno-sanitize-recover` does; it enables none, so `-fsanitize=all` is an error that lists the checks and groups. |
| `-finline-stringops[=fn,...]`, `-fno-inline-stringops[=fn,...]` | gcc's: a call to `memcmp`, `memcpy`, `memmove` or `memset` that the option names (all four when bare) is expanded into a loop whatever its length -- the `__builtin_` form, the library call taken as the builtin, and the fill or copy the loop-idiom pass would make -- for code that cannot call the library, as Linux's vDSO asks of `memset`. `memmove` copies downward where the destination overlaps the source from above; `memcmp` yields the difference of the first pair of bytes, as `unsigned char`, that differ. The `-fno-` form takes the named functions out again. |
| `-fcrash-report`, `-fno-crash-report` | A hosted executable badc links installs, before `main`, a handler that reports a fatal signal the program takes (`SIGSEGV`, `SIGBUS`, `SIGILL`, `SIGFPE`, `SIGABRT`, `SIGTRAP`) on Linux and macOS, on a stack of its own, or an exception no handler takes on Windows: the signal or exception and the address it names, the registers, and the frames, which the system unwinder steps through by the image's unwind tables (libgcc_s's `_Unwind_Backtrace`, opened at the report as glibc's `backtrace` opens it, on Linux; libunwind on macOS; `RtlVirtualUnwind` on Windows) and the frame records chain where no unwinder steps past the fault, each with its offset in its module and the function holding it, as the dynamic loader, the image's symbol table (Linux), or the PDB of a `-g` build (Windows, through DbgHelp) names it. The program then ends as it would have without the handler. On by default while a `-fsanitize` check is enabled; `-fno-crash-report` turns it off. The driver links the handler with `-u __badc_crash_report`; `-c`, `--freestanding`, `--jit` and `--interp` take none. |
| `-fomit-frame-pointer`, `-fno-omit-frame-pointer` | On x86-64, System V ELF and Win64 alike, a function keeps no frame pointer under `-fomit-frame-pointer`, and under `-O` unless `-fno-omit-frame-pointer` is given, where its body keeps rsp where the prologue left it: rbp is a callee-saved register the allocator gives out, the frame is addressed from rsp, a register an instruction's lowering borrows is kept in the red zone, or in frame slots where there is none (Win64, and System V under `-mno-red-zone`), the call-frame information and the Win64 unwind codes follow rsp, and `DW_AT_frame_base` is rsp plus the frame's size, which the PDB's locals follow; a call's stack arguments go to an outgoing-argument area at the bottom of the frame. On Win64 the callee-saved pushes come first, then one allocation, its pages probed ahead of it past one unprobed stack step, then the xmm saves, so that every exit has the epilogue form the unwinder recognizes: `add rsp`, the pops, `ret` or `jmp`. A Win64 function that keeps its frame pointer has the outgoing area as well, where no allocation moves rsp between its calls. A function keeps one that calls `alloca` or holds a variable-length array or an object aligned above 16, is variadic, calls `va_arg` or `va_copy`, reads its frame or return address, holds an asm statement, calls a `returns_twice` function, is `naked`, holds `__try`, is under a foreign calling convention (`ms_abi`, `sysv_abi`) or holds locals or stack arguments past one unprobed stack step; so does every function under `-pg` with the call after the prologue. A function that makes no call and holds only the callee-saved registers allocates no frame. AArch64 keeps the frame pointer in every function. |
| `-mstrict-align`, `-mno-strict-align` | With `-mstrict-align` each access is as wide as its place is aligned for: that of a member or an element by its place in the object, which a packed structure lowers, and that of a pointer's target by the pointer's type, whose name can lower it (`typedef int u __attribute__((aligned(1)))`), as with clang. An output of `asm goto` at such a place is refused. The interpreter [reports](./interpreter.md#alignment-check) an access at an address that is less aligned. |
| `-mno-red-zone`, `-mred-zone` | On x86-64 System V, `-mno-red-zone` keeps code from storing below rsp, for code that runs where an interrupt or exception pushes onto the current stack: a frame with no pointer keeps the registers its lowerings borrow, and the x87 conversions their eight bytes, in slots of its own, and a framed function's x87 conversion reserves its slot with `lea`. Win64 grants no red zone, and the other targets store nothing below the stack pointer, with or without the option. |
| `-mguard=cf`, `-mguard=cf-nochecks`, `-mguard=none`, `--guard-cf`, `--no-guard-cf` | A PE link writes Control Flow Guard's table of the image's valid indirect-call targets and claims the guard, so the image loads in a process that requires it; under `-mguard=cf` the image also checks its own indirect calls through the guard's check, as MSVC's `/guard:cf` does, and every function starts on 16 bytes ([native compilation](./native-compilation.md)). `-mguard=cf` applies to the Windows targets and to an image badc links, not to `--jit` or `--interp`, and not with `-mindirect-branch=`. |
| `-fms-extensions` | Accepted. In C it admits a member of a tagged or typedef'd structure or union type declared without a name, which badc admits without it. |
| `-fno-strict-aliasing` | Accepted and changes nothing: badc makes no type-based aliasing assumption (C17 6.5p7) with or without it. |
| `-fno-fast-math` | badc has no `-ffast-math`; the option sets a `-ffp-contract=fast` given before it back to `on`, the default. |
| `-mno-outline-atomics` | Accepted on AArch64, where badc emits every atomic operation inline; refused on x86-64, which has no such option. |
| `-fno-common`, `-fno-stack-check`, `-fno-allow-store-data-races`, `-fno-delete-null-pointer-checks`, `-fno-function-sections`, `-fno-data-sections`, `-fno-gcse`, `-fno-tree-loop-im`, `-fno-code-hoisting`, `-fno-ipa-cp-clone`, `-fno-partial-inlining`, `-fno-schedule-insns`, `-fno-schedule-insns2`, `-fsched-pressure`, `-fno-inline-functions-called-once`, `-fno-var-tracking`, `-femit-struct-debug-baseonly`, `-femit-struct-debug-detailed=`, and `-falign-jumps=`, `-falign-loops=`, `-falign-labels=` of 0 or 1 | Accepted and change nothing: badc emits no common symbol, no `-fstack-check` probe and no padding before a branch target, invents no store, keeps every null check, writes one text and one data section per object and one DWARF form per construct, and runs no code hoisting, cloning, partial inlining, or instruction scheduling. No option turns off its common-subexpression elimination and its loop-invariant motion. |
| `-fno-reorder-blocks`, `-mskip-rax-setup`, and `-falign-jumps`, `-falign-loops`, `-falign-labels` above 1 | Accepted and not applied, reported as `ignored-optimization-argument` (B7013): badc's block layout reorders blocks, it sets `al` before a variadic call, and it pads no branch target. |
| `-fzero-call-used-regs=used-gpr`, `-fzero-call-used-regs=skip` | Clear used volatile integer registers on Linux x86-64 and AArch64, or disable clearing (default). |
| `-fsanitize=shadow-call-stack` | Protect saved return addresses on Linux AArch64 with [a runtime-provided stack in x18](native-compilation.md#register-clearing-and-shadow-call-stacks). |
| `-fprofile-arcs`, `-ftest-coverage`, `-fprofile-update=`, `-fsanitize-coverage=`, `-fasan-shadow-offset=`, `-fzero-call-used-regs=` modes other than `used-gpr` and `skip`, a gcc `-fsanitize=` name outside the supported set, or on x86-64 `-mregparm=`, and `-mpreferred-stack-boundary=` or `-mincoming-stack-boundary=` below 4 | Refused as `unsupported-option` (B7007). With `-Wno-error=unsupported-option`, badc warns and builds without the requested instrumentation, register clearing or convention. It maintains the psABI's 16-byte stack alignment and assumes it on entry. A `--param` of the `asan-`, `hwasan-` or `tsan-` family tunes such instrumentation and is accepted. |
| `-mno-mmx`, `-mno-sse2`, `-mno-80387`, `-mno-fp-ret-in-387`, `-mhard-float` on x86-64 | `-mno-mmx` withdraws the MMX intrinsics. The other `-mno-` options are accepted after `-mno-sse`, under which no code uses SSE2 or the x87, and refused before it: floating point uses SSE2, and `long double` the x87. `-mhard-float` changes nothing. |
| `-march=`, `-mtune=`, `-mregparm=`, `-mpreferred-stack-boundary=`, `-mincoming-stack-boundary=` with `-m16` or `-m32` | Accepted without a report and select nothing: badc assembles under them, encoding each instruction as written, and compiles no 32-bit C. |
| `-mlittle-endian`, `-mabi=lp64` | Accepted on AArch64, whose data model badc emits; refused on x86-64. |
| `-fdiagnostics-color[=always\|never\|auto]`, `-fno-diagnostics-color`, `-fmessage-length=`, and the other `-fdiagnostics-*` and `-fno-diagnostics-*` options | `-fdiagnostics-color` and `-fno-diagnostics-color` decide whether diagnostics are colored; `auto`, the default, colors them when stderr is a terminal. The others are accepted and change nothing: badc lays a diagnostic out one way. `-fdiagnostics-format=` other than `text` is refused as `unsupported-option` (B7007). |
| `-v` | Reports the version and configuration on stderr and goes on with the build; with no input it only reports them. `-Wl,-v` reports the linker's version line. It does not print the commands of the compilation, which runs in one process. |
| `-Wa,<opt>`, `-Xassembler <opt>` | Checked against the built-in assembler. `-L` and `--keep-locals` keep the local labels in the symbol table. `--fatal-warnings`, `-mrelax-relocations=`, `--noexecstack`, `--no-warn-rwx-segments` and `-march=` are accepted and change nothing, because the assembler already behaves that way; `-march=` does not reject instructions above a lower ceiling. Any other option is refused as `unsupported assembler option`. |

**Warnings.** `-w`, `-Werror`, `-Wno-error`, `-Werror=<sel>`,
`-Wno-error=<sel>`, `-W<sel>`, `-Wno-<sel>`, `-Wall`, `-Wextra`, and
`-Wpedantic` are implemented. A selector is a diagnostic's name, one of its
aliases, its `B` code, or a group name; `--list-diagnostics` prints the
catalog. A gcc or clang warning badc does not implement is accepted and
reported as `unimplemented-warning-option` (B7012). `-Wno-` takes any name, as
in gcc. Any other selector is refused.

`#pragma GCC diagnostic`, `#pragma clang diagnostic`, and MSVC's
`#pragma warning(...)` take the same selectors. Each sets a diagnostic's level
from the position it appears at, for preprocessor and parser diagnostics
alike. A pragma that covers a position overrides the command line, and `push`
and `pop` bound the region it covers. A link diagnostic has no source
position, so only the command line controls it.

**Dialects.** `-std=` takes the dialect names below and refuses any other,
and sets `__STDC_VERSION__`:

| `-std=`                                                       | `__STDC_VERSION__` |
|---------------------------------------------------------------|--------------------|
| `c89`, `c90`, `gnu89`, `gnu90`, `iso9899:1990`                | not defined        |
| `iso9899:199409`                                              | `199409L`          |
| `c99`, `c9x`, `gnu99`, `gnu9x`, `iso9899:1999`                | `199901L`          |
| `c11`, `c1x`, `gnu11`, `gnu1x`, `iso9899:2011`                | `201112L`          |
| `c17`, `c18`, `gnu17`, `gnu18`, `iso9899:2017`, `iso9899:2018`; the default | `201710L` |
| `c23`, `c2x`, `gnu23`, `gnu2x`, `iso9899:2024`                | `202311L`          |
| `c2y`, `gnu2y`                                                | `202500L`          |

From `c23` on, `bool`, `true`, and `false` are keywords, `1` and `0` in `#if`
as well, and `<stdbool.h>` defines only `__bool_true_false_are_defined`. An
empty parameter list declares no parameters, as `(void)` does (C23
6.7.7.4p13), and an identifier list is an error, C23 having removed K&R
function definitions. A parameter in a function definition may omit its name.
Earlier dialects accept the omission with a `-Wc23-extensions` warning.
The GNU extensions are available in every dialect. `__STRICT_ANSI__` is defined
only under `--gnu` ([GCC](#gcc)): a `gnu*` name leaves it undefined, and a
`c*` or `iso9899:*` name defines it. With `--gnu` and no
`-std=`, `__STRICT_ANSI__` is defined, so a header takes its standard-C path
for the GNU features badc lacks. The editions before C99 (`c89`, `c90`,
`gnu89`, `gnu90`, `iso9899:1990`, `iso9899:199409`) select the GNU89 inline
model; `-fgnu89-inline` and `-fno-gnu89-inline` override the
edition. In them a declaration without a type specifier takes `int` (C90
6.5.2) and a call to an undeclared function declares it as
`extern int f();` (C90 6.3.2.2), unless the auto-include retry finds a
bundled header that declares it; `-Wall` reports both.

## Extensions implemented

### C11 and C23

- `#elifdef NAME` and `#elifndef NAME` (C23 6.10.2) test whether a macro
  is defined or undefined, respectively, without expanding its name.
- `_Static_assert`, C23's `static_assert` spelling, and its form without a
  message, at file and block scope. The condition is a full C99 6.6 constant
  expression, floating casts and arithmetic included.
- `_Generic` (C11 6.5.1.1).
- Anonymous structure and union members (C11 6.7.2.1p13).
- `_Alignas`, `_Alignof`, `<stdalign.h>`, `_Noreturn`, and `<stdnoreturn.h>`.
- `typeof` and `typeof_unqual` (C23 6.7.2.5), also spelled `__typeof__`,
  `__typeof`, `__typeof_unqual__`, and `__typeof_unqual`. `typeof_unqual`
  removes the qualifiers of the type itself: a pointee keeps its qualifiers,
  and array elements lose theirs.
- `bool`, `true`, `false`, and `constexpr` as keywords under `-std=c23` and
  later (C23 6.4.1). `constexpr` objects (C23 6.7.1, 6.7.10) are implicitly
  `const`, enforce initializer representability, and fold in constant
  expressions at file and block scope (scalars, structures, and arrays). As an
  extension, `constexpr` on a file-scope function enables deterministic
  compile-time function execution (CTFE) through the SSA interpreter, enforcing
  purity (no writes to static storage, no reads of non-`const` globals, no
  external calls, atomics, TLS, or inline asm) and bounded execution steps and
  recursion depth.
- The `u8` string prefix (C11 6.4.5p2), alongside `L`, `u`, and `U`. A
  universal character name encodes as UTF-8 in a narrow literal and as its
  code point in a wide one.
- Binary integer constants `0b...` and `0B...` (C23), with the same suffixes as
  hexadecimal and decimal ones.
- `<stdckdint.h>` (C23 7.20): `ckd_add`, `ckd_sub`, and `ckd_mul` over the
  checked-arithmetic builtins, in every dialect, as gcc and clang define them.
- C23 `[[...]]` attributes; [GCC](#gcc) lists which take effect.
- `_Thread_local` and the GNU `__thread`, at file and block scope, on every
  target. `--jit` refuses them. A block-scope `static _Thread_local` has one
  instance per thread. A thread-local object takes the initializers of an
  object with static storage duration (C11 6.7.9): arrays, a deferred size,
  structures, string literals, and address constants, but not a label address.
  - ELF: the objects are in `.tdata` and `.tbss` with `STT_TLS` symbols. An
    object whose image is all zeros goes to `.tbss` even when it has an
    initializer. TLS relocations let a badc object link
    against external TLS through the system linker.
  - PE: the image carries an `IMAGE_TLS_DIRECTORY64`.
  - Mach-O: each variable has a `__DATA,__thread_vars` descriptor whose getter
    dyld binds to libSystem's `__tlv_bootstrap`. The per-thread image is
    `__thread_data`, or `__thread_bss` when no variable has an initializer.
    libSystem is linked when nothing else pulls it in. An arm64 object
    another compiler writes links in with its thread-local variables, and
    each unit reaches the other's by name.
- C11 7.17 atomics through `<stdatomic.h>`. The generic functions are macros:
  the `_explicit` forms and the fences map to the `__atomic_*` builtins, and
  the other forms to the `_explicit` ones with seq_cst order, so they work
  under `-fno-builtin` and `-ffreestanding`. On an `_Atomic` object of any type an operation
  takes the access the operators do ([`_Atomic` objects](#_atomic-objects)).
  On another object, the object is a scalar of 1, 2, 4, or 8 bytes, or a 16-byte
  integer. An object in a named address space is rejected at compile time.
  Each operation carries the order it names
  (7.17.1). `consume` is treated as acquire. An order the operation may not
  take (7.17.7.1p2, 7.17.7.2p2), or one that is not a constant, is treated as
  seq_cst. `atomic_fetch_add` and `atomic_fetch_sub` on an atomic pointer move
  it by whole pointees, as `+` and `-` do; the GNU `__atomic_fetch_add` and
  `__atomic_fetch_sub` keep their byte operand.
  `atomic_compare_exchange_weak` is the strong form. `atomic_flag` is
  a byte, and `atomic_init` is a plain store that clears the object's lock
  word without taking it (7.17.2.2). The optimizer does
  not forward, merge, hoist, or remove an atomic access.

  | operation                               | x86-64                                   | AArch64                                    |
  |-----------------------------------------|------------------------------------------|--------------------------------------------|
  | load                                    | `mov`                                    | `ldr` relaxed, `ldapr` acquire, `ldar` seq_cst |
  | store                                   | `mov` relaxed or release, `xchg` seq_cst | `str` relaxed, `stlr` release or seq_cst  |
  | `fetch_add`, `fetch_sub`                | `lock xadd`                              | `ldadd`                                    |
  | `fetch_and`, `fetch_or`, `fetch_xor`    | `lock cmpxchg` loop                      | `ldclr`, `ldset`, `ldeor`                  |
  | `exchange`                              | `xchg`                                   | `swp`                                      |
  | `compare_exchange`                      | `lock cmpxchg`                           | `cas`                                      |
  | any 16-byte operation                   | `lock cmpxchg16b`                        | `casp`                                     |
  | `atomic_thread_fence`                   | `mfence` for seq_cst; acquire and release are compiler barriers | `dmb ishld` for acquire, `dmb ish` otherwise |

  On AArch64 the read-modify-write instructions carry the acquire and release
  bits of the order. A relaxed fence emits nothing (7.17.4.1p4), and
  `atomic_signal_fence` is a compiler barrier on both architectures.

### POSIX

On macOS and Linux the bundled headers declare the platform C library's POSIX
interfaces, `<dlfcn.h>`, `<pthread.h>`, `<dirent.h>`, and `<setjmp.h>` among
them. `struct dirent` has the host C library's layout, so `readdir` finds
`d_name` where the library writes it.

- `fseeko` and `ftello` take and return `off_t`, 64 bits on macOS and Linux.
  The Windows targets have `_fseeki64` and `_ftelli64` instead, as their C
  library does.
- On Linux, glibc's `malloc_usable_size` and `sighandler_t`.

On the Windows targets a header declares what mingw-w64's header of the same
name declares ([native-compilation.md](native-compilation.md#headers-and-bindings)
states the rule). Sources in `libc/lib/` define the POSIX names mingw-w64
declares and msvcrt.dll does not, over kernel32, msvcrt, and ucrtbase:

| header | names |
|--------|-------|
| `<time.h>`, `<sys/time.h>` | `clock_gettime`, `clock_getres`, `clock_settime` and `clock_nanosleep` with mingw-w64's clock ids; `nanosleep`; `gettimeofday`; `localtime_r`, `gmtime_r` and `ctime_r` under `_POSIX_C_SOURCE` |
| `<dlfcn.h>` | `dlopen`, `dlsym`, `dlclose`, `dlerror` |
| `<dirent.h>` | mingw-w64's: `opendir`, `readdir`, `closedir`, `rewinddir`, `telldir` and `seekdir` over the kernel32 file search, with its `struct dirent` (`d_name`, `d_namlen`). Under `msvc_compat.h`'s `_MSC_VER` it declares nothing, as cl ships none. |
| `<pthread.h>` | winpthreads' types and numbering: threads, mutexes (normal, recursive and error-checking), condition variables on either clock, once controls, thread-specific data, creation attributes, and cleanup handlers, which `pthread_exit` runs. Thread-specific data destructors also run when a thread started with `CreateThread` exits, and none run at process exit. Cancellation, `pthread_kill` and the scheduling setters of a running thread are not declared. |
| `<semaphore.h>` | winpthreads': unnamed semaphores; `sem_open`, `sem_close` and `sem_unlink` fail with `ENOSYS` |
| `<getopt.h>`, `<unistd.h>` | libmingwex's `getopt`, `getopt_long` and `getopt_long_only` with their state (`getopt` stops at the first operand, the long forms permute); `sleep`, `usleep`, `ftruncate`, `truncate` |
| `<libgen.h>`, `<ftw.h>` | `basename` and `dirname`, which handle `\` and drive letters; `ftw` |
| `<stdlib.h>`, `<stdio.h>`, `<string.h>` | `mkstemp`, `mkdtemp`; `getline`, `getdelim`, `dprintf`, `vdprintf`, `open_memstream`, `fmemopen`; `strndup`, `memmem` |
| `<fnmatch.h>`, `<regex.h>`, `<search.h>` | `fnmatch`; `regcomp`, `regexec`, `regerror` and `regfree` (basic and extended syntax); `tsearch`, `tfind`, `tdelete`, `twalk`, `tdestroy` |
| `<fenv.h>` | `feraiseexcept` |

The CRT's `chmod`, `mktemp`, and exec family are bound under their POSIX names.
`iswblank`, `wctype`, `wctrans`, and `towctrans`, which msvcrt.dll lacks, are
defined over its `iswctype`, `towlower` and `towupper`. A caller that includes
the bundled header takes `libc/lib/`'s definition of a function msvcrt.dll or
ucrtbase.dll also exports, whatever the line names, unless the program defines
the function itself ([native-compilation.md](native-compilation.md)). A POSIX
name mingw-w64 does not declare is not declared, except `open_memstream` and `fmemopen`. Each of their streams is
a stream of the C runtime on the line, else msvcrt.dll, over a temporary file
the system deletes at close, and `fflush` and `fclose` copy its bytes to the
caller's buffer. An `fmemopen`
stream accepts writes past its size and keeps only `size` bytes of them.

### GCC

- Statement expressions (`({ ... })`) and case ranges (`case a ... b:`).
- Labels as values: `&&label` and `goto *expr`. A label's address is an address
  constant, so any element or member of a static object can have one in its
  initializer: the object is initialized data, relocated against its labels.
  A thread-local object cannot. A computed goto runs the `cleanup` functions of the scopes it leaves when every
  label whose address is taken leaves the same ones, and is rejected otherwise.
  gcc runs none of them, and clang rejects the jump.
- Array range designators (`[a ... b] = value`).
- Zero-length arrays (`T x[0]`) as flexible array members.
- `__int128` and `unsigned __int128`; `__SIZEOF_INT128__` is 16. Windows x64
  passes one by implicit reference and returns it in `xmm0`, as gcc and clang do.
- The x86-64 named address spaces `__seg_gs` and `__seg_fs`, which become a
  segment override on each access. AArch64 refuses them.
- The vector extension: `vector_size(N)` types with element-wise arithmetic,
  comparison, and subscripting, and `__builtin_shufflevector`. Two vector types
  of one size convert implicitly only under `-flax-vector-conversions` (`=all`,
  the bare flag, or `=integer`); `--msvc` makes `all` the default.
- `<unwind.h>` on Linux and macOS: the level I interface of the Itanium C++
  ABI's exception handling and gcc's additions, such as `_Unwind_Backtrace`.
  The functions are those of `libgcc_s.so.1` and libSystem.
- Named variadic macro parameters (`#define f(args...)`).
- `__FUNCTION__` and `__PRETTY_FUNCTION__`, alongside C99's `__func__`.
- GNU line markers (`# N "file"`), alongside C99's `#line N "file"`.
- Pragmas: `#pragma pack(N)` with `push` and `pop`; `#pragma GCC visibility`
  `push` and `pop`; `#pragma weak name` and `#pragma weak alias = target`;
  `#pragma push_macro` and `pop_macro`; `#pragma once`; `#pragma mark`, which
  is for editors and does nothing.
- The GNU89 inline model, per function with `__attribute__((gnu_inline))` and
  per unit with `-fgnu89-inline` or an edition before C99: an `extern inline` definition provides no
  external definition and a plain `inline` one does, the reverse of C99
  6.7.4p7. With `--gnu`, `__GNUC_STDC_INLINE__` or `__GNUC_GNU_INLINE__` names
  the model in force.
- `--gnu`, off by default, defines the GCC identity macros: `__GNUC__` 4,
  `__GNUC_MINOR__` 3, `__GNUC_PATCHLEVEL__` 0, and `__VERSION__`, with
  `__GCC_HAVE_SYNC_COMPARE_AND_SWAP_{1,2,4,8,16}`, the
  `__GCC_ATOMIC_*_LOCK_FREE` set, `__GCC_ATOMIC_TEST_AND_SET_TRUEVAL` and, on
  x86-64, `__GCC_ASM_FLAG_OUTPUTS__`. `__STRICT_ANSI__` follows `-std=`
  ([Command-line compatibility](#command-line-compatibility)).
  `-fgnuc-version=<major>[.<minor>[.<patch>]]` defines the same macros
  claiming that version, and `0` defines none; the last of it and `--gnu`
  applies.

**Builtins.** These are available without a header:

- bit counting: `__builtin_clz`, `ctz`, `popcount`, `clrsb`, `parity`, and
  `ffs`, each with `l` and `ll` forms;
- byte swapping: `__builtin_bswap16`, `32`, and `64`;
- control: `__builtin_expect`, `__builtin_unreachable`, `__builtin_trap`,
  `__builtin_prefetch`, `__builtin_assume_aligned`;
- frame: `__builtin_frame_address`, `__builtin_return_address` (any constant
  level, by walking the frame-pointer chain, which a caller built with no
  frame pointer is not in; see `-fomit-frame-pointer`), `__builtin_alloca`,
  and on AArch64 targets `__builtin_sponentry`;
- variadic: `__builtin_va_list`, `__builtin_va_start`, `va_arg`, `va_end`, and
  `va_copy`; on x86-64 targets also `__builtin_ms_va_list` and
  `__builtin_sysv_va_list`, each with its own `va_start`, `va_end`, and
  `va_copy`, as in gcc;
- logging: `__builtin_os_log_format` and the constant
  `__builtin_os_log_format_buffer_size`, which lay out the buffer the Darwin
  logging functions read as clang does, with the `{public}`, `{private}`,
  `{sensitive}`, and `{mask.X}` annotations and the `*` and `n$` operands;
- compile-time queries: `__builtin_constant_p`, `__builtin_choose_expr`,
  `__builtin_types_compatible_p`, `__builtin_offsetof`,
  `__builtin_object_size`;
- checked arithmetic: `__builtin_add_overflow`, `sub`, and `mul`;
- memory: `__builtin_memcpy`, `memmove`, and `memset`.

`__builtin_clz(0)` and `__builtin_ctz(0)` return the operand width on every
target and in the interpreter; gcc leaves them undefined.

On x86-64 the type of a list says how `va_arg` reads it, in a function of either
convention. `va_start` takes the list of its function: `va_list` where the
convention is the target's, else the one gcc names for `ms_abi` or `sysv_abi`.
Another list there is an error, as in clang.

The compiler's `<stdarg.h>` also defines `__gnuc_va_list` and `__va_copy`, and
gives a header that defines `__need___va_list` only `__gnuc_va_list`, as gcc's
and clang's do. On macOS, `<ptrcheck.h>` is clang's where bounds are not
checked: each `-fbounds-safety` annotation expands to nothing. `<varargs.h>`
is not provided; gcc's and clang's reject every use.
`__builtin_unreachable` becomes a trap instruction, so reaching it aborts.
`__builtin_has_attribute` is accepted and always yields 0.

The `__builtin_` spelling of a library function that gcc or clang provide as
the function itself calls the library function of that name. This covers the
stdio, stdlib, string, ctype, wide-character, and math functions, among others.
The parser binds the call through the symbol table. The call takes the function's
declaration, a header the unit did not include is included as for the plain
name, and a macro of the library name in the unit, as fortified string headers
define, does not capture the builtin spelling. `__builtin_setjmp` and
`__builtin_longjmp`, which take a five-word buffer, are not provided.
`__builtin_isdigit`, `__builtin_isascii`, and `__builtin_toascii` fold from
their operand. `__builtin_strlen`, `strcmp`, `strncmp`,
`memcmp`, `abs`, and its wider forms also fold with literal operands.
`__builtin_expect`, `__builtin_prefetch`, `__builtin_assume_aligned`, and the
infinity and NaN constants are parsed at the call site with their GNU C signatures
and operand checks, so they work in preprocessed input too. `__builtin_nan`
folds a string literal's payload and calls `nan` for any other
operand.

The compiler lowers GCC's `__sync_*` and `__atomic_*` builtins and Clang's
`__c11_atomic_*` forms at the call site. The memory order selects the
instructions as for `<stdatomic.h>`. A nonconstant order is evaluated once
and uses seq_cst. `__sync_lock_release` is a release store,
`__sync_synchronize` a seq_cst fence, and the other `__sync_*` operations are
seq_cst.

Integer minimum and maximum use a single LSE instruction on AArch64 for
widths up to eight bytes. Other targets retry a compare-exchange, as do
the NAND operations. Generic `__atomic_exchange` and
`__atomic_compare_exchange` preserve the object's exact size. When its
size or alignment requires a generic atomic runtime, Windows and
WebAssembly targets report that requirement at compile time.

**Inline assembly.** `asm` and `__asm__` (C99 J.5.10) on both architectures:
the basic form, the extended form `asm(template : outputs : inputs : clobbers)`
with register, memory, and immediate constraints, `X` (any operand), an
operand bound to one register by a block-scope register variable (a general
register, or a SIMD one: `xmm0`-`xmm15`, AArch64 `vN`) or by x86 `Yz`
(`xmm0`), an x86 `x` operand of 4, 8, 16, 32, or 64 bytes, which `%xN`, `%tN`,
and `%gN` name as an xmm, ymm, or zmm register, `asm goto`,
`__attribute__((naked))` function bodies, and file-scope `asm(...)`. The same
assembler builds `.s` and `.S` files (`badc -c foo.S -o foo.o`). It implements
a subset of GNU as; [linux-kernel.md](linux-kernel.md) has coverage figures.
On x86-64 it reads AT&T syntax and, from `.intel_syntax noprefix` (or `prefix`)
to `.att_syntax`, GNU as's Intel syntax, in a `.s` file and an `asm` template:
the destination first, registers and immediates bare, memory as
`size ptr seg:[base + index*scale + disp]` or `sym[index]`, `offset sym` for an
address, a name `.set` or `.equ` gives a value as an immediate and any other
bare name as memory but as a branch target, MASM's `0FFh`, and AVX-512
decorations. Both syntaxes take the AVX-512 rounding controls (`{rn-sae}` ..
`{rz-sae}`, `{sae}`) and the gathers' and scatters' vector-indexed addresses.
The `ptr` width sizes an instruction no general register sizes.
An immediate operand holding a link-time address (`i`, `X`, AArch64 `S`)
prints as its symbol and offset, which a branch, an `adrp` or a RIP-relative
operand takes.
On the Windows targets it takes GNU as's `.seh_*` unwind directives, which
give the function its PE unwind row: x64's `.seh_pushreg`, `.seh_stackalloc`,
`.seh_setframe` (rbp) and `.seh_savexmm`, and arm64's save, allocation,
frame-pointer, and `.seh_nop` forms, one per prologue and epilogue
instruction, with `.seh_startepilogue` / `.seh_endepilogue`. A language
handler (`.seh_handler`) is refused. The `.def` / `.scl` / `.type` /
`.endef` block is accepted.
File-scope `asm(...)` belongs to no function: its text reaches the object as
written, and the assembler and linker resolve the names in it. Naming a
`static` definition there does not keep the definition; mark it
`__attribute__((used))`. A `static` named in a
template inside a function body is kept.

Where the Intel SDM and GNU as encode an x86 instruction differently, badc
follows the SDM, and the operand width as written selects the encoding. Six
forms differ from GNU as. With a 64-bit register, `mov` to and from a segment
register (`8C`, `8E`), `sldt`, `str`, `lar`, and `lsl` (`0F 00 /0`,
`0F 00 /1`, `0F 02`, `0F 03`) take the `REX.W` prefix, which GNU as omits and
clang emits. Both forms write 16 bits and zero the rest. `smsw` with a 64-bit
register keeps `REX.W` in GNU as too, and the control- and debug-register moves
take no prefix in either.

**Assembler names.** `T name asm("label")` on an object or a function, at file
or block scope, sets the assembler symbol name the declaration emits. The
identifier stays the lookup key, the redeclaration match, and the name
diagnostics use. The label composes with `extern`, `static`, `weak`, `alias`,
and the visibility attributes, and reaches the object writers, the linker, and
inline-asm references to the name. Two declarations of one identifier with
different labels are rejected. A label on an automatic object is ignored with
a warning (`ignored-asm-label`). The symbol is the label as written. On
Mach-O, which spells the C name `f` as `_f`, `asm("_f")` names the symbol of
the C name `f` and `asm("f")` a symbol without the underscore; asm text names
symbols the same way. An `alias("target")` names the label without that
underscore.

**Attributes.** `__attribute__((...))`, `__declspec(...)`, and C23 `[[...]]`
attributes are parsed, after an enumeration constant too (C23 6.7.2.2p1).
These take effect:

| attribute | effect |
|-----------|--------|
| `packed` | Packs a structure or union. An anonymous union inside a packed structure keeps its members overlapping. |
| `aligned(N)`, `aligned`, `_Alignas` | Sets the alignment; bare `aligned` takes `__BIGGEST_ALIGNMENT__`: 16, and on x86-64 32 under AVX and 64 under AVX-512F. |
| `section("name")` | Places the object or function in that section. On Mach-O a name with a comma is a section specifier, `segname,sectname[,type[,attributes[,stub size]]]`, read as clang reads it; the types other than `regular`, `zerofill`, `coalesced`, and the literal types are refused, as are segments other than `__TEXT`, `__DATA`, and `__DATA_CONST` and zero-fill outside `__DATA`. A name without a comma, which clang refuses, names a section of `__TEXT` for a function or read-only data and of `__DATA` for writable data. In an ELF or Mach-O image a function's section is a section of its own ahead of `.text` or `__text`, where GNU ld places it after `.text` and ld64 after `__stubs`. |
| `alias("target")` | Defines the name as an alias of `target`. |
| `visibility("kind")` | `default`, `hidden`, `protected` or `internal`, written to the ELF symbol. |
| `weak` | A weak definition or reference. On Mach-O a reference binds as a weak import, and the link fails when no input defines the name, as under ld64. |
| `weak_import` | Mach-O only: as `weak`. |
| `selectany` | The link keeps one unit's definition. |
| `used` | Keeps a definition nothing references. |
| `naked` | The function has no prologue or epilogue. Its statements besides `asm` are those that need no frame: an object whose address is not taken lives in a register at every optimization level; a call, an object in memory, or a read of a parameter is refused. |
| `always_inline`, `noinline`, `gnu_inline` | Inlining control. `always_inline` applies without `-O` too. |
| `ms_abi`, `sysv_abi` | The x86-64 calling convention of a function or of a function pointer's pointee. A variadic function uses `__builtin_ms_va_list` or `__builtin_sysv_va_list` where it is not the target's. Ignored on AArch64. |
| `cleanup(fn)` | Calls `fn` on every exit from the scope, `goto` and `asm goto` included. A jump into the scope past the declaration is rejected. |
| `constructor`, `destructor` | Runs the function before or after `main`, with an optional priority. A destructor runs after the `atexit` handlers, as the C library walks `.fini_array`; on macOS each unit's destructors of a priority are registered with `atexit` after its constructors of that priority, as Apple clang does by default. |
| `noreturn` | As `_Noreturn`. |
| `unused`, `maybe_unused` | Silences the unused-entity warnings. |
| `vector_size(N)` | Makes a vector type. |
| `mode(M)` | The integer or floating type of machine mode `M`. |
| `transparent_union` | A parameter of the union type accepts an argument of any member's type. |
| `designated_init` | A positional initializer for the structure is diagnosed. |
| `no_instrument_function` | No `-pg` profiling call. |
| `no_stack_protector` | No stack canary under `-fstack-protector*`. |
| `uninitialized` | The automatic object is exempt from `-ftrivial-auto-var-init`. |
| `patchable_function_entry(N[,M])` | NOP padding at the function entry, as `-fpatchable-function-entry`. |
| `error("msg")`, `warning("msg")` | A call of the function left in the emitted code is an error (B4007 `attribute-error`) or a warning (B4008 `attribute-warning`) quoting the message. |
| `__declspec(thread)` | As `_Thread_local`. |
| `deprecated`, `deprecated("msg")` | A use of the function, object, structure member, enumerator, typedef, or tag is diagnosed (B3038 `deprecated-declarations`), quoting the message; a declaration whose specifiers name a deprecated type is diagnosed for each declarator that is not deprecated itself, as gcc does. A designator is not a use. |
| `availability(platform, ...)` | For the `macos` (or `macosx`) platform on a Darwin target, checked against the deployment target as clang checks it: a use of a declaration `deprecated=` at or before it is diagnosed as for `deprecated`, and one `obsoleted=` at or before it, `unavailable`, or `strict` and `introduced=` after it, is an error (B3039 `unavailable-declarations`); both quote clang's text and the `message=`. Other platforms' clauses, and all clauses on other targets, are parsed and ignored. A declaration introduced after the deployment target is neither weak-imported nor diagnosed. |
| `unavailable`, `unavailable("msg")` | A use of the function, object, enumerator, typedef, or tag is an error (B3039), quoting the message, as in clang. |
| `dllexport`, `dllimport` | PE targets: exports the definition; a dllimport reference reads the import-address slot `__imp_<name>`, as MSVC, mingw-w64 gcc and clang emit it. Elsewhere `dllimport` is ignored with a warning and `dllexport` without one. |

An attribute specifier sequence may precede any statement (C23 6.8),
including the body of an `if`, `else`, loop, or `switch`. The parser takes
both `[[...]]` and `__attribute__((...))` there. On a null statement,
`fallthrough` in either spelling suppresses `-Wimplicit-fallthrough`.
Other recognized attributes on a statement are ignored with a
`-Wattributes` warning. On a declaration, `format`, `pure`, and `const`
are parsed and discarded without a diagnostic.

`__has_attribute` answers 1 for each GNU attribute badc applies or accepts,
`dllexport` and `dllimport` on the PE targets only, `availability` on the
Darwin targets only, and 0 otherwise. `__has_c_attribute` answers
202311 for `deprecated`, `fallthrough`, `maybe_unused`, `noreturn`, and
`_Noreturn`, and 0 for `nodiscard`, `unsequenced`, and `reproducible`,
which are parsed and discarded: a discarded result is not diagnosed. A
`gnu::` name answers as `__has_attribute` does, and a `clang::` name 1 for
`availability`, `unavailable`, and `address_space`, and on the Wasm targets
for `import_module`, `import_name`, and `export_name`. The `[[...]]` form
applies the GNU attributes as `__attribute__` does, with or without the
`gnu::` prefix: `[[gnu::section("x")]]` places the declaration in section
`x`. gcc and clang ignore a GNU attribute written there without the
prefix. TODO(#3326): ignore it with a warning, as they do.

**Vector arguments.** A `vector_size(N)` value crosses a call in the SIMD
argument registers. The System V AMD64 psABI (3.2.3) classes a 16-byte vector
SSE and SSEUP and gives it one `xmm0`-`xmm7` register. AAPCS64 (6.4.2, stage
C.1) assigns a 64- or 128-bit short vector to `v0`-`v7`. A result is returned
in `xmm0` or `v0`. A variadic vector uses the same registers, counted in `al`
on System V and read back from the vector save area. Windows x64, and with it
a function with `ms_abi`, passes a vector of 16 or 32 bytes by implicit
reference and returns it in `xmm0` or `ymm0`, as MSVC does; gcc returns 32
bytes from an `ms_abi` function through the hidden pointer. macOS
arm64 puts variadic arguments on the stack, as its variant of AAPCS64 states.
On System V a named 32-byte vector argument or result takes one ymm register,
counted with `xmm0`-`xmm7`, as the psABI passes `__m256` under AVX, which the
x86-64-v3 baseline has; an unnamed one goes to memory, and so does a 64-byte
vector, as the psABI passes `__m512` without AVX-512, under `-mavx512f` too.
A structure or union with a 32-byte vector is in the ymm register where its
other members leave the class of each eightbyte as the vector has it, as a
second vector or a `double` at the start of a union does. AAPCS64 passes a vector wider than 16 bytes by reference. A
floating-point vector of one element also goes to memory on System V
([Divergences](#argument-passing-the-abi-documents-leave-open)). A struct of
two to four vectors of one width, an AAPCS64 homogeneous vector aggregate,
takes one of `v0`-`v7` per vector.

**Stack arguments aligned above 16 bytes.** On x86-64 System V an argument in
memory is at a multiple of its type's alignment (psABI 3.2.3): 32 for a 32-byte
vector, 64 for an `_Alignas(64)` structure. `rsp` has the largest of these at
the call, and `va_arg` rounds the overflow area up to it (3.5.7). AAPCS64 places
a stack argument at a multiple of 8 or 16 (6.8.2), and Microsoft x64 passes such
a type by reference. A parameter has the alignment of its type (C17 6.7.5) on
every target, where the caller's copy has less as well.

### Intrinsic headers

On the x86-64 targets the compiler's own headers provide a subset of the
Intel intrinsics, reached through `<x86intrin.h>` or `<immintrin.h>`. Most
operations lower to the instruction the Intel SDM gives for them, through
`__builtin_ia32_*` builtins with gcc's names. The composition intrinsics
(`_mm_set*`, `_mm_setr*`, `_mm_cvtsi*`), `_mm_loadl_epi64`,
`_mm_storel_epi64`, the 16-, 32-, and 64-bit `_mm_loadu_si*` and
`_mm_storeu_si*`, the SSE3 floating operations, the `__m64` operations,
`_mm_testz_si128`, `_mm_testc_si128`, and the string compares are written lane
by lane over the vector extension; the `__m64` ones use no MMX register. A
256-bit vector is a value in a ymm register. An operation outside the subset
is absent, so a unit that needs one fails at the undeclared name.

| header | contents |
|--------|----------|
| `<mmintrin.h>` | MMX: gcc's `__m64` operations and their `_m_` names; `_mm_empty` executes `emms`. |
| `<xmmintrin.h>` | SSE: `__m128`, `_MM_SHUFFLE`, MXCSR access, `_mm_sfence`, `_mm_pause`, `_mm_prefetch` with the `_MM_HINT_*` hints; the packed and scalar single-precision arithmetic, minimum, maximum and square root, `cmp*`, `comi*` and `ucomi*` compares, conversions, `_mm_set*`, loads, stores, shuffles, interleaves and `_mm_movemask_ps`; `_mm_rcp_*` and `_mm_rsqrt_*` as the exact quotient, within the instructions' error bound; logic and the `__m64` operations. |
| `<emmintrin.h>` | SSE2 on `__m128i`: add and subtract, saturating add and subtract, `_mm_sad_epu8`, `_mm_mullo_epi16`, `_mm_mulhi_epi16` / `_epu16`, `_mm_madd_epi16`, `_mm_avg_epu8` / `_epu16`, `_mm_min_*` and `_mm_max_*`, logic, compares, packs, interleaves, shifts by an immediate or a vector count, the byte shifts under both names, shuffles, element access, `_mm_movemask_epi8`, `_mm_move_epi64`, loads and stores, the non-temporal stores as ordinary ones and `_mm_maskmoveu_si128` byte by byte, `_mm_clflush`, `_mm_undefined_*`; `_mm_set*`, `_mm_setr*` and `_mm_cvtsi*`; `_mm_mul_epu32`; on `__m128d`, the double-precision counterparts of `<xmmintrin.h>`'s operations and the conversions between `__m128`, `__m128d` and `__m128i`; `_mm_shuffle_pd`; the `__m128`, `__m128i` and `__m128d` casts; the fences. |
| `<pmmintrin.h>` | SSE3: `addsub`, horizontal add and subtract, `lddqu`, the duplicating moves and loads, `monitor` and `mwait`. |
| `<tmmintrin.h>` | SSSE3: `_mm_shuffle_epi8`, `_mm_maddubs_epi16`, `_mm_abs_*`, `_mm_sign_*`, the horizontal sums and differences, `_mm_mulhrs_epi16`, `_mm_alignr_epi8` and the `__m64` forms. |
| `<smmintrin.h>` | SSE4.1: the minimums and maximums, `_mm_mullo_epi32`, `_mm_mul_epi32`, `_mm_packus_epi32`, `_mm_cmpeq_epi64`, the `_mm_cvtepi*` and `_mm_cvtepu*` extensions, the blends, the element extracts and inserts, `_mm_testz_si128` / `_testc` / `_testnzc` and the `_mm_test_*` forms, `_mm_round_*`, `_mm_floor_*` and `_mm_ceil_*` with the `_MM_FROUND_*` modes, `_mm_dp_ps` / `_pd`, `_mm_minpos_epu16`, `_mm_mpsadbw_epu8`, `_mm_stream_load_si128`; SSE4.2: `_mm_cmpgt_epi64`, the `_mm_cmpestr*` and `_mm_cmpistr*` string compares with the `_SIDD_*` controls, `_mm_crc32_u8`, `_u16`, `_u32` and `_u64`. |
| `<nmmintrin.h>` | SSE4.2, through `<smmintrin.h>`. |
| `<wmmintrin.h>` | AES-NI and `_mm_clmulepi64_si128`. |
| `<immintrin.h>` | The above; AVX2's integer operations on `__m256i` and their 128-bit forms: loads, stores, the non-temporal transfers, the split 128-bit transfers, `_mm256_setzero_si256`, `_mm256_set*` and `_mm256_setr*`, the broadcasts, the 128-bit casts, extract and insert, the element extracts and inserts, logic, `_mm256_testz_si256` / `_testc` / `_testnzc`, add and subtract, saturating, averages, products, `_mm256_madd_epi16`, `_mm256_maddubs_epi16`, `_mm256_sad_epu8`, `_mm256_mpsadbw_epu8`, minimums and maximums, `abs`, `sign`, the horizontal sums and differences, the compares, `_mm256_movemask_epi8`, packs and interleaves, the shifts by an immediate, a vector count and a count per lane, the byte shifts and `alignr`, the shuffles and permutes, the blends, the sign and zero extensions, the masked loads and stores and the gathers; of AVX on `__m256` and `__m256d`, the arithmetic, minimum, maximum and square root, logic, `addsub` and the horizontal forms, `_mm256_cmp_ps` / `_pd` and `_mm_cmp_ps` / `_pd` / `_ss` / `_sd` by all 32 predicates, conversions, rounding, `_mm256_dp_ps`, `_mm256_set*`, loads, stores, the masked loads and stores, broadcasts, casts, 128-bit extract and insert, permutes, shuffles, interleaves, blends, `_mm*_test*_ps` / `_pd` and `_mm256_movemask_ps` / `_pd` -- the compares, `_mm256_dp_ps`, the roundings, the blends, and the permutes by a register one VEX instruction each, the rest built from the SSE operations on the two halves; the FMA3 forms, 128- and 256-bit; F16C's `_cvtsh_ss`, `_cvtss_sh`, `_mm_cvtph_ps`, `_mm_cvtps_ph`, and their 256-bit forms from the SDM's operation, on any processor; `_mm_clflushopt`, `_mm_clwb`, `_fxsave`, `_fxrstor`, `_xsave`, `_xrstor`, and their 64-bit forms; of AVX-512F with VL, `_mm_cvtps_epu32`, `_mm_cvttps_epu32`, `_mm_cvtepu32_ps` and their 256-bit forms; `_rdrand*_step`, `_rdseed*_step`, `_xgetbv`, `_mm_popcnt_u32` and `_mm_popcnt_u64`; BMI1, BMI2, LZCNT and ADX (`_tzcnt_*`, `_lzcnt_*`, `_andn_*`, `_bextr_*`, `_blsi_*`, `_blsmsk_*`, `_blsr_*`, `_bzhi_*`, `_pdep_*`, `_pext_*`, `_mulx_*`, `_addcarry_*`, `_addcarryx_*`, `_subborrow_*`, and MSVC's `_rorx_*`, `_sarx_*`, `_shlx_*` and `_shrx_*` on Windows), each the instruction's result on any processor; VAES and VPCLMULQDQ (`_mm256_aesenc_epi128`, `_aesenclast_`, `_aesdec_`, `_aesdeclast_` and `_mm256_clmulepi64_epi128`) as the AES-NI and PCLMULQDQ instruction on each lane; the SHA extensions (`_mm_sha1rnds4_epu32`, `_mm_sha1nexte_epu32`, `_mm_sha1msg1_epu32`, `_mm_sha1msg2_epu32`, `_mm_sha256rnds2_epu32`, `_mm_sha256msg1_epu32` and `_mm_sha256msg2_epu32`) from the SDM's operation, on any processor; MSVC's `_XCR_XFEATURE_ENABLED_MASK`. |
| `<x86intrin.h>` | The above and the scalar set: byte swaps, bit scans, rotates, `rdtsc`, `rdtscp`, `rdpmc` and the RFLAGS access. |
| `<{avx,avx2,fma,f16c,sha,vaes,vpclmulqdq,rdseed,bmi,bmi2,lzcnt,adx,xsave,clflushopt,clwb,prfchw}intrin.h>`, `<avx512{f,bw,dq,vl,cd,vnni,vlbw,vldq}intrin.h>`, `<x86gprintrin.h>`, `<ia32intrin.h>` | `<x86intrin.h>`, under the name gcc and clang give each extension's header. A unit may include one directly, where gcc and clang require `<immintrin.h>` or `<x86gprintrin.h>` ahead of it. |

On windows-x64, `<windows.h>` includes `<x86intrin.h>`, as mingw-w64's
winnt.h does; under `--msvc` it does not, as the SDK's winnt.h does not.

Of AVX-512 (AVX512F, BW, DQ, CD, VL and VNNI, and VPCLMULQDQ; declared
whatever the options, which define the `__AVX512*__` macros): the integer
operations on `__m512i` -- loads, stores, `set`, casts, the 128- and 256-bit
extracts and inserts, arithmetic, logic, shifts, permutes, `sad`, the dot
products and the reductions -- the compares into a mask by predicate
(`_MM_CMPINT_*`), the blends, the masked moves and transfers at each vector
length, the mask operations, and the `__m512` / `__m512d` arithmetic. Not
provided: the rest of AVX-512's floating-point and conversion forms, and the
`_mm_reduce_*_epi8` / `_epi16` sequences. `_mm_load_si128` and `_mm_store_si128` use the unaligned move.
An intrinsic whose last operand its instruction encodes as an `imm8` is a
macro, so the operand reaches the instruction as a constant at every
optimization level; a lane move written over the vector
extension takes its selector as an argument. The rest are inlined at every optimization level, except those of several
statements, which are `static inline` and stay calls without `-O`.

On the AArch64 targets `<arm_neon.h>` provides the ACLE Advanced SIMD
intrinsics, and `<intrin.h>` includes it on windows-arm64 as MSVC's includes
its own NEON header. Each is the instruction the ACLE maps it to, on every
element type the ACLE defines it for: the 64- and 128-bit vectors,
`poly128_t`, and the structures of two to four vectors. The AES, SHA, SM3,
SM4, dot-product, and int8 matrix forms are declared whatever the options. Not
provided: float16 and bfloat16, which need `__fp16` and `__bf16`, the
complex-arithmetic forms (FEAT_FCMA), and the FEAT_LRCPC3 lane loads and
stores. `<arm_acle.h>` carries the barrier, hint, data-processing, CRC32,
JSCVT, FRINTTS, RNG, floating-point (`__sqrt`, `__fma`), prefetch (`__pld`,
`__pli`), and special-register intrinsics.

`<arm_sve.h>` provides the ACLE SVE types and a subset of the SVE intrinsics,
which its opening comment lists, on every AArch64 target. The types are
sizeless: `sizeof` of one, and a structure or union member of one, are
errors (B2021). An SVE argument or result follows the SVE procedure call
standard: `z0`-`z7` and `p0`-`p3` carry them and the rest pass by reference;
a function that takes or returns one, or is declared with
`__attribute__((aarch64_sve_pcs))`, preserves `z8`-`z23` and `p4`-`p15` in
full, and its ELF symbol is marked `STO_AARCH64_VARIANT_PCS`. As the subset is
partial, `__ARM_FEATURE_SVE` stays undefined and `-march=` / `-mcpu=` refuse
`+sve`. Under `--interp` the vector length is 128 bits.

### MSVC

- `#pragma warning(push)`, `pop`, `disable : N`, `enable`, `default`, `error`,
  `once`, and `suppress`, with MSVC's meanings: `error` makes the diagnostic an
  error, `once` reports it once, and `suppress` covers the next line only. `N`
  is a `B` code or an MSVC warning number badc carries as an alias. The Borland
  and Watcom form `#pragma warn -N` is accepted too.
- `__pragma(...)`, MSVC's counterpart of `_Pragma`.
- Structured exception handling on the PE targets: `__try`, `__except`,
  `__finally`, `__leave`, and `GetExceptionCode`, `GetExceptionInformation`,
  and `AbnormalTermination`, with cl's placement rules. A linked image carries
  scope tables for `__C_specific_handler`. A filter other than the constant
  `EXCEPTION_EXECUTE_HANDLER`, and a `__finally` block, are funclets that reach
  the function's objects through the frame the handler passes them; they nest
  inside a `__finally` block to any depth. A `__finally` block may allocate on
  its stack; a filter may not (cl's C2494). `longjmp` unwinds, running the
  `__finally` blocks it passes. The tables interoperate with cl's objects, and
  across a DLL boundary with cl's code in either module. cl for ARM64 rejects
  an `__except` inside a `__finally` block (C2702); badc accepts it there too.
  `--interp` and `--jit` refuse a `__try` region.
- `__COUNTER__` and `__BASE_FILE__`.
- `#pragma section("name", ...)` and `__declspec(allocate("name"))` on the
  PE targets: the object goes to the named section, as with GNU `section`, and
  the image keeps it under the name's first eight bytes.
- `#pragma data_seg`, `const_seg`, `bss_seg`, and `code_seg`, with their
  `push` / `pop` forms, and `#pragma alloc_text` on the PE targets: a
  definition without a section of its own takes the one in effect for its
  kind. The image keeps each named section under its name, a code section
  ahead of `.text` with its functions' unwind rows and `__try` scopes.
- `#pragma comment(lib, "name")`, a default library, which the link resolves
  after its inputs as it resolves `-l<name>`, and on the PE targets
  `#pragma comment(linker, "options")`, link.exe options the object carries as
  cl's `.drectve` does: `/EXPORT:` (under another name, or forwarded as
  `name=dll.export`; `,DATA`), `/INCLUDE:`, `/DEFAULTLIB:`, `/alternatename:`,
  `/FAILIFMISMATCH:`, `/merge:`, and `/GUARDSYM:`, which changes nothing in an
  image without Control Flow Guard tables. Elsewhere it warns and is ignored, as in
  clang. `#pragma detect_mismatch("name", "value")` gives the object cl's
  `/FAILIFMISMATCH:"name=value"`. Macros in the operands expand.
- `<intrin.h>` on the Windows targets is the compiler's own, like the
  intrinsic headers: MSVC's include directory, a system directory, does not
  supply it. A project's own `<intrin.h>` in
  a `-I` directory is used. On arm64 `<arm64_neon.h>`, which MSVC's
  `<intrin.h>` includes, is the compiler's `<arm_neon.h>`: the vector types are
  the Arm C Language Extensions' distinct types, and MSVC's `__n64` /
  `__n128` unions are storage the intrinsics do not take.
- MSVC's inline linkage on the PE targets, in place of C99 6.7.4p6-p7, as MSVC
  and clang's `*-windows-msvc` targets apply it to C. An inline function of
  external linkage without `gnu_inline` is emitted, as an
  `IMAGE_COMDAT_SELECT_ANY` definition, by each unit that references it and by
  no other; the link keeps one. A unit with a declaration that spells `extern`
  emits it even when nothing references it. `__inline`, `_inline`, and
  `__forceinline` are keywords; `__forceinline` is `inline` with
  `always_inline`.
- On windows-x64 the string intrinsics `__stosb`, `__stosw`, `__stosd`,
  `__stosq`, `__movsb`, `__movsw`, `__movsd`, and `__movsq` lower to `rep stos`
  and `rep movs`, and the system intrinsics a kernel-mode driver calls to
  their instructions: the control, debug, and model-specific registers
  (`__readcr0`, `__writedr`, `__readmsr`, `__readpmc`, `_xsetbv`), the
  descriptor tables, `__invlpg`, `_invpcid`, `__segmentlimit`, `__wbinvd`,
  `_disable` and `_enable`, the VMX family (`__vmx_on` through
  `__vmx_vmwrite`, returning 0, 1, or 2 as the instruction succeeds or fails
  with or without a VM-instruction error), the SVM family (`__svm_clgi`
  through `__svm_vmrun`) and port I/O (`__inbyte` through
  `__outdwordstring`), `__int2c` and `_m_prefetchw`.
- A definition of an intrinsic's name outside a system header is an error,
  as cl's C2169 is: calls lower to the intrinsic and would never reach it.
  `#pragma function(name, ...)` makes the names functions, which calls
  reach and a unit may define; `#pragma intrinsic(name)` takes that back.
- The `_Interlocked` intrinsics are each one atomic instruction:
  `lock`-prefixed on x64, and the FEAT_LSE form on arm64, with the `_acq`,
  `_rel`, and `_nf` orders. cl emits the LSE form under `/arch:armv8.1`; its
  default calls out-of-line helpers. `<windows.h>` maps winnt.h's Interlocked
  names onto them, the Acquire, Release, and NoFence spellings as winnt.h
  does. The `_InterlockedNand`, `_InterlockedMax`, `_InterlockedMin`,
  `_InterlockedUMax`, and `_InterlockedUMin` families are a compare-exchange
  retried after a load, and `_interlockedadd` yields the sum.
- `__int8`, `__int16`, `__int32`, and `__int64` on the Windows targets.
- `--msvc`, off by default and taken by the Windows targets only, gives the
  identity of cl 19.28, the first with `/std:c17`: `_MSC_VER` 1928,
  `_MSC_FULL_VER`, `_MSC_BUILD`, `_MSC_EXTENSIONS`, `_INTEGRAL_MAX_BITS`, and
  `_M_X64` / `_M_AMD64` or `_M_ARM64`. `__STDC__` is then undefined, as cl
  leaves it without `/Zc:__STDC__`, so the SDK headers that test it take their
  Microsoft layouts; `__STDC_VERSION__` stays, and `__STDC_NO_ATOMICS__` and
  `__STDC_NO_VLA__` are `1`, as under cl's `/std:c17`. A quoted `#include` searches cl's way: the including file's directory, then those of the files that include it, innermost first, out to the primary source's, before the `-I` directories. A tag a parameter
  list declares takes the enclosing scope, as cl gives it (warning C4115),
  where C17 6.2.1p4 limits it to the list. Any two vector types of one size
  convert implicitly. The four constraint violations gcc 14 makes errors and
  its `-fpermissive` lowers -- an incompatible pointer or integer-pointer
  conversion, an implicit `int`, a `return` that disagrees with the function's
  type -- are warnings, as cl reports them; `-fno-permissive` makes them errors. The Microsoft extensions above apply with or without
  it. `-include msvc_compat.h` adds the MinGW identity
  and the calling-convention and SAL no-ops.

### badc-specific

- `#pragma dylib`, `#pragma binding`, and `#pragma export`: per-target loader
  symbol resolution, and the functions and objects a shared library exports. A
  struct passed to or returned from a bound import by value follows the
  platform ABI like any other call.
- `#pragma intrinsic(<name>)` binds a library name to an intrinsic badc
  lowers. The bundled headers reach `sqrt` and `fma` this way, and MSVC's
  `_byteswap_*` lower to a byte swap once a pragma names them. Under
  `-fno-builtin`, and for a name `-fno-builtin-<name>` names, it binds only
  reserved names (7.1.3); `alloca` is a macro
  over `__builtin_alloca`, as in the glibc and macOS headers. With `--gnu` and
  `-std=gnu*`, `alloca` is the builtin by its name, whatever declares it. A name that is
  no builtin draws B1007 (cl's C4163) unless one of badc's intrinsic headers
  declares it in the unit, as the `_mm_*` functions are.
- `#pragma entrypoint(<name>)` replaces `main` as the entry point, for example
  with `WinMain`.
- `#pragma subsystem(<kind>)` sets the PE optional header's `Subsystem` field
  and is ignored on the other targets. `--subsystem=` takes the same kinds.
  Each is accepted in any case and with `-` for `_`:

  | kind | subsystem |
  |------|-----------|
  | `console`, `cui` | Windows console, the default |
  | `windows`, `gui` | Windows GUI |
  | `native`, `nt` | native, with the C runtime from ntdll.dll |
  | `driver` | native kernel-mode driver, with the C runtime from ntoskrnl.exe |
  | `efi_application`, `efi_boot_service_driver`, `efi_runtime_driver`, `efi_rom` | the EFI subsystems |

- `_Pragma(<string-literal>)` (C99 6.10.9) runs as the destringized
  `#pragma`, also when the `#x` stringize produces the operand
  (`_Pragma(#x)`).
- `--interp` runs the program in the SSA interpreter with pointer tracking,
  `--jit` lowers it in-process and runs it as an image runs: `main` on the
  process's initial thread, `exit`, `atexit` and their family the C
  library's, and `main`'s return ending the process through `exit` (C17
  5.1.2.2.3). `--dump-ssa` prints the SSA. The interpreter implements a
  subset of the library; a call it has no implementation for is reported
  when the call is reached.
- `-H` and `--show-includes` print the include trace on stderr: one line per
  include, with leading dots for depth and the path the include resolved to.
  A header from the compiler's own in-binary set has no path and prints its
  name, and a repeated include that the guard or `#pragma once` dropped is
  marked `(cached)`.
- The `-M` dependency options: `-M`, `-MM`, `-MD`, `-MMD`, `-MF`, `-MT`,
  `-MQ`, `-MP`, and the `-Wp,-MD,<file>` and `-Wp,-MMD,<file>` spellings.
  `-MM` and `-MMD` leave out system headers: the compiler's own headers, the
  `-isystem` directories, and the system fallback directories. A header from
  `-I`, `-iquote`, or the including file's directory is a user header; the
  unused-binding warnings draw the same line. A header from the in-binary set
  has no file and is never a prerequisite.
- The `__has_include`, `__has_include_next`, `__has_builtin`,
  `__has_attribute`, `__has_feature`, and `__has_extension` operators.
  `__has_feature` reports the C11 features (`c_alignas`, `c_alignof`,
  `c_atomic`, `c_generic_selections`, `c_static_assert`, `c_thread_local`)
  from C11 on, and `enumerator_attributes` and
  `attribute_deprecated_with_message` in every edition; `__has_extension`
  reports all of them in every edition, as gcc does.
- A directive name badc does not implement is an error in a group that is
  not skipped (`directive`, B1010); `#ident` and `#sccs`
  are accepted without effect. `#import`, a GNU extension, includes its
  file unless the unit has read it already, the primary source included,
  and later includes of the file are dropped as under `#pragma once`, as
  gcc and clang do. Under `--gnu` it warns outside a system header, as
  gcc's `-Wdeprecated` does (`import-preprocessor-directive-pedantic`,
  B1017). A missing `#include` file is an error.
- C23 6.10.4 `#embed` is accepted in every edition: the `limit`, `prefix`,
  `suffix`, and `if_empty` parameters, the `gnu::offset` / `clang::offset`
  parameter, the `__has_embed` operator, and the
  `__STDC_EMBED_NOT_FOUND__` / `__STDC_EMBED_FOUND__` / `__STDC_EMBED_EMPTY__`
  values. `#embed "..."` searches the including file's directory and then the
  `--embed-dir` directories; `#embed <...>` searches only the latter. An unknown `#pragma` warns
  too (`unknown-pragmas`, B1004), except that pragmas headed `pack`, `once`,
  `STDC`, `GCC`, `clang`, `region`, or `endregion` are accepted silently.
- The predefines `__BADC_VERSION__` and `__BADC_TARGET__`, both string
  literals, on every target, `__BADC_WINDOWS__` on the Windows targets, and
  `__BADC_JIT__` or `__BADC_INTERP__`, `1` under `--jit` or `--interp`.
- A `#if` or `#elif` condition accepts a string operand in one position: as an
  operand of `==` or `!=` whose other operand is also a string. The operand is
  a string literal, with any encoding prefix and its escapes left undecoded, or
  a macro that expands to one. The two strings compare by spelling, prefix
  excluded: `#if __BADC_TARGET__ == "macos-aarch64"`,
  `#if __BADC_VERSION__ != "0.1.0"`. C99 6.10.1p4 restricts `#if` to an integer
  constant expression; badc admits this comparison so the string-valued
  predefines can select source. A string anywhere else is an error naming the
  operator, whether or not that operand is evaluated: the whole condition, an
  operand of a unary, arithmetic, bitwise, shift, relational, or logical
  operator, a `?:` condition or arm, or the other side of an integer in `==`
  or `!=`. Adjacent string literals do not concatenate. An identifier left
  after macro expansion is 0, as in C99.

## Roadmap

1. Structured exception handling under `--interp` and `--jit`.
2. ELF import versions for a named library: a link that names a real shared
   object (`-L <sysroot>/lib -lc`) takes that library's version data, so it can
   bind a definition whose interface differs from the one the bundled headers
   declare.
