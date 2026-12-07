// The requests site/worker.js passes to the module's exports and the replies
// it reads back, shared by the worker and the check scripts. A request is a
// sequence of fields: `u32` is a little-endian 32-bit integer and `str` a
// `u32` byte count followed by that many UTF-8 bytes, as `read_u32_le` and
// `read_lp_str` in wasm/src/lib.rs read them.

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: false });

class Frames {
  constructor() {
    this.parts = [];
    this.size = 0;
  }

  u32(v) {
    const b = new Uint8Array(4);
    new DataView(b.buffer).setUint32(0, Number(v) >>> 0, true);
    this.parts.push(b);
    this.size += 4;
    return this;
  }

  str(s) {
    const b = encoder.encode(String(s ?? ""));
    this.u32(b.length);
    this.parts.push(b);
    this.size += b.length;
    return this;
  }

  files(list) {
    const files = Array.isArray(list) ? list : [];
    this.u32(files.length);
    for (const f of files) this.str(f.name).str(f.content);
    return this;
  }

  breakpoints(list) {
    const bps = Array.isArray(list) ? list : [];
    this.u32(bps.length);
    for (const b of bps) this.str(b.file).u32(Number(b.line) || 0);
    return this;
  }

  finish() {
    const out = new Uint8Array(this.size);
    let at = 0;
    for (const p of this.parts) {
      out.set(p, at);
      at += p.length;
    }
    return out;
  }
}

// wasm_run: mode, target, flags, source, binary kind; for a project, then the
// active file's name and the files (a count, then each name and content).
export function encodeRunRequest({ mode, target, flags, source, binaryKind, files, activeFile }) {
  const f = new Frames()
    .str(mode || "run")
    .str(target || "linux-x64")
    .str(flags || "")
    .str(source || "")
    .str(binaryKind || "exe");
  if (Array.isArray(files) && files.length > 0) {
    f.str(activeFile || files[0].name || "").files(files);
  }
  return f.finish();
}

// wasm_debug_start: target, flags, the files. The program is compiled and
// none of it runs until the `begin` command.
export function encodeDebugStart({ target, flags, files }) {
  return new Frames().str(target || "linux-x64").str(flags || "").files(files).finish();
}

// wasm_debug_cmd: the operation's name, then its operands.
export function encodeDebugCmd(cmd) {
  const op = cmd.op || "";
  const f = new Frames().str(op);
  if (op === "begin") {
    f.str(cmd.startAction || "pause").breakpoints(cmd.breakpoints);
  } else if (op === "set_breakpoints") {
    f.breakpoints(cmd.breakpoints);
  } else if (op === "frame_vars") {
    f.u32(cmd.frameIndex || 0);
  } else if (op === "expand") {
    const ex = cmd.expand || {};
    const addr = BigInt(ex.addr || 0);
    const dims = Array.isArray(ex.array_dims) ? ex.array_dims.slice(0, 16) : [];
    f.u32(ex.unit_idx || 0)
      .str(String(ex.type_tag ?? "0"))
      .u32(Number(addr & 0xffffffffn))
      .u32(Number((addr >> 32n) & 0xffffffffn))
      .u32(ex.fn_ptr_indirection || 0)
      .u32(dims.length);
    for (const d of dims) f.u32(Number(d) || 0);
  }
  return f.finish();
}

// The packed result of an export: the reply's address in the low 32 bits and
// its length in the high 32.
export function unpackPtrLen(packed) {
  return [Number(packed & 0xffffffffn), Number((packed >> 32n) & 0xffffffffn)];
}

// Copies `request` into the module's memory, calls `fn` on it, and returns a
// copy of the reply; both buffers are released.
export function callExport(wasm, fn, request) {
  const ptr = wasm.wasm_alloc(request.length);
  if (!ptr) throw new Error("WASM memory allocation failed");
  new Uint8Array(wasm.memory.buffer, ptr, request.length).set(request);
  let packed;
  try {
    packed = fn(ptr, request.length);
  } finally {
    wasm.wasm_dealloc(ptr, request.length);
  }
  const [resPtr, resLen] = unpackPtrLen(packed);
  if (!resPtr || resLen === 0) throw new Error("empty response from WASM module");
  const reply = new Uint8Array(wasm.memory.buffer, resPtr, resLen).slice();
  wasm.wasm_dealloc(resPtr, resLen);
  return reply;
}

export function decodeText(bytes) {
  return decoder.decode(bytes);
}

export function decodeJson(bytes) {
  return JSON.parse(decoder.decode(bytes));
}

// wasm_run's reply: u32 metadata length, the metadata JSON, u32 binary
// length, the binary.
export function decodeRunReply(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (bytes.length < 8) throw new Error("malformed response from WASM module");
  const metaLen = view.getUint32(0, true);
  if (4 + metaLen + 4 > bytes.length) throw new Error("corrupt WASM response metadata length");
  const meta = JSON.parse(decoder.decode(bytes.subarray(4, 4 + metaLen)));
  const binLen = view.getUint32(4 + metaLen, true);
  if (8 + metaLen + binLen > bytes.length) throw new Error("corrupt WASM response binary length");
  const binary = binLen > 0 ? bytes.slice(8 + metaLen, 8 + metaLen + binLen) : null;
  return { meta, binary };
}
