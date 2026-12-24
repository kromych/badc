// The data files of an example, downloaded when its program first runs. The
// bytes as they arrive are kept in the browser's cache, the unpacked files in
// memory, and a file counts only with the size and the SHA-256 its example
// gives it.

const CACHE = "badc_playground_data_v1";

const openCache = async () => {
  try {
    return await caches.open(CACHE);
  } catch {
    return null; // refused, or absent outside a secure context
  }
};

async function unpack(bytes) {
  // A server that sends the file with Content-Encoding has it unpacked already.
  if (bytes[0] !== 0x1f || bytes[1] !== 0x8b) return bytes;
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

async function unpackChecked(entry, packed) {
  const bytes = await unpack(packed);
  if (bytes.length !== entry.size) {
    throw new Error(`${entry.label} has ${bytes.length} bytes, not ${entry.size}`);
  }
  // Absent outside a secure context.
  if (globalThis.crypto?.subtle) {
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    const hex = Array.from(digest, (b) => b.toString(16).padStart(2, "0")).join("");
    if (hex !== entry.sha256) throw new Error(`${entry.label} is not the file expected: its SHA-256 is ${hex}`);
  }
  return bytes;
}

async function download(entry, url, signal, onBytes) {
  const resp = await fetch(url, { signal, cache: "no-cache" });
  if (!resp.ok) throw new Error(`${entry.label} is not available here (HTTP ${resp.status})`);
  const chunks = [];
  const reader = resp.body.getReader();
  for (;;) {
    const { value, done } = await reader.read();
    if (done) break;
    chunks.push(value);
    onBytes(value.length);
  }
  return new Uint8Array(await new Blob(chunks).arrayBuffer());
}

async function loadEntry(entry, signal, onBytes) {
  const url = new URL(entry.url, document.baseURI).href;
  const cache = await openCache();
  const kept = await cache?.match(url);
  if (kept) {
    try {
      return await unpackChecked(entry, new Uint8Array(await kept.arrayBuffer()));
    } catch {
      await cache.delete(url);
    }
  }
  const packed = await download(entry, url, signal, onBytes);
  const bytes = await unpackChecked(entry, packed);
  signal.throwIfAborted();
  // Without room in the cache the next visit downloads the file again.
  await cache?.put(url, new Response(packed)).catch(() => {});
  return bytes;
}

export class DataFiles {
  // `onProgress(label, received, total)` is told of a download's bytes.
  constructor(onProgress) {
    this.onProgress = onProgress;
    this.key = "";
    this.files = null;
    this.controller = null;
  }

  /// Resolves to `[{ path, bytes }]` for an example's `data`. A call while
  /// they load joins that load, and a later one takes them from memory.
  load(entries) {
    const key = entries.map((e) => `${e.path} ${e.sha256}`).join("\n");
    if (this.files && this.key === key) return this.files;
    this.cancel();
    this.key = key;
    const controller = (this.controller = new AbortController());
    const files = (this.files = this.loadAll(entries, controller.signal));
    const settled = (failed) => {
      if (this.files !== files) return;
      this.controller = null;
      if (failed) this.files = null;
    };
    files.then(() => settled(false), () => settled(true));
    return files;
  }

  async loadAll(entries, signal) {
    const total = entries.reduce((n, e) => n + e.downloadSize, 0);
    let received = 0;
    const out = [];
    for (const entry of entries) {
      const bytes = await loadEntry(entry, signal, (n) => {
        received += n;
        this.onProgress(entry.label, received, total);
      });
      signal.throwIfAborted();
      out.push({ path: entry.path, bytes });
    }
    return out;
  }

  /// Ends a load in progress, whose promise rejects; false when there is none.
  cancel() {
    if (!this.controller) return false;
    this.controller.abort();
    this.controller = this.files = null;
    return true;
  }
}

export async function savedDataFiles() {
  try {
    return (await caches.has(CACHE)) ? (await (await caches.open(CACHE)).keys()).length : 0;
  } catch {
    return 0;
  }
}

export async function clearDataFiles() {
  if (globalThis.caches) await caches.delete(CACHE);
}
