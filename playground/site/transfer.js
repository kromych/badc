// Zero-dependency project Export / Import (.json and .zip) for badc playground.
// Security hardened: bounded file & entry sizes, streaming deflate-raw zip-bomb
// cap, IEEE CRC-32 verification, UTF-8 fatal decoding, prototype-pollution-safe
// parsing, and strict filename/project sanitization via projects.js.

import { crc32 } from "./crc32.js";
import { MAX_SAVED_BYTES, MAX_SAVED_FILES } from "./limits.js";
import {
  MAX_PROJECTS,
  normalizeProjectMode,
  openExampleProject,
  projectSources,
  sanitizeFilename,
  sanitizeProjectName,
  utf8ByteLength,
  validateProjectRecord,
} from "./projects.js";

export { crc32 };
export const PROJECT_JSON_FORMAT = "badc-playground-project";
export const BACKUP_JSON_FORMAT = "badc-playground-backup";
export const MAX_IMPORT_JSON_BYTES = 8 * 1024 * 1024;
export const MAX_IMPORT_ZIP_BYTES = 1024 * 1024;
const MAX_ZIP_ENTRIES = 128;
const MAX_MANIFEST_BYTES = 16 * 1024;
const MANIFEST_NAMES = new Set(["badc-project.json", ".badc-project.json"]);

const textEncoder = new TextEncoder();
const textDecoderFatal = new TextDecoder("utf-8", { fatal: true });

export function slugifyFilename(name, fallback = "badc-project") {
  const slug = String(name || "")
    .toLowerCase()
    .replace(/[^a-z0-9._-]+/g, "-")
    .replace(/^[-._]+|[-._]+$/g, "")
    .slice(0, 48);
  return slug || fallback;
}

function projectToTransferObject(project) {
  return {
    name: project.name,
    target: project.target,
    binaryKind: project.binaryKind,
    mode: normalizeProjectMode(project.mode),
    flags: project.flags,
    lang: project.lang,
    activeFile: project.activeFile,
    ...projectSources(project),
  };
}

export function serializeProjectJson(project) {
  return JSON.stringify(
    {
      format: PROJECT_JSON_FORMAT,
      version: 1,
      exportedAt: new Date().toISOString(),
      ...projectToTransferObject(project),
    },
    null,
    2
  ) + "\n";
}

export function serializeBackupJson(projects) {
  return JSON.stringify(
    {
      format: BACKUP_JSON_FORMAT,
      version: 1,
      exportedAt: new Date().toISOString(),
      projects: projects.slice(0, MAX_PROJECTS).map(projectToTransferObject),
    },
    null,
    2
  ) + "\n";
}

// The stored records the page could not open, unchanged, in the backup format.
export function serializeUnopenedJson(unopened) {
  return JSON.stringify(
    { format: BACKUP_JSON_FORMAT, version: 1, exportedAt: new Date().toISOString(), projects: unopened.map((u) => u.record) },
    null,
    2
  ) + "\n";
}

function dosDateTime(date = new Date()) {
  const year = Math.max(1980, Math.min(2107, date.getFullYear()));
  const dosDate = ((year - 1980) << 9) | ((date.getMonth() + 1) << 5) | date.getDate();
  const dosTime = (date.getHours() << 11) | (date.getMinutes() << 5) | (date.getSeconds() >> 1);
  return { dosDate, dosTime };
}

// Builds an uncompressed (STORE, method 0) PKZIP archive with UTF-8 flag bit 11
// and valid IEEE CRC-32 checksums, plus a lightweight badc-project.json manifest
// preserving compiler flags, target, binary type, and project name.
export function buildProjectZip(project) {
  const entries = [];
  for (const f of project.files) {
    const clean = sanitizeFilename(f.name);
    if (!clean) continue;
    entries.push({
      nameBytes: textEncoder.encode(clean),
      dataBytes: textEncoder.encode(f.content || ""),
    });
  }

  // Add metadata manifest unless the user already has a file with that exact name.
  const hasManifest = project.files.some((f) => MANIFEST_NAMES.has(f.name.toLowerCase()));
  if (!hasManifest) {
    const manifest = JSON.stringify(
      {
        format: PROJECT_JSON_FORMAT,
        version: 1,
        name: project.name,
        target: project.target,
        binaryKind: project.binaryKind,
        mode: normalizeProjectMode(project.mode),
        flags: project.flags,
        lang: project.lang,
        activeFile: project.activeFile,
      },
      null,
      2
    ) + "\n";
    entries.push({
      nameBytes: textEncoder.encode("badc-project.json"),
      dataBytes: textEncoder.encode(manifest),
    });
  }

  return zipEntries(entries);
}

