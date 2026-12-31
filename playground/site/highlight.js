// Zero-dependency single-pass syntax highlighters for C, Hare, Modula-2, C3, Zig, Fortran,
// Rust, and Asm.
// Every highlighter is strictly O(n) and preserves all characters and newlines
// verbatim so an overlaid <pre> aligns pixel-for-pixel with a <textarea>.
// Each language has one scanner, `scanX(src, emit)`, that reports the tokens of
// src in ascending order as `emit(kind, start, end)`: `kind` is one of
// TOKEN_KINDS, ESCAPED_STR for a string literal whose escapes are tokens of
// their own, or null for a word that is plain text. The text between tokens
// is plain. `highlightCode` renders the tokens as HTML, `tokenizeCode` returns
// them.

import { sourceKind } from "./extensions.js";

export const LANGUAGES = {
  c: { label: "C", filename: "playground.c" },
  hare: { label: "Hare", filename: "playground.ha" },
  modula2: { label: "Modula-2", filename: "playground.mod" },
  c3: { label: "C3", filename: "playground.c3" },
  zig: { label: "Zig", filename: "playground.zig" },
  fortran: { label: "Fortran", filename: "playground.f90" },
  rust: { label: "Rust", filename: "playground.rs" },
  asm: { label: "Asm", filename: "playground.s" },
};

export function langForFilename(filename, fallback = "c") {
  if (typeof filename !== "string") return fallback;
  const kind = sourceKind(filename);
  if (kind) return kind === "asm_cpp" ? "asm" : kind;
  if (/\.(?:h|hpp|inc)$/i.test(filename)) return "c";
  return Object.hasOwn(LANGUAGES, fallback) ? fallback : "c";
}

const C_KEYWORDS = new Set([
  "auto", "break", "case", "const", "continue", "default", "do", "else",
  "enum", "extern", "for", "goto", "if", "inline", "register", "restrict",
  "return", "sizeof", "static", "struct", "switch", "typedef", "union",
  "volatile", "while",
  "_Alignas", "_Alignof", "_Atomic", "_Generic", "_Noreturn",
  "_Static_assert", "_Thread_local", "_Pragma",
  "alignas", "alignof", "constexpr", "defined", "false", "nullptr",
  "static_assert", "thread_local", "true", "typeof", "typeof_unqual",
  "asm", "__asm", "__asm__", "__volatile__", "__inline", "__inline__",
  "__restrict", "__restrict__", "__attribute__", "__declspec",
  "__extension__", "__typeof__", "__typeof",
  "__try", "__except", "__finally", "__leave",
]);

const C_SEH_INTRINSICS = new Set([
  "GetExceptionCode", "GetExceptionInformation", "AbnormalTermination",
  "exception_code", "exception_info", "abnormal_termination",
  "_exception_code", "_exception_info", "_abnormal_termination",
  "__exception_code", "__exception_info", "__abnormal_termination",
]);

const C_TYPES = new Set([
  "void", "char", "short", "int", "long", "float", "double",
  "signed", "unsigned", "bool", "_Bool", "_Complex", "_Imaginary", "_BitInt",
  "__int128", "__uint128_t", "__int128_t",
  "size_t", "ssize_t", "ptrdiff_t", "intptr_t", "uintptr_t",
  "intmax_t", "uintmax_t", "wchar_t", "char8_t", "char16_t", "char32_t",
  "FILE", "va_list", "time_t", "clockid_t", "off_t", "pid_t", "mode_t",
  "int8_t", "int16_t", "int32_t", "int64_t",
  "uint8_t", "uint16_t", "uint32_t", "uint64_t",
  "int_least8_t", "int_least16_t", "int_least32_t", "int_least64_t",
  "uint_least8_t", "uint_least16_t", "uint_least32_t", "uint_least64_t",
  "int_fast8_t", "int_fast16_t", "int_fast32_t", "int_fast64_t",
  "uint_fast8_t", "uint_fast16_t", "uint_fast32_t", "uint_fast64_t",
  "NTSTATUS", "EFI_STATUS", "EFI_HANDLE", "CHAR16",
  "BOOL", "BOOLEAN", "BYTE", "CCHAR", "WCHAR", "WORD", "DWORD", "QWORD",
  "ULONG", "ULONG_PTR", "PVOID", "HANDLE", "HINSTANCE", "HWND", "LARGE_INTEGER",
  "LPSTR", "LPCSTR", "LPWSTR", "LPCWSTR",
  "UNICODE_STRING", "PUNICODE_STRING", "DRIVER_OBJECT", "PDRIVER_OBJECT",
  "DEVICE_OBJECT", "PDEVICE_OBJECT", "IRP", "PIRP",
  "EXCEPTION_DISPOSITION", "EXCEPTION_RECORD", "EXCEPTION_POINTERS", "PEXCEPTION_POINTERS",
]);

const C_MACROS = new Set([
  "NULL", "EOF", "EXIT_SUCCESS", "EXIT_FAILURE",
  "STDIN_FILENO", "STDOUT_FILENO", "STDERR_FILENO",
  "CLOCK_MONOTONIC", "CLOCK_REALTIME",
  "EXCEPTION_EXECUTE_HANDLER", "EXCEPTION_CONTINUE_SEARCH", "EXCEPTION_CONTINUE_EXECUTION",
  "__LINE__", "__FILE__", "__func__", "__DATE__", "__TIME__",
  "__STDC__", "__STDC_VERSION__", "__STDC_HOSTED__",
  "__x86_64__", "__aarch64__", "__linux__", "__APPLE__", "_WIN32",
  "__BADC_INTERP__", "__GNUC__",
]);

const M2_KEYWORDS = new Set([
  "AND", "ARRAY", "BEGIN", "BY", "CASE", "CONST", "DEFINITION", "DIV", "DO",
  "ELSE", "ELSIF", "END", "EXCEPT", "EXIT", "EXPORT", "FINALLY", "FOR",
  "FORWARD", "FROM", "IF", "IMPLEMENTATION", "IMPORT", "IN", "LOOP", "MOD",
  "MODULE", "NOT", "OF", "OR", "PACKEDSET", "POINTER", "PROCEDURE",
  "QUALIFIED", "RECORD", "REM", "REPEAT", "RETRY", "RETURN", "SET", "THEN",
  "TO", "TYPE", "UNTIL", "VAR", "WHILE", "WITH",
]);

const M2_TYPES = new Set([
  "ADDRESS", "BITSET", "BOOLEAN", "BYTE", "CARDINAL", "CHAR", "COMPLEX",
  "INTEGER", "LOC", "LONGCARD", "LONGCOMPLEX", "LONGINT", "LONGREAL", "PROC",
  "REAL", "SHORTCARD", "SHORTINT", "WORD",
]);

