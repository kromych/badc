import { crc32 } from "./crc32.js";
import { LANGUAGES } from "./highlight.js";
import { MAX_PROJECT_FILES } from "./limits.js";
import { EXAMPLES, TARGET_META, loadExampleVariant } from "./starters.js";

// Project settings and the active file's language can change independently
// of the variant the files were copied from.
export function exampleBase(ex, variant, target) {
  const { lang, files } = variant;
  const bytes = new TextEncoder().encode(JSON.stringify([files, ex.data]));
  const version = crc32(bytes).toString(16).padStart(8, "0");
  return { id: ex.id, lang, target, version, files };
}

// A number reuses an original file at that index. The list preserves order
// through deletions, insertions and renames.
export function exampleEdits(base, files) {
  const { id, lang, target, version } = base;
  const indices = new Map(base.files.map((f, i) => [f.name, i]));
  const entries = files.map(({ name, content }) => {
    const i = indices.get(name);
    return i !== undefined && base.files[i].content === content ? i : { name, content };
  });
  return { id, lang, target, version, entries };
}

// Keep complete edited files in local storage and backups for recovery
// after a version change. A link can reuse both ends of each original file.
export function linkedExampleEdits(base, files) {
  const edits = exampleEdits(base, files);
  const originals = new Map(base.files.map((f) => [f.name, f.content]));
  for (const entry of edits.entries) {
    if (Number.isInteger(entry)) continue;
    const before = originals.get(entry.name);
    if (!before) continue;
    const after = entry.content;
    const n = Math.min(before.length, after.length);
    let prefix = 0;
    let suffix = 0;
    while (prefix < n && before[prefix] === after[prefix]) prefix++;
    while (suffix < n - prefix &&
           before[before.length - 1 - suffix] === after[after.length - 1 - suffix]) suffix++;
    if (prefix + suffix > 32) {
      entry.keep = [prefix, suffix];
      entry.content = after.slice(prefix, after.length - suffix);
    }
  }
  return edits;
}

function expandFiles(base, entries) {
  const originals = new Map(base.files.map((f) => [f.name, f.content]));
  return entries.map((entry) => {
    if (Number.isInteger(entry)) return base.files[entry];
    if (entry?.keep === undefined) return entry;
    const { name, content, keep } = entry;
    const before = originals.get(name);
    if (before === undefined || typeof content !== "string" ||
        !Array.isArray(keep) || keep.length !== 2 ||
        !keep.every((n) => Number.isInteger(n) && n >= 0) || keep[0] + keep[1] > before.length) {
      throw new Error("has an invalid example edit");
    }
    originals.delete(name);
    return { name, content: before.slice(0, keep[0]) + content + before.slice(before.length - keep[1]) };
  });
}

export async function expandExample(edits) {
  const { id, lang, target, version, entries } = edits;
  const ex = EXAMPLES.find((e) => e.id === id);
  if (!ex || typeof lang !== "string" || !Object.hasOwn(LANGUAGES, lang) ||
      typeof target !== "string" || !Object.hasOwn(TARGET_META, target)) {
    throw new Error("needs an example or language that is no longer available");
  }
  if (!Array.isArray(entries) || !entries.length || entries.length > MAX_PROJECT_FILES) {
    throw new Error("has an invalid example file list");
  }
  let variant;
  try {
    variant = await loadExampleVariant(ex, lang, target);
  } catch (err) {
    throw new Error(`could not load "${ex.name}" (${err.message})`);
  }
  if (!variant) throw new Error(`needs a missing version of "${ex.name}"`);
  const base = exampleBase(ex, variant, target);
  if (base.version !== version) {
    throw new Error(`uses a different version of "${ex.name}" (now ${base.version})`);
  }
  const files = expandFiles(base, entries);
  return { files, base, data: ex.data };
}
