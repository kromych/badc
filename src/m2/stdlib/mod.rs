mod base_libs;
mod chan_io;
mod coro;
mod extra;
mod iso_std;
mod math;
mod real_io;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::{CompilationUnit, DeclKind, Import, Selector, StmtKind, UnitKind};
use super::diag::ParseError;
use super::parser::{ParseOptions, parse_with_options};
use super::token::Dialect;

/// The unit number of the bundled library's sources.
pub const STDLIB_UNIT: u32 = u32::MAX;

pub const STDLIB_MODULE_NAMES: &[&str] = &[
    "Storage",
    "InOut",
    "IOConsts",
    "SIOResult",
    "STextIO",
    "SWholeIO",
    "Strings",
    "EXCEPTIONS",
    "M2EXCEPTION",
    "LongMath",
    "RealMath",
    "MathLib0",
    "SMathLib0",
    "Builtins",
    "cbuiltin",
    "libm",
    "SLongIO",
    "SRealIO",
    "RealInOut",
    "ChanConsts",
    "IOChan",
    "IOLink",
    "StdChans",
    "TermFile",
    "StreamFile",
    "TextIO",
    "WholeIO",
    "RawIO",
    "ProgramArgs",
    "IOResult",
    "ConvTypes",
    "WholeStr",
    "RealStr",
    "LongStr",
    "ComplexMath",
    "LongComplexMath",
    "ASCII",
    "COROUTINES",
    "SysClock",
    "TERMINATION",
    "CharClass",
    "Terminal",
    "Processes",
    "LongIO",
    "RealIO",
    "SeqFile",
    "RndFile",
    "WholeConv",
    "RealConv",
    "LongConv",
    "SRawIO",
    "ComplexIO",
    "LongComplexIO",
    "SComplexIO",
    "SLongComplexIO",
    "StdIO",
    "M2RTS",
    "StrLib",
    "StrIO",
    "NumberIO",
    "FpuIO",
    "FIO",
    "libc",
];

struct StdModule {
    name: &'static str,
    def: &'static str,
    imp: &'static str,
}

macro_rules! std_mod {
    ($name:expr, $def:expr, $imp:expr) => {
        StdModule {
            name: $name,
            def: $def,
            imp: $imp,
        }
    };
}

