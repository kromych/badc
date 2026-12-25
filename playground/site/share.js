// Zero-backend shareable URL link encoding/decoding in the URL hash fragment.
// Uses native deflate-raw CompressionStream when available (#v1z=...) with
// uncompressed base64url fallback (#v1u=...), plus streaming decompression
// caps to defend against malformed or adversarial decompression bombs. A
// bundled example travels by name: #ex=<id>&l=<lang>, with the settings that
// differ from the example's own.

import { exampleBase, linkedExampleEdits } from "./example_edits.js";
import { LANGUAGES } from "./highlight.js";
import { MAX_SAVED_BYTES, MAX_SAVED_FILES } from "./limits.js";
import { fitsSavedProject, openExampleProject, sanitizeFilename, sanitizeProjectName } from "./projects.js";
import { BINARY_KINDS, EXAMPLES, TARGET_META, exampleLanguages, exampleVariant, isKindCompatible, loadExampleVariant } from "./starters.js";

export const VALID_MODES = new Set(["run", "debug", "asm", "ssa", "pp", "build"]);
const MAX_FLAGS_LEN = 512;
const MAX_HASH_CHARS = 512 * 1024;
const MAX_DECOMPRESSED_BYTES = 320 * 1024;
const DEFAULT_FLAGS = "-O -Wall";

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: true });

function toBase64Url(bytes) {
  let bin = "";
  const chunk = 0x4000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromBase64Url(str) {
  if (!/^[A-Za-z0-9_-]+$/.test(str)) {
    throw new Error("invalid base64url characters");
  }
  const pad = (4 - (str.length % 4)) % 4;
  const b64 = str.replace(/-/g, "+").replace(/_/g, "/") + "=".repeat(pad);
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    out[i] = bin.charCodeAt(i);
  }
  return out;
}

async function readStreamCapped(stream, maxBytes) {
  const reader = stream.getReader();
  const chunks = [];
  let total = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      total += value.byteLength;
      if (total > maxBytes) {
        await reader.cancel();
        throw new Error("decompressed share payload exceeds size limit");
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }
  const merged = new Uint8Array(total);
  let off = 0;
  for (const c of chunks) {
    merged.set(c, off);
    off += c.byteLength;
  }
  return merged;
}

async function deflateRaw(bytes) {
  if (typeof CompressionStream === "undefined") return null;
  try {
    const cs = new CompressionStream("deflate-raw");
    const writer = cs.writable.getWriter();
    const writePromise = writer.write(bytes).then(() => writer.close());
    const readPromise = readStreamCapped(cs.readable, MAX_DECOMPRESSED_BYTES);
    const [, compressed] = await Promise.all([writePromise, readPromise]);
    return compressed;
  } catch {
    return null;
  }
}

async function inflateRaw(bytes) {
  if (typeof DecompressionStream === "undefined") {
    throw new Error("this browser cannot decode compressed share links");
  }
  const ds = new DecompressionStream("deflate-raw");
  const writer = ds.writable.getWriter();
  const readPromise = readStreamCapped(ds.readable, MAX_DECOMPRESSED_BYTES);
  // Suppress write rejection if readPromise cancels early on an oversized stream.
  const writePromise = writer.write(bytes).then(() => writer.close()).catch(() => {});
  const out = await readPromise;
  await writePromise;
  return out;
}

function checkSharedEdits(example) {
  const changed = example.entries.filter((entry) => !Number.isInteger(entry));
  if (!fitsSavedProject(changed)) {
    throw new Error(`edits exceed ${MAX_SAVED_BYTES / 1024} KiB in ${MAX_SAVED_FILES} changed files`);
  }
}

