// Web Worker hosting badc compiled to wasm32-unknown-unknown.
// All compilation, SSA interpretation, -S assembly listing, and native binary
// emission happen inside this worker so long-running programs never freeze the UI
// and can be aborted cleanly via worker.terminate().

let wasm = null;
let currentRequestId = 0;
let activeDebugSessionId = 0;
let streamIsDebug = false;
let debugSliceTimer = null;
let debugRunReqId = 0;
let debugYieldCount = 0;
let wasmModule = null;
let wasmImports = null;
let wasmTrapped = false;

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: false });

// Throttle streamed stdout/stderr postMessage calls so tight `while (1) printf(...)`
// loops cannot flood the main thread's event queue and prevent clicking Stop.
const STREAM_FLUSH_MS = 32;
const STREAM_FLUSH_BYTES = 4096;
let lastFlushMs = 0;
// A run request and a debug session each own their output: one decoder per
// stream, fed with `stream: true`, since a program may write a multibyte
// UTF-8 sequence across several writes (one byte per write, even), and a run
// between two debug slices leaves the session's partial sequences intact.
function newStreams() {
  return { pending: { 1: "", 2: "" }, decoders: { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") } };
}
let runStreams = newStreams();
let debugStreams = newStreams();

// The bytes a stream ended inside a sequence on decode as U+FFFD.
function endStreams(streams) {
  streams.pending[1] += streams.decoders[1].decode();
  streams.pending[2] += streams.decoders[2].decode();
}

// A session that ended leaves no later write to complete a split sequence.
function endDebugStreams() {
  endStreams(debugStreams);
  flushStream(true);
}

function flushStream(force = false) {
  const pendingStream = (streamIsDebug ? debugStreams : runStreams).pending;
  const now = performance.now();
  const len1 = pendingStream[1].length;
  const len2 = pendingStream[2].length;
  if (len1 === 0 && len2 === 0) return;
  if (!force && len1 + len2 < STREAM_FLUSH_BYTES && now - lastFlushMs < STREAM_FLUSH_MS) {
    return;
  }
  lastFlushMs = now;
  if (len1 > 0) {
    if (streamIsDebug) {
      self.postMessage({ type: "debug_stream", sessionId: activeDebugSessionId, fd: 1, text: pendingStream[1] });
    } else {
      self.postMessage({ type: "stream", id: currentRequestId, fd: 1, text: pendingStream[1] });
    }
    pendingStream[1] = "";
  }
  if (len2 > 0) {
    if (streamIsDebug) {
      self.postMessage({ type: "debug_stream", sessionId: activeDebugSessionId, fd: 2, text: pendingStream[2] });
    } else {
      self.postMessage({ type: "stream", id: currentRequestId, fd: 2, text: pendingStream[2] });
    }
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

function packFrames(items) {
  let total = 0;
  for (const item of items) {
    total += item.kind === "u32" ? 4 : item.kind === "raw" ? item.bytes.length : 4 + item.bytes.length;
  }
  const buf = new Uint8Array(total);
  const view = new DataView(buf.buffer);
  let off = 0;
  for (const item of items) {
    if (item.kind === "u32") {
      view.setUint32(off, item.val >>> 0, true);
      off += 4;
    } else if (item.kind === "raw") {
      buf.set(item.bytes, off);
      off += item.bytes.length;
    } else {
      view.setUint32(off, item.bytes.length, true);
      off += 4;
      buf.set(item.bytes, off);
      off += item.bytes.length;
    }
  }
  return buf;
}

const lp = (s) => ({ kind: "lp", bytes: encoder.encode(String(s ?? "")) });
const u32 = (v) => ({ kind: "u32", val: v });
const raw = (bytes) => ({ kind: "raw", bytes });

function encodeRequest(mode, target, flags, source, binaryKind, files = null, activeFile = "") {
  const items = [lp(mode), lp(target), lp(flags), lp(source), lp(binaryKind || "exe")];
  if (Array.isArray(files) && files.length > 0) {
    items.push(lp(activeFile || files[0].name || ""), u32(files.length));
    for (const f of files) {
      items.push(lp(f.name), lp(f.content));
    }
  }
  return packFrames(items);
}

// A trap aborts the instance inside a call, leaving its heap and any state it
// had borrowed unusable: the session ends and the next request runs in a
// fresh instance of the same module.
function noteTrap(err) {
  if (!(err instanceof WebAssembly.RuntimeError)) return;
  wasmTrapped = true;
  cancelDebugSlice();
}

async function replaceTrappedInstance() {
  if (!wasmTrapped || !wasmModule) return;
  wasmTrapped = false;
  wasm = (await WebAssembly.instantiate(wasmModule, wasmImports)).exports;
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
        const streams = streamIsDebug ? debugStreams : runStreams;
        streams.pending[key] += streams.decoders[key].decode(bytes, { stream: true });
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
  wasmModule = module;
  wasmImports = imports;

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
  streamIsDebug = false;
  cancelDebugSlice();
  runStreams = newStreams();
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

  endStreams(runStreams);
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

function cancelDebugSlice() {
  if (debugSliceTimer !== null) {
    clearTimeout(debugSliceTimer);
    debugSliceTimer = null;
  }
}

function encodeBreakpoints(bps) {
  const list = Array.isArray(bps) ? bps : [];
  const items = [u32(list.length)];
  for (const b of list) {
    items.push(lp(b.file), u32(Number(b.line) || 0));
  }
  return packFrames(items);
}

function encodeDebugStart(msg) {
  const files = Array.isArray(msg.files) ? msg.files : [];
  const items = [
    lp(msg.target || "linux-x64"),
    lp(msg.flags || ""),
    lp(msg.startAction || "pause"),
    lp(msg.activeFile || ""),
    u32(files.length),
  ];
  for (const f of files) {
    items.push(lp(f.name), lp(f.content));
  }
  items.push(raw(encodeBreakpoints(msg.breakpoints)));
  return packFrames(items);
}

function encodeDebugCmd(msg) {
  const op = msg.op || "";
  if (op === "set_breakpoints") {
    return packFrames([lp(op), raw(encodeBreakpoints(msg.breakpoints))]);
  }
  if (op === "frame_vars") {
    return packFrames([lp(op), u32(msg.frameIndex || 0)]);
  }
  if (op === "expand") {
    const ex = msg.expand || {};
    const addrBig = BigInt(ex.addr || 0);
    const dims = Array.isArray(ex.array_dims) ? ex.array_dims.slice(0, 16) : [];
    const items = [
      lp(op),
      u32(ex.unit_idx || 0),
      lp(String(ex.type_tag ?? "0")),
      u32(Number(addrBig & 0xffffffffn)),
      u32(Number((addrBig >> 32n) & 0xffffffffn)),
      u32(ex.fn_ptr_indirection || 0),
      u32(dims.length),
    ];
    for (const d of dims) items.push(u32(Number(d) || 0));
    return packFrames(items);
  }
  return packFrames([lp(op)]);
}

function callWasmJson(fn, payload) {
  const ptr = wasm.wasm_alloc(payload.length);
  if (!ptr) {
    throw new Error("WASM memory allocation failed");
  }
  new Uint8Array(wasm.memory.buffer, ptr, payload.length).set(payload);
  let packed;
  try {
    packed = fn(ptr, payload.length);
  } finally {
    wasm.wasm_dealloc(ptr, payload.length);
  }
  flushStream(true);
  const [resPtr, resLen] = unpackPtrLen(packed);
  if (!resPtr || resLen === 0) {
    throw new Error("empty response from WASM debugger");
  }
  try {
    return JSON.parse(readString(resPtr, resLen));
  } finally {
    wasm.wasm_dealloc(resPtr, resLen);
  }
}

function scheduleNextDebugSlice() {
  cancelDebugSlice();
  debugSliceTimer = setTimeout(() => {
    debugSliceTimer = null;
    if (!wasm || !activeDebugSessionId) return;
    const sid = activeDebugSessionId;
    streamIsDebug = true;
    try {
      const data = callWasmJson(wasm.wasm_debug_cmd, encodeDebugCmd({ op: "resume_slice" }));
      if (!data.ok || data.status === "exited") {
        endDebugStreams();
        activeDebugSessionId = 0;
      }
      if (data.status === "yielded") {
        debugYieldCount++;
        if (debugYieldCount === 1 || debugYieldCount % 5 === 0) {
          self.postMessage({
            type: "debug_event",
            id: debugRunReqId,
            sessionId: sid,
            data,
          });
        }
        scheduleNextDebugSlice();
      } else {
        self.postMessage({
          type: "debug_event",
          id: debugRunReqId,
          sessionId: sid,
          data,
        });
      }
    } catch (err) {
      noteTrap(err);
      endDebugStreams();
      activeDebugSessionId = 0;
      self.postMessage({
        type: "debug_event",
        id: debugRunReqId,
        sessionId: sid,
        data: {
          ok: false,
          status: "error",
          error: err instanceof Error ? err.message : String(err),
        },
      });
    }
  }, 0);
}

function handleDebugStart(msg) {
  cancelDebugSlice();
  if (!wasm || !wasm.wasm_debug_start) {
    self.postMessage({
      type: "debug_event",
      id: msg.id,
      sessionId: msg.sessionId,
      data: { ok: false, status: "error", error: "WASM debugger is not initialized yet", diagnostics: [] },
    });
    return;
  }
  activeDebugSessionId = msg.sessionId;
  debugRunReqId = msg.id;
  debugYieldCount = 0;
  streamIsDebug = true;
  debugStreams = newStreams();
  lastFlushMs = performance.now();

  try {
    const data = callWasmJson(wasm.wasm_debug_start, encodeDebugStart(msg));
    if (!data.ok || data.status === "exited") {
      endDebugStreams();
      activeDebugSessionId = 0;
    }
    self.postMessage({
      type: "debug_event",
      id: msg.id,
      sessionId: msg.sessionId,
      data,
    });
    if (data.ok && data.status === "yielded") {
      scheduleNextDebugSlice();
    }
  } catch (err) {
    noteTrap(err);
    endDebugStreams();
    activeDebugSessionId = 0;
    self.postMessage({
      type: "debug_event",
      id: msg.id,
      sessionId: msg.sessionId,
      data: {
        ok: false,
        status: "error",
        error: err instanceof Error ? err.message : String(err),
        diagnostics: [],
      },
    });
  }
}

function handleDebugCmd(msg) {
  const isReplyOp = msg.op === "set_breakpoints" || msg.op === "frame_vars" || msg.op === "expand";
  if (!wasm || !wasm.wasm_debug_cmd) {
    self.postMessage({
      type: isReplyOp ? "debug_reply" : "debug_event",
      id: msg.id,
      sessionId: msg.sessionId,
      op: msg.op,
      meta: msg.meta || null,
      data: { ok: false, status: "error", error: "WASM debugger is not initialized yet" },
    });
    return;
  }
  if (msg.sessionId && msg.sessionId !== activeDebugSessionId) {
    if (msg.op === "stop") {
      self.postMessage({
        type: "debug_event",
        id: msg.id,
        sessionId: msg.sessionId,
        data: { ok: true, status: "stopped" },
      });
    }
    return;
  }
  const wasYielding = debugSliceTimer !== null;
  // A pause that arrives after the session stopped on its own was answered by
  // that stop's event.
  if (msg.op === "pause" && !wasYielding) return;
  cancelDebugSlice();

  const sid = msg.sessionId || activeDebugSessionId;
  streamIsDebug = true;
  try {
    const data = callWasmJson(wasm.wasm_debug_cmd, encodeDebugCmd(msg));

    if (isReplyOp) {
      self.postMessage({
        type: "debug_reply",
        id: msg.id,
        sessionId: sid,
        op: msg.op,
        meta: msg.meta || null,
        data,
      });
      if (wasYielding && msg.op === "set_breakpoints") {
        scheduleNextDebugSlice();
      }
      return;
    }

    if (msg.op === "stop" || !data.ok || data.status === "exited") {
      endDebugStreams();
      activeDebugSessionId = 0;
    }
    debugRunReqId = msg.id;
    debugYieldCount = 0;
    self.postMessage({
      type: "debug_event",
      id: msg.id,
      sessionId: sid,
      data,
    });
    if (data.ok && data.status === "yielded") {
      scheduleNextDebugSlice();
    }
  } catch (err) {
    noteTrap(err);
    const ended = !isReplyOp || wasmTrapped;
    if (ended) {
      endDebugStreams();
      activeDebugSessionId = 0;
    } else {
      flushStream(true);
    }
    self.postMessage({
      type: ended ? "debug_event" : "debug_reply",
      id: msg.id,
      sessionId: sid,
      op: msg.op,
      meta: msg.meta || null,
      data: {
        ok: false,
        status: "error",
        error: err instanceof Error ? err.message : String(err),
      },
    });
  }
}

self.onmessage = async (event) => {
  const msg = event.data;
  try {
    if (msg.type === "init") {
      const defaultWasm = new URL("./badc_playground.wasm", self.location.href).href;
      await initWasm(msg.wasmUrl || defaultWasm, msg.module || null);
    } else if (msg.type === "run") {
      await replaceTrappedInstance();
      runRequest(msg);
    } else if (msg.type === "debug_start") {
      await replaceTrappedInstance();
      handleDebugStart(msg);
    } else if (msg.type === "debug_cmd") {
      handleDebugCmd(msg);
    }
  } catch (err) {
    noteTrap(err);
    endStreams(streamIsDebug ? debugStreams : runStreams);
    flushStream(true);
    self.postMessage({
      type: "error",
      id: msg.id || 0,
      message: err instanceof Error ? err.message : String(err),
    });
  }
};