const STD_MODULES: &[StdModule] = &[
    std_mod!("Storage", STORAGE_DEF, STORAGE_IMP),
    std_mod!("IOConsts", IOCONSTS_DEF, IOCONSTS_IMP),
    std_mod!("__M2StdIO", M2STDIO_DEF, M2STDIO_IMP),
    std_mod!("SIOResult", SIORESULT_DEF, SIORESULT_IMP),
    std_mod!("STextIO", STEXTIO_DEF, STEXTIO_IMP),
    std_mod!("SWholeIO", SWHOLEIO_DEF, SWHOLEIO_IMP),
    std_mod!("InOut", INOUT_DEF, INOUT_IMP),
    std_mod!("Strings", STRINGS_DEF, STRINGS_IMP),
    std_mod!("EXCEPTIONS", EXCEPTIONS_DEF, EXCEPTIONS_IMP),
    std_mod!("M2EXCEPTION", M2EXCEPTION_DEF, M2EXCEPTION_IMP),
    std_mod!("LongMath", math::LONGMATH_DEF, math::LONGMATH_IMP),
    std_mod!("RealMath", math::REALMATH_DEF, math::REALMATH_IMP),
    std_mod!("MathLib0", math::MATHLIB0_DEF, math::MATHLIB0_IMP),
    std_mod!("SMathLib0", math::SMATHLIB0_DEF, math::SMATHLIB0_IMP),
    std_mod!(
        "__M2RealConv",
        real_io::M2REALCONV_DEF,
        real_io::M2REALCONV_IMP
    ),
    std_mod!("SLongIO", real_io::SLONGIO_DEF, real_io::SLONGIO_IMP),
    std_mod!("SRealIO", real_io::SREALIO_DEF, real_io::SREALIO_IMP),
    std_mod!("RealInOut", real_io::REALINOUT_DEF, real_io::REALINOUT_IMP),
    std_mod!(
        "ChanConsts",
        chan_io::CHANCONSTS_DEF,
        chan_io::CHANCONSTS_IMP
    ),
    std_mod!("__M2Chan", chan_io::M2CHAN_DEF, chan_io::M2CHAN_IMP),
    std_mod!("IOChan", chan_io::IOCHAN_DEF, chan_io::IOCHAN_IMP),
    std_mod!("IOLink", chan_io::IOLINK_DEF, chan_io::IOLINK_IMP),
    std_mod!("StdChans", chan_io::STDCHANS_DEF, chan_io::STDCHANS_IMP),
    std_mod!("TermFile", chan_io::TERMFILE_DEF, chan_io::TERMFILE_IMP),
    std_mod!(
        "StreamFile",
        chan_io::STREAMFILE_DEF,
        chan_io::STREAMFILE_IMP
    ),
    std_mod!("TextIO", chan_io::TEXTIO_DEF, chan_io::TEXTIO_IMP),
    std_mod!("WholeIO", chan_io::WHOLEIO_DEF, chan_io::WHOLEIO_IMP),
    std_mod!("RawIO", chan_io::RAWIO_DEF, chan_io::RAWIO_IMP),
    std_mod!(
        "ProgramArgs",
        chan_io::PROGRAMARGS_DEF,
        chan_io::PROGRAMARGS_IMP
    ),
    std_mod!("IOResult", extra::IORESULT_DEF, extra::IORESULT_IMP),
    std_mod!("ConvTypes", extra::CONVTYPES_DEF, extra::CONVTYPES_IMP),
    std_mod!("WholeStr", extra::WHOLESTR_DEF, extra::WHOLESTR_IMP),
    std_mod!("LongStr", extra::LONGSTR_DEF, extra::LONGSTR_IMP),
    std_mod!("RealStr", extra::REALSTR_DEF, extra::REALSTR_IMP),
    std_mod!(
        "LongComplexMath",
        extra::LONGCOMPLEXMATH_DEF,
        extra::LONGCOMPLEXMATH_IMP
    ),
    std_mod!(
        "ComplexMath",
        extra::COMPLEXMATH_DEF,
        extra::COMPLEXMATH_IMP
    ),
    std_mod!("ASCII", extra::ASCII_DEF, extra::ASCII_IMP),
    std_mod!("COROUTINES", coro::COROUTINES_DEF, coro::COROUTINES_IMP),
    std_mod!("SysClock", iso_std::SYSCLOCK_DEF, iso_std::SYSCLOCK_IMP),
    std_mod!(
        "TERMINATION",
        iso_std::TERMINATION_DEF,
        iso_std::TERMINATION_IMP
    ),
    std_mod!("CharClass", iso_std::CHARCLASS_DEF, iso_std::CHARCLASS_IMP),
    std_mod!("Terminal", iso_std::TERMINAL_DEF, iso_std::TERMINAL_IMP),
    std_mod!("Processes", iso_std::PROCESSES_DEF, iso_std::PROCESSES_IMP),
    std_mod!("LongIO", real_io::LONGIO_DEF, real_io::LONGIO_IMP),
    std_mod!("RealIO", real_io::REALIO_DEF, real_io::REALIO_IMP),
    std_mod!("SeqFile", chan_io::SEQFILE_DEF, chan_io::SEQFILE_IMP),
    std_mod!("RndFile", chan_io::RNDFILE_DEF, chan_io::RNDFILE_IMP),
    std_mod!("WholeConv", extra::WHOLECONV_DEF, extra::WHOLECONV_IMP),
    std_mod!("LongConv", extra::LONGCONV_DEF, extra::LONGCONV_IMP),
    std_mod!("RealConv", extra::REALCONV_DEF, extra::REALCONV_IMP),
    std_mod!("SRawIO", chan_io::SRAWIO_DEF, chan_io::SRAWIO_IMP),
    std_mod!(
        "LongComplexIO",
        real_io::LONGCOMPLEXIO_DEF,
        real_io::LONGCOMPLEXIO_IMP
    ),
    std_mod!("ComplexIO", real_io::COMPLEXIO_DEF, real_io::COMPLEXIO_IMP),
    std_mod!(
        "SLongComplexIO",
        real_io::SLONGCOMPLEXIO_DEF,
        real_io::SLONGCOMPLEXIO_IMP
    ),
    std_mod!(
        "SComplexIO",
        real_io::SCOMPLEXIO_DEF,
        real_io::SCOMPLEXIO_IMP
    ),
    std_mod!("StdIO", base_libs::STDIO_DEF, base_libs::STDIO_IMP),
    std_mod!("M2RTS", base_libs::M2RTS_DEF, base_libs::M2RTS_IMP),
    std_mod!("StrLib", base_libs::STRLIB_DEF, base_libs::STRLIB_IMP),
    std_mod!("StrIO", base_libs::STRIO_DEF, base_libs::STRIO_IMP),
    std_mod!("NumberIO", base_libs::NUMBERIO_DEF, base_libs::NUMBERIO_IMP),
    std_mod!("FpuIO", base_libs::FPUIO_DEF, base_libs::FPUIO_IMP),
    std_mod!("FIO", base_libs::FIO_DEF, base_libs::FIO_IMP),
    std_mod!("libc", base_libs::LIBC_DEF, ""),
];

pub fn is_stdlib_module(name: &str) -> bool {
    STDLIB_MODULE_NAMES.contains(&name)
}

fn find_std_module(name: &str) -> Option<&'static StdModule> {
    STD_MODULES.iter().find(|m| m.name == name)
}

pub fn collect_unit_imports(unit: &CompilationUnit, out: &mut Vec<String>) {
    fn push_imports(
        imports: &[Import],
        out: &mut Vec<String>,
        imports_system: &mut bool,
        needs_coro: &mut bool,
    ) {
        for imp in imports {
            if let Some(from) = &imp.from {
                out.push(from.name.clone());
                if from.name == "SYSTEM" {
                    *imports_system = true;
                    if imp.names.iter().any(|n| {
                        matches!(
                            n.name.as_str(),
                            "NEWPROCESS" | "TRANSFER" | "IOTRANSFER" | "LISTEN"
                        )
                    }) {
                        *needs_coro = true;
                    }
                }
            } else {
                for n in &imp.names {
                    if n.name == "SYSTEM" {
                        *imports_system = true;
                    }
                    out.push(n.name.clone());
                }
            }
        }
    }

    let mut imports_system = false;
    let mut needs_coro = false;
    match &unit.kind {
        UnitKind::Definition(dm) => {
            push_imports(&dm.imports, out, &mut imports_system, &mut needs_coro);
        }
        UnitKind::Implementation(mu) | UnitKind::Program(mu) => {
            push_imports(&mu.imports, out, &mut imports_system, &mut needs_coro);
        }
    }
    for d in &unit.arena.decls {
        if let DeclKind::LocalModule(lm) = &d.kind {
            push_imports(&lm.imports, out, &mut imports_system, &mut needs_coro);
        }
    }
    if imports_system && !needs_coro {
        let is_coro_name =
            |n: &str| matches!(n, "NEWPROCESS" | "TRANSFER" | "IOTRANSFER" | "LISTEN");
        for s in &unit.arena.stmts {
            if let StmtKind::Call { callee, .. } = &s.kind
                && callee.base.name == "SYSTEM"
                && callee.selectors.len() == 1
                && let Selector::Field(ident) = &callee.selectors[0]
                && is_coro_name(ident.name.as_str())
            {
                needs_coro = true;
                break;
            }
        }
    }
    if needs_coro {
        out.push(String::from("COROUTINES"));
    }
}

