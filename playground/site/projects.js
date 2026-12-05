// Multi-file named project storage backed by localStorage (~5 MiB per origin,
// comfortably holding 100+ projects at the 32 KiB per-project source limit).
// Automatically migrates legacy single-file storage entries (v1..v3).

import { LANGUAGES } from "./highlight.js";
import { BINARY_KINDS, TARGET_META, getStarter, isKindCompatible } from "./starters.js";

export const PROJECTS_STORAGE_KEY = "badc_playground_projects_v4";
const LEGACY_STORAGE_KEYS = [
  "badc_playground_state_v3",
  "badc_playground_state_v2",
  "badc_playground_state_v1",
];

export const MAX_PROJECT_FILES = 32;
export const MAX_PROJECTS = 64;
export const MAX_PROJECT_NAME_LEN = 48;
export const MAX_FILENAME_LEN = 64;

const encoder = new TextEncoder();

export function utf8ByteLength(str) {
  return encoder.encode(str).length;
}

export function projectTotalBytes(files) {
  let total = 0;
  for (const f of files) total += utf8ByteLength(f.content || "");
  return total;
}

const VALID_PROJECT_MODES = new Set(["run", "asm", "ssa", "pp", "build"]);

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
  if (lower.endsWith(".mod") || lower.endsWith(".def")) return "modula2";
  if (lower.endsWith(".c3") || lower.endsWith(".c3i")) return "c3";
  return Object.hasOwn(LANGUAGES, fallback) ? fallback : "c";
}

export function isCompilableFilename(filename) {
  if (typeof filename !== "string") return false;
  if (filename.endsWith(".S") || filename.endsWith(".sx")) return true;
  const lower = filename.toLowerCase();
  return lower.endsWith(".c") || lower.endsWith(".s") || lower.endsWith(".asm");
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
      : [{ name: lang === "c" ? "main.c" : defaultFilenameForLang(lang), content: getStarter(binaryKind, target) }];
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
    mode: typeof overrides.mode === "string" && VALID_PROJECT_MODES.has(overrides.mode) ? overrides.mode : "run",
    flags: typeof overrides.flags === "string" ? overrides.flags : "-O -Wall",
    lang,
    updatedAt: typeof overrides.updatedAt === "number" ? overrides.updatedAt : Date.now(),
  };
}

export function validateProjectRecord(raw, maxTotalBytes = 32 * 1024) {
  if (!raw || typeof raw !== "object") return null;
  if (!Array.isArray(raw.files) || raw.files.length === 0 || raw.files.length > MAX_PROJECT_FILES) {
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
        cliOpen: parsed.cliOpen !== false,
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

export function loadProjectStore(maxTotalBytes = 32 * 1024) {
  try {
    const raw = localStorage.getItem(PROJECTS_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (parsed && typeof parsed === "object" && Array.isArray(parsed.projects)) {
        const projects = [];
        const seenIds = new Set();
        for (const item of parsed.projects) {
          if (projects.length >= MAX_PROJECTS) break;
          const proj = validateProjectRecord(item, maxTotalBytes);
          if (!proj || seenIds.has(proj.id)) continue;
          seenIds.add(proj.id);
          projects.push(proj);
        }
        if (projects.length > 0) {
          const activeProjectId =
            typeof parsed.activeProjectId === "string" &&
            projects.some((p) => p.id === parsed.activeProjectId)
              ? parsed.activeProjectId
              : projects[0].id;
          return {
            hasSavedData: true,
            cliOpen: parsed.cliOpen !== false,
            legacyTheme: null,
            activeProjectId,
            projects,
          };
        }
      }
    }
  } catch {
    // Corrupted store -- try legacy migration or clean first visit.
  }

  const legacy = loadLegacySingleFile(maxTotalBytes);
  if (legacy) {
    return {
      hasSavedData: true,
      cliOpen: legacy.cliOpen,
      legacyTheme: legacy.themePref,
      activeProjectId: legacy.project.id,
      projects: [legacy.project],
    };
  }

  const fresh = makeDefaultProject({ id: "p_default", name: "Default" });
  return {
    hasSavedData: false,
    cliOpen: true,
    legacyTheme: null,
    activeProjectId: fresh.id,
    projects: [fresh],
  };
}

export function saveProjectStore(store) {
  try {
    const payload = JSON.stringify({
      version: 4,
      cliOpen: store.cliOpen !== false,
      activeProjectId: store.activeProjectId,
      projects: store.projects.slice(0, MAX_PROJECTS),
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