export async function encodeShareHash(state) {
  const payload = {};
  const hasMultiFiles = Array.isArray(state.files) && state.files.length > 1;
  if (state.base) {
    const example = linkedExampleEdits(state.base, state.files);
    checkSharedEdits(example);
    payload.example = example;
    payload.a = state.activeFile;
  } else if (hasMultiFiles) {
    if (state.files.length > MAX_SAVED_FILES) {
      throw new Error(`project exceeds maximum of ${MAX_SAVED_FILES} files`);
    }
    const cleanFiles = [];
    const seen = new Set();
    let totalBytes = 0;
    for (const f of state.files) {
      const name = sanitizeFilename(f?.name);
      if (!name) throw new Error(`invalid filename "${f?.name}"`);
      const lower = name.toLowerCase();
      if (seen.has(lower)) throw new Error(`duplicate filename "${name}"`);
      seen.add(lower);
      const content = String(f?.content ?? "");
      totalBytes += encoder.encode(content).length;
      cleanFiles.push({ n: name, c: content });
    }
    if (totalBytes > MAX_SAVED_BYTES) {
      throw new Error(`source exceeds the ${MAX_SAVED_BYTES / 1024} KiB limit`);
    }
    payload.fs = cleanFiles;
    const cleanActive = sanitizeFilename(state.activeFile);
    if (cleanActive && cleanFiles.some((f) => f.n === cleanActive)) {
      payload.a = cleanActive;
    }
  } else {
    const singleFile = Array.isArray(state.files) && state.files.length === 1 ? state.files[0] : null;
    const source = String(singleFile ? singleFile.content ?? "" : state.source ?? "");
    if (encoder.encode(source).length > MAX_SAVED_BYTES) {
      throw new Error(`source exceeds the ${MAX_SAVED_BYTES / 1024} KiB limit`);
    }
    payload.c = source;
    if (singleFile) {
      const cleanName = sanitizeFilename(singleFile.name);
      if (cleanName && cleanName !== "main.c" && cleanName !== "playground.c") {
        payload.n = cleanName;
      }
    }
  }
  if (state.target && state.target !== "linux-x64") payload.t = state.target;
  if (state.mode && state.mode !== "run") payload.m = state.mode;
  if (state.binaryKind && state.binaryKind !== "exe") payload.b = state.binaryKind;
  if (state.flags !== undefined && state.flags !== DEFAULT_FLAGS) {
    payload.f = String(state.flags).replace(/[\r\n]+/g, " ").slice(0, MAX_FLAGS_LEN);
  }
  if (state.lang && state.lang !== "c") payload.l = state.lang;
  if (typeof state.projectName === "string") {
    const cleanProj = sanitizeProjectName(state.projectName, "");
    if (cleanProj && cleanProj !== "Default" && cleanProj !== "Untitled" && cleanProj !== "Shared Snippet" && cleanProj !== "Shared Project") {
      payload.p = cleanProj;
    }
  }

  const rawBytes = encoder.encode(JSON.stringify(payload));
  if (rawBytes.length > MAX_DECOMPRESSED_BYTES) {
    throw new Error("payload exceeds share link size limit");
  }
  const compressed = await deflateRaw(rawBytes);
  const hash =
    compressed && compressed.length < rawBytes.length
      ? `#v1z=${toBase64Url(compressed)}`
      : `#v1u=${toBase64Url(rawBytes)}`;
  if (hash.length > MAX_HASH_CHARS) {
    throw new Error("encoded share link exceeds maximum URL length");
  }
  return hash;
}

export function hasShareHash(hash) {
  return typeof hash === "string" && (hash.startsWith("#v1z=") || hash.startsWith("#v1u="));
}