pub fn resolve_stdlib_modules(
    user_defs: &[CompilationUnit],
    user_impls: &[CompilationUnit],
    main: &CompilationUnit,
) -> Result<(Vec<CompilationUnit>, Vec<CompilationUnit>), Vec<ParseError>> {
    resolve_stdlib_modules_opt(user_defs, user_impls, Some(main))
}

pub fn resolve_stdlib_modules_opt(
    user_defs: &[CompilationUnit],
    user_impls: &[CompilationUnit],
    main: Option<&CompilationUnit>,
) -> Result<(Vec<CompilationUnit>, Vec<CompilationUnit>), Vec<ParseError>> {
    resolve_stdlib_modules_for_target(user_defs, user_impls, main, crate::Target::host())
}

pub fn resolve_stdlib_modules_for_target(
    user_defs: &[CompilationUnit],
    user_impls: &[CompilationUnit],
    main: Option<&CompilationUnit>,
    target: crate::Target,
) -> Result<(Vec<CompilationUnit>, Vec<CompilationUnit>), Vec<ParseError>> {
    let mut provided_defs: BTreeSet<String> = BTreeSet::new();
    let mut provided_impls: BTreeSet<String> = BTreeSet::new();
    for u in user_defs {
        if let UnitKind::Definition(dm) = &u.kind {
            provided_defs.insert(dm.name.name.clone());
        }
    }
    for u in user_impls {
        if let UnitKind::Implementation(im) = &u.kind {
            provided_impls.insert(im.name.name.clone());
        }
    }

    let mut queue: Vec<String> = Vec::new();
    if let Some(m) = main {
        collect_unit_imports(m, &mut queue);
    }
    for u in user_defs {
        collect_unit_imports(u, &mut queue);
    }
    for u in user_impls {
        collect_unit_imports(u, &mut queue);
    }

    let mut loaded: BTreeMap<String, (CompilationUnit, Option<CompilationUnit>)> = BTreeMap::new();
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let gm2 = main
        .or_else(|| user_impls.first())
        .or_else(|| user_defs.first())
        .is_some_and(|u| u.dialect.gm2());
    let mut head = 0usize;
    while head < queue.len() {
        let name = queue[head].clone();
        head += 1;
        if !visited.insert(name.clone()) {
            continue;
        }
        if provided_defs.contains(&name) {
            continue;
        }
        let math_def = math::c_math_definition(&name, gm2);
        let (def, imp) = if let Some(def) = math_def.as_deref() {
            (def, "")
        } else if let Some(m) = find_std_module(&name) {
            (m.def, m.imp)
        } else {
            continue;
        };
        // The bundled modules are ISO Modula-2 with gm2's optional parameters,
        // the notation ISO's own COROUTINES definition uses.
        let opts = || {
            ParseOptions {
                dialect: Dialect::Gm2Iso,
                ..ParseOptions::iso()
            }
            .with_unit(STDLIB_UNIT)
            .with_target(target)
        };
        let def_unit = parse_with_options(def, opts())?;
        collect_unit_imports(&def_unit, &mut queue);
        let imp_unit = if !imp.is_empty() && !provided_impls.contains(&name) {
            let iu = parse_with_options(imp, opts())?;
            collect_unit_imports(&iu, &mut queue);
            Some(iu)
        } else {
            None
        };
        loaded.insert(name, (def_unit, imp_unit));
    }

    let mut std_defs = Vec::with_capacity(loaded.len());
    let mut std_impls = Vec::with_capacity(loaded.len());
    for (_, (du, iu)) in loaded {
        std_defs.push(du);
        if let Some(im) = iu {
            std_impls.push(im);
        }
    }
    Ok((std_defs, std_impls))
}

const STORAGE_DEF: &str = "
DEFINITION MODULE Storage;
FROM SYSTEM IMPORT ADDRESS;

PROCEDURE ALLOCATE(VAR addr: ADDRESS; amount: CARDINAL);
PROCEDURE DEALLOCATE(VAR addr: ADDRESS; amount: CARDINAL);
PROCEDURE Available(amount: CARDINAL): BOOLEAN;

END Storage.
";

const STORAGE_IMP: &str = "
IMPLEMENTATION MODULE Storage;
FROM SYSTEM IMPORT ADDRESS;
IMPORT __M2RT;

PROCEDURE ALLOCATE(VAR addr: ADDRESS; amount: CARDINAL);
  VAR n: LONGCARD;
BEGIN
  n := VAL(LONGCARD, amount);
  IF n = 0 THEN
    n := 1
  END;
  addr := __M2RT.Malloc(n)
END ALLOCATE;

