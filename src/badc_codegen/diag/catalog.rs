//! The catalog: one row per diagnostic, and the accessors generated
//! from it.
//!
//! Canonical names reuse gcc's and clang's spellings wherever the
//! diagnostic corresponds, so an existing `#pragma GCC diagnostic
//! ignored "-W..."` in real source applies. Aliases accept the other
//! compilers' identifiers as selectors: gcc and clang names where they
//! differ, and MSVC numbers spelled with their letter prefix (`C4101`,
//! `D9002`), which `#pragma warning(...)` spells bare. A spelling several
//! rows carry selects all of them, as a diagnostic group does. Only the
//! canonical name and the `B` code are ever printed.

use alloc::format;

use super::code::{Class, Code, Groups, Level, Status};

/// One catalog entry. The code and the name are the published
/// contract and never change; the default level and the groups may.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub code: Code,
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub default_level: Level,
    pub class: Class,
    pub groups: Groups,
    pub status: Status,
    pub description: &'static str,
}

macro_rules! catalog {
    ($(
        $code:literal, $name:literal, [$($alias:literal),*], $level:ident, $class:ident,
        [$($group:ident),*], $status:ident, $desc:literal;
    )*) => {
        static ROWS: &[Row] = &[$(Row {
            code: Code::new($code),
            name: $name,
            aliases: &[$($alias),*],
            default_level: Level::$level,
            class: Class::$class,
            groups: Groups::union_all(&[$(Groups::$group),*]),
            status: Status::$status,
            description: $desc,
        }),*];
    };
}

