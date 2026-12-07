// End-to-end test for the playground WASM debugger (`wasm_debug_start` / `wasm_debug_cmd`).
//   node playground/check_debugger.mjs
// Needs site/badc_playground.wasm (built by `python3 playground/build.py`).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
  adjustBreakpointsForEdit,
  classifyDebugValue,
  collectPendingExpands,
  snapshotVarValues,
  sortedBreakpointsList,
} from "./site/debugger_ui.js";

const SITE = new URL("./site/", import.meta.url);
const enc = new TextEncoder();
const dec = new TextDecoder();

let wasm;
const out = { 1: "", 2: "" };
const { instance } = await WebAssembly.instantiate(
  await readFile(new URL("badc_playground.wasm", SITE)),
  {
    env: {
      host_now_ms: () => performance.now(),
      host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
      host_write: (fd, ptr, len) => {
        out[fd === 2 ? 2 : 1] += dec.decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice());
      },
    },
  }
);
wasm = instance.exports;

function encodeBps(bps) {
  const list = bps || [];
  const parts = list.map((b) => [enc.encode(b.file), b.line >>> 0]);
  let size = 4;
  for (const [f] of parts) size += 4 + f.length + 4;
  const buf = new Uint8Array(size);
  const view = new DataView(buf.buffer);
  let at = 0;
  view.setUint32(at, parts.length, true);
  at += 4;
  for (const [f, line] of parts) {
    view.setUint32(at, f.length, true);
    at += 4;
    buf.set(f, at);
    at += f.length;
    view.setUint32(at, line, true);
    at += 4;
  }
  return buf;
}

function callJson(fn, payload) {
  const p = wasm.wasm_alloc(payload.length);
  new Uint8Array(wasm.memory.buffer, p, payload.length).set(payload);
  const packed = fn(p, payload.length);
  wasm.wasm_dealloc(p, payload.length);
  const rp = Number(packed & 0xffffffffn);
  const rl = Number(packed >> 32n);
  const text = dec.decode(new Uint8Array(wasm.memory.buffer, rp, rl).slice());
  wasm.wasm_dealloc(rp, rl);
  return JSON.parse(text);
}

function debugStart({ target = "linux-x64", flags = "-Wall", startAction = "pause", files, breakpoints = [] }) {
  out[1] = out[2] = "";
  const head = [target, flags, startAction, files[0].name].map((s) => enc.encode(s));
  const body = files.map((f) => [enc.encode(f.name), enc.encode(f.content)]);
  const bpBuf = encodeBps(breakpoints);
  let size = 4 + bpBuf.length;
  for (const h of head) size += 4 + h.length;
  for (const [a, b] of body) size += 8 + a.length + b.length;
  const buf = new Uint8Array(size);
  const view = new DataView(buf.buffer);
  let at = 0;
  const put = (b) => {
    view.setUint32(at, b.length, true);
    buf.set(b, at + 4);
    at += 4 + b.length;
  };
  head.forEach(put);
  view.setUint32(at, body.length, true);
  at += 4;
  body.forEach(([a, b]) => (put(a), put(b)));
  buf.set(bpBuf, at);
  return callJson(wasm.wasm_debug_start, buf);
}

