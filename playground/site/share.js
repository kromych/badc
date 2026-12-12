// Zero-backend shareable URL link encoding/decoding in the URL hash fragment.
// Uses native deflate-raw CompressionStream when available (#v1z=...) with
// uncompressed base64url fallback (#v1u=...), plus streaming decompression
// caps to defend against malformed or adversarial decompression bombs.

import { LANGUAGES } from "./highlight.js";
import { MAX_PROJECT_FILES, sanitizeFilename, sanitizeProjectName } from "./projects.js";
import { BINARY_KINDS, TARGET_META, isKindCompatible } from "./starters.js";

export const VALID_MODES = new Set(["run", "debug", "asm", "ssa", "pp", "build"]);
export const MAX_SOURCE_BYTES = 256 * 1024;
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

export async function encodeShareHash(state) {
  const payload = {};
  const hasMultiFiles = Array.isArray(state.files) && state.files.length > 1;
  if (hasMultiFiles) {
    if (state.files.length > MAX_PROJECT_FILES) {
      throw new Error(`project exceeds maximum of ${MAX_PROJECT_FILES} files`);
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
    if (totalBytes > MAX_SOURCE_BYTES) {
      throw new Error(`source exceeds the ${MAX_SOURCE_BYTES / 1024} KiB limit`);
    }
    payload.fs = cleanFiles;
    const cleanActive = sanitizeFilename(state.activeFile);
    if (cleanActive && cleanFiles.some((f) => f.n === cleanActive)) {
      payload.a = cleanActive;
    }
  } else {
    const singleFile = Array.isArray(state.files) && state.files.length === 1 ? state.files[0] : null;
    const source = String(singleFile ? singleFile.content ?? "" : state.source ?? "");
    if (encoder.encode(source).length > MAX_SOURCE_BYTES) {
      throw new Error(`source exceeds the ${MAX_SOURCE_BYTES / 1024} KiB limit`);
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

    if (Array.isArray(obj.fs)) {
      if (obj.fs.length === 0 || obj.fs.length > MAX_PROJECT_FILES) {
        return { ok: false, reason: `shared project must have 1..${MAX_PROJECT_FILES} files` };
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
        if (totalBytes > MAX_SOURCE_BYTES) {
          return { ok: false, reason: `shared project exceeds the ${MAX_SOURCE_BYTES / 1024} KiB limit` };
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
    if (encoder.encode(obj.c).length > MAX_SOURCE_BYTES) {
      return { ok: false, reason: `shared source exceeds the ${MAX_SOURCE_BYTES / 1024} KiB limit` };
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
