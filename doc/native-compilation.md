# Native compilation

badc compiles and links for thirteen targets from any host. It carries its own
assembler and linker, so a build needs no `ld`, `lld`, `wasm-ld`, or
`link.exe`. This page
covers the targets, object and image formats, the linker, the bundled headers
and their library bindings, the instruction-set baseline, optimization, and the
code-generation options for kernel and firmware builds.

The Cargo workspace has three crates. The seven frontends in `badc`
supply a `Program` and its function bodies to
[`badc_codegen`](../src/badc_codegen). C lowers reachable functions on demand. C3, Fortran,
Hare, Modula-2, Rust, and Zig supply SSA directly. The same code selects the
reachable bodies, optimizes them, allocates registers, and assembles
instructions. [`badc_backend`](../src/badc_backend) depends on `badc_codegen`, writes object files and images, links
programs, and runs them through the JIT or interpreter. `src/runtime`
compiles the bundled sources and supplies their definitions and library
bindings to those stages. Neither lower crate depends on a language frontend.
Applications can continue to import compiler types through `badc`.

## Contents

- [Targets](#targets)
- [Instruction-set baseline](#instruction-set-baseline)
- [Objects, archives, and libraries](#objects-archives-and-libraries)
- [Linking](#linking)
  - [Undefined and weak references](#undefined-and-weak-references)
  - [Unwind tables](#unwind-tables)
- [WebAssembly and WASI](#webassembly-and-wasi)
- [Language and predefined macros](#language-and-predefined-macros)
- [Headers and bindings](#headers-and-bindings)
  - [The Windows C runtime](#the-windows-c-runtime)
  - [Build settings in pragmas](#build-settings-in-pragmas)
  - [Windows subsystems and default libraries](#windows-subsystems-and-default-libraries)
  - [Which headers a target has](#which-headers-a-target-has)
- [Runtime lookup](#runtime-lookup)
- [In-process JIT (`--jit`)](#in-process-jit---jit)
- [Optimizations](#optimizations)
- [Hardening and code-model knobs](#hardening-and-code-model-knobs)
  - [Reserved registers](#reserved-registers)
  - [Stack protector](#stack-protector)
  - [Stack clash protection](#stack-clash-protection)
  - [Automatic variable initialization](#automatic-variable-initialization)
  - [Frame size](#frame-size)
  - [AArch64 branch protection](#aarch64-branch-protection)

## Targets

| `--target=`     | also accepted                                                   | image  | data model |
|-----------------|-----------------------------------------------------------------|--------|------------|
| `macos-aarch64` | `aarch64-apple-darwin`, `arm64-apple-darwin`, and clang's versioned Darwin triples (`aarch64-apple-macosx14.0`, `arm64-apple-macos15`, `aarch64-apple-darwin24.1`) | Mach-O | LP64       |
| `linux-aarch64` | `aarch64-unknown-linux-gnu`                                     | ELF    | LP64       |
| `linux-x64`     | `linux-x86-64`, `x86_64-unknown-linux-gnu`                      | ELF    | LP64       |
| `windows-x64`   | `windows-x86-64`, `x86_64-pc-windows-gnu`, `x86_64-pc-windows-msvc` | PE32+  | LLP64      |
| `windows-arm64` | `windows-aarch64`, `aarch64-pc-windows-gnullvm`, `aarch64-pc-windows-msvc` | PE32+  | LLP64      |
| `corgos-aarch64` | `aarch64-unknown-corgos`                                       | ELF    | LP64       |
| `corgos-x64`    | `x86_64-unknown-corgos`                                         | ELF    | LP64       |
| `uefi-aarch64`  | `aarch64-unknown-uefi`                                          | PE32+  | LLP64      |
| `uefi-x64`      | `x86_64-unknown-uefi`                                           | PE32+  | LLP64      |
| `wasm32`        | `wasm32-unknown-unknown`                                        | WebAssembly | ILP32 |
| `wasm32-wasi`   | `wasm32-wasip1`                                                 | WebAssembly | ILP32 |
| `wasm64`        | `wasm64-unknown-unknown`                                        | WebAssembly | LP64  |
| `wasm64-wasi`   | `wasm64-wasip1`                                                 | WebAssembly | LP64  |

The default is the host. `-target <spec>` and `--target <spec>` are the same
as `--target=<spec>`. On `linux-x64`, `-m16` and `-m32` assemble an
assembly unit into an ELF32 i386 object. badc generates no i386 code, so a C
source under either flag is refused unless the command is `-E`.

Executables are position-independent: an ELF executable is `ET_DYN` (PIE), and
Mach-O and PE images always are. On Linux, `-no-pie` links the executable at
its link address (`ET_EXEC`):

- The startup runtime and the dynamic tables stay.
- Data pointers are final at link time, with no `R_*_RELATIVE` entries.
- The absolute relocations of a `-fno-pic` object resolve. A PIE refuses them,
  as GNU ld does; on x86-64 such an object addresses its jump tables with
  `R_X86_64_32S`.

The last of `-pie` / `-no-pie` wins, and `-c` and `--shared` ignore both.
`-no-pie` is refused for a Mach-O or PE target.

The startup runtime of a Linux executable calls the C library's
`__libc_start_main`, as the `crt1.o` of a system toolchain does. That runs the
constructors and `main`, and ends the process through `exit`. The loader then
runs the destructors of the executable and of its libraries.

`--freestanding` leaves out the embedded startup runtime. The program defines
the entry: `__c5_entry` by default, or the name `#pragma entrypoint` or
`--entry=` gives. On Linux the image is linked at its link address
(`ET_EXEC`) in two `PT_LOAD` segments, read-execute and read-write, as `ld`
lays out a static executable. It has no interpreter and no dynamic section
unless it calls a shared-library function. Then it has both, and badc warns
(`-Wfreestanding-import`). It has no C library (C17 5.1.2.1): a call of a
name only the target's C library defines is an undefined reference, as it is
in an EFI image and, for a name ntoskrnl.exe does not export, in a driver.
Calls the compiler emits itself, such as `memcpy` or `memset`, are the
program's to define. `-ffreestanding` is a compile option only: it sets
`__STDC_HOSTED__` to 0 and implies `-fno-builtin`.

The systems of the `corgos` and `uefi` targets have no C library and nothing
that starts a program, so these targets imply `--freestanding`. There the
functions that the compiler calls itself (`memcpy`, `memmove`, `memset`,
`memcmp`, `bcmp`, `strlen`, and its arithmetic helpers) join a link that needs
them and does not define them.

- `corgos`: an image is linked with `-T <script>`, is position-independent
  unless `-no-pie` says otherwise, and starts at `_start` or what the script
  names. C has `__corgos__`; `target_os` of Rust is `corgos`.
- `uefi`: an image is an EFI application that starts at `efi_main`, unless
  `--subsystem=` and `--entry=` or the pragmas say otherwise. C has
  `__UEFI__`; `target_os` of Rust and the OS tag of Zig are `uefi`. The
  firmware of an x86-64 machine does not enable the AVX state, so `uefi-x64`
  keeps to the general registers as under `-mgeneral-regs-only`. `-msse2`
  lifts that for a program that enables the state itself.

An EFI image can also be built for a Windows target: it is a PE image with an
EFI subsystem; see
[Windows subsystems](#windows-subsystems-and-default-libraries).

## Instruction-set baseline

On x86_64 badc assumes x86-64-v3: AVX, AVX2, FMA3, BMI1, BMI2, LZCNT, MOVBE, and
F16C on top of SSE4.2 and POPCNT, as in Intel Haswell, AMD Zen, and later. On
AArch64 it assumes what the Apple M1 implements, less Apple's own extensions:
ARMv8.4-A with FP16, DotProd, FHM, AES, PMULL, SHA3, and SHA512, plus FRINTTS,
FlagM2, SB, and SSBS from ARMv8.5-A, without BTI, BF16, or I8MM. The emitted
code may use any instruction of the set at any optimization level. A processor
that lacks one is not a target.

The WebAssembly targets (`wasm32`, `wasm32-wasi`, `wasm64`, and
`wasm64-wasi`) use the WebAssembly 2.0 core instruction set: the
sign-extension operators, bulk memory (`memory.copy` and `memory.fill`), and
the non-trapping float-to-int conversions, predefining `__wasm_sign_ext__`,
`__wasm_bulk_memory__`, and `__wasm_nontrapping_fptoint__`. `wasm64` and
`wasm64-wasi` use 64-bit memory and tables (`memory64` and `table64`): the
memory, and the function table a module declares when it takes a function's
address, carry the 64-bit index limits flag, and an engine runs the module
only if it accepts both. Node.js 22 accepts the 64-bit memory and rejects the
64-bit table. The test suites probe the engine for each with
`WebAssembly.validate` and record as a skip each module that declares one the
engine lacks; the fuzz scripts refuse a wasm64 target on such an engine. Each
proposal below is off by default, so a module uses only WebAssembly 2.0
unless a flag turns one on:

- `-msimd128`: 128-bit SIMD. GNU vectors of 16 bytes and the vectorizer's
  loops and SLP groups under `-O` lower to `v128` instructions. Defines
  `__wasm_simd128__`.
- `-mtail-call`: a call in tail position is a `return_call` or
  `return_call_indirect`. Defines `__wasm_tail_call__`.
- `-fwasm-exceptions`: `setjmp` and `longjmp` lower to the exception-handling
  instructions (`try_table` and `throw`) and a tag section. Defines
  `__wasm_exception_handling__` and `__WASM_EXCEPTIONS__`.
- `-matomics`: the threads proposal. Atomic operations lower to the atomic
  instructions and `atomic.fence`, memory is shared with a bounded maximum,
  thread-local storage is a passive `.tdata` segment that
  `__wasm_init_tls(ptr)` copies to the block `__tls_base` points at, and
  `__tls_size` and `__tls_align` describe it. Defines `__wasm_atomics__`.

`-mno-simd128`, `-mno-tail-call`, `-fno-wasm-exceptions`, and `-mno-atomics`
turn a proposal off again.

`-mno-sse` and `-mgeneral-regs-only` take the floating-point and vector
registers out of the set ([Hardening and code-model
knobs](#hardening-and-code-model-knobs)). Nothing else narrows it: the driver
does not apply an x86 `-march=` CPU without x86-64-v3 and reports it as
`unsupported-option` (B7007), an error `-Wno-error=unsupported-option` lowers
to a warning, and refuses `-mno-<ext>` for an extension of x86-64-v3 the code
generator emits, except a vector extension under `-mno-sse`. `-mtune=` takes a CPU name and changes nothing; an unknown
name is refused. A call of an `<arm_sve.h>` intrinsic emits SVE instructions,
which the AArch64 baseline lacks.

On x86-64 the 32-byte GNU vectors are values in the ymm registers, and a
function holding one executes `vzeroupper` before each call and return that
passes no such vector in a register. On System V a named 32-byte vector
argument or result travels in a ymm register, counted with the xmm argument
registers, as the psABI passes `__m256` under AVX; an unnamed one goes in
memory. On Windows an argument is passed by address, and a result returned in
ymm0, as MSVC has them.

Feature macros:

- x86-64 predefines the x86-64 base set: `__MMX__`, `__SSE__`, `__SSE2__`, `__SSE_MATH__`,
  `__SSE2_MATH__`, and `__FXSR__`. The x86-64-v3 macros (`__AVX2__`, `__FMA__`,
  ...) are predefined only for the extensions `-march=` and `-m<ext>` select,
  each with the extensions it implies; under AVX `__BIGGEST_ALIGNMENT__`, which a bare
  `aligned` attribute takes, is 32. `-m<ext>` takes the extensions whose
  intrinsics the headers carry -- SSE3 to SSE4.2, POPCNT, CRC32, AVX, AVX2,
  FMA, F16C, AES, PCLMUL, SHA, VAES, VPCLMULQDQ, RDRND, RDSEED, BMI, BMI2,
  LZCNT, ADX, XSAVE, CLFLUSHOPT, CLWB, PRFCHW, SAHF, CX16, and AVX-512F, BW,
  DQ, VL, CD, and VNNI -- and refuses any other; `-march=native` selects the
  host's. Under AVX-512F
  `__BIGGEST_ALIGNMENT__` is 64 and the 64-byte GNU vectors are values in
  the zmm registers. `-mno-sse` and `-mgeneral-regs-only` remove `__SSE__`,
  `__SSE2__`, `__SSE_MATH__`, and `__SSE2_MATH__`, the second one also
  `__MMX__`, and leave the extension set unchanged.
- AArch64 predefines the Arm C Language Extensions macros of an extension
  set: by default the Apple M1's on macOS and ARMv8-A's elsewhere, or what
  `-march=<arch>` or else `-mcpu=<cpu>` selects (`native` reads the host's),
  with `+<ext>` / `+no<ext>` modifiers; an extension brings those it
  requires. A macro is predefined only where badc carries what it promises:
  `__ARM_FP`, `__ARM_FEATURE_FMA`, `__ARM_NEON` (`<arm_neon.h>` carries the
  Advanced SIMD set; its 16-bit floating types need `__fp16`, which badc
  lacks), the CRC32, LSE atomics, RCPC, JSCVT, pointer authentication, BTI,
  RNG, AES, SHA-2, SHA3, SHA-512, SM3, and SM4 ones, the Advanced SIMD
  maxnum, rounding doubling multiply (QRDMX), dot product, FRINT, and int8
  matrix multiply (MATMUL_INT8) ones, and the platform's (`__ARM_ARCH`,
  `__ARM_SIZEOF_WCHAR_T`, ...). `<arm_sve.h>` carries the sizeless SVE
  types, the SVE procedure call standard, and a subset of the SVE
  intrinsics on every AArch64 target; as the subset is partial,
  `__ARM_FEATURE_SVE` is withheld and `+sve` is refused. The macros of the
  other extensions whose intrinsics the headers lack -- SVE2, SME, FP16,
  BF16, complex arithmetic, and others -- are withheld, and a modifier
  enabling one of them is refused.
  `-mgeneral-regs-only` drops the floating-point and SIMD extensions.
  `<arm_acle.h>` carries the barrier, hint, data-processing, CRC32, JSCVT,
  FRINTTS, RNG, floating-point (`__sqrt`, `__fma`), prefetch (`__pld`,
  `__pli`), and special-register intrinsics.

## Objects, archives, and libraries

One `badc` invocation can mix `.c` and assembly sources, objects, and archives:

```sh
badc -c foo.c bar.c               # writes foo.o and bar.o
badc -o app foo.o bar.o           # links them
badc --ar -o libfoo.a foo.c bar.c # compiles and archives, with a symbol index
badc -o app main.c -L. -lfoo      # links against libfoo.a
```

`-c` writes one object per source; `-o` names it only when there is one
source. For native targets the object is an ELF64 `ET_REL` file: machine code in
`.text`, static storage in `.data` and `.bss`, a symbol table, `.rela.*`
relocations, and a `.note.badc` section of records badc's linker reads. On
the WebAssembly targets the object is a relocatable WebAssembly module in the
Tool Conventions' format: a `linking` section of version 2 and `reloc.CODE`
and `reloc.DATA` sections over padded LEB128 fields of 5 bytes, or 10 on
`wasm64`. badc's linker also reads the objects and `ar` archives clang
writes for `--target=wasm32` and `--target=wasm64`. The target is fixed at
compile time. A Linux object also links with GNU ld or lld.
The address of an external symbol, and a data load from one, go through the
GOT, so the object links into a PIE the system toolchain builds. Under
`-fno-plt` (`-fplt` restores the default), a call to a library binding or to
a function the unit declares without defining loads the callee from its GOT
entry and calls through it, in x86-64 objects and in aarch64 objects under
`-fPIC`; a hidden callee keeps the direct call.

The linker also reads ELF objects from other compilers, Mach-O `MH_OBJECT`
files, PE/COFF objects and import libraries, ar archives, and shared libraries
(`.so`, `.dylib`, `.tbd`, `.dll`). Archives are ar(5) with a SysV symbol index;
an archive holding a Mach-O object takes the BSD form Apple's `ar` writes, a
`__.SYMDEF SORTED` index with each member name inline (`#1/<len>`), which
ld64 reads.
A PE link sizes the initial thread's stack under `--stack <reserve>[,<commit>]`,
link.exe's `/STACK` (default 8 MiB reserved, one page committed), and sets
`IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY` under `--force-integrity`,
link.exe's `/INTEGRITYCHECK`, which a driver registering process, thread or
object callbacks needs.
Under `--guard-cf` (link.exe's `/guard:cf`, also `-mguard=cf-nochecks`), a PE
image claims Control Flow Guard (`IMAGE_DLLCHARACTERISTICS_GUARD_CF`) and lists
the functions an indirect call may enter: each one a reference other than a
call names, or, from an object compiled with `/guard:cf`, its `.gfids$y` list;
the constructor-table, TLS-callback and `__try` handler entries; the exported
functions; the entry point; and the call stub of an import whose address the
image takes. The loader reads the table through the load-config directory's
guard fields, which `__guard_fids_table`, `__guard_fids_count` and
`__guard_flags` fill; an image no library gives a directory takes the
runtime's. Such an image loads in a process that requires the guard, as one
created under strict Control Flow Guard does, and the system's checks of calls
into it hold; the system enforces the guard in any process whose program image
claims it. Under `-mguard=cf` the image checks its own indirect calls as
MSVC's `/guard:cf` makes them: on x86-64 a call moves its target to rax and
calls through `__guard_dispatch_icall_fptr`, which checks the target and jumps
to it; on AArch64 the target moves to x15, `__guard_check_icall_fptr` checks
it, and `blr x15` calls it. A call under the System V convention to a variadic
callee, which passes a count in al, keeps the plain call. The system's table
covers code in 16-byte blocks, and a listed function off a block's start opens
the whole block, so a `-mguard=` or `--guard-cf` compile starts every function
on one.
A PE DLL link writes the DLL's import library under `--out-implib=<file>`,
as link.exe writes one beside a DLL: an archive of short import members, a
data export's naming only its `__imp_` slot.
An import library's CONST member names the import's address slot by the
plain name as well as by `__imp_`, as link.exe binds it: a reference to the
name reads the slot or takes its address, the declaration a pointer to the
DLL's object (the WDK's `extern PBOOLEAN KdDebuggerEnabled;`).
A reference to `__imp_X` imports `X` from the first library on the line that
exports it, else from the C runtime DLL, ahead of a definition of `X` in the
link, which the image's other references take; only when no library exports
`X` does the slot hold the definition's address, with warning B6006, as
link.exe and lld-link search the import libraries for `__imp_X` before they
take a local `X` (LNK4217). The interpreter and the JIT resolve a dllimport
reference in the same order. A call to a function a bundled header binds
takes another unit's definition of the name the binding imports, in an image
as under the JIT and the interpreter.
A PE link includes a library's `_load_config_used`, the load-config
structure the image's directory names, whether or not an input refers to it,
as link.exe does.
A COFF weak external or `/alternatename:` resolves a name nothing defines to its
alternate, a definition or a DLL import; an archive member holding a weak
external of the alias kind is pulled for its name, as link.exe pulls the
members of MSVC's oldnames.lib.
In a PE link a section `base$suffix` joins the image section `base`, every
unit's contributions together and ordered by suffix, as the PE/COFF
grouped-section rule orders them, whatever the spelling of `base`. The bases the
link lays out itself keep their own placement: `.text`, `.rdata`, `.data`,
`.bss`, `.CRT`, `.tls`, `.idata`, `.didat`, `.edata`, `.pdata`, `.xdata`,
`.rsrc`, `.debug`, and `.00cfg`. An ELF or Mach-O link gathers every unit's
`base$suffix` sections under their full name. `/merge:from=to` in an object's
directives moves `from` into `to`; one into `.text`, `.rdata`, or `.data` keeps
that section's protection, so contents of another kind are refused.
A compiled resource file (`.res`, as rc.exe writes it) among a PE link's inputs
becomes the image's `.rsrc` section: the resource directory by type, name, and
language, which the loader reads for the manifest, the version, and the strings.
The link knows it by its contents, whatever its name.
A cvtres object's resources (`.rsrc$01` / `.rsrc$02`) join them.
Each export of a PE image and each `/INCLUDE:` name names a definition in the
link or an import, as link.exe requires; a forwarder (`name=dll.export`) names
another DLL's.
The C runtime's tables, `.CRT$XI*` and `.CRT$XC*` (initializers and
constructors) and `.CRT$XP*` and `.CRT$XT*` (pre-terminators and terminators),
run in section-name order across units, as link.exe orders a grouped section,
each table forward: ahead of the `.init_array` constructors at startup and
after the destructors at exit, as the image's and `--jit`'s startup call them.
A table's bytes also join the read-only data, so a name an entry defines (the
pointer a unit keeps with `/INCLUDE:`) reads the function the entry holds. An
entry here or in `.init_array` may name a function another unit defines.
The functions that a program puts into its target's table itself (`.init_array`,
`__DATA,__mod_init_func`, or `.CRT$X*`) run in an image, in a WebAssembly module,
in the JIT, and in the interpreter.
`.CRT$XL*` entries are TLS callbacks: the image's TLS directory lists them, and
it is emitted for them, for thread-local data, or for a unit naming
`_tls_used`, which the link defines at it. The link supplies `_tls_index` and
`_tls_used` itself, so a library member defining them, the MSVC runtime's
`tlssup.obj`, is not pulled for them.
On Windows x86-64, `__isa_available` and `__isa_enabled`, which code built for
the MSVC runtime reads, come from badc's compiler runtime when a unit names
them: the highest level of `<isa_availability.h>` the processor and the OS
support, and a bit per level from SSE2 up, set before the C initializers run.
On Windows arm64 the compiler runtime defines MSVC's `_Interlocked*` functions
out of line (each width and ordering variant), which a cl object calls where cl
does not expand the intrinsic.
A module-definition file (`.def`) among a PE link's inputs gives the image its
`EXPORTS`, as link.exe's `/DEF:` does: an export under another name, at an
`@ordinal`, `NONAME`, `DATA`, or `PRIVATE` (kept out of `--out-implib`'s
library), and `LIBRARY` names the DLL in its export directory. An export
without an ordinal takes the lowest free one in name order, as link.exe
assigns them; `/EXPORT:` options in `.drectve` take the same forms.
`--delayload=<dll>`, link.exe's `/DELAYLOAD`, binds the imports from `<dll>`
through its delay-load descriptor (data directory 13) instead of the import
table: the first call of each loads the DLL and resolves the import through
`__delayLoadHelper2`, which `delayimp.lib` or badc's C library supplies, with
`<delayimp.h>`'s notify and failure hooks. A data import cannot be delay-loaded.
Named `ar` or `*-ar`, or run as `badc --ar <key>`, badc is a POSIX `ar`; named
`ranlib` it indexes archives.

`-l<name>` is searched in the `-L` directories, in order, then in the standard
directories under `--sysroot=<dir>`; `-l:<file>` searches them for the file
itself, with no `lib` prefix or suffix added, as GNU ld does:

| image  | directories under the sysroot                                              |
|--------|----------------------------------------------------------------------------|
| ELF    | `usr/lib64`, `lib64`, `usr/lib`, `lib`, `usr/lib/<arch>-linux-gnu`, `lib/<arch>-linux-gnu` |
| Mach-O | `usr/lib`, `usr/local/lib`                                                  |
| PE     | `lib`, `usr/lib`                                                            |
| Wasm   | `lib/<arch>-wasi`, `lib/<arch>-wasip1`, `lib`, with `<arch>` `wasm32` or `wasm64` |

On PE, `-l<name>` that no directory resolves and that names one of the
Windows system DLLs badc describes (`kernel32`, `user32`, `gdi32`,
`advapi32`, `shell32`, `ole32`, `oleaut32`, `comdlg32`, `comctl32`, `ws2_32`,
`ntdll`, `msvcrt`, `ucrtbase`, and others) resolves against that description,
so `-luser32` needs no Windows SDK. Each description is the module-definition file an import
library is built from, `src/badc_backend/linker/dlls/<name>.def`, generated by
`scripts/gen_dll_defs.py` from Windows' x64 and arm64 system images; a
`DATA` export is imported as data. The case of a library's name does not matter
to a PE link, also on a host whose file names distinguish it.

A default library -- C's `#pragma comment(lib, "name")`, C3's `@link`,
Modula-2's `<* LINK "name" *>`, an object's `/DEFAULTLIB:` or `.deplibs` --
resolves after the inputs as `-l<name>` does, as link.exe and lld add them:
on PE `<name>.lib` or `lib<name>.a` first, in the working directory, the `-L`
directories, and `LIB`; a part of the C library needs nothing. One found
nowhere is passed over, and the names it would define stay undefined.

A function of the target's C library that the program declares itself, as
C99 7.1.4p2 allows, is imported as the bundled headers bind it, from the part
of the library that exports it: glibc's libc, libm, libdl, libpthread, librt,
or libutil; libSystem on macOS; msvcrt.dll, or ucrtbase.dll for what it lacks.
A name that the inputs, the archives and the bundled runtime leave undefined
is then imported from the C library when its list of exports names it, as the
platform's linker resolves it through the libraries the driver adds:

| image  | export list                                       | consulted as        |
|--------|---------------------------------------------------|---------------------|
| Mach-O | libSystem's, in `src/badc_backend/linker/dylibs/libSystem.txt` | ld64's `-lSystem` |
| ELF    | libc.so.6's, libm.so.6's and the dynamic linker's, in `src/badc_backend/versions/elf-<arch>.txt` | GNU ld's `-lc` |
| PE     | msvcrt.dll's, then ucrtbase.dll's, in `src/badc_backend/linker/dlls` | link.exe's import libraries, msvcrt's first |

Such a name is a function of a header badc does not bundle (`cexp`,
`ptrace`, `_getmaxstdio`), or an entry point another compiler lowers a call to
(`__sincosf_stret`, `__cxa_atexit`); an ELF import takes the version the
manifest states. `-lSystem` names libSystem.

A PE link then searches the directories of `LIB`, as link.exe does. No other
directory is read, on a native link too. The host's `/usr/lib` is an
input only when the command names it (`--sysroot=/`), so one command builds the
same image on every host. The sysroot's include directories supply the headers
the bundled set lacks (`<zlib.h>`). They are searched after the bundled
headers, so a standard header keeps the bundled copy. For a Mach-O target
`$SDKROOT` is the default sysroot, as for Apple's tools; `--sysroot=` with no
directory withdraws it. The deployment target is the version
`-mmacosx-version-min=` (or `-mmacos-version-min=`) gives, else
`$MACOSX_DEPLOYMENT_TARGET`, else 11.0. The
`__ENVIRONMENT_MAC_OS_X_VERSION_MIN_REQUIRED__` and
`__ENVIRONMENT_OS_VERSION_MIN_REQUIRED__` predefines spell it in the encoding
the SDK headers compare against (`10.15` is `101500`), and a Mach-O image records it in `LC_BUILD_VERSION`, 11.0
at least, the first macOS on arm64, as ld64 records it. That command also
records the SDK version the sysroot's `SDKSettings.json` names, or 26.0 when no
sysroot names one. libSystem selects its
linked-on-or-after behaviors, the small-block allocator among them, by that SDK
version.

Linkage follows C99 6.2.2. A file-scope `static` is internal; any other
file-scope declaration is external. `extern T x;` with no definition in the
unit is an undefined reference that the other objects or the archives must
resolve.

The `badc` binary needs the `full` cargo feature: native output
(`native-emit`) plus the linker. The library's default feature set is `std`,
which has the compiler and the in-process JIT but no native output; see
[`library-and-no-std.md`](library-and-no-std.md).

## Linking

The driver passes link options with `-Wl,` and `-Xlinker`. It takes GNU ld's
linker scripts (`-T` / `--script`, with `.o` and `.a` inputs only) for an ELF
target, link maps (`-Map`, `--print-map`) in GNU ld's layout for every target,
with a Mach-O section named `segment,section`, and `--emit-relocs`, `-z`
keywords, `--build-id`, `--whole-archive` spans, `--start-group` / `--end-group`, and
export control (`--export-all`, `--export-data`). For a Mach-O target it
takes ld64's `-headerpad <hex>`, the least free space after the load
commands; `-headerpad_max_install_names`, room for `install_name_tool` to
rewrite each dylib path in place; `-stack_size <hex>`, the main thread's
stack size `LC_MAIN` records, a multiple of the 16 KiB page up to 512 MiB;
and `-search_paths_first`, the order badc searches by default. For a PE target
the options can have the form of link.exe, as in `-Wl,/STACK:8388608`: `/DEF:`,
`/DELAYLOAD:`, `/ENTRY:`, `/GUARD:`, `/IMPLIB:`, `/INCLUDE:`, `/INTEGRITYCHECK`,
`/LIBPATH:`, `/OPT:`, `/STACK:`, `/SUBSYSTEM:`, and `/WX`, in any case. For an ELF
target `-z stack-size=` is the size `PT_GNU_STACK` records (`p_memsz`), read
as GNU ld reads it. `-rpath <dir>` (also `-rpath=<dir>`) names a directory in
which the loader looks for the libraries of an ELF or Mach-O image. An ELF
image has all of them in `DT_RUNPATH`, the tag that GNU ld and lld write by
default; a Mach-O image has an `LC_RPATH` for each, which stands for `@rpath`.
`-Wl,-v` prints the linker's version line. `--help` lists the image options. A
link option badc does not implement is refused by name.

A Mach-O image ends in the ad-hoc code signature ld64 writes (`adhoc,
linker-signed`): a SHA-256 hash of each 4 KiB page, with the file name of a
library, or `a.out`, as the identifier. An arm64 macOS image therefore runs as
written, whichever host built it.

As ld64 does, a Mach-O link gathers every input's `SEG,SECT` section, other
than those the image writer lays out itself (`__TEXT,__text`,
`__TEXT,__const`, `__DATA,__const`, `__DATA,__data`, `__DATA,__bss`), into one
output section, and defines `section$start$SEG$SECT` and
`section$end$SEG$SECT` at its bounds; for a section no input holds, both name
one address. The segment places the section: `__TEXT` read-only,
`__DATA_CONST` read-only after its fixups, and `__DATA` writable. A literal
section type (`cstring_literals`, `4byte_literals`, `8byte_literals`,
`16byte_literals`) is the output section's type.

Invoked as `ld`, `ld.badc`, or `<prefix>-ld`, or as `badc --ld`, badc takes GNU
ld's command line with its own flag table. That is how it serves as `LD=` in
an existing build, including [the Linux kernel's](linux-kernel.md). Its
`--version` prints `GNU ld (badc <version>) 2.33.1`.

As in GNU ld, an input whose `.note.GNU-stack` is executable makes the stack
executable, with a warning (`-Wexecstack`), unless `-z noexecstack` is given.

For an ELF target, `--gc-sections` drops the input sections that nothing reaches
from the entry, `-u`, the exported names, and the initialization tables.
`-ffunction-sections` and `-fdata-sections` give each function and object a section
of its own. Mach-O and PE links accept the option and keep everything.

Inputs enter the link in command-line order, after the startup runtime.
Constructors of one priority run in that order, and the
first of two weak definitions wins. An ELF link takes archives as GNU ld does:

- an archive resolves the references made before it, rescanning itself until
  it adds nothing;
- `--start-group` / `--end-group` (`-(` / `-)`) rescan a span together;
- a `-l` shared library resolves the names it exports from its position on.

A Mach-O or PE link searches every archive until nothing changes, as ld64 and
link.exe do. ld64's `-ObjC` (as `-Wl,-ObjC`) takes the archive members with an
Objective-C class or category, or with Swift metadata, whether or not a
reference asks for them: the program may look for them by name only.

The compiler runtime and the C library sources badc supplies join the link
last, as an archive whose definitions are hidden, as libgcc.a's and glibc's
libc_nonshared.a's are: each image binds its own, and a shared library exports
none of them. A Linux shared library's `.fini_array` calls `__cxa_finalize`
with its `__dso_handle`, as gcc's crtbeginS.o does, so unloading it runs the
`atexit` handlers it registered, after its destructors of no priority and
before the prioritized ones.

### Undefined and weak references

Each image format follows its own system linker:

| image  | executable  | shared library | weak reference no input defines |
|--------|-------------|----------------|---------------------------------|
| ELF    | error       | load-time import, as GNU ld's `-shared`; an error under `--no-undefined` / `-z defs` | 0 |
| Mach-O | error       | error, as ld64's default `-undefined error` | error |
| PE     | error       | error: a PE import must name its DLL | 0 |

On Mach-O, `-undefined dynamic_lookup`, `suppress`, or `warning` (also as
`-Wl,-undefined,<value>`) turns such a reference into a flat-namespace lookup
at load time, in an executable or a dylib. `warning` also reports each one
(`-Wundefined-lookup`). An ELF or PE link refuses `-undefined`. A Mach-O import
that only weak references reach binds as a weak import: its address is 0 when
the loaded dylib lacks the name. `__attribute__((weak_import))` is `weak` on
Mach-O and ignored elsewhere. `-weak-l<name>`, `-weak_library <path>`, and
`-weak_framework <name>` make every import from their library a weak one, and
the program starts without the library (`LC_LOAD_WEAK_DYLIB`). So it does if
all imports from a library are weak without such an option, as with ld64.

`-bundle` (also `-Wl,-bundle`) links a Mach-O library only `dlopen` loads,
an `MH_BUNDLE` image with no install name; its undefined references follow
`-undefined` as a dylib's do. `-flat_namespace` gives every import of the
image a flat lookup and clears `MH_TWOLEVEL`. `-bundle_loader <exe>` reads
the executable's export trie as a library's: a reference it satisfies binds to
the main executable, which no load command names.

### Unwind tables

- PE: every function has a `RUNTIME_FUNCTION` entry in `.pdata`. Its unwind
  record (x64 `UNWIND_INFO`, arm64 `.xdata`) is in `.rdata`, as link.exe lays
  them out. An arm64 record gives each epilogue its own epilog scope. The code
  generator records each prologue and epilogue step as it emits it; an object
  carries the steps to the link in its `.note.badc` section. The `.pdata` and
  `.xdata` of a COFF object from another compiler join the exception
  directory. An assembly function's `.seh_*` directives give it its record.
  `__try` / `__except` / `__finally` are in
  [`std-conformance.md`](std-conformance.md).
- Mach-O: a `__TEXT,__unwind_info` compact unwind table.
- ELF: a Linux object carries `.eh_frame`, an FDE for each function, as
  gcc's default `-fasynchronous-unwind-tables` gives it;
  `-fno-asynchronous-unwind-tables` leaves it out unless `-funwind-tables`
  is given. A `-g` image also carries the CFI in `.debug_frame`. An input's
  `.eh_frame` is kept, and the `ld` persona's `--eh-frame-hdr` indexes it.

## WebAssembly and WASI

`wasm32` and `wasm64` build a freestanding module: no startup code and no C
library, only the compiler-rt routines that `__int128` and binary128
`long double` operations call, and `memcpy`, `memmove`, `memset`, `memcmp`,
`bcmp`, and `strlen`, of which a program can define its own. `wasm32-wasi` and `wasm64-wasi` build a WASI
Preview 1 command module. Its `_start` calls the constructors, `main` and
`exit`, and badc's C library provides the C17 library and the POSIX file,
directory, time, `<regex.h>`, and `<getopt.h>` interfaces over the
`wasi_snapshot_preview1` imports, with `malloc` growing memory from
`__heap_base`. With `--sysroot=<dir>`, a link takes `crt1-command.o` or
`crt1.o` and `libc.a` from `lib/<arch>-wasi` instead. WASI Preview 1 passes
32-bit addresses, so `wasm64-wasi` calls it through thunks and caps memory at
4 GiB (65536 pages).

Release binaries embed precompiled compiler-rt and C library objects for
both WASI targets. The linker pulls only the members the program needs,
using the same optimized library at `-O0` and `-O`. Startup code still
uses the selected entry point. For a development build, set
`BADC_RUNTIME_SETS_DIR` to cache the libraries across runs, or populate
that directory with `badc --emit-runtime-sets <dir>`, which also writes the
parsed library of Rust. Set
`BADC_RUNTIME_SOURCE=1` to compile from the bundled sources for comparison.

Calls follow the Tool Conventions' Basic C ABI: a struct or union of one
scalar is passed as that scalar, any other aggregate by reference, and a
variadic call passes its arguments in a buffer.

WebAssembly checks the signature of a call, and C does not: a unit can declare
a function with other types than the unit that defines it. Like lld, the linker
warns of a direct call whose signature is not the definition's, with both
signatures and both files (`-Wsignature-mismatch`, an error under
`--fatal-warnings`), and the call traps. Only the startup code's call is
adapted: the program's entry takes as many of `argc`, `argv`, and `envp` as it
has parameters, and one that returns no integer ends with status 0.

Memory holds the shadow stack first, which `__stack_pointer` addresses, then
the read-only data, the data, the zero-filled data, and the heap from
`__heap_base`. Slot 0 of the function table is empty, so a call through a null
pointer traps. `memcpy`, `memmove`, and `memset` are `memory.copy` and
`memory.fill` in the code. A link builds `__wasm_call_ctors` from the objects'
constructors in priority order, and a WASI module registers the destructors
with `atexit`.

The four targets use `long long` for `int64_t` and `intmax_t`, `long` for
`intptr_t`, and `int` for `int_fast32_t`. The freestanding targets use
`short` for `int_fast16_t`. The WASI targets use `int`, as
[wasi-libc](https://github.com/WebAssembly/wasi-libc/blob/main/libc-top-half/musl/arch/generic/bits/stdint.h)
does.

The object writer gives static data objects separate segments. By default
the driver asks the linker to keep only reachable functions and segments,
including those marked `used`. A module that defines its own memory can omit
long runs of zeros from its initializers. With `--import-memory`, the host
may have written to that memory already, so the module writes the zeros.

`__attribute__((import_module("m")))` and `__attribute__((import_name("n")))`
name a host import, `__attribute__((export_name("n")))` an export, and so do
`#pragma dylib`, `#pragma binding`, and `#pragma export`.
`__builtin_wasm_memory_size(0)` and `__builtin_wasm_memory_grow(0, n)` are
`memory.size` and `memory.grow`.

The WebAssembly link options:

| option | effect |
|--------|--------|
| `--export=<sym>` | export `<sym>` (repeatable) |
| `--export-all` | export every defined global symbol that is not `visibility("hidden")` |
| `--no-entry` | a module with no `_start`, whose exports a host calls |
| `--gc-sections`, `--no-gc-sections` | discard unreachable functions and data segments (default) or keep them |
| `--import-memory` | import memory as `env.memory` instead of defining it |
| `--initial-memory=<n>`, `--max-memory=<n>` | the initial and maximum memory in bytes, a multiple of 64 KiB |
| `--stack-size=<n>`, `-Wl,-z,stack-size=<n>` | the shadow stack in bytes, 1 MiB by default |
| `--allow-undefined` | an undefined function is an import from `env` |
| `--strip-debug` | no `.debug_*` sections |

`-S` writes the module as WAT. `-g` writes DWARF 4 in custom sections
(`.debug_info`, `.debug_abbrev`, `.debug_line`, and `.debug_str`) with
offsets relative to the code section, 32-bit on `wasm32` and 64-bit on
`wasm64`, and `DW_OP_WASM_location` for variables in Wasm locals. The other
frontends build for the four targets as well, and their objects link with C
objects and archives. `--jit` does not run a
WebAssembly target. `--interp` runs a C program for one, with the
linker-defined `__heap_base` and the `memory.size` and `memory.grow` built-ins.
The other frontends refuse `--interp` on `wasm32` and `wasm32-wasi`.

A Rust crate has the `cfg` names of rustc's `wasm32-unknown-unknown` and
`wasm32-wasip1`. The first has no `std`, so the crate has to be `#![no_std]`.
`#[link(wasm_import_module = "m")]` names the module of the imports in an
`extern` block, and `#[no_mangle]` and `#[export_name]` make exports. A panic
ends the program (`panic = "abort"`). On WASI, `std` has the arguments, the
environment, the standard streams, the files of the preopened directories, the
clocks, and random numbers. Threads, processes, links between files, and changes
of the times and the permissions of a file are errors of the kind `Unsupported`,
and `std::net` has the addresses only.

## Language and predefined macros

badc compiles C17 by default, with part of C23 and much of the GNU C extension
set. [`std-conformance.md`](std-conformance.md) lists the
rejected constructs, the divergent behavior, and badc's own extensions.

Target macros:

| macro                                      | defined for                       |
|--------------------------------------------|-----------------------------------|
| `__BADC_VERSION__`                         | every target; the crate version as a string, e.g. `"0.4.10"` |
| `__BADC_TARGET__`                          | every target; the target name as a string, e.g. `"macos-aarch64"` |
| `__aarch64__`, `__arm64__`                 | AArch64 targets                   |
| `__x86_64__`, `__x86_64`, `__amd64__`, `__amd64` | x86-64 targets              |
| `_WIN32`, `_WIN64`, `__BADC_WINDOWS__`     | Windows targets                   |
| `__APPLE__`, `__MACH__`, `__APPLE_CC__` 1  | macOS                             |
| `__linux__`                                | Linux                             |
| `__corgos__`                               | CorgOS                            |
| `__ELF__`                                  | Linux and CorgOS                  |
| `__UEFI__`                                 | the `uefi` targets                |
| `__LP64__`, `_LP64`                        | the targets with the data model LP64 |
| `__wasm__`, `__wasm`                       | WebAssembly                       |
| `__wasm32__`, `__wasm32`, `__ILP32__`, `_ILP32` | `wasm32`, `wasm32-wasi`      |
| `__wasm64__`, `__wasm64`, `__wasm_memory64__` | `wasm64`, `wasm64-wasi`        |
| `__wasi__`                                 | `wasm32-wasi`, `wasm64-wasi`      |
| `__wasm_sign_ext__`, `__wasm_bulk_memory__`, `__wasm_nontrapping_fptoint__` | WebAssembly |
| `__wasm_simd128__`, `__wasm_tail_call__`, `__wasm_exception_handling__`, `__WASM_EXCEPTIONS__`, `__wasm_atomics__` | WebAssembly, under the proposal's flag |
| `__USER_LABEL_PREFIX__`                    | every target: `_` on macOS, empty elsewhere, a C identifier's assembler prefix |
| `__BADC_JIT__`, `__BADC_INTERP__`          | 1 for every unit `--jit` / `--interp` runs |

The C17 macros are defined as well (`__STDC__`, `__STDC_VERSION__`,
`__SIZEOF_*__`, `__BYTE_ORDER__`, the `__ATOMIC_*` orders), and under `--gnu`
the GNU C identity macros. `std-conformance.md` lists them all.

`__DATE__` and `__TIME__` give the time of translation in UTC, one instant for
every unit of an invocation. `SOURCE_DATE_EPOCH` fixes it, so a build that
expands either writes the same bytes on every run.

`#if X == "..."` and `!=` compare a string-literal macro such as
`__BADC_TARGET__` with a string. This is an extension: C99 requires an integer
constant expression in `#if`, and badc admits a string in no other operand
position.

On the Windows targets `--msvc` defines the MSVC identity macros (`_MSC_VER`
and the rest), `__STDC_NO_ATOMICS__`, and `__STDC_NO_VLA__`, and leaves
`__STDC__` undefined, as cl's C17 mode does. The MinGW
compatibility macros and keywords (`__MINGW32__`, `__int64`, `__declspec`, ...)
are in `libc/include/msvc_compat.h`. A unit opts in with
`-include msvc_compat.h`.

## Headers and bindings

A bundled header names the shared libraries the target offers and the symbol
each local name binds to:

```c
#pragma dylib(libsystem, "/usr/lib/libSystem.B.dylib")
#pragma binding(libsystem::puts, "_puts")

int puts(const char *s);
```

The prototype type-checks a call. The binding tells the linker to import
`_puts` from `libSystem.B.dylib`, and badc builds the image's import records
from it. Another target's headers bind the same name elsewhere: `puts` from
`libc.so.6` on Linux and from `msvcrt.dll` on Windows.
`badc --dump-bindings --target=<t>` lists every binding the bundled headers
state for a target, and `badc --dump-c-library --target=<t>` the C library
they describe, which `src/badc_codegen/bindings/<t>.txt` records for the other
frontends.

A binding declares nothing. From C99 on, a call to an undeclared function is
an error (B2022); before C99 it declares `extern int f();` (C90 6.3.2.2),
which `-Wall` reports (B2005). When the name is a library function
a bundled header declares, badc instead includes that header and reports it
with an `info:` line; `-fno-builtin` and `-nostdinc` turn this off. A function
the program calls that no input defines and no binding names is an undefined
reference at link.

A binding names an export, and a definition of that name in the link
satisfies the reference, as GNU ld and link.exe resolve it: a program that
defines `puts` calls its own. A binding under another local name, such as
`#pragma binding(msvcrt::my_fflush, "fflush")`, resolves to a definition of
`fflush` in the same way, and the link warns of it (B6006).

A library a bundled header names reaches the image only when an import binds
through it. Including `<math.h>` without calling into it leaves no `DT_NEEDED`
entry, as `ld --as-needed` would. A `#pragma dylib` in the program's own source
is always recorded as a load-time dependency. That is how a program names a
library it reaches only through runtime lookup, such as a framework whose
initializer has to run before `dlsym` or `objc_getClass` finds a name. A
Mach-O image also loads each library and framework that the command or a
Rust `#[link]` attribute names, in that order, as with ld64;
`-dead_strip_dylibs` leaves out those that no import binds through. An ELF or
PE image does so without an option.

### The Windows C runtime

The Windows targets use `msvcrt.dll`, as mingw-w64's default configuration
does. Where `msvcrt.dll` lacks a C99 function or gets one wrong, the bundled
headers bind it to `ucrtbase.dll` (much of `<math.h>`, for example), or
`libc/lib/` defines it. The `printf` family is defined there and formats
through `ucrtbase.dll`. A definition in `libc/lib/` joins the link as an
archive member would.

A program built against the Windows SDK's UCRT headers links the UCRT itself
(`ucrt.lib`, or `ucrtbase.dll` named on the command line). When the link's
libraries supply the UCRT's startup interface, the startup runtime calls it as
the VC startup code does: `_set_app_type`, the argument vector and the
environment in the entry's character width, `_crt_atexit` for the destructors
and for the program's `atexit`, and the UCRT's `exit`; msvcrt.dll is not
loaded beside it.

An object compiled against the UCRT's headers by another toolchain calls the
UCRT's own entry points: the inline formatters and scanners call
`__stdio_common_*`, and the standard streams are `__acrt_iob_func`'s. The
bundled `<stdio.h>` binds those that format to or scan from memory to
`ucrtbase.dll`, and a reference without a binding resolves to the library its
name is bound to, `msvcrt.dll` or `ucrtbase.dll`, so such an object links
without `ucrt.lib`. `libc/lib/` defines `__acrt_iob_func`, `_lock_file` and
those that take a stream over `msvcrt.dll`'s streams.

The bundled `<stdio.h>` spells the standard streams `__acrt_iob_func(n)` too,
as mingw-w64's headers do for either C runtime. A library on the line answers
a name it exports before `libc/lib/`, so with `ucrtbase.dll` or `ucrt.lib` on
the line the program's streams and stream functions are the UCRT's, and
otherwise `msvcrt.dll`'s. Each C runtime has its own `FILE`, so an image that
would import stream functions from two of them, such as `fputc` from
`msvcrt.dll` and `__acrt_iob_func` from `ucrtbase.dll`, is refused (B6016),
naming both DLLs.

A function `libc/lib/` defines on Windows that a C runtime DLL also exports,
such as `printf` for `%zu` or `strtod` for a hexadecimal subject, stays
`libc/lib/`'s for a caller that includes the bundled header, whatever the line
names: the header declares it under the assembler name `__c5_X`, which no DLL
exports. A unit that declares the function itself references the plain name,
which the first library on the line that exports it answers, else
`libc/lib/`'s weak alias of `__c5_X`. A program's own external definition of
the function answers both names, with its binding, whether or not its unit
includes the header; a static one serves only its unit. The interpreter runs
its own function for `__c5_X` where it has one. `src/badc_codegen/crt_symbols.rs`
lists these functions, and the stream functions above are not among them.

An object compiled against glibc's headers by another toolchain calls glibc's
own entry points as well: under `_FORTIFY_SOURCE` its checking functions
(`__printf_chk`, `__memcpy_chk`, `__read_chk`, `__open_2`, ...), and in C23
mode on glibc 2.38 and later the `__isoc23_` functions, whose `strtol` and
`%i` take a `0b` prefix. The bundled headers bind them to `libc.so.6`.

A cl object's `/DEFAULTLIB:` naming one of the MSVC C runtime's libraries
(`libcmt`, `msvcrt`, `libvcruntime`, `ucrt`, and their debug forms) is not
followed, since the image's C runtime is `msvcrt.dll`. Only what is undefined
after all other inputs comes from `libcmt` or `msvcrt`, if a unit asks for the
library and the link finds it: C++ support that no DLL exports, such as the
`operator delete` that takes a size and the guards of local statics. A cl C++
object that needs the rest of the MSVC runtime's C++ support (the frame
handlers, `type_info`) names its libraries on the link line:
`-llibvcruntime -llibcmt -lucrt`, from MSVC's and the SDK's library
directories, which `-l` searches on `-L` and on `LIB`. `tlssup.obj` is not
pulled from them, since the link supplies the TLS index and directory itself.
The MSVC runtime's startup does not run; a link naming `libvcruntime` instead
has badc's startup call `__vcrt_initialize` before the C initializers and
`__vcrt_uninitialize` at exit, as the VC startup code does, so a C++ `throw`
through `__CxxFrameHandler4` finds the per-thread state it reads.

A bundled header declares the names mingw-w64's header of the same name
declares. A name mingw-w64 leaves undeclared stays undeclared, so a program's
own Windows fallback for it compiles under badc as under mingw-w64. `setenv`
is one such name, as are `fork`, `getuid`, and the other POSIX process, user, and
terminal calls. A POSIX header mingw-w64 does not ship (`<termios.h>`,
`<sys/mman.h>`, `<pwd.h>`, ...) is not found. Two tests hold this:
`windows_header_declarations_resolve_at_link` walks every bundled header for
both Windows targets and fails on a declared function or object that nothing
defines, and on a Windows host `windows_bindings_name_exports_of_their_dlls`
checks that each binding names an export of its DLL.

A native-subsystem image cannot load the user-mode C runtime. What the
headers bind to `msvcrt.dll` or `ucrtbase.dll`, a driver imports from
`ntoskrnl.exe` and a native application from `ntdll.dll`, by name. A name that
module does not export is an undefined reference. The check reads the C
runtime names each module exports on x64 and arm64, measured from Windows 11's
system images (`src/badc_backend/object/nt_crt.rs`). On every PE image, an import
library or DLL on the command line that supplies a name takes precedence over
the header's binding, as with link.exe and GNU ld.

### Build settings in pragmas

These pragmas keep build settings next to the code, so a source can build with
a bare `badc <file>`:

```c
#pragma once                       // include the header once
#pragma dylib(libc, "libc.so.6")   // name a shared library to bind to
#pragma binding(libc::sin, "sin")  // bind a name to a symbol of that library
#pragma export(my_api)             // export a function from a shared library
#pragma pack(push, 1) / pack(pop)  // set the maximum member alignment
#pragma entrypoint(start)          // enter the program at `start`, not `main`
#pragma subsystem(windows)         // pick the PE subsystem
```

`#pragma entrypoint(<name>)` resolves the name as `main` would be resolved.
`--entry=<sym>` overrides it.

An unknown pragma warns and is ignored. An unknown directive outside a skipped
group is an error (B1010); `#ident` and `#sccs` are accepted and have no
effect. An `#include`
that neither the search path nor the bundled headers resolve is an error. `-H`
(`--show-includes`) prints each resolved include on stderr, one leading dot per
nesting level.

### Windows subsystems and default libraries

`#pragma subsystem(<kind>)` and `--subsystem=<kind>` set the PE optional
header's `Subsystem` field. The option overrides the pragma. Kinds are taken in
any case and with `-` for `_`:

| kind                      | `Subsystem` | image |
|---------------------------|-------------|-------|
| `console` (`cui`)         | 3, `WINDOWS_CUI` | console program; the default |
| `windows` (`gui`)         | 2, `WINDOWS_GUI` | GUI program; the default for a program that defines `WinMain` or `wWinMain`, as link.exe infers |
| `native` (`nt`)           | 1, `NATIVE` | NT-native user-mode program; C runtime from `ntdll.dll` |
| `driver`                  | 1, `NATIVE` | kernel-mode driver, as `link.exe /DRIVER` builds one: sections not paged; C runtime from `ntoskrnl.exe` |
| `efi_application`         | 10 | EFI application; no C runtime |
| `efi_boot_service_driver` | 11 | EFI boot-service driver; no C runtime |
| `efi_runtime_driver`      | 12 | EFI runtime driver; no C runtime |
| `efi_rom`                 | 13 | EFI ROM image; no C runtime |

`-mwindows` and `-mconsole` select `windows` and `console`.
A non-PE target ignores the pragma, so the same source builds for every OS.

A `console` or `windows` image links `kernel32.dll` by default, as link.exe
does through the C runtime library's `/DEFAULTLIB:kernel32.lib` and the MinGW
driver through `-lkernel32`. A function that no input resolves and kernel32
exports is imported from `kernel32.dll`, even when the source declares it
itself with no header or binding. Only referenced names are imported. The
check reads kernel32's description, `src/badc_backend/linker/dlls/kernel32.def` (see
`-l<name>` above). A native or EFI image
takes none. user32, advapi32, and shell32, which the MinGW driver also passes
and link.exe does not, are not default libraries.

### Which headers a target has

A bundled header is served on the targets whose C library, SDK, or compiler
ships it, as `libc/header-targets.txt` records. `<sys/epoll.h>` is not found
for macOS, and `__has_include(<windows.h>)` is 0 for Linux, as with the system
compilers. The tree `--install` writes holds every target's headers and
follows the same rule.

## Runtime lookup

A function no bundled header declares can be declared in the program, or
looked up at run time with `dlopen` / `dlsym` (`LoadLibrary` /
`GetProcAddress` on Windows):

```c
#include <dlfcn.h>
#include <stddef.h>

int main(void) {
    void *h = dlopen(NULL, RTLD_NOW);
    size_t (*len)(const char *) = (size_t (*)(const char *))dlsym(h, "strlen");
    return (int)len("hello, world!");   /* exits 13 */
}
```

`dlopen(NULL, RTLD_NOW)` returns the process's global symbol scope on every
target.

- macOS: `dlsym(h, "objc_msgSend")` gives the Objective-C runtime entry point.
  A framework is one `dlopen("/System/Library/Frameworks/X.framework/X")`
  away.
- Linux: any shared library, by soname or path.
- Windows: `libc/lib/dlfcn_ext.c` defines `dlopen` over `LoadLibraryA` and
  `dlsym` over `GetProcAddress`. `dlopen(NULL, ...)` returns the executable's
  handle, and `dlsym` on it or on `RTLD_DEFAULT` searches every module of the
  process in load order, the executable first.
  `dlopen("user32.dll", 0)` and `dlsym(h, "MessageBoxA")` give a callable
  Win32 function.

## In-process JIT (`--jit`)

`--jit` compiles for the host with the same encoder and relocations as an
image, maps the code executable in the badc process, and calls `main`. No
process is started, and no file is written unless the run links other inputs:

```sh
badc --jit tests/fixtures/c/c4.c tests/fixtures/c/c4_selfhost_hello.c   # c4 compiles and runs the second file
```

| host            | mapping                                                                 |
|-----------------|-------------------------------------------------------------------------|
| Linux/aarch64   | mmap RW, then mprotect RX; `dc cvau` / `ic ivau`                        |
| Linux/x86_64    | mmap RW, then mprotect RX; the I-cache is coherent                      |
| macOS/aarch64   | mmap RWX with `MAP_JIT`, `pthread_jit_write_protect_np`, `sys_icache_invalidate` |
| Windows/x86_64  | VirtualAlloc RW, then VirtualProtect RX; FlushInstructionCache          |
| Windows/aarch64 | VirtualAlloc RW, then VirtualProtect RX; FlushInstructionCache          |

Library calls go through a writable table of one slot per import, patched
before the code runs. POSIX hosts fill it with `dlopen(NULL, RTLD_NOW)` and
`dlsym`; Windows with `LoadLibraryA` per declared DLL and `GetProcAddress`.

Object and archive files named right after the source are inputs, and the
program's arguments start after them. Such a run links the source and the
inputs into a temporary shared library of the host, loads it with `dlopen` or
`LoadLibraryW`, and calls its `main`; on Mach-O and PE an entry linked with it
runs the `.init_array` and registers the `.fini_array`, which the host loader
does not run. A run with a Modula-2 source also loads the shared libraries that
it names.

## Optimizations

Code generation always goes through an SSA form and a graph-coloring register
allocator. The allocator colors an interference graph over phi-congruence
classes and spills to frame slots only under pressure. Without `-O`, badc still
fuses a compare with the branch that reads it, inlines `always_inline`
functions, and lets locals whose lifetimes do not overlap share a stack slot.

`-O` (`--optimize`) adds the SSA passes: promotion of locals to registers,
scalar replacement of aggregates, inlining, constant folding and propagation,
also from one function to another, passing by value what an internal function
only reads through a pointer, branch simplification, loop rotation, unrolling
of constant-trip loops, vectorization of loops and of like operations on
neighboring elements, computing ahead of a loop what does not change in it,
common-subexpression elimination, also of calls whose arguments determine their
value, unfolding of recursions whose calls repeat, store-to-load forwarding,
division by constants, rotates and byte reversals spelled with shifts and masks
as one instruction, selects in place of short branches, tail-call and
tail-recursion elimination, and block layout. On x86-64 targets a function
keeps no frame pointer unless it needs one (`-fomit-frame-pointer` in
[command-line compatibility](std-conformance.md#command-line-compatibility)),
and the jumps, calls and returns inside loops and in functions that call
themselves keep off 32-byte boundaries
([`-mbranches-within-32B-boundaries`](#hardening-and-code-model-knobs)).
`-fno-unroll-loops` keeps the constant-trip loops rolled, and
`-fno-tree-vectorize` turns vectorization off. `-O` predefines `__OPTIMIZE__=1`
and leaves `NDEBUG`, which removes `assert`, to `-D`. `-O1`, `-O2`, `-O3`,
`-Os`, `-Oz`, `-Ofast`, and `-Og` select the same single level; `-O0` turns it
off.

A vectorized loop gives the results of the scalar one, also for NaN and signed
zeros, and accesses the same elements. An element that is stored on a condition,
as in `if (y[i] > x[i]) x[i] = y[i];`, may be one that another thread writes
where the condition is false (C17 5.1.2.4). x86-64 has masked stores for
elements of 4 and 8 bytes. On aarch64, and for smaller elements on x86-64, such
a loop is vectorized only where each iteration stores the element anyway, or
where the array is a local one whose address does not leave the function. The
largest and the smallest integer of an array (`if (a[i] > m) m = a[i];`) are
found with vectors, and so is the number of elements of 1, 4, or 8 bytes that a
comparison holds for (`c += a[i] > 3;`). The extremes of floating point are not,
as the result depends on the order of the elements where there are zeros of both
signs or a NaN. A loop may read every other element of an array, as
`a[i] = b[2 * i];` does, of 4 or 8 bytes on x86-64; its vectors also read the
elements between those, but none behind the last one that the loop reads.
Square roots, absolute values, and the conversions of integers to
floating-point numbers of their size have vectors too, on x86-64 those of signed
32-bit integers only. A call of `abs` is a select under `-O`.

Under `-O`, `a*b+c` becomes one fused multiply-add on both architectures, an
instruction of the [baseline](#instruction-set-baseline). `-ffp-contract=`
selects where: `on` (the default) within one expression, `off` nowhere,
`fast` wherever the product has no other use. A sum that a loop carries from one
iteration to the next, as `s += a[i] * b[i];` does, stays apart from the product
in every mode: each iteration waits for the one ahead of it, and on many
processors an addition takes less time than the fused operation.

A call of a function of `<math.h>` with constant arguments, such as `pow` or
`exp`, becomes its value under `-O`, the one nearest to the exact result. The
call stays where it does more than give a value (C17 7.12.1): for an argument
outside of the domain, at a pole, and for a result that is infinite or
subnormal. It also stays in a function with access to the floating-point
environment, and under `-fno-builtin`.

`examples/bench.rs` times a few computational workloads (`fib32`,
`quicksort-50k`, `matmul-50`) under the interpreter and the in-process JIT:

```sh
cargo run --release --example bench -- --iter 10
```

Assembly and SSA snapshots of the test fixtures are under `tests/snapshots/`,
where a code-generation change shows up as a diff.

## Hardening and code-model knobs

For kernel and firmware builds badc takes these options. An option it does not
implement is refused, so a configure-time probe gets a true answer.

| option | effect |
|--------|--------|
| `-mcmodel=small` | the default |
| `-mcmodel=kernel` | `linux-x64` only; implies `-fno-pic` |
| `-mcmodel=tiny` | `linux-aarch64` only |
| `-mno-sse`, `-mgeneral-regs-only` | keep the code off the floating-point and vector registers: a `float` or `double` only copied moves through a general register, and any other floating-point value, an aggregate passed or returned in a floating-point register included, is an error (B4006) |
| `-mstrict-align` | each generated access at most as wide as its operand's alignment; the interpreter reports a misaligned one |
| `-msimd128`, `-mno-simd128` | WebAssembly only: 128-bit SIMD on or off ([WebAssembly and WASI](#webassembly-and-wasi)) |
| `-mtail-call`, `-mno-tail-call` | WebAssembly only: tail calls on or off |
| `-fwasm-exceptions`, `-fno-wasm-exceptions` | WebAssembly only: `setjmp` and `longjmp` over the exception-handling instructions, or not |
| `-matomics`, `-mno-atomics` | WebAssembly only: atomic instructions, shared memory, and per-thread storage on or off |
| `-fPIC`, `-fpic`, `-fPIE`, `-fpie` | position-independent `-c` object |
| `-mindirect-branch=keep\|thunk-extern\|thunk-inline` | retpoline thunks for indirect branches (x86-64) |
| `-mfunction-return=keep\|thunk-extern` | return thunk (x86-64) |
| `-mharden-sls=none\|return\|indirect-jmp\|all` | straight-line-speculation barriers (x86-64) |
| `-fcf-protection=none\|branch` | `endbr64` landing pads (x86-64); `return` and `full` are refused |
| `-fzero-call-used-regs=used-gpr\|skip` | Linux x86-64 and AArch64, [clear volatile GPRs on return](#register-clearing-and-shadow-call-stacks) |
| `-fsanitize=shadow-call-stack` | Linux AArch64, [protect saved return addresses](#register-clearing-and-shadow-call-stacks) using x18 |
| `-mbranch-protection=none\|bti\|pac-ret[+leaf]\|standard` | AArch64 only; see [below](#aarch64-branch-protection) |
| `-m[no-]branches-within-32B-boundaries` | x86-64: every function starts at a multiple of 32 bytes, and NOPs keep every jump and fused compare-and-jump from crossing or ending on a 32-byte boundary; or neither. Under `-O`, unless given, functions start on 32 bytes and only the jumps of blocks inside a loop, or of a function that calls itself, are kept off the boundaries. The calls and returns of those blocks are kept off them with the option or without it: the decoding cost falls where a transfer repeats, and padding every call and return grows the code for transfers that mostly run once |
| `-fno-zero-initialized-in-bss` | an object initialized to zero stays in `.data`; only one with no initializer goes to `.bss` |
| `-fconserve-stack` | the inliner keeps the caller's frame within 100 bytes or 400% growth over its own, in place of 256 bytes and 1000% |

On an AArch64 target, `-mindirect-branch=keep`, `-mfunction-return=keep`,
`-mharden-sls=none`, and `-fcf-protection=none` are accepted, since they
request nothing; any other value of the four is refused.

### Reserved registers

`-ffixed-REG` keeps a register out of the allocator, so no compiler-chosen
value lives in it: the shadow-call-stack register (`-ffixed-x18`), or NEON
registers a unit keeps state in (`-ffixed-q16` .. `-ffixed-q31`). Any
architectural spelling names the register (`x9` / `w9`, `q16` / `v16` / `d16`
/ `s16`, `rax` / `eax` / `ax` / `al`, `r8` / `r8d` / `r8w` / `r8b`, `xmm5`).

- The ABI still passes arguments and results through a reserved register.
- An inline-asm operand, clobber, or `register` variable may still name it.
- The code generator's own scratch choices avoid it.
- Refused: the stack and frame pointers, the AArch64 link register, and the
  scratch registers the code generator needs (x16, x17, x19; r10, r11).
- A function is refused when the reservations leave its floating-point work
  no scratch register.

### Register clearing and shadow call stacks

On Linux x86-64 and AArch64, `-fzero-call-used-regs=used-gpr` clears
volatile general-purpose registers used by a function before each return.
It preserves the result registers, including both parts of a register
pair, and leaves fixed registers alone. A sibling call keeps its arguments.
The set is conservative. Calls and inline assembly count as potential
clobbers of the whole volatile bank. The default is
`-fzero-call-used-regs=skip`.

On Linux AArch64, `-fsanitize=shadow-call-stack` saves a second copy of the
return address whenever the function spills the link register. A return
or sibling call reloads that copy. With `-mbranch-protection=pac-ret`,
the copy is signed on entry and authenticated after the reload.

The runtime must set x18 to the next free slot of a per-thread shadow
stack before entering instrumented code and preserve that state across
context switches. Reserve x18 in every object, including uninstrumented
code. badc already reserves it on AArch64. Compile a kernel unit with
`badc --target=linux-aarch64 -c -ffixed-x18 -fsanitize=shadow-call-stack unit.c`.
The ordinary hosted startup, JIT and interpreter provide no shadow stack.
Use `-fno-sanitize=shadow-call-stack` for an entire unit or
`__attribute__((no_sanitize("shadow-call-stack")))` for one function.

### Stack protector

| option | protected functions |
|--------|---------------------|
| `-fstack-protector` | a character array of at least `--param ssp-buffer-size=` bytes (default 8), or a call to `alloca`, or a variable-length array |
| `-fstack-protector-strong` | also any array, any aggregate with an array member, and any automatic object whose address is taken |
| `-fstack-protector-all` | every function |
| `-fno-stack-protector` | none; the default |

The rule reads the declared automatic objects. The canary takes
the frame's topmost slot, between the locals and the saved return address. The
prologue stores the guard there. Every return path, a tail call's included,
reloads it, compares, and calls `__stack_chk_fail` on a mismatch.

`-mstack-protector-guard=global|tls|sysreg` says where the guard comes from,
with `-mstack-protector-guard-reg=`, `-mstack-protector-guard-offset=`, and
`-mstack-protector-guard-symbol=` as operands:

- The default is `%fs:0x28` on Linux/x86-64 and the C library's
  `__stack_chk_guard` object elsewhere.
- Under `-mcmodel=kernel` the segment defaults to `%gs` for the default and for a `tls` guard that names no register.
- `tls` (x86-64) reads the guard at a segment-relative offset or symbol. Naming
  a register, an offset, or a symbol without the form selects it.
- `sysreg` (AArch64) reads it at an offset above a system register, such as
  `-mstack-protector-guard-reg=sp_el0 -mstack-protector-guard-offset=N`.

`-Wstack-protector` (B4009, off by default) notes what gcc notes: under
`-fstack-protector` a function whose character arrays are all shorter than
the bound, which stays unprotected, and in every mode a variable-length array
or `alloca` buffer, which lies below the other locals, so the canary catches
its overflow only past them.

The protector needs a linked image, since the failure path is a relocation
against `__stack_chk_fail`. `--jit` and `--interp` refuse it, as do the
Windows targets, whose C library exports neither symbol.

### Stack clash protection

Every stack allocation probes the pages it enters, on every target and
whatever `-fstack-clash-protection` or `-fno-stack-clash-protection` says:

- A fixed frame, a realignment, or an outgoing-argument area of more than a
  page less 16 bytes descends a page at a time with a store through the stack
  pointer after each step, unrolled up to four steps and a counted loop past
  them.
- `alloca` and a variable-length array take the same walk in a loop over the
  requested size.
- An allocation of at most a page less 16 bytes leaves the stack pointer within
  the page the next store, or a callee's pushed return address, touches.

That is gcc's x86-64 guarantee (a 4 KiB probe interval) and more than its
AArch64 one, which assumes a 64 KiB guard region.

### Automatic variable initialization

`-ftrivial-auto-var-init=uninitialized|zero|pattern` initializes every
automatic object declared without an initializer: scalars, aggregates, arrays,
and variable-length arrays. The front end supplies the value as an ordinary
initializer where the storage is established, so every output mode carries it
and `-O` treats it as any other store.

- `pattern` stores the byte `0xFE`.
- A scalar that fits a register takes the value as a constant of its type.
  Anything wider is filled byte-wise, unrolled within the inline bound and as
  a loop past it. A variable-length array's loop follows its allocation.
- `__attribute__((uninitialized))` opts an object out, as does binding it to a
  register with `asm`.
- A declaration that a `goto` or `switch` jumps past is not covered.

`-fzero-init-padding-bits=standard|unions|all` takes every value and changes
nothing. An automatic aggregate initializer already zero-fills the whole
object, padding included, before it stores the members, for structs and
unions alike.

### Frame size

`-Wframe-larger-than=<n>` reports a function whose stack frame exceeds `n`
bytes. The frame is what the prologue reserves below the return address,
saved registers and frame record included; `alloca` and variable-length arrays
are not counted. The report breaks the size down: locals, spill slots, saved
registers, inline-asm scratch, an over-aligned region, the register save area of
a variadic function, parameter cells, the canary, the frame record, and the
outgoing argument area. The diagnostic is `frame-larger-than`, so `-Werror=`
makes it fatal and `-Wno-` silences it. `n` takes the size suffixes `kB`, `KiB`,
`MB`, `MiB`, ... Without the option no bound applies.

### AArch64 branch protection

`pac-ret` signs the return address of every function that stores the link
register: `paciasp` before the prologue, and `autiasp` after the last teardown
instruction of each epilogue, where sp, the signing modifier, again holds its
value at entry. On the Windows targets the key is B, `pacibsp` and `autibsp`,
as MSVC signs and as the unwind code `pac_sign_lr` describes the instruction.
A leaf with no frame stores no link register and is left alone
unless `+leaf` is given. `bti` puts a `BTI` landing pad at each function entry
and indirect-branch target. `standard` is `bti+pac-ret`. A signed function starts with its signing instruction, which is
itself a landing pad for the branches that reach a function entry, so it takes
no separate `BTI C`.

An ELF object built with either records it in the
`GNU_PROPERTY_AARCH64_FEATURE_1_AND` word of `.note.gnu.property`. The linker
intersects that word across its inputs, so the compiler sets a bit only where
it emitted the instructions.