function debugCmd(op, extra = {}) {
  const opBytes = enc.encode(op);
  let buf;
  if (op === "set_breakpoints") {
    const bp = encodeBps(extra.breakpoints);
    buf = new Uint8Array(4 + opBytes.length + bp.length);
    new DataView(buf.buffer).setUint32(0, opBytes.length, true);
    buf.set(opBytes, 4);
    buf.set(bp, 4 + opBytes.length);
  } else if (op === "frame_vars") {
    buf = new Uint8Array(4 + opBytes.length + 4);
    const v = new DataView(buf.buffer);
    v.setUint32(0, opBytes.length, true);
    buf.set(opBytes, 4);
    v.setUint32(4 + opBytes.length, extra.frameIndex >>> 0, true);
  } else if (op === "expand") {
    const ex = extra.expand;
    const tag = enc.encode(String(ex.type_tag));
    const dims = Array.isArray(ex.array_dims) ? ex.array_dims : [];
    buf = new Uint8Array(4 + opBytes.length + 4 + 4 + tag.length + 16 + dims.length * 4);
    const v = new DataView(buf.buffer);
    let at = 0;
    v.setUint32(at, opBytes.length, true); at += 4;
    buf.set(opBytes, at); at += opBytes.length;
    v.setUint32(at, ex.unit_idx >>> 0, true); at += 4;
    v.setUint32(at, tag.length, true); at += 4;
    buf.set(tag, at); at += tag.length;
    const addr = BigInt(ex.addr);
    v.setUint32(at, Number(addr & 0xffffffffn), true); at += 4;
    v.setUint32(at, Number((addr >> 32n) & 0xffffffffn), true); at += 4;
    v.setUint32(at, (ex.fn_ptr_indirection || 0) >>> 0, true); at += 4;
    v.setUint32(at, dims.length >>> 0, true); at += 4;
    for (const d of dims) {
      v.setUint32(at, d >>> 0, true); at += 4;
    }
  } else {
    buf = new Uint8Array(4 + opBytes.length);
    new DataView(buf.buffer).setUint32(0, opBytes.length, true);
    buf.set(opBytes, 4);
  }
  return callJson(wasm.wasm_debug_cmd, buf);
}

function findVar(list, name) {
  const found = (list || []).find((v) => v.name === name);
  assert.ok(found, `expected variable ${name} in ${JSON.stringify(list)}`);
  return found;
}

// 1. C breakpoints, stepping, stack frames, structs, linked-list expand, live stdout
{
  const src = `\
#include <stdio.h>
struct Node { int val; struct Node *next; };
int g_total = 0;
int sum_list(struct Node *p) {
    if (!p) return 0;
    int sub = sum_list(p->next);
    g_total += p->val;
    return p->val + sub;
}
int main(void) {
    struct Node b = { 30, 0 };
    struct Node a = { 12, &b };
    int ans = sum_list(&a);
    printf("ans=%d\\n", ans);
    return 0;
}
`;
  let res = debugStart({
    files: [{ name: "main.c", content: src }],
    startAction: "continue",
    breakpoints: [{ file: "main.c", line: 7 }],
  });
  assert.equal(res.ok, true);
  assert.equal(res.status, "paused");
  assert.equal(res.reason, "breakpoint");
  assert.equal(res.location.line, 7);
  // Innermost frame is sum_list(&b), caller is sum_list(&a), then main.
  assert.equal(res.frames.length, 3);
  assert.equal(res.frames[0].function, "sum_list");
  assert.equal(res.frames[1].function, "sum_list");
  assert.equal(res.frames[1].line, 6);
  assert.equal(res.frames[2].function, "main");
  assert.equal(res.frames[2].line, 13);

  // Lazy expand `p` in frame 0 -> val == 30, next == NULL
  const p0 = findVar(res.variables.params, "p");
  assert.ok(p0.expand, "pointer p should have expand handle");
  const exp0 = debugCmd("expand", { expand: p0.expand });
  assert.equal(exp0.ok, true);
  assert.equal(findVar(exp0.children, "val").value, "30");
  assert.equal(findVar(exp0.children, "next").value, "NULL");

  // Inspect caller frame #1 -> `p` points to node `a` (val == 12)
  const fv1 = debugCmd("frame_vars", { frameIndex: 1 });
  assert.equal(fv1.ok, true);
  const p1 = findVar(fv1.variables.params, "p");
  const exp1 = debugCmd("expand", { expand: p1.expand });
  assert.equal(findVar(exp1.children, "val").value, "12");

  // Step Over line 7 -> g_total becomes 30, stops on line 8
  res = debugCmd("step_over");
  assert.equal(res.status, "paused");
  assert.equal(res.location.line, 8);
  assert.equal(findVar(res.variables.globals, "g_total").value, "30");

  // Clear breakpoints and continue to exit
  const bpRes = debugCmd("set_breakpoints", { breakpoints: [] });
  assert.equal(bpRes.ok, true);
  res = debugCmd("continue");
  assert.equal(res.status, "exited");
  assert.equal(res.exit_code, 0);
  assert.equal(out[1], "ans=42\n");
  console.log("1. C breakpoints, stack, lazy pointer expand, step_over, stdout: ok");
}

