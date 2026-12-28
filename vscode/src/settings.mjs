// Settings, and the request a command sends for a document: its project,
// target and flags.
import os from "node:os";
import path from "node:path";
import { languageOf } from "./languages.mjs";
import { collectProject } from "./project.mjs";

// The caps set through the module's `wasm_set_limits`; they bound a project.
export const HOST_LIMITS = Object.freeze({ maxSourceBytes: 16 << 20, maxProjectFiles: 512 });

export function readSettings(vscode) {
  const cfg = vscode.workspace.getConfiguration("badc");
  const list = (key) => (Array.isArray(cfg.get(key, [])) ? cfg.get(key, []) : []);
  return {
    target: cfg.get("target", "linux-x64"),
    flags: cfg.get("flags", "-Wall"),
    optimize: cfg.get("optimize", true),
    projectScope: cfg.get("projectScope", "directory"),
    includePaths: list("includePaths"),
    libraryPaths: list("libraryPaths"),
    libraries: list("libraries"),
    buildBackend: cfg.get("build.backend", "wasm"),
    cliPath: String(cfg.get("cli.path", "") || "").trim(),
    runTimeoutSeconds: Math.max(1, Number(cfg.get("runTimeoutSeconds", 20)) || 20),
    codeLens: cfg.get("codeLens.enable", true),
    diagnosticsMode: cfg.get("diagnostics.mode", "onSave"),
    semanticHighlighting: cfg.get("semanticHighlighting.enable", true),
    semanticHighlightingAlso: Object.entries({ c: "includeC", rust: "includeRust" })
      .filter(([, key]) => cfg.get(`semanticHighlighting.${key}`, false))
      .map(([id]) => id),
  };
}

// `flags` optimized as `optimize` says: an -O level the flags give is kept
// when optimizing, and -O0 replaces it when not.
export function composeFlags(flags, optimize) {
  const base = String(flags || "").trim();
  if (!/(^|\s)-O[0123sz]?(?=\s|$)/.test(base)) return [optimize ? "-O" : "-O0", base].filter(Boolean).join(" ");
  return optimize ? base.replace(/(^|\s)-O0(?=\s|$)/g, "$1-O") : base.replace(/(^|\s)-O[123sz]?(?=\s|$)/g, "$1-O0");
}

// `raw` with ${workspaceFolder}, ${fileDirname} and a leading `~`
// expanded, made absolute against the workspace.
export function expandPath(raw, { workspaceRoot = null, baseDir = null } = {}) {
  let p = String(raw || "").trim();
  if (!p) return "";
  const ws = workspaceRoot || baseDir || process.cwd();
  p = p.replaceAll("${workspaceFolder}", ws).replaceAll("${fileDirname}", baseDir || ws);
  if (p === "~" || p.startsWith("~/") || p.startsWith("~\\")) p = path.join(os.homedir(), p.slice(1));
  return path.resolve(ws, p);
}

export function resolvePathList(entries, ctx) {
  return [...new Set((entries || []).map((e) => expandPath(e, ctx)).filter(Boolean))];
}

export function quoteFlag(word) {
  const s = String(word);
  return s === "" || /[\s"'\\]/.test(s) ? `"${s.replace(/(["\\])/g, "\\$1")}"` : s;
}

export function collectDirtyBuffers(vscode) {
  const map = new Map();
  for (const doc of vscode.workspace.textDocuments || []) {
    if (doc.uri?.scheme === "file" && doc.isDirty !== false) map.set(doc.uri.fsPath, doc.getText());
  }
  return map;
}

export function workspaceRootForUri(vscode, uri) {
  const folder = uri ? vscode.workspace.getWorkspaceFolder?.(uri) : null;
  return folder?.uri?.fsPath || vscode.workspace.workspaceFolders?.[0]?.uri?.fsPath || null;
}

// What a request for `doc` sends: the status bar's target and -O, the
// project, and `prefix`, `-I` per mounted directory, then `flags` or the
// settings' flags.
export function prepareRequest(vscode, doc, session, { prefix = [], scope = null, flags: own = null } = {}) {
  const settings = readSettings(vscode);
  const language = languageOf(doc);
  const wsRoot = workspaceRootForUri(vscode, doc.uri);
  const isFile = doc.uri.scheme === "file";
  const baseDir = isFile ? path.dirname(doc.uri.fsPath) : wsRoot;
  const includePaths = resolvePathList(settings.includePaths, { workspaceRoot: wsRoot, baseDir });
  const project = collectProject({
    activeFilePath: isFile ? doc.uri.fsPath : null,
    activeContent: doc.getText(),
    languageId: language?.id || "c",
    workspaceRoot: wsRoot,
    scope: scope || settings.projectScope,
    includePaths,
    dirtyBuffers: collectDirtyBuffers(vscode),
    maxFiles: HOST_LIMITS.maxProjectFiles,
    maxBytes: HOST_LIMITS.maxSourceBytes,
  });
  const words = [...prefix, ...project.includeDirs.flatMap((d) => ["-I", quoteFlag(d)])];
  const flags = [...words, composeFlags(own ?? settings.flags, session.optimize)].filter(Boolean).join(" ");
  return { settings, language, project, includePaths, target: session.target, flags };
}
