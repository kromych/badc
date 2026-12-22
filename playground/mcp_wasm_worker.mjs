// The worker thread that runs badc_playground.wasm for the MCP server: a
// request past its time limit terminates the thread, and the next request
// starts a new one.
import { readFile } from "node:fs/promises";
import { parentPort, workerData } from "node:worker_threads";
import {
  callExport,
  decodeJson,
  decodeRunReply,
  decodeText,
  encodeDebugCmd,
  encodeDebugStart,
  encodeRunRequest,
  unpackPtrLen,
} from "./site/protocol.js";
import { ProgramHost } from "./site/program.js";

const WASM_PATH = workerData?.wasmPath || new URL("./site/badc_playground.wasm", import.meta.url);
const MAX_STREAM_CAPTURE = 256 * 1024;
const MAX_DEBUG_SLICES = 250;

let wasmModule = null;
let wasm = null;
let wasmImports = null;
let wasmTrapped = false;

let activeStream = null;

function newStreams() {
  return {
    1: "",
    2: "",
    truncated1: false,
    truncated2: false,
    decoders: { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") },
  };
}

function finishStreams(s) {
  if (!s) return { stdout: "", stderr: "", stdout_truncated: false, stderr_truncated: false };
  s[1] += s.decoders[1].decode();
  s[2] += s.decoders[2].decode();
  return {
    stdout: s[1],
    stderr: s[2],
    stdout_truncated: s.truncated1,
    stderr_truncated: s.truncated2,
  };
}

let debugStreams = newStreams();

function readWasmString(ptr, len) {
  return decodeText(new Uint8Array(wasm.memory.buffer, ptr, len).slice());
}

async function ensureWasm() {
  if (wasm && !wasmTrapped) return;
  if (!wasmModule) {
    wasmModule = await WebAssembly.compile(await readFile(WASM_PATH));
  }
  wasmImports = {
    env: {
      ...new ProgramHost().moduleImports(),
      host_now_ms: () => performance.now(),
      host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
      host_write: (fd, ptr, len) => {
        if (!wasm || !activeStream || len === 0) return;
        const key = fd === 2 ? 2 : 1;
        const truncKey = key === 2 ? "truncated2" : "truncated1";
        const bytes = new Uint8Array(wasm.memory.buffer, ptr, len).slice();
        const text = activeStream.decoders[key].decode(bytes, { stream: true });
        if (activeStream[key].length < MAX_STREAM_CAPTURE) {
          const room = MAX_STREAM_CAPTURE - activeStream[key].length;
          if (text.length <= room) {
            activeStream[key] += text;
          } else {
            activeStream[key] += text.slice(0, room);
            activeStream[truncKey] = true;
          }
        } else {
          activeStream[truncKey] = true;
        }
      },
      host_gfx_submit: () => {},
    },
  };
  const instance = await WebAssembly.instantiate(wasmModule, wasmImports);
  wasm = instance.exports;
  wasmTrapped = false;
}

function readVersion() {
  const [ptr, len] = unpackPtrLen(wasm.wasm_version());
  if (!ptr || !len) throw new Error("empty version response from WASM module");
  const json = readWasmString(ptr, len);
  wasm.wasm_dealloc(ptr, len);
  return JSON.parse(json);
}

function drainDebugOutput() {
  const chunk = { stdout: debugStreams[1], stderr: debugStreams[2] };
  debugStreams[1] = "";
  debugStreams[2] = "";
  return chunk;
}

function finalizeDebugOutput() {
  const end = finishStreams(debugStreams);
  debugStreams = newStreams();
  return end;
}

function runDebugSlices(initial, maxSlices = MAX_DEBUG_SLICES) {
  let res = initial;
  let slices = 0;
  while (res && res.status === "yielded" && slices < maxSlices) {
    res = decodeJson(callExport(wasm, wasm.wasm_debug_cmd, encodeDebugCmd({ op: "resume_slice" })));
    slices++;
  }
  return { res, slices };
}

parentPort.on("message", async (msg) => {
  const id = msg.id;
  try {
    await ensureWasm();

    if (msg.type === "version") {
      parentPort.postMessage({ id, ok: true, result: readVersion() });
      return;
    }

    if (msg.type === "run") {
      const streams = newStreams();
      activeStream = streams;
      try {
        const req = encodeRunRequest({
          mode: msg.mode,
          target: msg.target,
          flags: msg.flags,
          source: msg.source,
          binaryKind: msg.binaryKind,
          files: msg.files,
          activeFile: msg.activeFile,
        });
        const { meta, binary } = decodeRunReply(callExport(wasm, wasm.wasm_run, req));
        const captured = finishStreams(streams);
        const stdout = captured.stdout + (meta.stdout || "");
        const stderr = captured.stderr + (meta.stderr || "");
        const out = {
          meta: { ...meta, stdout, stderr },
          stdout_truncated: captured.stdout_truncated,
          stderr_truncated: captured.stderr_truncated,
          binary: binary && binary.length > 0 ? binary : null,
        };
        parentPort.postMessage({ id, ok: true, result: out });
      } finally {
        activeStream = null;
      }
      return;
    }

    if (msg.type === "debug_start") {
      debugStreams = newStreams();
      activeStream = debugStreams;
      try {
        const ready = decodeJson(
          callExport(
            wasm,
            wasm.wasm_debug_start,
            encodeDebugStart({ target: msg.target, flags: msg.flags, files: msg.files })
          )
        );
        if (!ready.ok) {
          parentPort.postMessage({ id, ok: true, result: { ...ready, stdout: "", stderr: "" } });
          return;
        }
        const beginRes = decodeJson(
          callExport(
            wasm,
            wasm.wasm_debug_cmd,
            encodeDebugCmd({
              op: "begin",
              startAction: msg.startAction || "pause",
              breakpoints: msg.breakpoints || [],
            })
          )
        );
        const { res, slices } = runDebugSlices(beginRes, msg.maxSlices || MAX_DEBUG_SLICES);
        const io =
          res.status === "exited" || res.status === "faulted"
            ? finalizeDebugOutput()
            : drainDebugOutput();
        parentPort.postMessage({
          id,
          ok: true,
          result: {
            ...res,
            compile_diagnostics: ready.diagnostics || [],
            slices,
            stdout: io.stdout,
            stderr: io.stderr,
          },
        });
      } finally {
        activeStream = null;
      }
      return;
    }

    if (msg.type === "debug_cmd") {
      activeStream = debugStreams;
      try {
        const raw = decodeJson(callExport(wasm, wasm.wasm_debug_cmd, encodeDebugCmd(msg.cmd || {})));
        const { res, slices } = runDebugSlices(raw, msg.maxSlices || MAX_DEBUG_SLICES);
        const op = msg.cmd?.op;
        const io =
          op === "stop" || res.status === "exited" || res.status === "faulted"
            ? finalizeDebugOutput()
            : drainDebugOutput();
        parentPort.postMessage({
          id,
          ok: true,
          result: { ...res, slices, stdout: io.stdout, stderr: io.stderr },
        });
      } finally {
        activeStream = null;
      }
      return;
    }

    parentPort.postMessage({ id, ok: false, error: `Unknown worker message type "${msg.type}"` });
  } catch (err) {
    if (err instanceof WebAssembly.RuntimeError) {
      wasmTrapped = true;
    }
    parentPort.postMessage({ id, ok: false, error: err?.message || String(err) });
  }
});