// 2. Multi-file C stepping across files
{
  const files = [
    {
      name: "main.c",
      content: "int triple(int x);\nint main(void) {\n    int v = triple(7);\n    return v;\n}\n",
    },
    {
      name: "math.c",
      content: "int triple(int x) {\n    int y = x * 3;\n    return y;\n}\n",
    },
  ];
  let res = debugStart({ files, startAction: "pause" });
  assert.equal(res.status, "paused");
  assert.equal(res.location.file, "main.c");
  assert.equal(res.location.line, 3);

  res = debugCmd("step_into");
  assert.equal(res.status, "paused");
  assert.equal(res.location.file, "math.c");
  assert.equal(res.location.line, 2);
  assert.equal(findVar(res.variables.params, "x").value, "7");

  res = debugCmd("step_out");
  assert.equal(res.status, "paused");
  assert.equal(res.location.file, "main.c");
  assert.equal(res.location.line, 4);
  assert.equal(findVar(res.variables.locals, "v").value, "21");

  res = debugCmd("continue");
  assert.equal(res.status, "exited");
  assert.equal(res.exit_code, 21);
  console.log("2. Multi-file C step_into / step_out across files: ok");
}

// 3. Post-mortem inspection on runtime fault (--track-pointers use-after-free)
{
  const src = `\
#include <stdlib.h>
int boom(int n) {
    int *p = malloc(sizeof(int));
    *p = n;
    free(p);
    return *p;
}
int main(void) {
    return boom(99);
}
`;
  const res = debugStart({
    files: [{ name: "main.c", content: src }],
    flags: "--track-pointers",
    startAction: "continue",
  });
  assert.equal(res.ok, true);
  assert.equal(res.status, "faulted");
  assert.match(res.error, /use-after-free/i);
  assert.equal(res.location.line, 6);
  assert.equal(res.frames.length, 2);
  assert.equal(findVar(res.variables.params, "n").value, "99");
  debugCmd("stop");
  console.log("3. Post-mortem fault inspection (--track-pointers): ok");
}

// 4. Infinite loop yield & pause
{
  const src = "int main(void) {\n    int k = 0;\n    while (1) { k++; }\n    return k;\n}\n";
  let res = debugStart({
    files: [{ name: "main.c", content: src }],
    startAction: "continue",
  });
  assert.equal(res.ok, true);
  assert.equal(res.status, "yielded");
  res = debugCmd("pause");
  assert.equal(res.status, "paused");
  assert.equal(res.reason, "pause");
  assert.equal(res.location.line, 3);
  assert.ok(Number(findVar(res.variables.locals, "k").value) > 0);
  debugCmd("stop");
  console.log("4. Infinite loop yield & pause: ok");
}

// 5. C3, Modula-2, Hare debugging through WASM (params, locals, and globals)
{
  const c3Res = debugStart({
    files: [{
      name: "main.c3",
      content: "module main;\nint g_bias = 5;\nfn int inc(int x) {\n    int y = x + g_bias;\n    return y;\n}\nfn int main() {\n    return inc(37);\n}\n",
    }],
    startAction: "continue",
    breakpoints: [{ file: "main.c3", line: 5 }],
  });
  assert.equal(c3Res.status, "paused");
  assert.equal(c3Res.location.line, 5);
  assert.equal(findVar(c3Res.variables.params, "x").value, "37");
  assert.equal(findVar(c3Res.variables.locals, "y").value, "42");
  assert.equal(findVar(c3Res.variables.globals, "main::g_bias").value, "5");
  assert.equal(debugCmd("continue").exit_code, 42);

  const m2Res = debugStart({
    files: [{
      name: "Main.mod",
      content: "MODULE Main;\nVAR r: INTEGER;\nPROCEDURE P(x: INTEGER): INTEGER;\nVAR tmp: INTEGER;\nBEGIN\n  tmp := x + r;\n  RETURN tmp\nEND P;\nBEGIN\n  r := 2;\n  r := P(10)\nEND Main.\n",
    }],
    startAction: "continue",
    breakpoints: [{ file: "Main.mod", line: 7 }],
  });
  assert.equal(m2Res.status, "paused");
  assert.equal(m2Res.location.line, 7);
  assert.equal(findVar(m2Res.variables.params, "x").value, "10");
  assert.equal(findVar(m2Res.variables.locals, "tmp").value, "12");
  assert.equal(findVar(m2Res.variables.globals, "Main.r").value, "2");
  assert.equal(debugCmd("continue").exit_code, 0);

  const hareRes = debugStart({
    files: [{
      name: "main.ha",
      content: "let g_scale: int = 3;\nfn mul(n: int) int = {\n\tlet out = n * g_scale;\n\treturn out;\n};\nexport fn main() void = {\n\tlet v = mul(5);\n\tg_scale = v;\n};\n",
    }],
    startAction: "continue",
    breakpoints: [{ file: "main.ha", line: 4 }],
  });
  assert.equal(hareRes.status, "paused");
  assert.equal(hareRes.location.line, 4);
  assert.equal(findVar(hareRes.variables.params, "n").value, "5");
  assert.equal(findVar(hareRes.variables.locals, "out").value, "15");
  assert.equal(findVar(hareRes.variables.globals, "g_scale").value, "3");
  assert.equal(debugCmd("continue").exit_code, 0);
  console.log("5. C3, Modula-2, and Hare WASM debugging (params, locals, globals): ok");
}