const M2_BUILTINS = new Set([
  "ABS", "ADR", "CAP", "CHR", "CMPLX", "DEC", "DISPOSE", "EXCL", "FLOAT",
  "HALT", "HIGH", "IM", "INC", "INCL", "INT", "LENGTH", "LFLOAT", "MAX",
  "MIN", "NEW", "ODD", "ORD", "RE", "SIZE", "TRUNC", "TSIZE", "VAL",
]);

const M2_CONSTS = new Set(["TRUE", "FALSE", "NIL"]);

const HARE_KEYWORDS = new Set([
  "abort", "alloc", "append", "as", "assert", "break", "case", "const",
  "continue", "def", "defer", "delete", "else", "enum", "export", "false",
  "fn", "for", "free", "if", "insert", "is", "len", "let", "match", "null",
  "nullable", "offset", "return", "static", "struct", "switch", "true",
  "type", "union", "use", "vaarg", "vaend", "vastart", "yield",
]);

const HARE_TYPES = new Set([
  "bool", "done", "f32", "f64", "i8", "i16", "i32", "i64", "int", "never",
  "nomem", "opaque", "rune", "size", "str", "u8", "u16", "u32", "u64",
  "uint", "uintptr", "valist", "void",
]);

const C3_KEYWORDS = new Set([
  "alias", "asm", "assert", "attrdef", "bitstruct", "break", "case", "catch",
  "const", "continue", "def", "default", "defer", "distinct", "do", "else",
  "enum", "extern", "false", "fault", "faultdef", "fn", "for", "foreach",
  "foreach_r", "if", "import", "inline", "interface", "macro", "module",
  "nextcase", "null", "return", "static", "struct", "switch", "tlocal",
  "true", "try", "typedef", "union", "var", "while",
]);

const C3_TYPES = new Set([
  "any", "anyfault", "bfloat16", "bool", "char", "double", "DString", "float",
  "float16", "float128", "ichar", "int", "int128", "iptr", "isz", "long",
  "short", "String", "typeid", "uint", "uint128", "ulong", "uptr", "ushort",
  "usz", "void", "WString", "ZString",
]);

const FORTRAN_KEYWORDS = new Set([
  "abstract", "allocatable", "allocate", "assign", "associate", "asynchronous",
  "backspace", "bind", "block", "call", "case", "close", "common", "concurrent",
  "contains", "contiguous", "continue", "cycle", "data", "deallocate", "default",
  "dimension", "do", "elemental", "else", "elseif", "elsewhere", "end", "enddo",
  "endfile", "endif", "entry", "enum", "enumerator", "equivalence", "error",
  "exit", "external", "flush", "forall", "format", "function", "generic", "go",
  "goto", "if", "implicit", "import", "in", "include", "inout", "inquire",
  "intent", "interface", "intrinsic", "is", "kind", "len", "module", "namelist",
  "none", "nullify", "only", "open", "operator", "optional", "out", "parameter",
  "pause", "pointer", "print", "private", "procedure", "program", "protected",
  "public", "pure", "read", "recursive", "result", "return", "rewind", "save",
  "select", "sequence", "stop", "submodule", "subroutine", "target", "then",
  "to", "use", "value", "volatile", "where", "while", "write",
]);

const FORTRAN_TYPES = new Set([
  "character", "class", "complex", "double", "integer", "logical", "precision",
  "real", "type", "c_int", "c_long", "c_long_long", "c_int32_t", "c_int64_t",
  "c_size_t", "c_float", "c_double", "c_bool", "c_char", "c_ptr", "c_funptr",
  "int8", "int16", "int32", "int64", "real32", "real64",
]);

const FORTRAN_INTRINSICS = new Set([
  "abs", "achar", "acos", "adjustl", "adjustr", "aimag", "aint", "all",
  "allocated", "anint", "any", "asin", "associated", "atan", "atan2", "bit_size",
  "btest", "ceiling", "char", "cmplx", "command_argument_count", "conjg", "cos",
  "cosh", "count", "cpu_time", "cshift", "date_and_time", "dble", "digits", "dim",
  "dot_product", "eoshift", "epsilon", "erf", "erfc", "exp", "exponent", "floor",
  "fraction", "gamma", "get_command", "get_command_argument",
  "get_environment_variable", "huge", "hypot", "iachar", "iand", "ibclr", "ibits",
  "ibset", "ichar", "ieor", "index", "int", "ior", "ishft", "ishftc", "isnan",
  "lbound", "leadz", "len_trim", "lge", "lgt", "lle", "llt", "log", "log10",
  "log_gamma", "logical", "matmul", "max", "maxloc", "maxval", "merge", "min",
  "minloc", "minval", "mod", "modulo", "move_alloc", "mvbits", "nearest",
  "new_line", "nint", "norm2", "not", "null", "pack", "popcnt", "poppar",
  "present", "product", "radix", "random_number", "random_seed", "range", "real",
  "repeat", "reshape", "rrspacing", "scale", "scan", "selected_int_kind",
  "selected_real_kind", "set_exponent", "shape", "shifta", "shiftl", "shiftr",
  "sign", "sin", "sinh", "size", "spacing", "spread", "sqrt", "storage_size",
  "sum", "system_clock", "tan", "tanh", "tiny", "trailz", "transfer", "transpose",
  "trim", "ubound", "unpack", "verify",
]);

// The token kinds, each rendered as the CSS class `tok-<kind>`.
export const TOKEN_KINDS = Object.freeze(["cmt", "pp", "kw", "type", "fn", "macro", "str", "esc", "num", "op"]);

const ESCAPED_STR = "str+esc";

