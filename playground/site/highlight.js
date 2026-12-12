// Zero-dependency single-pass syntax highlighters for C, Hare, Modula-2, C3, Zig, Fortran,
// and Asm.
// Every highlighter is strictly O(n) and preserves all characters and newlines
// verbatim so an overlaid <pre> aligns pixel-for-pixel with a <textarea>.

export const LANGUAGES = {
  c: { label: "C", filename: "playground.c" },
  hare: { label: "Hare", filename: "playground.ha" },
  modula2: { label: "Modula-2", filename: "playground.mod" },
  c3: { label: "C3", filename: "playground.c3" },
  zig: { label: "Zig", filename: "playground.zig" },
  fortran: { label: "Fortran", filename: "playground.f90" },
  asm: { label: "Asm", filename: "playground.s" },
};

export function langForFilename(filename, fallback = "c") {
  if (typeof filename !== "string") return fallback;
  const lower = filename.toLowerCase();
  if (lower.endsWith(".c") || lower.endsWith(".h") || lower.endsWith(".hpp") || lower.endsWith(".inc")) {
    return "c";
  }
  if (filename.endsWith(".S") || filename.endsWith(".sx") || lower.endsWith(".s") || lower.endsWith(".asm")) {
    return "asm";
  }
  if (lower.endsWith(".ha")) return "hare";
  if (lower.endsWith(".mod") || lower.endsWith(".def") || lower.endsWith(".m2") || lower.endsWith(".mi")) {
    return "modula2";
  }
  if (lower.endsWith(".c3") || lower.endsWith(".c3i")) return "c3";
  if (lower.endsWith(".zig")) return "zig";
  if (/\.(?:f90|f95|f03|f08|f|for|f77|ftn)$/.test(lower)) return "fortran";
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

function scanSpaces(src, i) {
  const n = src.length;
  while (i < n) {
    const c = src.charCodeAt(i);
    if (c === 32 || c === 9 || c === 13 || c === 12) i++;
    else break;
  }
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

function highlightStringWithEscapes(src, start, end) {
  let out = '<span class="tok-str">';
  let i = start;
  let chunkStart = i;
  while (i < end) {
    if (src.charCodeAt(i) === 92 /* \ */ && i + 1 < end) {
      if (i > chunkStart) out += escapeHtml(src.slice(chunkStart, i));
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
      out += `<span class="tok-esc">${escapeHtml(src.slice(i, escEnd))}</span>`;
      i = escEnd;
      chunkStart = i;
    } else {
      i++;
    }
  }
  if (end > chunkStart) out += escapeHtml(src.slice(chunkStart, end));
  out += "</span>";
  return out;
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

function finalizeHtml(src, out) {
  return src.endsWith("\n") ? `${out} ` : out;
}

export function highlightC(src) {
  const n = src.length;
  let out = "";
  let i = 0;
  let atLineStart = true;
  let expectIncludeArg = false;
  let expectMacroName = false;

  while (i < n) {
    const ch = src.charCodeAt(i);

    if (ch === 10) {
      out += "\n";
      i++;
      atLineStart = true;
      expectIncludeArg = false;
      expectMacroName = false;
      continue;
    }

    if (ch === 32 || ch === 9 || ch === 13 || ch === 12) {
      const end = scanSpaces(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }

    if (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 47) {
      const end = scanLineComment(src, i, true);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      atLineStart = false;
      continue;
    }

    if (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 42) {
      const end = scanNestedBlockComment(src, i, 47, 42, 42, 47, false);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      atLineStart = false;
      continue;
    }

    if (atLineStart && ch === 35 /* # */) {
      const start = i;
      i = scanSpaces(src, i + 1);
      const dirStart = i;
      while (i < n && isIdentPart(src.charCodeAt(i))) i++;
      const dirName = src.slice(dirStart, i);
      out += span("tok-pp", src.slice(start, i));
      atLineStart = false;
      expectIncludeArg = dirName === "include" || dirName === "include_next" || dirName === "embed";
      expectMacroName = dirName === "define" || dirName === "undef" || dirName === "ifdef" || dirName === "ifndef";
      continue;
    }

    atLineStart = false;

    if (expectIncludeArg && ch === 60 /* < */) {
      const start = i;
      i++;
      while (i < n && src.charCodeAt(i) !== 62 && src.charCodeAt(i) !== 10) i++;
      if (i < n && src.charCodeAt(i) === 62) i++;
      out += span("tok-str", src.slice(start, i));
      expectIncludeArg = false;
      continue;
    }

    let litPrefixLen = 0;
    if (
      (ch === 76 || ch === 117 || ch === 85) &&
      i + 1 < n &&
      (src.charCodeAt(i + 1) === 34 || src.charCodeAt(i + 1) === 39)
    ) {
      litPrefixLen = 1;
    } else if (
      ch === 117 &&
      i + 2 < n &&
      src.charCodeAt(i + 1) === 56 &&
      (src.charCodeAt(i + 2) === 34 || src.charCodeAt(i + 2) === 39)
    ) {
      litPrefixLen = 2;
    }

    if (ch === 34 || ch === 39 || litPrefixLen > 0) {
      const quote = src.charCodeAt(i + litPrefixLen);
      const end = scanQuotedEscaped(src, i + litPrefixLen + 1, quote, false);
      out += highlightStringWithEscapes(src, i, end);
      i = end;
      expectIncludeArg = false;
      continue;
    }

    if (isDigit(ch) || (ch === 46 && i + 1 < n && isDigit(src.charCodeAt(i + 1)))) {
      const end = scanCommonNumber(src, i, 39 /* ' */, false);
      out += span("tok-num", src.slice(i, end));
      i = end;
      continue;
    }

    if (isIdentStart(ch, true)) {
      const start = i;
      i++;
      while (i < n && isIdentPart(src.charCodeAt(i), true)) i++;
      const word = src.slice(start, i);

      if (expectMacroName) {
        expectMacroName = false;
        out += span("tok-macro", word);
      } else if (C_KEYWORDS.has(word)) {
        out += span("tok-kw", word);
      } else if (C_TYPES.has(word) || (word.length > 2 && word.endsWith("_t") && !word.startsWith("__"))) {
        out += span("tok-type", word);
      } else if (C_MACROS.has(word)) {
        out += span("tok-macro", word);
      } else if (word.startsWith("__builtin_") || C_SEH_INTRINSICS.has(word) || isFollowedByParen(src, i)) {
        out += span("tok-fn", word);
      } else if (isAllCaps(word)) {
        out += span("tok-macro", word);
      } else {
        out += escapeHtml(word);
      }
      continue;
    }

    if ("+-*/%&|^~!=<>?:".includes(src[i])) {
      const start = i;
      i++;
      while (i < n && "+-*/%&|^~!=<>?:".includes(src[i])) {
        if (src.charCodeAt(i) === 47 && i + 1 < n && (src.charCodeAt(i + 1) === 47 || src.charCodeAt(i + 1) === 42)) {
          break;
        }
        i++;
      }
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    out += escapeHtml(src[i]);
    i++;
  }

  return finalizeHtml(src, out);
}

export function highlightModula2(src) {
  const n = src.length;
  let out = "";
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);

    if (ch === 10) {
      out += "\n";
      i++;
      continue;
    }

    if (ch === 32 || ch === 9 || ch === 13 || ch === 12) {
      const end = scanSpaces(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }

    // Nested Modula-2 comment: (* ... *)
    if (ch === 40 && i + 1 < n && src.charCodeAt(i + 1) === 42) {
      const end = scanNestedBlockComment(src, i, 40, 42, 42, 41, true);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      continue;
    }

    // ISO Modula-2 pragma: <* ... *>
    if (ch === 60 && i + 1 < n && src.charCodeAt(i + 1) === 42) {
      const end = scanNestedBlockComment(src, i, 60, 42, 42, 62, false);
      out += span("tok-pp", src.slice(i, end));
      i = end;
      continue;
    }

    // Modula-2 strings ('...' or "...", no backslash escaping)
    if (ch === 34 || ch === 39) {
      const start = i;
      const quote = ch;
      i++;
      while (i < n && src.charCodeAt(i) !== quote && src.charCodeAt(i) !== 10) i++;
      if (i < n && src.charCodeAt(i) === quote) i++;
      out += span("tok-str", src.slice(start, i));
      continue;
    }

    // Modula-2 numeric literals: hex (0FFH), octal (177B), char (12C), decimal/real (1.5E-3)
    if (isDigit(ch)) {
      const start = i;
      let hexEnd = i;
      while (hexEnd < n && isHexDigit(src.charCodeAt(hexEnd))) hexEnd++;
      let octEnd = i;
      while (octEnd < n && src.charCodeAt(octEnd) >= 48 && src.charCodeAt(octEnd) <= 55) octEnd++;

      if (hexEnd < n && src.charCodeAt(hexEnd) === 72 /* H */) {
        i = hexEnd + 1;
      } else if (
        octEnd > i &&
        octEnd < n &&
        (src.charCodeAt(octEnd) === 66 /* B */ || src.charCodeAt(octEnd) === 67 /* C */)
      ) {
        i = octEnd + 1;
      } else {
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
      }
      out += span("tok-num", src.slice(start, i));
      continue;
    }

    if (isIdentStart(ch, false)) {
      const start = i;
      i++;
      while (i < n && isIdentPart(src.charCodeAt(i), false)) i++;
      const word = src.slice(start, i);

      if (M2_KEYWORDS.has(word)) {
        out += span("tok-kw", word);
      } else if (M2_TYPES.has(word)) {
        out += span("tok-type", word);
      } else if (M2_CONSTS.has(word)) {
        out += span("tok-macro", word);
      } else if (M2_BUILTINS.has(word) || isFollowedByParen(src, i)) {
        out += span("tok-fn", word);
      } else if (isAllCaps(word)) {
        out += span("tok-macro", word);
      } else {
        out += escapeHtml(word);
      }
      continue;
    }

    // Range operator ..
    if (ch === 46 && i + 1 < n && src.charCodeAt(i + 1) === 46) {
      out += span("tok-op", "..");
      i += 2;
      continue;
    }

    // Operators (:=, <>, <=, >=, #, ^, &, ~, +, -, *, /, =)
    if (":+-*/=<>#^&~".includes(src[i])) {
      const start = i;
      i++;
      while (i < n && ":+-*/=<>#^&~".includes(src[i])) {
        if (src.charCodeAt(i) === 60 && i + 1 < n && src.charCodeAt(i + 1) === 42) break;
        i++;
      }
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    out += escapeHtml(src[i]);
    i++;
  }

  return finalizeHtml(src, out);
}

export function highlightHare(src) {
  const n = src.length;
  let out = "";
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);

    if (ch === 10) {
      out += "\n";
      i++;
      continue;
    }

    if (ch === 32 || ch === 9 || ch === 13 || ch === 12) {
      const end = scanSpaces(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }

    // Line comment // ...
    if (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 47) {
      const end = scanLineComment(src, i, false);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      continue;
    }

    // Attributes: @packed, @symbol, @offset, @init, @fini, @test, @noreturn, etc.
    if (ch === 64 /* @ */ && i + 1 < n && isIdentStart(src.charCodeAt(i + 1))) {
      const start = i;
      i += 2;
      while (i < n && isIdentPart(src.charCodeAt(i))) i++;
      out += span("tok-pp", src.slice(start, i));
      continue;
    }

    // Raw strings: `...` (multi-line, no escapes)
    if (ch === 96 /* ` */) {
      const start = i;
      i++;
      while (i < n && src.charCodeAt(i) !== 96) i++;
      if (i < n) i++;
      out += span("tok-str", src.slice(start, i));
      continue;
    }

    // Double-quoted strings & rune literals '...'
    if (ch === 34 || ch === 39) {
      const end = scanQuotedEscaped(src, i + 1, ch, false);
      out += highlightStringWithEscapes(src, i, end);
      i = end;
      continue;
    }

    // Numbers (0x, 0o, 0b, _ separators, Hare suffixes like u32/i64/z/f64)
    if (isDigit(ch)) {
      const end = scanCommonNumber(src, i, 95 /* _ */, true);
      out += span("tok-num", src.slice(i, end));
      i = end;
      continue;
    }

    if (isIdentStart(ch, false)) {
      const start = i;
      i++;
      while (i < n && isIdentPart(src.charCodeAt(i), false)) i++;
      const word = src.slice(start, i);

      if (word === "size" && isFollowedByParen(src, i)) {
        out += span("tok-kw", word);
      } else if (HARE_KEYWORDS.has(word)) {
        out += span("tok-kw", word);
      } else if (HARE_TYPES.has(word)) {
        out += span("tok-type", word);
      } else if (isFollowedByParen(src, i)) {
        out += span("tok-fn", word);
      } else if (isAllCaps(word)) {
        out += span("tok-macro", word);
      } else {
        out += escapeHtml(word);
      }
      continue;
    }

    // Range / variadic dots .. / ...
    if (ch === 46 && i + 1 < n && src.charCodeAt(i + 1) === 46) {
      const start = i;
      while (i < n && src.charCodeAt(i) === 46) i++;
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    if ("+-*/%&|^~!=<>?:".includes(src[i])) {
      const start = i;
      i++;
      while (i < n && "+-*/%&|^~!=<>?:".includes(src[i])) {
        if (src.charCodeAt(i) === 47 && i + 1 < n && src.charCodeAt(i + 1) === 47) break;
        i++;
      }
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    out += escapeHtml(src[i]);
    i++;
  }

  return finalizeHtml(src, out);
}

export function highlightC3(src) {
  const n = src.length;
  let out = "";
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);

    if (ch === 10) {
      out += "\n";
      i++;
      continue;
    }

    if (ch === 32 || ch === 9 || ch === 13 || ch === 12) {
      const end = scanSpaces(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }

    // Line comment // ...
    if (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 47) {
      const end = scanLineComment(src, i, false);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      continue;
    }

    // Nested C3 block comment /* ... */
    if (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 42) {
      const end = scanNestedBlockComment(src, i, 47, 42, 42, 47, true);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      continue;
    }

    // C3 doc/contract comment <* ... *>
    if (ch === 60 && i + 1 < n && src.charCodeAt(i + 1) === 42) {
      const end = scanNestedBlockComment(src, i, 60, 42, 42, 62, false);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      continue;
    }

    // Compile-time directives/constants ($if, $sizeof, $$LINE) and attributes (@inline, @export)
    if (ch === 36 /* $ */ || ch === 64 /* @ */) {
      let identAt = i + 1;
      if (ch === 36 && identAt < n && src.charCodeAt(identAt) === 36) identAt++;
      if (identAt < n && isIdentStart(src.charCodeAt(identAt))) {
        const start = i;
        i = identAt + 1;
        while (i < n && isIdentPart(src.charCodeAt(i))) i++;
        out += span("tok-pp", src.slice(start, i));
        continue;
      }
    }

    // Raw string `...` (doubled `` escapes a literal backtick)
    if (ch === 96 /* ` */) {
      const start = i;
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
      out += span("tok-str", src.slice(start, i));
      continue;
    }

    // C3 byte-array literals: x'...' / x"..." / b64'...' / b64"..."
    let bytePrefix = 0;
    if (ch === 120 /* x */ && i + 1 < n && (src.charCodeAt(i + 1) === 39 || src.charCodeAt(i + 1) === 34)) {
      bytePrefix = 1;
    } else if (
      ch === 98 /* b */ &&
      i + 3 < n &&
      src.slice(i, i + 3) === "b64" &&
      (src.charCodeAt(i + 3) === 39 || src.charCodeAt(i + 3) === 34)
    ) {
      bytePrefix = 3;
    }
    if (bytePrefix > 0) {
      const start = i;
      const quote = src.charCodeAt(i + bytePrefix);
      i += bytePrefix + 1;
      while (i < n && src.charCodeAt(i) !== quote) i++;
      if (i < n) i++;
      out += span("tok-str", src.slice(start, i));
      continue;
    }

    // Standard strings and char literals
    if (ch === 34 || ch === 39) {
      const end = scanQuotedEscaped(src, i + 1, ch, false);
      out += highlightStringWithEscapes(src, i, end);
      i = end;
      continue;
    }

    // Numbers (0x, 0o, 0b, _ separators, floats)
    if (isDigit(ch) || (ch === 46 && i + 1 < n && isDigit(src.charCodeAt(i + 1)))) {
      const end = scanCommonNumber(src, i, 95 /* _ */, true);
      out += span("tok-num", src.slice(i, end));
      i = end;
      continue;
    }

    if (isIdentStart(ch, false)) {
      const start = i;
      i++;
      while (i < n && isIdentPart(src.charCodeAt(i), false)) i++;
      const word = src.slice(start, i);

      if (C3_KEYWORDS.has(word)) {
        out += span("tok-kw", word);
      } else if (C3_TYPES.has(word)) {
        out += span("tok-type", word);
      } else if (isFollowedByParen(src, i)) {
        out += span("tok-fn", word);
      } else if (isAllCaps(word)) {
        out += span("tok-macro", word);
      } else if (isPascalType(word)) {
        out += span("tok-type", word);
      } else {
        out += escapeHtml(word);
      }
      continue;
    }

    if (ch === 46 && i + 1 < n && src.charCodeAt(i + 1) === 46) {
      const start = i;
      while (i < n && src.charCodeAt(i) === 46) i++;
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    if ("+-*/%&|^~!=<>?:".includes(src[i])) {
      const start = i;
      i++;
      while (i < n && "+-*/%&|^~!=<>?:".includes(src[i])) {
        const c = src.charCodeAt(i);
        const nxt = i + 1 < n ? src.charCodeAt(i + 1) : 0;
        if ((c === 47 && (nxt === 47 || nxt === 42)) || (c === 60 && nxt === 42)) break;
        i++;
      }
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    out += escapeHtml(src[i]);
    i++;
  }

  return finalizeHtml(src, out);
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

export function highlightAsm(src) {
  const n = src.length;
  let out = "";
  let i = 0;
  let atStmtStart = true;

  while (i < n) {
    const ch = src.charCodeAt(i);

    if (ch === 10) {
      out += "\n";
      i++;
      atStmtStart = true;
      continue;
    }

    if (ch === 32 || ch === 9 || ch === 13 || ch === 12) {
      const end = scanSpaces(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }

    // Line comments: // ..., ; ..., or # ... (when not an AArch64 #imm like #42 / #-1 / #0x10)
    if (
      (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 47) ||
      ch === 59 /* ; */ ||
      (ch === 35 /* # */ && (atStmtStart || !isAsmImmediateAt(src, i)))
    ) {
      const start = i;
      while (i < n && src.charCodeAt(i) !== 10) i++;
      out += span("tok-cmt", src.slice(start, i));
      continue;
    }

    // Block comment /* ... */
    if (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 42) {
      const end = scanNestedBlockComment(src, i, 47, 42, 42, 47, false);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      continue;
    }

    // Strings and char literals
    if (ch === 34 || ch === 39) {
      const end = scanQuotedEscaped(src, i + 1, ch, false);
      out += highlightStringWithEscapes(src, i, end);
      i = end;
      atStmtStart = false;
      continue;
    }

    // x86-64 registers: %rax, %xmm0, %ymm1, %rip, ...
    if (ch === 37 /* % */ && i + 1 < n && isIdentPart(src.charCodeAt(i + 1))) {
      const start = i;
      i += 2;
      while (i < n && isIdentPart(src.charCodeAt(i))) i++;
      out += span("tok-type", src.slice(start, i));
      atStmtStart = false;
      continue;
    }

    // Immediate constants: $0x10, $-4, #42, #-16, #0xff
    if ((ch === 36 /* $ */ || ch === 35 /* # */) && isAsmImmediateAt(src, i)) {
      const start = i;
      i++;
      if (src.charCodeAt(i) === 45 || src.charCodeAt(i) === 43) i++;
      i = scanCommonNumber(src, i, 0, false);
      out += span("tok-num", src.slice(start, i));
      atStmtStart = false;
      continue;
    }

    // Assembler directives (.text, .globl, .section) or local labels (.LBB0_1:)
    if (ch === 46 /* . */ && i + 1 < n && isIdentStart(src.charCodeAt(i + 1))) {
      const start = i;
      i += 2;
      while (i < n && (isIdentPart(src.charCodeAt(i)) || src.charCodeAt(i) === 46)) i++;
      if (i < n && src.charCodeAt(i) === 58 /* : */) {
        i++;
        out += span("tok-fn", src.slice(start, i));
        atStmtStart = true;
      } else {
        out += span("tok-pp", src.slice(start, i));
        atStmtStart = false;
      }
      continue;
    }

    // Numeric literals (including numeric local labels `1:`)
    if (isDigit(ch)) {
      const start = i;
      const end = scanCommonNumber(src, i, 0, false);
      if (end < n && src.charCodeAt(end) === 58 /* : */) {
        out += span("tok-fn", src.slice(start, end + 1));
        i = end + 1;
        atStmtStart = true;
      } else {
        out += span("tok-num", src.slice(start, end));
        i = end;
        atStmtStart = false;
      }
      continue;
    }

    // Identifiers: labels (`foo:`), mnemonics (at stmt start), AArch64 regs, or symbols
    if (isIdentStart(ch, false)) {
      const start = i;
      i++;
      while (i < n && (isIdentPart(src.charCodeAt(i), false) || src.charCodeAt(i) === 46)) i++;
      const word = src.slice(start, i);

      if (i < n && src.charCodeAt(i) === 58 /* : */) {
        i++;
        out += span("tok-fn", src.slice(start, i));
        atStmtStart = true;
      } else if (atStmtStart) {
        out += span("tok-kw", word);
        atStmtStart = false;
      } else if (AARCH64_REG_RE.test(word)) {
        out += span("tok-type", word);
      } else if (isAllCaps(word)) {
        out += span("tok-macro", word);
      } else {
        out += escapeHtml(word);
      }
      continue;
    }

    if ("+-*/%&|^~!=<>@".includes(src[i])) {
      out += span("tok-op", src[i]);
      i++;
      atStmtStart = false;
      continue;
    }

    out += escapeHtml(src[i]);
    i++;
  }

  return finalizeHtml(src, out);
}

const ZIG_KEYWORDS = new Set([
  "addrspace", "align", "allowzero", "and", "asm", "async", "await", "break",
  "callconv", "catch", "comptime", "const", "continue", "defer", "else", "enum",
  "errdefer", "error", "export", "extern", "false", "fn", "for", "if", "inline",
  "linksection", "noalias", "noinline", "nosuspend", "null", "opaque", "or",
  "orelse", "packed", "pub", "resume", "return", "struct", "suspend", "switch",
  "test", "threadlocal", "true", "try", "undefined", "union", "unreachable",
  "usingnamespace", "var", "volatile", "while",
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

export function highlightZig(src) {
  const n = src.length;
  let out = "";
  let i = 0;

  while (i < n) {
    const ch = src.charCodeAt(i);

    if (ch === 10) {
      out += "\n";
      i++;
      continue;
    }

    if (ch === 32 || ch === 9 || ch === 13 || ch === 12) {
      const end = scanSpaces(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }

    // Line / doc comment // ...
    if (ch === 47 && i + 1 < n && src.charCodeAt(i + 1) === 47) {
      const end = scanLineComment(src, i, false);
      out += span("tok-cmt", src.slice(i, end));
      i = end;
      continue;
    }

    // Multiline string literal \\ ...
    if (ch === 92 && i + 1 < n && src.charCodeAt(i + 1) === 92) {
      const start = i;
      while (i < n && src.charCodeAt(i) !== 10) i++;
      out += span("tok-str", src.slice(start, i));
      continue;
    }

    // Builtins (@import, @intCast, @Vector, ...) and @"quoted ident"
    if (ch === 64 /* @ */ && i + 1 < n) {
      const next = src.charCodeAt(i + 1);
      if (isIdentStart(next, false)) {
        const start = i;
        i += 2;
        while (i < n && isIdentPart(src.charCodeAt(i), false)) i++;
        out += span("tok-pp", src.slice(start, i));
        continue;
      }
      if (next === 34) {
        const end = scanQuotedEscaped(src, i + 2, 34, false);
        out += span("tok-str", src.slice(i, end));
        i = end;
        continue;
      }
    }

    // Strings and char literals
    if (ch === 34 || ch === 39) {
      const end = scanQuotedEscaped(src, i + 1, ch, false);
      out += highlightStringWithEscapes(src, i, end);
      i = end;
      continue;
    }

    // Numbers (0x, 0o, 0b, _ separators, floats)
    if (isDigit(ch)) {
      const end = scanCommonNumber(src, i, 95 /* _ */, true);
      out += span("tok-num", src.slice(i, end));
      i = end;
      continue;
    }

    if (isIdentStart(ch, false)) {
      const start = i;
      i++;
      while (i < n && isIdentPart(src.charCodeAt(i), false)) i++;
      const word = src.slice(start, i);

      if (ZIG_KEYWORDS.has(word)) {
        out += span("tok-kw", word);
      } else if (ZIG_TYPES.has(word) || isZigIntType(word)) {
        out += span("tok-type", word);
      } else if (isFollowedByParen(src, i)) {
        out += span("tok-fn", word);
      } else if (isAllCaps(word)) {
        out += span("tok-macro", word);
      } else if (isPascalType(word)) {
        out += span("tok-type", word);
      } else {
        out += escapeHtml(word);
      }
      continue;
    }

    if (ch === 46 && i + 1 < n && src.charCodeAt(i + 1) === 46) {
      const start = i;
      while (i < n && src.charCodeAt(i) === 46) i++;
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    if ("+-*/%&|^~!=<>?:".includes(src[i])) {
      const start = i;
      i++;
      while (i < n && "+-*/%&|^~!=<>?:".includes(src[i])) {
        if (src.charCodeAt(i) === 47 && i + 1 < n && src.charCodeAt(i + 1) === 47) break;
        i++;
      }
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    out += escapeHtml(src[i]);
    i++;
  }

  return finalizeHtml(src, out);
}

export function highlightFortran(src) {
  const n = src.length;
  let out = "";
  let i = 0;
  let atLineStart = true;

  while (i < n) {
    const ch = src.charCodeAt(i);

    if (ch === 10) {
      out += "\n";
      i++;
      atLineStart = true;
      continue;
    }

    if (ch === 32 || ch === 9 || ch === 13 || ch === 12) {
      const end = scanSpaces(src, i);
      out += src.slice(i, end);
      i = end;
      continue;
    }

    // Preprocessor directive (#define, #ifdef, #include, ...)
    if (ch === 35 /* # */ && atLineStart) {
      const start = i;
      while (i < n && src.charCodeAt(i) !== 10) i++;
      out += span("tok-pp", src.slice(start, i));
      atLineStart = false;
      continue;
    }

    atLineStart = false;

    // Fortran line comment ! ...
    if (ch === 33 /* ! */) {
      const start = i;
      while (i < n && src.charCodeAt(i) !== 10) i++;
      out += span("tok-cmt", src.slice(start, i));
      continue;
    }

    // Character literal '...' or "..." (doubled quote escapes literal quote)
    if (ch === 34 || ch === 39) {
      const start = i;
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
      out += span("tok-str", src.slice(start, i));
      continue;
    }

    // Dot logical literals (.true., .false.) and dot operators (.and., .eq., ...)
    if (ch === 46 /* . */ && i + 1 < n && isAlpha(src.charCodeAt(i + 1))) {
      let j = i + 1;
      while (j < n && isAlpha(src.charCodeAt(j))) j++;
      if (j < n && src.charCodeAt(j) === 46) {
        const raw = src.slice(i, j + 1);
        const lo = raw.toLowerCase();
        const cls = lo === ".true." || lo === ".false." ? "tok-kw" : "tok-op";
        out += span(cls, raw);
        i = j + 1;
        continue;
      }
    }

    // Numeric literals (integers, reals with e/d exponent, optional _kind suffix)
    if (isDigit(ch) || (ch === 46 && i + 1 < n && isDigit(src.charCodeAt(i + 1)))) {
      const start = i;
      while (i < n && isDigit(src.charCodeAt(i))) i++;
      if (i < n && src.charCodeAt(i) === 46) {
        // Do not consume the dot of a dot-operator like `1.eq.2`.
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
      if (i < n && src.charCodeAt(i) === 95 /* _ */ && i + 1 < n && isIdentPart(src.charCodeAt(i + 1))) {
        i++;
        while (i < n && isIdentPart(src.charCodeAt(i))) i++;
      }
      out += span("tok-num", src.slice(start, i));
      continue;
    }

    // Identifiers, case-insensitive keywords, types, and intrinsics
    if (isIdentStart(ch, false)) {
      const start = i;
      i++;
      while (i < n && isIdentPart(src.charCodeAt(i), false)) i++;
      const word = src.slice(start, i);
      const lo = word.toLowerCase();

      if (FORTRAN_KEYWORDS.has(lo)) {
        out += span("tok-kw", word);
      } else if (FORTRAN_TYPES.has(lo)) {
        out += span("tok-type", word);
      } else if (FORTRAN_INTRINSICS.has(lo) && isFollowedByParen(src, i)) {
        out += span("tok-fn", word);
      } else if (isAllCaps(word)) {
        out += span("tok-macro", word);
      } else {
        out += escapeHtml(word);
      }
      continue;
    }

    // Multi-character and single-character operators
    if ("+-*/=<>:%".includes(src[i])) {
      const start = i;
      const c = src[i];
      const nxt = i + 1 < n ? src[i + 1] : "";
      if (
        (c === ":" && nxt === ":") ||
        (c === "=" && (nxt === "=" || nxt === ">")) ||
        (c === "/" && (nxt === "=" || nxt === "/")) ||
        (c === "*" && nxt === "*") ||
        ((c === "<" || c === ">") && nxt === "=")
      ) {
        i += 2;
      } else {
        i++;
      }
      out += span("tok-op", src.slice(start, i));
      continue;
    }

    out += escapeHtml(src[i]);
    i++;
  }

  return finalizeHtml(src, out);
}

export function highlightCode(src, lang = "c") {
  switch (lang) {
    case "asm":
      return highlightAsm(src);
    case "modula2":
      return highlightModula2(src);
    case "hare":
      return highlightHare(src);
    case "c3":
      return highlightC3(src);
    case "zig":
      return highlightZig(src);
    case "fortran":
      return highlightFortran(src);
    default:
      return highlightC(src);
  }
}