// 6. Breakpoint line adjustment, pending expand, and path disambiguation unit checks
{
  // Mid-line / multi-line insert
  const bps1 = new Set([2, 5, 8]);
  adjustBreakpointsForEdit(bps1, "a\nb\nc\nd\ne\nf\ng\nh\n", "a\nb\nX\nY\nc\nd\ne\nf\ng\nh\n", 8);
  assert.deepEqual([...bps1].sort((a, b) => a - b), [2, 7, 10]);

  // Enter at column 0 of line 2 shifts line 2 down to line 3
  const bps2 = new Set([1, 2, 3]);
  adjustBreakpointsForEdit(bps2, "L1\nL2\nL3", "L1\n\nL2\nL3", 4);
  assert.deepEqual([...bps2].sort((a, b) => a - b), [1, 3, 4]);

  // Enter in middle of line 2 keeps line 2 and shifts line 3
  const bps3 = new Set([1, 2, 3]);
  adjustBreakpointsForEdit(bps3, "L1\nfoo bar\nL3", "L1\nfoo\n bar\nL3", 7);
  assert.deepEqual([...bps3].sort((a, b) => a - b), [1, 2, 4]);

  // Deleting whole lines 2..3 drops breakpoints on 2 & 3 and shifts 4 -> 2
  const bps4 = new Set([1, 2, 3, 4]);
  adjustBreakpointsForEdit(bps4, "L1\nL2\nL3\nL4", "L1\nL4", 3);
  assert.deepEqual([...bps4].sort((a, b) => a - b), [1, 2]);

  // Backspace deleting blank line 2 shifts line 3 -> 2
  const bps5 = new Set([1, 2, 3, 4]);
  adjustBreakpointsForEdit(bps5, "L1\n\nL3\nL4", "L1\nL3\nL4", 3);
  assert.deepEqual([...bps5].sort((a, b) => a - b), [1, 2, 3]);

  // collectPendingExpands finds open lazy pointer paths and disambiguates duplicate names
  const vars = {
    params: [],
    locals: [
      { name: "p", value: "0x10", expand: { unit_idx: 0, type_tag: "1", addr: 16, array_dims: [], fn_ptr_indirection: 0 }, children: [] },
      { name: "p", value: "0x20", expand: { unit_idx: 0, type_tag: "1", addr: 32, array_dims: [], fn_ptr_indirection: 0 }, children: [] },
    ],
    globals: [],
  };
  const snap = snapshotVarValues(1, vars);
  assert.equal(snap.get("1:locals:p"), "0x10");
  assert.equal(snap.get("1:locals:p#1"), "0x20");
  const pending = collectPendingExpands(vars, new Set(["locals:p#1"]), new Map(), new Set());
  assert.equal(pending.length, 1);
  assert.equal(pending[0].path, "locals:p#1");
  assert.equal(pending[0].expand.addr, 32);

  const bpMap = new Map([["b.c", new Set([5, 2])], ["a.c", new Set([10])]]);
  assert.deepEqual(sortedBreakpointsList(bpMap), [
    { file: "a.c", line: 10 },
    { file: "b.c", line: 2 },
    { file: "b.c", line: 5 },
  ]);
  assert.equal(classifyDebugValue("<uninitialized>"), "dbg-val-null");
  console.log("6. Breakpoint edit shift & pending-expand helpers: ok");
}