export async function computeSha256Hex(bytes) {
  if (!crypto?.subtle) return null;
  try {
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    return Array.from(new Uint8Array(digest))
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
  } catch {
    return null;
  }
}

export async function buildBinaryZip(bin) {
  const { files, flags, activeFile, data } = bin.inputs;
  const sources = await Promise.all(files.map(async (file) => ({
    name: file.name,
    sha256: await computeSha256Hex(textEncoder.encode(file.content)),
  })));
  const manifest = {
    compiler: bin.version,
    target: bin.target,
    kind: bin.kind,
    format: bin.format,
    signing: bin.signing,
    flags,
    activeFile,
    sources,
    imports: bin.imports,
    data,
    output: { name: bin.name, size: bin.bytes.length, sha256: await computeSha256Hex(bin.bytes) },
  };
  const json = JSON.stringify(manifest, null, 2) + "\n";
  return zipEntries([
    { nameBytes: textEncoder.encode(bin.name), dataBytes: bin.bytes },
    { nameBytes: textEncoder.encode("badc-build.json"), dataBytes: textEncoder.encode(json) },
  ]);
}

function zipEntries(entries) {
  const { dosDate, dosTime } = dosDateTime();
  const localParts = [];
  const centralParts = [];
  let offset = 0;

  for (const entry of entries) {
    const { nameBytes, dataBytes } = entry;
    const sum = crc32(dataBytes);

    // Local file header (30 bytes + name)
    const lh = new Uint8Array(30 + nameBytes.length);
    const ldv = new DataView(lh.buffer);
    ldv.setUint32(0, 0x04034b50, true);
    ldv.setUint16(4, 20, true); // version needed: 2.0
    ldv.setUint16(6, 0x0800, true); // UTF-8 filename flag
    ldv.setUint16(8, 0, true); // method: STORE
    ldv.setUint16(10, dosTime, true);
    ldv.setUint16(12, dosDate, true);
    ldv.setUint32(14, sum, true);
    ldv.setUint32(18, dataBytes.length, true);
    ldv.setUint32(22, dataBytes.length, true);
    ldv.setUint16(26, nameBytes.length, true);
    ldv.setUint16(28, 0, true);
    lh.set(nameBytes, 30);

    // Central directory header (46 bytes + name)
    const ch = new Uint8Array(46 + nameBytes.length);
    const cdv = new DataView(ch.buffer);
    cdv.setUint32(0, 0x02014b50, true);
    cdv.setUint16(4, 20, true); // version made by
    cdv.setUint16(6, 20, true); // version needed
    cdv.setUint16(8, 0x0800, true); // UTF-8 filename flag
    cdv.setUint16(10, 0, true); // method: STORE
    cdv.setUint16(12, dosTime, true);
    cdv.setUint16(14, dosDate, true);
    cdv.setUint32(16, sum, true);
    cdv.setUint32(20, dataBytes.length, true);
    cdv.setUint32(24, dataBytes.length, true);
    cdv.setUint16(28, nameBytes.length, true);
    cdv.setUint16(30, 0, true);
    cdv.setUint16(32, 0, true);
    cdv.setUint16(34, 0, true);
    cdv.setUint16(36, 0, true);
    cdv.setUint32(38, 0, true);
    cdv.setUint32(42, offset, true);
    ch.set(nameBytes, 46);

    localParts.push(lh, dataBytes);
    centralParts.push(ch);
    offset += lh.length + dataBytes.length;
  }

  let cdSize = 0;
  for (const c of centralParts) cdSize += c.length;

  // End of Central Directory record (22 bytes)
  const eocd = new Uint8Array(22);
  const edv = new DataView(eocd.buffer);
  edv.setUint32(0, 0x06054b50, true);
  edv.setUint16(4, 0, true);
  edv.setUint16(6, 0, true);
  edv.setUint16(8, entries.length, true);
  edv.setUint16(10, entries.length, true);
  edv.setUint32(12, cdSize, true);
  edv.setUint32(16, offset, true);
  edv.setUint16(20, 0, true);

  const totalLen = offset + cdSize + eocd.length;
  const out = new Uint8Array(totalLen);
  let pos = 0;
  for (const part of localParts) {
    out.set(part, pos);
    pos += part.length;
  }
  for (const part of centralParts) {
    out.set(part, pos);
    pos += part.length;
  }
  out.set(eocd, pos);
  return out;
}