// A row is: code, canonical name, aliases, default level, class,
// groups, status, description. Groups say what a `-W` selector turns
// on, so only a controllable row carries them: a row that only a group
// turns on defaults to `Ignore`, which is what enabling the group
// raises.
catalog! {
    1001, "unknown-directive", [], Warning, Controllable,
        [DEFAULT], Retired,
        "a `#` line naming no directive badc implements; the line is dropped";
    1002, "#warnings", ["cpp"], Warning, Controllable,
        [DEFAULT], Live,
        "a `#warning` directive reached in an active conditional block";
    1003, "malformed-directive", [], Warning, Controllable,
        [DEFAULT], Live,
        "a macro-expanded `#line` operand that does not reparse";
    1004, "unknown-pragmas", ["C4068"], Warning, Controllable,
        [DEFAULT, ALL], Live,
        "a `#pragma`, or a Modula-2 `<* *>` pragma, badc does not implement; it is ignored";
    1005, "pragma-syntax", [], Warning, Controllable,
        [DEFAULT], Live,
        "a diagnostic pragma badc implements whose operand is malformed";
    1006, "pragma-pop-without-push", ["C4193", "C4602"], Warning, Controllable,
        [DEFAULT], Live,
        "a diagnostic-pragma pop or a `pop_macro` with no matching push";
    1007, "ignored-pragma-intrinsic", ["C4163"], Warning, Controllable,
        [DEFAULT], Live,
        "a `#pragma intrinsic` naming a function badc has no intrinsic for; the name stays an ordinary call";
    1008, "date-time", [], Ignore, Controllable,
        [], Live,
        "a use of `__DATE__` or `__TIME__`, whose expansion changes from one build to the next";
    1009, "undef", [], Ignore, Controllable,
        [], Live,
        "an identifier that names no macro evaluated in a `#if` or `#elif` expression, where it is 0";
    1010, "directive", [], Error, Hard,
        [], Live,
        "a directive name the preprocessor does not implement, a directive whose operand it cannot process, a directive preprocessed input does not take, or a conditional directive with no `#if` to match";
    1011, "invalid-pragma", [], Error, Hard,
        [], Live,
        "a pragma badc implements whose operand cannot be applied";
    1012, "invalid-token", [], Error, Hard,
        [], Live,
        "a character sequence that forms no token: a malformed constant, escape sequence or universal character name";
    1013, "error-directive", [], Error, Hard,
        [], Live,
        "a `#error` directive reached in an active conditional block";
    1014, "macro", [], Error, Hard,
        [], Live,
        "a macro definition or invocation C99 6.10.3 rejects: an argument count the definition does not take, `##` at either end of a replacement list";
    1015, "macro-redefined", ["C4005"], Warning, Controllable,
        [DEFAULT], Live,
        "a macro redefined with another kind, parameter list or replacement list (C99 6.10.3p2) outside a system header; the new definition replaces the old";
    1016, "expansion-to-defined", [], Ignore, Controllable,
        [EXTRA, PEDANTIC], Live,
        "a `defined` in an `#if` expression that a macro replacement produced (C99 6.10.1p4 leaves it undefined), outside a system header; its operand is taken as written";
    1017, "import-preprocessor-directive-pedantic", ["deprecated"], Warning, Controllable,
        [DEFAULT], Live,
        "an `#import` directive under `--gnu`, as gcc deprecates it, outside a system header; the file is included once";
    2001, "unused-variable", ["C4101", "unused"], Ignore, Controllable,
        [ALL], Live,
        "a variable declared and never used";
    2002, "unused-parameter", ["C4100"], Ignore, Controllable,
        [EXTRA], Live,
        "a parameter never used in the function body";
    2003, "unused-but-set-variable", ["C4189", "unused"], Ignore, Controllable,
        [ALL], Live,
        "a variable that is only ever assigned to";
    2004, "unused-function", ["C4505", "unused"], Ignore, Controllable,
        [ALL], Live,
        "a function with internal linkage that is defined and never referenced";
    2005, "implicit-function-declaration", ["C4013"], Ignore, Controllable,
        [ALL], Live,
        "a call to an undeclared function, which an edition before C99 declares as `extern int f();` (C90 6.3.2.2)";
    2006, "undefined-function", [], Warning, Controllable,
        [DEFAULT], Live,
        "an initializer names a `static` function this unit declares and never defines";
    2007, "redeclaration-mismatch", [], Warning, Controllable,
        [DEFAULT], Live,
        "a function redeclaration incompatible under C99 that GNU C accepts: an implicit `int` body for a `void` declaration, an old-style definition matching its prototype only before promotion";
    2008, "attributes", ["ignored-attributes"], Warning, Controllable,
        [DEFAULT], Live,
        "an attribute the declaration or statement cannot carry, so it is ignored";
    2009, "ignored-asm-label", [], Warning, Controllable,
        [DEFAULT], Live,
        "an assembler name on a declaration that has no symbol to rename";
    2010, "shadowed-binding", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `#pragma binding` or Modula-2 enumerator hidden by an earlier binding of the same name";
    2011, "implicit-int", ["C4431"], Error, Controllable,
        [DEFAULT], Live,
        "a declaration or type name with no type specifier, whose type defaults to `int`";
    2012, "inline-asm", ["deprecated"], Warning, Controllable,
        [DEFAULT], Live,
        "an `asm` statement that lists the stack pointer as clobbered or writes it through an output, where GNU C requires it to hold its value";
    2013, "visibility", [], Warning, Controllable,
        [DEFAULT], Live,
        "a tag declared in a parameter list, whose scope ends with the declaration or definition";
    2014, "strict-prototypes", [], Ignore, Controllable,
        [], Live,
        "a function declarator whose empty or identifier list declares no prototype, outside a cast and a definition an earlier prototype covers";
    2015, "missing-prototypes", [], Ignore, Controllable,
        [], Live,
        "an external function definition, neither `inline` nor `main`, that no file-scope declaration with a prototype precedes";
    2016, "missing-declarations", [], Ignore, Controllable,
        [], Live,
        "an external function definition, neither `inline` nor `main`, that no file-scope declaration precedes";
    2017, "implicit-fallthrough=5", [], Ignore, Controllable,
        [], Live,
        "a statement completing normally into the `case` or `default` label after it, which no `fallthrough` attribute statement annotates";
    2018, "vla-larger-than", ["vla-larger-than="], Ignore, Controllable,
        [], Live,
        "under optimization, a variable-length array whose size the size expression does not bound by the `-Wvla-larger-than=` byte count";
    2019, "main", [], Warning, Controllable,
        [DEFAULT], Live,
        "a hosted unit's file-scope declaration of `main` with `static`, which makes it no program entry point";
    2020, "syntax", [], Error, Hard,
        [], Live,
        "a token the grammar does not admit at its position; the parser has no resynchronization point";
    2021, "invalid-declaration", [], Error, Hard,
        [], Live,
        "a declaration a C99 constraint rejects: a redefinition, conflicting types, an incomplete object, a bit-field width or an alignment out of range";
    2022, "undeclared-identifier", [], Error, Hard,
        [], Live,
        "a name no declaration in scope introduces";
    2023, "static-assert", [], Error, Hard,
        [], Live,
        "a static assertion whose controlling expression is zero";
    2024, "incomplete-element-type", [], Error, Hard,
        [], Live,
        "an array whose element type is incomplete: an array of unknown size, `void`, or a tag declared without its body";
    2025, "c23-extensions", [], Warning, Controllable,
        [DEFAULT], Live,
        "a C23 construct in an earlier dialect, including an unnamed parameter in a function definition";
    2026, "unused-but-set-parameter", [], Ignore, Controllable,
        [EXTRA], Live,
        "a parameter assigned in the function body but never otherwise used";
    2027, "uninitialized", [], Ignore, Controllable,
        [ALL], Live,
        "an automatic scalar read before any store reaches the use";
    2028, "maybe-uninitialized", [], Ignore, Controllable,
        [ALL], Live,
        "an automatic scalar read after a branch that initializes it on only some paths";
    3001, "int-conversion", [], Error, Controllable,
        [DEFAULT], Live,
        "an integer and a pointer exchanged with no cast";
    3002, "incompatible-struct-types", [], Warning, Controllable,
        [DEFAULT], Live,
        "an aggregate or enumerated type used where a different one is expected";
    3003, "return-type", ["C4715"], Ignore, Controllable,
        [ALL], Live,
        "control reaches the end of a value-returning function";
    3004, "too-few-arguments", [], Warning, Controllable,
        [DEFAULT], Live,
        "a call passing fewer arguments than an old-style definition declares";
    3005, "too-many-arguments", [], Warning, Controllable,
        [DEFAULT], Live,
        "a call passing more arguments than an old-style definition declares";
    3006, "long-double-abi", ["psabi"], Warning, Controllable,
        [DEFAULT], Retired,
        "a `long double` argument passed in a format this target's ABI does not use";
    3007, "dead-store", [], Ignore, Controllable,
        [], Live,
        "a value assigned to a local and replaced before any read";
    3008, "switch-outside-range", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `case` label whose value lies outside the range of the controlling expression's type before promotion";
    3009, "empty-case-range", [], Warning, Controllable,
        [DEFAULT], Live,
        "a GNU case range `lo ... hi` whose low bound exceeds its high bound in the promoted type of the controlling expression; the label is dropped";
    3010, "constant-conversion", ["overflow"], Warning, Controllable,
        [DEFAULT], Live,
        "an integer constant converted implicitly to an integer type or a bit-field whose width holds the value at neither signedness";
    3011, "incompatible-pointer-types-discards-qualifiers", ["incompatible-pointer-types"], Warning, Controllable,
        [DEFAULT], Live,
        "a pointer assigned, initialized, passed or returned as a pointer to a type that differs from the one it points to only in the qualifiers of a type further down: `T **` as `const T **`";
    3012, "switch-bool", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `switch` on a boolean value with a case label outside 0 and 1, or with a `default` beside labels covering both";
    3013, "excess-initializers", [], Warning, Controllable,
        [DEFAULT], Live,
        "an initializer element with no object to initialize -- past an array's, a row's, a structure's or a braced scalar's end, a union's second, one after a braced string -- or a string literal longer than the array, member or row it initializes, a terminator aside; the surplus is dropped unevaluated";
    3015, "cast-function-type", [], Ignore, Controllable,
        [EXTRA], Live,
        "a cast between pointers to function types whose returns or common leading parameters differ other than as pointers or as integers of one precision";
    3016, "designated-init", [], Warning, Controllable,
        [DEFAULT], Live,
        "an initializer element with no designator for a member of a struct declared `designated_init`";
    3017, "enum-conversion", [], Ignore, Controllable,
        [EXTRA], Live,
        "a value of one enumerated type, or a constant of one, assigned, initialized, passed or returned as another enumerated type";
    3014, "builtin-argument-range", [], Warning, Controllable,
        [DEFAULT], Live,
        "an integer constant operand of a builtin outside the values the builtin takes; 0 is used in its place";
    3020, "invalid-operands", [], Error, Hard,
        [], Live,
        "an operator applied to operands its constraints reject, or a non-lvalue where an lvalue is required";
    3021, "constant-expression", [], Error, Hard,
        [], Live,
        "an expression that must be constant and is not, or one the compiler cannot evaluate at translation time";
    3022, "invalid-initializer", [], Error, Hard,
        [], Live,
        "an initializer C99 6.7.8 rejects: a mismatched brace form, a designator naming nothing, an index out of range";
    3023, "invalid-arguments", [], Error, Hard,
        [], Live,
        "a call with arguments its callee does not take: a count other than a prototype's, or a builtin's or intrinsic's operand it rejects";
    3024, "invalid-statement", [], Error, Hard,
        [], Live,
        "a statement outside the construct it needs: `break` outside a loop, `case` outside a switch, a `goto` to no label, a jump into a statement expression or into the scope of a variably modified or cleanup object";
    3025, "incompatible-types", [], Error, Hard,
        [], Live,
        "a value of a type no implicit conversion takes to the type required: an aggregate assigned, passed or returned as another";
    3026, "return-mismatch", ["C4098"], Error, Controllable,
        [DEFAULT], Live,
        "a `return` with a value in a function returning `void`, or with none in a function returning a value";
    3027, "void-value", [], Error, Hard,
        [], Live,
        "the value of a `void` expression used: as an operand, an argument, an initializer, an assigned or returned value, or a controlling expression";
    3028, "controlling-expression", [], Error, Hard,
        [], Live,
        "a controlling expression of a type its statement does not take: a non-scalar `if`, `while`, `do` or `for` condition, a non-integer `switch` expression";
    3029, "incompatible-pointer-types", ["incompatible-function-pointer-types"], Error, Controllable,
        [DEFAULT], Live,
        "a pointer assigned, initialized, passed or returned as a pointer to a type incompatible with the type it points to, neither side a pointer to `void`";
    3030, "pointer-difference", [], Error, Hard,
        [], Live,
        "a subtraction of two pointers that do not point to qualified or unqualified versions of compatible types";
    3031, "discarded-qualifiers", ["incompatible-pointer-types-discards-qualifiers"], Warning, Controllable,
        [DEFAULT], Live,
        "a pointer assigned, initialized, passed or returned as a pointer to a type missing a `const`, `volatile`, or `restrict` qualifier of the original pointed-to type";
    3032, "pointer-sign", [], Warning, Controllable,
        [DEFAULT], Live,
        "a pointer assigned, initialized, passed or returned as a pointer to an integer type that differs from the one it points to only in signedness";
    3033, "modifiable-lvalue", [], Error, Hard,
        [], Live,
        "an assignment, compound assignment, `++` or `--` whose operand is const-qualified, or is a structure or union with a const member";
    3034, "varargs", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `va_start` whose second operand is not the last named parameter, or is one declared `register` or of a type the default argument promotions change; a `va_arg` of such a type (C99 7.15.1)";
    3035, "match-not-exhaustive", [], Warning, Controllable,
        [DEFAULT], Live,
        "a Hare `match` with no default case whose cases leave a type of the matching expression unselected (Hare specification 6.7.46.8); such a value reaches the case-not-matched abort";
    3036, "undeclared-feature", ["deprecated"], Warning, Controllable,
        [DEFAULT], Live,
        "a C3 `$feat` or `@feat` naming a feature that no `$featdef` declares, no `-D` sets, and the compiler does not define, which C3 deprecates";
    3037, "unknown-feature", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `-D` naming a C3 feature that no `$featdef` declares and the compiler does not define, in a build with no source the C preprocessor runs over";
    3038, "deprecated-declarations", ["C4996"], Warning, Controllable,
        [DEFAULT], Live,
        "a use of a function, object, structure member, enumerator, typedef, or tag declared with the `deprecated` attribute";
    3039, "unavailable-declarations", [], Error, Hard,
        [], Live,
        "a use of a function, object, enumerator, typedef, or tag that the `unavailable` attribute, or `availability` for the target's platform at its deployment target, makes unavailable";
    3040, "range-exception", [], Warning, Controllable,
        [DEFAULT], Live,
        "a Modula-2 assignment, RETURN, or constructor element whose constant lies outside the destination subrange, which raises a range exception when it runs";
    3041, "pointer-to-int-cast", ["void-pointer-to-int-cast"], Warning, Controllable,
        [DEFAULT], Live,
        "an explicit cast from a pointer to a non-boolean integer of a different size";
    3042, "int-to-pointer-cast", ["int-to-void-pointer-cast"], Warning, Controllable,
        [DEFAULT], Live,
        "an explicit cast from a nonconstant integer to a pointer of a different size";
    4001, "unsupported", [], Error, Hard,
        [], Live,
        "a well-formed construct badc does not implement";
    4002, "limit", [], Error, Hard,
        [], Live,
        "a translation limit badc imposes: nesting depth, include depth, alignment";
    4003, "inline", ["C4710"], Ignore, Controllable,
        [], Live,
        "a function the source declared `inline` that the optimizer left out of line";
    4004, "always-inline", ["C4714"], Warning, Controllable,
        [DEFAULT], Live,
        "a function marked `always_inline` or `__forceinline` that the optimizer left out of line";
    4005, "frame-larger-than", ["frame-larger-than="], Warning, Controllable,
        [DEFAULT], Live,
        "a function whose stack frame exceeds the `-Wframe-larger-than=` bound; saved registers and the frame record count, `alloca` and variable-length arrays do not";
    4006, "general-regs-only", [], Error, Hard,
        [], Live,
        "a floating-point value, or an aggregate a call passes in a floating-point register, in a function compiled under `-mno-sse` or `-mgeneral-regs-only`, which withhold the floating-point and SIMD registers it needs";
    4007, "attribute-error", [], Error, Hard,
        [], Live,
        "a call left in the emitted code to a function declared with `__attribute__((error(\"message\")))`, which the diagnostic quotes";
    4008, "attribute-warning", [], Warning, Controllable,
        [DEFAULT], Live,
        "a call left in the emitted code to a function declared with `__attribute__((warning(\"message\")))`, which the diagnostic quotes";
    4009, "stack-protector", [], Ignore, Controllable,
        [], Live,
        "under `-fstack-protector*`, a function `-fstack-protector` leaves unprotected because its character arrays are all shorter than `--param ssp-buffer-size=`, or a variable-length array or `alloca` buffer, which lies below the other locals, so the canary catches an overflow of it only past them";
    5001, "asm-syntax", [], Error, Hard,
        [], Live,
        "an `asm` statement whose operand list, constraints or template does not parse";
    5002, "assembler", [], Error, Hard,
        [], Live,
        "an instruction or directive the assembler cannot parse or encode for the target";
    5003, "asm-operand-size", [], Warning, Controllable,
        [DEFAULT], Live,
        "an x86 instruction whose memory operand neither a suffix nor a register operand sizes, encoded at its default width, which the diagnostic names";
    5004, "asm-warning", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `.warning` directive the assembler reaches, whose text the diagnostic quotes";
    6001, "orphan-section", [], Warning, Controllable,
        [DEFAULT], Live,
        "an input section no script rule names, placed by the linker's own rule";
    6002, "missing-entry", [], Warning, Controllable,
        [DEFAULT], Live,
        "no input defines the entry symbol, so the image enters at the first text address";
    6003, "merged-section-access", [], Warning, Controllable,
        [DEFAULT], Live,
        "a relocation reaches past the end of the merged section it names";
    6004, "execstack", [], Warning, Controllable,
        [DEFAULT], Live,
        "the image's stack is executable because an input's `.note.GNU-stack` asks for it, or because `-z execstack` does under `--warn-execstack`";
    6005, "rwx-segment", [], Warning, Controllable,
        [DEFAULT], Live,
        "a segment the image loads is readable, writable and executable, or its thread-local segment executable";
    6006, "local-import", [], Warning, Controllable,
        [DEFAULT], Live,
        "a reference to the import-address slot `__imp_X` of a symbol `X` the link defines, or to an export `X` a `#pragma binding` names under another name, which resolves to the definition";
    6007, "text-relocation", [], Warning, Controllable,
        [DEFAULT], Live,
        "a dynamic relocation writes into a read-only segment, which the loader makes writable to apply it (`DT_TEXTREL`)";
    6008, "undefined-lookup", [], Warning, Controllable,
        [DEFAULT], Live,
        "a reference no input defines, which a Mach-O image looks up in the flat namespace at load time under `-undefined warning`";
    6009, "unused-delay-load", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `--delayload` DLL from which the link imports nothing";
    6010, "undefined-symbol", [], Error, Hard,
        [], Live,
        "a reference no input object, archive or shared library defines";
    6011, "duplicate-symbol", [], Error, Hard,
        [], Live,
        "more than one input defines the same symbol";
    6012, "relocation", [], Error, Hard,
        [], Live,
        "a relocation the linker cannot apply, or a value its field cannot hold";
    6013, "linker-script", [], Error, Hard,
        [], Live,
        "a linker script badc cannot parse, or a construct it does not implement";
    6014, "malformed-input", [], Error, Hard,
        [], Live,
        "an input object, archive or shared library the reader cannot make sense of";
    6015, "object-format", [], Error, Hard,
        [], Live,
        "a construct the selected object format cannot express";
    6016, "link", [], Error, Hard,
        [], Live,
        "a link-time failure with no more specific row";
    6017, "signature-mismatch", [], Warning, Controllable,
        [DEFAULT], Live,
        "a WebAssembly object calls a function with another signature than its definition has, and the call traps";
    7001, "unknown-argument", ["D9002"], Error, Hard,
        [], Live,
        "command-line option or operand the driver does not implement";
    7002, "unknown-warning-option", ["pragmas"], Warning, Controllable,
        [DEFAULT], Live,
        "a diagnostic pragma names a selector that is neither in the catalog nor a gcc or clang warning";
    7003, "unused-command-line-argument", [], Ignore, Controllable,
        [ALL, EXTRA], Live,
        "an accepted option that selects nothing in the mode the command line picked";
    7004, "no-input-files", [], Error, Hard,
        [], Live,
        "the command line names nothing to compile, assemble or link";
    7005, "input-unreadable", [], Error, Hard,
        [], Live,
        "an input file the driver cannot read";
    7006, "output-unwritable", [], Error, Hard,
        [], Live,
        "the driver cannot write the file it was asked to produce";
    7007, "unsupported-option", [], Error, Controllable,
        [DEFAULT], Live,
        "an option badc parses but declines in the mode the command line picked";
    7008, "link-pragma-ignored", [], Warning, Controllable,
        [DEFAULT], Live,
        "a link request from a source pragma that an object file does not carry";
    7009, "cross-target-output", [], Warning, Note,
        [], Live,
        "the image is for another host and will not run where it was built";
    7010, "freestanding-import", [], Warning, Controllable,
        [DEFAULT], Live,
        "a freestanding image binds a shared-library symbol, so it runs through the dynamic loader";
    7011, "dwarf-output", [], Warning, Controllable,
        [DEFAULT], Live,
        "a `-gdwarf` option asks for a DWARF version or format the emitter does not produce";
    7012, "unimplemented-warning-option", [], Warning, Controllable,
        [DEFAULT], Live,
        "a diagnostic pragma or a `-W` option turns on a gcc or clang warning that badc does not implement, so it has no effect";
    7013, "ignored-optimization-argument", [], Warning, Controllable,
        [DEFAULT], Live,
        "a gcc optimization option badc accepts and does not follow";

    9001, "internal-error", [], Error, Hard,
        [], Live,
        "an invariant inside badc did not hold";
}

