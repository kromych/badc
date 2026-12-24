// What the page shows for a trap in a program that runs as a Wasm module:
// the fault as the interpreter names it, and the function it happened in, from
// the module's name section. Each browser words its traps its own way.
const FAULTS = [
  [/out of bounds memory|memory access out of bounds|^index out of bounds/i, "out-of-bounds: memory access outside the program's memory"],
  [/divi(de|sion) by zero|remainder by zero/i, "integer division by zero"],
  [/unrepresentable|integer overflow/i, "integer division overflow"],
  [/table|null function|indirect call|call_indirect|signature/i, "call through an invalid function pointer"],
  [/unreachable/i, "the program trapped (a trap, a trapping check, or an unreachable point reached)"],
  [/call stack|too much recursion/i, "stack overflow"],
];

function reader(bytes) {
  let at = 0;
  const u32 = () => {
    let value = 0;
    for (let shift = 0; ; shift += 7) {
      const byte = bytes[at++];
      value += (byte & 0x7f) * 2 ** shift;
      if (byte < 0x80) return value;
    }
  };
  const take = (len) => bytes.subarray(at, (at += len));
  return { u32, take, more: () => at < bytes.length };
}

// The name of function `index` in the module's name section, or null.
export function functionName(module, index) {
  for (const section of WebAssembly.Module.customSections(module, "name")) {
    const parts = reader(new Uint8Array(section));
    while (parts.more()) {
      const id = parts.u32();
      const names = reader(parts.take(parts.u32()));
      if (id !== 1) continue;
      for (let left = names.u32(); left > 0; left--) {
        const func = names.u32();
        const name = names.take(names.u32());
        if (func === index) return new TextDecoder().decode(name);
      }
    }
  }
  return null;
}

export function describeTrap(err, module) {
  const text = err instanceof Error ? err.message : String(err);
  const isStack = err instanceof RangeError || err?.name === "InternalError";
  if (!isStack && !(err instanceof WebAssembly.RuntimeError)) return `error: runtime: ${text}`;
  const fault = FAULTS.find(([pattern]) => pattern.test(text))?.[1] ?? text;
  const frame = /wasm-function\[(\d+)\]/.exec(err.stack || "");
  const name = frame && functionName(module, Number(frame[1]));
  return `error: runtime: ${fault}${name ? ` in \`${name}\`` : ""}`;
}
