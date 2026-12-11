// Authoritative badc command-line reference and shell-aware CLI flag editor
// derived from src/cli/usage.rs, playground/wasm/src/flags.rs, and badc's ISA/sanitizer tables.

export const BADC_CLI_SECTIONS = {
  output_modes: {
    title: "Output Modes, Binary Formats & Linking",
    description: "Select execution, IR/assembly inspection, preprocessing, or native binary format.",
    flags: [
      { flag: "--interp", playground: true, summary: "Execute in badc's SSA interpreter (default Run tab)." },
      { flag: "-S", playground: true, summary: "Emit x86-64 or AArch64 assembly listing with offsets, hex bytes, and source line map." },
      { flag: "--dump-ssa", playground: true, summary: "Dump SSA IR and register allocation before lowering." },
      { flag: "-E / --dump-pp", playground: true, summary: "Run the C preprocessor and emit expanded source." },
      { flag: "-c", playground: true, summary: "Emit a relocatable object (.o) without final linking (multiple units relocatable-link into one .o)." },
      { flag: "--shared / -shared / -dynamiclib", playground: true, summary: "Build a shared library (.so / .dylib / .dll)." },
      { flag: "-bundle", playground: true, summary: "Build a macOS Mach-O loadable bundle (MH_BUNDLE, macos-aarch64 only)." },
      { flag: "--freestanding", playground: true, summary: "Link freestanding Linux ELF with no C startup/libc; implies -ffreestanding." },
      { flag: "--subsystem=<kind>", playground: true, summary: "Stamp PE32+ subsystem (Windows targets): console, windows, native, driver, efi_application, efi_boot_service_driver, efi_runtime_driver, efi_rom." },
      { flag: "-mwindows / -mconsole", playground: true, summary: "Shortcuts for --subsystem=windows (GUI) and --subsystem=console." },
      { flag: "--entry=<sym> / -e <sym>", playground: true, summary: "Set custom entry point symbol (overrides #pragma entrypoint and main)." },
      { flag: "--export-all", playground: true, summary: "Export all non-static functions in native output without needing #pragma export." },
      { flag: "-l<name> / -l <name>", playground: true, summary: "Link a target library (C library or Windows system DLLs such as user32, gdi32, kernel32, ntoskrnl, fltmgr, fwpkclnt)." },
      { flag: "-- <args...>", playground: true, summary: "Pass remaining tokens as guest argv[] to main(argc, argv) under --interp." },
    ],
  },

  optimization_codegen: {
    title: "Optimization & Code Generation",
    description: "Control SSA optimization passes, PIC/PIE, frame pointers, code model, and vectorization.",
    flags: [
      { flag: "-O / -O1 / -O2 / -O3 / -Os / -Oz", playground: true, summary: "Enable badc's SSA optimizer (mem2reg, inlining, constant folding, loop/SLP vectorization) and define __OPTIMIZE__=1." },
      { flag: "-O0", playground: true, summary: "Disable SSA optimization passes." },
      { flag: "--inline-cap=<N>", playground: true, summary: "Max leaf SSA instruction count for -O inlining (default 64; 0 leaves only always_inline)." },
      { flag: "-fPIC / -fpic / -fPIE / -fpie / -fno-pic / -fno-pie", playground: true, summary: "Toggle position-independent object emission." },
      { flag: "-pie / -no-pie / -nopie", playground: true, summary: "Link Linux ELF as position-independent ET_DYN (-pie, default) or fixed-address ET_EXEC (-no-pie)." },
      { flag: "-fomit-frame-pointer / -fno-omit-frame-pointer", playground: true, summary: "Omit or force frame pointers in generated functions." },
      { flag: "-fjump-tables / -fno-jump-tables", playground: true, summary: "Enable or disable switch jump tables (compare tree when disabled)." },
      { flag: "-funroll-loops / -fno-unroll-loops", playground: true, summary: "Enable or disable -O constant-trip loop unrolling." },
      { flag: "-ftree-vectorize / -fvectorize / -fno-tree-vectorize / -fno-vectorize", playground: true, summary: "Enable or disable -O loop and SLP auto-vectorization." },
      { flag: "-mcmodel=small|kernel", playground: true, summary: "Code model (small default; kernel for x86-64 top-2GiB addressing)." },
      { flag: "-mstrict-align / -mno-strict-align", playground: true, summary: "Keep every compiler-generated memory access naturally aligned." },
      { flag: "-mgeneral-regs-only / -mno-sse", playground: true, summary: "Forbid compiler use of FP/SIMD registers (useful for kernels/drivers/EFI)." },
      { flag: "-g / -g0..-g3", playground: true, summary: "Accepted DWARF debug level flags." },
    ],
  },

  language_dialects: {
    title: "C Standards, Dialects & Preprocessor",
    description: "Control C standard edition, GNU/MSVC compatibility, char/wchar ABI, and macros.",
    flags: [
      { flag: "-std=<dialect>", playground: true, summary: "C standard edition: c89, c90, c99, c11, c17 (default), c18, c23, c2x, c2y, gnu89..gnu2y, iso9899:1990..iso9899:2024." },
      { flag: "-ansi", playground: true, summary: "Strict C90 mode with trigraphs enabled." },
      { flag: "--gnu", playground: true, summary: "Define GNU C identity macros (__GNUC__=4, __GNUC_MINOR__=3, __VERSION__, __extension__)." },
      { flag: "-trigraphs / -ftrigraphs / -fno-trigraphs", playground: true, summary: "Enable or disable C trigraph replacement." },
      { flag: "-fms-extensions / -fno-ms-extensions", playground: true, summary: "Enable or disable Microsoft C extensions (SEH, anonymous structs, etc.)." },
      { flag: "-ffreestanding / -fhosted", playground: true, summary: "Set __STDC_HOSTED__=0 + -fno-builtin (-ffreestanding) or restore hosted defaults." },
      { flag: "-fno-builtin / -fno-builtin-<fn> / -fbuiltin", playground: true, summary: "Disable builtin folding/auto-include for all or specific library functions." },
      { flag: "-fwrapv / -fno-strict-overflow / -fno-wrapv / -fstrict-overflow", playground: true, summary: "Define signed integer arithmetic as two's-complement wrapping (-fwrapv) or standard UB." },
      { flag: "-fsigned-char / -funsigned-char", playground: true, summary: "Override target ABI plain char signedness." },
      { flag: "-fshort-wchar / -fno-short-wchar", playground: true, summary: "Use 16-bit unsigned wchar_t." },
      { flag: "-ffp-contract=off|on|fast", playground: true, summary: "Control FMA contraction (on default)." },
      { flag: "-D NAME[=VALUE] / -DNDEBUG", playground: true, summary: "Predefine an object-like macro (-D X sets X=1)." },
      { flag: "-U NAME", playground: true, summary: "Undefine a predefined macro." },
      { flag: "-x c|assembler|assembler-with-cpp|none", playground: true, summary: "Override input language detection for subsequent sources." },
    ],
  },

  warnings_diagnostics: {
    title: "Warnings & Diagnostics",
    description: "Enable, suppress, promote to error, or explain any diagnostic by name, group, or B-code.",
    flags: [
      { flag: "-Wall / -Wextra / -Wpedantic / -pedantic", playground: true, summary: "Enable standard warning groups." },
      { flag: "-pedantic-errors", playground: true, summary: "Promote pedantic warnings to errors." },
      { flag: "-w", playground: true, summary: "Suppress all warnings." },
      { flag: "-Werror / -Wno-error", playground: true, summary: "Promote all warnings to errors, or revert." },
      { flag: "-W<sel> / -Wno-<sel>", playground: true, summary: "Enable or ignore a specific diagnostic by name, alias, B-code (e.g. -WB6010), or group." },
      { flag: "-Werror=<sel> / -Wno-error=<sel>", playground: true, summary: "Treat one specific diagnostic as an error or downgrade it back to a warning." },
      { flag: "--explain <selector>", playground: true, summary: "Print the full diagnostic catalog explanation for a B-code or warning name (also available via playground_explain_diagnostic)." },
    ],
  },

  sanitizers_hardening: {
    title: "Sanitizers & Hardening",
    description: "Runtime UB sanitizers, stack canaries, and automatic local variable initialization.",
    flags: [
      {
        flag: "-fsanitize=<list> / -fno-sanitize=<list>",
        playground: true,
        summary: "Enable/disable comma-separated UB/integer checks. Groups: undefined, integer, shift, array-bounds, implicit-conversion, implicit-integer-conversion, implicit-integer-truncation, implicit-integer-arithmetic-value-change. Checks: signed-integer-overflow, shift-base, shift-exponent, integer-divide-by-zero, enum, bounds, bounds-strict, bool, null, pointer-overflow, alignment, object-size, float-cast-overflow, vla-bound, unreachable, return, unsigned-integer-overflow, implicit-unsigned-integer-truncation, implicit-signed-integer-truncation, builtin, nonnull-attribute, returns-nonnull-attribute, function.",
      },
      { flag: "-fsanitize-trap[=<list>]", playground: true, summary: "Trap immediately on sanitizer failure instead of calling a handler." },
      { flag: "-fstack-protector / -fstack-protector-strong / -fstack-protector-all / -fno-stack-protector", playground: true, summary: "Emit stack canaries around vulnerable or all functions." },
      { flag: "-ftrivial-auto-var-init=uninitialized|zero|pattern", playground: true, summary: "Initialize uninitialized local variables to 0 (zero) or 0xFE (pattern)." },
    ],
  },

  target_cpu_isa: {
    title: "Targets, CPUs & ISA Extensions",
    description: "Cross-compile across 5 OS/arch targets and select x86-64 / AArch64 CPU feature sets.",
    flags: [
      { flag: "--target=<spec>", playground: true, summary: "Target triple: linux-x64, linux-aarch64, macos-aarch64, windows-x64, windows-arm64." },
      {
        flag: "-march=<cpu|arch>",
        playground: true,
        summary: "x86-64: x86-64-v3 (baseline), x86-64-v4, haswell, broadwell, skylake, skylake-avx512, cascadelake, icelake-server, sapphirerapids, alderlake, znver1..znver6. AArch64: armv8-a..armv8.9-a, armv8-r, armv9-a..armv9.6-a with +ext/+noext modifiers. Note: -march=native is disallowed in WebAssembly.",
      },
      {
        flag: "-mcpu=<name>[+mod...]",
        playground: true,
        summary: "AArch64 CPU preset: apple-m1..apple-m6, apple-a10..apple-a20, cortex-a53/a55/a72/a76/a710/a720, neoverse-n1/n2/v1/v2, ampere1/1a/1b.",
      },
      {
        flag: "-m<ext> / -mno-<ext>",
        playground: true,
        summary: "x86-64 extensions: sse3, ssse3, sse4.1, sse4.2, popcnt, crc32, avx, avx2, fma, f16c, aes, pclmul, sha, vaes, vpclmulqdq, rdrnd, rdseed, bmi, bmi2, lzcnt, adx, xsave, clflushopt, clwb, prfchw, sahf, cx16, avx512f, avx512bw, avx512dq, avx512vl, avx512cd, avx512vnni.",
      },
    ],
  },

  interpreter_vm: {
    title: "SSA Interpreter & Debugging",
    description: "Flags specific to badc's in-browser / WASM SSA interpreter.",
    flags: [
      { flag: "--track-pointers", playground: true, summary: "Enable allocation provenance tracking and use-after-free / out-of-bounds guards in --interp." },
      { flag: "--trace", playground: true, summary: "Trace every executed SSA instruction (function, block, op) to stderr." },
    ],
  },

  frontends: {
    title: "Multi-Language Frontends (Modula-2, Hare, C3, Zig, Asm)",
    description: "File extensions pick the frontend automatically (.c, .h, .mod/.def/.m2/.mi, .ha, .c3/.c3i, .zig, .s/.S/.asm).",
    flags: [
      { flag: "--m2-dialect=iso|pim|gm2-iso|gm2-pim", playground: true, summary: "Modula-2 dialect (default iso)." },
      { flag: "--m2-checks / --m2-no-checks", playground: true, summary: "Enable (default) or disable Modula-2 index, range, NIL, and division runtime checks." },
      { flag: "--c3-checks / --c3-no-checks", playground: true, summary: "Enable (default) or disable C3 bounds and optional unwrap checks." },
      { flag: "--zig-no-stdlib", playground: true, summary: "Do not load the bundled Zig std library." },
      { flag: "--zig-test", playground: true, summary: "Synthesize main() to execute every Zig `test` block." },
      { flag: "--zig-mode=debug|release-safe|release-fast|release-small", playground: true, summary: "Set Zig @import(\"builtin\").mode." },
      { flag: "Hare (.ha)", playground: true, summary: "Bundled Hare stdlib is omitted; declare C symbols via `@symbol(\"puts\") fn puts(...)`." },
    ],
  },

  pragmas: {
    title: "badc Directives, Pragmas & MSVC SEH",
    description: "Source-level pragmas and extensions natively compiled by badc.",
    flags: [
      { flag: "#pragma subsystem(<kind>)", playground: true, summary: "Set PE subsystem in source: console, windows, native, driver, efi_application, efi_boot_service_driver, efi_runtime_driver, efi_rom." },
      { flag: "#pragma entrypoint(<sym>)", playground: true, summary: "Set native entry symbol (e.g. DriverEntry, EfiMain, _start)." },
      { flag: "#pragma export(<sym>)", playground: true, summary: "Export a symbol from a shared library (.so/.dylib/.dll)." },
      { flag: "#pragma dylib(\"<lib>\") / #pragma binding(\"<lib>\", <sym>)", playground: true, summary: "Bind external functions to a shared library / DLL / framework (e.g. ntoskrnl.exe, fltmgr.sys, user32.dll, libX11.so.6, Cocoa)." },
      { flag: "__try / __except / __finally / __leave", playground: true, summary: "Native PE32+ MSVC Structured Exception Handling (x64 & ARM64 RUNTIME_FUNCTION + UNWIND_INFO + C_SCOPE_TABLE via __C_specific_handler; include <excpt.h>)." },
    ],
  },

  host_only_cli: {
    title: "Native CLI-Only Flags (Not Available in WASM Playground)",
    description: "Supported by the native `badc` executable on disk, but rejected in the sandboxed WASM playground.",
    flags: [
      { flag: "-I / -isystem / -iquote / -include / --embed-dir", playground: false, summary: "Host filesystem include search paths (in playground, add files to the project tabs instead)." },
      { flag: "-o / -L / -Wl, / -Xlinker / -T / -Map / --out-implib / --sysroot", playground: false, summary: "Host output paths and external linker filesystem options." },
      { flag: "--jit / --install / --badc-home / --ar / --ld", playground: false, summary: "Host-only JIT execution, header installation, and ar/ld personas." },
      { flag: "-M / -MM / -MD / -MMD / -MF / -MT / -MQ / -MP / @respfile", playground: false, summary: "Makefile dependency output and response files." },
      { flag: "-march=native / -mcpu=native", playground: false, summary: "Host CPU auto-detection (pick an explicit target CPU/arch in WebAssembly)." },
      { flag: "--list-symbols / --list-diagnostics / --dump-headers / --dump-bindings / --dump-prototypes / --dump-records", playground: false, summary: "Native CLI introspection dumps (use playground_explain_diagnostic for B-code explanations)." },
    ],
  },
};