/// The rows a site names. `catalog!` cannot build an identifier from a
/// row's name, so the constants are written out; `constants_match_their_rows`
/// checks each against the row it names.
impl Code {
    pub const ORPHAN_SECTION: Code = Code::new(6001);
    pub const MISSING_ENTRY: Code = Code::new(6002);
    pub const MERGED_SECTION_ACCESS: Code = Code::new(6003);
    pub const EXEC_STACK: Code = Code::new(6004);
    pub const RWX_SEGMENT: Code = Code::new(6005);
    pub const LOCAL_IMPORT: Code = Code::new(6006);
    pub const TEXT_RELOCATION: Code = Code::new(6007);
    pub const UNDEFINED_LOOKUP: Code = Code::new(6008);
    pub const UNUSED_DELAY_LOAD: Code = Code::new(6009);
    pub const UNDEFINED_SYMBOL: Code = Code::new(6010);
    pub const DUPLICATE_SYMBOL: Code = Code::new(6011);
    pub const RELOCATION: Code = Code::new(6012);
    pub const LINKER_SCRIPT: Code = Code::new(6013);
    pub const MALFORMED_INPUT: Code = Code::new(6014);
    pub const OBJECT_FORMAT: Code = Code::new(6015);
    pub const LINK: Code = Code::new(6016);
    pub const SIGNATURE_MISMATCH: Code = Code::new(6017);
    pub const INTERNAL: Code = Code::new(9001);
}