// 7. Malformed WASM payloads, -x assembler, --explain, and pointer-to-array expand
{
  assert.equal(callJson(wasm.wasm_debug_start, new Uint8Array(0)).ok, false);
  assert.equal(callJson(wasm.wasm_debug_cmd, new Uint8Array(0)).ok, false);

  const explainRes = debugStart({
    files: [{ name: "main.c", content: "int main(void) { return 0; }\n" }],
    flags: "--explain E0001",
  });
  assert.equal(explainRes.ok, false);

  const asmFlagRes = debugStart({
    files: [{ name: "main.c", content: ".text\nret\n" }],
    flags: "-x assembler",
  });
  assert.equal(asmFlagRes.ok, false);

  const arrPtrRes = debugStart({
    files: [{
      name: "main.c",
      content: "int main(void) {\n    int row[3] = { 4, 5, 6 };\n    int (*p)[3] = &row;\n    return (*p)[2];\n}\n",
    }],
    startAction: "continue",
    breakpoints: [{ file: "main.c", line: 4 }],
  });
  assert.equal(arrPtrRes.status, "paused");
  const p = findVar(arrPtrRes.variables.locals, "p");
  assert.ok(p.expand, "int (*p)[3] should be expandable");
  const expanded = debugCmd("expand", { expand: p.expand });
  assert.equal(expanded.ok, true);
  assert.equal(findVar(expanded.children, "[0]").value, "4");
  assert.equal(findVar(expanded.children, "[2]").value, "6");

  // Out-of-bounds frame_index and expand unit_idx must not trap
  const badFrame = debugCmd("frame_vars", { frameIndex: 999999 });
  assert.equal(badFrame.ok, true);
  assert.deepEqual(badFrame.variables.locals, []);
  const badExpand = debugCmd("expand", {
    expand: { unit_idx: 9999, type_tag: "1", addr: 0xdeadbeef, array_dims: [], fn_ptr_indirection: 0 },
  });
  assert.equal(badExpand.ok, true);
  assert.deepEqual(badExpand.children, []);
  debugCmd("stop");

  // Passive asm mode must NOT execute guest code when `--interp` is passed in flags
  {
    out[1] = out[2] = "";
    const parts = ["asm", "linux-x64", "--interp", '#include <stdio.h>\nint main(void){puts("RAN");return 0;}\n', "exe"].map((s) => enc.encode(s));
    let size = 0;
    for (const p of parts) size += 4 + p.length;
    const req = new Uint8Array(size);
    const rv = new DataView(req.buffer);
    let at = 0;
    for (const p of parts) {
      rv.setUint32(at, p.length, true);
      req.set(p, at + 4);
      at += 4 + p.length;
    }
    const p = wasm.wasm_alloc(req.length);
    new Uint8Array(wasm.memory.buffer, p, req.length).set(req);
    const packed = wasm.wasm_run(p, req.length);
    wasm.wasm_dealloc(p, req.length);
    const rp = Number(packed & 0xffffffffn);
    const rl = Number(packed >> 32n);
    const view = new DataView(wasm.memory.buffer, rp, rl);
    const metaLen = view.getUint32(0, true);
    const meta = JSON.parse(dec.decode(new Uint8Array(wasm.memory.buffer, rp + 4, metaLen).slice()));
    wasm.wasm_dealloc(rp, rl);
    assert.equal(meta.ok, true);
    assert.equal(meta.mode, "asm");
    assert.equal(out[1], "");
  }

  // Oversized Modula-2 static array (> 64 MiB) is rejected cleanly without OOM/trap
  const hugeM2 = debugStart({
    files: [{
      name: "Huge.mod",
      content: "MODULE Huge;\nVAR big: ARRAY [0..100000000] OF CHAR;\nBEGIN\n  big[0] := 'A'\nEND Huge.\n",
    }],
    startAction: "pause",
  });
  assert.equal(hugeM2.ok, false);
  assert.match(hugeM2.error, /static storage|limit/i);
  console.log("7. Malformed WASM payloads, --interp passive gate, huge static cap, pointer-to-array expand: ok");
}

console.log("all playground debugger checks passed");
