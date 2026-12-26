// Instrument a final badc wasm32 module. PCs refer to the original Code
// payload, including its function count and every body size and local list.
class Reader {
  constructor(bytes, pos = 0) {
    this.bytes = bytes;
    this.pos = pos;
  }

  u32() {
    let value = 0, shift = 0, b;
    do {
      b = this.bytes[this.pos++];
      value |= (b & 127) << shift;
      shift += 7;
    } while (b & 128);
    return value >>> 0;
  }
}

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

function hook(id, fp, flag, stop) {
  const key = leb(id, true);
  return [
    0x23, ...leb(flag), 0x41, ...key, 0x46, 0x04, 0x40, // if global.get == id
    0x41, 0, 0x24, ...leb(flag), // disarm before the host can reenter
    0x41, ...key, ...(fp == null ? [0x41, 0] : [0x20, ...leb(fp)]),
    0x10, ...leb(stop), 0x0b,
  ];
}

function rewriteCode(bytes, sites, flag, stop) {
  const r = new Reader(bytes);
  const count = r.u32(), parts = [leb(count)];
  let next = 0;
  for (let i = 0; i < count; i++) {
    const size = r.u32(), end = r.pos + size;
    let from = r.pos;
    for (let groups = r.u32(); groups; groups--) {
      r.u32();
      r.pos++; // badc emits one-byte local value types
    }
    const body = [];
    while (next < sites.length && sites[next].pc < end) {
      const { pc, fp } = sites[next];
      if (pc < r.pos) throw new Error(`PC ${pc} is in a function header or local list`);
      body.push(bytes.subarray(from, pc), hook(++next, fp, flag, stop));
      from = pc;
    }
    body.push(bytes.subarray(from, end));
    const patched = join(body);
    parts.push(leb(patched.length), patched);
    r.pos = end;
  }
  if (next !== sites.length) throw new Error(`PC ${sites[next].pc} is outside the Code section`);
  return join(parts);
}

export function instrument(binary, sites, armed = 0) {
  const bytes = binary instanceof Uint8Array ? binary : new Uint8Array(binary);
  const imports = WebAssembly.Module.imports(new WebAssembly.Module(bytes));
  const stop = imports.filter(i => i.kind === "function")
    .findIndex(i => i.module === "playground" && i.name === "__debug_stop");
  if (sites.length && stop < 0) throw new Error("Missing playground.__debug_stop import");
  if (!Number.isInteger(armed) || armed < 0 || armed > sites.length) {
    throw new Error(`Invalid armed site ID ${armed}`);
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
  let flag = imports.filter(i => i.kind === "global").length;
  let needGlobal = sites.length > 0, needCode = needGlobal;
  while (r.pos < bytes.length) {
    const start = r.pos, id = bytes[r.pos++], size = r.u32();
    const base = r.pos, end = base + size;
    if (id === 0) {
      const len = r.u32();
      const name = new TextDecoder().decode(bytes.subarray(r.pos, r.pos + len));
      if (name.startsWith(".debug_")) {
        r.pos = end;
        continue;
      }
    }
    // Append a mutable i32 after all existing globals, creating section 6
    // before exports, start, elements, data count or code if necessary.
    if (needGlobal && id >= 6 && id <= 12) {
      const count = id === 6 ? r.u32() : 0;
      const old = id === 6 ? bytes.subarray(r.pos, end) : [];
      const globals = join([leb(count + 1), old, [0x7f, 1, 0x41, ...leb(armed, true), 0x0b]]);
      parts.push([6], leb(globals.length), globals);
      flag += count;
      needGlobal = false;
      if (id === 6) {
        r.pos = end;
        continue;
      }
    }
    if (needCode && id === 10) {
      const code = rewriteCode(bytes.subarray(base, end), sites, flag, stop);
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
    throw new Error("Invalid probe PC, frame local or __debug_stop signature");
  }
  return result;
}