/// Every row, in catalog order.
pub fn rows() -> impl Iterator<Item = &'static Row> {
    ROWS.iter()
}

/// The accessors the catalog generates. `Code` is constructible only
/// from a row, so every lookup here resolves; the fallbacks keep the
/// accessors total without a panic path.
impl Code {
    pub fn row(self) -> Option<&'static Row> {
        ROWS.iter().find(|r| r.code == self)
    }

    pub fn name(self) -> &'static str {
        self.row().map_or("", |r| r.name)
    }

    pub fn default_level(self) -> Level {
        self.row().map_or(Level::Error, |r| r.default_level)
    }

    pub fn class(self) -> Class {
        self.row().map_or(Class::Hard, |r| r.class)
    }

    pub fn groups(self) -> Groups {
        self.row().map_or(Groups::NONE, |r| r.groups)
    }

    pub fn status(self) -> Status {
        self.row().map_or(Status::Live, |r| r.status)
    }

    pub fn description(self) -> &'static str {
        self.row().map_or("", |r| r.description)
    }

    pub fn is_retired(self) -> bool {
        self.status() == Status::Retired
    }

    /// The spelling `sel` as the catalog holds it, when more than one row
    /// answers to it by name or alias.
    pub fn shared_spelling(sel: &str) -> Option<&'static str> {
        let mut carriers = ROWS.iter().filter_map(|r| {
            (r.name == sel)
                .then_some(r.name)
                .or_else(|| r.aliases.iter().copied().find(|a| *a == sel))
        });
        let first = carriers.next()?;
        carriers.next().map(|_| first)
    }

    /// Resolve a selector: the canonical name, an alias, or the `B`
    /// code as printed. The `-W` / `-Wno-` prefix and the `error=`
    /// head belong to the option grammar and the caller strips them.
    pub fn from_selector(sel: &str) -> Option<Code> {
        if let Some(digits) = sel.strip_prefix('B')
            && digits.len() == 4
            && let Ok(value) = digits.parse::<u16>()
        {
            return Code::new(value).row().map(|r| r.code);
        }
        ROWS.iter()
            .find(|r| r.name == sel)
            .or_else(|| ROWS.iter().find(|r| r.aliases.contains(&sel)))
            .map(|r| r.code)
    }

    /// The row a leveled gcc option implements, named by the option's own
    /// name `base` or any of its levels `base=N`, for a row spelled
    /// `base=M`. The levels are one option, so ignoring any of them
    /// ignores the row.
    pub fn leveled_row(name: &str) -> Option<Code> {
        let base = name.split_once('=').map_or(name, |(b, _)| b);
        ROWS.iter()
            .find(|r| r.name.split_once('=').is_some_and(|(b, _)| b == base))
            .map(|r| r.code)
    }

    /// Resolve a bare MSVC warning number, which is how
    /// `#pragma warning(...)` spells one. The row lists it with the
    /// `C` prefix badc's own selector grammar takes.
    pub fn from_msvc_number(number: u32) -> Option<Code> {
        Code::from_selector(&format!("C{number}"))
    }
}

