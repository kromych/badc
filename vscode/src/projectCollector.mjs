// Project file discovery, dirty-buffer merging, virtual-path mapping, and
// entry-point detection for CodeLens across C, Modula-2, Hare, C3, and Asm.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

export const COMPILABLE_EXTENSIONS = new Set([
  ".c",
  ".s",
  ".S",
  ".sx",
  ".asm",
  ".mod",
  ".m2",
  ".mi",
  ".def",
  ".ha",
  ".c3",
  ".c3i",
]);

export const HEADER_EXTENSIONS = new Set([".h", ".hpp", ".hh", ".inc"]);

const IGNORED_DIRS = new Set([
  ".git",
  ".hg",
  ".svn",
  ".vscode",
  ".claude",
  "node_modules",
  "target",
  "dist",
  "build",
  "out",
  "__pycache__",
]);

const INCLUDE_RE = /^\s*#\s*(?:include|include_next|embed)\s*(?:"([^"]+)"|<([^>]+)>)/gm;

export function isCompilablePath(filePath) {
  if (!filePath) return false;
  if (filePath.endsWith(".S") || filePath.endsWith(".sx")) return true;
  return COMPILABLE_EXTENSIONS.has(path.extname(filePath).toLowerCase());
}

export function isHeaderPath(filePath) {
  if (!filePath) return false;
  return HEADER_EXTENSIONS.has(path.extname(filePath).toLowerCase());
}

export function isProjectSourcePath(filePath) {
  return isCompilablePath(filePath) || isHeaderPath(filePath);
}

export function languageForPath(filePath) {
  if (!filePath) return "c";
  if (filePath.endsWith(".S") || filePath.endsWith(".sx")) return "asm";
  const ext = path.extname(filePath).toLowerCase();
  if (ext === ".c" || HEADER_EXTENSIONS.has(ext)) return "c";
  if (ext === ".s" || ext === ".asm") return "asm";
  if (ext === ".mod" || ext === ".def" || ext === ".m2" || ext === ".mi") return "modula2";
  if (ext === ".ha") return "hare";
  if (ext === ".c3" || ext === ".c3i") return "c3";
  return "c";
}

export function languageIdToBadcLang(languageId, filePath = "") {
  switch (languageId) {
    case "c":
      return "c";
    case "badc-modula2":
      return "modula2";
    case "badc-hare":
      return "hare";
    case "badc-c3":
      return "c3";
    case "badc-asm":
      return "asm";
    default:
      return languageForPath(filePath);
  }
}

function sanitizeSegment(seg) {
  return seg.replace(/[^A-Za-z0-9._+\- ]/g, "_");
}

function toPosixRelative(baseDir, absPath) {
  const rel = path.relative(baseDir, absPath);
  if (!rel || rel.startsWith("..") || path.isAbsolute(rel)) return null;
  const parts = rel
    .split(path.sep)
    .filter((s) => s && s !== "." && s !== "..")
    .map(sanitizeSegment);
  if (parts.length === 0) return null;
  const joined = parts.join("/");
  return joined.length <= 256 ? joined : null;
}

function readContent(absPath, dirtyBuffers) {
  const norm = path.resolve(absPath);
  if (dirtyBuffers && dirtyBuffers.has(norm)) {
    return dirtyBuffers.get(norm);
  }
  return readFileSync(norm, "utf8");
}

function walkSources(dir, maxFiles, out) {
  if (out.length >= maxFiles) return;
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  entries.sort((a, b) => a.name.localeCompare(b.name));
  for (const ent of entries) {
    if (out.length >= maxFiles) break;
    if (ent.name.startsWith(".") && ent.name !== ".") continue;
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) {
      if (!IGNORED_DIRS.has(ent.name)) walkSources(full, maxFiles, out);
    } else if (ent.isFile() && isProjectSourcePath(full)) {
      out.push(path.resolve(full));
    }
  }
}