function escapeHtml(s) {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

function span(cls, raw) {
  return `<span class="${cls}">${escapeHtml(raw)}</span>`;
}

function isAlpha(ch) {
  return (ch >= 65 && ch <= 90) || (ch >= 97 && ch <= 122);
}

function isDigit(ch) {
  return ch >= 48 && ch <= 57;
}

function isHexDigit(ch) {
  return isDigit(ch) || (ch >= 65 && ch <= 70) || (ch >= 97 && ch <= 102);
}

function isIdentStart(ch, allowDollar = false) {
  return isAlpha(ch) || ch === 95 || (allowDollar && ch === 36);
}

function isIdentPart(ch, allowDollar = false) {
  return isIdentStart(ch, allowDollar) || isDigit(ch);
}

function isQuote(ch) {
  return ch === 34 || ch === 39;
}

function isSpace(ch) {
  return ch === 32 || ch === 9 || ch === 13 || ch === 12;
}

function isAllCaps(ident) {
  if (ident.length < 2) return false;
  let hasUpper = false;
  for (let i = 0; i < ident.length; i++) {
    const c = ident.charCodeAt(i);
    if (c >= 65 && c <= 90) hasUpper = true;
    else if (isDigit(c) || c === 95) continue;
    else return false;
  }
  return hasUpper;
}

function isPascalType(ident) {
  if (ident.length < 2) return false;
  const first = ident.charCodeAt(0);
  if (first < 65 || first > 90) return false;
  let hasLower = false;
  for (let i = 1; i < ident.length; i++) {
    const c = ident.charCodeAt(i);
    if (c >= 97 && c <= 122) hasLower = true;
  }
  return hasLower;
}

function isFollowedByParen(src, idx) {
  const n = src.length;
  let look = idx;
  while (look < n && (src.charCodeAt(look) === 32 || src.charCodeAt(look) === 9)) {
    look++;
  }
  return look < n && src.charCodeAt(look) === 40;
}

// Whether src[i] and src[i + 1] are the char codes a and b.
function pairAt(src, i, a, b) {
  return src.charCodeAt(i) === a && src.charCodeAt(i + 1) === b;
}

function scanSpaces(src, i) {
  const n = src.length;
  while (i < n && isSpace(src.charCodeAt(i))) i++;
  return i;
}

function scanIdent(src, i, allowDollar = false) {
  const n = src.length;
  i++;
  while (i < n && isIdentPart(src.charCodeAt(i), allowDollar)) i++;
  return i;
}

function scanLineComment(src, i, allowContinuation = false) {
  const n = src.length;
  i += 2;
  while (i < n) {
    if (src.charCodeAt(i) === 10) {
      if (allowContinuation) {
        let back = i - 1;
        if (back >= 0 && src.charCodeAt(back) === 13) back--;
        if (back >= 0 && src.charCodeAt(back) === 92) {
          i++;
          continue;
        }
      }
      break;
    }
    i++;
  }
  return i;
}

function scanToLineEnd(src, i) {
  const n = src.length;
  while (i < n && src.charCodeAt(i) !== 10) i++;
  return i;
}

function scanNestedBlockComment(src, i, openA, openB, closeA, closeB, nestable) {
  const n = src.length;
  i += 2;
  let depth = 1;
  while (i < n && depth > 0) {
    const a = src.charCodeAt(i);
    const b = i + 1 < n ? src.charCodeAt(i + 1) : 0;
    if (nestable && a === openA && b === openB) {
      depth++;
      i += 2;
    } else if (a === closeA && b === closeB) {
      depth--;
      i += 2;
    } else {
      i++;
    }
  }
  return i;
}

function scanQuotedEscaped(src, start, quote, allowMultiline = false) {
  const n = src.length;
  let i = start;
  while (i < n) {
    const c = src.charCodeAt(i);
    if (c === 92 /* \ */) {
      i = Math.min(i + 2, n);
      continue;
    }
    if (c === quote) {
      return i + 1;
    }
    if (!allowMultiline && c === 10) {
      return i;
    }
    i++;
  }
  return i;
}

// A run of the operator characters `ops` from src[i], ending before a
// position where `stop(src, k)` holds.
function scanOps(src, i, ops, stop) {
  const n = src.length;
  i++;
  while (i < n && ops.includes(src[i]) && !stop(src, i)) i++;
  return i;
}

function startsOneOf(...prefixes) {
  return (src, i) => prefixes.some((p) => src.startsWith(p, i));
}

const C_OP_CHARS = "+-*/%&|^~!=<>?:";

// Reports the string literal src[start, end) as plain runs and escape
// sequences, in order.
function scanStringEscapes(src, start, end, onPlain, onEsc) {
  let i = start;
  let chunkStart = i;
  while (i < end) {
    if (src.charCodeAt(i) === 92 /* \ */ && i + 1 < end) {
      if (i > chunkStart) onPlain(chunkStart, i);
      let escEnd = i + 2;
      const next = src.charCodeAt(i + 1);
      if (next === 120 /* x */) {
        while (escEnd < end && isHexDigit(src.charCodeAt(escEnd))) escEnd++;
      } else if (next >= 48 && next <= 55 /* 0-7 */) {
        let count = 1;
        while (escEnd < end && count < 3) {
          const d = src.charCodeAt(escEnd);
          if (d >= 48 && d <= 55) {
            escEnd++;
            count++;
          } else {
            break;
          }
        }
      } else if (next === 117 /* u */ && escEnd < end && src.charCodeAt(escEnd) === 123 /* { */) {
        let j = escEnd + 1;
        while (j < end && isHexDigit(src.charCodeAt(j))) j++;
        if (j > escEnd + 1 && j < end && src.charCodeAt(j) === 125 /* } */) {
          escEnd = j + 1;
        }
      } else if (next === 117 /* u */ || next === 85 /* U */) {
        const want = next === 117 ? 4 : 8;
        let count = 0;
        while (escEnd < end && count < want && isHexDigit(src.charCodeAt(escEnd))) {
          escEnd++;
          count++;
        }
      }
      onEsc(i, escEnd);
      i = escEnd;
      chunkStart = i;
    } else {
      i++;
    }
  }
  if (end > chunkStart) onPlain(chunkStart, end);
}

function scanCommonNumber(src, i, sepCode, allowOctalPrefix = false) {
  const n = src.length;
  const ch = src.charCodeAt(i);
  const next = i + 1 < n ? src.charCodeAt(i + 1) : 0;

  if (ch === 48 && (next === 120 || next === 88 /* 0x */)) {
    i += 2;
    while (i < n) {
      const c = src.charCodeAt(i);
      if (isHexDigit(c) || (c === sepCode && i + 1 < n && isHexDigit(src.charCodeAt(i + 1)))) {
        i++;
      } else if (c === 46 && (i + 1 >= n || src.charCodeAt(i + 1) !== 46)) {
        i++;
      } else if ((c === 112 || c === 80) && i + 1 < n) {
        i++;
        if (i < n && (src.charCodeAt(i) === 43 || src.charCodeAt(i) === 45)) i++;
      } else {
        break;
      }
    }
  } else if (ch === 48 && (next === 98 || next === 66 /* 0b */)) {
    i += 2;
    while (i < n) {
      const c = src.charCodeAt(i);
      if (c === 48 || c === 49 || (c === sepCode && i + 1 < n && (src.charCodeAt(i + 1) === 48 || src.charCodeAt(i + 1) === 49))) {
        i++;
      } else {
        break;
      }
    }
  } else if (allowOctalPrefix && ch === 48 && (next === 111 || next === 79 /* 0o */)) {
    i += 2;
    while (i < n) {
      const c = src.charCodeAt(i);
      if ((c >= 48 && c <= 55) || (c === sepCode && i + 1 < n && src.charCodeAt(i + 1) >= 48 && src.charCodeAt(i + 1) <= 55)) {
        i++;
      } else {
        break;
      }
    }
  } else {
    i++;
    while (i < n) {
      const c = src.charCodeAt(i);
      if (isDigit(c) || (c === sepCode && i + 1 < n && isDigit(src.charCodeAt(i + 1)))) {
        i++;
      } else if (c === 46 && (i + 1 >= n || src.charCodeAt(i + 1) !== 46)) {
        i++;
      } else if (c === 101 || c === 69) {
        i++;
        if (i < n && (src.charCodeAt(i) === 43 || src.charCodeAt(i) === 45)) i++;
      } else {
        break;
      }
    }
  }
  while (i < n && isIdentPart(src.charCodeAt(i))) i++;
  return i;
}

function classifyC(word, src, end) {
  if (C_KEYWORDS.has(word)) return "kw";
  if (C_TYPES.has(word) || (word.length > 2 && word.endsWith("_t") && !word.startsWith("__"))) return "type";
  if (C_MACROS.has(word)) return "macro";
  if (word.startsWith("__builtin_") || C_SEH_INTRINSICS.has(word) || isFollowedByParen(src, end)) return "fn";
  return isAllCaps(word) ? "macro" : null;
}

function scanC(src, emit) {
  const n = src.length;
  const opStop = startsOneOf("//", "/*");
  let i = 0;
  let atLineStart = true;
  let expectIncludeArg = false;
  let expectMacroName = false;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10) {
      i++;
      atLineStart = true;
      expectIncludeArg = false;
      expectMacroName = false;
      continue;
    }

    if (isSpace(ch)) {
      i = scanSpaces(src, i);
      continue;
    }

    if (pairAt(src, i, 47, 47) || pairAt(src, i, 47, 42)) {
      i = pairAt(src, i, 47, 47)
        ? scanLineComment(src, i, true)
        : scanNestedBlockComment(src, i, 47, 42, 42, 47, false);
      emit("cmt", start, i);
      atLineStart = false;
      continue;
    }

    if (atLineStart && ch === 35 /* # */) {
      i = scanSpaces(src, i + 1);
      const dirStart = i;
      while (i < n && isIdentPart(src.charCodeAt(i))) i++;
      const dirName = src.slice(dirStart, i);
      emit("pp", start, i);
      atLineStart = false;
      expectIncludeArg = dirName === "include" || dirName === "include_next" || dirName === "embed";
      expectMacroName = dirName === "define" || dirName === "undef" || dirName === "ifdef" || dirName === "ifndef";
      continue;
    }

    atLineStart = false;

    if (expectIncludeArg && ch === 60 /* < */) {
      i++;
      while (i < n && src.charCodeAt(i) !== 62 && src.charCodeAt(i) !== 10) i++;
      if (i < n && src.charCodeAt(i) === 62) i++;
      emit("str", start, i);
      expectIncludeArg = false;
      continue;
    }

    // L"", u"", U"", u8"" and their character forms.
    let litPrefixLen = 0;
    if ((ch === 76 || ch === 117 || ch === 85) && isQuote(src.charCodeAt(i + 1))) {
      litPrefixLen = 1;
    } else if (ch === 117 && src.charCodeAt(i + 1) === 56 && isQuote(src.charCodeAt(i + 2))) {
      litPrefixLen = 2;
    }

    if (isQuote(ch) || litPrefixLen > 0) {
      const quote = src.charCodeAt(i + litPrefixLen);
      i = scanQuotedEscaped(src, i + litPrefixLen + 1, quote, false);
      emit(ESCAPED_STR, start, i);
      expectIncludeArg = false;
      continue;
    }

    if (isDigit(ch) || (ch === 46 && isDigit(src.charCodeAt(i + 1)))) {
      i = scanCommonNumber(src, i, 39 /* ' */, false);
      emit("num", start, i);
      continue;
    }

    if (isIdentStart(ch, true)) {
      i = scanIdent(src, i, true);
      if (expectMacroName) {
        expectMacroName = false;
        emit("macro", start, i);
      } else {
        emit(classifyC(src.slice(start, i), src, i), start, i);
      }
      continue;
    }

    if (C_OP_CHARS.includes(src[i])) {
      i = scanOps(src, i, C_OP_CHARS, opStop);
      emit("op", start, i);
      continue;
    }

    i++;
  }
}

