# Modula-2 Frontend (`badc::m2`)

`badc::m2` is an opt-in Modula-2 frontend that reuses `badc`'s SSA middle-end,
optimizer, interpreter (`Vm`), host JIT, and backends for native code (ELF,
Mach-O, and PE/COFF) and [WebAssembly](../../doc/native-compilation.md#webassembly-and-wasi).
It lowers Modula-2 compilation units through `SsaBuilder` directly
into `badc::Program`.

## Enabling the Feature

Modula-2 support is behind the `modula2` Cargo feature and is **not** included
in `default` or `full`. Callers must opt in explicitly.

In `Cargo.toml`:

```toml
# Host JIT + VM + Modula-2 frontend
badc = { version = "0.5.2", features = ["modula2"] }

# Full native emission + SSA optimizer + CLI + Modula-2 frontend
badc = { version = "0.5.2", features = ["full", "modula2"] }

# no_std + alloc (VM + parser + sema + SSA lowering, no std/JIT/native-emit)
badc = { version = "0.5.2", default-features = false, features = ["modula2"] }
```

Building the CLI and running tests from this repository:

```sh
cargo build --features full,modula2 --bin badc
cargo test --features modula2 --lib m2::
cargo test --features full,modula2 --lib m2::
cargo test --features full,modula2 --test cli_modula2
```

## CLI Usage

When `badc` is built with `--features full,modula2`, the driver selects the
frontend automatically per file extension:

- `.c`, `.i`, `.s`, `.S`, `.sx` -> C / assembler frontend.
- `.mod`, `.MOD`, `.m2`, `.M2`, `.mi`, `.MI` -> Modula-2 program or
  implementation module.
- `.def`, `.DEF`, `.md`, `.MD` -> Modula-2 `DEFINITION MODULE`,
  `DEFINITION MODULE FOR "C"`, `DEFINITION MODULE [2]` / `["C"]`, or
  `FOREIGN MODULE` when the first non-comment keyword is `DEFINITION` or
  `FOREIGN` (Windows PE `.def` module-definition files remain linker objects
  and Markdown `.md` files are unaffected).
- `-x <lang>` overrides the extension for following inputs (`-x c`,
  `-x modula2`, `-x modula2-pim`, `-x none`).

```sh
# Build and run a native executable (frontend chosen by extension)
badc -O hello.mod -o hello && ./hello
badc -O HELLO.MOD -o hello && ./hello
badc -O prog.m2 -o prog && ./prog

# Run directly in the JIT or SSA interpreter
badc --jit -O hello.mod
badc --interp --track-pointers hello.mod

# Multi-module compilation (explicit files or automatic -I discovery)
badc -O Calc.def Calc.mod Main.mod -o app
badc --jit -I ./m2lib Main.mod arg1 arg2

# Standalone or mixed C/Modula-2 object, listing, archive, and shared builds
badc -c -O M2Lib.mod -o M2Lib.o
badc -c -O helper.c M2Lib.mod
badc -S helper.c M2Lib.mod
badc -fsyntax-only helper.c M2Lib.mod
badc --ar -O -o libmixed.a helper.c M2Lib.mod
badc --shared -O helper.c M2Lib.mod -o libmixed.so

# Mixed C and Modula-2 in --interp, --jit, or native executables
badc --interp helper.c CBridge.def Main.mod
badc --jit -O c_main.c M2Lib.def M2Lib.mod arg1
badc --jit -O helper.o -L ./lib -lextra CBridge.def Main.mod
badc -O helper.c libextra.a CBridge.def Main.mod -o app && ./app
badc -O c_main.c M2Lib.o -o c_app && ./c_app

# Cross-compile a native executable or a WASI Preview 1 command
badc -O --target=linux-x64 hello.mod -o hello_linux
badc -O --target=windows-x64 hello.mod -o hello.exe
badc -O --target=wasm32-wasi hello.mod -o hello.wasm

# Dialect, runtime checks, or stdin
badc --m2-dialect=pim --jit legacy.mod
badc --m2-no-checks -O fast.mod -o fast
badc -x modula2 - --jit < hello.mod
```

Modula-2 CLI options:

- `.mod`/`.MOD`/`.m2`/`.mi`, `.def`/`.DEF`/`.md`: Modula-2 program,
  implementation, and definition/foreign modules.
- `-x modula2 | m2 | modula2-iso | modula2-pim | m2-pim`: force Modula-2 input
  (including `-` for stdin) in ISO (`modula2`, `m2`, `modula2-iso`) or PIM
  (`modula2-pim`, `m2-pim`); the dialect `-x` names takes precedence over
  `--m2-dialect`.
- `--m2-dialect=iso|pim`: select ISO/IEC 10514-1 (default) or PIM3/PIM4.
- `--m2-dialect=gm2-iso|gm2-pim`: either dialect with the GNU Modula-2
  extensions listed under [Dialects](#dialects).
- `-fextended-opaque` allows any type to complete an opaque declaration and
  makes that type visible to clients. Use it for GNU Modula-2's ISO library.
  With `-c`, keep the implementation modules on the search path so the
  compiler can read their type declarations. The default in all dialects
  is `-fno-extended-opaque`.
- `--m2-no-stdlib`: disable automatic loading of the bundled Modula-2 standard
  library modules.
- `--m2-checks` / `--m2-no-checks`: enable (default) or disable runtime bounds,
  subrange, `NIL`-dereference, `CASE`, missing-`RETURN`, integer and
  floating-point/complex divide-by-zero (`wholeDivException`, `realDivException`,
  `complexDivException`), integer and floating-point/complex overflow
  (`wholeValueException`, `realValueException`, `complexValueException`), and
  module priority checks. A failed check no handler takes reports on standard
  error and exits through the C library; in an image without one
  (`--freestanding`, `--subsystem=driver`, `native` or an EFI subsystem;
  `CompileOptions::with_hosted(false)`) it traps (`ud2`, `brk`).
- `-I <dir>`: search `<dir>` (alongside the input files' directories) to
  auto-discover imported `<Module>.def`/`.DEF`/`.md` and
  `<Module>.mod`/`.MOD`/`.mi`/`.m2` files.
- `-D <NAME>[=<VAL>]` / `-U <NAME>`: define or undefine conditional pragma
  symbols evaluated by `<* IF ... THEN *>` directives in either dialect.
  Besides `BADC`, `ISO`, `M2ISO` and `PIM`, the pragmas see the equations XDS
  sets for the target platform: `TARGET_CPU` (`"X86_64"`, `"AARCH64"`, `"WASM32"`,
  `"WASM64"`), `TARGET_OS` (`"LINUX"`, `"MACOS"`, `"WINNT"`, `"FREESTANDING"`,
  `"WASI"`), `TARGET_FAMILY` (`"UNIX"`, `"WIN32"`, `"WASM"`),
  `TARGET_BIGENDIAN` and `ENV_TARGET` (the `--target` name), as
  in `<* IF TARGET_CPU = "AARCH64" THEN *>`.

## Rust Library Usage

### Single-Module Compilation and Execution

```rust
use badc::m2::{CompileOptions, compile, compile_with_options};
use badc::{NativeOptions, Target, Vm, emit_native_with_options, jit_run, jit_run_with_options};

let src = "
MODULE Fact;
FROM InOut IMPORT WriteString, WriteInt, WriteLn;
PROCEDURE Compute(n: INTEGER): INTEGER;
BEGIN
  IF n <= 1 THEN RETURN 1 END;
  RETURN n * Compute(n - 1)
END Compute;
BEGIN
  WriteString('5! = ');
  WriteInt(Compute(5), 1);
  WriteLn;
  HALT(Compute(5))
END Fact.
";

// Compile for the host target using Dialect::Iso (default) and bundled stdlib.
let program = compile(src).expect("compile");

// Execute in the SSA interpreter or in-process JIT.
let vm_exit = Vm::new(program.clone()).run().expect("vm") as i32;
let jit_exit = jit_run(&program, &[]).expect("jit");
assert_eq!(vm_exit, 120);
assert_eq!(jit_exit, 120);

// With the `optimizer` feature enabled:
let opts = NativeOptions::new().with_optimize().with_verify_ssa();
let opt_exit = jit_run_with_options(&program, &[], opts, &mut |_| {}).expect("jit -O");
assert_eq!(opt_exit, 120);

// Cross-compile and emit a native binary (requires `native-emit` + target feature):
let x64_prog = compile_with_options(src, CompileOptions::for_target(Target::LinuxX64))
    .expect("compile x64");
let elf_bytes = emit_native_with_options(&x64_prog, Target::LinuxX64, opts)
    .expect("emit elf");
```

### Multi-Module Compilation

Pass `DEFINITION MODULE` sources, `IMPLEMENTATION MODULE` sources, and the
entry program `MODULE` source to `compile_modules` (definition and
implementation slices may be given in any order; semantic analysis sorts them
topologically by imports):

```rust
use badc::m2::{CompileOptions, compile_modules};

let program = compile_modules(
    &[def_source],
    &[impl_source],
    main_source,
    CompileOptions::default(),
)?;
```

For library-only Modula-2 compilation without a program `MODULE`, parse the
units and call `compile_parsed_modules(&def_units, &impl_units, None, options)`.
Library units emit no `main` and register their `BEGIN` initializers and
`FINALLY` finalizers in `Program::init_funcs`.

### Individual Frontend Stages and Diagnostics

Each stage is also exposed under `badc::m2`:

- `lex(source, dialect)` / `lex_with_defines(source, dialect, defines)` / `lex_with_defines_and_undefines(source, dialect, defines, undefines)` / `lex_for_target(source, dialect, target, defines, undefines)` (with the target's pragma equations) -> `LexOutput` (`tokens`, `pragmas`, `errors`)
- `parse(source)` / `parse_with_options(source, ParseOptions)` -> `Result<CompilationUnit, Vec<ParseError>>`; `parse_recovering(source, options)` -> `ParseOutput` (`unit`, `errors`, `line_map`)
- `dump_ast(&unit)` -> deterministic S-expression dump of the AST
- `resolve_stdlib_modules(defs, impls, main)` / `resolve_stdlib_modules_opt(defs, impls, main)` -> bundled stdlib modules referenced transitively
- `analyze_unit(&unit)` / `analyze_modules(defs, impls, main)` / `analyze_modules_opt(defs, impls, main)` -> `TypedProgram`
- `lower_to_program(&typed, target)` / `lower_to_program_with_options(&typed, target, runtime_checks)` / `lower_to_program_named(&typed, target, runtime_checks, hosted, &source_names)` -> `badc::Program`

Frontend errors are returned as `Vec<ParseError>` with `ErrorKind` (`Lex`,
`Syntax`, `Dialect`, `Limit`, `Name`, `Type`, `Semantic`). Convert them into
`badc`'s diagnostic pipeline with `ParseError::to_diagnostic(file, source, &line_map)`
or `to_c5_error(&errors, file, source, &line_map)`, which maps onto existing
`badc::diag::Code` rows (`INVALID_TOKEN`, `SYNTAX`, `LIMIT`,
`UNDECLARED_IDENTIFIER`, `INCOMPATIBLE_TYPES`, `INVALID_DECLARATION`).

## Bundled Standard Library Modules

When `CompileOptions::use_stdlib` is enabled (the default; disable with
`CompileOptions::with_stdlib(false)` or `--m2-no-stdlib`), imported standard
modules (58 public modules) are loaded on demand in ISO mode (so PIM programs
can import them too). User-supplied modules with the same name override the
bundled versions. Programs that do not import I/O or heap modules emit zero
external library dependencies when compiled with `--m2-no-checks` and without
`HALT`. The default runtime checks bind `write` (`_write` on Windows) and
`strlen`, through which a failed check reports, and a failed check or `HALT`
outside the program body binds `exit`; an image without the C library traps
instead. `COROUTINES` is also loaded automatically when a program uses PIM
`SYSTEM.{NEWPROCESS, TRANSFER, IOTRANSFER, LISTEN}`.

External calls bind through `badc`'s `CallExt` / `DylibSpec` mechanism
(`libSystem.B.dylib` on macOS, `libc.so.6` on Linux, `msvcrt.dll` on Windows,
and `Vm`'s built-in shims under `--interp` and `no_std`).

| Module | Exports |
|---|---|
| `Storage` | `ALLOCATE(VAR addr: ADDRESS; amount: CARDINAL)`, `DEALLOCATE(VAR addr: ADDRESS; amount: CARDINAL)` (sets `addr := NIL`), `Available(amount: CARDINAL): BOOLEAN` |
| `InOut` | `CONST EOL = 12C`, `VAR Done: BOOLEAN`, `VAR termCH: CHAR`, `Read`, `ReadString`, `ReadInt`, `ReadCard`, `Write`, `WriteLn`, `WriteString`, `WriteInt`, `WriteCard`, `WriteOct`, `WriteHex` |
| `Terminal` | PIM console I/O: `Read`, `BusyRead` (non-blocking stub returning `0C` unless `ReadAgain` buffered a character), `ReadAgain`, `Write`, `WriteLn`, `WriteString` |
| `RealInOut` | `VAR Done: BOOLEAN`, `ReadReal`, `WriteReal`, `WriteFixPt` |
| `ASCII` | 7-bit ASCII control constants (`nul`..`del`, `cr`, `lf`, `ht`, `tab`, `nl`, `EOL`, `esc`, etc.) and the GNU alias `eof` for `eot` |
| `CharClass` | ISO character predicates: `IsNumeric`, `IsLetter`, `IsUpper`, `IsLower`, `IsControl`, `IsWhiteSpace` |
| `IOConsts` | `TYPE ReadResults = (notKnown, allRight, outOfRange, wrongFormat, endOfLine, endOfInput)` |
| `IOResult` | `TYPE ReadResults = IOConsts.ReadResults`, `ReadResult(cid: IOChan.ChanId): ReadResults` |
| `SIOResult` | `ReadResult(): IOConsts.ReadResults` |
| `ConvTypes` | `TYPE ConvResults = (strAllRight, strOutOfRange, strWrongFormat, strEmpty)`, `ScanClass`, `ScanState` |
| `WholeStr` | `TYPE ConvResults`, `StrToInt`, `IntToStr`, `StrToCard`, `CardToStr` |
| `WholeConv` | ISO low-level whole conversions: `ConvResults`, `ScanInt`, `FormatInt`, `ValueInt`, `LengthInt`, `ScanCard`, `FormatCard`, `ValueCard`, `LengthCard`, `IsWholeConvException` |
| `RealStr` | `TYPE ConvResults`, `StrToReal`, `RealToFloat`, `RealToEng`, `RealToFixed`, `RealToStr` (`REAL`) |
| `RealConv` | ISO low-level `REAL` conversions: `ConvResults`, `ScanReal`, `FormatReal`, `ValueReal`, `LengthFloatReal`, `LengthEngReal`, `LengthFixedReal`, `IsRConvException` |
| `LongStr` | `TYPE ConvResults`, `StrToReal`, `RealToFloat`, `RealToEng`, `RealToFixed`, `RealToStr` (`LONGREAL`) |
| `LongConv` | ISO low-level `LONGREAL` conversions: `ConvResults`, `ScanReal`, `FormatReal`, `ValueReal`, `LengthFloatReal`, `LengthEngReal`, `LengthFixedReal`, `IsRConvException` |
| `STextIO` | `ReadChar`, `ReadRestLine`, `ReadString`, `ReadToken`, `SkipLine`, `WriteChar`, `WriteLn`, `WriteString` |
| `SWholeIO` | `ReadInt`, `WriteInt`, `ReadCard`, `WriteCard` |
| `SRealIO` | `ReadReal`, `WriteFloat`, `WriteEng`, `WriteFixed`, `WriteReal` (`REAL`) |
| `SLongIO` | `ReadReal`, `WriteFloat`, `WriteEng`, `WriteFixed`, `WriteReal` (`LONGREAL`) |
| `SRawIO` | Standard-channel raw I/O: `Read(VAR to: ARRAY OF SYSTEM.LOC)`, `Write(from: ARRAY OF SYSTEM.LOC)` |
| `SComplexIO` | Standard-channel `COMPLEX` I/O: `ReadComplex`, `WriteComplex`, `WriteFloat`, `WriteEng`, `WriteFixed` |
| `SLongComplexIO` | Standard-channel `LONGCOMPLEX` I/O: `ReadComplex`, `WriteComplex`, `WriteFloat`, `WriteEng`, `WriteFixed` |
| `ChanConsts` | `TYPE ChanFlags`, `FlagSet`, `OpenResults`, `CONST read`, `write`, `old`, `text`, `raw`, `interactive`, `echo` |
| `IOChan` | `TYPE ChanId` (opaque), `DeviceErrNum`, `ChanExceptions`, `InvalidChan`, `Look`, `Skip`, `SkipLook`, `WriteLn`, `TextRead`, `TextWrite`, `RawRead`, `RawWrite`, `GetName`, `Reset`, `Flush`, `SetReadResult`, `ReadResult`, `CurrentFlags`, `IsChanException`, `ChanException`, `DeviceError` (dispatches across built-in and `IOLink` channels) |
| `IOLink` | ISO custom device-driver interface: `DeviceId`, `DeviceData`, `DeviceTable`, `DeviceTablePtr`, `DevExceptionRange`, `AllocateDeviceId`, `MakeChan`, `UnMakeChan`, `DeviceTablePtrValue`, `IsDevice`, `RAISEdevException`, `IsIOException`, `IOException` |
| `StdChans` | `TYPE ChanId`, `StdInChan`, `StdOutChan`, `StdErrChan`, `NullChan`, `InChan`, `OutChan`, `ErrChan`, `SetInChan`, `SetOutChan`, `SetErrChan`, `Synchronize` |
| `TermFile` | ISO interactive terminal channels: `ChanId`, `FlagSet`, `OpenResults`, `CONST read`, `write`, `text`, `raw`, `echo`, `Open`, `IsTermFile`, `Close` |
| `StreamFile` | `TYPE ChanId`, `FlagSet`, `OpenResults`, `CONST read`, `write`, `old`, `text`, `raw`, `Open`, `Close`, `IsStreamFile` |
| `SeqFile` | ISO sequential file channels: `OpenWrite`, `OpenAppend`, `OpenRead`, `IsSeqFile`, `Reread`, `Rewrite`, `Close` |
| `RndFile` | ISO random-access file channels: `FilePos`, `OpenOld`, `OpenClean`, `IsRndFile`, `IsRndFileException` (returns `FALSE`), `StartPos`, `CurrentPos`, `EndPos`, `NewPos`, `SetPos`, `Close` |
| `TextIO` | Channel-based `ReadChar`, `ReadRestLine`, `ReadString`, `ReadToken`, `SkipLine`, `WriteChar`, `WriteLn`, `WriteString` |
| `WholeIO` | Channel-based `ReadInt`, `WriteInt`, `ReadCard`, `WriteCard` |
| `RealIO` | Channel-based `ReadReal`, `WriteFloat`, `WriteEng`, `WriteFixed`, `WriteReal` (`REAL`) |
| `LongIO` | Channel-based `ReadReal`, `WriteFloat`, `WriteEng`, `WriteFixed`, `WriteReal` (`LONGREAL`) |
| `ComplexIO` | Channel-based `ReadComplex`, `WriteComplex`, `WriteFloat`, `WriteEng`, `WriteFixed` (`COMPLEX`) |
| `LongComplexIO` | Channel-based `ReadComplex`, `WriteComplex`, `WriteFloat`, `WriteEng`, `WriteFixed` (`LONGCOMPLEX`) |
| `RawIO` | Channel-based `Read(cid, VAR to: ARRAY OF SYSTEM.LOC)`, `Write(cid, from: ARRAY OF SYSTEM.LOC)` |
| `ProgramArgs` | ISO `ArgChan`, `IsArgPresent`, `NextArg`, plus `ArgCount(): CARDINAL`, `GetArg(index: CARDINAL; VAR arg: ARRAY OF CHAR): CARDINAL` |
| `SysClock` | ISO calendar clock: `DateTime`, `CanGetClock`, `CanSetClock`, `IsValidDateTime`, `GetClock`, `SetClock` |
| `TERMINATION` | ISO termination queries: `IsTerminating`, `HasHalted` |
| `Strings` | `TYPE CompareResults = (less, equal, greater)`, `Length`, `Assign`, `Concat`, `Append`, `Compare`, `Equal`, `Extract`, `Delete`, `Insert`, `FindNext`, `Capitalize` |
| `LongMath` | `CONST pi`, `exp1`, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`, `arcsin`, `arccos`, `arctan`, `power`, `round` (`LONGREAL`) |
| `RealMath` | `CONST pi`, `exp1`, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`, `arcsin`, `arccos`, `arctan`, `power`, `round` (`REAL`) |
| `MathLib0` | PIM `sqrt`, `exp`, `ln`, `sin`, `cos`, `arctan`, `real`, `entier` (`REAL`), plus GNU's `pi`, `exp1` and `tan` |
| `SMathLib0` | GNU `pi`, `exp1`, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`, `arctan` and `entier` (`SHORTREAL`) |
| `Builtins`, `cbuiltin` | GNU real-valued math subset of `sin`, `cos`, `sqrt`, `fabs`, `log`, `exp`, `log10` and `atan2` |
| `libm` | GNU bindings for `sin`, `cos`, `tan`, `sqrt`, `asin`, `acos`, `atan`, `exp`, `log`, `floor`, `ceil`, `atan2` and `pow` |
| `ComplexMath` | `CONST i`, `one`, `zero`, `abs`, `arg`, `conj`, `power`, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`, `polarToComplex`, `scalarMult` (`COMPLEX`) |
| `LongComplexMath` | `CONST i`, `one`, `zero`, `abs`, `arg`, `conj`, `power`, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`, `polarToComplex`, `scalarMult` (`LONGCOMPLEX`) |
| `EXCEPTIONS` | `TYPE ExceptionSource` (opaque), `ExceptionNumber = CARDINAL`, `AllocateSource`, `RAISE`, `CurrentNumber`, `GetMessage`, `IsCurrentSource`, `IsExceptionalExecution` |
| `M2EXCEPTION` | `TYPE M2Exceptions = (indexException, rangeException, caseSelectException, invalidLocation, functionException, wholeValueException, wholeDivException, realValueException, realDivException, complexValueException, complexDivException, protException, sysException, coException, exException)`, `M2Exception`, `IsM2Exception` |
| `COROUTINES` | `TYPE COROUTINE` (opaque), `INTERRUPTSOURCE = CARDINAL`, `PROTECTION = [0..32767]`, `NEWCOROUTINE`, `TRANSFER`, `IOTRANSFER`, `ATTACH`, `DETACH`, `IsATTACHED`, `HANDLER`, `CURRENT`, `LISTEN`, `PROT` |
| `StdIO` | `TYPE ProcWrite`, `ProcRead`, `Read`, `Write`, `PushOutput`, `PopOutput`, `GetCurrentOutput`, `PushInput`, `PopInput`, `GetCurrentInput`: the character streams the modules below read and write, redirected by a stack of procedures |
| `M2RTS` | `Length` counts the characters up to the first NUL or the end of the array. `Halt` writes the file, line, optional function and message to standard error and exits with status 1. |
| `StrLib` | `StrConCat`, `StrLess`, `StrEqual`, `StrLen`, `StrCopy`, `IsSubString`, `StrRemoveWhitePrefix` |
| `StrIO` | `WriteLn`, `ReadString` (one line), `WriteString`, through `StdIO` |
| `NumberIO` | `ReadCard`, `WriteCard`, `ReadHex`, `WriteHex`, `ReadInt`, `WriteInt`, `ReadOct`, `WriteOct`, `ReadBin`, `WriteBin`, the `CardToStr`/`StrToCard` conversions for each base, `StrToBinInt`, `StrToHexInt`, `StrToOctInt` |
| `FpuIO` | `ReadReal`, `WriteReal`, `StrToReal`, `RealToStr`, their `LONGREAL` and `LONGINT` forms |
| `FIO` | `TYPE File`, `VAR StdIn`, `StdOut`, `StdErr`, opening (`OpenToRead`, `OpenToWrite`, `OpenForRandom`, `Exists`, `Close`), character, string and byte transfers, `EOF`, `EOLN`, `WasEOLN`, positioning, the file name and descriptor |
| `libc` | `DEFINITION MODULE FOR "C"` declaring the C library functions of GNU Modula-2's `libc` (`printf`, `malloc`, `exit`, `open`, `read`, `write`, `getenv`, `time`, ...) |
| `Processes` | ISO cooperative processes: `ProcessId`, `Parameter`, `Body`, `Urgency`, `Sources`, `ProcessesExceptions`, `Create`, `Start`, `StopMe`, `SuspendMe`, `Activate`, `SuspendMeAndActivate`, `Switch`, `Wait`, `Reschedule`, `Attach`, `Detach`, `IsAttached`, `Handler`, `Me`, `MyParam`, `UrgencyOf`, `ProcessesException`, `IsProcessesException` |

`WriteFloat`, `WriteEng` and the corresponding string conversions use
compact exponents in `gm2-pim` and `gm2-iso`. They omit a zero exponent
and use the shortest exponent digits, as in `1.23E+3`. The strict
dialects print at least two exponent digits, including `E+00`.

`LongMath`, `RealMath`, `MathLib0`, `ComplexMath`, and `LongComplexMath` use
hardware `sqrt`/`sqrtf` SSA intrinsics plus pure IEEE-754 double-precision
range-reduced algorithms in Modula-2, requiring no `libm` dependency and working
identically under `no_std` `Vm`, host JIT, and all five native targets.

The bundled `Builtins`, `cbuiltin` and `libm` modules call the target's C
math functions. Unsuffixed names take and return `REAL`. The `f` forms
use `SHORTREAL` and supply the operations in `SMathLib0`. Only `gm2-pim` and
`gm2-iso` expose the `l` forms, which require `LONGREAL` to use the target's
C `long double` format. The bundled `Builtins` omits GNU stack operations
and nonlocal jumps.

`NEW(p)` and `DISPOSE(p)` are predeclared procedures that desugar to
`ALLOCATE(p, SIZE(T))` and `DEALLOCATE(p, SIZE(T))`, resolving `ALLOCATE` and
`DEALLOCATE` in the current lexical scope (standard Modula-2 rule, working with
both `FROM Storage IMPORT ALLOCATE, DEALLOCATE` and custom allocators).

## Calling C Functions and Mixed C/Modula-2 Builds

### Calling C from Modula-2

A `DEFINITION MODULE FOR "C"` (`gm2` syntax), `DEFINITION MODULE [2]` /
`["C"]` / `["StdCall"]` (XDS C-binding header syntax), `FOREIGN MODULE`
(MOCKA syntax), or, under `pim`, a `DEFINITION MODULE` whose last preceding
comment, with only white space after it, is `(*$Foreign*)` (ACK syntax; any
text may follow the word, and the directive anywhere else is an unknown
pragma) binds its declared procedures and variables to external C-ABI
symbols of the same unmangled name, and a Modula-2 implementation of such a
module defines those names; its procedures take no open array, as a C caller
passes no `HIGH`. A plain `DEFINITION MODULE` binds to the names its
implementation module defines, `module__name`, with Modula-2's parameter
passing, whether or not that module is compiled with the caller; when none is
linked, the undefined-reference error says that a C function needs
`DEFINITION MODULE FOR "C"`, except in a link of objects compiled apart,
which prints the plain message. Leading XDS language tags (`PROCEDURE ["C"]`,
`PROCEDURE [CALLBACK]`), trailing Stony Brook / ADW procedure attributes
(`PROCEDURE WndProc(...): LRESULT [EXPORT, OSCall]`), XDS `VAR [NIL]` nullable
`VAR` parameters, XDS read-only export/parameter markers (`VAR x-: T;`, `x-: T`),
and variadic `SEQ x: BYTE` parameters are also accepted. Foreign C procedures
support trailing `...` (or `SEQ x: BYTE`) variadic parameters (applying C
default argument promotion of `SHORTREAL` to `REAL`), discarding return values in
statement position, passing string literals or `ARRAY OF CHAR` to `POINTER TO
CHAR` (`PCSTR`), and passing `ARRAY OF CHAR` as a raw C pointer without a hidden
`HIGH` parameter:

```modula2
DEFINITION MODULE [2] CBridge;
FROM SYSTEM IMPORT int, size_t, BYTE;
PROCEDURE [2] c_mul_add(a-, b-, c-: int): int;
PROCEDURE snprintf(VAR buf: ARRAY OF CHAR; n: size_t; fmt-: ARRAY OF CHAR; SEQ x: BYTE): int;
END CBridge.
```

Every procedure, a Modula-2 one included, passes a record, array, complex
number, or set of more than 64 elements by value, and returns one, by the
target's C calling convention, as gm2 does: as the C structure of its fields,
with a variant part a union of one structure per arm, or as a structure
holding the array, the two components, or the set's 64-bit words. In the
variadic part of a call an array, open or not, goes as its own address, as a
C array does, so the callee's stores through it reach the array. A
whole-number constant there goes as the first of `INTEGER`, `LONGINT` and
`LONGCARD` that holds it, as `VAL` makes it, sign-extended in an 8-byte slot;
a real constant goes as a C `double` and a one-character string as a string.
gm2 16.2.1 on x86-64 passes a whole-number constant as 16 bytes and a real
constant as a `long double`, so `printf("%d %d", -7, i)` prints `-7 -1` there. C calls a
Modula-2 procedure, by name or through a pointer, as it calls a C function of
that signature.

In either dialect, `<* LINK "name" {, "name"} *>` in any compiled module
requests the libraries its procedures come from, as `-l<name>` does (a default
library, `doc/native-compilation.md`); ISO 10514-1 leaves a pragma's meaning to
the implementation. One in a skipped `<* IF *>` group does not count:

```modula2
DEFINITION MODULE FOR "C" User32;
<* LINK "user32" *>
FROM SYSTEM IMPORT ADDRESS;
PROCEDURE MessageBoxA(hwnd, text, caption: ADDRESS; type: CARDINAL): INTEGER;
END User32.
```

gm2's `<* bytealignment (n) *>`, n a power of two up to 8192, raises an
alignment to n where gm2 admits it, as GCC's `aligned` attribute does: after
the type of a `TYPE` declaration, an alias identical to the type with that
alignment and its size; after a variable's type, the variable; after a
field's type, the field, the record's alignment and its size rounded up to
it; and before a record's first field, every field. After `POINTER TO T` or
`ARRAY ... OF T` it aligns the pointer or the array, not `T`. An array of
elements whose alignment exceeds their size is refused, as gm2 refuses it,
and a value parameter keeps its type's natural alignment, as in gm2.

At the start of a record, `<* bytealignment (0) *>` packs ordinal fields
from the low bit of the first byte. For example, a `BOOLEAN`, a two-member
enumeration and `[0..63]` together occupy one byte. A packed field supports
assignment, `INC`, `DEC` and `WITH`. It has no address for `ADR` or a `VAR`
parameter. Packed variant records and nonordinal fields are unsupported.
On a subrange type declaration, zero selects the smallest scalar width
that can hold the bounds. On an individual field, zero leaves the natural
alignment, as it does in gm2 16.2.1.

After a field's type gm2 takes a comma list, `<* unused, bytealignment (8) *>`.
The first `bytealignment (n)` applies. In the gm2 dialects each use of a
field declared `unused`, including through `WITH`, is an error. The field
still occupies its place in the record. Pragma names are case-sensitive.

In the gm2 dialects `<* noreturn *>` can follow a procedure heading and
`<* unused *>` can follow a formal parameter's type or a record field's
type. Neither changes the calling convention. `<* LINK *>` is badc's own, and the gm2
dialects accept it as an extension, where gm2 refuses it. In the gm2
dialects any other pragma badc does not implement is an error, as gm2
16.2.1 refuses one wherever it stands. In the ISO and PIM dialects badc
ignores it with a warning naming it (`-Wunknown-pragmas`, on by default).

### Calling Modula-2 from C (C-Owned `main`)

Exported procedures in a Modula-2 `IMPLEMENTATION MODULE M` are emitted with C
external linkage under the mangled name `M__Proc`. A procedure whose heading
carries the XDS language tag `["C"]` (or `["StdCall"]`) is named by its own
identifier instead, with external linkage, in an implementation or a program
module: that is how a module defines a symbol a C caller or the platform
names (`DriverEntry`, `efi_main`, `_start`, a shared library's API). A
definition and its implementation agree on the tag, and a nested procedure
cannot carry it. Units with no program module compile as a library. When a C
source supplies `main()`, Modula-2 library units register their `BEGIN`
initializers and `FINALLY` finalizers via `Program::init_funcs` (running before
`main` and at process exit across `--interp`, `--jit`, and native executables):

```c
extern int M2Lib__Accum(int x);
int main(void) { return M2Lib__Accum(12); }
```

### Compiling Modules Separately

With `-c`, badc reads imported definition modules and leaves their user
implementations for the link. Each native object can supply the bundled
modules it needs. Both badc and ELF linkers keep one copy of each bundled
procedure and variable through COMDAT groups. The first importer runs a
bundled module's initializer once. User definitions retain ordinary linkage.

### Running and Linking Mixed Builds

Pass `.c` and `.mod`/`.def` files together under `--interp`, `--jit`, or native
linking. Precompiled `.o`, `.a`, `.dylib`/`.so`/`.dll`, `.s`/`.S`, and `-l`/`-L`
inputs work in both `--jit` (opening shared libraries directly in-process via
`Program::add_runtime_dylib`, or linking objects/archives/assembly into a
temporary host shared library and running `main` in-process with `.init_array`
/ `.fini_array` hooks) and native executable/shared links across all five
targets:

```sh
# In-process interpreter or JIT (Modula-2 main + C helper, or C main + Modula-2 lib)
badc --interp helper.c CBridge.def Main.mod
badc --jit -O c_main.c M2Lib.def M2Lib.mod

# In-process JIT with precompiled objects, archives, shared libraries, and -L/-l
badc --jit -O helper.o -L ./lib -lextra CBridge.def Main.mod
badc --jit -O c_main.o M2Lib.def M2Lib.mod

# Standalone Modula-2 object linked with C
badc -c -O M2Lib.mod -o M2Lib.o
badc -O c_main.c M2Lib.o -o app && ./app

# Single-command native executable with C, static archives, and Modula-2
badc -O helper.c libextra.a CBridge.def Main.mod -o app && ./app
```

## Dialects

`CompileOptions::with_dialect` and `ParseOptions::{iso, pim}` (or the
`ParseOptions::dialect` field) select the dialect. The default is
`Dialect::Iso` (ISO/IEC 10514-1).

| Construct | `Dialect::Iso` (default) | `Dialect::Pim` (PIM3/PIM4) |
|---|---|---|
| Extra keywords (`EXCEPT`, `FINALLY`, `FORWARD`, `PACKEDSET`, `REM`, `RETRY`) | Reserved keywords | Ordinary identifiers |
| Underscores in identifiers | Allowed | Allowed, as GNU Modula-2 reads them |
| Pragmas `<* ... *>` | Evaluates conditional `<* IF / ELSIF / ELSE / END *>`, `<* +FLAG / -FLAG *>`, and `<* DEFINE / SET *>`. Reads `bytealignment`, plus `noreturn` and `unused` in the gm2 dialects, as tokens of the declaration. Sema reports unknown pragmas. | Evaluated as in ISO, as GNU Modula-2 evaluates them |
| Alternative tokens `(: :)`, `(! !)`, `!`, `@` | Accepted (`[ ]`, `{ }`, `\|`, `^`) | Rejected (`&`, `~`, `<>` accepted in both) |
| Multi-dimensional open arrays (`ARRAY OF ARRAY OF T`) | Accepted | Rejected |
| Constructor repetition (`v BY n`) | Accepted | Rejected |
| `EXPORT` list in `DEFINITION MODULE` | Rejected | Accepted (PIM2 compatibility) |
| Untagged variant without `:` (`CASE T OF`) | Rejected (`CASE : T OF`) | Accepted |
| `ADDRESS` operands of `+`, `-`, `*`, `DIV`, `MOD` | Rejected (use `SYSTEM.ADDADR`, `SUBADR`, `DIFADR`) | The other operand can be an `ADDRESS`, `INTEGER`, `CARDINAL` or whole-number constant. The result is an `ADDRESS`. `DIV` and `MOD` are unsigned. |
| Ordering addresses | Rejected | Compares two addresses as unsigned values. Convert a whole number explicitly before comparing it with an address. |

In both PIM dialects, `ADDRESS` and `CARDINAL` values can be assigned
and passed for one another. A `VAR CARDINAL` parameter can access the
low 32 bits of an `ADDRESS`. A `VAR ADDRESS` parameter can also access a
`CARDINAL` variable. When addresses are wider, badc specializes direct
calls to load the four bytes as an unsigned value and write back only
the low 32 bits. Writes are visible immediately through other aliases.
GNU Modula-2 16.2.1 can write eight bytes into four bytes in this case.

A narrower argument requires a known procedure body. It can be forwarded
to another direct call. Taking the parameter's address, capturing it in
a nested procedure, or passing it as raw storage is rejected. Procedure
types can exchange these value parameter types on native targets.
WebAssembly requires matching scalar widths for indirect calls, and
`VAR` parameter types in procedure values must match widths on every target.

`Dialect::Gm2Iso` and `Dialect::Gm2Pim` (`--m2-dialect=gm2-iso|gm2-pim`) are
the ISO and PIM dialects with these GNU Modula-2 extensions:

- Constant expressions can call the bundled `RealMath.sqrt` and
  `LongMath.sqrt` with a constant argument. Both use the target's
  `LONGREAL` precision for the square root, as their implementations do.
- Binary integer literals use the suffix `A`. For example, `0101A` is 5,
  while `01AH` is hexadecimal 26.
- The predefined `CONVERT(T, value)` performs the same value conversion
  as `VAL(T, value)`, including conversions between procedure types.
- Two `CHAR` operands support `+`, `-`, `*`, `/`, `DIV` and `MOD` with an
  unsigned eight-bit result. Adding two character constants concatenates
  them into a string instead. For example, `015C + 012C` has length 2.
- Constant addition, subtraction and multiplication of unsigned whole
  numbers wrap at the operand width. For instance, the value of
  `MAX(CARDINAL) + MAX(CARDINAL)` is 4,294,967,294 even when assigned to
  a `LONGINT`. Run-time overflow checks still apply to nonconstant
  whole-number arithmetic.
- Comparisons with an unsigned whole-number operand reduce a whole-number
  literal to that operand's width. For example, `c = -1` compares a
  `CARDINAL64` variable with `MAX(CARDINAL64)`.
- `LONGREAL` has the target's C `long double` format, including in constant
  expressions, calls, and the components of `LONGCOMPLEX`.
- `EXPORT QUALIFIED` in an ISO `DEFINITION MODULE`.
- Optional results, `: [T]`, in procedure headings and procedure types. A
  call statement discards the result; the mark does not take part in type
  compatibility.
- An optional last parameter, `[x: T = v]`, in a procedure heading: one value
  parameter, not an open array, whose default `v` is a constant of type `T`
  folded where the procedure is declared. A call that omits it passes the
  default, so the callee always receives every argument; a call through a
  procedure value passes them all. An implementation module repeats the
  heading's `[x: T = v]` or writes only `[x: T]`. The bundled modules are
  parsed with this notation, which ISO's `COROUTINES.NEWCOROUTINE` uses for
  its protection.
- `PROCEDURE __BUILTIN__ name` and `__INLINE__` in a definition module and
  `PROCEDURE __ATTRIBUTE__ __BUILTIN__ ((name)) name` in an implementation
  module. The mark is skipped: the procedure is declared and called as
  written.
- `CONST c = __ATTRIBUTE__ __BUILTIN__ (( <T, property> ));` queries the
  target's real format as in GNU Modula-2's `LowReal`, `LowLong` and
  `LowShort`. The properties include decimal precision (`places`), exponent
  limits (`expoMin`, `expoMax`), the largest finite value (`large`) and
  the least positive normal value (`small`). The status constants match
  GCC 14.2, including one mode bit and `IEC559` for 32- and 64-bit formats.
- `FLOATS(x)` and `FLOATL(x)` convert an ordinal or real operand to
  `SHORTREAL` and `LONGREAL`, respectively. The same target precision
  applies in constant expressions and at run time.
- Under `gm2-iso`, a `SYSTEM.CAST` of a nonconstant value to or from
  a set with more than 32 elements requires equal byte widths. This check
  rounds the set's bit count up to a byte boundary and excludes storage
  padding. It treats the built-in `BITSET` as a scalar `CARDINAL`.
- A procedure can use a global variable as its `FOR` counter. For a
  whole-number counter, the `TO` bound and `BY` step must also be usable
  in a comparison and addition with the counter. For example, an `INTEGER`
  counter can start at a `CARDINAL` value but cannot end at one.
- Under `gm2-iso`, the relations `<`, `<=`, `>`, `>=` of two `ADDRESS`
  values, unsigned, and their difference `a - b`, an `ADDRESS`; the other
  `ADDRESS` arithmetic stays rejected, as in GNU Modula-2's ISO mode.
- Both GNU dialects allow an unnamed variant tag with or without a colon
  (`CASE : T OF` or `CASE T OF`). Neither spelling reserves tag storage.
- Fixed arrays declared separately can be assigned or passed as value or
  `VAR` parameters when their index base type, bounds, element type and
  layout match. A `VAR` parameter aliases the original array.
- A subrange that names no host type and whose bounds are whole-number
  literals, such as `[0..59]`, is unhosted. An operation on unhosted operands
  and whole-number constants computes in `LONGINT`, or `LONGCARD` when only
  that holds the operands' ranges, and is refused when neither does; its
  result is unhosted, and a constant declared from it is an untyped
  whole-number constant. An unhosted value meeting another whole-number type
  is converted to that type and raises `wholeValueException` when it does not
  fit.
- `ADDRESS`, pointer, and opaque types relate as in GNU Modula-2: an opaque
  type and `ADDRESS` are assignment compatible, comparable, and passed for
  each other as value and `VAR` parameters; an opaque type and a pointer
  type are assignment compatible and comparable but not passed for each
  other; a procedure is taken for a procedure type whose formals and result
  differ from its own only by `ADDRESS` against a pointer or opaque type.
  Two distinct opaque types stay incompatible by default.
- An enumeration, CHAR, or BOOLEAN increment of `INC` and `DEC`, which adds
  its ordinal number, and an enumeration operand of an arithmetic operator or
  relation whose other operand is an `INTEGER` or a whole-number literal,
  which reads as its ordinal number, an `INTEGER`. badc refuses what gm2 16
  takes beyond these: two enumeration operands, `-z`, an enumeration value
  as an `INTEGER` `CASE` label or `BITSET` element, and a sum assigned back to
  the enumeration without a range check (`z := z + 1` stores 3 in a variable
  of a three-value type).
- Under `gm2-pim`, a module body's `FINALLY` section. `FINALLY` is read as
  the keyword only where that section can start and stays an identifier
  elsewhere.
- The assembly statement, with `ASM` and `VOLATILE` reserved as GNU
  Modula-2 reserves them in every mode; see
  [Inline Assembly](#inline-assembly).

### Inline Assembly

The statement follows the grammar of the GNU Modula-2 manual ("Interface to
assembly language" and its EBNF):

```
AsmStatement := 'ASM' [ 'VOLATILE' ] '(' AsmOperands ')'
AsmOperands  := string [ ':' AsmList [ ':' AsmList [ ':' TrashList ] ] ]
AsmList      := [ AsmElement ] { ',' AsmElement }
AsmElement   := [ '[' Ident ']' ] string '(' Expression ')'
TrashList    := [ string ] { ',' string }
```

The lists are the outputs, the inputs and the clobbers of GCC's extended
asm, and the statement lowers to the inline assembly C's `__asm__` lowers
to, so the native back ends and the interpreter treat both alike. A template
with no `:` is a basic asm, passed to the assembler without operand
substitution. Constraints, the `%[name]` references to named operands and
the clobber names follow C's rules for the target compiled for: an output,
and an input whose constraint is memory only, is a variable designator; a
register or immediate operand is a scalar (an ordinal, a real, a pointer, a
procedure, a word or a set of at most 64 elements); a range-restricted
immediate takes a constant in its range. `VOLATILE` is accepted, and as in C
no asm statement is removed. Modula-2 strings have no escapes, so the
instructions of a template are separated by `;`.

```modula2
PROCEDURE Add(a, b: LONGCARD): LONGCARD;
VAR out: LONGCARD;
BEGIN
  ASM("addq %2, %0" : "=r" (out) : "0" (a), "r" (b));
  RETURN out
END Add;
```

## Implemented Subset

### Lexical and Syntactic Features

- Case-sensitive keywords and identifiers.
- Integer literals in decimal, octal (`B` suffix), and hexadecimal (`H` / `h`
  suffix, including lowercase hex digits as an XDS/Stony Brook extension),
  character literals (`C` suffix), and real literals (disambiguated from `..`
  subrange tokens).
- Escape-free `'...'` and `"..."` string literals. In the gm2 dialects a
  string constant passed to an open-array parameter or variadic slot of a
  `DEFINITION MODULE FOR "C"` procedure is read with C's escape sequences, as
  GNU Modula-2 passes it: `\a \b \e \f \n \r \t`, up to three octal or two
  hex digits, and any other character for itself (`\v` is `v`); an escape of
  value 0 and a trailing backslash give no byte. The constant keeps its
  characters elsewhere, under `ADR`, and in `HIGH`. A malformed digit
  sequence reads as in C, where gm2 16 differs: `\1b` is `01 62` (gm2: `01`),
  `\0b` is `62` (gm2: nothing), `\8b` is `8b` (gm2: `08`), `\xgb` is `xgb`
  (gm2: `b`), and `\x4g` is `04 67` (gm2 ends the string).
- Arbitrarily nested `(* ... *)` comments and clean EOF handling at CP/M/DOS
  `0x1A` (`Ctrl-Z`).
- Latin-1 fallback when reading legacy non-UTF-8 source files from the CLI.
- Recursive-descent parser with error recovery and a configurable nesting guard
  (`DEFAULT_MAX_NESTING_DEPTH = 256`).

### Modules and Visibility

- Program `MODULE`, `DEFINITION MODULE`, `DEFINITION MODULE FOR "C"`,
  `DEFINITION MODULE [2]` / `["C"]` (XDS), `FOREIGN MODULE` (MOCKA),
  `IMPLEMENTATION MODULE`, and nested local `MODULE` blocks.
- Qualified `IMPORT M` (including self-import `IMPORT M` inside `MODULE M`),
  unqualified `FROM M IMPORT ...` (importing an enumeration type brings its
  enumerators into scope), enum type aliases in `DEFINITION MODULE` and local
  modules (`TYPE T = Other.Enum;`) automatically re-exporting enumerators,
  local module `EXPORT` / `EXPORT QUALIFIED` (interleaved with dependent
  enclosing declarations), and out-of-order `TYPE`, `CONST`, and `VAR`
  declarations (including deferred inline `POINTER TO RECORD ... END` targets).
- A local module can import a later sibling or a name the sibling exports
  unqualified, including members of an enumeration the sibling declares
  directly. Sibling modules initialize in declaration order and finalize in
  reverse order. Their exports stay within the enclosing scope.
- In the gm2 dialects a constant imported implicitly with an enumeration
  type keeps its name when a local enumeration declares a member of the
  same name. The local member draws a `-Wshadowed-binding` warning. ISO
  and PIM reject the duplicate declaration.
- Opaque types declared in a `DEFINITION MODULE` and completed in the matching
  `IMPLEMENTATION MODULE` by a pointer type, `ADDRESS`, or another module's
  opaque type by default. The completion is
  visible in that implementation module only; every other module sees the
  opaque type, whether it is compiled alone or in one run with the
  implementation. `NIL` assignment and equality comparisons are permitted on
  opaque types. With `-fextended-opaque` (or
  `CompileOptions::with_extended_opaque(true)`), clients use the actual
  implementation types. For example, when `IOChan` implements `ChanId`
  as `RTio.ChanId`, a procedure expecting either type accepts both.
  Two unrelated record types remain distinct.
- Definition and implementation modules are ordered topologically by imports;
  `BEGIN` initializers run in dependency order before the program body (or via
  init constructors when linked under C `main`), and `FINALLY` finalizers run
  in reverse order on normal exit or `HALT`.

### Types and Layout

| Type | Size (bytes) | Alignment | Representation |
|---|---:|---:|---|
| `BOOLEAN` | 1 | 1 | Unsigned 8-bit (`0` = `FALSE`, `1` = `TRUE`) |
| `CHAR` | 1 | 1 | Unsigned 8-bit (`0..255`) |
| `SHORTINT`, `INTEGER8`, `SYSTEM.INTEGER8` | 1 | 1 | Signed 8-bit (`i8`) |
| `INTEGER16`, `SYSTEM.INTEGER16` | 2 | 2 | Signed 16-bit (`i16`) |
| `INTEGER`, `INTEGER32`, `SYSTEM.INTEGER32` | 4 | 4 | Signed 32-bit (`i32`) |
| `LONGINT`, `INTEGER64`, `SYSTEM.INTEGER64` | 8 | 8 | Signed 64-bit (`i64`) |
| `SHORTCARD`, `CARDINAL8`, `SYSTEM.CARDINAL8` | 1 | 1 | Unsigned 8-bit (`u8`) |
| `CARDINAL16`, `SYSTEM.CARDINAL16` | 2 | 2 | Unsigned 16-bit (`u16`) |
| `CARDINAL`, `CARDINAL32`, `SYSTEM.CARDINAL32` | 4 | 4 | Unsigned 32-bit (`u32`) |
| `LONGCARD`, `CARDINAL64`, `SYSTEM.CARDINAL64` | 8 | 8 | Unsigned 64-bit (`u64`) |
| `SHORTREAL`, `SYSTEM.REAL32` | 4 | 4 | IEEE-754 binary32 (`f32`, C `float`) |
| `REAL`, `SYSTEM.REAL64` | 8 | 8 | IEEE-754 binary64 (C `double`) |
| `LONGREAL` | 8 or 16 | 8 or 16 | Binary64 or C `long double`, as below |
| `SHORTCOMPLEX`, `SYSTEM.COMPLEX32` | 8 | 4 | gm2's pair of `SHORTREAL` (`re`, `im`) |
| `COMPLEX`, `SYSTEM.COMPLEX64` | 16 | 8 | ISO pair of `REAL` (`re`, `im`) |
| `LONGCOMPLEX` | 16 or 32 | 8 or 16 | Pair of `LONGREAL` (`re`, `im`) |
| `BITSET`, `SYSTEM.BITSET64` | 8 | 8 | 64-bit bitmask (`SET OF [0..63]`) |
| `SYSTEM.BITSET8` / `16` / `32` | 1 / 2 / 4 | 1 / 2 / 4 | Fixed-width packed bitsets (`[0..7]`..`[0..31]`) |
| `PROC` | 8 | 8 | 64-bit procedure pointer (`PROCEDURE`) |
| `SYSTEM.ADDRESS`, `SYSTEM.PROCESS` | 8 | 8 | 64-bit untyped / coroutine pointer |
| `SYSTEM.WORD` | 4 or 8 | 4 or 8 | `WORD32` in GNU dialects, address-sized otherwise |
| `SYSTEM.WORD64` | 8 | 8 | 64-bit raw word |
| `SYSTEM.WORD32` | 4 | 4 | 32-bit raw word |
| `SYSTEM.WORD16` | 2 | 2 | 16-bit raw word |
| `SYSTEM.CSIZE_T`, `SYSTEM.CSSIZE_T` | 8 | 8 | C `size_t` and `ssize_t`; see below |
| `SYSTEM.BYTE`, `SYSTEM.LOC` | 1 | 1 | 8-bit raw storage unit |

`REAL` is C's `double` in every dialect. `LONGREAL` remains a distinct type.
In `gm2-pim` and `gm2-iso`, `LONGREAL` has the target's C `long double`
format. On Linux x86-64 it uses x87 extended precision in 16 bytes. On
Linux AArch64 and WebAssembly it uses IEEE binary128. Both formats have
16-byte alignment. On macOS AArch64 and Windows it uses binary64.
A variadic C call passes a `LONGREAL` in this format for `%Lf`, and passes
`SHORTREAL` and `REAL` as a `double` for `%f`.

In `iso` and `pim`, `LONGREAL` uses binary64 on every target. Where C's
`long double` is wider, a `FOR "C"` declaration cannot express it in these
dialects. Compile the importing module with `--m2-dialect=gm2-iso` or
`--m2-dialect=gm2-pim`, or use a C wrapper taking and returning `double`.
Use the same `LONGREAL` format in all units that share these types.

The fixed-width types in `SYSTEM` have their own identities. For example,
`REAL64` and `REAL` share a representation and can be assigned to each
other, but a `REAL64` variable cannot be passed to a `VAR REAL` parameter
or compared directly with a `REAL`. `COMPLEX32` and `COMPLEX64` pair
`REAL32` and `REAL64` components respectively. Converting between complex
types requires constructing the destination with `CMPLX(T, re, im)`.

Composite and user-defined types:

- **Enumerations**: 1 byte for `<= 256` enumerators, 2 bytes for `<= 65536`,
  4 bytes otherwise.
- **Subranges**: inherit the storage size and alignment of their host ordinal
  type (including single-character string bounds such as `["A".."Z"]`); untyped
  subranges with negative lower bounds use `INTEGER` (or `LONGINT`),
  non-negative bounds use `CARDINAL` (or `LONGCARD`).
- **Fixed arrays**: arbitrary ordinal index bounds (including negative, `CHAR`,
  and enumeration ranges) and multi-dimensional `ARRAY I1, I2 OF T`.
- **Open arrays**: `ARRAY OF T` and multi-dimensional `ARRAY OF ARRAY OF T`
  formal parameters. `VAR` open arrays pass a base pointer plus per-dimension
  lengths; value open arrays copy elements onto the callee stack via `Alloca`.
  `SIZE(open_array)` computes the runtime byte size across all dimensions.
  Value open arrays accept rvalue array constructors, string literals (including
  constant `+` concatenations), `CONST` strings, and single `CHAR` values or
  variables for `ARRAY OF CHAR` (and `VAR ARRAY OF CHAR` also accepts `CHAR`
  lvalues as 1-element strings), as well as arbitrary scalars, strings, fixed
  arrays, and single- or multi-dimensional open arrays for `ARRAY OF BYTE`/`LOC`/`WORD`.
- **Records and variant records**: natural field alignment; `CASE [tag:] T OF ... [ELSE ...] END`
  arms overlay as a union at a shared offset. In `gm2-iso` a variant must
  cover every value of its tag type or include an `ELSE` arm, which can
  be empty.
- **Sets**: The strict dialects support ordinal base ranges of up to
  65,536 elements. The GNU dialects support up to 2^32 elements, including
  `SET OF CARDINAL`, which takes 512 MiB when stored. `SET OF CHAR` is a
  32-byte bitset. Ranges of up to 64 elements use a scalar bitmask
  (8 bytes for `SET`, or the narrowest
  power-of-two width 1/2/4/8 bytes for `PACKEDSET`); wider ranges use an
  aggregate array of 64-bit words. `MIN`/`MAX` on set types return the base
  type's bounds, and `SYSTEM.ROTATE`/`SYSTEM.SHIFT` support both scalar and
  wide multi-word sets (at runtime and in `CONST` expressions). In the GNU
  dialects a constant count whose magnitude exceeds the set's element count
  draws `-Wrange-exception`. A shift by exactly that count in either direction
  is valid.
- **Complex types**: ISO `COMPLEX` and `LONGCOMPLEX` and gm2's
  `SHORTCOMPLEX` (`f32` pair) support 2-argument `CMPLX(re, im)`, 3-argument
  `CMPLX(T, re, im)`, `RE`, `IM`, `ABS`, unary `+`/`-`, binary
  `+`/`-`/`*`/`/`, equality `=`/`#`, and `CONST` evaluation. The operands of
  `CMPLX(re, im)` that have a real type, variables and typed constants alike,
  must have the same one, which gives the result's components; a real
  literal or an untyped real constant takes it, and a pair of them takes the
  expected complex type's components, or forms a complex constant.
  `CMPLX(T, re, im)` converts its operands to `T`'s components. `ABS` of a
  complex value is its modulus, a real of the component type; gm2 16 returns
  the complex value unchanged. `CMPLX` is available in the PIM dialects as
  an extension; gm2 -fpim refuses it.
- **Pointers**: `POINTER TO T` (supporting forward-declared record/type names,
  deferred inline `POINTER TO RECORD ... END` definitions, dynamic open-array
  pointers `POINTER TO ARRAY OF T` with 2-argument `NEW(p, count)` and
  `DISPOSE(p)`, `NIL`, `ADDRESS^` byte dereference and equality, and
  `INC`/`DEC` pointer arithmetic).
- **Procedure types**: support `VAR` and open-array parameters and indirect
  calls. Only top-level (non-nested) procedures may be assigned to procedure
  variables or passed as procedure values.

### Expressions, Operators, and Statements

- Four-level Modula-2 operator precedence (`NOT`/`~`/`BNOT`, multiplicative
  including `BAND`, additive including `BOR`/`BXOR`, relational). The Stony
  Brook bitwise operators `BOR`, `BAND`, `BXOR`, and `BNOT` are parsed
  contextually (so variables named `BOR`/`BAND` remain valid) and work in both
  `CONST` and runtime expressions on integers and sets.
- **Floored `DIV`/`MOD` and truncated `/`/`REM`**: integer `DIV` and `MOD`
  follow Modula-2's mathematical (floored) semantics (`(-7) DIV 3 = -3`,
  `(-7) MOD 3 = 2`). ISO whole-number `/` and `REM` implement truncated
  quotient and remainder (`(-7) / 3 = -2`, `(-7) REM 3 = -1`) with divide-by-zero
  and `INT_MIN / -1` overflow checks. In the `pim` dialect whole-number
  division requires `DIV`.
- **Short-circuit booleans**: `AND` (`&`) and `OR` evaluate lazily.
- **Set operations**: union (`+`), difference (`-`), unary complement (`-s`),
  intersection (`*`), symmetric difference (`/`), subset/superset (`<=`, `>=`,
  strict `<`, `>`), equality (`=`, `#`), and membership (`IN`) on both
  scalar and wide sets. An out-of-range ordinal evaluates to `FALSE` at
  run time. Both GNU dialects reject a constant left operand of `IN` that
  falls outside the declared set bounds.
- **Value constructors and `CONST` expressions**: set constructors (including
  runtime elements and `lo..hi` ranges), record constructors (including nested
  anonymous `{...}` fields), and array constructors (including `v BY n`
  repetition, XDS open-array constructors `ARRAY OF T {...}`, and single- or
  multi-string `ARRAY OF CHAR` flattening and NUL padding). `CONST` declarations
  also support constant string `+` concatenation, `VAL`/`SYSTEM.CAST`/PIM
  type-transfer casts, `LENGTH`, XDS `LEN`, `SIZE` on constant aggregates,
  `HIGH` on constant arrays, `SYSTEM.ROTATE`/`SHIFT`, and local or qualified
  procedure aliases (`CONST ws = STextIO.WriteString;`).
- **Type conversions and PIM type-transfer**: ISO `VAL(T, x)` and PIM
  `TypeName(x)` type-transfer calls.
- **Strings**: assigning a string literal or `CHAR` value to a fixed
  `ARRAY OF CHAR` copies the bytes and zero-pads any remaining elements
  (rejecting literals longer than the destination). The empty string `""`
  coerces to `0C` in `CHAR` contexts, constant `+` concatenation folds strings
  and characters in `CONST` and expression contexts, and `LENGTH` scans up to
  the first `0C` terminator or array length.
- **Statements**: assignment (scalars and aggregates), procedure calls (function
  return values cannot be discarded as statements except for foreign C
  procedures or Stony Brook `FUNC <call>;` / `SYSTEM.FUNC <call>;`),
  `IF`/`ELSIF`/`ELSE`, `CASE` (single labels, `lo..hi` ranges, negative values,
  `ELSE`), `WHILE`, `REPEAT`/`UNTIL`, `LOOP`/`EXIT`, `FOR` (constant nonzero
  `BY` step, overflow-safe termination across full scalar domains such as
  `0C..377C` and `FALSE..TRUE`), `WITH` (captures the base record address once
  before entering the body), and `RETURN`.
- **Procedures**: `FORWARD` declarations, mutual recursion, by-value and
  out-pointer aggregate returns, target-ABI register and stack-spilled arguments
  (including `f32`/`f64`), `VAR` parameters (rejecting non-lvalues such as
  parenthesized `(x)`), and arbitrarily nested procedures with static links and
  capture frames (including sibling calls that relay enclosing frames).
- **Fixed-address globals**: `VAR x [addr]: T` requires a constant non-negative
  integer address and emits loads/stores directly against that address.
- **Exceptions and runtime checks**: ISO `EXCEPT` clauses and `RETRY` are
  supported on procedures, program modules, and `IMPLEMENTATION MODULE` bodies
  via cooperative unwinding (zero call-site overhead when unused), backing
  `EXCEPTIONS` and `M2EXCEPTION`. By default (`runtime_checks = true`, disable
  via `CompileOptions::with_runtime_checks(false)` or `--m2-no-checks`),
  fixed/open array indexing (`indexException`), subrange assignments and ordinal
  `INC`/`DEC` (`rangeException`), `NIL`-pointer dereferences (`invalidLocation`),
  `DIV`/`MOD`/`REM`/integer `/` by zero (`wholeDivException`), unmatched `CASE`
  without `ELSE` (`caseSelectException`), functions falling off the end without
  `RETURN` (`functionException`), module protection violations (`protException`),
  invalid coroutine workspaces (`coException`), integer arithmetic/conversion
  overflows (`wholeValueException` on signed/unsigned `+`, `-`, `*`, unary `-`,
  `ABS`, `INT_MIN DIV -1`, `INT_MIN / -1`, integer `INC`/`DEC`, and narrowing or
  sign-changing integer conversions), and floating-point/complex checks
  (`realDivException` and `complexDivException` on division by zero;
  `realValueException` and `complexValueException` on non-finite overflow,
  narrowing overflow to `SHORTREAL`, and out-of-range real-to-integer
  conversions) raise the corresponding `M2EXCEPTION` (or run `FINALLY` blocks
  and exit with status `1` when uncaught).
- **Constants outside a subrange**: a whole-number constant that an
  assignment, a `RETURN`, or a constructor element stores in a subrange
  excluding it, but that lies in the subrange's host type, is a statement
  raising `rangeException` when it runs; it draws warning B3040
  (`-Wrange-exception`), which `-w`, `-Wno-range-exception` and `-Werror`
  act on as on C's warnings. A constant formed outside its subrange (`CONST`,
  a case label, a bound, a default parameter, a `CONST` constructor), one
  passed for a value parameter, and one outside the host type are refused, as
  gm2 refuses a value parameter's. gm2 checks neither a record nor an array
  constructor's elements, so `r := R{0}` with `f: [1..12]` stores 0 there and
  raises here.

### Coroutines and Module Priorities

- **ISO `COROUTINES`**: stackful coroutines (`NEWCOROUTINE`, `TRANSFER`,
  `IOTRANSFER`, `ATTACH`, `DETACH`, `IsATTACHED`, `HANDLER`, `CURRENT`,
  `LISTEN`, `PROT`) backed by dedicated SSA `CoroInit` and `CoroSwitch`
  intrinsics across the pure-Rust `no_std` SSA interpreter (`Vm`), host JIT,
  and all five native targets (AArch64 and x86-64). Returning from a coroutine
  body raises `coException`. An exception a coroutine body leaves unhandled is
  reported as `uncaught exception: ` and its message on standard error, and
  the program ends with status 1.
- **PIM `SYSTEM` coroutines**: `SYSTEM.PROCESS`, `SYSTEM.NEWPROCESS`,
  `SYSTEM.TRANSFER`, `SYSTEM.IOTRANSFER`, and `SYSTEM.LISTEN` delegate to the
  same runtime.
- **ISO `Processes`**: cooperative urgency-based processes (`Create`, `Start`,
  `StopMe`, `SuspendMe`, `Activate`, `SuspendMeAndActivate`, `Switch`, `Wait`,
  `Reschedule`, `Attach`, `Detach`, `IsAttached`, `Handler`, `Me`, `MyParam`,
  `UrgencyOf`, `ProcessesException`, `IsProcessesException`) built on
  `COROUTINES` and `Storage`.
- **Module protection (`MODULE M [prio];`)**: module priority expressions are
  evaluated at compile time and enforced at runtime on procedure entry. Calling
  into a module whose priority is lower than the current protection level raises
  `M2EXCEPTION.protException` directly in the caller; otherwise the protection
  level is raised for the call and restored on every normal return or exception
  unwind.

### Predeclared Identifiers and `SYSTEM`

- Constants: `TRUE`, `FALSE`, `NIL`, plus source-location constants `__FILE__`,
  `__LINE__`, `__COLUMN__`, and `__FUNCTION__`.
- Predeclared procedures: `INC`, `DEC`, `INCL`, `EXCL`, `HALT`, `NEW`,
  `DISPOSE`.
- Predeclared functions: `ABS`, `CAP`, `CHR`, `CMPLX`, `FLOAT`, `HIGH` (open
  arrays, fixed arrays, and `CONST` arrays), `IM`, `INT`, `LEN` (XDS),
  `LENGTH`, `LFLOAT`, `MAX`, `MIN` (ordinal types, set types, and variables),
  `ODD`, `ORD`, `RE`, `SIZE` (types, variables, and open arrays), `TRUNC`,
  `VAL`. A string constant passed for an `ARRAY OF CHAR` parameter carries a
  terminating `0C`, as in GNU Modula-2, so `HIGH` of an n-character string
  constant is n.
- `SYSTEM` pseudo-module:
  - Constants: `BITSPERLOC`, `LOCSPERWORD`, `LOCSPERBYTE`.
  - Types: `ADDRESS`, `WORD`, `WORD16`, `WORD32`, `WORD64`, `BYTE`, `LOC`,
    `PROCESS`, `INTEGER8`, `INTEGER16`, `INTEGER32`, `INTEGER64`, `CARDINAL8`,
    `CARDINAL16`, `CARDINAL32`, `CARDINAL64`, `BITSET8`, `BITSET16`,
    `BITSET32`, `BITSET64`, `REAL32`, `REAL64`, `COMPLEX32`, `COMPLEX64`, plus
    gm2's `CSIZE_T` and `CSSIZE_T` and the XDS C-interop aliases `int`,
    `unsigned`, `size_t`, `INT8`/`16`/`32`/`64`, `CARD8`/`16`/`32`/`64`,
    `SET8`/`16`/`32`, and `BOOL8`/`16`/`32`.
  - gm2's `CSIZE_T` and `CSSIZE_T` are unsigned and signed whole-number types
    of their own, expression compatible with every whole-number type, as gm2
    16 compiles them: an operation with one takes the other operand's type,
    so `n + i` is an `INTEGER` and `(n + i) = l` with `l: LONGINT` is
    refused, as `i = l` is. A VAR parameter of either takes a whole-number
    variable of its size, and the other way round. gm2 goes further in four
    ways that badc does not follow: it mixes either type with `REAL`,
    `CHAR`, `BOOLEAN`, enumeration, `BITSET`, and `ADDRESS` operands; it
    passes a whole-number variable of any size to a VAR parameter of either,
    storing 8 bytes over a 4-byte one; it refuses `MAX` and `MIN` of them;
    and it takes a negative constant for `CSIZE_T` with a warning, which
    badc refuses as for every unsigned type.
  - The storage types `WORD`, `WORD16`, `WORD32`, `WORD64`, `BYTE`, and `LOC`
    take a value of any type of their size, whose bits are transferred, and a
    whole-number constant whose two's complement or unsigned representation
    fits in their size. In both GNU dialects `WORD` is `WORD32`, including
    on 64-bit targets. A `VAR WORD` formal can therefore alias an `INTEGER`
    or `SHORTREAL` safely. `LOCSPERWORD` still counts bytes in the machine
    word, which is eight for a 64-bit target.
  - Builtins: `ADR` (variables, procedures, string literals, and `CONST`
    aggregates), `CAST`, `SIZE`, `TSIZE`, `TBITSIZE`, `VAL`, `ADDADR`,
    `SUBADR`, `DIFADR`, `MAKEADR`, `ROTATE` (scalar and wide sets), `SHIFT`
    (scalar and wide sets), `FILL`, `FUNC`, `NEWPROCESS`, `TRANSFER`,
    `IOTRANSFER`, `LISTEN`, and gm2's `THROW(n)`, which raises an exception
    that an `EXCEPT` part handles, of a source of its own: neither
    `M2EXCEPTION.IsM2Exception` nor `EXCEPTIONS.IsCurrentSource` of an
    allocated source holds for it.

### Program Entry, `HALT`, and Target Output

- When a program `MODULE` is present, it lowers to a C-ABI `main` function
  returning `i32`. Falling off the end or executing `RETURN` in the main module
  body runs `FINALLY` blocks in reverse order and exits with `0`.
- When only `DEFINITION`/`IMPLEMENTATION` library modules are compiled, no
  `main` is emitted; module `BEGIN` and `FINALLY` bodies register in
  `Program::init_funcs` so a C host program initializes and finalizes them
  automatically.
- `HALT(code)` (or `HALT()` for exit code `1`) runs all `FINALLY` blocks in
  reverse order and terminates with `code` from both the main module body and
  any called procedure (calling `exit` when invoked outside `main`, which `Vm`,
  `jit_run`, and native executables all handle).
- In the CLI, native executable emission works for all five targets
  (`linux-x64`, `linux-aarch64`, `macos-aarch64`, `windows-x64`,
  `windows-aarch64`). Through the library API directly,
  `emit_native_with_options(..., OutputKind::Executable)` works standalone for
  Linux and macOS, while Windows PE executables link `badc::embedded_runtime()`
  for `__c5_entry`; `OutputKind::Relocatable` works standalone on all five
  targets.
- Under `-g`, the debug information describes the module globals and each
  procedure's parameters and locals.

## Other Modula-2 Sources

[`demos/modula2`](../../demos/modula2/) runs gcc 14.2.0's gm2 testsuite, the
`gm2-libs` and `gm2-libs-iso` libraries, and the Amsterdam Compiler Kit's
Modula-2 library and test programs through the front end, and fails when a
file listed in `demos/modula2/expected/<host>.txt` misses what its suite
expects.

The testsuite runs against badc's bundled modules. The `@gm2-libs` checks
repeat the positive GNU PIM tests with gm2's PIM sources on the search path
and its C++ helpers linked for execution. The smoke supplies gm2's full
`libc.def` explicitly in `extensions/pass@gm2-libs` because the test
directory's smaller definition omits the allocator used by `SysStorage`.

The strict PIM and ISO dialects diagnose overflow in typed constant
arithmetic and distinguish arrays whose types were declared separately.
In the gm2 dialects, fixed arrays are also compatible for assignments,
value parameters and `VAR` parameters when their index types and bounds,
element types and storage layouts agree.

gm2 16 computes an operation on unhosted subranges in a 128-bit type and
converts an unhosted value to another whole-number type without a check:
where it wraps or truncates such a value silently, badc raises unless
run-time checks are off, and then gives gm2's value. A relation converts
too: for b = -3 of `[-5..5]` and a CARDINAL c = 10, gm2 compares unsigned and
gives FALSE for `b < c` and `b = c`, where badc raises. A value past 64 bits,
which gm2 holds, is refused as a constant and overflows at run time here;
`SIZE` of such an expression is 8 (gm2: 16), and a C variadic argument takes
8 bytes (gm2: 16).

A `DEFINITION MODULE FOR "C"` procedure names the C function of its own
name. Without `EXPORT UNQUALIFIED`, gm2 16 refers to `module_name` and badc
to `name`; with it, both use `name`. A plain definition module's procedure
is `module_name` in gm2 16, with a library's prefix such as `m2pim_` before
it, and `module__name` in badc, so C written to gm2's names does not link
with badc's.

An unnamed variant tag takes no space in badc, including in a nested
variant arm. This matches a C structure containing a union. GNU Modula-2
16.2.1 stores an unnamed tag inside an arm. Both omit it at the record's
top level.

```modula2
TYPE R = RECORD
  CASE : BOOLEAN OF
    TRUE: a: CHAR; CASE : BOOLEAN OF TRUE: b: CHAR | FALSE: n: CHAR END
  | FALSE: i: CHAR
  END
END;
```

On x86-64, badc places `b` at byte 1 and gives `R` size 2. GNU Modula-2
places `b` at byte 2 and gives `R` size 3. To share this record with
code compiled by gm2, name the inner tag (`CASE inner: BOOLEAN OF`) in
both builds. Both then place `b` at byte 2 and give `R` size 3.

The smoke's object checks compile all 75 implementation modules in
`gm2-libs-iso` under `--m2-dialect=gm2-iso -fextended-opaque` and all 44 in
`gm2-libs` under `--m2-dialect=gm2-pim`. The ISO library uses extended opaque
types to pass one opaque type for another and to call `DISPOSE` on imported
opaque pointers.

### Remaining smoke results on macOS ARM64

Of the 1,435 checks in the first per-file baseline (`17b42d9cdb`), 1,306
are listed as passing, including all 127 negative tests under `-Werror`.
The 128 misses and one skipped program break down by first diagnostic or
run outcome as follows.

| Checks | Reason |
|---:|---|
| 80 | Strict dialects reject GNU library extensions. These are ISO definition-module `EXPORT` lists (39), optional parameters (23), `__BUILTIN__` marks (14), PIM `FINALLY` (2), `DISPOSE` on an opaque type in `RTgen` (1) and an opaque string passed as `ADDRESS` in `GetOpt` (1). The GNU library checks above pass. |
| 35 | The bundled modules lack GNU APIs. These include `M2RTS.HALT` or `ExitOnHalt` (4), `Builtins` stack operations and nonlocal jumps (9), `DynamicStrings` (8), `Preemptive` (3), `MemStream` and `StringConvert` (2 each), and `Args`, `M2LexBuf`, `RndFile.IOChan`, `Selective`, `ShortStr`, `wrapclock` and `wraptime` (1 each). |
| 11 | ACK library extensions include `D` suffixes on numeric literals (6), arithmetic on `NIL` in `Unix.def` (4) and `LONG` in `RealInOut` (1). |
| 2 | The standalone `run/pass` tests `line` and `testparam` contradict their own line number and array bound. GNU's harness does not run them. |
| 1 | The smoke skips `iso/run/pass/testsystem.mod`. Its printer searches beyond the set's last member and runs for about four billion iterations when out-of-range `IN` returns `FALSE`. |

The 812 additional `@gm2-libs` checks have four misses. The pinned sources
lack `M2LexBuf` and `M2Printf`. The other two repeat the contradictory
standalone `run/pass` tests.

## Limitations and Unimplemented Features

- **Cooperative `IOTRANSFER` and `LISTEN`**: `IOTRANSFER` performs a cooperative
  transfer and `LISTEN` inspects/yields cooperatively; hardware interrupt
  preemption and OS signal-driven asynchronous coroutine wakeup are not
  implemented.
- **Constant sets**: A set used in a constant expression can have up to
  8,388,608 elements (1 MiB). Larger GNU sets can be declared, queried
  with `TSIZE` or `TBITSIZE`, and operated on at run time.
- **Precompiled binary inputs in `--interp`**: mixing `.c` and Modula-2
  sources works in `--interp`, `--jit`, and native linking, and precompiled
  `.o`, `.a`, `.dylib`/`.so`/`.dll`, `.s`/`.S`, and `-l`/`-L` inputs work in
  both `--jit` and native linking; `--interp` executes pure SSA sources only.
- **ISO Parts 2 and 3**: generic modules (ISO/IEC 10514-2) and object-oriented
  extensions (ISO/IEC 10514-3) are not implemented.