function gatherLocalIncludes(
  entryAbsPath,
  baseDir,
  includePaths,
  dirtyBuffers,
  addedSet,
  filesOut,
  mapV2F,
  mapF2V,
  virtualIncludeDirs,
  maxFiles,
  maxBytes,
  state
) {
  const queue = [path.resolve(entryAbsPath)];
  const visited = new Set();

  const tryMountFile = (cand, forcedVirtualPath = null) => {
    if (addedSet.has(cand)) {
      queue.push(cand);
      return true;
    }
    const inDirty = Boolean(dirtyBuffers && dirtyBuffers.has(cand));
    if (!inDirty) {
      if (!existsSync(cand)) return false;
      try {
        if (!statSync(cand).isFile()) return false;
      } catch {
        return false;
      }
    }
    const vpath = forcedVirtualPath || toPosixRelative(baseDir, cand);
    if (!vpath) return false;
    if (mapV2F.has(vpath)) return true;
    let text;
    try {
      text = readContent(cand, dirtyBuffers);
    } catch {
      return false;
    }
    const sz = Buffer.byteLength(text, "utf8");
    if (state.totalBytes + sz > maxBytes) return false;
    state.totalBytes += sz;
    addedSet.add(cand);
    mapV2F.set(vpath, cand);
    mapF2V.set(cand, vpath);
    filesOut.push({ name: vpath, content: text });
    queue.push(cand);
    return true;
  };

  while (queue.length > 0 && filesOut.length < maxFiles) {
    const cur = queue.shift();
    if (visited.has(cur)) continue;
    visited.add(cur);
    let content;
    try {
      content = readContent(cur, dirtyBuffers);
    } catch {
      continue;
    }
    const curDir = path.dirname(cur);
    INCLUDE_RE.lastIndex = 0;
    let m;
    while ((m = INCLUDE_RE.exec(content)) !== null) {
      if (filesOut.length >= maxFiles) break;
      const quoted = m[1];
      const angled = m[2];
      const inc = quoted || angled;
      if (!inc) continue;

      let resolved = false;
      if (quoted) {
        for (const cand of [path.resolve(curDir, inc), path.resolve(baseDir, inc)]) {
          if (tryMountFile(cand)) {
            resolved = true;
            break;
          }
        }
      }
      if (resolved) continue;

      // Search configured `-I` includePaths for both `"header.h"` (including
      // siblings relative to `curDir` inside an include root) and `<header.h>`.
      for (let k = 0; k < includePaths.length; k++) {
        const incDir = includePaths[k];
        const incCands = quoted
          ? [path.resolve(curDir, inc), path.resolve(incDir, inc)]
          : [path.resolve(incDir, inc)];
        let matched = false;
        for (const cand of incCands) {
          const relInsideInc = toPosixRelative(incDir, cand);
          if (!relInsideInc) continue;
          const vdir = `__badc_inc_${k}`;
          const vpath = `${vdir}/${relInsideInc}`;
          if (tryMountFile(cand, vpath)) {
            virtualIncludeDirs.add(vdir);
            matched = true;
            break;
          }
        }
        if (matched) break;
      }
    }
  }
}

/**
 * Collect project files and build virtual <-> filesystem path maps.
 *
 * Options:
 * - activeFilePath: absolute path (or null for untitled buffers)
 * - activeContent: current text of the active editor (optional override)
 * - activeLanguage: "c" | "modula2" | "hare" | "c3" | "asm"
 * - workspaceRoot: workspace folder path (optional)
 * - scope: "directory" | "singleFile" | "workspace" (default "directory")
 * - explicitFiles: optional list of absolute file paths (e.g. from launch.json)
 * - dirtyBuffers: Map<absPath, string> of unsaved open editors
 * - maxFiles / maxBytes: safety caps
 */