function classifyModula2(word, src, end) {
  if (M2_KEYWORDS.has(word)) return "kw";
  if (M2_TYPES.has(word)) return "type";
  if (M2_CONSTS.has(word)) return "macro";
  if (M2_BUILTINS.has(word) || isFollowedByParen(src, end)) return "fn";
  return isAllCaps(word) ? "macro" : null;
}

// Modula-2 numbers: hex (0FFH), octal (177B), character code (12C), and
// decimal or real (1.5E-3).
function scanModula2Number(src, i) {
  const n = src.length;
  let hexEnd = i;
  while (hexEnd < n && isHexDigit(src.charCodeAt(hexEnd))) hexEnd++;
  let octEnd = i;
  while (octEnd < n && src.charCodeAt(octEnd) >= 48 && src.charCodeAt(octEnd) <= 55) octEnd++;

  if (hexEnd < n && src.charCodeAt(hexEnd) === 72 /* H */) return hexEnd + 1;
  if (octEnd > i && (src.charCodeAt(octEnd) === 66 /* B */ || src.charCodeAt(octEnd) === 67 /* C */)) {
    return octEnd + 1;
  }
  while (i < n && isDigit(src.charCodeAt(i))) i++;
  if (i < n && src.charCodeAt(i) === 46 && (i + 1 >= n || src.charCodeAt(i + 1) !== 46)) {
    i++;
    while (i < n && isDigit(src.charCodeAt(i))) i++;
  }
  if (i < n && (src.charCodeAt(i) === 69 || src.charCodeAt(i) === 101)) {
    i++;
    if (i < n && (src.charCodeAt(i) === 43 || src.charCodeAt(i) === 45)) i++;
    while (i < n && isDigit(src.charCodeAt(i))) i++;
  }
  return i;
}

function scanModula2(src, emit) {
  const n = src.length;
  const ops = ":+-*/=<>#^&~";
  const opStop = startsOneOf("<*");
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10 || isSpace(ch)) {
      i++;
      continue;
    }

    // (* ... *) nests; an ISO pragma <* ... *> does not.
    if (pairAt(src, i, 40, 42)) {
      i = scanNestedBlockComment(src, i, 40, 42, 42, 41, true);
      emit("cmt", start, i);
      continue;
    }
    if (pairAt(src, i, 60, 42)) {
      i = scanNestedBlockComment(src, i, 60, 42, 42, 62, false);
      emit("pp", start, i);
      continue;
    }

    // '...' or "...", without escapes.
    if (ch === 34 || ch === 39) {
      i++;
      while (i < n && src.charCodeAt(i) !== ch && src.charCodeAt(i) !== 10) i++;
      if (i < n && src.charCodeAt(i) === ch) i++;
      emit("str", start, i);
      continue;
    }

    if (isDigit(ch)) {
      i = scanModula2Number(src, i);
      emit("num", start, i);
      continue;
    }

    if (isIdentStart(ch, false)) {
      i = scanIdent(src, i);
      emit(classifyModula2(src.slice(start, i), src, i), start, i);
      continue;
    }

    if (pairAt(src, i, 46, 46)) {
      i += 2;
      emit("op", start, i);
      continue;
    }

    if (ops.includes(src[i])) {
      i = scanOps(src, i, ops, opStop);
      emit("op", start, i);
      continue;
    }

    i++;
  }
}