/// The codes report sites name. A test checks each against its row, so
/// a site never looks a name up at run time.
impl Code {
    pub const UNUSED_VARIABLE: Code = Code::new(2001);
    pub const UNUSED_PARAMETER: Code = Code::new(2002);
    pub const UNUSED_BUT_SET_PARAMETER: Code = Code::new(2026);
    pub const UNINITIALIZED: Code = Code::new(2027);
    pub const MAYBE_UNINITIALIZED: Code = Code::new(2028);
    pub const UNUSED_BUT_SET_VARIABLE: Code = Code::new(2003);
    pub const UNUSED_FUNCTION: Code = Code::new(2004);
    pub const IMPLICIT_FUNCTION_DECLARATION: Code = Code::new(2005);
    pub const UNDEFINED_FUNCTION: Code = Code::new(2006);
    pub const REDECLARATION_MISMATCH: Code = Code::new(2007);
    pub const ATTRIBUTES: Code = Code::new(2008);
    pub const IGNORED_ASM_LABEL: Code = Code::new(2009);
    pub const SHADOWED_BINDING: Code = Code::new(2010);
    pub const IMPLICIT_INT: Code = Code::new(2011);
    pub const INLINE_ASM: Code = Code::new(2012);
    pub const VISIBILITY: Code = Code::new(2013);
    pub const STRICT_PROTOTYPES: Code = Code::new(2014);
    pub const MISSING_PROTOTYPES: Code = Code::new(2015);
    pub const MISSING_DECLARATIONS: Code = Code::new(2016);
    pub const IMPLICIT_FALLTHROUGH: Code = Code::new(2017);
    pub const VLA_LARGER_THAN: Code = Code::new(2018);
    pub const MAIN: Code = Code::new(2019);
    pub const C23_EXTENSIONS: Code = Code::new(2025);
    pub const INT_CONVERSION: Code = Code::new(3001);
    pub const INCOMPATIBLE_STRUCT_TYPES: Code = Code::new(3002);
    pub const RETURN_TYPE: Code = Code::new(3003);
    pub const TOO_FEW_ARGUMENTS: Code = Code::new(3004);
    pub const TOO_MANY_ARGUMENTS: Code = Code::new(3005);
    pub const LONG_DOUBLE_ABI: Code = Code::new(3006);
    pub const DEAD_STORE: Code = Code::new(3007);
    pub const SWITCH_OUTSIDE_RANGE: Code = Code::new(3008);
    pub const EMPTY_CASE_RANGE: Code = Code::new(3009);
    pub const CONSTANT_CONVERSION: Code = Code::new(3010);
    pub const NESTED_QUALIFIERS: Code = Code::new(3011);
    pub const SWITCH_BOOL: Code = Code::new(3012);
    pub const EXCESS_INITIALIZERS: Code = Code::new(3013);
    pub const CAST_FUNCTION_TYPE: Code = Code::new(3015);
    pub const DESIGNATED_INIT: Code = Code::new(3016);
    pub const ENUM_CONVERSION: Code = Code::new(3017);
    pub const BUILTIN_ARGUMENT_RANGE: Code = Code::new(3014);
    pub const LINK_PRAGMA_IGNORED: Code = Code::new(7008);
    pub const CROSS_TARGET_OUTPUT: Code = Code::new(7009);
    pub const FREESTANDING_IMPORT: Code = Code::new(7010);
    pub const DWARF_OUTPUT: Code = Code::new(7011);
    pub const UNIMPLEMENTED_WARNING_OPTION: Code = Code::new(7012);
    pub const IGNORED_OPTIMIZATION_ARGUMENT: Code = Code::new(7013);
    pub const UNSUPPORTED_OPTION: Code = Code::new(7007);
    pub const UNUSED_COMMAND_LINE_ARGUMENT: Code = Code::new(7003);