export function splitShellWords(input) {
  const s = String(input || "");
  const out = [];
  let cur = "";
  let inWord = false;
  let quote = null;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (quote === "'") {
      if (c === "'") quote = null;
      else cur += c;
    } else if (quote === '"') {
      if (c === '"') quote = null;
      else if (c === "\\" && i + 1 < s.length && ['"', "\\", "$", "`"].includes(s[i + 1])) {
        cur += s[++i];
      } else cur += c;
    } else if (/\s/.test(c)) {
      if (inWord) {
        out.push(cur);
        cur = "";
        inWord = false;
      }
    } else if (c === "'" || c === '"') {
      quote = c;
      inWord = true;
    } else if (c === "\\" && i + 1 < s.length) {
      inWord = true;
      cur += s[++i];
    } else {
      inWord = true;
      cur += c;
    }
  }
  if (inWord) out.push(cur);
  return out;
}

export function joinShellWords(tokens) {
  return tokens
    .map((t) => {
      const s = String(t);
      if (s === "") return '""';
      if (/[\s"'\\]/.test(s)) return `"${s.replace(/([\\"])/g, "\\$1")}"`;
      return s;
    })
    .join(" ");
}

const TWO_TOKEN_FLAGS = new Set(["-D", "-U", "-l", "-x", "-e", "--target", "--subsystem", "--entry", "--explain"]);

const CONFLICT_GROUPS = [
  ["-O", "-O0", "-O1", "-O2", "-O3", "-Os", "-Oz"],
  ["-pie", "-no-pie", "-nopie"],
  ["-fwrapv", "-fno-wrapv", "-fno-strict-overflow", "-fstrict-overflow"],
  ["-fsigned-char", "-funsigned-char"],
  ["-fshort-wchar", "-fno-short-wchar"],
  ["-fms-extensions", "-fno-ms-extensions"],
  ["-fomit-frame-pointer", "-fno-omit-frame-pointer"],
  ["-fjump-tables", "-fno-jump-tables"],
  ["-funroll-loops", "-fno-unroll-loops"],
  ["-ftree-vectorize", "-fvectorize", "-fno-tree-vectorize", "-fno-vectorize"],
  ["-fstack-protector", "-fstack-protector-strong", "-fstack-protector-all", "-fno-stack-protector"],
  ["-mstrict-align", "-mno-strict-align"],
  ["--m2-checks", "--m2-no-checks"],
  ["--c3-checks", "--c3-no-checks"],
];

function flagPrefixKey(tok) {
  for (const p of ["-std=", "--target=", "--subsystem=", "--entry=", "--m2-dialect=", "--zig-mode=", "--inline-cap=", "-mcmodel=", "-ffp-contract=", "-ftrivial-auto-var-init=", "-march=", "-mcpu="]) {
    if (tok.startsWith(p)) return p;
  }
  return null;
}

function splitHeadAndProgArgs(flagsStr) {
  const toks = splitShellWords(flagsStr);
  const idx = toks.indexOf("--");
  if (idx < 0) return { head: toks, progArgs: [] };
  return { head: toks.slice(0, idx), progArgs: toks.slice(idx + 1) };
}

function removeOneFlag(head, targetFlag) {
  const rmToks = splitShellWords(targetFlag);
  if (!rmToks.length) return head;
  const out = [];
  for (let i = 0; i < head.length; i++) {
    const tok = head[i];
    if (rmToks.length === 2 && tok === rmToks[0] && head[i + 1] === rmToks[1]) {
      i++;
      continue;
    }
    if (rmToks.length === 1) {
      const want = rmToks[0];
      if (tok === want) {
        if (TWO_TOKEN_FLAGS.has(tok) && i + 1 < head.length) i++;
        continue;
      }
      if (want.endsWith("=") && tok.startsWith(want)) {
        continue;
      }
      if (TWO_TOKEN_FLAGS.has(want) && tok.startsWith(want + "=")) {
        continue;
      }
    }
    out.push(tok);
  }
  return out;
}

export function applyCliEdit(currentFlags, { set, add, remove, program_args } = {}) {
  let { head, progArgs } = splitHeadAndProgArgs(typeof set === "string" ? set : currentFlags);

  if (Array.isArray(remove)) {
    for (const r of remove) {
      if (typeof r === "string" && r.trim()) head = removeOneFlag(head, r.trim());
    }
  }

  if (Array.isArray(add)) {
    for (const item of add) {
      if (typeof item !== "string" || !item.trim()) continue;
      const piece = splitShellWords(item.trim());
      if (!piece.length) continue;
      const first = piece[0];
      // Remove conflicting mutually exclusive flags before adding.
      for (const grp of CONFLICT_GROUPS) {
        if (grp.includes(first)) {
          head = head.filter((t) => !grp.includes(t));
        }
      }
      const pref = flagPrefixKey(first);
      if (pref) {
        const bare = pref.slice(0, -1);
        head = removeOneFlag(head, pref);
        if (TWO_TOKEN_FLAGS.has(bare)) head = removeOneFlag(head, bare);
      } else if (piece.length === 2 && TWO_TOKEN_FLAGS.has(first)) {
        head = removeOneFlag(head, first);
        head = removeOneFlag(head, first + "=");
      } else if (piece.length === 1 && !first.startsWith("-D") && !first.startsWith("-U") && !first.startsWith("-l")) {
        head = head.filter((t) => t !== first);
      }
      head.push(...piece);
    }
  }

  if (Array.isArray(program_args)) {
    progArgs = program_args.map((a) => String(a));
  }

  const all = progArgs.length ? [...head, "--", ...progArgs] : head;
  return {
    flags: joinShellWords(all),
    head,
    program_args: progArgs,
  };
}

export function extractCliConfigOverrides(flagsStr) {
  const { head } = splitHeadAndProgArgs(flagsStr);
  let target = null;
  let binaryKind = null;
  let mode = null;

  const parseSub = (raw) => {
    const k = String(raw || "").trim().toLowerCase().replace(/-/g, "_");
    const map = {
      console: "exe",
      cui: "exe",
      windows: "win-gui",
      gui: "win-gui",
      native: "win-native",
      nt: "win-native",
      driver: "win-driver",
      efi_application: "efi-app",
      efi_app: "efi-app",
      efi_boot_service_driver: "efi-boot",
      efi_boot: "efi-boot",
      efi_runtime_driver: "efi-runtime",
      efi_runtime: "efi-runtime",
      efi_rom: "efi-rom",
    };
    return map[k] || null;
  };

  for (let i = 0; i < head.length; i++) {
    const t = head[i];
    if (t === "-S") mode = "asm";
    else if (t === "-E" || t === "--dump-pp") mode = "pp";
    else if (t === "--dump-ssa") mode = "ssa";
    else if (t === "--interp") mode = "run";
    else if (t === "-c") binaryKind = "obj";
    else if (t === "--shared" || t === "-shared" || t === "-dynamiclib") binaryKind = "shared";
    else if (t === "-bundle") binaryKind = "macos-bundle";
    else if (t === "--freestanding") binaryKind = "freestanding";
    else if (t === "-mwindows") binaryKind = "win-gui";
    else if (t === "-mconsole") binaryKind = "exe";
    else if (t.startsWith("--subsystem=")) binaryKind = parseSub(t.slice("--subsystem=".length)) || binaryKind;
    else if (t === "--subsystem" && i + 1 < head.length) binaryKind = parseSub(head[++i]) || binaryKind;
    else if (t.startsWith("--target=")) target = t.slice("--target=".length);
    else if (t === "--target" && i + 1 < head.length) target = head[++i];
  }
  return { target, binaryKind, mode };
}

export function queryCliReference({ topic = "all", search = "" } = {}) {
  const q = String(search || "").trim().toLowerCase();
  const keys =
    topic && topic !== "all" && Object.hasOwn(BADC_CLI_SECTIONS, topic)
      ? [topic]
      : Object.keys(BADC_CLI_SECTIONS);

  const sections = [];
  for (const k of keys) {
    const sec = BADC_CLI_SECTIONS[k];
    const flags = q
      ? sec.flags.filter(
          (f) => f.flag.toLowerCase().includes(q) || f.summary.toLowerCase().includes(q)
        )
      : sec.flags;
    if (flags.length > 0 || !q) {
      sections.push({
        topic: k,
        title: sec.title,
        description: sec.description,
        flags,
      });
    }
  }
  return {
    topics: Object.keys(BADC_CLI_SECTIONS),
    query: q || null,
    sections,
  };
}