export async function parseProjectJson(text, maxSourceBytes = MAX_SAVED_BYTES) {
  if (typeof text !== "string" || !text.trim()) {
    return { ok: false, error: "JSON file is empty" };
  }
  if (utf8ByteLength(text) > MAX_IMPORT_JSON_BYTES) {
    return { ok: false, error: `JSON file exceeds ${MAX_IMPORT_JSON_BYTES / (1024 * 1024)} MiB limit` };
  }
  let parsed;
  try {
    parsed = JSON.parse(text);
  } catch {
    return { ok: false, error: "Invalid JSON syntax" };
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    return { ok: false, error: "Expected a project JSON object" };
  }

  // Multi-project backup format ({ format: "badc-playground-backup", projects: [...] } or v4 store export)
  if (Array.isArray(parsed.projects)) {
    const projects = [];
    let skipped = 0;
    for (const raw of parsed.projects) {
      if (projects.length >= MAX_PROJECTS) {
        skipped++;
        continue;
      }
      if (!raw || typeof raw !== "object") {
        skipped++;
        continue;
      }
      const cleanRaw = { ...raw, id: undefined };
      try {
        const proj = raw.example ? await openExampleProject(cleanRaw) : validateProjectRecord(cleanRaw, maxSourceBytes);
        if (proj) projects.push(proj);
        else skipped++;
      } catch {
        skipped++;
      }
    }
    if (projects.length === 0) {
      return { ok: false, error: `Backup JSON contained no valid projects (max ${Math.round(maxSourceBytes / 1024)} KiB / ${MAX_SAVED_FILES} files each)` };
    }
    return { ok: true, kind: "backup", projects, skipped };
  }

  // Single-project format ({ format: "badc-playground-project", files: [...] })
  if (parsed.example || Array.isArray(parsed.files)) {
    const cleanRaw = { ...parsed, id: undefined };
    let proj;
    try {
      proj = parsed.example ? await openExampleProject(cleanRaw) : validateProjectRecord(cleanRaw, maxSourceBytes);
    } catch (err) {
      return { ok: false, error: err.message };
    }
    if (!proj) {
      return {
        ok: false,
        error: `Invalid project JSON (requires 1..${MAX_SAVED_FILES} valid files totaling <= ${maxSourceBytes} B)`,
      };
    }
    return { ok: true, kind: "project", projects: [proj], skipped: 0 };
  }

  return { ok: false, error: "Unrecognized JSON structure (missing files or projects array)" };
}