function classifyHare(word, src, end) {
  if (word === "size" && isFollowedByParen(src, end)) return "kw";
  if (HARE_KEYWORDS.has(word)) return "kw";
  if (HARE_TYPES.has(word)) return "type";
  if (isFollowedByParen(src, end)) return "fn";
  return isAllCaps(word) ? "macro" : null;
}

function scanDots(src, i) {
  const n = src.length;
  while (i < n && src.charCodeAt(i) === 46) i++;
  return i;
}

function scanHare(src, emit) {
  const n = src.length;
  const opStop = startsOneOf("//");
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10 || isSpace(ch)) {
      i++;
      continue;
    }

    if (pairAt(src, i, 47, 47)) {
      i = scanLineComment(src, i, false);
      emit("cmt", start, i);
      continue;
    }

    // Attributes: @packed, @symbol, @offset, @init, @fini, @test, ...
    if (ch === 64 /* @ */ && isIdentStart(src.charCodeAt(i + 1))) {
      i = scanIdent(src, i + 1);
      emit("pp", start, i);
      continue;
    }

    // Raw string `...`: multi-line, no escapes.
    if (ch === 96 /* ` */) {
      i++;
      while (i < n && src.charCodeAt(i) !== 96) i++;
      if (i < n) i++;
      emit("str", start, i);
      continue;
    }

    if (ch === 34 || ch === 39) {
      i = scanQuotedEscaped(src, i + 1, ch, false);
      emit(ESCAPED_STR, start, i);
      continue;
    }

    if (isDigit(ch)) {
      i = scanCommonNumber(src, i, 95 /* _ */, true);
      emit("num", start, i);
      continue;
    }

    if (isIdentStart(ch, false)) {
      i = scanIdent(src, i);
      emit(classifyHare(src.slice(start, i), src, i), start, i);
      continue;
    }

    if (pairAt(src, i, 46, 46)) {
      i = scanDots(src, i);
      emit("op", start, i);
      continue;
    }

    if (C_OP_CHARS.includes(src[i])) {
      i = scanOps(src, i, C_OP_CHARS, opStop);
      emit("op", start, i);
      continue;
    }

    i++;
  }
}

function classifyC3(word, src, end) {
  if (C3_KEYWORDS.has(word)) return "kw";
  if (C3_TYPES.has(word)) return "type";
  if (isFollowedByParen(src, end)) return "fn";
  if (isAllCaps(word)) return "macro";
  return isPascalType(word) ? "type" : null;
}

function scanC3(src, emit) {
  const n = src.length;
  const opStop = startsOneOf("//", "/*", "<*");
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10 || isSpace(ch)) {
      i++;
      continue;
    }

    // // ..., /* ... */ (nesting), and the contract comment <* ... *>.
    if (pairAt(src, i, 47, 47)) {
      i = scanLineComment(src, i, false);
      emit("cmt", start, i);
      continue;
    }
    if (pairAt(src, i, 47, 42)) {
      i = scanNestedBlockComment(src, i, 47, 42, 42, 47, true);
      emit("cmt", start, i);
      continue;
    }
    if (pairAt(src, i, 60, 42)) {
      i = scanNestedBlockComment(src, i, 60, 42, 42, 62, false);
      emit("cmt", start, i);
      continue;
    }

    // Compile-time names ($if, $sizeof, $$LINE) and attributes (@inline).
    if (ch === 36 /* $ */ || ch === 64 /* @ */) {
      let identAt = i + 1;
      if (ch === 36 && src.charCodeAt(identAt) === 36) identAt++;
      if (isIdentStart(src.charCodeAt(identAt))) {
        i = scanIdent(src, identAt);
        emit("pp", start, i);
        continue;
      }
    }

    // Raw string `...`; a doubled `` is a literal backtick.
    if (ch === 96 /* ` */) {
      i++;
      while (i < n) {
        if (src.charCodeAt(i) === 96) {
          i++;
          if (i < n && src.charCodeAt(i) === 96) {
            i++;
            continue;
          }
          break;
        }
        i++;
      }
      emit("str", start, i);
      continue;
    }

    // Byte arrays: x'...', x"...", b64'...', b64"...".
    let bytePrefix = 0;
    if (ch === 120 /* x */ && isQuote(src.charCodeAt(i + 1))) {
      bytePrefix = 1;
    } else if (ch === 98 /* b */ && src.startsWith("b64", i) && isQuote(src.charCodeAt(i + 3))) {
      bytePrefix = 3;
    }
    if (bytePrefix > 0) {
      const quote = src.charCodeAt(i + bytePrefix);
      i += bytePrefix + 1;
      while (i < n && src.charCodeAt(i) !== quote) i++;
      if (i < n) i++;
      emit("str", start, i);
      continue;
    }

    if (isQuote(ch)) {
      i = scanQuotedEscaped(src, i + 1, ch, false);
      emit(ESCAPED_STR, start, i);
      continue;
    }

    if (isDigit(ch) || (ch === 46 && isDigit(src.charCodeAt(i + 1)))) {
      i = scanCommonNumber(src, i, 95 /* _ */, true);
      emit("num", start, i);
      continue;
    }

    if (isIdentStart(ch, false)) {
      i = scanIdent(src, i);
      emit(classifyC3(src.slice(start, i), src, i), start, i);
      continue;
    }

    if (pairAt(src, i, 46, 46)) {
      i = scanDots(src, i);
      emit("op", start, i);
      continue;
    }

    if (C_OP_CHARS.includes(src[i])) {
      i = scanOps(src, i, C_OP_CHARS, opStop);
      emit("op", start, i);
      continue;
    }

    i++;
  }
}

const AARCH64_REG_RE =
  /^(?:[xwvqdsbh](?:[12]?\d|3[01])|sp|wsp|lr|fp|xzr|wzr|pc)(?:\.(?:[1248]?[bhsd]|16b|2d))?$/i;

function isAsmImmediateAt(src, i) {
  const n = src.length;
  let p = i + 1;
  if (p >= n) return false;
  const c = src.charCodeAt(p);
  if (c === 45 || c === 43) p++;
  return p < n && isDigit(src.charCodeAt(p));
}

