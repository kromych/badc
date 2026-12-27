// Module worker hosting badc compiled to wasm32-unknown-unknown.
// All compilation, the program a run executes (interpreted, or as a Wasm module
// through program.js), -S assembly listing, and native binary emission happen
// inside this worker so long-running programs never freeze the UI and can be
// aborted cleanly via worker.terminate().
import {
  callExport,
  decodeJson,
  decodeRunReply,
  decodeText,
  encodeDebugCmd,
  encodeDebugStart,
  encodeInputSnapshot,
  encodeRunRequest,
  unpackPtrLen,
} from "./protocol.js";
import { ProgramHost, canRunWasm } from "./program.js";
import { WasmDebugSession } from "./debug_wasm.js";

let wasm = null;
let currentRequestId = 0;
let activeRunId = 0;
let activeDebugSessionId = 0;
let wasmDebug = null;
let streamIsDebug = false;
let debugSliceTimer = null;
let debugYieldCount = 0;
let wasmModule = null;
let wasmImports = null;
let wasmTrapped = false;
// The project caps a host other than the page sets at init (`limits`), kept
// so an instance that replaces a trapped one has them too.
let wasmLimits = null;
// The program a run executes as a Wasm module, and what continues it while
// it waits for the page's next frame.
const program = new ProgramHost();
let resumeProgram = null;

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
  flushStream(true, true);
}

function flushStream(force = false, debug = streamIsDebug) {
  const pendingStream = (debug ? debugStreams : runStreams).pending;
  const now = performance.now();
  const len1 = pendingStream[1].length;
  const len2 = pendingStream[2].length;
  if (len1 === 0 && len2 === 0) return;
  if (!force && len1 + len2 < STREAM_FLUSH_BYTES && now - lastFlushMs < STREAM_FLUSH_MS) {
    return;
  }
  lastFlushMs = now;
  for (const fd of [1, 2]) {
    const text = pendingStream[fd];
    if (text.length === 0) continue;
    pendingStream[fd] = "";
    self.postMessage(
      debug
        ? { type: "debug_stream", sessionId: activeDebugSessionId, fd, text }
        : { type: "stream", id: currentRequestId, fd, text }
    );
  }
}

function writeStream(fd, bytes, debug) {
  const key = fd === 2 ? 2 : 1;
  const streams = debug ? debugStreams : runStreams;
  streams.pending[key] += streams.decoders[key].decode(bytes, { stream: true });
  flushStream(false, debug);
}

function readString(ptr, len) {
  // Copy out of the module's memory before decoding: a later call may grow it.
  return decodeText(new Uint8Array(wasm.memory.buffer, ptr, len).slice());
}

// A trap aborts the instance inside a call, leaving its heap and any state it
// had borrowed unusable: the session ends and the next request runs in a
// fresh instance of the same module.
function noteTrap(err) {
  if (!(err instanceof WebAssembly.RuntimeError)) return;
  wasmTrapped = true;
  activeRunId = 0;
  cancelDebugSlice();
}

function applyLimits() {
  if (wasmLimits) {
    wasm.wasm_set_limits(Number(wasmLimits.maxSourceBytes) || 0, Number(wasmLimits.maxProjectFiles) || 0);
  }
}

async function replaceTrappedInstance() {
  if (!wasmTrapped || !wasmModule) return;
  wasmTrapped = false;
  wasm = (await WebAssembly.instantiate(wasmModule, wasmImports)).exports;
  program.attach(wasm);
  applyLimits();
}

