// Web Worker hosting badc compiled to wasm32-unknown-unknown.
// All compilation, SSA interpretation, -S assembly listing, and native binary
// emission happen inside this worker so long-running programs never freeze the UI
// and can be aborted cleanly via worker.terminate().

let wasm = null;
let currentRequestId = 0;

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: false });

// Throttle streamed stdout/stderr postMessage calls so tight `while (1) printf(...)`
// loops cannot flood the main thread's event queue and prevent clicking Stop.
const STREAM_FLUSH_MS = 32;
const STREAM_FLUSH_BYTES = 4096;
const pendingStream = { 1: "", 2: "" };
let lastFlushMs = 0;
// One decoder per stream, fed with `stream: true`: a program may write a
// multibyte UTF-8 sequence across several writes (one byte per write, even).
let streamDecoders = null;

function resetStreams() {
  pendingStream[1] = "";
  pendingStream[2] = "";
  streamDecoders = { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") };
}

// The bytes a stream ended inside a sequence on decode as U+FFFD.
function endStreams() {
  if (!streamDecoders) return;
  pendingStream[1] += streamDecoders[1].decode();
  pendingStream[2] += streamDecoders[2].decode();
}

function flushStream(force = false) {
  const now = performance.now();
  const len1 = pendingStream[1].length;
  const len2 = pendingStream[2].length;
  if (len1 === 0 && len2 === 0) return;
  if (!force && len1 + len2 < STREAM_FLUSH_BYTES && now - lastFlushMs < STREAM_FLUSH_MS) {
    return;
  }
  lastFlushMs = now;
  if (len1 > 0) {
    self.postMessage({ type: "stream", id: currentRequestId, fd: 1, text: pendingStream[1] });
    pendingStream[1] = "";
  }
  if (len2 > 0) {
    self.postMessage({ type: "stream", id: currentRequestId, fd: 2, text: pendingStream[2] });
    pendingStream[2] = "";
  }
}

function readString(ptr, len) {
  const view = new Uint8Array(wasm.memory.buffer, ptr, len);
  // Copy out of shared WASM memory before decoding (required if memory grows).
  return decoder.decode(view.slice());
}

function unpackPtrLen(packed) {
  const ptr = Number(packed & 0xffffffffn);
  const len = Number((packed >> 32n) & 0xffffffffn);
  return [ptr, len];
}

function encodeRequest(mode, target, flags, source, binaryKind, files = null, activeFile = "") {
  const parts = [
    encoder.encode(mode),
    encoder.encode(target),
    encoder.encode(flags),
    encoder.encode(source),
    encoder.encode(binaryKind || "exe"),
  ];
  const hasMulti = Array.isArray(files) && files.length > 0;
  const activeBytes = hasMulti ? encoder.encode(activeFile || files[0].name || "") : null;
  const fileParts = hasMulti
    ? files.map((f) => [encoder.encode(String(f.name || "")), encoder.encode(String(f.content || ""))])
    : [];

  let total = 0;
  for (const p of parts) total += 4 + p.length;
  if (hasMulti) {
    total += 4 + activeBytes.length + 4;
    for (const [n, c] of fileParts) total += 4 + n.length + 4 + c.length;
  }

  const buf = new Uint8Array(total);
  const view = new DataView(buf.buffer);
  let off = 0;
  const writeBytes = (p) => {
    view.setUint32(off, p.length, true);
    off += 4;
    buf.set(p, off);
    off += p.length;
  };
  for (const p of parts) writeBytes(p);
  if (hasMulti) {
    writeBytes(activeBytes);
    view.setUint32(off, fileParts.length, true);
    off += 4;
    for (const [n, c] of fileParts) {
      writeBytes(n);
      writeBytes(c);
    }
  }
  return buf;
}

async function initWasm(wasmUrl, precompiledModule) {
  const imports = {
    env: {
      host_now_ms: () => performance.now(),
      host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
      host_write: (fd, ptr, len) => {
        if (!wasm || len === 0) return;
        const key = fd === 2 ? 2 : 1;
        const bytes = new Uint8Array(wasm.memory.buffer, ptr, len).slice();
        pendingStream[key] += streamDecoders[key].decode(bytes, { stream: true });
        flushStream(false);
      },
    },
  };

  let module = precompiledModule || null;
  let instance;

  if (module) {
    instance = await WebAssembly.instantiate(module, imports);
  } else {
    const resp = await fetch(wasmUrl);
    if (!resp.ok) {
      throw new Error(`Failed to fetch ${wasmUrl}: HTTP ${resp.status}`);
    }
    const ct = (resp.headers.get("content-type") || "").split(";")[0].trim().toLowerCase();
    if (WebAssembly.compileStreaming && ct === "application/wasm") {
      try {
        const cloned = resp.clone();
        module = await WebAssembly.compileStreaming(cloned);
      } catch {
        const bytes = await resp.arrayBuffer();
        module = await WebAssembly.compile(bytes);
      }
    } else {
      const bytes = await resp.arrayBuffer();
      module = await WebAssembly.compile(bytes);
    }
    instance = await WebAssembly.instantiate(module, imports);
  }

  wasm = instance.exports;

  const [vPtr, vLen] = unpackPtrLen(wasm.wasm_version());
  if (!vPtr || vLen === 0) {
    throw new Error("empty version response from WASM module");
  }
  const versionJson = readString(vPtr, vLen);
  wasm.wasm_dealloc(vPtr, vLen);
  const version = JSON.parse(versionJson);

  try {
    self.postMessage({ type: "ready", version, module });
  } catch {
    // Fallback if structured cloning WebAssembly.Module is unavailable.
    self.postMessage({ type: "ready", version, module: null });
  }
}

function runRequest(msg) {
  if (!wasm) {
    self.postMessage({
      type: "result",
      id: msg.id,
      meta: {
        ok: false,
        mode: msg.mode,
        target: msg.target,
        error: "WASM runtime is not initialized yet",
        diagnostics: [],
      },
      binary: null,
    });
    return;
  }

  currentRequestId = msg.id;
  resetStreams();
  lastFlushMs = performance.now();

  const reqBytes = encodeRequest(
    msg.mode || "run",
    msg.target || "linux-x64",
    msg.flags || "",
    msg.source || "",
    msg.binaryKind || "exe",
    msg.files || null,
    msg.activeFile || ""
  );

  const reqPtr = wasm.wasm_alloc(reqBytes.length);
  if (!reqPtr) {
    throw new Error("WASM memory allocation failed");
  }
  new Uint8Array(wasm.memory.buffer, reqPtr, reqBytes.length).set(reqBytes);

  let packed;
  try {
    packed = wasm.wasm_run(reqPtr, reqBytes.length);
  } finally {
    wasm.wasm_dealloc(reqPtr, reqBytes.length);
  }

  endStreams();
  flushStream(true);

  const [resPtr, resLen] = unpackPtrLen(packed);
  if (!resPtr || resLen < 8) {
    throw new Error("malformed response from WASM module");
  }
  let meta = null;
  let binary = null;
  try {
    const view = new DataView(wasm.memory.buffer, resPtr, resLen);
    const metaLen = view.getUint32(0, true);
    if (4 + metaLen + 4 > resLen) {
      throw new Error("corrupt WASM response metadata length");
    }
    const metaJson = readString(resPtr + 4, metaLen);
    meta = JSON.parse(metaJson);

    const binLen = view.getUint32(4 + metaLen, true);
    if (4 + metaLen + 4 + binLen > resLen) {
      throw new Error("corrupt WASM response binary length");
    }
    if (binLen > 0) {
      binary = new Uint8Array(
        wasm.memory.buffer,
        resPtr + 4 + metaLen + 4,
        binLen
      ).slice();
    }
  } finally {
    wasm.wasm_dealloc(resPtr, resLen);
  }

  if (binary) {
    self.postMessage(
      { type: "result", id: msg.id, meta, binary },
      [binary.buffer]
    );
  } else {
    self.postMessage({ type: "result", id: msg.id, meta, binary: null });
  }
}

self.onmessage = async (event) => {
  const msg = event.data;
  try {
    if (msg.type === "init") {
      const defaultWasm = new URL("./badc_playground.wasm", self.location.href).href;
      await initWasm(msg.wasmUrl || defaultWasm, msg.module || null);
    } else if (msg.type === "run") {
      runRequest(msg);
    }
  } catch (err) {
    endStreams();
    flushStream(true);
    self.postMessage({
      type: "error",
      id: msg.id || 0,
      message: err instanceof Error ? err.message : String(err),
    });
  }
};