function scanAsm(src, emit) {
  const n = src.length;
  let i = 0;
  let atStmtStart = true;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10) {
      i++;
      atStmtStart = true;
      continue;
    }

    if (isSpace(ch)) {
      i = scanSpaces(src, i);
      continue;
    }

    // // ..., ; ..., and # ... unless it is an AArch64 immediate (#42, #-1, #0x10).
    const hashComment = ch === 35 /* # */ && (atStmtStart || !isAsmImmediateAt(src, i));
    if (pairAt(src, i, 47, 47) || ch === 59 /* ; */ || hashComment) {
      i = scanToLineEnd(src, i);
      emit("cmt", start, i);
      continue;
    }

    if (pairAt(src, i, 47, 42)) {
      i = scanNestedBlockComment(src, i, 47, 42, 42, 47, false);
      emit("cmt", start, i);
      continue;
    }

    if (ch === 34 || ch === 39) {
      i = scanQuotedEscaped(src, i + 1, ch, false);
      emit(ESCAPED_STR, start, i);
      atStmtStart = false;
      continue;
    }

    // x86-64 registers: %rax, %xmm0, %rip, ...
    if (ch === 37 /* % */ && isIdentPart(src.charCodeAt(i + 1))) {
      i = scanIdent(src, i + 1);
      emit("type", start, i);
      atStmtStart = false;
      continue;
    }

    // Immediates: $0x10, $-4, #42, #-16, #0xff.
    if ((ch === 36 /* $ */ || ch === 35 /* # */) && isAsmImmediateAt(src, i)) {
      i++;
      if (src.charCodeAt(i) === 45 || src.charCodeAt(i) === 43) i++;
      i = scanCommonNumber(src, i, 0, false);
      emit("num", start, i);
      atStmtStart = false;
      continue;
    }

    // Directives (.text, .globl) and local labels (.LBB0_1:).
    if (ch === 46 /* . */ && isIdentStart(src.charCodeAt(i + 1))) {
      i += 2;
      while (i < n && (isIdentPart(src.charCodeAt(i)) || src.charCodeAt(i) === 46)) i++;
      const label = src.charCodeAt(i) === 58 /* : */;
      if (label) i++;
      emit(label ? "fn" : "pp", start, i);
      atStmtStart = label;
      continue;
    }

    // Numbers, and numeric local labels (`1:`).
    if (isDigit(ch)) {
      i = scanCommonNumber(src, i, 0, false);
      const label = src.charCodeAt(i) === 58 /* : */;
      if (label) i++;
      emit(label ? "fn" : "num", start, i);
      atStmtStart = label;
      continue;
    }

    // Labels (`foo:`), mnemonics at a statement start, AArch64 registers, symbols.
    if (isIdentStart(ch, false)) {
      i++;
      while (i < n && (isIdentPart(src.charCodeAt(i), false) || src.charCodeAt(i) === 46)) i++;
      const word = src.slice(start, i);
      if (src.charCodeAt(i) === 58 /* : */) {
        i++;
        emit("fn", start, i);
        atStmtStart = true;
      } else if (atStmtStart) {
        emit("kw", start, i);
        atStmtStart = false;
      } else if (AARCH64_REG_RE.test(word)) {
        emit("type", start, i);
      } else {
        emit(isAllCaps(word) ? "macro" : null, start, i);
      }
      continue;
    }

    if ("+-*/%&|^~!=<>@".includes(src[i])) {
      i++;
      emit("op", start, i);
      atStmtStart = false;
      continue;
    }

    i++;
  }
}

const ZIG_KEYWORDS = new Set([
  "addrspace", "align", "allowzero", "and", "asm", "break",
  "callconv", "catch", "comptime", "const", "continue", "defer", "else", "enum",
  "errdefer", "error", "export", "extern", "false", "fn", "for", "if", "inline",
  "linksection", "noalias", "noinline", "nosuspend", "null", "opaque", "or",
  "orelse", "packed", "pub", "resume", "return", "struct", "suspend", "switch",
  "test", "threadlocal", "true", "try", "undefined", "union", "unreachable",
  "var", "volatile", "while",
]);

const ZIG_TYPES = new Set([
  "void", "bool", "noreturn", "type", "anytype", "anyerror", "anyopaque", "anyframe",
  "comptime_int", "comptime_float", "isize", "usize",
  "c_char", "c_short", "c_ushort", "c_int", "c_uint", "c_long", "c_ulong",
  "c_longlong", "c_ulonglong", "c_longdouble",
  "f16", "f32", "f64", "f80", "f128",
]);

function isZigIntType(word) {
  if (word.length < 2) return false;
  const first = word.charCodeAt(0);
  if (first !== 105 /* i */ && first !== 117 /* u */) return false;
  if (word.length > 6) return false;
  if (word.length > 2 && word.charCodeAt(1) === 48 /* 0 */) return false;
  let bits = 0;
  for (let k = 1; k < word.length; k++) {
    const c = word.charCodeAt(k);
    if (c < 48 || c > 57) return false;
    bits = bits * 10 + (c - 48);
  }
  return bits <= 65535;
}

function classifyZig(word, src, end) {
  if (ZIG_KEYWORDS.has(word)) return "kw";
  if (ZIG_TYPES.has(word) || isZigIntType(word)) return "type";
  if (isFollowedByParen(src, end)) return "fn";
  if (isAllCaps(word)) return "macro";
  return isPascalType(word) ? "type" : null;
}

function scanZig(src, emit) {
  const n = src.length;
  const opStop = startsOneOf("//");
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10 || isSpace(ch)) {
      i++;
      continue;
    }

    if (pairAt(src, i, 47, 47)) {
      i = scanLineComment(src, i, false);
      emit("cmt", start, i);
      continue;
    }

    // A line of a multiline string: \\ ...
    if (pairAt(src, i, 92, 92)) {
      i = scanToLineEnd(src, i);
      emit("str", start, i);
      continue;
    }

    // Builtins (@import, @intCast) and quoted identifiers (@"name").
    if (ch === 64 /* @ */ && isIdentStart(src.charCodeAt(i + 1), false)) {
      i = scanIdent(src, i + 1);
      emit("pp", start, i);
      continue;
    }
    if (pairAt(src, i, 64, 34)) {
      i = scanQuotedEscaped(src, i + 2, 34, false);
      emit("str", start, i);
      continue;
    }

    if (isQuote(ch)) {
      i = scanQuotedEscaped(src, i + 1, ch, false);
      emit(ESCAPED_STR, start, i);
      continue;
    }

    if (isDigit(ch)) {
      i = scanCommonNumber(src, i, 95 /* _ */, true);
      emit("num", start, i);
      continue;
    }

    if (isIdentStart(ch, false)) {
      i = scanIdent(src, i);
      emit(classifyZig(src.slice(start, i), src, i), start, i);
      continue;
    }

    if (pairAt(src, i, 46, 46)) {
      i = scanDots(src, i);
      emit("op", start, i);
      continue;
    }

    if (C_OP_CHARS.includes(src[i])) {
      i = scanOps(src, i, C_OP_CHARS, opStop);
      emit("op", start, i);
      continue;
    }

    i++;
  }
}