    pub const DIRECTIVE: Code = Code::new(1010);
    pub const INVALID_PRAGMA: Code = Code::new(1011);
    pub const INVALID_TOKEN: Code = Code::new(1012);
    pub const ERROR_DIRECTIVE: Code = Code::new(1013);
    pub const MACRO: Code = Code::new(1014);
    pub const SYNTAX: Code = Code::new(2020);
    pub const INVALID_DECLARATION: Code = Code::new(2021);
    pub const UNDECLARED_IDENTIFIER: Code = Code::new(2022);
    pub const STATIC_ASSERT: Code = Code::new(2023);
    pub const INCOMPLETE_ELEMENT_TYPE: Code = Code::new(2024);
    pub const INVALID_OPERANDS: Code = Code::new(3020);
    pub const CONSTANT_EXPRESSION: Code = Code::new(3021);
    pub const INVALID_INITIALIZER: Code = Code::new(3022);
    pub const INVALID_ARGUMENTS: Code = Code::new(3023);
    pub const INVALID_STATEMENT: Code = Code::new(3024);
    pub const INCOMPATIBLE_TYPES: Code = Code::new(3025);
    pub const RETURN_MISMATCH: Code = Code::new(3026);
    pub const VOID_VALUE: Code = Code::new(3027);
    pub const CONTROLLING_EXPRESSION: Code = Code::new(3028);
    pub const INCOMPATIBLE_POINTER_TYPES: Code = Code::new(3029);
    pub const POINTER_DIFFERENCE: Code = Code::new(3030);
    pub const DISCARDED_QUALIFIERS: Code = Code::new(3031);
    pub const POINTER_SIGN: Code = Code::new(3032);
    pub const MODIFIABLE_LVALUE: Code = Code::new(3033);
    pub const VARARGS: Code = Code::new(3034);
    pub const MATCH_NOT_EXHAUSTIVE: Code = Code::new(3035);
    pub const UNDECLARED_FEATURE: Code = Code::new(3036);
    pub const UNKNOWN_FEATURE: Code = Code::new(3037);
    pub const DEPRECATED_DECLARATIONS: Code = Code::new(3038);
    pub const UNAVAILABLE_DECLARATIONS: Code = Code::new(3039);
    pub const RANGE_EXCEPTION: Code = Code::new(3040);
    pub const POINTER_TO_INT_CAST: Code = Code::new(3041);
    pub const INT_TO_POINTER_CAST: Code = Code::new(3042);
    pub const UNSUPPORTED: Code = Code::new(4001);
    pub const LIMIT: Code = Code::new(4002);
    pub const INLINE: Code = Code::new(4003);
    pub const ALWAYS_INLINE: Code = Code::new(4004);
    pub const FRAME_LARGER_THAN: Code = Code::new(4005);
    pub const GENERAL_REGS_ONLY: Code = Code::new(4006);
    pub const ATTRIBUTE_ERROR: Code = Code::new(4007);
    pub const ATTRIBUTE_WARNING: Code = Code::new(4008);
    pub const STACK_PROTECTOR: Code = Code::new(4009);
    pub const ASM_SYNTAX: Code = Code::new(5001);
    pub const ASSEMBLER: Code = Code::new(5002);
    pub const ASM_OPERAND_SIZE: Code = Code::new(5003);
    pub const ASM_WARNING: Code = Code::new(5004);
}