async function inflateRawBounded(compressed, maxBytes) {
  if (typeof DecompressionStream !== "function") {
    throw new Error("Compressed ZIP entries require DecompressionStream support");
  }
  const ds = new DecompressionStream("deflate-raw");
  const writer = ds.writable.getWriter();
  const writePromise = writer.write(compressed).then(() => writer.close());
  writePromise.catch(() => {});

  const reader = ds.readable.getReader();
  const chunks = [];
  let total = 0;
  try {
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      total += value.byteLength;
      if (total > maxBytes) {
        await reader.cancel().catch(() => {});
        throw new Error(`ZIP entry exceeds ${maxBytes} B limit (possible zip bomb)`);
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }
  await writePromise;
  const out = new Uint8Array(total);
  let off = 0;
  for (const c of chunks) {
    out.set(c, off);
    off += c.byteLength;
  }
  return out;
}

function isIgnoredZipPath(path) {
  if (!path || path.endsWith("/")) return true;
  const norm = path.replace(/\\/g, "/");
  if (norm.startsWith("__MACOSX/") || norm.includes("/__MACOSX/")) return true;
  const base = norm.slice(norm.lastIndexOf("/") + 1);
  return base === ".DS_Store" || base === "Thumbs.db";
}

function stripCommonTopDir(entries) {
  if (entries.length === 0) return entries;
  const prefixes = entries.map((e) => {
    const idx = e.rawPath.indexOf("/");
    return idx > 0 ? e.rawPath.slice(0, idx + 1) : "";
  });
  const first = prefixes[0];
  if (!first || !prefixes.every((p) => p === first)) return entries;
  return entries.map((e) => ({ ...e, rawPath: e.rawPath.slice(first.length) }));
}

export async function parseProjectZip(
  inputBytes,
  { fallbackName = "Imported ZIP", maxSourceBytes = MAX_SAVED_BYTES } = {}
) {
  const bytes = inputBytes instanceof Uint8Array ? inputBytes : new Uint8Array(inputBytes);
  if (bytes.length < 22) {
    return { ok: false, error: "ZIP file is truncated" };
  }
  if (bytes.length > MAX_IMPORT_ZIP_BYTES) {
    return { ok: false, error: `ZIP file exceeds ${MAX_IMPORT_ZIP_BYTES / 1024} KiB limit` };
  }

  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);

  // Locate End of Central Directory (0x06054b50) within the last 64 KiB + 22 B.
  const minEocd = Math.max(0, bytes.length - 65557);
  let eocdPos = -1;
  for (let i = bytes.length - 22; i >= minEocd; i--) {
    if (dv.getUint32(i, true) === 0x06054b50) {
      const commentLen = dv.getUint16(i + 20, true);
      if (i + 22 + commentLen === bytes.length) {
        eocdPos = i;
        break;
      }
    }
  }
  if (eocdPos < 0) {
    return { ok: false, error: "Invalid ZIP archive (missing end-of-central-directory)" };
  }

  const entryCount = dv.getUint16(eocdPos + 10, true);
  const cdSize = dv.getUint32(eocdPos + 12, true);
  const cdOffset = dv.getUint32(eocdPos + 16, true);
  if (entryCount === 0xffff || cdSize === 0xffffffff || cdOffset === 0xffffffff) {
    return { ok: false, error: "ZIP64 archives are not supported" };
  }
  if (entryCount > MAX_ZIP_ENTRIES) {
    return { ok: false, error: `ZIP archive has too many entries (max ${MAX_ZIP_ENTRIES})` };
  }
  if (cdOffset + cdSize > eocdPos) {
    return { ok: false, error: "Corrupt ZIP central directory bounds" };
  }

  const rawEntries = [];
  let pos = cdOffset;
  let totalInflated = 0;
  const maxTotalInflated = maxSourceBytes + MAX_MANIFEST_BYTES;

  for (let i = 0; i < entryCount; i++) {
    if (pos + 46 > cdOffset + cdSize || dv.getUint32(pos, true) !== 0x02014b50) {
      return { ok: false, error: "Corrupt ZIP central directory entry" };
    }
    const flags = dv.getUint16(pos + 8, true);
    const method = dv.getUint16(pos + 10, true);
    const expectedCrc = dv.getUint32(pos + 16, true);
    const compSize = dv.getUint32(pos + 20, true);
    const uncompSize = dv.getUint32(pos + 24, true);
    const nameLen = dv.getUint16(pos + 28, true);
    const extraLen = dv.getUint16(pos + 30, true);
    const commentLen = dv.getUint16(pos + 32, true);
    const localOff = dv.getUint32(pos + 42, true);

    if (pos + 46 + nameLen + extraLen + commentLen > cdOffset + cdSize) {
      return { ok: false, error: "Truncated ZIP central directory metadata" };
    }
    const nameSlice = bytes.subarray(pos + 46, pos + 46 + nameLen);
    pos += 46 + nameLen + extraLen + commentLen;

    let rawPath;
    try {
      rawPath = textDecoderFatal.decode(nameSlice).replace(/\\/g, "/");
    } catch {
      return { ok: false, error: "ZIP contains non-UTF-8 filename" };
    }
    if (isIgnoredZipPath(rawPath)) continue;

    if ((flags & 1) !== 0) {
      return { ok: false, error: `Encrypted ZIP entry not supported (${rawPath})` };
    }
    if (method !== 0 && method !== 8) {
      return { ok: false, error: `Unsupported ZIP compression method ${method} (${rawPath})` };
    }
    if (uncompSize > maxSourceBytes) {
      return { ok: false, error: `ZIP entry "${rawPath}" exceeds ${maxSourceBytes} B limit` };
    }
    if (localOff + 30 > eocdPos || dv.getUint32(localOff, true) !== 0x04034b50) {
      return { ok: false, error: `Corrupt local header for "${rawPath}"` };
    }
    const lhNameLen = dv.getUint16(localOff + 26, true);
    const lhExtraLen = dv.getUint16(localOff + 28, true);
    const dataStart = localOff + 30 + lhNameLen + lhExtraLen;
    if (dataStart + compSize > eocdPos) {
      return { ok: false, error: `Truncated ZIP data for "${rawPath}"` };
    }

    const compSlice = bytes.subarray(dataStart, dataStart + compSize);
    const remainingBudget = maxTotalInflated - totalInflated;
    if (remainingBudget < 0) {
      return { ok: false, error: `ZIP contents exceed ${maxSourceBytes} B project limit` };
    }
    let dataBytes;
    if (method === 0) {
      if (compSlice.length > remainingBudget) {
        return { ok: false, error: `ZIP contents exceed ${maxSourceBytes} B project limit` };
      }
      dataBytes = compSlice;
    } else {
      try {
        dataBytes = await inflateRawBounded(compSlice, Math.min(maxSourceBytes, remainingBudget));
      } catch (err) {
        return { ok: false, error: err instanceof Error ? err.message : "Failed to decompress ZIP entry" };
      }
    }
    if (dataBytes.length !== uncompSize) {
      return { ok: false, error: `ZIP size mismatch for "${rawPath}"` };
    }
    if (crc32(dataBytes) !== expectedCrc) {
      return { ok: false, error: `ZIP CRC-32 checksum mismatch for "${rawPath}"` };
    }
    totalInflated += dataBytes.length;
    rawEntries.push({ rawPath, dataBytes });
  }

  const normalized = stripCommonTopDir(rawEntries);
  let manifest = null;
  const files = [];
  const seen = new Set();
  let totalSourceBytes = 0;

  for (const entry of normalized) {
    const clean = sanitizeFilename(entry.rawPath);
    if (!clean) {
      return { ok: false, error: `Unsafe or invalid filename in ZIP: "${entry.rawPath}"` };
    }
    let text;
    try {
      text = textDecoderFatal.decode(entry.dataBytes);
    } catch {
      return { ok: false, error: `ZIP entry "${clean}" is not valid UTF-8 text` };
    }
    if (MANIFEST_NAMES.has(clean.toLowerCase())) {
      if (entry.dataBytes.length <= MAX_MANIFEST_BYTES) {
        try {
          const parsed = JSON.parse(text);
          if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
            manifest = parsed;
          }
        } catch {
          // Ignore malformed optional manifest and keep importing source files.
        }
      }
      continue;
    }
    if (files.length >= MAX_SAVED_FILES) {
      return { ok: false, error: `ZIP contains more than ${MAX_SAVED_FILES} source files` };
    }
    if (seen.has(clean.toLowerCase())) continue;
    seen.add(clean.toLowerCase());
    totalSourceBytes += utf8ByteLength(text);
    if (totalSourceBytes > maxSourceBytes) {
      return { ok: false, error: `ZIP source files exceed ${maxSourceBytes} B (${Math.round(maxSourceBytes / 1024)} KiB) project limit` };
    }
    files.push({ name: clean, content: text });
  }

  if (files.length === 0) {
    return { ok: false, error: "ZIP archive contained no source files" };
  }

  const projectName = sanitizeProjectName(
    manifest?.name || fallbackName.replace(/\.(?:zip|badc\.json|json)$/i, ""),
    "Imported ZIP"
  );
  const proj = validateProjectRecord(
    {
      name: projectName,
      files,
      activeFile: typeof manifest?.activeFile === "string" ? manifest.activeFile : files[0].name,
      target: manifest?.target,
      binaryKind: manifest?.binaryKind,
      mode: manifest?.mode,
      flags: manifest?.flags,
      lang: manifest?.lang,
    },
    maxSourceBytes
  );
  if (!proj) {
    return { ok: false, error: "Could not build valid project from ZIP contents" };
  }
  return { ok: true, kind: "zip", projects: [proj], skipped: 0 };
}

export async function importProjectFile(file, maxSourceBytes = MAX_SAVED_BYTES) {
  if (!file) return { ok: false, error: "No file selected" };
  const name = String(file.name || "Imported");
  const isZipByExt = name.toLowerCase().endsWith(".zip");
  const maxBytes = isZipByExt ? MAX_IMPORT_ZIP_BYTES : MAX_IMPORT_JSON_BYTES;
  if (file.size > maxBytes) {
    return { ok: false, error: `File is too large (max ${Math.round(maxBytes / 1024)} KiB)` };
  }
  const buf = new Uint8Array(await file.arrayBuffer());
  const hasZipMagic = buf.length >= 4 && buf[0] === 0x50 && buf[1] === 0x4b && (buf[2] === 0x03 || buf[2] === 0x05);
  if (isZipByExt || hasZipMagic) {
    return parseProjectZip(buf, { fallbackName: name, maxSourceBytes });
  }
  let text;
  try {
    text = textDecoderFatal.decode(buf);
  } catch {
    return { ok: false, error: "File is not valid UTF-8 JSON or ZIP" };
  }
  return parseProjectJson(text, maxSourceBytes);
}