function classifyFortran(word, src, end) {
  const lo = word.toLowerCase();
  if (FORTRAN_KEYWORDS.has(lo)) return "kw";
  if (FORTRAN_TYPES.has(lo)) return "type";
  if (FORTRAN_INTRINSICS.has(lo) && isFollowedByParen(src, end)) return "fn";
  return isAllCaps(word) ? "macro" : null;
}

// Integers and reals with an e or d exponent and an optional _kind suffix.
function scanFortranNumber(src, i) {
  const n = src.length;
  while (i < n && isDigit(src.charCodeAt(i))) i++;
  if (i < n && src.charCodeAt(i) === 46) {
    // The dot of a dot operator, as in `1.eq.2`, is not the number's.
    let k = i + 1;
    while (k < n && isAlpha(src.charCodeAt(k))) k++;
    const isDotOp = k > i + 1 && k < n && src.charCodeAt(k) === 46;
    if (!isDotOp) {
      i++;
      while (i < n && isDigit(src.charCodeAt(i))) i++;
    }
  }
  if (i < n) {
    const ec = src.charCodeAt(i);
    if (ec === 101 || ec === 69 || ec === 100 || ec === 68) {
      let e = i + 1;
      if (e < n && (src.charCodeAt(e) === 43 || src.charCodeAt(e) === 45)) e++;
      if (e < n && isDigit(src.charCodeAt(e))) {
        i = e + 1;
        while (i < n && isDigit(src.charCodeAt(i))) i++;
      }
    }
  }
  if (src.charCodeAt(i) === 95 /* _ */ && isIdentPart(src.charCodeAt(i + 1))) {
    i = scanIdent(src, i + 1);
  }
  return i;
}

function scanFortran(src, emit) {
  const n = src.length;
  let i = 0;
  let atLineStart = true;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10) {
      i++;
      atLineStart = true;
      continue;
    }

    if (isSpace(ch)) {
      i = scanSpaces(src, i);
      continue;
    }

    if (ch === 35 /* # */ && atLineStart) {
      i = scanToLineEnd(src, i);
      emit("pp", start, i);
      atLineStart = false;
      continue;
    }

    atLineStart = false;

    if (ch === 33 /* ! */) {
      i = scanToLineEnd(src, i);
      emit("cmt", start, i);
      continue;
    }

    // '...' or "..."; a doubled quote is a quote character.
    if (isQuote(ch)) {
      i++;
      while (i < n && src.charCodeAt(i) !== 10) {
        if (src.charCodeAt(i) === ch) {
          i++;
          if (i < n && src.charCodeAt(i) === ch) {
            i++;
            continue;
          }
          break;
        }
        i++;
      }
      emit("str", start, i);
      continue;
    }

    // .true. and .false., and dot operators (.and., .eq., ...).
    if (ch === 46 /* . */ && isAlpha(src.charCodeAt(i + 1))) {
      let j = i + 1;
      while (j < n && isAlpha(src.charCodeAt(j))) j++;
      if (src.charCodeAt(j) === 46) {
        const lo = src.slice(i, j + 1).toLowerCase();
        i = j + 1;
        emit(lo === ".true." || lo === ".false." ? "kw" : "op", start, i);
        continue;
      }
    }

    if (isDigit(ch) || (ch === 46 && isDigit(src.charCodeAt(i + 1)))) {
      i = scanFortranNumber(src, i);
      emit("num", start, i);
      continue;
    }

    // Keywords, types and intrinsics, without regard to case.
    if (isIdentStart(ch, false)) {
      i = scanIdent(src, i);
      emit(classifyFortran(src.slice(start, i), src, i), start, i);
      continue;
    }

    if ("+-*/=<>:%".includes(src[i])) {
      const pair = src.slice(i, i + 2);
      i += ["::", "==", "=>", "/=", "//", "**", "<=", ">="].includes(pair) ? 2 : 1;
      emit("op", start, i);
      continue;
    }

    i++;
  }
}

// Fixed-form source, as badc reads it: a `C`, `c`, `*`, `!`, `d` or `D` in
// column 1 makes the line a comment, as does a `!` first anywhere but in
// column 6; otherwise columns 1-5 hold the label,
// column 6 the continuation mark, and columns 7-72 the statement, past which
// the line is ignored. A tab in columns 1-6 starts the statement after it,
// and a digit 1-9 right after the tab marks a continuation.
function scanFortranFixed(src, emit) {
  const n = src.length;
  let line = 0;
  while (line < n) {
    let end = src.indexOf("\n", line);
    if (end < 0) end = n;
    const text = end > line && src.charCodeAt(end - 1) === 13 ? end - 1 : end;
    const first = src[line];
    let lead = line;
    while (lead < text && (src[lead] === " " || src[lead] === "\t")) lead++;
    if (lead === text) {
      // A blank line.
    } else if ("cC*!dD".includes(first)) {
      emit("cmt", line, text);
    } else if (src[lead] === "!" && lead !== line + 5) {
      emit("cmt", lead, text);
    } else if (first === "#") {
      emit("pp", line, text);
    } else {
      const head = src.slice(line, Math.min(line + 6, text));
      const tab = head.indexOf("\t");
      let code;
      if (tab >= 0) {
        code = line + tab + 1;
        if (code < text && "123456789".includes(src[code])) emit("op", code, ++code);
        scanFortranField(src, line, line + tab, emit);
        scanFortranField(src, code, text, emit);
      } else {
        code = Math.min(line + 6, text);
        const stop = Math.min(line + 72, text);
        scanFortranField(src, line, Math.min(line + 5, text), emit);
        const mark = line + 5;
        if (mark < text && src[mark] !== " " && src[mark] !== "0") emit("op", mark, mark + 1);
        scanFortranField(src, code, stop, emit);
        if (stop < text) emit("cmt", stop, text);
      }
    }
    line = end + 1;
  }
}

// The free-form tokens of `src[start, end)`, at their offsets in `src`.
function scanFortranField(src, start, end, emit) {
  if (start >= end) return;
  scanFortran(src.slice(start, end), (kind, s, e) => emit(kind, s + start, e + start));
}

const RUST_KEYWORDS = new Set([
  "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else",
  "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop",
  "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self",
  "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
  "where", "while",
]);

const RUST_TYPES = new Set([
  "bool", "char", "str", "f16", "f32", "f64", "f128",
  "i8", "i16", "i32", "i64", "i128", "isize",
  "u8", "u16", "u32", "u64", "u128", "usize",
]);