export async function decodeShareHash(hash) {
  if (!hasShareHash(hash)) return null;
  if (hash.length > MAX_HASH_CHARS) {
    return { ok: false, reason: "share link is too large" };
  }

  try {
    const isCompressed = hash.startsWith("#v1z=");
    const rawB64 = hash.slice(5);
    const decoded = fromBase64Url(rawB64);
    const jsonBytes = isCompressed ? await inflateRaw(decoded) : decoded;
    if (jsonBytes.length > MAX_DECOMPRESSED_BYTES) {
      return { ok: false, reason: "share link exceeds size limit" };
    }
    const obj = JSON.parse(decoder.decode(jsonBytes));
    if (!obj || typeof obj !== "object") {
      return { ok: false, reason: "malformed share payload" };
    }

    const target =
      typeof obj.t === "string" && Object.hasOwn(TARGET_META, obj.t) ? obj.t : "linux-x64";
    const mode = typeof obj.m === "string" && VALID_MODES.has(obj.m) ? obj.m : "run";
    const rawKind =
      typeof obj.b === "string" && Object.hasOwn(BINARY_KINDS, obj.b) ? obj.b : "exe";
    const binaryKind = isKindCompatible(rawKind, target) ? rawKind : "exe";
    const flags =
      typeof obj.f === "string"
        ? obj.f.replace(/[\r\n]+/g, " ").slice(0, MAX_FLAGS_LEN)
        : DEFAULT_FLAGS;
    const lang =
      typeof obj.l === "string" && Object.hasOwn(LANGUAGES, obj.l) ? obj.l : "c";

    if (obj.example) {
      const project = await openExampleProject({ example: obj.example, activeFile: obj.a });
      const { base, data, files, activeFile } = project;
      checkSharedEdits(obj.example);
      return { ok: true, state: {
        source: files.find((f) => f.name === activeFile).content,
        base, data, files, activeFile, target, mode, binaryKind, flags, lang,
        projectName: sanitizeProjectName(obj.p, "Shared Project"),
      } };
    }

    if (Array.isArray(obj.fs)) {
      if (obj.fs.length === 0 || obj.fs.length > MAX_SAVED_FILES) {
        return { ok: false, reason: `shared project must have 1..${MAX_SAVED_FILES} files` };
      }
      const files = [];
      const seen = new Set();
      let totalBytes = 0;
      for (const item of obj.fs) {
        if (!item || typeof item !== "object" || typeof item.c !== "string") {
          return { ok: false, reason: "malformed file entry in share link" };
        }
        const name = sanitizeFilename(item.n);
        if (!name) return { ok: false, reason: "invalid filename in share link" };
        const lower = name.toLowerCase();
        if (seen.has(lower)) return { ok: false, reason: `duplicate filename "${name}" in share link` };
        seen.add(lower);
        totalBytes += encoder.encode(item.c).length;
        if (totalBytes > MAX_SAVED_BYTES) {
          return { ok: false, reason: `shared project exceeds the ${MAX_SAVED_BYTES / 1024} KiB limit` };
        }
        files.push({ name, content: item.c });
      }
      const activeFile =
        typeof obj.a === "string" && files.some((f) => f.name === obj.a)
          ? obj.a
          : files[0].name;
      const decodedState = {
        source: files.find((f) => f.name === activeFile).content,
        files,
        activeFile,
        target,
        mode,
        binaryKind,
        flags,
        lang,
      };
      if (typeof obj.p === "string") {
        const cleanProj = sanitizeProjectName(obj.p, "");
        if (cleanProj) decodedState.projectName = cleanProj;
      }
      return { ok: true, state: decodedState };
    }

    if (typeof obj.c !== "string") {
      return { ok: false, reason: "share link is missing source code" };
    }
    if (encoder.encode(obj.c).length > MAX_SAVED_BYTES) {
      return { ok: false, reason: `shared source exceeds the ${MAX_SAVED_BYTES / 1024} KiB limit` };
    }
    const singleName =
      sanitizeFilename(obj.n) ||
      (lang === "c" ? "main.c" : LANGUAGES[lang]?.filename || "main.c");

    const decodedState = {
      source: obj.c,
      files: [{ name: singleName, content: obj.c }],
      activeFile: singleName,
      target,
      mode,
      binaryKind,
      flags,
      lang,
    };
    if (typeof obj.p === "string") {
      const cleanProj = sanitizeProjectName(obj.p, "");
      if (cleanProj) decodedState.projectName = cleanProj;
    }
    return { ok: true, state: decodedState };
  } catch (err) {
    return {
      ok: false,
      reason: err instanceof Error ? err.message : "malformed share link",
    };
  }
}

const EXAMPLE_KEYS = new Set(["ex", "l", "t", "m", "b", "f"]);

export function hasExampleHash(hash) {
  return typeof hash === "string" && hash.startsWith("#ex=");
}

