macro_rules! base_usage {
    () => {
        "\
usage: badc [options] <input...> [program-args...]
       badc [options] -    [program-args...]   (read source from stdin)
       cat foo.c | badc [options]              (same -- stdin auto-detected
                                                when not a terminal)

Inputs are positional and may mix `.c` sources, `.s` / `.S`
assembly sources, c5 `.o` objects, and `.a` archives. A single
`.c` input compiles and emits a binary directly; two or more
inputs (or any `-l` / `-L` / `-c` flag) run through the cross-TU
linker. `.i` is C that is preprocessed already: its line markers
and pragmas apply and nothing in it is expanded again. `.S` (and
`.sx`) run through the preprocessor with `__ASSEMBLER__`
predefined before being assembled; `.s` is assembled verbatim.
`-x <language>` names the language of the
inputs after it instead -- `c`, `cpp-output`, `assembler` or
`assembler-with-cpp` -- until the next `-x`; `-x none` returns to
the suffix.

Output mode -- pick at most one (defaults to a native binary):
  --interp                 Run under the SSA interpreter.
  --jit                    Lower in-process and call main() directly.
  --shared                 Produce a shared library (.dylib / .so /
                           .dll) exporting every #pragma export(name)
                           function. An ELF library reaches what it
                           exports through its PLT and GOT, so a
                           definition the loader finds first takes its
                           place; -Bsymbolic binds the library's
                           references to its own definitions,
                           -Bsymbolic-functions only those to its
                           functions. A reference no input defines
                           links in an ELF library and fails a Mach-O
                           or PE one; ld64's -undefined warning,
                           suppress or dynamic_lookup (also as
                           -Wl,-undefined,<value>) has a Mach-O image
                           look it up at load time.
  -bundle, -flat_namespace On Mach-O: a library only dlopen loads
                           (MH_BUNDLE), and an image whose imports
                           name no library (flat lookup).
  -bundle_loader <exe>     A bundle binds what <exe> exports to the
                           main executable.
  -Wl,-stack_size,<hex>    ld64's: the main thread's stack size a
                           Mach-O executable's LC_MAIN records.
  --list-symbols           Print built-in keywords / library calls /
                           constants and exit.
  --list-diagnostics       Print the diagnostic catalog -- code,
                           name, default level, class, groups -- and
                           exit.
  --explain <selector>     Print one catalog row and exit. The
                           selector is a diagnostic name, an alias, or
                           a `B` code.
  --dump-headers           Print every bundled header to stdout and
                           exit. Useful for extracting a header into
                           `./include` to override it locally.
  --dump-bindings          Print the library bindings the bundled
                           headers state for --target, one
                           `<soname> <symbol>` per line, and exit.
  --dump-c-library         Print the C library the bundled headers
                           describe for --target, as
                           src/badc_codegen/bindings/<target>.txt records it, and
                           exit.
  --dump-native-link <obj>...
                           Merge the relocatable objects and print the
                           sections and the symbols the merge defines,
                           then exit.
  -v                       Report the version on stderr and go on with
                           the build; with no input, only report it.
                           -Wl,-v reports the linker's.
  --version                Print the version and exit.
  @<file>                  Read arguments from <file>, which may name
                           other response files; an unreadable one
                           stays an argument.
  --rsp-quoting=posix|windows
                           How a response file splits into arguments:
                           GNU's (the default) or CommandLineToArgvW's.
  --install [<dir>]        Write every embedded header and the runtime
                           source under <dir> (default $BADC_HOME, else
                           ~/.badc), recreating the include/ + lib/
                           hierarchy, then exit. A build that names the
                           tree (--badc-home=<dir>, or $BADC_HOME) reads
                           the installed copies: <dir>/include is
                           searched before the embedded headers,
                           <dir>/lib/runtime.c replaces the embedded
                           runtime, the files in <dir>/lib/rust replace
                           the bundled Rust library's, and <dir>/lib
                           joins the -l search, so
                           editing an installed file changes the build
                           without rebuilding badc.
  --badc-home=<dir>        Read the installed tree under <dir> (see
                           --install). Defaults to $BADC_HOME; an empty
                           <dir> reads no installed tree even with the
                           variable set. Nothing else -- not ~/.badc, not
                           the directory the executable sits in -- is
                           read, so the image depends on the command line
                           and the environment alone.
  --emit-runtime-sets <dir>
                           Compile the runtime and the on-demand C library
                           for native targets at -O0 with debug information
                           and at -O, and the WASI libraries at -O, under
                           <dir>/<source fingerprint>, then exit. A link
                           takes them from the directory
                           $BADC_RUNTIME_SETS_DIR names, writing a missing
                           one there, instead of compiling those sources,
                           unless $BADC_RUNTIME_SOURCE is set. A release
                           binary embeds them and takes those first.
  --verify-runtime-sets    Compile the runtime sets the binary embeds again
                           and check they match, then exit.
  --dump-pp, -E            Run the preprocessor on the input and
                           write the expanded source to `-o`'s path,
                           or to stdout when `-o` is absent or names
                           `-`.
  -dM                      With -E, print a #define line per macro the
                           unit ends with, predefined ones included.
  -P                       With -E, write no line markers.
  -fsyntax-only            Check each unit through the front end (an
                           assembler unit through the assembler) and
                           write nothing; -E takes precedence.
  --dump-prototypes        Print each function, extern object and record
                           member a unit declares with the type of its
                           address, and each typedef name with the type
                           of a pointer to what it names, spelled in C.
  --dump-enumerators       Print each enumeration constant a unit
                           declares at file scope with its value.
  --dump-records           Print the size, alignment and member offsets
                           of each structure and union a unit defines
                           with a tag or a typedef name, as laid out
                           for --target.

Multi-TU knobs:
  -c, --compile-only       Emit a c5 `.o` per source instead of
                           linking. Output is `-o`'s path when a
                           single source is named, otherwise
                           `<stem>.o` next to each input. The
                           output is a standard ELF64 ET_REL
                           object (machine code + symbol table +
                           relocs) linkable by `ld` / `lld`.
                           Target pins at compile time.
  -S                       As -c, writing the object's assembly
                           listing in its place: `<stem>.s`, or
                           -o's path (`-o -` standard output).
                           Each function's instructions with
                           their offsets, bytes and text, block
                           labels and the symbols operands name.
                           With -g, `# <file>:<line>` ahead of the
                           instructions of each source line.
  --ar -o <lib>.a <inputs> Compile the sources and archive them with
                           the objects, with a symbol index.
  --ar <key> <lib>.a [file...]
                           POSIX ar: d p q r t x with c s S u v D, as
                           badc runs when named `ar` / `*-ar`; named
                           `ranlib` / `*-ranlib` it indexes archives.
  -L <dir>                 Library search path for `-l<name>`.
                           Repeatable; probed in declared order, ahead
                           of the --sysroot directories.
  -l <name>                Link `lib<name>`: a shared library (`.so` /
                           `.dylib` / `.tbd` / `.dll`) becomes a
                           load-time dependency whose exports resolve
                           undefined references, else the `.a` archive
                           is pulled in member by member on demand.
                           Searched in the -L directories, then in the
                           standard directories under --sysroot; no
                           other directory is read.
  -F <dir>                 Search framework headers after -I. For
                           -framework, search this directory
                           ahead of System/Library/Frameworks and
                           Library/Frameworks under --sysroot.
  -framework <name>        Link the Mach-O framework `<name>`: its
                           `.tbd` stub, else its library.
  -dead_strip_dylibs       ld64's: a Mach-O image loads only the
                           libraries that a reference needs, not each
                           one that the command names.
  -weak-l<name>, -weak_library <path>, -weak_framework <name>
                           ld64's: as -l, the path of a library, and
                           -framework, for a library that may be
                           missing when the program starts. The
                           addresses of what it has are null then.
  -Wl,-ObjC                ld64's: take each archive member with an
                           Objective-C class or category, or with
                           Swift metadata, whether or not a reference
                           asks for it.
  -rpath <dir>, -rpath=<dir>
                           Name <dir> to the loader of the image, which
                           looks there for its libraries: DT_RUNPATH in
                           an ELF image, and LC_RPATH, which stands for
                           `@rpath`, in a Mach-O one. Repeatable.
  -u <symbol>, -u<symbol>, --undefined=<symbol>
                           Treat <symbol> as referenced, so the archive
                           member defining it joins the link.
                           Repeatable. Under --jit and
                           --interp it reaches the runtime pool only.
  --whole-archive, --no-whole-archive
                           Load every member of the archives named
                           after --whole-archive, up to
                           --no-whole-archive, whether or not a
                           reference asks for it.
  --start-group, --end-group
                           Search the archives between the two again
                           until a pass resolves no new reference.
  -T <script>, --script=<script>
                           Lay out the image as the GNU ld script
                           directs. Inputs are objects and archives
                           (compile sources with -c first). ELF
                           targets only.
  --ld <args>              As the first argument: run the GNU ld
                           surface on the rest, as badc does when named
                           `ld` / `*-ld`.
  --sysroot=<dir>, -isysroot <dir>
                           The root holding the target's headers and
                           libraries. Its standard include directories
                           are probed after the bundled headers, its
                           standard library directories after -L. For
                           a Mach-O target $SDKROOT is the default, as
                           for the platform's own tools; an empty <dir>
                           withdraws it. Without a sysroot no system
                           directory is read, on a native link too, so
                           an image follows from the command line and
                           the environment alone.
  -Map=<file>, -Map <file> Write a GNU-ld-style link map (output
                           sections, per-input-section placement,
                           symbol addresses) to <file>. ELF output
                           only.
  --print-map              Print the link map to stdout.
  --out-implib=<file>, --out-implib <file>
                           Write a PE DLL's import library to <file>,
                           as link.exe writes one beside the DLL.
  --delayload=<dll>, --delayload <dll>
                           Load <dll> on the first call of an import
                           from it, as link.exe's /DELAYLOAD does.
  --stack=<reserve>[,<commit>], --stack <reserve>[,<commit>]
                           Size a PE image's initial thread stack, as
                           link.exe's /STACK does (default 8 MiB).
  --entry=<sym>, -e <sym>  Enter the image at <sym>; overrides
                           `#pragma entrypoint` and `main`.
  -Wl,<arg>[,<arg>...], -Xlinker <arg>
                           Pass arguments to the link: each option is
                           one the link implements (this list, -O<n>,
                           --as-needed) and is refused by name
                           otherwise; any other argument is an input.
                           For PE images, link.exe's /STACK:, /ENTRY:,
                           /SUBSYSTEM:, /DEF:, /DELAYLOAD:, /IMPLIB:,
                           /INCLUDE:, /LIBPATH:, /OPT:, /GUARD:,
                           /INTEGRITYCHECK, and /WX are such options.
                           An option's operand may come from the next
                           group, as in -Xlinker -z -Xlinker now.
  -pie, -no-pie            Link an ELF executable position-independent
                           (`ET_DYN`, the default) or at its link
                           address (`ET_EXEC`), where the absolute
                           fields of a `-fno-pic` object resolve and
                           the sources the link compiles take the
                           `-fno-pic` code. The last one wins; `-c` and
                           `--shared` ignore both. A Mach-O or PE
                           executable is always position-independent.
  --build-id[=sha1|tree|fast|none], -z <keyword>, -X, ...
                           GNU ld's image options. Every link takes
                           --build-id (bare, sha1 and tree: a 20-byte
                           SHA-1; fast: lld's 8-byte XXH3), -z
                           max-page-size=, -z
                           [no]pack-relative-relocs, -z [no]execstack,
                           -z stack-size= (PT_GNU_STACK's size),
                           --[no-]warn-execstack,
                           --[no-]warn-rwx-segments, -z now, -z [no]text,
                           --no-apply-dynamic-relocs, --strip-debug
                           (ld's -S, as -Wl,-S), -X, --discard-none,
                           --emit-relocs, --no-undefined / -z defs,
                           -Bsymbolic, -Bsymbolic-functions and
                           --fatal-warnings; one without
                           -T also -z relro and, for --shared, -z
                           undefs; one with -T --no-dynamic-linker,
                           --orphan-handling=, -z
                           norelro, -z muldefs, -z common-page-size=,
                           -z noseparate-code, the DT_FLAGS_1 keywords
                           (-z nodelete, -z origin, ...) and, for
                           AArch64, --fix-cortex-a53-843419, as the
                           --ld persona's final link does. Without -z
                           [no]execstack an input whose
                           .note.GNU-stack is executable makes the
                           stack executable, as in GNU ld. --build-id
                           and -z apply to ELF images. Any other is
                           refused by name.
  --subsystem=<kind>       Stamp the PE subsystem (case insensitive).
                           Use console (cui), windows (gui), native
                           (nt), driver, efi_application,
                           efi_boot_service_driver,
                           efi_runtime_driver, or efi_rom. A dash
                           can replace an underscore. Overrides
                           `#pragma subsystem`. Without one a
                           WinMain / wWinMain program is a windows
                           one, as link.exe infers.
  -mwindows, -mconsole     --subsystem=windows / console.
  --backend-threads=N      Run a lowering's per-function work on at
                           most N threads of the --jobs budget,
                           whatever the unit's size; 1 keeps it on
                           one. Without it a unit of many functions
                           takes what the budget holds. The output is
                           the same for every N.
  --jobs N, -jN            Compile independent `.c` sources
                           concurrently in up to N worker threads
                           (capped at the source count). Output is
                           byte-identical to a sequential build and
                           diagnostics stay grouped per source in
                           source order. Defaults to the host's
                           available parallelism.

Compile knobs:
  -O, --optimize           Run the SSA optimization passes (mem2reg,
                           inlining, rotate and branch const-fold,
                           immediate dedup) and predefine
                           `__OPTIMIZE__=1` (override with `-D` / `-U`);
                           `NDEBUG` is left to `-D`. Off by default. The
                           `-O1`/`-O2`/`-O3`/`-Os`/`-Oz`/`-Ofast`/`-Og`
                           forms all select this single level; `-O0`
                           disables it.
  --inline-cap=N           The largest leaf body, in SSA instructions,
                           that -O inlines at its call sites (default
                           64). An `inline` body is measured against a
                           multiple of it and an always_inline one
                           against none; 0 leaves only always_inline.
  --dump-ssa               Print each function's SSA and register
                           allocation to stderr before lowering.
  --verify-ssa             Check the SSA rules after each pass and stop
                           at the first pass that breaks them; a debug
                           build of badc always checks.
  -g, --debug              Emit DWARF debug info. Off by default;
                           adds ~10-30% to the output size. `-g1`
                           .. `-g3` and `-ggdb[0-3]` select the same
                           single level of detail. A PE link also
                           writes `<image stem>.pdb` beside the image.
  -g0, --no-debug          Skip DWARF emission (the default).
  -gdwarf[-<n>]            Emit DWARF debug info, of version <n>
                           (2 .. 5) when one is named. `-gdwarf32` /
                           `-gdwarf64` pick the DWARF format and
                           `-g[no-]strict-dwarf` the construct set;
                           neither turns debug info on by itself. badc
                           writes version 4 in the 32-bit format and
                           reports a request it cannot produce as
                           `dwarf-output`.
  --freestanding           Do not link the embedded startup runtime.
                           The image enters at the program's own entry
                           (`__c5_entry` by default, or the
                           `#pragma entrypoint` symbol), which the
                           program must define. A Linux image is
                           placed at its link address, and is a static
                           executable unless it binds a shared-library
                           symbol. It has no C library: a name only
                           the C library defines is undefined.

  --target=<spec>, -target <spec>
                           Pick the binary format (one of
                           macos-aarch64, linux-aarch64, linux-x64,
                           windows-x64, windows-arm64, corgos-aarch64,
                           corgos-x64, uefi-aarch64, uefi-x64, wasm32,
                           wasm32-wasi, wasm64, wasm64-wasi). Defaults
                           to the host. The corgos and uefi targets
                           imply --freestanding.
                           --interp compiles for the target
                           (its data model, predefined macros and
                           headers) and interprets that program; its
                           C library calls go to the interpreter's
                           own library. --jit runs host code and
                           takes no other target.
  -o <path>                Output path. Default depends on output
                           mode and target (.exe / .dylib / .so /
                           .dll suffixes added as appropriate). A
                           stdin source defaults to `a.bin`
                           (`a.exe` on Windows targets).
  -D NAME[=VALUE]          Predefine an object-like macro
                           (`-D X` <=> `-D X=1`).
  -U NAME                  Drop a predefine, including any
                           default predefine.
  -I path                  Add a header search path, probed before
                           the bundled headers on #include.
                           Repeatable.
  -iquote path             Add a search path for #include \"...\" only,
                           probed after the including file's directory
                           and before the -I paths. Repeatable.
  --embed-dir path         Add a directory #embed searches: the only one
                           for #embed <...>, after the including file's
                           directory for #embed \"...\". Repeatable.
  -isystem path            Add a directory of system headers, probed
                           after the -I paths and before the bundled
                           headers; its headers are left out of -MM and
                           of the unused-binding warnings. Repeatable.
  -fno-builtin[-<name>]    Treat a call spelled with a library
                           function's own name as an ordinary call the
                           compiler may not fold, and drop the
                           recovery that declares an undeclared library
                           function by auto-including its header. The `__builtin_` spellings keep
                           folding. -fbuiltin restores the default.
  -flax-vector-conversions[=all|integer|none]
                           Let two vector types of one size convert
                           implicitly: any two (all, the bare flag), or
                           two integer ones; -fno-lax-vector-conversions
                           is none. The default is none, and all under
                           --msvc, where every NEON vector is __n128.
  -ffreestanding           Compile for a freestanding implementation:
                           -fno-builtin, and `__STDC_HOSTED__` is 0.
                           -fhosted restores both.
  -nostdinc                Drop the bundled headers and the system
                           directories from the #include search, leaving
                           only -I, -isystem, -iquote and the including
                           file's own directory. A name none of those
                           carries is an error, and
                           the auto-include retry is off.
                           `-isystem $(badc -print-file-name=include)`
                           restores the compiler's own headers.
  -nostdlibinc             As -nostdinc, keeping the compiler's own
                           headers (<stdarg.h>, <stddef.h>, <stdint.h>,
                           the intrinsic headers, ...).
  -print-file-name=<name>  Print the full path of <name>, or <name> when
                           badc has none. `include` names the directory
                           of the compiler's own headers; on the
                           #include search it serves them from the
                           binary.
  -include FILE            Splice the named header in front of the
                           source as if `#include \"FILE\"` opened
                           the translation unit. Repeatable; later
                           flags expand after earlier ones.
  -pthread                 Define _REENTRANT; the POSIX threads are in
                           each target's C library, so a link adds none.
  -arch <name>             The Darwin driver's architecture; arm64 for
                           the macOS target, refused elsewhere.
  -H, --show-includes      Print every #include's resolved path to
                           stderr; leading dots mark nesting depth and
                           a missing header prints as
                           `! <name> (missing)`.
  -M                       Write a make dependency rule naming the
                           source and every header it opened, and
                           compile nothing. Goes to stdout unless
                           -MF (or -o) names a file.
  -MM                      As -M, but omit system headers: the
                           compiler's own header set and anything
                           resolved from a system fallback
                           directory. Headers from -I, -iquote or
                           the including file's directory are user
                           headers and stay.
  -MD                      Write the rule to a file and compile as
                           usual. The file is -MF, else the -o
                           object with its suffix replaced by `.d`,
                           else the source's base name + `.d`.
  -MMD                     As -MD with -MM's header filter.
  -MF file                 Write the dependency rule to `file`.
  -MT target               Name the rule's target, used verbatim.
                           Repeatable; replaces the default name.
  -MQ target               As -MT, but quote the name for make.
  -MP                      Add an empty rule for each prerequisite
                           so a deleted header does not stop make.
  -w                       Report no warning at all.
  -Wall / -Wextra          Enable a group of diagnostics.
  -Wpedantic               --list-diagnostics prints the group each
                           row belongs to. -pedantic is
                           -Wpedantic, -pedantic-errors -Werror=pedantic.
  -W<sel> / -Wno-<sel>     Report or ignore one diagnostic. A selector
                           is its name, an alias, its `B` code, or a
                           group name. A warning name of another
                           compiler that badc does not implement is
                           taken: turned on, it reports B7012; any other
                           unknown name is refused, except in -Wno-<sel>.
  -Werror / -Wno-error     Report every warning as an error, or undo
                           that. The unit still parses whole and fails
                           at the end of the phase.
  -Werror=<sel>            Report one diagnostic as an error, or put it
  -Wno-error=<sel>         back to a warning.
  -fpermissive             Report as warnings the diagnostics that are
                           errors by default: int-conversion,
                           incompatible-pointer-types, implicit-int
                           and return-mismatch.
  -Wframe-larger-than=<n>  Report a function whose stack frame exceeds
                           <n> bytes (kB / KiB / MB / MiB suffixes
                           apply). The saved registers and the frame
                           record count; alloca and VLAs do not.
  -Wa,<opt>[,<opt>]        Hand an option to the assembler. badc's
  -Xassembler <opt>        assembler is built in, so each option is
                           checked against what it implements rather
                           than passed on; an option it does not
                           implement is refused by name. `-Wa,-L`
                           (`--keep-locals`) keeps the local-label
                           temporaries -- the `.L`-prefixed names --
                           in a `-c` object's symbol table, which
                           are dropped without it.
  -m16 / -m32 / -m64       Code model, x86 targets only. `-m16` and
                           `-m32` preprocess the unit as i386 (`__i386__`
                           defined, `__x86_64__` not, ILP32 widths) and
                           put its object out as ELFCLASS32 / EM_386;
                           `.code16` / `.code32`
                           in the source select the encoding. badc
                           generates no i386 machine code, so a `.c`
                           source under either is refused unless -E.
  -mcmodel=<model>         Code model: small (the default); kernel,
                           linux-x64 `-c` and `--ar` only, addressing
                           externals as sign-extended 32-bit absolutes
                           for an image linked in the top 2 GiB; tiny,
                           linux-aarch64 only, lowered as small.
  -Wp,-MD,file             The preprocessor spellings of -MD / -MMD,
  -Wp,-MMD,file            which take the output path as an operand.
                           The rule keeps the source-derived name; -o
                           does not name it.
  -q, --quiet              Suppress `info:` chatter on stderr (the
                           per-source `info: compiling <path>`
                           progress line in multi-TU mode and the
                           `info: wrote file <path>` line emitted
                           after each output write). Errors and
                           warnings are unaffected.
  --export-all             Export every non-static function in native
                           output (Mach-O / ELF / PE) so a runtime
                           dlopen consumer can dlsym it without a
                           #pragma export. An ELF or Mach-O --shared
                           library exports its default-visibility
                           functions and data without it; a PE one
                           its dllexport ones.
  --export-data            Export every non-static data global from an
                           executable into its dynamic symbols so
                           another module resolves it, the data half
                           of the toolchain's -rdynamic. Pair with
                           --export-all for full coverage.
  --export=<name>          WebAssembly: export symbol <name> (repeatable).
  --no-entry               WebAssembly: omit the default entry export.
  --gc-sections            Drop the input sections, or a WebAssembly
                           module's functions and data, the output
                           does not reach; --no-gc-sections undoes it.
  --import-memory          WebAssembly: import `env.memory` instead of
                           defining linear memory.
  --initial-memory=N       WebAssembly: initial linear memory size in bytes
                           (multiple of 65536).
  --max-memory=N           WebAssembly: maximum linear memory size in bytes
                           (multiple of 65536).
  --stack-size=N           WebAssembly: shadow stack size in bytes (default
                           1048576; also `-Wl,-z,stack-size=N`).
  --allow-undefined        WebAssembly: emit unresolved references as host
                           imports instead of failing the link.
  --gnu                    Define the GNU C identity macros (__GNUC__,
                           __VERSION__, __extension__, ...). Off by
                           default: badc implements most but not all of
                           the GNU C surface, so code gating a feature
                           badc lacks (__int128) on __GNUC__ keeps
                           compiling unless this is requested. They
                           claim GNU C 4.3.0.
  -fgnuc-version=V         Define the GNU C identity macros claiming
                           version V (major[.minor[.patch]]); 0 defines
                           none. The last of it and --gnu wins.
  --msvc                   Windows targets: define the MSVC identity
                           macros (_MSC_VER, _MSC_FULL_VER, _M_X64 /
                           _M_ARM64, ...) and leave __STDC__ undefined,
                           as cl does. Off by default.
  -std=<dialect>           Language dialect (c99, gnu11, ...): sets
                           __STDC_VERSION__ (C17 by default) and, from
                           c23 on, the bool/true/false keywords. The GNU
                           extensions are available in every dialect.
                           Under --gnu, `gnu*` clears __STRICT_ANSI__ and
                           `c*` / `iso*` set it; without the flag --gnu
                           reports strict conformance. `c*` / `iso*` before
                           c23 replace trigraphs.
  -trigraphs, -ftrigraphs  Replace trigraphs (C17 5.2.1.1) whatever the
  -fno-trigraphs           dialect, or keep them as written.
  -fgnu89-inline           Use the GNU89 inline linkage model: `extern
                           inline` provides no external definition and a
                           plain `inline` does. The default is C99
                           6.7.4p6, the inverse, from -std=c99 on, and
                           GNU89 before it. Per function,
                           __attribute__((gnu_inline)) selects GNU89
                           whatever the default is. With --gnu the model
                           is reported as __GNUC_GNU_INLINE__ /
                           __GNUC_STDC_INLINE__.
  -fms-extensions          Accepted: the unnamed members of a tagged or
                           typedef'd structure or union type it allows
                           are accepted without it.
  -fstrict-flex-arrays[=N] Which trailing array members
                           __builtin_object_size treats as unbounded
                           when reached through a pointer: at level 0
                           (the default) every one, at 1
                           those declared [], [0] or [1], at 2 those
                           declared [] or [0], at 3 only []. The bare
                           form selects level 3. A [] member is
                           unbounded at every level.
  -fconserve-stack         Inline only while the caller's frame stays
                           within 100 bytes or 400% growth over its own,
                           in place of 256 bytes and 1000%.
  -fno-zero-initialized-in-bss
                           Keep an object initialized to zero in .data;
                           only one with no initializer goes to .bss.
  -fno-jump-tables         Dispatch every switch through the compare
                           tree, never a jump table, so no switch takes
                           an indirect branch. -fjump-tables restores
                           the default.
  -fno-optimize-sibling-calls
                           Keep every call a call: a call whose result
                           the function returns is not turned into a
                           jump after the epilogue, which is the default
                           without -O. -foptimize-sibling-calls makes the
                           jumps at every level.
  -fcrash-report           A hosted executable reports a fatal signal
                           (an exception no handler takes, on Windows):
                           the signal and its address, the registers,
                           and the frames, named by the symbol table or
                           a -g build's PDB. On with any -fsanitize
                           check; -fno-crash-report turns it off.
  -fno-plt                 A call to a library function or to one the
                           unit declares without defining loads the
                           callee from its GOT entry and calls through
                           it, with no PLT stub: x86-64 ELF objects, and
                           aarch64 ones under -fPIC. A hidden or static
                           callee stays direct. -fplt restores the
                           default.
  -fno-unroll-loops        Keep -O from fully unrolling constant-trip
                           loops. -funroll-loops restores the default.
  -fno-tree-vectorize      Disable -O loop and straight-line (SLP)
                           auto-vectorization; -ftree-vectorize,
                           -f(no-)tree-loop-vectorize, and
                           -f(no-)tree-slp-vectorize toggle each part.
  -fno-strict-aliasing     Accepted; badc makes no type-based aliasing
                           assumption.
  -fno-fast-math           Sets an earlier -ffp-contract=fast back to on.
  -fPIC, -fpic             Emit a position-independent `-c` object: a
  -fPIE, -fpie             switch table takes the label-difference form,
                           so no absolute relocation reaches the object.
                           Under -fPIC another ELF module may preempt the
                           unit's definitions; under -fPIE, code for an
                           executable, they bind directly and thread-locals
                           take the executable TLS models. The last one
                           given wins and sets __pic__ / __PIC__ (and
                           __pie__ / __PIE__) to 1 or 2.
                           An executable's own form is -pie / -no-pie.
  -fno-pic, -fno-pie       Compile the `-c` object for a link that
                           resolves its relocations statically, keeping
                           a relocation-carrying `const` in .rodata.
                           Without it such storage goes to .data.rel.ro,
                           so the unit's remaining `const` objects keep
                           the image's read-only prefix. On x86-64 its
                           tables are addressed absolutely, so it links
                           into a -no-pie or --freestanding image.
                           Implied by -mcmodel=kernel.
  -fmin-function-alignment=N
                           Start every function at a multiple of N
                           bytes (a power of two), filling the gap with
                           NOPs and raising the code section's own
                           alignment to match. The default 1 packs each
                           function against its predecessor. A symbol's
                           size covers its instructions only; the fill
                           belongs to no function.
  -fpatchable-function-entry=N[,M]
                           Put N NOPs at every function entry, M of them
                           (default 0) ahead of the symbol, and record
                           the area's first byte in a per-function
                           __patchable_function_entries section linked
                           to the function's text section. A function's
                           patchable_function_entry attribute replaces
                           the pair; the alignment above applies to the
                           area's first byte. ELF targets.
  -pg                      Call the profiling entry point from every
                           function not marked no_instrument_function:
                           __fentry__ at the symbol under -mfentry (the
                           default), mcount after the prologue under
                           -mno-fentry. linux-x64 only.
  -mrecord-mcount          Record every -pg call site in an __mcount_loc
                           section.
  -mnop-mcount             Put a NOP of the call's width in each -pg
                           call's place.
  -ffixed-REG              Keep register REG out of the allocator, so no
                           compiler-chosen value lives in it. Any
                           architectural spelling names it (x9 / w9,
                           q16 / v16 / d16 / s16; rax / eax / ax / al,
                           r8 / r8d / r8w / r8b, xmm5). The ABI still
                           passes arguments and results through it, and
                           an inline-asm operand, clobber or `register`
                           variable may still name it. The stack and
                           frame pointers, the AArch64 link register and
                           the code generator's own scratch registers
                           (x16, x17, x19; r10, r11) are refused.
  -mno-sse, -mgeneral-regs-only
                           Keep the code off the floating-point and SIMD
                           registers and drop the __SSE*__ macros. A
                           float or double copied from memory to memory
                           moves through a general register; one the
                           source computes is refused.
  -mno-outline-atomics     AArch64: accepted; every atomic operation is
                           emitted inline, never as a call to the
                           __aarch64_* helpers.
  -ffunction-sections, -fdata-sections
                           Put each function of an ELF object into a
                           section .text.<name>, and each object into
                           .data.<name>, .rodata.<name>, or .bss.<name>. A
                           link with --gc-sections drops those that
                           nothing refers to.
  -mstrict-align, -mno-strict-align
                           Keep every compiler-generated memory access
                           naturally aligned for its width, as memory
                           that faults on an unaligned access needs. With
                           --interp, report an access that is not aligned.
  -msimd128, -mno-simd128  WebAssembly: enable or disable 128-bit Wasm SIMD
                           (defines __wasm_simd128__ and enables vectorization).
  -mtail-call, -mno-tail-call
                           WebAssembly: emit return_call / return_call_indirect
                           for eligible tail calls (defines __wasm_tail_call__).
  -fwasm-exceptions, -fno-wasm-exceptions
                           WebAssembly: lower setjmp/longjmp via Wasm Exception
                           Handling (try_table/throw on __c_longjmp).
  -matomics, -mno-atomics  WebAssembly: emit 0xFE atomic ops, shared memory,
                           and $__tls_base / __wasm_init_tls.
  -m[no-]branches-within-32B-boundaries
                           x86-64: start every function at a multiple of
                           32 bytes and pad with NOPs before a jump or a
                           fused compare-and-jump that would cross or end
                           on a 32-byte boundary, which cores with the
                           update for Intel erratum SKX102 decode
                           without the uop cache; or pad nothing. Under
                           -O, unless given, the jumps inside loops and
                           in functions that call themselves. Their calls
                           and returns pad either way.
  -mindirect-branch=keep|thunk-extern|thunk-inline
                           x86-64: route each indirect call and jump
                           through __x86_indirect_thunk_<reg>, or
                           through the retpoline sequence at the site.
  -mfunction-return=keep|thunk-extern
                           x86-64: return through __x86_return_thunk.
  -mharden-sls=none|return|indirect-jmp|all
                           x86-64: put a trap after each `ret` and/or
                           indirect `jmp`; the kinds are comma-joined.
  -fcf-protection=none|branch
                           x86-64: open every function and every
                           indirect-branch target with endbr64. The
                           shadow stack (return, full) is refused.
  -mbranch-protection=none|bti|pac-ret[+leaf]|standard
                           AArch64, `+`-joined: BTI landing pads, and
                           pac-ret return-address signing, in leaf
                           functions too with +leaf; standard is
                           bti+pac-ret.
  -fzero-call-used-regs=used-gpr|skip
                           On Linux x86-64 and AArch64, clear used volatile
                           integer registers on return, except for results
                           and fixed registers. Includes possible clobbers
                           of calls and assembly. Default skip.
  -fsanitize=shadow-call-stack
                           Linux AArch64 objects for a runtime that sets
                           x18 to the next free shadow stack slot and
                           reserves it throughout. A function saving its
                           return address reloads it from that stack.
                           no_sanitize(\"shadow-call-stack\") opts out.
  -fstack-protector        Give a stack canary to every function holding
                           a character array of at least --param
                           ssp-buffer-size= bytes (default 8), or calling
                           alloca / declaring a variable-length array.
                           The canary sits between the locals and the
                           saved return address; a mismatch on return
                           calls __stack_chk_fail.
  -fstack-protector-strong Also protect a function holding an array of
                           any element type, an aggregate with an array
                           member, or an automatic object whose address
                           the body takes.
  -fstack-protector-all    Protect every function.
  -fno-stack-protector     Protect none (the default).
  --param ssp-buffer-size=N
                           Least character-array size, in bytes, that
                           -fstack-protector protects a function for.
  -mcpu=NAME[+mod...]      AArch64 CPU selection: a part name
                           (`cortex-a53`, `neoverse-n1`, `apple-m1`,
                           ...) or `native`, whose extensions predefine
                           the __ARM_FEATURE_* macros; `+EXT` enables an
                           extension and those it requires, `+noEXT`
                           disables it and those requiring it. An
                           extension whose intrinsics badc does not
                           implement in full (SVE, SME, BF16, ...) is
                           refused when a modifier enables it. The instructions stay badc's
                           baseline.
  -march=ARCH[+mod...]     AArch64: an architecture (`armv8-a` to
                           `armv9.6-a`, `armv8-r`) or `native`, with
                           -mcpu='s modifiers; it overrides -mcpu='s
                           extensions.
  -march=CPU               x86 CPU selection: a CPU name (haswell,
                           znver4, ...) or x86-64-v3/v4 predefines the
                           feature macros of the extensions below that
                           the CPU has; `native` reads the host's.
                           x86-64 code assumes x86-64-v3, so a CPU
                           without it is refused.
  -mEXT / -mno-EXT         An x86 extension and those it implies: sse3,
                           ssse3, sse4.1, sse4.2, popcnt, crc32, avx,
                           avx2, fma, f16c, aes, pclmul, sha, vaes,
                           vpclmulqdq, rdrnd, rdseed, bmi, bmi2, lzcnt,
                           adx, xsave, clflushopt, clwb, prfchw, sahf,
                           avx512f, avx512bw, avx512dq, avx512vl,
                           avx512cd, avx512vnni.
                           `-mno-` also drops the ones implying it, and
                           is refused for an x86-64-v3 extension the
                           code generator emits unless -mno-sse keeps
                           the code off the vector registers. Any other
                           extension is refused when enabled.
  -mtune=CPU               Accepted; badc has one scheduling model.
  -mstack-protector-guard=global|tls|sysreg
                           Where the guard value is read from. The
                           default follows the target: %fs:0x28 on
                           Linux/x86-64 (%gs:0x28 under
                           -mcmodel=kernel), the __stack_chk_guard
                           object elsewhere. `tls` is x86-64 only,
                           `sysreg` aarch64 only.
  -mstack-protector-guard-reg=R
                           Segment register (fs, gs) under =tls, by
                           default gs under -mcmodel=kernel and fs
                           otherwise, or the AArch64 system register
                           name under =sysreg.
  -mstack-protector-guard-offset=N
                           Byte offset of the guard within the thread
                           block (=tls) or above the system register's
                           value (=sysreg).
  -mstack-protector-guard-symbol=NAME
                           Read the guard from NAME instead of
                           __stack_chk_guard. On x86-64 a symbol named
                           without the form selects =tls, as a
                           register does. Not combinable with
                           -mstack-protector-guard-offset=.
  -ftrivial-auto-var-init=uninitialized|zero|pattern
                           Initialize every automatic object declared
                           without an initializer -- scalars,
                           aggregates, arrays and variable-length
                           arrays -- where its storage is established:
                           `zero` stores zeros, `pattern` stores the
                           byte 0xFE over it. `uninitialized` (the
                           default) leaves it as the frame held it.
                           __attribute__((uninitialized)) on an object
                           opts it out. A declaration a `goto` or
                           `switch` jumps past is not covered.
                           Diagnostics and the -O promotion of the
                           object are unchanged.
  -fzero-init-padding-bits=standard|unions|all
                           Which automatic initializers zero their
                           padding. Every value selects what badc
                           already emits: an aggregate initializer
                           zero-fills the whole object, padding
                           included, before storing the members, for
                           structs and unions alike.
  -fshort-wchar            Give wchar_t an unsigned 16-bit type instead
                           of the target's default, narrowing the
                           elements of L-prefixed string and character
                           literals and the __SIZEOF_WCHAR_T__ /
                           __WCHAR_TYPE__ predefines with it.
                           -fno-short-wchar restores the default, which
                           is already 16-bit on Windows.
  -fsigned-char            Make plain char signed, whatever the target
                           ABI selects. -fno-unsigned-char is a synonym.
  -funsigned-char          Make plain char unsigned, and predefine
                           __CHAR_UNSIGNED__ so <limits.h> CHAR_MIN /
                           CHAR_MAX follow. -fno-signed-char is a
                           synonym. Without either flag the target ABI
                           decides: unsigned on AArch64 ELF, signed
                           elsewhere.
  -fwrapv                  Signed integer arithmetic wraps at its type's
  -fno-strict-overflow     width. Without either flag, -O may assume that
                           a signed +, -, *, unary -, ++ or -- does not
                           overflow (C99 6.5p5).
  -fno-wrapv               Undo -fwrapv / -fno-strict-overflow; the last
  -fstrict-overflow        of the four given wins.
  -ffp-contract=<mode>     Where -O fuses a floating multiply with the add
                           or subtract using it into one rounding (C99
                           6.5p8): `on` (default) within one expression
                           while #pragma STDC FP_CONTRACT is on, `off`
                           nowhere, `fast` wherever the product has no
                           other use.
  -fvisibility=<vis>       The visibility of each external definition
                           no attribute or #pragma GCC visibility
                           states: default, hidden, protected or
                           internal. A hidden one stays out of a
                           shared library's exports.

VM-only knobs (require --interp):
  --track-pointers         Allocation tracking + use-after-free guard.
  --trace                  Print each executed SSA instruction to
                           stderr: function, block and instruction.

Under --interp and --jit, every argument after the input goes to the
program; `--` ends badc's arguments, and with no input before it the
first argument after it is the input.

Mutually exclusive: --interp / --jit / --shared /
--list-symbols / --dump-headers / --install all pick the output
mode; only one applies. --track-pointers and --trace require
--interp. -o has no effect under --interp / --list-symbols /
--dump-headers / --install."
    };
}

#[cfg(feature = "modula2")]
macro_rules! m2_usage {
    () => {
        "

Modula-2 options (the `modula2` feature):
  .mod / .MOD / .m2 / .mi  A Modula-2 program or implementation module.
  .def / .DEF / .md        A Modula-2 definition module, when the file starts
                           with DEFINITION MODULE or FOREIGN MODULE; another
                           `.def` is a module-definition file for the linker.
  -x modula2 | m2 | modula2-iso | modula2-pim | m2-pim
                           Take the inputs after it as Modula-2 sources.
                           A dialect suffix must agree with --m2-dialect.
  --m2-dialect=iso|pim     The dialect: ISO/IEC 10514-1 (the default) or PIM.
  --m2-dialect=gm2-iso|gm2-pim
                           Either dialect with the GNU Modula-2 extensions.
  -fextended-opaque        Resolve opaque types through their implementations.
  --m2-no-stdlib           Load no bundled library module.
  --m2-checks              The runtime checks (the default).
  --m2-no-checks           No index, range, NIL or division checks.
  -I <dir>                 Search <dir> for imported .def / .mod / .md / .mi."
    };
}

#[cfg(not(feature = "modula2"))]
macro_rules! m2_usage {
    () => {
        ""
    };
}

#[cfg(feature = "c3")]
macro_rules! c3_usage {
    () => {
        "

C3 options (the `c3` feature; `.c3` and `.c3i` inputs are C3 sources):
  -x c3 | c3i              Take the inputs after it as C3 sources.
  --c3-no-stdlib           Load no bundled C3 standard library module.
  --c3-stdlib=<dir>        Load the C3 standard library from <dir> instead
                           of the bundled modules.
  --c3-lib=<path>          Attach a `.c3l` library directory (with an
                           optional `manifest.json`).
  --c3-project=<path>      Build or run the C3 project a `project.json`
                           directory or manifest describes.
  --c3-target=<name>       The target entry of `project.json` to build.
  --c3-checks              Runtime bounds and assert checks (default).
  --c3-no-checks           Disable those checks. A failed `!!` still traps.
  --c3-test                Synthesize a `main` that runs every `@test`
                           function.
  --compiler-rt-module=<name>
                           The compiler runtime module, which c3c
                           restricts (thread locals, initializers)."
    };
}

#[cfg(not(feature = "c3"))]
macro_rules! c3_usage {
    () => {
        ""
    };
}

#[cfg(feature = "zig")]
macro_rules! zig_usage {
    () => {
        "

Zig options (the `zig` feature; `.zig` inputs are Zig sources):
  -x zig                   Take the inputs after it as Zig sources.
  --zig-no-stdlib          Load no bundled Zig `std` module.
  --zig-std=<dir>          Load Zig `std` from <dir> instead of the bundled
                           standard library.
  --zig-module=<name>=<path>
                           The module <name> rooted at <path>: the --zig-dep
                           options after it are its dependencies.
  --zig-dep=<name>=<path>  `@import(\"<name>\")` in the files of the last
                           --zig-module, or of the root module before any,
                           is the module rooted at <path>. A `.h` <path>
                           is a C header, translated as --zig-translate-c
                           does under the C options. `@embedFile(\"<name>\")`
                           takes the file at <path> as bytes.
  --zig-translate-c        Print each C source's declarations and macros as
                           a Zig module, as `zig translate-c` does; the C
                           options apply.
  --zig-test               Synthesize a `main` that runs every `test` block.
  --zig-test-filter=<pat>  Run only `test` blocks whose fully qualified name
                           (`<file>.test.<name>`) contains <pat>.
  --zig-test-runner=<path> The root module of a --zig-test build, which runs
                           the tests through `builtin.test_functions`; with
                           --zig-std, Zig's `compiler/test_runner.zig` is the
                           default.
  --zig-mode=<mode>        Build mode (`debug`, `release-safe`, `release-fast`,
                           `release-small`) exposed via `@import(\"builtin\")`;
                           a release mode implies -O unless an -O option
                           names the level."
    };
}

#[cfg(not(feature = "zig"))]
macro_rules! zig_usage {
    () => {
        ""
    };
}

#[cfg(feature = "fortran")]
macro_rules! fortran_usage {
    () => {
        "

Fortran options (the `fortran` feature):
  .f90 / .f95 / .f03 / .f08  Free-form Fortran source (.F90 / .F95 / .F03 / .F08
                             preprocess with the C preprocessor first).
  .f / .for / .f77 / .ftn    Fixed-form Fortran source (.F / .FOR / .F77 / .FTN
                             preprocess with the C preprocessor first).
  -x fortran | fortran-free | f90 | f95 | f03 | f08 | f77 | fortran-fixed
     fortran-cpp-input | f90-cpp-input | f95-cpp-input | f03-cpp-input
     f08-cpp-input | f77-cpp-input | fortran-fixed-cpp-input
                             Take the inputs after it as Fortran sources.
  -ffree-form, -ffixed-form  Override free-form or fixed-form source layout.
  -ffixed-line-length-none, -ffixed-line-length-<N>
                             Override the fixed-form right column margin (default 72).
  -fdefault-real-8           Promote default REAL to 8-byte double precision.
  -fdefault-double-8         Keep DOUBLE PRECISION at 8 bytes (no-op).
  -fdefault-integer-8        Promote default INTEGER to 8-byte integer.
  -fimplicit-none            Require explicit declarations in every program unit.
  -cpp, -nocpp               Enable or disable C preprocessing for Fortran inputs.
  -J <dir>                   Directory for emitted and searched `.mod` files."
    };
}

#[cfg(not(feature = "fortran"))]
macro_rules! fortran_usage {
    () => {
        ""
    };
}

#[cfg(feature = "hare")]
macro_rules! hare_usage {
    () => {
        "

Hare options (the `hare` feature):
  -x hare                  Take the inputs after it as Hare sources (.ha).
  --hare                   Run the Hare driver."
    };
}

#[cfg(not(feature = "hare"))]
macro_rules! hare_usage {
    () => {
        ""
    };
}

#[cfg(feature = "rust")]
macro_rules! rust_usage {
    () => {
        "

Rust options (the `rust` feature; `.rs` inputs are Rust sources):
  -x rust | rs             Take the inputs after it as Rust sources.
  --rust-checks            Runtime bounds and division checks (default).
  --rust-no-checks         No runtime bounds or division checks.
  --rust-[no-]debug-assertions
                           Set `debug_assertions` and check integer overflow
                           (default: unless -O).
  --rust-panic=<unwind|abort>
                           Whether a panic runs the destructors on its way to
                           `catch_unwind` (default) or ends the program.
  --rust-optimize-macros   Build procedural macros with -O. They take longer
                           to build, once, and less time to run.
  --rust-runs-macros-of <crate>
                           The program calls the functions of a procedural
                           macro crate (for the programs that badc builds).
  --rust-test              Synthesize a `main` that runs every `#[test]`
                           function.
  --cfg <flag|k=v>         Set a custom `#[cfg(...)]` / `cfg!(...)` predicate
                           for the crate itself, not for those of --extern.
  --edition <year>         The edition of the crate: 2015, 2018, 2021, or 2024
                           (default).
  --extern <name>=<file>   Another crate by its root file.
  --extern-crate-name <crate>:<name>
  --extern-edition <crate>:<year>
  --extern-cfg <crate>:<flag|k=v>
  --extern-env <crate>:<name>=<value>
                           The name of that crate for itself, its edition,
                           predicates, and variables.
  --extern-deps <crate>:<name>,..
                           The crates that it can name (default: all of them).
  --extern-dep <crate>:<name>=<other>
                           The crate that it calls <name>.
  --extern-link <crate>:[<kind>[:<modifiers>]=]<library>
                           A native library to link if the program uses the
                           crate. The kinds are static, dylib, and framework.
  --extern-search <crate>:<folder>
                           Where the libraries of that crate are, before the
                           folders of -L."
    };
}

#[cfg(not(feature = "rust"))]
macro_rules! rust_usage {
    () => {
        ""
    };
}

pub(crate) const USAGE: &str = concat!(
    base_usage!(),
    m2_usage!(),
    hare_usage!(),
    c3_usage!(),
    zig_usage!(),
    fortran_usage!(),
    rust_usage!()
);
