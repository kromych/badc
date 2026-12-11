// Extension settings helpers, flag composition, and VS Code document helpers.
import os from "node:os";
import path from "node:path";
import { isCompilablePath, isHeaderPath, languageIdToBadcLang } from "./projectCollector.mjs";

export const SUPPORTED_LANGUAGE_IDS = new Set([
  "c",
  "badc-modula2",
  "badc-hare",
  "badc-c3",
  "badc-asm",
]);

export const DOCUMENT_SELECTOR = [
  { language: "c" },
  { language: "badc-modula2" },
  { language: "badc-hare" },
  { language: "badc-c3" },
  { language: "badc-asm" },
];

export const SEMANTIC_LANGUAGE_SELECTOR = [
  { language: "badc-modula2" },
  { language: "badc-hare" },
  { language: "badc-c3" },
  { language: "badc-asm" },
];

export function isSupportedDocument(doc) {
  if (!doc) return false;
  if (doc.uri?.scheme !== "file" && doc.uri?.scheme !== "untitled") return false;
  if (SUPPORTED_LANGUAGE_IDS.has(doc.languageId)) return true;
  if (doc.uri?.fsPath && (isCompilablePath(doc.uri.fsPath) || isHeaderPath(doc.uri.fsPath))) {
    return true;
  }
  return false;
}

export function getDocumentBadcLang(doc) {
  if (!doc) return "c";
  return languageIdToBadcLang(doc.languageId, doc.uri?.fsPath || doc.fileName || "");
}

/**
 * Merge the status-bar optimize toggle cleanly with user-configured flags
 * without duplicating `-O` tokens.
 */
export function composeFlags(rawFlags, optimize) {
  const base = String(rawFlags || "").trim();
  const hasExplicitOpt = /(?:^|\s)-O(?:[0123sz])?(?=\s|$)/.test(base);
  if (hasExplicitOpt) {
    if (optimize) return base.replace(/(^|\s)-O0(?=\s|$)/g, "$1-O").trim();
    return base.replace(/(^|\s)-O(?:[123sz])?(?=\s|$)/g, "$1-O0").trim();
  }
  const optFlag = optimize ? "-O" : "-O0";
  return base ? `${optFlag} ${base}` : optFlag;
}

export function expandPathVariables(rawPath, { workspaceRoot = null, baseDir = null } = {}) {
  let p = String(rawPath || "").trim();
  if (!p) return "";
  const ws = workspaceRoot || baseDir || process.cwd();
  const dir = baseDir || ws;
  p = p.replace(/\$\{workspaceFolder\}/g, ws);
  p = p.replace(/\$\{fileDirname\}/g, dir);
  if (p === "~") {
    p = os.homedir();
  } else if (p.startsWith("~/") || p.startsWith("~\\")) {
    p = path.join(os.homedir(), p.slice(2));
  }
  return path.isAbsolute(p) ? path.resolve(p) : path.resolve(ws, p);
}

export function resolvePathList(entries, ctx = {}) {
  const out = [];
  const seen = new Set();
  for (const raw of Array.isArray(entries) ? entries : []) {
    const abs = expandPathVariables(raw, ctx);
    if (!abs || seen.has(abs)) continue;
    seen.add(abs);
    out.push(abs);
  }
  return out;
}

export function normalizeLibraryNames(entries) {
  const out = [];
  const seen = new Set();
  for (const raw of Array.isArray(entries) ? entries : []) {
    const clean = String(raw || "").trim().replace(/^-l/, "");
    if (!clean || seen.has(clean)) continue;
    seen.add(clean);
    out.push(clean);
  }
  return out;
}

function quoteFlagWord(word) {
  const s = String(word);
  if (s === "" || /[\s"'\\]/.test(s)) {
    return `"${s.replace(/(["\\])/g, "\\$1")}"`;
  }
  return s;
}

/**
 * Prepend virtual `-I <dir>` and optional `-l<lib>` flags ahead of user flags
 * (always before any `--` program-argument separator).
 */
export function prependCompilerFlags(flags, { virtualIncludeDirs = [], libraries = [] } = {}) {
  const prefix = [];
  for (const dir of virtualIncludeDirs) {
    if (dir) prefix.push("-I", quoteFlagWord(dir));
  }
  for (const lib of normalizeLibraryNames(libraries)) {
    prefix.push(`-l${quoteFlagWord(lib)}`);
  }
  const rest = String(flags || "").trim();
  if (prefix.length === 0) return rest;
  return rest ? `${prefix.join(" ")} ${rest}` : prefix.join(" ");
}

export function readSettings(vscode) {
  const cfg = vscode.workspace.getConfiguration("badc");
  return {
    target: cfg.get("target", "linux-x64"),
    flags: cfg.get("flags", "-Wall"),
    optimize: cfg.get("optimize", true),
    projectScope: cfg.get("projectScope", "directory"),
    diagnosticsMode: cfg.get("diagnostics.mode", "onSave"),
    runTimeoutSeconds: Math.max(1, Number(cfg.get("runTimeoutSeconds", 15)) || 15),
    codeLensEnable: cfg.get("codeLens.enable", true),
    semanticHighlighting: cfg.get("semanticHighlighting.enable", true),
    semanticHighlightingIncludeC: cfg.get("semanticHighlighting.includeC", false),
    maxSourceKiB: Math.max(32, Number(cfg.get("limits.maxSourceKiB", 4096)) || 4096),
    maxProjectFiles: Math.max(32, Number(cfg.get("limits.maxProjectFiles", 256)) || 256),
    nativeBackend: cfg.get("native.backend", "auto"),
    cliPath: cfg.get("native.cliPath", "badc"),
    includePaths: Array.isArray(cfg.get("native.includePaths", [])) ? cfg.get("native.includePaths", []) : [],
    libraryPaths: Array.isArray(cfg.get("native.libraryPaths", [])) ? cfg.get("native.libraryPaths", []) : [],
    libraries: Array.isArray(cfg.get("native.libraries", [])) ? cfg.get("native.libraries", []) : [],
    showWelcomeOnInstall: cfg.get("showWelcomeOnInstall", true),
  };
}

export function collectDirtyBuffers(vscode) {
  const map = new Map();
  for (const doc of vscode.workspace.textDocuments || []) {
    if (doc.uri?.scheme === "file" && doc.uri.fsPath) {
      map.set(doc.uri.fsPath, doc.getText());
    }
  }
  return map;
}

export function workspaceRootForUri(vscode, uri) {
  if (uri && typeof vscode.workspace.getWorkspaceFolder === "function") {
    const folder = vscode.workspace.getWorkspaceFolder(uri);
    if (folder?.uri?.fsPath) return folder.uri.fsPath;
  }
  const first = vscode.workspace.workspaceFolders?.[0];
  return first?.uri?.fsPath || null;
}
