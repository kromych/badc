// The languages the extension handles: VS Code's language id, the
// playground's name for the language, the file name an unsaved buffer
// compiles as, and the requests the playground's module serves for it.
import path from "node:path";

const ALL = ["run", "debug", "check", "asm", "ssa", "pp", "build"];
const NO_PP = ALL.filter((m) => m !== "pp");

export const LANGUAGES = Object.freeze({
  c: { lang: "c", filename: "main.c", modes: ALL },
  "badc-modula2": { lang: "modula2", filename: "Main.mod", modes: NO_PP },
  "badc-hare": { lang: "hare", filename: "main.ha", modes: NO_PP },
  "badc-c3": { lang: "c3", filename: "main.c3", modes: NO_PP },
  "badc-zig": { lang: "zig", filename: "main.zig", modes: NO_PP },
  "badc-fortran": { lang: "fortran", filename: "main.f90", modes: ALL },
  "badc-fortran-fixed": { lang: "fortran", filename: "main.f", modes: ALL },
  rust: { lang: "rust", filename: "main.rs", modes: NO_PP },
  "badc-asm": { lang: "asm", filename: "main.S", modes: ["check", "asm", "ssa", "pp", "build"] },
});

export const DOCUMENT_SELECTOR = Object.keys(LANGUAGES).map((language) => ({ language }));

const EXT_TO_ID = new Map([
  ...[".c", ".h"].map((e) => [e, "c"]),
  ...[".mod", ".def", ".m2", ".mi"].map((e) => [e, "badc-modula2"]),
  [".ha", "badc-hare"],
  ...[".c3", ".c3i"].map((e) => [e, "badc-c3"]),
  [".zig", "badc-zig"],
  ...[".f90", ".f95", ".f03", ".f08"].map((e) => [e, "badc-fortran"]),
  ...[".f", ".for", ".f77", ".ftn"].map((e) => [e, "badc-fortran-fixed"]),
  [".rs", "rust"],
  ...[".s", ".sx", ".asm"].map((e) => [e, "badc-asm"]),
]);

// Headers and other files a unit may include or embed.
const INCLUDED_EXTENSIONS = new Set([".h", ".inc", ".fi"]);

export function languageIdForPath(filePath) {
  return EXT_TO_ID.get(path.extname(String(filePath || "")).toLowerCase()) || null;
}

// A unit the module compiles: every source but a C header.
export function isUnitPath(filePath) {
  const id = languageIdForPath(filePath);
  return id !== null && path.extname(filePath).toLowerCase() !== ".h";
}

export function isProjectPath(filePath) {
  return languageIdForPath(filePath) !== null || INCLUDED_EXTENSIONS.has(path.extname(filePath).toLowerCase());
}

export function languageOf(doc) {
  if (!doc) return null;
  const id = LANGUAGES[doc.languageId] ? doc.languageId : languageIdForPath(doc.uri?.fsPath || doc.fileName);
  return id ? { id, ...LANGUAGES[id] } : null;
}

export function isSupportedDocument(doc) {
  const scheme = doc?.uri?.scheme;
  return (scheme === "file" || scheme === "untitled") && languageOf(doc) !== null;
}

export function supports(doc, mode) {
  return Boolean(languageOf(doc)?.modes.includes(mode));
}

// Line and block comment delimiters, and whether block comments nest.
const COMMENTS = {
  c: { line: "//", open: "/*", close: "*/" },
  modula2: { open: "(*", close: "*)", nest: true },
  hare: { line: "//" },
  c3: { line: "//", open: "/*", close: "*/", nest: true },
  zig: { line: "//" },
  fortran: { line: "!" },
  rust: { line: "//", open: "/*", close: "*/", nest: true },
};

// Each line of `text` without its comments; a fixed-form comment line is empty.
function codeLines(text, lang, fixedForm) {
  const c = COMMENTS[lang] || {};
  let depth = 0;
  return text.split(/\r?\n/).map((line) => {
    if (fixedForm && /^[Cc*!Dd]/.test(line)) return "";
    let code = "";
    for (let i = 0; i < line.length; ) {
      if (c.open && line.startsWith(c.open, i) && (depth === 0 || c.nest)) {
        depth++;
        i += c.open.length;
      } else if (depth > 0 && line.startsWith(c.close, i)) {
        depth--;
        i += c.close.length;
      } else if (depth === 0 && c.line && line.startsWith(c.line, i)) {
        break;
      } else {
        if (depth === 0) code += line[i];
        i++;
      }
    }
    return code.trim();
  });
}

// What starts a program in each language, and the CodeLens label.
const ENTRY = {
  c: (l) =>
    !l.startsWith("#") &&
    !l.endsWith(";") &&
    (/\b(?:int|void|signed|auto|static)\s+(?:[A-Za-z_]\w*\s+)*main\s*\(/.test(l) || /^main\s*\(/.test(l)) &&
    "main",
  modula2: (l) => /^MODULE\s+([A-Za-z_]\w*)/.exec(l)?.[0],
  hare: (l) => /\bexport\s+fn\s+main\s*\(/.test(l) && "main",
  c3: (l) => /\bfn\s+[^;]*\bmain\s*\(/.test(l) && !l.endsWith(";") && "main",
  zig: (l) => /^(?:pub\s+|export\s+)?fn\s+main\s*\(/.test(l) && "main",
  fortran: (l) => /^(?:[0-9]+\s+)?program\s+([A-Za-z]\w*)/i.exec(l)?.[0],
  rust: (l) => /^(?:pub(?:\([^)]*\))?\s+)?(?:(?:unsafe|extern(?:\s*"[^"]*")?)\s+)*fn\s+main\s*\(/.test(l) && "main",
};

// The lines (0-based) that start a program in `text`, with a label. A
// Modula-2 file is a program module only if MODULE is its first word.
export function findEntryPoints(text, languageId) {
  const info = LANGUAGES[languageId];
  const test = info && ENTRY[info.lang];
  if (!test || typeof text !== "string") return [];
  const out = [];
  for (const [line, code] of codeLines(text, info.lang, languageId === "badc-fortran-fixed").entries()) {
    if (!code) continue;
    const label = test(code);
    if (label) out.push({ line, label });
    if (info.lang === "modula2") break;
  }
  return out;
}