PROCEDURE DEALLOCATE(VAR addr: ADDRESS; amount: CARDINAL);
BEGIN
  IF addr # NIL THEN
    __M2RT.Free(addr);
    addr := NIL
  END
END DEALLOCATE;

PROCEDURE Available(amount: CARDINAL): BOOLEAN;
  VAR
    n: LONGCARD;
    p: ADDRESS;
BEGIN
  n := VAL(LONGCARD, amount);
  IF n = 0 THEN
    n := 1
  END;
  p := __M2RT.Malloc(n);
  IF p = NIL THEN
    RETURN FALSE
  END;
  __M2RT.Free(p);
  RETURN TRUE
END Available;

END Storage.
";

const IOCONSTS_DEF: &str = "
DEFINITION MODULE IOConsts;

TYPE
  ReadResults = (
    notKnown,
    allRight,
    outOfRange,
    wrongFormat,
    endOfLine,
    endOfInput
  );

END IOConsts.
";

const IOCONSTS_IMP: &str = "
IMPLEMENTATION MODULE IOConsts;
END IOConsts.
";

const M2STDIO_DEF: &str = "
DEFINITION MODULE __M2StdIO;
FROM IOConsts IMPORT ReadResults;

PROCEDURE Peek(): INTEGER;
PROCEDURE Drop;
PROCEDURE Get(): INTEGER;
PROCEDURE IsEOL(c: INTEGER): BOOLEAN;
PROCEDURE SetResult(r: ReadResults);
PROCEDURE GetResult(): ReadResults;

END __M2StdIO.
";

const M2STDIO_IMP: &str = "
IMPLEMENTATION MODULE __M2StdIO;
FROM IOConsts IMPORT ReadResults;
IMPORT __M2RT;

VAR
  hasPeek: BOOLEAN;
  peekVal: INTEGER;
  lastRes: ReadResults;

PROCEDURE Peek(): INTEGER;
BEGIN
  IF ~hasPeek THEN
    peekVal := __M2RT.GetChar();
    hasPeek := TRUE
  END;
  RETURN peekVal
END Peek;

PROCEDURE Drop;
BEGIN
  hasPeek := FALSE
END Drop;

PROCEDURE Get(): INTEGER;
  VAR c: INTEGER;
BEGIN
  c := Peek();
  hasPeek := FALSE;
  RETURN c
END Get;

PROCEDURE IsEOL(c: INTEGER): BOOLEAN;
BEGIN
  RETURN (c = 10) OR (c = 13)
END IsEOL;

PROCEDURE SetResult(r: ReadResults);
BEGIN
  lastRes := r
END SetResult;

PROCEDURE GetResult(): ReadResults;
BEGIN
  RETURN lastRes
END GetResult;

BEGIN
  hasPeek := FALSE;
  peekVal := 0;
  lastRes := notKnown
FINALLY
  __M2RT.Flush()
END __M2StdIO.
";

const SIORESULT_DEF: &str = "
DEFINITION MODULE SIOResult;
FROM IOConsts IMPORT ReadResults;

PROCEDURE ReadResult(): ReadResults;

END SIOResult.
";

const SIORESULT_IMP: &str = "
IMPLEMENTATION MODULE SIOResult;
FROM IOConsts IMPORT ReadResults;
IMPORT IOResult, StdChans;

PROCEDURE ReadResult(): ReadResults;
BEGIN
  RETURN IOResult.ReadResult(StdChans.InChan())
END ReadResult;

END SIOResult.
";

const STEXTIO_DEF: &str = "
DEFINITION MODULE STextIO;

PROCEDURE ReadChar(VAR ch: CHAR);
PROCEDURE ReadRestLine(VAR s: ARRAY OF CHAR);
PROCEDURE ReadString(VAR s: ARRAY OF CHAR);
PROCEDURE ReadToken(VAR s: ARRAY OF CHAR);
PROCEDURE SkipLine;

PROCEDURE WriteChar(ch: CHAR);
PROCEDURE WriteLn;
PROCEDURE WriteString(s: ARRAY OF CHAR);

END STextIO.
";

const STEXTIO_IMP: &str = "
IMPLEMENTATION MODULE STextIO;
IMPORT TextIO, StdChans;

PROCEDURE ReadChar(VAR ch: CHAR);
BEGIN
  TextIO.ReadChar(StdChans.InChan(), ch)
END ReadChar;

PROCEDURE SkipLine;
BEGIN
  TextIO.SkipLine(StdChans.InChan())
END SkipLine;

PROCEDURE ReadString(VAR s: ARRAY OF CHAR);
BEGIN
  TextIO.ReadString(StdChans.InChan(), s)
END ReadString;

PROCEDURE ReadRestLine(VAR s: ARRAY OF CHAR);
BEGIN
  TextIO.ReadRestLine(StdChans.InChan(), s)
END ReadRestLine;

PROCEDURE ReadToken(VAR s: ARRAY OF CHAR);
BEGIN
  TextIO.ReadToken(StdChans.InChan(), s)
END ReadToken;

PROCEDURE WriteChar(ch: CHAR);
BEGIN
  TextIO.WriteChar(StdChans.OutChan(), ch)
END WriteChar;

PROCEDURE WriteLn;
BEGIN
  TextIO.WriteLn(StdChans.OutChan())
END WriteLn;

PROCEDURE WriteString(s: ARRAY OF CHAR);
BEGIN
  TextIO.WriteString(StdChans.OutChan(), s)
END WriteString;

END STextIO.
";

const SWHOLEIO_DEF: &str = "
DEFINITION MODULE SWholeIO;

