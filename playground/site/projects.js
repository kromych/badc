// Multi-file named project storage backed by localStorage (about 5 MiB per
// origin; a save past the origin's quota fails and is reported).
// Automatically migrates legacy single-file storage entries (v1..v3).

import { exampleEdits, expandExample } from "./example_edits.js";
import { sourceKind } from "./extensions.js";
import { LANGUAGES, langForFilename } from "./highlight.js";
import { MAX_PROJECT_BYTES, MAX_PROJECT_FILES, MAX_SAVED_BYTES, MAX_SAVED_FILES } from "./limits.js";
import {
  BINARY_KINDS,
  LANGUAGE_STARTERS,
  TARGET_META,
  getAsmStarter,
  getStarter,
  isKindCompatible,
} from "./starters.js";

export { langForFilename };

export const PROJECTS_STORAGE_KEY = "badc_playground_projects_v4";
const LEGACY_STORAGE_KEYS = [
  "badc_playground_state_v3",
  "badc_playground_state_v2",
  "badc_playground_state_v1",
];

export const MAX_PROJECTS = 64;
export const MAX_PROJECT_NAME_LEN = 48;
export const MAX_FILENAME_LEN = 64;

const encoder = new TextEncoder();

export function utf8ByteLength(str) {
  return encoder.encode(str).length;
}

// Each file's size is kept until its text changes: the page sums them at
// every key, and one key changes one file of hundreds.
const fileSizes = new WeakMap();

export function fileBytes(file) {
  const content = file.content || "";
  const known = fileSizes.get(file);
  if (known?.content === content) return known.bytes;
  const bytes = utf8ByteLength(content);
  fileSizes.set(file, { content, bytes });
  return bytes;
}

export function projectTotalBytes(files) {
  let total = 0;
  for (const f of files) total += fileBytes(f);
  return total;
}

// Whether a project of these files can be saved, or carried by a link.
export function fitsSavedProject(files) {
  return files.length <= MAX_SAVED_FILES && projectTotalBytes(files) <= MAX_SAVED_BYTES;
}

const VALID_PROJECT_MODES = new Set(["run", "asm", "ssa", "pp", "build"]);

export function normalizeProjectMode(mode, fallback = "run") {
  return typeof mode === "string" && VALID_PROJECT_MODES.has(mode) ? mode : fallback;
}

export function getStarterSourceForLang(lang, binaryKind = "exe", target = "linux-x64") {
  if (lang === "c") return getStarter(binaryKind, target);
  if (lang === "asm") return getAsmStarter(target);
  return Object.hasOwn(LANGUAGE_STARTERS, lang) ? LANGUAGE_STARTERS[lang] : getStarter(binaryKind, target);
}

