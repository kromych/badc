// badc emits one DWARF 4 line sequence per Wasm function. Its end address
// matches DW_AT_high_pc even when the linker reorders the functions.
function functions(info) {
  const byEnd = new Map();
  let current;
  for (const die of info.split(/^0x[\da-f]+:\s+/m)) {
    const name = /DW_AT_name\s+\("([^"]+)"\)/.exec(die)?.[1];
    const file = /DW_AT_decl_file\s+\("([^"]+)"\)/.exec(die)?.[1];
    if (die.startsWith("DW_TAG_subprogram")) {
      current = null;
      const low = Number(/DW_AT_low_pc\s+\((0x[\da-f]+)\)/.exec(die)?.[1]);
      const end = Number(/DW_AT_high_pc\s+\((0x[\da-f]+)\)/.exec(die)?.[1]);
      // The linker assigns discarded functions a low PC of 0xffffffff.
      if (!(low < end && end <= 0xffffffff)) continue;
      if (!file || /\.h$/i.test(file) || !name || name === "_start" || name === "__keep_debug_stop") continue;
      current = { low, fn: name, file, fp: null, locals: [] };
      byEnd.set(end, current);
      continue;
    }
    if (!current || !name || file !== current.file || !/^DW_TAG_(variable|formal_parameter)/.test(die)) continue;
    // An omitted addend means offset zero. DW_OP_stack_value instead
    // describes a promoted value, which the JS host cannot read from memory.
    const loc = /DW_AT_location\s+\(DW_OP_WASM_location 0x0 (0x[\da-f]+)(?:, DW_OP_plus_uconst (0x[\da-f]+))?\)/.exec(die);
    const type = /DW_AT_type\s+\(0x[\da-f]+ "([^"]+)"\)/.exec(die)?.[1];
    if (!loc || !type) continue;
    current.fp ??= Number(loc[1]);
    if (current.fp !== Number(loc[1])) continue;
    const declLine = Number(/DW_AT_decl_line\s+\((\d+)\)/.exec(die)?.[1]);
    const param = die.startsWith("DW_TAG_formal_parameter");
    current.locals.push({ name, type, offset: Number(loc[2] ?? 0), declLine, param });
  }
  return byEnd;
}

// llvm-dwarfdump --debug-info --debug-line. PCs are Code payload offsets.
export function locations(dump) {
  const [info, ...tables] = dump.split(/^debug_line\[0x[\da-f]+\]/m);
  const byEnd = functions(info);
  const sites = new Map();
  for (const table of tables) {
    const files = new Map();
    for (const [, id, name] of table.matchAll(/file_names\[\s*(\d+)\]:\s+name: "([^"]+)"/g)) {
      files.set(id, name);
    }
    let rows;
    for (const [, addr, num, id, flags] of table.matchAll(/^(0x[\da-f]+)\s+(\d+)\s+\d+\s+(\d+)(.*)$/gm)) {
      // Ignore the synthetic declaration row before the frame is ready.
      if (flags.includes("prologue_end")) rows = [];
      if (!flags.includes("end_sequence")) {
        rows?.push({ pc: Number(addr), line: Number(num), file: files.get(id) });
        continue;
      }
      const end = Number(addr);
      const func = byEnd.get(end);
      if (func && rows) {
        const { low, fn, file, fp } = func;
        for (const { pc, line, file: source } of rows) {
          if (pc < low || pc >= end || !line || source !== file) continue;
          // The probe pauses before the statement. DWARF has no lexical ranges here.
          const locals = func.locals.filter((v) => v.param || (v.declLine > 0 && v.declLine < line));
          sites.set(pc, { pc, fp, file, line, fn, locals });
        }
      }
      rows = null;
    }
  }
  return [...sites.values()].sort((a, b) => a.pc - b.pc);
}