PROCEDURE ReadInt(VAR int: INTEGER);
PROCEDURE WriteInt(int: INTEGER; width: CARDINAL);
PROCEDURE ReadCard(VAR card: CARDINAL);
PROCEDURE WriteCard(card: CARDINAL; width: CARDINAL);

END SWholeIO.
";

const SWHOLEIO_IMP: &str = "
IMPLEMENTATION MODULE SWholeIO;
IMPORT WholeIO, StdChans;

PROCEDURE ReadInt(VAR int: INTEGER);
BEGIN
  WholeIO.ReadInt(StdChans.InChan(), int)
END ReadInt;

PROCEDURE ReadCard(VAR card: CARDINAL);
BEGIN
  WholeIO.ReadCard(StdChans.InChan(), card)
END ReadCard;

PROCEDURE WriteInt(int: INTEGER; width: CARDINAL);
BEGIN
  WholeIO.WriteInt(StdChans.OutChan(), int, width)
END WriteInt;

PROCEDURE WriteCard(card: CARDINAL; width: CARDINAL);
BEGIN
  WholeIO.WriteCard(StdChans.OutChan(), card, width)
END WriteCard;

END SWholeIO.
";

const INOUT_DEF: &str = "
DEFINITION MODULE InOut;

CONST
  EOL = 12C;

VAR
  Done: BOOLEAN;
  termCH: CHAR;

PROCEDURE Read(VAR ch: CHAR);
PROCEDURE ReadString(VAR s: ARRAY OF CHAR);
PROCEDURE ReadInt(VAR x: INTEGER);
PROCEDURE ReadCard(VAR x: CARDINAL);

PROCEDURE Write(ch: CHAR);
PROCEDURE WriteLn;
PROCEDURE WriteString(s: ARRAY OF CHAR);
PROCEDURE WriteInt(x: INTEGER; n: CARDINAL);
PROCEDURE WriteCard(x, n: CARDINAL);
PROCEDURE WriteOct(x, n: CARDINAL);
PROCEDURE WriteHex(x, n: CARDINAL);

END InOut.
";

const INOUT_IMP: &str = "
IMPLEMENTATION MODULE InOut;
IMPORT __M2RT, __M2StdIO;

PROCEDURE Read(VAR ch: CHAR);
  VAR c: INTEGER;
BEGIN
  c := __M2StdIO.Get();
  IF c < 0 THEN
    ch := 0C;
    Done := FALSE
  ELSE
    ch := CHR(c);
    Done := TRUE
  END
END Read;

PROCEDURE SkipWS(): INTEGER;
  VAR c: INTEGER;
BEGIN
  LOOP
    c := __M2StdIO.Get();
    IF (c < 0) OR (c > 32) THEN
      RETURN c
    END
  END
END SkipWS;

PROCEDURE ReadString(VAR s: ARRAY OF CHAR);
  VAR
    c: INTEGER;
    i, cap: CARDINAL;
BEGIN
  c := SkipWS();
  i := 0;
  cap := HIGH(s) + 1;
  IF c < 0 THEN
    s[0] := 0C;
    termCH := 0C;
    Done := FALSE;
    RETURN
  END;
  WHILE c > 32 DO
    IF i < cap THEN
      s[i] := CHR(c);
      INC(i)
    END;
    c := __M2StdIO.Get()
  END;
  IF i < cap THEN
    s[i] := 0C
  END;
  IF c < 0 THEN
    termCH := 0C
  ELSE
    termCH := CHR(c)
  END;
  Done := TRUE
END ReadString;

PROCEDURE ReadInt(VAR x: INTEGER);
  VAR
    c: INTEGER;
    neg, bad: BOOLEAN;
    digits: CARDINAL;
    acc, limit, d: LONGINT;
BEGIN
  c := SkipWS();
  IF c < 0 THEN
    termCH := 0C;
    Done := FALSE;
    RETURN
  END;
  neg := FALSE;
  IF c = 45 THEN
    neg := TRUE;
    c := __M2StdIO.Get()
  ELSIF c = 43 THEN
    c := __M2StdIO.Get()
  END;
  acc := 0;
  digits := 0;
  bad := FALSE;
  IF neg THEN
    limit := 2147483648
  ELSE
    limit := 2147483647
  END;
  WHILE (c >= 48) AND (c <= 57) DO
    INC(digits);
    d := VAL(LONGINT, c - 48);
    IF acc > (limit - d) DIV 10 THEN
      bad := TRUE
    ELSE
      acc := acc * 10 + d
    END;
    c := __M2StdIO.Get()
  END;
  WHILE c > 32 DO
    bad := TRUE;
    c := __M2StdIO.Get()
  END;
  IF c < 0 THEN
    termCH := 0C
  ELSE
    termCH := CHR(c)
  END;
  IF (digits = 0) OR bad THEN
    Done := FALSE
  ELSE
    IF neg THEN
      x := VAL(INTEGER, -acc)
    ELSE
      x := VAL(INTEGER, acc)
    END;
    Done := TRUE
  END
END ReadInt;

PROCEDURE ReadCard(VAR x: CARDINAL);
  VAR
    c: INTEGER;
    bad: BOOLEAN;
    digits: CARDINAL;
    acc, limit, d: LONGCARD;
