// Debug a linked wasm32 program through the same worker protocol as the
// interpreter. The breakpoint map and the shadow call stack run inside the
// program. Only an armed location or a graphics wait suspends it in JS.
import { wasmSites } from "./debug_dwarf.js";
import { instrument } from "./debug_instrument.js";
import { encodeInputSnapshot } from "./protocol.js";

function scalar(view, addr, { size, encoding, pointer }) {
  if (addr == null || addr + size > view.byteLength) return null;
  if (pointer) return "0x" + view.getUint32(addr, true).toString(16);
  if (encoding === 2) return String(Boolean(view.getUint8(addr)));
  if (encoding === 4 && size === 4) return String(view.getFloat32(addr, true));
  if (encoding === 4 && size === 8) return String(view.getFloat64(addr, true));
  if (![5, 6, 7, 8].includes(encoding) || ![1, 2, 4, 8].includes(size)) return null;
  const method = "get" + (size === 8 ? "Big" : "") + (encoding < 7 ? "Int" : "Uint") + size * 8;
  return String(view[method](addr, true));
}

function variables(view, { site, fp }) {
  const vars = { params: [], locals: [], globals: [] };
  for (const { name, type, offset, param, declLine } of site.locals) {
    if (!param && (!declLine || declLine >= site.line)) continue;
    const addr = offset == null || !fp ? null : fp + offset;
    const value = scalar(view, addr, type);
    vars[param ? "params" : "locals"].push({
      name, type_name: type.name, addr: value == null ? null : addr,
      value: value ?? "<unavailable>", children: [], expand: null,
    });
  }
  return vars;
}

export class WasmDebugSession {
  constructor(program, binary, files, options, event) {
    this.program = program;
    this.options = options;
    this.event = event;
    const module = new WebAssembly.Module(binary);
    this.sites = wasmSites(module, new Set(files.map((f) => f.name)));
    if (!this.sites.length) throw new Error("No Wasm source lines for this program. Try the interpreter.");
    this.binary = instrument(binary, this.sites, module);
    this.locations = new Map();
    this.sites.forEach(({ file, line }, i) => {
      if (!this.locations.has(file)) this.locations.set(file, new Map());
      const lines = this.locations.get(file);
      if (!lines.has(line)) lines.set(line, []);
      lines.get(line).push(i + 1);
    });
    this.lines = new Map([...this.locations].map(([file, lines]) =>
      [file, [...lines.keys()].sort((a, b) => a - b)]));
    this.enabled = new Set();
    this.stepDepth = 0;
  }

  setBreakpoints(points = []) {
    if (points.length > 512) throw new Error("At most 512 breakpoints");
    const enabled = new Set();
    this.breakpoints = points.map(({ file, line }) => {
      const resolved = this.lines.get(file)?.find((n) => n >= line);
      if (resolved) for (const id of this.locations.get(file).get(resolved)) enabled.add(id);
      return { file, requested_line: line, resolved_line: resolved ?? null, verified: Boolean(resolved) };
    });
    if (this.exports) {
      for (const id of this.enabled) if (!enabled.has(id)) this.exports.__badc_dbg_arm(id, 0);
      for (const id of enabled) if (!this.enabled.has(id)) this.exports.__badc_dbg_arm(id, 1);
    }
    this.enabled = enabled;
    return { ok: true, breakpoints: this.breakpoints };
  }

  attach(exports) {
    this.exports = exports;
    if (this.sites.length > exports.__badc_dbg_arm(0, this.stepDepth)) {
      throw new Error("Too many breakable locations for WebAssembly debugging");
    }
    for (const id of this.enabled) exports.__badc_dbg_arm(id, 1);
  }

  step(reason, depth) {
    this.reason = reason;
    this.stepDepth = depth;
    this.exports?.__badc_dbg_arm(0, depth);
  }

  pause(id, fp) {
    if (!id) throw new Error("WebAssembly debug call stack limit exceeded");
    const { __badc_dbg_frame: frame, memory } = this.exports;
    const depth = frame(0, 0) >>> 0;
    if (!this.sites[id - 1] || !depth || depth > 4096 || frame(depth, 0) !== id || frame(depth, 1) !== fp) {
      throw new Error("Invalid WebAssembly debug frame");
    }
    this.depth = depth;
    this.stack = [];
    const frames = [];
    for (let n = depth; n; n--) {
      const site = this.sites[frame(n, 0) - 1];
      if (!site) continue;
      this.stack.push({ site, fp: frame(n, 1) >>> 0 });
      frames.push({ id: n, index: frames.length, function: site.fn, file: site.file, line: site.line, is_user: true });
    }
    const { file, line } = frames[0];
    const reason = this.enabled.has(id) ? "breakpoint" : this.reason;
    return new Promise((resolve) => {
      this.resume = resolve;
      this.event({
        ok: true, status: "paused", reason, location: { file, line }, frames,
        variables: variables(new DataView(memory.buffer), this.stack[0]), breakpoints: this.breakpoints,
      });
    });
  }

  waitFrame(tag) {
    return new Promise((resolve) => {
      this.resumeFrame = resolve;
      this.event({ ok: true, status: "host_suspended", suspend_tag: tag });
    });
  }

  async run() {
    try {
      const result = await this.program.run(this.binary, {
        ...this.options, debug: this, waitFrame: (tag) => this.waitFrame(tag),
      });
      this.event({ ...result, status: "exited" });
    } catch (err) {
      this.event({ ok: false, error: String(err) });
    }
  }

  command(msg) {
    switch (msg.op) {
      case "begin":
        if (this.begun) throw new Error("Program already started");
        this.begun = true;
        this.setBreakpoints(msg.breakpoints);
        this.step("entry", msg.startAction === "continue" ? 0 : -1);
        this.run();
        return;
      case "breakable_lines": return { ok: true, lines: Object.fromEntries(this.lines) };
      case "set_breakpoints": return this.setBreakpoints(msg.breakpoints);
      case "frame_vars": {
        const frame = this.stack?.[msg.frameIndex];
        if (!this.resume || !frame) return { ok: false, error: "No such paused frame" };
        const view = new DataView(this.exports.memory.buffer);
        return { ok: true, frame_index: msg.frameIndex, variables: variables(view, frame) };
      }
      case "expand": return { ok: false, error: "No expandable Wasm values" };
      case "pause":
        if (!this.resume) this.step("pause", -1);
        return;
      case "resume_frame": {
        if (!this.resumeFrame) return;
        if (msg.pauseAfter) this.step("pause", -1);
        const resume = this.resumeFrame;
        this.resumeFrame = null;
        resume(encodeInputSnapshot(msg.input || {}));
        return;
      }
      case "stop": return { ok: true, status: "stopped" };
      case "step_into": case "step_over": case "step_out": case "continue": {
        if (!this.resume) throw new Error("Program is not paused");
        const limits = { step_into: -1, step_over: this.depth, step_out: this.depth - 1, continue: 0 };
        this.step("step", limits[msg.op]);
        const resume = this.resume;
        this.resume = this.stack = null;
        resume();
        return;
      }
      default: throw new Error("Unknown WebAssembly debugger command");
    }
  }
}
