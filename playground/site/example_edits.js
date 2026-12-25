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
  const files = entries.map((entry) => Number.isInteger(entry) ? base.files[entry] : entry);
  return { files, base, data: ex.data };
}