BEGIN
  c := SkipWS();
  IF c < 0 THEN
    termCH := 0C;
    Done := FALSE;
    RETURN
  END;
  acc := 0;
  digits := 0;
  bad := FALSE;
  limit := 4294967295;
  WHILE (c >= 48) AND (c <= 57) DO
    INC(digits);
    d := VAL(LONGCARD, c - 48);
    IF acc > (limit - d) DIV 10 THEN
      bad := TRUE
    ELSE
      acc := acc * 10 + d
    END;
    c := __M2StdIO.Get()
  END;
  WHILE c > 32 DO
    bad := TRUE;
    c := __M2StdIO.Get()
  END;
  IF c < 0 THEN
    termCH := 0C
  ELSE
    termCH := CHR(c)
  END;
  IF (digits = 0) OR bad THEN
    Done := FALSE
  ELSE
    x := VAL(CARDINAL, acc);
    Done := TRUE
  END
END ReadCard;

PROCEDURE Write(ch: CHAR);
BEGIN
  __M2RT.PutChar(VAL(INTEGER, ORD(ch)))
END Write;

PROCEDURE WriteLn;
BEGIN
  __M2RT.PutChar(10)
END WriteLn;

PROCEDURE WriteString(s: ARRAY OF CHAR);
  VAR i: CARDINAL;
BEGIN
  FOR i := 0 TO HIGH(s) DO
    IF s[i] = 0C THEN RETURN END;
    __M2RT.PutChar(VAL(INTEGER, ORD(s[i])))
  END
END WriteString;

PROCEDURE WriteRadix(val: LONGCARD; base, width: CARDINAL; neg: BOOLEAN);
  VAR
    buf: ARRAY [0..31] OF CHAR;
    len, total, i, digit: CARDINAL;
    b: LONGCARD;
BEGIN
  b := VAL(LONGCARD, base);
  len := 0;
  IF val = 0 THEN
    buf[0] := '0';
    len := 1
  ELSE
    WHILE val > 0 DO
      digit := VAL(CARDINAL, val MOD b);
      IF digit < 10 THEN
        buf[len] := CHR(48 + digit)
      ELSE
        buf[len] := CHR(55 + digit)
      END;
      INC(len);
      val := val DIV b
    END
  END;
  total := len;
  IF neg THEN INC(total) END;
  WHILE total < width DO
    __M2RT.PutChar(32);
    INC(total)
  END;
  IF neg THEN
    __M2RT.PutChar(45)
  END;
  i := len;
  WHILE i > 0 DO
    DEC(i);
    __M2RT.PutChar(VAL(INTEGER, ORD(buf[i])))
  END
END WriteRadix;

PROCEDURE WriteInt(x: INTEGER; n: CARDINAL);
  VAR v: LONGINT;
BEGIN
  v := VAL(LONGINT, x);
  IF v < 0 THEN
    WriteRadix(VAL(LONGCARD, -v), 10, n, TRUE)
  ELSE
    WriteRadix(VAL(LONGCARD, v), 10, n, FALSE)
  END
END WriteInt;

PROCEDURE WriteCard(x, n: CARDINAL);
BEGIN
  WriteRadix(VAL(LONGCARD, x), 10, n, FALSE)
END WriteCard;

PROCEDURE WriteOct(x, n: CARDINAL);
BEGIN
  WriteRadix(VAL(LONGCARD, x), 8, n, FALSE)
END WriteOct;

PROCEDURE WriteHex(x, n: CARDINAL);
BEGIN
  WriteRadix(VAL(LONGCARD, x), 16, n, FALSE)
END WriteHex;

BEGIN
  Done := TRUE;
  termCH := 0C
FINALLY
  __M2RT.Flush()
END InOut.
";

const STRINGS_DEF: &str = "
DEFINITION MODULE Strings;

TYPE
  CompareResults = (less, equal, greater);

PROCEDURE Length(stringVal: ARRAY OF CHAR): CARDINAL;
PROCEDURE Assign(source: ARRAY OF CHAR; VAR destination: ARRAY OF CHAR);
PROCEDURE Concat(source1, source2: ARRAY OF CHAR; VAR destination: ARRAY OF CHAR);
PROCEDURE Append(source: ARRAY OF CHAR; VAR destination: ARRAY OF CHAR);
PROCEDURE Compare(stringVal1, stringVal2: ARRAY OF CHAR): CompareResults;
PROCEDURE Equal(stringVal1, stringVal2: ARRAY OF CHAR): BOOLEAN;
PROCEDURE Extract(source: ARRAY OF CHAR; startIndex, numberToExtract: CARDINAL; VAR destination: ARRAY OF CHAR);
PROCEDURE Delete(VAR stringVar: ARRAY OF CHAR; startIndex, numberToDelete: CARDINAL);
PROCEDURE Insert(source: ARRAY OF CHAR; startIndex: CARDINAL; VAR destination: ARRAY OF CHAR);
PROCEDURE FindNext(pattern, stringToSearch: ARRAY OF CHAR; startIndex: CARDINAL; VAR patternFound: BOOLEAN; VAR posOfPattern: CARDINAL);
PROCEDURE Capitalize(VAR stringVar: ARRAY OF CHAR);

END Strings.
";

const STRINGS_IMP: &str = "
IMPLEMENTATION MODULE Strings;

PROCEDURE Length(stringVal: ARRAY OF CHAR): CARDINAL;
BEGIN
  RETURN LENGTH(stringVal)
END Length;

PROCEDURE Assign(source: ARRAY OF CHAR; VAR destination: ARRAY OF CHAR);
  VAR i, srcLen, dstCap: CARDINAL;
