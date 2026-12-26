// The DWARF 4 subset emitted by src/badc_codegen/wasm/debug.rs. Addresses
// are relative to the Code payload of the final linked wasm32 module.
const decoder = new TextDecoder();

export class Reader {
  constructor(bytes, pos = 0) {
    this.bytes = bytes;
    this.pos = pos;
    this.view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  }

  take(n) {
    const start = this.pos;
    this.pos += n;
    if (this.pos > this.bytes.length) throw new Error("Truncated Wasm debug data");
    return this.bytes.subarray(start, this.pos);
  }

  byte() { return this.view.getUint8(this.pos++); }
  word() { this.pos += 2; return this.view.getUint16(this.pos - 2, true); }
  dword() { this.pos += 4; return this.view.getUint32(this.pos - 4, true); }

  leb(signed = false) {
    let value = 0;
    for (let shift = 0; shift < 35; shift += 7) {
      const b = this.byte();
      value |= (b & 127) << shift;
      if (!(b & 128)) {
        if (!signed) return value >>> 0;
        if (shift < 28 && (b & 64)) value |= -1 << (shift + 7);
        return value;
      }
    }
    throw new Error("Invalid LEB128 operand");
  }

  string() {
    const end = this.bytes.indexOf(0, this.pos);
    if (end < 0) throw new Error("Unterminated DWARF string");
    return decoder.decode(this.take(end - this.pos + 1).subarray(0, -1));
  }

  unit() {
    const body = new Reader(this.take(this.dword()));
    if (body.word() !== 4) throw new Error("Expected DWARF 4");
    return body;
  }
}

function abbreviations(reader) {
  const table = new Map();
  for (let id; (id = reader.leb());) {
    const tag = reader.leb(), children = reader.byte(), fields = [];
    for (;;) {
      const attr = reader.leb(), form = reader.leb();
      if (!attr && !form) break;
      fields.push([attr, form]);
    }
    table.set(id, { tag, children, fields });
  }
  return table;
}

function attribute(r, form, strings) {
  switch (form) {
    case 0x01: case 0x06: case 0x13: case 0x17: return r.dword(); // addr, data4, ref4, sec_offset
    case 0x05: return r.word();
    case 0x0b: return r.byte();
    case 0x0e: return new Reader(strings, r.dword()).string();
    case 0x0f: return r.leb();
    case 0x18: return r.take(r.leb()); // exprloc
    case 0x19: return true; // flag_present
    default: throw new Error(`Unsupported DWARF form ${form}`);
  }
}

// A promoted local ends in DW_OP_stack_value. The host has no address
// for it, even when the local number happens to match a frame index.
function frameLocation(expr) {
  const r = new Reader(expr);
  if (r.byte() !== 0xed || r.byte() !== 0) return null;
  const fp = r.leb();
  if (r.pos === expr.length) return { fp, offset: 0 };
  if (r.byte() !== 0x23) return null;
  const offset = r.leb();
  return r.pos === expr.length ? { fp, offset } : null;
}

function readUnit(unit, abbrev, strings) {
  const table = abbreviations(new Reader(abbrev, unit.dword()));
  if (unit.byte() !== 4) throw new Error("Expected wasm32 DWARF addresses");
  const types = new Map(), functions = new Map();
  let func, lineTable;
  while (unit.pos < unit.bytes.length) {
    const ref = unit.pos + 4; // CU-relative references include unit_length
    const code = unit.leb();
    if (!code) { func = null; continue; }
    const { tag, fields } = table.get(code);
    const a = {};
    for (const [attr, form] of fields) a[attr] = attribute(unit, form, strings);
    const name = a[3], type = types.get(a[0x49]);
    switch (tag) {
      case 0x11: lineTable = a[0x10]; break; // compile unit
      case 0x24: types.set(ref, { name, size: a[11], encoding: a[0x3e] }); break;
      case 0x0f: types.set(ref, { name: (type?.name || "void") + " *", size: a[11], pointer: true }); break;
      case 0x2e: { // subprogram with high_pc encoded as a length
        const low = a[0x11], end = low + a[0x12];
        func = null;
        if (low < end && end <= 0xffffffff) {
          func = { fn: name, low, fileId: a[0x3a], locals: [], fp: null };
          functions.set(end, func);
        }
        break;
      }
      case 0x05: case 0x34: { // formal parameter or variable
        if (!func || !type || func.fileId !== a[0x3a]) break;
        const loc = frameLocation(a[2]);
        if (loc) func.fp ??= loc.fp;
        const offset = loc && loc.fp === func.fp ? loc.offset : null;
        func.locals.push({ name, type, offset, param: tag === 5, declLine: a[0x3b] });
        break;
      }
    }
  }
  return { functions, lineTable };
}

function lineRows(r, functions, filenames, sites) {
  const header = new Reader(r.take(r.dword()));
  header.take(5); // instruction length, max operations, default, line base, range
  header.take(header.byte() - 1); // standard opcode operand counts
  if (header.byte() !== 0) throw new Error("Unexpected DWARF directory table");
  const files = [null];
  for (let name; (name = header.string());) {
    files.push(name);
    header.leb(); header.leb(); header.leb();
  }
  let pc, rows, line, file;
  while (r.pos < r.bytes.length) {
    const op = r.byte();
    switch (op) {
      case 0: {
        const ext = new Reader(r.take(r.leb())), kind = ext.byte();
        if (kind === 2) { // DW_LNE_set_address
          pc = ext.dword(); line = 1; file = 1; rows = null;
        } else if (kind === 1) { // DW_LNE_end_sequence
          const fn = functions.get(pc);
          if (!fn || !rows || !filenames.has(files[fn.fileId])) break;
          for (const row of rows) {
            if (row.pc < fn.low || row.pc >= pc || !row.line || row.file !== fn.fileId) continue;
            sites.set(row.pc, { pc: row.pc, line: row.line, file: files[row.file],
              fn: fn.fn, fp: fn.fp, locals: fn.locals });
          }
        }
        break;
      }
      case 1: rows?.push({ pc, file, line }); break;
      case 2: pc += r.leb(); break;
      case 3: line += r.leb(true); break;
      case 4: file = r.leb(); break;
      case 5: r.leb(); break; // column
      case 10: rows = []; break; // prologue_end, frame now established
      default: throw new Error(`Unsupported line opcode ${op}`);
    }
  }
}

export function wasmSites(module, filenames) {
  function section(name) {
    const bytes = WebAssembly.Module.customSections(module, ".debug_" + name)[0];
    if (!bytes) throw new Error(`No .debug_${name} for this program`);
    return new Uint8Array(bytes);
  }
  const info = new Reader(section("info")), abbrev = section("abbrev");
  const strings = section("str"), lines = section("line"), sites = new Map();
  while (info.pos < info.bytes.length) {
    const { functions, lineTable } = readUnit(info.unit(), abbrev, strings);
    lineRows(new Reader(lines, lineTable).unit(), functions, filenames, sites);
  }
  return [...sites.values()].sort((a, b) => a.pc - b.pc);
}