async function initWasm(wasmUrl, precompiledModule, limits) {
  const imports = {
    env: {
      ...program.moduleImports(),
      host_now_ms: () => performance.now(),
      host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
      host_write: (fd, ptr, len) => {
        if (!wasm || len === 0) return;
        writeStream(fd, new Uint8Array(wasm.memory.buffer, ptr, len).slice(), streamIsDebug);
      },
      host_gfx_submit: (ptr, len) => {
        if (!wasm || len === 0) return;
        const cmdBuf = new Uint8Array(wasm.memory.buffer, ptr, len).slice();
        if (program.calling ? wasmDebug : streamIsDebug) {
          self.postMessage(
            { type: "debug_gfx_frame", sessionId: activeDebugSessionId, cmdBuf },
            [cmdBuf.buffer]
          );
        } else {
          self.postMessage({ type: "gfx_frame", id: currentRequestId, cmdBuf }, [cmdBuf.buffer]);
        }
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
  wasmLimits = limits;
  program.attach(wasm);
  applyLimits();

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

const NO_SUSPENSION = "this browser has no WebAssembly.Suspending, which a program that waits needs";

// The mode a run is requested in: the module decides between the engines when
// the message leaves it the choice (`auto`), and a host that names none gets
// the interpreter.
function runMode(msg) {
  if (msg.mode !== "run" || !msg.engine || msg.engine === "interp") return msg.mode;
  if (msg.engine === "auto") return canRunWasm ? "run-auto" : "run";
  if (!canRunWasm) throw new Error(`badc: error: the Wasm engine cannot run this: ${NO_SUSPENSION}`);
  return "run-wasm";
}

// Runs a compiled program to its end, and answers the page as the
// interpreter's runs do: each wait with `run_suspended`, the end with `result`.
async function runProgram(id, meta, binary, data, exportProgram) {
  activeRunId = id;
  meta.keeps_files = Boolean(data);
  const waitFrame = (tag, runMs) =>
    new Promise((resolve) => {
      resumeProgram = resolve;
      flushStream(true, false);
      const state = { suspended: true, suspend_tag: tag, run_ms: runMs, gfx_used: true };
      self.postMessage({ type: "run_suspended", id, meta: { ...meta, ...state } });
    });
  const write = (fd, bytes) => writeStream(fd, bytes, false);
  // The engine has compiled the module and no longer needs its bytes.
  const onCompiled = exportProgram ? (module) => {
    const imports = WebAssembly.Module.imports(module).map((i) => `${i.module}.${i.name}`);
    self.postMessage({ type: "wasm_program", id, binary, imports, version: meta.version, target: meta.engine_target }, [binary.buffer]);
  } : undefined;
  const outcome = await program.run(binary, { argv: meta.argv, write, waitFrame, data, onCompiled });
  activeRunId = 0;
  endStreams(runStreams);
  flushStream(true, false);
  self.postMessage({ type: "result", id, meta: { ...meta, ...outcome }, binary: null });
  if (program.moduleTrap) noteTrap(program.moduleTrap);
}

async function runRequest(msg) {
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

  if (msg.mode === "run" && wasmDebug) endDebugSession();
  if (activeRunId !== 0) handleRunStop();
  currentRequestId = msg.id;
  activeRunId = 0;
  // A run between two slices of a running debug session leaves it running.
  const sliceWasScheduled = debugSliceTimer !== null;
  cancelDebugSlice();
  streamIsDebug = false;
  runStreams = newStreams();
  lastFlushMs = performance.now();

  const useResumable = msg.mode === "run" && typeof wasm.wasm_run_start === "function";
  let reply;
  let suspended = false;
  try {
    const request = encodeRunRequest({ ...msg, mode: runMode(msg) });
    reply = callExport(wasm, useResumable ? wasm.wasm_run_start : wasm.wasm_run, request);
    const { meta, binary } = decodeRunReply(reply);
    if (msg.mode === "run" && msg.engine === "auto" && !canRunWasm) meta.engine_note ||= NO_SUSPENSION;
    if (meta.engine === "wasm") {
      await runProgram(msg.id, meta, binary, msg.dataFiles, msg.exportProgram);
    } else if (meta.suspended) {
      suspended = true;
      activeRunId = msg.id;
      flushStream(true, false);
      self.postMessage({ type: "run_suspended", id: msg.id, meta });
    } else {
      endStreams(runStreams);
      flushStream(true, false);
      if (binary) {
        self.postMessage({ type: "result", id: msg.id, meta, binary }, [binary.buffer]);
      } else {
        self.postMessage({ type: "result", id: msg.id, meta, binary: null });
      }
    }
  } catch (err) {
    endStreams(runStreams);
    flushStream(true, false);
    throw err;
  }
  if (!suspended && sliceWasScheduled && activeDebugSessionId !== 0) scheduleNextDebugSlice();
}

function handleGfxTick(msg) {
  if (!wasm || wasmTrapped || activeRunId === 0 || msg.id !== activeRunId) return;
  currentRequestId = msg.id;
  if (resumeProgram) {
    const resume = resumeProgram;
    resumeProgram = null;
    resume(encodeInputSnapshot(msg.input || {}));
    return;
  }
  streamIsDebug = false;
  let reply;
  try {
    reply = callExport(wasm, wasm.wasm_run_resume, encodeInputSnapshot(msg.input || {}));
  } catch (err) {
    activeRunId = 0;
    endStreams(runStreams);
    flushStream(true, false);
    throw err;
  }
  const { meta } = decodeRunReply(reply);
  if (meta.suspended) {
    flushStream(true, false);
    self.postMessage({ type: "run_suspended", id: msg.id, meta });
  } else {
    activeRunId = 0;
    endStreams(runStreams);
    flushStream(true, false);
    self.postMessage({ type: "result", id: msg.id, meta, binary: null });
  }
}

function handleRunStop() {
  activeRunId = 0;
  resumeProgram = null;
  if (wasm && !wasmTrapped && !wasmDebug) program.drop();
  if (wasm && !wasmTrapped && typeof wasm.wasm_run_stop === "function") {
    const [p, l] = unpackPtrLen(wasm.wasm_run_stop());
    if (p && l) wasm.wasm_dealloc(p, l);
  }
  endStreams(runStreams);
  flushStream(true, false);
}

function cancelDebugSlice() {
  if (debugSliceTimer !== null) {
    clearTimeout(debugSliceTimer);
    debugSliceTimer = null;
  }
}

function errorData(err) {
  return { ok: false, status: "error", error: err instanceof Error ? err.message : String(err) };
}

function postDebugEvent(sessionId, data) {
  self.postMessage({ type: "debug_event", sessionId, data });
}

function postDebugReply(msg, data) {
  self.postMessage({ type: "debug_reply", sessionId: msg.sessionId, op: msg.op, meta: msg.meta || null, data });
}

function endDebugSession() {
  if (wasmDebug) {
    wasmDebug = null;
    if (program.current && !wasmTrapped) program.drop();
  }
  endDebugStreams();
  activeDebugSessionId = 0;
}

function callWasmJson(fn, request) {
  streamIsDebug = true;
  let reply;
  try {
    reply = callExport(wasm, fn, request);
  } finally {
    flushStream(true);
  }
  return decodeJson(reply);
}

// A session that runs past a slice yields; the next slice runs once the
// messages queued meanwhile (pause, stop, breakpoint changes) are handled.
// Every fifth yield is reported, for the step count the page shows.
function scheduleNextDebugSlice() {
  cancelDebugSlice();
  debugSliceTimer = setTimeout(() => {
    debugSliceTimer = null;
    const sid = activeDebugSessionId;
    if (!wasm || !sid) return;
    try {
      const data = callWasmJson(wasm.wasm_debug_cmd, encodeDebugCmd({ op: "resume_slice" }));
      if (!data.ok || data.status === "exited") endDebugSession();
      if (data.ok && data.status === "yielded") {
        debugYieldCount++;
        if (debugYieldCount === 1 || debugYieldCount % 5 === 0) postDebugEvent(sid, data);
        scheduleNextDebugSlice();
      } else {
        postDebugEvent(sid, data);
      }
    } catch (err) {
      noteTrap(err);
      endDebugSession();
      postDebugEvent(sid, errorData(err));
    }
  }, 0);
}

// The program is compiled and none of it runs: the page answers `ready` with
// `begin`, which carries the breakpoints set when the program starts.
function startWasmDebug(msg) {
  if (!canRunWasm) throw new Error(NO_SUSPENSION);
  const sid = msg.sessionId;
  streamIsDebug = true;
  const request = encodeRunRequest({ ...msg, mode: "debug-wasm" });
  const { meta, binary } = decodeRunReply(callExport(wasm, wasm.wasm_run_start, request));
  if (!meta.ok || !binary || meta.engine !== "wasm") {
    endDebugSession();
    postDebugEvent(sid, { ...meta, ok: false, error: meta.error || "Could not build WebAssembly debug program" });
    return;
  }
  const write = (fd, bytes) => writeStream(fd, bytes, true);
  const options = { argv: meta.argv, write, data: msg.dataFiles };
  const session = new WasmDebugSession(program, binary, msg.files, options, (data) => {
    if (session !== wasmDebug) return;
    flushStream(true, true);
    if (program.moduleTrap) noteTrap(program.moduleTrap);
    if (!data.ok || data.status === "exited") endDebugSession();
    postDebugEvent(sid, data);
  });
  wasmDebug = session;
  postDebugEvent(sid, { ok: true, status: "ready", engine: "wasm", compile_ms: meta.compile_ms, diagnostics: meta.diagnostics });
}

function handleDebugStart(msg) {
  cancelDebugSlice();
  if (wasmDebug) endDebugSession();
  if (activeRunId !== 0) handleRunStop();
  if (!wasm) {
    postDebugEvent(msg.sessionId, { ...errorData("WASM debugger is not initialized yet"), diagnostics: [] });
    return;
  }
  activeDebugSessionId = msg.sessionId;
  debugYieldCount = 0;
  debugStreams = newStreams();
  lastFlushMs = performance.now();
  try {
    if (msg.engine === "wasm") {
      // A host can start a replacement session without a separate stop.
      // Release any interpreter state before allocating the debug build.
      callWasmJson(wasm.wasm_debug_cmd, encodeDebugCmd({ op: "stop" }));
      return startWasmDebug(msg);
    }
    const data = callWasmJson(wasm.wasm_debug_start, encodeDebugStart(msg));
    if (!data.ok) endDebugSession();
    postDebugEvent(msg.sessionId, data);
  } catch (err) {
    noteTrap(err);
    endDebugSession();
    postDebugEvent(msg.sessionId, { ...errorData(err), diagnostics: [] });
  }
}

const REPLY_OPS = new Set(["set_breakpoints", "frame_vars", "expand", "breakable_lines"]);

function handleDebugCmd(msg) {
  const isReplyOp = REPLY_OPS.has(msg.op);
  if (!wasm) {
    const data = errorData("WASM debugger is not initialized yet");
    if (isReplyOp) postDebugReply(msg, data);
    else postDebugEvent(msg.sessionId, data);
    return;
  }
  // A command for an ended session is dropped; its stop is answered, as the
  // page may wait for that answer.
  if (msg.sessionId !== activeDebugSessionId) {
    if (msg.op === "stop") postDebugEvent(msg.sessionId, { ok: true, status: "stopped" });
    return;
  }
  const wasYielding = debugSliceTimer !== null;
  // A pause that arrives when no slice is scheduled was answered by the stop
  // that ended the slice.
  if (msg.op === "pause" && !wasYielding && !wasmDebug) return;
  cancelDebugSlice();

  try {
    const data = wasmDebug ? wasmDebug.command(msg) : callWasmJson(wasm.wasm_debug_cmd, encodeDebugCmd(msg));
    if (!data) return; // WebAssembly is running to the next stop or frame.
    if (isReplyOp) {
      postDebugReply(msg, data);
      if (wasYielding) scheduleNextDebugSlice();
      return;
    }
    if (msg.op === "stop" || !data.ok || data.status === "exited") endDebugSession();
    debugYieldCount = 0;
    postDebugEvent(msg.sessionId, data);
    if (data.ok && data.status === "yielded") scheduleNextDebugSlice();
  } catch (err) {
    noteTrap(err);
    if (!isReplyOp || wasmTrapped) {
      endDebugSession();
      postDebugEvent(msg.sessionId, errorData(err));
    } else {
      postDebugReply(msg, errorData(err));
      if (wasYielding) scheduleNextDebugSlice();
    }
  }
}

self.onmessage = async (event) => {
  const msg = event.data;
  try {
    if (msg.type === "init") {
      const defaultWasm = new URL("./badc_playground.wasm", self.location.href).href;
      await initWasm(msg.wasmUrl || defaultWasm, msg.module || null, msg.limits || null);
    } else if (msg.type === "run") {
      await replaceTrappedInstance();
      await runRequest(msg);
    } else if (msg.type === "gfx_tick") {
      handleGfxTick(msg);
    } else if (msg.type === "run_stop") {
      handleRunStop();
    } else if (msg.type === "debug_start") {
      await replaceTrappedInstance();
      handleDebugStart(msg);
    } else if (msg.type === "debug_cmd") {
      handleDebugCmd(msg);
    }
  } catch (err) {
    noteTrap(err);
    if (msg.type === "debug_start" || msg.type === "debug_cmd") {
      if (msg.sessionId === activeDebugSessionId) endDebugSession();
      postDebugEvent(msg.sessionId, errorData(err));
      return;
    }
    endStreams(runStreams);
    flushStream(true, false);
    self.postMessage({ type: "error", id: msg.id || 0, message: errorData(err).error });
  }
};