BEGIN
  srcLen := LENGTH(source);
  dstCap := HIGH(destination) + 1;
  i := 0;
  WHILE (i < srcLen) AND (i < dstCap) DO
    destination[i] := source[i];
    INC(i)
  END;
  IF i < dstCap THEN
    destination[i] := 0C
  END
END Assign;

PROCEDURE Concat(source1, source2: ARRAY OF CHAR; VAR destination: ARRAY OF CHAR);
  VAR i, j, l1, l2, dstCap: CARDINAL;
BEGIN
  l1 := LENGTH(source1);
  l2 := LENGTH(source2);
  dstCap := HIGH(destination) + 1;
  i := 0;
  WHILE (i < l1) AND (i < dstCap) DO
    destination[i] := source1[i];
    INC(i)
  END;
  j := 0;
  WHILE (j < l2) AND (i < dstCap) DO
    destination[i] := source2[j];
    INC(i);
    INC(j)
  END;
  IF i < dstCap THEN
    destination[i] := 0C
  END
END Concat;

PROCEDURE Append(source: ARRAY OF CHAR; VAR destination: ARRAY OF CHAR);
  VAR i, j, srcLen, dstCap: CARDINAL;
BEGIN
  i := LENGTH(destination);
  srcLen := LENGTH(source);
  dstCap := HIGH(destination) + 1;
  j := 0;
  WHILE (j < srcLen) AND (i < dstCap) DO
    destination[i] := source[j];
    INC(i);
    INC(j)
  END;
  IF i < dstCap THEN
    destination[i] := 0C
  END
END Append;

PROCEDURE Compare(stringVal1, stringVal2: ARRAY OF CHAR): CompareResults;
  VAR i, l1, l2: CARDINAL;
BEGIN
  l1 := LENGTH(stringVal1);
  l2 := LENGTH(stringVal2);
  i := 0;
  WHILE (i < l1) AND (i < l2) DO
    IF stringVal1[i] < stringVal2[i] THEN
      RETURN less
    ELSIF stringVal1[i] > stringVal2[i] THEN
      RETURN greater
    END;
    INC(i)
  END;
  IF l1 < l2 THEN
    RETURN less
  ELSIF l1 > l2 THEN
    RETURN greater
  ELSE
    RETURN equal
  END
END Compare;

PROCEDURE Equal(stringVal1, stringVal2: ARRAY OF CHAR): BOOLEAN;
BEGIN
  RETURN Compare(stringVal1, stringVal2) = equal
END Equal;

PROCEDURE Extract(source: ARRAY OF CHAR; startIndex, numberToExtract: CARDINAL; VAR destination: ARRAY OF CHAR);
  VAR i, srcLen, dstCap, avail: CARDINAL;
BEGIN
  srcLen := LENGTH(source);
  dstCap := HIGH(destination) + 1;
  IF startIndex >= srcLen THEN
    IF dstCap > 0 THEN
      destination[0] := 0C
    END;
    RETURN
  END;
  avail := srcLen - startIndex;
  i := 0;
  WHILE (i < numberToExtract) AND (i < avail) AND (i < dstCap) DO
    destination[i] := source[startIndex + i];
    INC(i)
  END;
  IF i < dstCap THEN
    destination[i] := 0C
  END
END Extract;

PROCEDURE Delete(VAR stringVar: ARRAY OF CHAR; startIndex, numberToDelete: CARDINAL);
  VAR len, dstCap, i, srcIdx: CARDINAL;
BEGIN
  len := LENGTH(stringVar);
  IF (startIndex >= len) OR (numberToDelete = 0) THEN
    RETURN
  END;
  dstCap := HIGH(stringVar) + 1;
  i := startIndex;
  IF numberToDelete >= len - startIndex THEN
    stringVar[startIndex] := 0C;
    RETURN
  END;
  srcIdx := startIndex + numberToDelete;
  WHILE srcIdx < len DO
    stringVar[i] := stringVar[srcIdx];
    INC(i);
    INC(srcIdx)
  END;
  IF i < dstCap THEN
    stringVar[i] := 0C
  END
END Delete;

PROCEDURE Insert(source: ARRAY OF CHAR; startIndex: CARDINAL; VAR destination: ARRAY OF CHAR);
  VAR srcLen, dstLen, dstCap, newLen, moveCount, i: CARDINAL;
BEGIN
  dstLen := LENGTH(destination);
  IF startIndex > dstLen THEN
    RETURN
  END;
  srcLen := LENGTH(source);
  IF srcLen = 0 THEN
    RETURN
  END;
  dstCap := HIGH(destination) + 1;
  IF srcLen < dstCap - startIndex THEN
    IF srcLen < dstCap - dstLen THEN
      newLen := dstLen + srcLen
    ELSE
      newLen := dstCap
    END;
    moveCount := newLen - (startIndex + srcLen);
    i := moveCount;
    WHILE i > 0 DO
      DEC(i);
      destination[startIndex + srcLen + i] := destination[startIndex + i]
    END;
    IF newLen < dstCap THEN
      destination[newLen] := 0C
    END
  END;
  i := 0;
  WHILE (i < srcLen) AND (i < dstCap - startIndex) DO
    destination[startIndex + i] := source[i];
    INC(i)
  END
END Insert;

PROCEDURE FindNext(pattern, stringToSearch: ARRAY OF CHAR; startIndex: CARDINAL; VAR patternFound: BOOLEAN; VAR posOfPattern: CARDINAL);
  VAR patLen, strLen, i, j: CARDINAL;