// The start of a string, or of a byte: the group is the `#`s of a raw one.
const RUST_STRING = /(?:br|cr|r)(#*)"|[bc]?"|b'/y;
// A `.` belongs to the number unless a field, a method, or a range follows.
const RUST_NUMBER =
  /(?:0x[\da-f_]+|0b[01_]+|0o[0-7_]+|\d[\d_]*(?:\.(?![._a-z])[\d_]*)?(?:e[+-]?_*\d[\d_]*)?)\w*/iy;

function matchAt(re, src, i) {
  re.lastIndex = i;
  return re.exec(src);
}

function classifyRust(word, src, end) {
  if (RUST_KEYWORDS.has(word)) return "kw";
  if (RUST_TYPES.has(word) || isPascalType(word)) return "type";
  if (isFollowedByParen(src, end) || src.startsWith("::<", end)) return "fn";
  return isAllCaps(word) ? "macro" : null;
}

// What follows the quote at src[i]: a character, or the name of a lifetime.
function scanRustQuote(src, i, emit) {
  const next = src.charCodeAt(i + 1);
  const width = src.codePointAt(i + 1) > 0xffff ? 2 : 1;
  if (next === 92 /* \ */ || src.charCodeAt(i + 1 + width) === 39) {
    const end = scanQuotedEscaped(src, i + 1, 39, false);
    emit(ESCAPED_STR, i, end);
    return end;
  }
  if (!isIdentStart(next)) return i + 1;
  const end = scanIdent(src, i + 1);
  emit("macro", i, end);
  return end;
}

function scanRust(src, emit) {
  const n = src.length;
  const opStop = startsOneOf("//", "/*");
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);
    const start = i;

    if (ch === 10 || isSpace(ch)) {
      i++;
      continue;
    }

    if (pairAt(src, i, 47, 47) || pairAt(src, i, 47, 42)) {
      const isLine = src.charCodeAt(i + 1) === 47;
      i = isLine ? scanLineComment(src, i) : scanNestedBlockComment(src, i, 47, 42, 42, 47, true);
      emit("cmt", start, i);
      continue;
    }

    // The start of an attribute, #[name or #![name.
    if (pairAt(src, i, 35, 91) || (pairAt(src, i, 35, 33) && src.charCodeAt(i + 2) === 91)) {
      i = src.indexOf("[", i) + 1;
      while (isIdentStart(src.charCodeAt(i)) || pairAt(src, i, 58, 58)) {
        i = isIdentStart(src.charCodeAt(i)) ? scanIdent(src, i) : i + 2;
      }
      emit("pp", start, i);
      continue;
    }

    const string = ch === 34 || ch === 98 || ch === 99 || ch === 114 ? matchAt(RUST_STRING, src, i) : null;
    if (string && string[1] !== undefined) {
      const close = src.indexOf(`"${string[1]}`, i + string[0].length);
      i = close < 0 ? n : close + 1 + string[1].length;
      emit("str", start, i);
      continue;
    }
    if (string) {
      const quote = string[0].charCodeAt(string[0].length - 1);
      i = scanQuotedEscaped(src, i + string[0].length, quote, quote === 34);
      emit(ESCAPED_STR, start, i);
      continue;
    }

    if (ch === 39) {
      i = scanRustQuote(src, i, emit);
      continue;
    }

    if (isDigit(ch)) {
      i += matchAt(RUST_NUMBER, src, i)[0].length;
      emit("num", start, i);
      continue;
    }

    // A name, r#name, or $name of a macro.
    const raw = pairAt(src, i, 114, 35) && isIdentStart(src.charCodeAt(i + 2));
    if (raw || isIdentStart(ch, false)) {
      i = scanIdent(src, raw ? i + 2 : i);
      const isMacro = src.charCodeAt(i) === 33 && src.charCodeAt(i + 1) !== 61;
      if (isMacro) emit("macro", start, ++i);
      else emit(raw ? null : classifyRust(src.slice(start, i), src, i), start, i);
      continue;
    }
    if (ch === 36 && isIdentStart(src.charCodeAt(i + 1))) {
      i = scanIdent(src, i + 1);
      emit("macro", start, i);
      continue;
    }

    if (pairAt(src, i, 46, 46)) {
      i = scanDots(src, i);
      emit("op", start, i);
      continue;
    }

    if (C_OP_CHARS.includes(src[i])) {
      i = scanOps(src, i, C_OP_CHARS, opStop);
      emit("op", start, i);
      continue;
    }

    i++;
  }
}

const SCANNERS = {
  c: scanC,
  hare: scanHare,
  modula2: scanModula2,
  c3: scanC3,
  zig: scanZig,
  fortran: scanFortran,
  rust: scanRust,
  asm: scanAsm,
};

// Whether badc reads `filename` as fixed-form Fortran.
export function isFixedFormFortran(filename) {
  return /\.(?:f|for|f77|ftn)$/i.test(filename || "");
}

function scannerFor(lang, filename) {
  if (lang === "fortran" && isFixedFormFortran(filename)) return scanFortranFixed;
  return Object.hasOwn(SCANNERS, lang) ? SCANNERS[lang] : scanC;
}

function renderHtml(scan, src) {
  let out = "";
  let pos = 0;
  const plain = (start, end) => {
    out += escapeHtml(src.slice(start, end));
  };
  const esc = (start, end) => {
    out += span("tok-esc", src.slice(start, end));
  };
  scan(src, (kind, start, end) => {
    if (kind === null) return;
    plain(pos, start);
    pos = end;
    if (kind === ESCAPED_STR) {
      out += '<span class="tok-str">';
      scanStringEscapes(src, start, end, plain, esc);
      out += "</span>";
    } else {
      out += span(`tok-${kind}`, src.slice(start, end));
    }
  });
  plain(pos, src.length);
  // A trailing newline needs a character after it to keep the line's height.
  return src.endsWith("\n") ? `${out} ` : out;
}

export const highlightC = (src) => renderHtml(scanC, src);
export const highlightModula2 = (src) => renderHtml(scanModula2, src);
export const highlightHare = (src) => renderHtml(scanHare, src);
export const highlightC3 = (src) => renderHtml(scanC3, src);
export const highlightAsm = (src) => renderHtml(scanAsm, src);
export const highlightZig = (src) => renderHtml(scanZig, src);
export const highlightFortran = (src) => renderHtml(scanFortran, src);
export const highlightRust = (src) => renderHtml(scanRust, src);

export function highlightCode(src, lang = "c", filename = "") {
  return renderHtml(scannerFor(lang, filename), src);
}

// The tokens of `src` in `lang` (C for a language LANGUAGES does not
// name), read in the source form `filename` selects where the language has
// two: `{ kind, start, end }` with `kind` one of TOKEN_KINDS and
// `[start, end)` a nonempty range of UTF-16 code units, in ascending order
// and not overlapping. A string literal's escape sequences are `esc` tokens
// between the `str` tokens of the rest of it.
export function tokenizeCode(src, lang = "c", filename = "") {
  const tokens = [];
  const add = (kind, start, end) => {
    if (start < end) tokens.push({ kind, start, end });
  };
  const str = (start, end) => add("str", start, end);
  const esc = (start, end) => add("esc", start, end);
  scannerFor(lang, filename)(src, (kind, start, end) => {
    if (kind === ESCAPED_STR) scanStringEscapes(src, start, end, str, esc);
    else if (kind !== null) add(kind, start, end);
  });
  return tokens;
}
