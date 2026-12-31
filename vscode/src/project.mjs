// The files a request sends: the active file, its siblings or the
// workspace's sources, and the files they include, each under a project
// path, with unsaved editor text in place of the file's. A project has one
// Rust crate, from which only files that its root reaches are sent.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { LANGUAGES, isProjectPath, languageIdForPath } from "./languages.mjs";
import { commonDirectory, crateBeside, crateFiles, crateRoot } from "./rustCrate.mjs";

const IGNORED_DIRS = new Set(["node_modules", "target", "dist", "build", "out", "__pycache__"]);

// The references a file makes to other files: C's `#include` and `#embed`
// (also in preprocessed Fortran and assembly), Fortran's INCLUDE line, and
// Zig's `@import` and `@embedFile` of a path.
const FORTRAN = ["badc-fortran", "badc-fortran-fixed"];
const REFERENCES = [
  { re: /^[ \t]*#[ \t]*(?:include|include_next|embed)[ \t]*(?:"([^"]+)"|<([^>]+)>)/gm },
  { re: /^[ \t]*include[ \t]*(?:'([^']+)'|"([^"]+)")/gim, quotedOnly: true, langs: FORTRAN },
  { re: /@(?:import|embedFile)\(\s*"([^"]+\.[A-Za-z0-9]+)"\s*\)/g, quotedOnly: true, langs: ["badc-zig"] },
];

// A `.mod` file is a Modula-2 module only if it starts like one; a Fortran
// compiler writes its module files under the same extension.
export function isModula2Text(text) {
  let rest = String(text);
  for (;;) {
    rest = rest.trimStart();
    if (!rest.startsWith("(*")) break;
    const end = rest.indexOf("*)");
    rest = end < 0 ? "" : rest.slice(end + 2);
  }
  return /^(?:MODULE|IMPLEMENTATION|DEFINITION|FOREIGN)\b/.test(rest);
}

function projectPath(baseDir, abs) {
  const rel = path.relative(baseDir, abs);
  if (!rel || rel.startsWith("..") || path.isAbsolute(rel)) return null;
  const joined = rel.split(path.sep).join("/");
  return joined.length <= 256 && /^[A-Za-z0-9._+\- /]+$/.test(joined) ? joined : null;
}

function listSources(dir, recurse, out) {
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name));
  } catch {
    return;
  }
  for (const ent of entries) {
    if (ent.name.startsWith(".")) continue;
    const full = path.join(dir, ent.name);
    if (ent.isDirectory() && recurse && !IGNORED_DIRS.has(ent.name)) listSources(full, true, out);
    else if (ent.isFile() && isProjectPath(full)) out.push(path.resolve(full));
  }
}

// The text at `abs`, an unsaved buffer's before the file's; null for none.
function readText(abs, dirty) {
  if (dirty.has(abs)) return dirty.get(abs);
  try {
    return statSync(abs).isFile() ? readFileSync(abs, "utf8") : null;
  } catch {
    return null;
  }
}

class Project {
  constructor(baseDir, { maxFiles, maxBytes, dirty }) {
    this.baseDir = baseDir;
    this.files = [];
    this.virtualToFs = new Map();
    this.fsToVirtual = new Map();
    this.includeDirs = [];
    this.skipped = [];
    this.totalBytes = 0;
    this.limits = { maxFiles, maxBytes };
    this.dirty = dirty;
  }

  // Add the file at `abs` as `vpath`; false if it cannot be read or is not
  // a source, and recorded in `skipped` if it does not fit the caps.
  add(abs, vpath) {
    if (this.fsToVirtual.has(abs)) return true;
    if (!vpath || this.virtualToFs.has(vpath)) return false;
    const text = readText(abs, this.dirty);
    if (text === null) return false;
    if (path.extname(abs).toLowerCase() === ".mod" && !isModula2Text(text)) return false;
    const size = Buffer.byteLength(text, "utf8");
    if (this.files.length >= this.limits.maxFiles || this.totalBytes + size > this.limits.maxBytes) {
      this.skipped.push(abs);
      return false;
    }
    this.totalBytes += size;
    this.virtualToFs.set(vpath, abs);
    this.fsToVirtual.set(abs, vpath);
    this.files.push({ name: vpath, content: text });
    return true;
  }

  // Add what `abs` references, transitively: a quoted name from the
  // referencing file's directory, then from the project's root; any name
  // from the include directories, each mounted as `__badc_inc_<k>`.
  follow(abs, includeDirs) {
    const queue = [abs];
    const seen = new Set();
    while (queue.length > 0) {
      const cur = queue.shift();
      if (seen.has(cur)) continue;
      seen.add(cur);
      const text = readText(cur, this.dirty);
      if (text === null) continue;
      const lang = languageIdForPath(cur);
      for (const { re, quotedOnly, langs } of REFERENCES) {
        if (langs && !langs.includes(lang)) continue;
        for (const m of text.matchAll(re)) {
          const name = m[1] || m[2];
          const quoted = quotedOnly || m[1] !== undefined;
          const found = this.#resolve(name, quoted ? [path.dirname(cur), this.baseDir] : [], includeDirs);
          if (found) queue.push(found);
        }
      }
    }
  }