export function defaultContentForNewFile(name, existingFiles = []) {
  const kind = sourceKind(name);
  const lower = String(name || "").toLowerCase();
  if (lower.endsWith(".h") || lower.endsWith(".hpp")) {
    return `#pragma once\n\n`;
  }
  if (kind === "asm_cpp") {
    return `#if defined(__APPLE__)\n#  define SYM(x) _##x\n#else\n#  define SYM(x) x\n#endif\n\n.text\n.globl SYM(helper_asm)\nSYM(helper_asm):\n    ret\n`;
  }
  if (kind === "asm") {
    return `.text\n.globl helper_asm\nhelper_asm:\n    ret\n`;
  }
  if (kind === "c") {
    const firstHeader = existingFiles.find((f) => f.name.toLowerCase().endsWith(".h"));
    return firstHeader ? `#include "${firstHeader.name}"\n\n` : `/* ${name} */\n`;
  }
  if (kind === "zig" || kind === "hare" || kind === "rust") {
    return `// ${name}\n`;
  }
  if (kind === "c3") {
    const mod = name.replace(/^.*\//, "").replace(/\.[^.]+$/, "").toLowerCase().replace(/[^a-z0-9_]/g, "_") || "helper";
    return `module ${mod};\n\n`;
  }
  if (kind === "modula2") {
    const mod = name.replace(/^.*\//, "").replace(/\.[^.]+$/, "").replace(/[^A-Za-z0-9_]/g, "") || "Helper";
    const moduleKind = lower.endsWith(".def") || lower.endsWith(".mi") ? "DEFINITION" : "IMPLEMENTATION";
    return `${moduleKind} MODULE ${mod};\n\nEND ${mod}.\n`;
  }
  return "";
}

export function uniqueProjectName(projects, baseName, excludeId = null) {
  const clean = sanitizeProjectName(baseName, "Untitled");
  const used = new Set(
    projects.filter((p) => p.id !== excludeId).map((p) => p.name.toLowerCase())
  );
  if (!used.has(clean.toLowerCase())) return clean;
  for (let n = 2; n <= 99; n++) {
    const suffix = ` ${n}`;
    const cand = `${clean.slice(0, MAX_PROJECT_NAME_LEN - suffix.length).trimEnd()}${suffix}`;
    if (!used.has(cand.toLowerCase())) return cand;
  }
  const tail = ` ${Date.now() % 1000}`;
  return `${clean.slice(0, MAX_PROJECT_NAME_LEN - tail.length).trimEnd()}${tail}`;
}

export function sanitizeFilename(raw) {
  if (typeof raw !== "string") return null;
  const trimmed = raw.trim();
  if (!trimmed || trimmed.length > MAX_FILENAME_LEN) return null;
  if (/[\x00-\x1f\x7f]/.test(trimmed)) return null;
  if (trimmed.startsWith("/") || trimmed.startsWith("\\") || trimmed.endsWith("/") || trimmed.endsWith("\\")) {
    return null;
  }
  const parts = [];
  for (const seg of trimmed.split(/[/\\]+/)) {
    if (!seg || seg === ".") continue;
    if (seg === "..") return null;
    if (!/^[A-Za-z0-9._+\-]+$/.test(seg)) return null;
    parts.push(seg);
  }
  if (parts.length === 0) return null;
  return parts.join("/");
}

export function sanitizeProjectName(raw, fallback = "Untitled") {
  if (typeof raw !== "string") return fallback;
  const cleaned = raw.replace(/[\x00-\x1f\x7f]+/g, " ").trim().slice(0, MAX_PROJECT_NAME_LEN);
  return cleaned || fallback;
}


export function isCompilableFilename(filename) {
  return sourceKind(filename) !== null;
}

export function defaultFilenameForLang(lang) {
  return Object.hasOwn(LANGUAGES, lang) ? LANGUAGES[lang].filename : "main.c";
}

export function nextAvailableFilename(files, preferred = "helper.c") {
  const used = new Set(files.map((f) => f.name.toLowerCase()));
  if (!used.has(preferred.toLowerCase())) return preferred;
  const dot = preferred.lastIndexOf(".");
  const stem = dot > 0 ? preferred.slice(0, dot) : preferred;
  const ext = dot > 0 ? preferred.slice(dot) : "";
  for (let n = 2; n <= 99; n++) {
    const cand = `${stem}${n}${ext}`;
    if (!used.has(cand.toLowerCase())) return cand;
  }
  return `file_${Date.now() % 10000}${ext || ".c"}`;
}

export function makeProjectId() {
  if (globalThis.crypto?.getRandomValues) {
    const bytes = new Uint8Array(6);
    crypto.getRandomValues(bytes);
    return (
      "p_" +
      Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("")
    );
  }
  return `p_${Date.now().toString(36)}_${Math.floor(Math.random() * 1e6).toString(36)}`;
}

export function makeDefaultProject(overrides = {}) {
  const target =
    typeof overrides.target === "string" && Object.hasOwn(TARGET_META, overrides.target)
      ? overrides.target
      : "linux-x64";
  const binaryKind =
    typeof overrides.binaryKind === "string" &&
    Object.hasOwn(BINARY_KINDS, overrides.binaryKind) &&
    isKindCompatible(overrides.binaryKind, target)
      ? overrides.binaryKind
      : "exe";
  const lang =
    typeof overrides.lang === "string" && Object.hasOwn(LANGUAGES, overrides.lang)
      ? overrides.lang
      : "c";
  const sanitizedFiles = [];
  if (Array.isArray(overrides.files)) {
    const seen = new Set();
    for (const f of overrides.files) {
      if (sanitizedFiles.length >= MAX_PROJECT_FILES) break;
      const cleanName = sanitizeFilename(f?.name);
      if (!cleanName || seen.has(cleanName.toLowerCase())) continue;
      seen.add(cleanName.toLowerCase());
      sanitizedFiles.push({ name: cleanName, content: String(f?.content ?? "") });
    }
  }
  const defaultFiles =
    sanitizedFiles.length > 0
      ? sanitizedFiles
      : [{ name: lang === "c" ? "main.c" : defaultFilenameForLang(lang), content: getStarterSourceForLang(lang, binaryKind, target) }];
  const activeFile =
    typeof overrides.activeFile === "string" &&
    defaultFiles.some((f) => f.name === overrides.activeFile)
      ? overrides.activeFile
      : defaultFiles[0].name;

  return {
    id: typeof overrides.id === "string" && overrides.id ? overrides.id : makeProjectId(),
    name: sanitizeProjectName(overrides.name, "Default"),
    files: defaultFiles,
    activeFile,
    target,
    binaryKind,
    mode: normalizeProjectMode(overrides.mode, "run"),
    flags: typeof overrides.flags === "string" ? overrides.flags : "-O -Wall",
    lang,
    updatedAt: typeof overrides.updatedAt === "number" ? overrides.updatedAt : Date.now(),
  };
}

export function validateProjectRecord(raw, maxTotalBytes = MAX_SAVED_BYTES) {
  if (!raw || typeof raw !== "object") return null;
  if (!Array.isArray(raw.files) || raw.files.length === 0 || raw.files.length > MAX_SAVED_FILES) {
    return null;
  }
  const files = [];
  const seen = new Set();
  let totalBytes = 0;
  for (const item of raw.files) {
    if (!item || typeof item !== "object" || typeof item.content !== "string") continue;
    const name = sanitizeFilename(item.name);
    if (!name || seen.has(name.toLowerCase())) continue;
    seen.add(name.toLowerCase());
    totalBytes += utf8ByteLength(item.content);
    files.push({ name, content: item.content });
  }
  if (files.length === 0 || totalBytes > maxTotalBytes) return null;
  const activeFile =
    typeof raw.activeFile === "string" && files.some((f) => f.name === raw.activeFile)
      ? raw.activeFile
      : files[0].name;
  const inferredLang = langForFilename(activeFile, typeof raw.lang === "string" ? raw.lang : "c");
  return makeDefaultProject({
    id: typeof raw.id === "string" && raw.id ? raw.id : makeProjectId(),
    name: sanitizeProjectName(raw.name, "Untitled"),
    files,
    activeFile,
    target: raw.target,
    binaryKind: raw.binaryKind,
    mode: raw.mode,
    flags: raw.flags,
    lang: inferredLang,
    updatedAt: raw.updatedAt,
  });
}

function loadLegacySingleFile(maxTotalBytes) {
  try {
    for (const key of LEGACY_STORAGE_KEYS) {
      const raw = localStorage.getItem(key);
      if (!raw) continue;
      const parsed = JSON.parse(raw);
      if (!parsed || typeof parsed !== "object" || typeof parsed.source !== "string") continue;
      if (utf8ByteLength(parsed.source) > maxTotalBytes) continue;
      const lang =
        typeof parsed.lang === "string" && Object.hasOwn(LANGUAGES, parsed.lang)
          ? parsed.lang
          : "c";
      const filename = lang === "c" ? "main.c" : defaultFilenameForLang(lang);
      return {
        cliOpen: parsed.cliOpen === true,
        themePref: parsed.themePref || parsed.theme || null,
        project: makeDefaultProject({
          id: "p_default",
          name: "Default",
          files: [{ name: filename, content: parsed.source }],
          activeFile: filename,
          target: parsed.target,
          binaryKind: parsed.binaryKind,
          mode: parsed.mode,
          flags: parsed.flags,
          lang,
        }),
      };
    }
  } catch {
    // Ignore corrupted legacy storage.
  }
  return null;
}

// Why the page cannot open the stored project `raw`, or null when it can.
function projectProblem(raw, maxTotalBytes, maxFiles = MAX_SAVED_FILES) {
  if (!raw || typeof raw !== "object" || !Array.isArray(raw.files) || raw.files.length === 0) {
    return "cannot be read";
  }
  if (raw.files.length > maxFiles) return `has more than ${maxFiles} files`;
  const names = new Set();
  let bytes = 0;
  for (const f of raw.files) {
    const name = sanitizeFilename(f?.name);
    if (!name || typeof f.content !== "string") return "has a file that cannot be read";
    if (names.has(name.toLowerCase())) return `has two files named ${name}`;
    names.add(name.toLowerCase());
    bytes += utf8ByteLength(f.content);
  }
  return bytes > maxTotalBytes ? `is larger than ${maxTotalBytes / 1024} KiB` : null;
}

export function projectSources(project) {
  if (project.base) return { example: exampleEdits(project.base, project.files) };
  return { files: project.files.map(({ name, content }) => ({ name, content })) };
}

export async function openExampleProject(record) {
  const { base, files, data } = await expandExample(record.example);
  const problem = projectProblem({ files }, MAX_PROJECT_BYTES, MAX_PROJECT_FILES);
  if (problem) throw new Error(problem);
  return { ...makeDefaultProject({ ...record, files }), base, data };
}

// The stored `records` as `projects`, and in `unopened` those the page cannot
// open: `{ record, name, problem }`, the record as it was stored.
async function openRecords(records, maxTotalBytes) {
  const projects = [];
  const unopened = [];
  const ids = new Set();
  for (const record of records) {
    let proj;
    try {
      if (projects.length >= MAX_PROJECTS) throw new Error(`is past the limit of ${MAX_PROJECTS} projects`);
      if (record?.example) {
        proj = await openExampleProject(record);
      } else {
        const problem = projectProblem(record, maxTotalBytes);
        if (problem) throw new Error(problem);
        proj = validateProjectRecord(record, maxTotalBytes);
      }
    } catch (err) {
      unopened.push({ record, name: sanitizeProjectName(record?.name, "Untitled"), problem: err.message });
      continue;
    }
    if (ids.has(proj.id)) proj.id = makeProjectId();
    ids.add(proj.id);
    projects.push(proj);
  }
  return { projects, unopened };
}

// What is stored: the parsed store, or its text as a record that cannot be
// read.
function readStoredRecords() {
  const text = localStorage.getItem(PROJECTS_STORAGE_KEY);
  if (!text) return { records: [] };
  try {
    const store = JSON.parse(text);
    if (Array.isArray(store?.projects)) {
      const kept = Array.isArray(store.unopened) ? store.unopened : [];
      return { store, records: [...store.projects, ...kept] };
    }
  } catch {
    // Kept as text.
  }
  return { records: [text] };
}

// The saved projects. Those in `unopened` stay stored, and a later load
// tries them again.
export async function loadProjectStore(maxTotalBytes = MAX_SAVED_BYTES) {
  let unopened = [];
  try {
    const { store, records } = readStoredRecords();
    const opened = await openRecords(records, maxTotalBytes);
    unopened = opened.unopened;
    const { projects } = opened;
    if (projects.length > 0) {
      const active = projects.find((p) => p.id === store.activeProjectId) ?? projects[0];
      return {
        hasSavedData: true,
        cliOpen: store.cliOpen === true,
        legacyTheme: null,
        activeProjectId: active.id,
        projects,
        unopened,
      };
    }
  } catch {
    // No storage -- a first visit.
  }

  const legacy = loadLegacySingleFile(maxTotalBytes);
  if (legacy) {
    return {
      hasSavedData: true,
      cliOpen: legacy.cliOpen,
      legacyTheme: legacy.themePref,
      activeProjectId: legacy.project.id,
      projects: [legacy.project],
      unopened,
    };
  }

  const fresh = makeDefaultProject({ id: "p_default", name: "Default" });
  return {
    hasSavedData: false,
    cliOpen: false,
    legacyTheme: null,
    activeProjectId: fresh.id,
    projects: [fresh],
    unopened,
  };
}

// The number of projects saved in this browser.
export function savedProjectCount() {
  try {
    return readStoredRecords().records.length;
  } catch {
    return 0;
  }
}

export function saveProjectStore(store) {
  try {
    const payload = JSON.stringify({
      version: 4,
      cliOpen: store.cliOpen === true,
      activeProjectId: store.activeProjectId,
      projects: store.projects.slice(0, MAX_PROJECTS).map((p) => {
        const { base, data, files, ...settings } = p;
        return { ...settings, mode: normalizeProjectMode(p.mode), ...projectSources(p) };
      }),
      ...(store.unopened?.length ? { unopened: store.unopened.map((u) => u.record) } : {}),
    });
    localStorage.setItem(PROJECTS_STORAGE_KEY, payload);
    return { ok: true, bytes: payload.length };
  } catch (err) {
    return {
      ok: false,
      error: err instanceof Error ? err.message : "storage quota exceeded",
    };
  }
}