export function collectProject({
  activeFilePath = null,
  activeContent = null,
  activeLanguage = "c",
  workspaceRoot = null,
  scope = "directory",
  explicitFiles = null,
  includePaths = [],
  dirtyBuffers = null,
  maxFiles = 256,
  maxBytes = 4 * 1024 * 1024,
} = {}) {
  const virtualToFs = new Map();
  const fsToVirtual = new Map();
  const virtualIncludeDirs = new Set();
  const files = [];
  const state = { totalBytes: 0 };
  const resolvedIncludePaths = (Array.isArray(includePaths) ? includePaths : [])
    .filter((p) => typeof p === "string" && p.trim())
    .map((p) => path.resolve(p));

  if (!activeFilePath && (!explicitFiles || explicitFiles.length === 0)) {
    const defaults = {
      c: "main.c",
      modula2: "Main.mod",
      hare: "main.ha",
      c3: "main.c3",
      asm: "main.s",
    };
    const name = defaults[activeLanguage] || "main.c";
    const content = activeContent ?? "";
    const baseDir = workspaceRoot || process.cwd();
    const entry = { name, content };
    files.push(entry);
    state.totalBytes = Buffer.byteLength(content, "utf8");
    if (resolvedIncludePaths.length > 0) {
      const syntheticPath = path.join(baseDir, name);
      const syntheticDirty = new Map([[syntheticPath, content]]);
      gatherLocalIncludes(
        syntheticPath,
        baseDir,
        resolvedIncludePaths,
        syntheticDirty,
        new Set([syntheticPath]),
        files,
        virtualToFs,
        fsToVirtual,
        virtualIncludeDirs,
        maxFiles,
        maxBytes,
        state
      );
    }
    return {
      baseDir,
      activeFile: name,
      files,
      virtualToFs,
      fsToVirtual,
      virtualIncludeDirs: [...virtualIncludeDirs],
      totalBytes: state.totalBytes,
    };
  }

  const normalizedDirty = new Map();
  if (dirtyBuffers) {
    for (const [k, v] of dirtyBuffers.entries()) {
      normalizedDirty.set(path.resolve(k), v);
    }
  }
  const activeAbs = activeFilePath ? path.resolve(activeFilePath) : null;
  if (activeAbs && activeContent !== null && activeContent !== undefined) {
    normalizedDirty.set(activeAbs, activeContent);
  }

  const baseDir =
    scope === "workspace" && workspaceRoot
      ? path.resolve(workspaceRoot)
      : activeAbs
        ? path.dirname(activeAbs)
        : path.resolve(workspaceRoot || path.dirname(explicitFiles[0]));

  const candidatePaths = [];
  if (Array.isArray(explicitFiles) && explicitFiles.length > 0) {
    for (const f of explicitFiles) {
      candidatePaths.push(path.isAbsolute(f) ? path.resolve(f) : path.resolve(baseDir, f));
    }
    if (activeAbs && !candidatePaths.includes(activeAbs)) {
      candidatePaths.unshift(activeAbs);
    }
  } else if (scope === "singleFile") {
    if (activeAbs) candidatePaths.push(activeAbs);
  } else if (scope === "workspace") {
    if (activeAbs) candidatePaths.push(activeAbs);
    walkSources(baseDir, maxFiles, candidatePaths);
  } else {
    // "directory": active file + sibling source/header files in the same folder.
    if (activeAbs) candidatePaths.push(activeAbs);
    try {
      const entries = readdirSync(baseDir, { withFileTypes: true });
      entries.sort((a, b) => a.name.localeCompare(b.name));
      for (const ent of entries) {
        if (ent.isFile()) {
          const full = path.resolve(baseDir, ent.name);
          if (isProjectSourcePath(full)) candidatePaths.push(full);
        }
      }
    } catch {
      // Directory unreadable or untitled file.
    }
  }

  // Also include unsaved open files inside baseDir for directory/workspace scopes.
  if (scope !== "singleFile") {
    for (const abs of normalizedDirty.keys()) {
      if (isProjectSourcePath(abs)) {
        const inside = scope === "workspace" ? toPosixRelative(baseDir, abs) !== null : path.dirname(abs) === baseDir;
        if (inside) candidatePaths.push(abs);
      }
    }
  }

  const added = new Set();
  for (const abs of candidatePaths) {
    if (files.length >= maxFiles) break;
    if (added.has(abs)) continue;
    let vpath = toPosixRelative(baseDir, abs);
    if (!vpath) {
      if (abs === activeAbs) {
        vpath = sanitizeSegment(path.basename(abs));
      } else {
        continue;
      }
    }
    if (virtualToFs.has(vpath)) continue;
    let content;
    try {
      content = readContent(abs, normalizedDirty);
    } catch {
      continue;
    }
    const sz = Buffer.byteLength(content, "utf8");
    if (state.totalBytes + sz > maxBytes) {
      if (abs !== activeAbs) continue;
    }
    state.totalBytes += sz;
    added.add(abs);
    virtualToFs.set(vpath, abs);
    fsToVirtual.set(abs, vpath);
    files.push({ name: vpath, content });
  }

  // Follow `#include "..."`, `#include <...>`, and `#embed "..."` from every
  // added file against local dirs and configured `-I` includePaths.
  for (const abs of [...added]) {
    gatherLocalIncludes(
      abs,
      baseDir,
      resolvedIncludePaths,
      normalizedDirty,
      added,
      files,
      virtualToFs,
      fsToVirtual,
      virtualIncludeDirs,
      maxFiles,
      maxBytes,
      state
    );
  }

  const activeFile = (activeAbs && fsToVirtual.get(activeAbs)) || files[0]?.name || "main.c";
  return {
    baseDir,
    activeFile,
    files,
    virtualToFs,
    fsToVirtual,
    virtualIncludeDirs: [...virtualIncludeDirs],
    totalBytes: state.totalBytes,
  };
}