  #resolve(name, localDirs, includeDirs) {
    for (const dir of localDirs) {
      const abs = path.resolve(dir, name);
      if ((this.dirty.has(abs) || existsSync(abs)) && this.add(abs, projectPath(this.baseDir, abs))) return abs;
    }
    for (const [k, dir] of includeDirs.entries()) {
      const abs = path.resolve(dir, name);
      const inside = projectPath(dir, abs);
      if (!inside || !(this.dirty.has(abs) || existsSync(abs))) continue;
      const mount = `__badc_inc_${k}`;
      if (this.add(abs, `${mount}/${inside}`)) {
        if (!this.includeDirs.includes(mount)) this.includeDirs.push(mount);
        return abs;
      }
    }
    return null;
  }
}

// The project of a request. `activeFilePath` is null for an unsaved buffer
// in `languageId`; `scope` is "directory", "singleFile" or "workspace";
// `explicitFiles` replace the scope's; `dirtyBuffers` maps a path to text.
// The active file of a request in Rust is the root of its crate, as a module
// does not compile alone; `crateRoot` is the path of the root.
export function collectProject({
  activeFilePath = null,
  activeContent = null,
  languageId = "c",
  workspaceRoot = null,
  scope = "directory",
  explicitFiles = null,
  includePaths = [],
  dirtyBuffers = null,
  maxFiles = 512,
  maxBytes = 16 << 20,
} = {}) {
  const dirty = new Map([...(dirtyBuffers || new Map())].map(([k, v]) => [path.resolve(k), v]));
  const activeAbs = activeFilePath ? path.resolve(activeFilePath) : null;
  if (!activeAbs) {
    // An unsaved buffer stands for a file in the workspace's root.
    const baseDir = path.resolve(workspaceRoot || process.cwd());
    const stand = path.join(baseDir, LANGUAGES[languageId]?.filename || "main.c");
    dirty.set(stand, activeContent ?? "");
    const p = collectProject({ activeFilePath: stand, languageId, workspaceRoot: baseDir,
      scope: "singleFile", includePaths, dirtyBuffers: dirty, maxFiles, maxBytes });
    p.virtualToFs.delete(p.activeFile);
    p.fsToVirtual.delete(stand);
    return p;
  }
  if (activeContent !== null && activeContent !== undefined) dirty.set(activeAbs, activeContent);

  const read = (abs) => readText(abs, dirty);
  const isRust = (abs) => languageIdForPath(abs) === "rust";
  const lead = isRust(activeAbs) ? crateRoot(activeAbs, read) : activeAbs;
  const scopeDir = scope === "workspace" && workspaceRoot ? path.resolve(workspaceRoot) : path.dirname(lead);
  const sources = [lead];
  if (explicitFiles?.length) {
    sources.push(...explicitFiles.map((f) => path.resolve(scopeDir, f)));
  } else if (scope !== "singleFile") {
    listSources(scopeDir, scope === "workspace", sources);
    for (const abs of dirty.keys()) {
      const inside = scope === "workspace" ? projectPath(scopeDir, abs) : path.dirname(abs) === scopeDir;
      if (inside && isProjectPath(abs)) sources.push(abs);
    }
  }
  const root = isRust(lead) ? lead : crateBeside(sources.filter(isRust));
  const crate = root ? crateFiles(root, read) : [];
  const baseDir = commonDirectory(scopeDir, crate);
  const project = new Project(baseDir, { maxFiles, maxBytes, dirty });
  for (const abs of [lead, ...crate, ...sources.filter((f) => !isRust(f))]) {
    project.add(abs, projectPath(baseDir, abs) || path.basename(abs).replace(/[^A-Za-z0-9._+\- ]/g, "_"));
  }
  const dirs = includePaths.filter((p) => typeof p === "string" && p.trim()).map((p) => path.resolve(p));
  for (const abs of [...project.fsToVirtual.keys()]) project.follow(abs, dirs);

  return {
    baseDir,
    activeFile: project.fsToVirtual.get(lead) || project.files[0]?.name || null,
    crateRoot: root,
    files: project.files,
    virtualToFs: project.virtualToFs,
    fsToVirtual: project.fsToVirtual,
    includeDirs: project.includeDirs,
    skipped: project.skipped,
    totalBytes: project.totalBytes,
  };
}