BEGIN
  patLen := LENGTH(pattern);
  strLen := LENGTH(stringToSearch);
  IF patLen = 0 THEN
    IF startIndex <= strLen THEN
      patternFound := TRUE;
      posOfPattern := startIndex
    ELSE
      patternFound := FALSE
    END;
    RETURN
  END;
  IF (patLen > strLen) OR (startIndex > strLen - patLen) THEN
    patternFound := FALSE;
    RETURN
  END;
  i := startIndex;
  WHILE i <= strLen - patLen DO
    j := 0;
    WHILE (j < patLen) AND (stringToSearch[i + j] = pattern[j]) DO
      INC(j)
    END;
    IF j = patLen THEN
      patternFound := TRUE;
      posOfPattern := i;
      RETURN
    END;
    INC(i)
  END;
  patternFound := FALSE
END FindNext;

PROCEDURE Capitalize(VAR stringVar: ARRAY OF CHAR);
  VAR i, len: CARDINAL;
BEGIN
  len := LENGTH(stringVar);
  i := 0;
  WHILE i < len DO
    stringVar[i] := CAP(stringVar[i]);
    INC(i)
  END
END Capitalize;

END Strings.
";

const EXCEPTIONS_DEF: &str = "
DEFINITION MODULE EXCEPTIONS;

TYPE
  ExceptionSource;
  ExceptionNumber = CARDINAL;

PROCEDURE AllocateSource(VAR newSource: ExceptionSource);
PROCEDURE RAISE(source: ExceptionSource; number: ExceptionNumber; message: ARRAY OF CHAR);
PROCEDURE CurrentNumber(source: ExceptionSource): ExceptionNumber;
PROCEDURE GetMessage(VAR text: ARRAY OF CHAR);
PROCEDURE IsCurrentSource(source: ExceptionSource): BOOLEAN;
PROCEDURE IsExceptionalExecution(): BOOLEAN;

END EXCEPTIONS.
";

const EXCEPTIONS_IMP: &str = "
IMPLEMENTATION MODULE EXCEPTIONS;
FROM SYSTEM IMPORT ADDRESS, ADR, CAST;
IMPORT __M2RT;

TYPE
  ExceptionSource = ADDRESS;

PROCEDURE Number(source: ExceptionSource): CARDINAL;
BEGIN
  RETURN VAL(CARDINAL, CAST(LONGCARD, source))
END Number;

PROCEDURE AllocateSource(VAR newSource: ExceptionSource);
BEGIN
  newSource := CAST(ADDRESS, VAL(LONGCARD, __M2RT.ExcAllocSource()))
END AllocateSource;

PROCEDURE RAISE(source: ExceptionSource; number: ExceptionNumber; message: ARRAY OF CHAR);
BEGIN
  __M2RT.ExcRaise(Number(source), number, ADR(message[0]), HIGH(message) + 1)
END RAISE;

PROCEDURE IsCurrentSource(source: ExceptionSource): BOOLEAN;
BEGIN
  RETURN __M2RT.ExcIsHandling() AND (__M2RT.ExcCurrentSource() = Number(source))
END IsCurrentSource;

PROCEDURE CurrentNumber(source: ExceptionSource): ExceptionNumber;
  VAR msg: ARRAY [0..31] OF CHAR;
BEGIN
  IF IsCurrentSource(source) THEN
    RETURN __M2RT.ExcCurrentNumber()
  END;
  msg := 'CurrentNumber: wrong source';
  __M2RT.ExcRaise(1, 14, ADR(msg[0]), 28);
  RETURN 0
END CurrentNumber;

PROCEDURE GetMessage(VAR text: ARRAY OF CHAR);
BEGIN
  IF __M2RT.ExcIsHandling() THEN
    __M2RT.ExcGetMessage(ADR(text[0]), HIGH(text) + 1)
  ELSE
    text[0] := 0C
  END
END GetMessage;

PROCEDURE IsExceptionalExecution(): BOOLEAN;
BEGIN
  RETURN __M2RT.ExcIsHandling()
END IsExceptionalExecution;

END EXCEPTIONS.
";

const M2EXCEPTION_DEF: &str = "
DEFINITION MODULE M2EXCEPTION;

TYPE
  M2Exceptions = (
    indexException,
    rangeException,
    caseSelectException,
    invalidLocation,
    functionException,
    wholeValueException,
    wholeDivException,
    realValueException,
    realDivException,
    complexValueException,
    complexDivException,
    protException,
    sysException,
    coException,
    exException
  );

PROCEDURE M2Exception(): M2Exceptions;
PROCEDURE IsM2Exception(): BOOLEAN;

END M2EXCEPTION.
";

const M2EXCEPTION_IMP: &str = "
IMPLEMENTATION MODULE M2EXCEPTION;
FROM SYSTEM IMPORT ADR;
IMPORT __M2RT;

PROCEDURE IsM2Exception(): BOOLEAN;
BEGIN
  RETURN __M2RT.ExcIsHandling() AND (__M2RT.ExcCurrentSource() = 1)
END IsM2Exception;

PROCEDURE M2Exception(): M2Exceptions;
  VAR msg: ARRAY [0..31] OF CHAR;
BEGIN
  IF IsM2Exception() THEN
    RETURN VAL(M2Exceptions, __M2RT.ExcCurrentNumber())
  END;
  msg := 'M2Exception: not active';
  __M2RT.ExcRaise(1, 14, ADR(msg[0]), 24);
  RETURN exException
END M2Exception;

END M2EXCEPTION.
";