/// The language a link to `ex` names when it names none.
export function exampleDefaultLang(ex) {
  return exampleLanguages(ex)[0];
}

/// The link to an example in `lang`; a setting left undefined, or equal to
/// the example's own, is left out.
export function encodeExampleHash({ exampleId, lang, target, mode, binaryKind, flags }) {
  const ex = EXAMPLES.find((e) => e.id === exampleId);
  if (!ex) throw new Error(`no example "${exampleId}"`);
  const own = ex.target || "linux-x64";
  const variant = exampleVariant(ex, lang, target ?? own);
  if (!variant) throw new Error(`${ex.name} has no ${LANGUAGES[lang]?.label ?? lang} version`);
  const params = new URLSearchParams({ ex: ex.id });
  if (lang !== exampleDefaultLang(ex)) params.set("l", lang);
  if (target !== undefined && target !== own) params.set("t", target);
  if (mode !== undefined && mode !== variant.mode) params.set("m", mode);
  if (binaryKind !== undefined && binaryKind !== variant.binaryKind) params.set("b", binaryKind);
  if (flags !== undefined && flags !== variant.flags) {
    params.set("f", String(flags).replace(/[\r\n]+/g, " ").slice(0, MAX_FLAGS_LEN));
  }
  return `#${params}`;
}

/// The example a link names, in the state decodeShareHash returns; any
/// unknown key or value rejects the whole link.
export async function decodeExampleHash(hash) {
  if (!hasExampleHash(hash)) return null;
  if (hash.length > MAX_HASH_CHARS) return { ok: false, reason: "link is too large" };
  const params = new URLSearchParams(hash.slice(1));
  const seen = new Set();
  for (const key of params.keys()) {
    if (!EXAMPLE_KEYS.has(key)) return { ok: false, reason: `unknown key "${key}"` };
    if (seen.has(key)) return { ok: false, reason: `"${key}" is given twice` };
    seen.add(key);
  }
  const ex = EXAMPLES.find((e) => e.id === params.get("ex"));
  if (!ex) return { ok: false, reason: `no example "${params.get("ex")}"` };
  const lang = params.get("l") ?? exampleDefaultLang(ex);
  if (!Object.hasOwn(LANGUAGES, lang)) return { ok: false, reason: `unknown language "${lang}"` };
  const target = params.get("t") ?? ex.target ?? "linux-x64";
  if (!Object.hasOwn(TARGET_META, target)) return { ok: false, reason: `unknown platform "${target}"` };
  const variant = exampleVariant(ex, lang, target);
  if (!variant) return { ok: false, reason: `${ex.name} has no ${LANGUAGES[lang].label} version` };
  const mode = params.get("m") ?? variant.mode;
  if (!VALID_MODES.has(mode)) return { ok: false, reason: `unknown mode "${mode}"` };
  const binaryKind = params.get("b") ?? variant.binaryKind;
  if (!Object.hasOwn(BINARY_KINDS, binaryKind)) return { ok: false, reason: `unknown binary kind "${binaryKind}"` };
  if (!isKindCompatible(binaryKind, target)) {
    return { ok: false, reason: `a ${binaryKind} binary does not build for ${TARGET_META[target].label}` };
  }
  const f = params.get("f");
  const flags = f === null ? variant.flags : f.replace(/[\r\n]+/g, " ").slice(0, MAX_FLAGS_LEN);
  let loaded;
  try {
    loaded = await loadExampleVariant(ex, lang, target);
  } catch (err) {
    return { ok: false, reason: `${ex.name} could not be loaded (${err.message})` };
  }
  const files = loaded.files.map((file) => ({ name: file.name, content: file.content }));
  return {
    ok: true,
    state: {
      source: files[0].content,
      files,
      activeFile: files[0].name,
      target,
      mode,
      binaryKind,
      flags,
      lang,
      projectName: ex.name,
      exampleId: ex.id,
      data: ex.data,
      base: ex.data || !fitsSavedProject(files) ? exampleBase(ex, loaded, target) : undefined,
    },
  };
}