/**
 * Find runnable entry points in a source document for CodeLens.
 * Returns array of `{ line, label }` with 0-based line indices.
 */
export function findEntryPoints(text, lang) {
  if (typeof text !== "string" || !text) return [];
  const entries = [];
  const lines = text.split(/\r?\n/);

  if (lang === "modula2") {
    let commentDepth = 0;
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      let j = 0;
      let code = "";
      while (j < line.length) {
        if (line[j] === "(" && line[j + 1] === "*") {
          commentDepth++;
          j += 2;
        } else if (commentDepth > 0 && line[j] === "*" && line[j + 1] === ")") {
          commentDepth--;
          j += 2;
        } else if (commentDepth === 0) {
          code += line[j++];
        } else {
          j++;
        }
      }
      const trimmed = code.trim();
      if (!trimmed) continue;
      if (/^(?:DEFINITION|IMPLEMENTATION|FOREIGN)\b/.test(trimmed)) break;
      const m = /^MODULE\s+([A-Za-z_][A-Za-z0-9_]*)/.exec(trimmed);
      if (m) {
        entries.push({ line: i, label: `MODULE ${m[1]}` });
      }
      break;
    }
    return entries;
  }

  if (lang === "hare") {
    for (let i = 0; i < lines.length; i++) {
      const stripped = lines[i].replace(/\/\/.*$/, "");
      if (/\bexport\s+fn\s+main\s*\(/.test(stripped)) {
        entries.push({ line: i, label: "main" });
      }
    }
    return entries;
  }

  if (lang === "c3") {
    let inBlock = 0;
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      if (line.includes("/*")) inBlock++;
      const clean = inBlock === 0 ? line.replace(/\/\/.*$/, "") : "";
      if (line.includes("*/") && inBlock > 0) inBlock--;
      if (/\bfn\s+[^;]*\bmain\s*\(/.test(clean) && !/;\s*$/.test(clean.trim())) {
        entries.push({ line: i, label: "main" });
      }
    }
    return entries;
  }

  if (lang === "c") {
    let inBlock = false;
    for (let i = 0; i < lines.length; i++) {
      let line = lines[i];
      if (inBlock) {
        const end = line.indexOf("*/");
        if (end < 0) continue;
        line = line.slice(end + 2);
        inBlock = false;
      }
      line = line.replace(/\/\*.*?\*\//g, "");
      const open = line.indexOf("/*");
      if (open >= 0) {
        line = line.slice(0, open);
        inBlock = true;
      }
      line = line.replace(/\/\/.*$/, "").trim();
      if (!line || line.startsWith("#")) continue;
      if (
        /\b(?:int|void|signed|auto|static)\s+(?:[A-Za-z_][A-Za-z0-9_]*\s+)*main\s*\(/.test(line) ||
        /^main\s*\(/.test(line)
      ) {
        if (!line.endsWith(";")) {
          entries.push({ line: i, label: "main" });
        }
      }
    }
  }

  return entries;
}
