// Instrument a final badc wasm32 module. PCs refer to the original Code
// payload, including its function count and every body size and local list.
import { Reader } from "./debug_dwarf.js";

// Counts and indices are unsigned. Nonnegative i32.const operands need
// another byte when the last payload bit would make them negative.
function leb(n, signed = false) {
  const out = [];
  do {
    const b = n & 127;
    n >>>= 7;
    out.push(n || (signed && (b & 64)) ? b | 128 : b);
  } while (out.at(-1) & 128);
  return out;
}

function join(parts) {
  const out = new Uint8Array(parts.reduce((n, part) => n + part.length, 0));
  let pos = 0;
  for (const part of parts) {
    out.set(part, pos);
    pos += part.length;
  }
  return out;
}

// Keep the original function index as a forwarding wrapper. Calling the
// original body through a new index gives us a single point to pop its
// frame even with early returns, multiple results, recursion and tables.
function wrap(session, i, count, body) {
  const type = session.types[i], params = session.params[type];
  const index = session.imports + count + session.extra.length;
  session.extra.push(type);
  session.bodies.push(leb(body.length), body);
  const code = [0, 0x10, ...leb(session.enter)]; // no locals, call enter
  for (let n = 0; n < params; n++) code.push(0x20, ...leb(n));
  code.push(0x10, ...leb(index), 0x10, ...leb(session.leave), 0x0b);
  return code;
}

function sessionSection(session, id, r) {
  const count = r.leb();
  for (let i = 0; i < count; i++) {
    if (id === 1) {
      if (r.byte() !== 0x60) throw new Error("Expected a Wasm function type");
      // badc emits one-byte parameter and result types.
      const params = r.leb();
      session.params.push(params);
      r.take(params);
      r.take(r.leb());
    } else if (id === 3) {
      session.types.push(r.leb());
    } else {
      const name = new TextDecoder().decode(r.take(r.leb()));
      const kind = r.byte(), index = r.leb();
      if (kind === 0 && name.startsWith("__badc_dbg_")) {
        const key = name.slice("__badc_dbg_".length);
        if (["enter", "leave", "line"].includes(key)) session[key] = index;
      }
    }
  }
}

function rewriteCode(bytes, sites, session) {
  const r = new Reader(bytes);
  const count = r.leb(), parts = [];
  let next = 0;
  for (let i = 0; i < count; i++) {
    const size = r.leb(), end = r.pos + size;
    let from = r.pos;
    for (let groups = r.leb(); groups; groups--) {
      r.leb();
      r.pos++; // badc emits one-byte local value types
    }
    const body = [], before = next;
    while (next < sites.length && sites[next].pc < end) {
      const { pc, fp } = sites[next];
      if (pc < r.pos) throw new Error(`PC ${pc} is in a function header or local list`);
      const id = ++next;
      const code = [0x41, ...leb(id, true), ...(fp == null ? [0x41, 0] : [0x20, ...leb(fp)]),
        0x10, ...leb(session.line)];
      body.push(bytes.subarray(from, pc), code);
      from = pc;
    }
    body.push(bytes.subarray(from, end));
    let patched = body.length === 1 ? body[0] : join(body);
    if (next !== before) patched = wrap(session, i, count, patched);
    parts.push(leb(patched.length), patched);
    r.pos = end;
  }
  if (next !== sites.length) throw new Error(`PC ${sites[next].pc} is outside the Code section`);
  const types = [...session.types, ...session.extra];
  const section = join([leb(types.length), ...types.map((type) => leb(type))]);
  session.parts[session.functionSection] = join([[3], leb(section.length), section]);
  return join([leb(types.length), ...parts, ...session.bodies]);
}

// A baseline built with no sites just drops the same debug sections.
export function instrument(binary, sites, module = new WebAssembly.Module(binary)) {
  const bytes = binary instanceof Uint8Array ? binary : new Uint8Array(binary);
  const imports = WebAssembly.Module.imports(module).filter((i) => i.kind === "function");
  if (sites.length && !imports.some((i) => i.module === "playground" && i.name === "__debug_stop")) {
    throw new Error("Missing playground.__debug_stop import");
  }
  let previous = -1;
  for (const { pc, fp } of sites) {
    if (!Number.isInteger(pc) || pc <= previous) throw new Error(`Invalid or unordered PC ${pc}`);
    if (fp != null && (!Number.isInteger(fp) || fp < 0 || fp > 0xffffffff)) {
      throw new Error(`Invalid frame local ${fp} at PC ${pc}`);
    }
    previous = pc;
  }

  const parts = [bytes.subarray(0, 8)], r = new Reader(bytes, 8);
  const session = sites.length ? {
    imports: imports.length,
    parts, params: [], types: [], extra: [], bodies: [],
  } : null;
  let needCode = sites.length > 0;
  while (r.pos < bytes.length) {
    const start = r.pos, id = bytes[r.pos++], size = r.leb();
    const base = r.pos, end = base + size;
    if (session && (id === 1 || id === 3 || id === 7)) {
      sessionSection(session, id, new Reader(bytes.subarray(base, end)));
      if (id === 3) session.functionSection = parts.length;
    }
    if (id === 0) {
      const len = r.leb();
      const name = new TextDecoder().decode(bytes.subarray(r.pos, r.pos + len));
      if (name.startsWith(".debug_")) {
        r.pos = end;
        continue;
      }
    }
    if (needCode && id === 10) {
      if ([session.enter, session.leave, session.line].some((i) => i == null)) {
        throw new Error("Missing debug helpers");
      }
      const code = rewriteCode(bytes.subarray(base, end), sites, session);
      parts.push([10], leb(code.length), code);
      needCode = false;
    } else {
      parts.push(bytes.subarray(start, end));
    }
    r.pos = end;
  }
  if (needCode) throw new Error("Missing Code section");
  const result = join(parts);
  if (sites.length && !WebAssembly.validate(result)) {
    throw new Error("Invalid WebAssembly debug location or hook signature");
  }
  return result;
}
