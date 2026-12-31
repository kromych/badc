// End-to-end test for the playground debugger: the module's debug exports
// (`wasm_debug_start`, `wasm_debug_cmd`) called directly, site/worker.js run
// in a worker thread with the page's messages, and the page's pure helpers.
// Requests are encoded by site/protocol.js, the encoder the worker uses.
//   node playground/check_debugger.mjs
// Needs site/badc_playground.wasm (built by `python3 playground/build.py`).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import {
  adjustBreakpointsForEdit,
  classifyDebugValue,
  collectPendingExpands,
  renderBreakpointsHtml,
  renderStackHtml,
  renderVariablesHtml,
  snapshotVarValues,
  sortedBreakpointsList,
} from "./site/debugger_ui.js";
import {
  callExport,
  decodeJson,
  decodeRunReply,
  encodeDebugCmd,
  encodeDebugStart,
  encodeRunRequest,
} from "./site/protocol.js";
import { ProgramHost, canRunWasm } from "./site/program.js";
import { evaluateDebugCondition } from "./site/text_edit.js";
import { startSiteWorker } from "./worker_thread.mjs";

const SITE = new URL("./site/", import.meta.url);
const wasmModule = await WebAssembly.compile(await readFile(new URL("badc_playground.wasm", SITE)));

let wasm;
const out = { 1: "", 2: "" };
// One streaming decoder per stream, as site/worker.js decodes: a write may end
// inside a multibyte sequence.
let decoders;
function resetOutput() {
  out[1] = out[2] = "";
  decoders = { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") };
}
function endOutput() {
  out[1] += decoders[1].decode();
  out[2] += decoders[2].decode();
}
resetOutput();
const instance = await WebAssembly.instantiate(wasmModule, {
  env: {
    ...new ProgramHost().moduleImports(),
    host_now_ms: () => performance.now(),
    host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
    host_write: (fd, ptr, len) => {
      const key = fd === 2 ? 2 : 1;
      out[key] += decoders[key].decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice(), { stream: true });
    },
    host_gfx_submit: () => {},
  },
});
wasm = instance.exports;

function callJson(fn, payload) {
  return decodeJson(callExport(wasm, fn, payload));
}

function debugCmd(op, extra = {}) {
  return callJson(wasm.wasm_debug_cmd, encodeDebugCmd({ op, ...extra }));
}

// Compiles, then begins with the start action and the breakpoints, as the
// page does once the worker reports the program ready.
function debugStart({ target = "linux-x64", flags = "-Wall", startAction = "pause", files, activeFile, breakpoints = [] }) {
  resetOutput();
  const ready = callJson(wasm.wasm_debug_start, encodeDebugStart({ target, flags, files, activeFile }));
  if (!ready.ok) return ready;
  assert.equal(ready.status, "ready");
  assert.ok(Array.isArray(ready.diagnostics));
  return debugCmd("begin", { startAction, breakpoints });
}

// Resumes a yielded session until it stops; the number of slices it took.
function runSlices(res) {
  let slices = 0;
  while (res.status === "yielded") {
    res = debugCmd("resume_slice");
    slices++;
  }
  return { res, slices };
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
  endOutput();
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

  // Step out stops where the frame returns to, before the result is stored.
  res = debugCmd("step_out");
  assert.equal(res.status, "paused");
  assert.equal(res.location.file, "main.c");
  assert.equal(res.location.line, 3);

  res = debugCmd("step_over");
  assert.equal(res.status, "paused");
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

// 5. C3, Modula-2, Hare, Zig, Fortran, and Rust debugging through WASM (params, locals, and globals)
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

  const zigRes = debugStart({
    files: [{
      name: "main.zig",
      content: "var g_bias: i32 = 5;\nfn inc(x: i32) i32 {\n    const y: i32 = x + g_bias;\n    return y;\n}\npub fn main() u8 {\n    return @intCast(inc(37));\n}\n",
    }],
    startAction: "continue",
    breakpoints: [{ file: "main.zig", line: 4 }],
  });
  assert.equal(zigRes.status, "paused");
  assert.equal(zigRes.location.line, 4);
  // TODO(#2460): the frame shows the function's link name.
  assert.equal(findVar(zigRes.variables.params, "x").value, "37");
  assert.equal(findVar(zigRes.variables.params, "x").type_name, "i32");
  assert.equal(findVar(zigRes.variables.locals, "y").value, "42");
  assert.equal(findVar(zigRes.variables.globals, "g_bias").value, "5");
  assert.equal(findVar(zigRes.variables.globals, "g_bias").type_name, "i32");
  assert.equal(debugCmd("continue").exit_code, 42);
  const f90Res = debugStart({
    files: [{
      name: "main.f90",
      content: [
        "module m_dbg",
        "    implicit none",
        "    integer :: g_bias = 5",
        "contains",
        "    integer function inc(x) result(y)",
        "        integer, value :: x",
        "        y = x + g_bias",
        "        return",
        "    end function inc",
        "end module m_dbg",
        "program main",
        "    use m_dbg, only: inc",
        "    implicit none",
        "    print '(I0)', inc(37)",
        "end program main",
        "",
      ].join("\n"),
    }],
    startAction: "continue",
    breakpoints: [{ file: "main.f90", line: 8 }],
  });
  assert.equal(f90Res.status, "paused");
  assert.equal(f90Res.location.file, "main.f90");
  assert.equal(f90Res.location.line, 8);
  assert.equal(findVar(f90Res.variables.params, "x").value, "37");
  assert.equal(findVar(f90Res.variables.locals, "y").value, "42");
  assert.equal(findVar(f90Res.variables.globals, "g_bias").value, "5");
  assert.equal(debugCmd("continue").exit_code, 0);
  endOutput();
  assert.equal(out[1], "42\n");

  const rustRes = debugStart({
    files: [{
      name: "main.rs",
      content: "static BIAS: i32 = 5;\nfn inc(x: i32) -> i32 {\n    let y = x + BIAS;\n    y\n}\nfn main() {\n    std::process::exit(inc(37));\n}\n",
    }],
    startAction: "continue",
    breakpoints: [{ file: "main.rs", line: 4 }],
  });
  assert.equal(rustRes.status, "paused", JSON.stringify(rustRes));
  assert.equal(rustRes.location.file, "main.rs");
  assert.equal(rustRes.location.line, 4);
  assert.equal(findVar(rustRes.variables.params, "x").value, "37");
  assert.equal(findVar(rustRes.variables.locals, "y").value, "42");
  assert.equal(findVar(rustRes.variables.globals, "BIAS").value, "5");
  assert.equal(debugCmd("continue").exit_code, 42);
  // The active file names the program among several.
  const programs = [3, 4].map((n) => ({ name: `p${n}.rs`, content: `fn main() {\n    std::process::exit(${n});\n}\n` }));
  for (const [i, { name }] of programs.entries()) {
    assert.equal(debugStart({ files: programs, activeFile: name, startAction: "continue" }).exit_code, i + 3, name);
  }
  console.log("5. C3, Modula-2, Hare, Zig, Fortran, and Rust WASM debugging (params, locals, globals): ok");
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
  // A begin with no breakpoint list is malformed.
  assert.equal(callJson(wasm.wasm_debug_start, encodeDebugStart({ files: [{ name: "main.c", content: "int main(void) { return 0; }\n" }] })).status, "ready");
  // An option that no unit takes is reported to a session as to a run.
  const started = callJson(wasm.wasm_debug_start, encodeDebugStart({ flags: "--m2-no-checks", files: [{ name: "main.c", content: "int main(void) { return 0; }\n" }] }));
  assert.deepEqual(started.diagnostics.map((d) => d.text), ["`--m2-no-checks` has no effect here: it applies to Modula-2 sources"]);
  const truncated = encodeDebugCmd({ op: "begin", startAction: "pause", breakpoints: [] });
  assert.equal(callJson(wasm.wasm_debug_cmd, truncated.subarray(0, truncated.length - 4)).ok, false);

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
    resetOutput();
    const req = encodeRunRequest({
      mode: "asm",
      target: "linux-x64",
      flags: "--interp",
      source: '#include <stdio.h>\nint main(void){puts("RAN");return 0;}\n',
    });
    const { meta } = decodeRunReply(callExport(wasm, wasm.wasm_run, req));
    endOutput();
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

// 8. Continue yields at the slice bound; resume_slice runs on to the breakpoint
{
  const src = "int main(void) {\n    long s = 0;\n    for (long i = 0; i < 400000; i++)\n        s += i;\n    int done = 1;\n    return (int)(s & 0x7f) + done;\n}\n";
  const first = debugStart({
    files: [{ name: "main.c", content: src }],
    startAction: "continue",
    breakpoints: [{ file: "main.c", line: 5 }],
  });
  assert.equal(first.status, "yielded");
  assert.ok(first.steps > 0);
  const { res, slices } = runSlices(first);
  assert.ok(slices >= 1, "the loop runs past one slice");
  assert.equal(res.status, "paused");
  assert.equal(res.reason, "breakpoint");
  assert.equal(res.location.line, 5);
  assert.equal(findVar(res.variables.locals, "s").value, "79999800000");
  assert.ok(res.steps > first.steps);
  debugCmd("stop");
  console.log(`8. continue -> yielded -> resume_slice x${slices} -> breakpoint: ok`);
}

// 9. set_breakpoints during a yielded run takes effect in the next slice
{
  const src = "int main(void) {\n    volatile int k = 0;\n    while (1) {\n        k++;\n    }\n}\n";
  let res = debugStart({ files: [{ name: "main.c", content: src }], startAction: "continue" });
  assert.equal(res.status, "yielded");
  const bp = debugCmd("set_breakpoints", { breakpoints: [{ file: "main.c", line: 4 }] });
  assert.equal(bp.ok, true);
  assert.deepEqual(bp.breakpoints, [{ file: "main.c", requested_line: 4, resolved_line: 4, verified: true }]);
  res = debugCmd("resume_slice");
  assert.equal(res.status, "paused");
  assert.equal(res.reason, "breakpoint");
  assert.equal(res.location.line, 4);
  debugCmd("stop");
  console.log("9. set_breakpoints during a yielded run: ok");
}

// 10. A breakpoint on a line with no code moves to the next line with code;
// one past the end, or in a file outside the program, stays unverified.
{
  const src = "int main(void) {\n    int a = 1;\n\n    // note\n    int b = a + 1;\n    return b;\n}\n";
  const res = debugStart({
    files: [{ name: "main.c", content: src }],
    startAction: "continue",
    breakpoints: [{ file: "main.c", line: 3 }, { file: "main.c", line: 40 }, { file: "other.c", line: 1 }],
  });
  const byLine = new Map(res.breakpoints.map((b) => [`${b.file}:${b.requested_line}`, b]));
  assert.equal(byLine.get("main.c:3").verified, true);
  assert.equal(byLine.get("main.c:3").resolved_line, 5);
  assert.equal(byLine.get("main.c:40").verified, false);
  assert.equal(byLine.get("main.c:40").resolved_line, null);
  assert.equal(byLine.get("other.c:1").verified, false);
  assert.equal(res.status, "paused");
  assert.equal(res.location.line, 5);
  const html = renderBreakpointsHtml(
    new Map([["main.c", new Set([3, 40])]]),
    new Map(res.breakpoints.map((b) => [`${b.file}:${b.requested_line}`, b])),
    true
  ).html;
  assert.match(html, /main\.c:3<\/span><span class="dbg-bp-note"> &rarr; line 5</);
  assert.match(html, /class="dbg-bp-dot unverified"[^]*main\.c:40<\/span><span class="dbg-bp-note"> \(unverified\)/);
  assert.equal(debugCmd("continue").exit_code, 2);

  // The lines a breakpoint can verify on, per file, before the session begins.
  const ready = callJson(wasm.wasm_debug_start, encodeDebugStart({ target: "linux-x64", flags: "", files: [
    { name: "main.c", content: src },
    { name: "two.c", content: "int two(void) {\n    return 2;\n}\n" },
  ] }));
  assert.equal(ready.status, "ready");
  const { ok, lines } = debugCmd("breakable_lines");
  assert.equal(ok, true);
  assert.deepEqual(lines["main.c"], [2, 5, 6]);
  assert.deepEqual(lines["two.c"], [2]);
  debugCmd("stop");
  console.log("10. breakpoint resolved to a later line, unverified breakpoints, breakable lines: ok");
}

// 11. Step Over a line that calls a function stays in the caller
{
  const src = "int twice(int x) {\n    int r = x * 2;\n    return r;\n}\nint main(void) {\n    int a = twice(3);\n    int b = twice(a);\n    return b;\n}\n";
  let res = debugStart({ files: [{ name: "main.c", content: src }], startAction: "pause" });
  assert.equal(res.location.line, 6);
  res = debugCmd("step_over");
  assert.equal(res.status, "paused");
  assert.equal(res.location.line, 7);
  assert.equal(res.frames.length, 1);
  assert.equal(res.frames[0].function, "main");
  assert.equal(findVar(res.variables.locals, "a").value, "6");
  res = debugCmd("step_over");
  assert.equal(res.location.line, 8);
  assert.equal(findVar(res.variables.locals, "b").value, "12");
  assert.equal(debugCmd("continue").exit_code, 12);
  console.log("11. step_over across a call: ok");
}

// 12. A breakpoint inside a loop stops on every iteration
{
  const src = "int main(void) {\n    int total = 0;\n    for (int i = 0; i < 3; i++) {\n        total += i;\n    }\n    return total;\n}\n";
  let res = debugStart({
    files: [{ name: "main.c", content: src }],
    startAction: "continue",
    breakpoints: [{ file: "main.c", line: 4 }],
  });
  for (let i = 0; i < 3; i++) {
    assert.equal(res.status, "paused");
    assert.equal(res.location.line, 4);
    assert.equal(findVar(res.variables.locals, "i").value, String(i));
    res = debugCmd("continue");
  }
  assert.equal(res.status, "exited");
  assert.equal(res.exit_code, 3);
  console.log("12. breakpoint inside a loop: ok");
}

// 13. Pause on a paused session reports the same stop; commands after stop,
// before begin, and a second begin are refused.
{
  const src = "int main(void) {\n    int x = 5;\n    return x;\n}\n";
  let res = debugStart({ files: [{ name: "main.c", content: src }], startAction: "pause" });
  assert.equal(res.location.line, 2);
  res = debugCmd("pause");
  assert.equal(res.status, "paused");
  assert.equal(res.reason, "pause");
  assert.equal(res.location.line, 2);
  const again = debugCmd("begin", { startAction: "continue", breakpoints: [] });
  assert.equal(again.ok, false);
  assert.match(again.error, /already begun/);
  assert.equal(debugCmd("step_over").location.line, 3);
  assert.equal(debugCmd("stop").status, "stopped");
  const after = debugCmd("step_over");
  assert.equal(after.ok, false);
  assert.match(after.error, /no active debug session/);
  assert.equal(debugCmd("frame_vars", { frameIndex: 0 }).ok, false);

  assert.equal(callJson(wasm.wasm_debug_start, encodeDebugStart({ files: [{ name: "main.c", content: src }] })).status, "ready");
  const early = debugCmd("continue");
  assert.equal(early.ok, false);
  assert.match(early.error, /not begun/);
  console.log("13. pause when paused, commands after stop, begin protocol: ok");
}

// 14. Character strings: quotes, backslashes and control characters are
// escaped in the value, and the JSON reply carries them intact.
{
  const src = 'int main(void) {\n    char u[] = "a\\"b\\\\c\\n\\t";\n    const char *p = "q\\"\\\\\\x01";\n    return u[0] + p[0];\n}\n';
  const res = debugStart({
    files: [{ name: "main.c", content: src }],
    startAction: "continue",
    breakpoints: [{ file: "main.c", line: 4 }],
  });
  assert.equal(res.status, "paused");
  const u = findVar(res.variables.locals, "u");
  assert.equal(u.value, '"a\\"b\\\\c\\n\\t"');
  assert.equal(findVar(u.children, "[1]").value, `34 ('"')`);
  assert.equal(findVar(u.children, "[3]").value, "92 ('\\\\')");
  assert.match(findVar(res.variables.locals, "p").value, /^0x[0-9a-f]+ "q\\"\\\\\\x01"$/);
  const html = renderVariablesHtml(res.variables, {
    frameId: 1,
    prevValues: new Map(),
    openPaths: new Set(),
    expandedNodes: new Map(),
    loadingPaths: new Set(),
    scopeOpen: {},
  });
  assert.ok(html.includes("&quot;a\\&quot;b\\\\c\\n\\t&quot;"), "the value is escaped for HTML");
  debugCmd("stop");
  console.log("14. string escaping in values: ok");
}

// 15. Rendered panels: disclosure buttons have a name, a state and a focus
// key; the selected frame is marked current.
{
  const vars = {
    params: [],
    locals: [{ name: "p", type_name: "int *", value: "0x10", children: [{ name: "*p", value: "3", children: [] }] }],
    globals: [],
  };
  const opts = { frameId: 1, openPaths: new Set(), expandedNodes: new Map(), loadingPaths: new Set(), scopeOpen: {} };
  let html = renderVariablesHtml(vars, { ...opts, prevValues: new Map([["1:locals:p", "0x08"]]) });
  assert.match(html, /<button[^>]*data-focus-key="var:locals:p"[^>]*aria-label="p" aria-expanded="false"/);
  assert.match(html, /<span class="sr-only"> \(changed\)<\/span>/);
  html = renderVariablesHtml(vars, { ...opts, openPaths: new Set(["locals:p"]), prevValues: new Map() });
  assert.match(html, /aria-expanded="true"/);
  assert.ok(!html.includes("(changed)"));
  const stack = renderStackHtml([{ index: 0, function: "f", file: "a.c", line: 2, is_user: true }, { index: 1, function: "main", file: "a.c", line: 9, is_user: true }], 1);
  assert.match(stack, /data-frame-idx="1" data-focus-key="frame:1" aria-current="true"/);
  assert.ok(!/data-frame-idx="0"[^>]*aria-current/.test(stack));
  const bps = renderBreakpointsHtml(new Map([["a.c", new Set([2])]]), new Map(), false).html;
  assert.match(bps, /aria-label="Remove breakpoint a\.c:2"/);
  console.log("15. panel markup: names, states, focus keys: ok");
}

// 16. Output split inside a UTF-8 sequence decodes whole
{
  const src = '#include <unistd.h>\nint main(void) {\n    write(1, "\\xc3", 1);\n    write(1, "\\xa9\\n", 2);\n    return 0;\n}\n';
  const res = debugStart({ files: [{ name: "main.c", content: src }], startAction: "continue" });
  assert.equal(res.status, "exited");
  endOutput();
  assert.equal(out[1], "\u00e9\n");
  console.log("16. stdout split inside a UTF-8 sequence: ok");
}

class WorkerHost {
  constructor() {
    this.queue = [];
    this.wake = null;
    this.thread = startSiteWorker();
    this.thread.on("message", (msg) => this.push(msg));
    this.thread.on("error", (err) => this.push({ type: "thread_error", err }));
  }

  push(msg) {
    this.queue.push(msg);
    if (this.wake) this.wake();
  }

  post(msg) {
    this.thread.postMessage(msg);
  }

  // Removes and returns the first queued message `pred` accepts, waiting up
  // to `ms` for one; the messages before it stay queued.
  async take(pred, what, ms = 30000) {
    const deadline = Date.now() + ms;
    for (;;) {
      const err = this.queue.find((m) => m.type === "thread_error");
      if (err) throw err.err;
      const at = this.queue.findIndex(pred);
      if (at >= 0) return this.queue.splice(at, 1)[0];
      const left = deadline - Date.now();
      if (left <= 0) throw new Error(`timed out waiting for ${what}; queued: ${JSON.stringify(this.queue.map((m) => [m.type, m.sessionId, m.data?.status]))}`);
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, left);
        this.wake = () => {
          clearTimeout(timer);
          resolve();
        };
      });
      this.wake = null;
    }
  }

  event(sessionId, status) {
    return this.take(
      (m) => m.type === "debug_event" && m.sessionId === sessionId && (!status || m.data.status === status),
      `debug_event ${sessionId} ${status || ""}`
    );
  }

  reply(sessionId, op) {
    return this.take((m) => m.type === "debug_reply" && m.sessionId === sessionId && m.op === op, `${op} reply`);
  }

  // The worker handles messages in order, so once the stop it answers for
  // any session is answered, every message posted before it was handled.
  async drained(probeSid) {
    this.post({ type: "debug_cmd", sessionId: probeSid, op: "stop" });
    await this.event(probeSid, "stopped");
  }

  // Asserts that no message for `sessionId` other than stream output is queued.
  assertNone(sessionId, why) {
    const extra = this.queue.filter((m) => m.sessionId === sessionId && m.type !== "debug_stream");
    assert.deepEqual(extra.map((m) => [m.type, m.data?.status]), [], why);
  }

  streamText(type, key, value) {
    let text = "";
    for (let at = this.queue.findIndex((m) => m.type === type && m[key] === value); at >= 0; at = this.queue.findIndex((m) => m.type === type && m[key] === value)) {
      text += this.queue.splice(at, 1)[0].text;
    }
    return text;
  }

  async close() {
    await this.thread.terminate();
  }
}

async function checkWorker() {
  const host = new WorkerHost();
  await host.take((m) => m.type === "loaded", "worker module");
  host.post({ type: "init", module: wasmModule });
  const ready = await host.take((m) => m.type === "ready", "ready");
  assert.match(ready.version, /badc/);

  // A run request goes through the worker's encoder; output split inside a
  // UTF-8 sequence arrives whole.
  const runSrc = '#include <unistd.h>\nint main(void) {\n    write(1, "\\xc3", 1);\n    write(1, "\\xa9\\n", 2);\n    return 0;\n}\n';
  host.post({ type: "run", id: 7, mode: "run", flags: "", files: [{ name: "main.c", content: runSrc }], activeFile: "main.c" });
  const result = await host.take((m) => m.type === "result" && m.id === 7, "run result");
  assert.equal(result.meta.ok, true, JSON.stringify(result.meta));
  assert.equal(host.streamText("stream", "id", 7), "\u00e9\n");

  // Compile, begin with a breakpoint past the first slice, then the worker's
  // slice loop runs on to it.
  const loopSrc = "int main(void) {\n    long s = 0;\n    for (long i = 0; i < 400000; i++)\n        s += i;\n    int done = 1;\n    return (int)(s & 0x7f) + done;\n}\n";
  const files = [{ name: "main.c", content: loopSrc }];
  host.post({ type: "debug_start", sessionId: 1, target: "linux-x64", flags: "", files });
  assert.equal((await host.event(1)).data.status, "ready");
  host.post({ type: "debug_cmd", sessionId: 1, op: "begin", startAction: "continue", breakpoints: [{ file: "main.c", line: 5 }] });
  const first = await host.event(1);
  assert.equal(first.data.status, "yielded");
  assert.deepEqual(first.data.breakpoints.map((b) => b.verified), [true]);
  const hit = await host.event(1, "paused");
  assert.equal(hit.data.reason, "breakpoint");
  assert.equal(hit.data.location.line, 5);
  assert.ok(hit.data.steps > first.data.steps);
  while (host.queue.some((m) => m.type === "debug_event" && m.data.status === "yielded")) await host.event(1, "yielded");

  // A pause with no slice scheduled is dropped; the session stays paused.
  host.post({ type: "debug_cmd", sessionId: 1, op: "pause" });
  host.post({ type: "debug_cmd", sessionId: 1, op: "breakable_lines", meta: { seq: 2 } });
  assert.ok((await host.reply(1, "breakable_lines")).data.lines["main.c"].includes(5));
  host.post({ type: "debug_cmd", sessionId: 1, op: "frame_vars", frameIndex: 0, meta: { seq: 3 } });
  const vars = await host.reply(1, "frame_vars");
  assert.deepEqual(vars.meta, { seq: 3 });
  assert.equal(findVar(vars.data.variables.locals, "s").value, "79999800000");
  host.assertNone(1, "a pause on a paused session is not answered");

  // A command for another session is dropped; a stop for one is answered.
  host.post({ type: "debug_cmd", sessionId: 99, op: "step_over" });
  await host.drained(99);
  host.assertNone(99, "a stale step_over is not answered");
  host.assertNone(1, "a stale command does not touch the active session");

  // After stop, the session's commands are dropped.
  host.post({ type: "debug_cmd", sessionId: 1, op: "stop" });
  assert.equal((await host.event(1)).data.status, "stopped");
  host.post({ type: "debug_cmd", sessionId: 1, op: "step_over" });
  await host.drained(98);
  host.assertNone(1, "a command after stop is not answered");

  // Breakpoints set while the program yields apply in the next slice, and a
  // pause while it yields stops it.
  const spinSrc = "int main(void) {\n    volatile int k = 0;\n    while (1) {\n        k++;\n    }\n}\n";
  host.post({ type: "debug_start", sessionId: 2, flags: "", files: [{ name: "main.c", content: spinSrc }] });
  assert.equal((await host.event(2)).data.status, "ready");
  host.post({ type: "debug_cmd", sessionId: 2, op: "begin", startAction: "continue", breakpoints: [] });
  assert.equal((await host.event(2)).data.status, "yielded");
  host.post({ type: "debug_cmd", sessionId: 2, op: "set_breakpoints", breakpoints: [{ file: "main.c", line: 4 }] });
  const set = await host.reply(2, "set_breakpoints");
  assert.equal(set.data.breakpoints[0].verified, true);
  const stopped = await host.event(2, "paused");
  assert.equal(stopped.data.reason, "breakpoint");
  assert.equal(stopped.data.location.line, 4);
  host.post({ type: "debug_cmd", sessionId: 2, op: "set_breakpoints", breakpoints: [] });
  await host.reply(2, "set_breakpoints");
  host.post({ type: "debug_cmd", sessionId: 2, op: "continue" });
  assert.equal((await host.event(2)).data.status, "yielded");
  host.post({ type: "debug_cmd", sessionId: 2, op: "pause" });
  const paused = await host.event(2, "paused");
  assert.equal(paused.data.reason, "pause");
  host.post({ type: "debug_cmd", sessionId: 2, op: "stop" });
  await host.event(2, "stopped");

  // A session's output is its own stream, flushed when it ends.
  const outSrc = '#include <stdio.h>\nint main(void) {\n    printf("dbg\\n");\n    return 3;\n}\n';
  host.post({ type: "debug_start", sessionId: 3, flags: "", files: [{ name: "main.c", content: outSrc }] });
  await host.event(3, "ready");
  host.post({ type: "debug_cmd", sessionId: 3, op: "begin", startAction: "continue", breakpoints: [] });
  assert.equal((await host.event(3)).data.exit_code, 3);
  assert.equal(host.streamText("debug_stream", "sessionId", 3), "dbg\n");

  // A compile error ends the session at start.
  host.post({ type: "debug_start", sessionId: 4, flags: "", files: [{ name: "main.c", content: "int main(void) { return x; }\n" }] });
  const failed = await host.event(4);
  assert.equal(failed.data.ok, false);
  assert.ok(failed.data.diagnostics.length > 0);
  host.post({ type: "debug_cmd", sessionId: 4, op: "begin", startAction: "pause", breakpoints: [] });
  await host.drained(97);
  host.assertNone(4, "a failed session takes no commands");

  console.log("17. worker: run streams, slice loop, set_breakpoints, breakable_lines and pause while yielding, session filtering: ok");
  try {
    await checkWasmWorker(host);
  } finally {
    await host.close();
  }
}

// The linked program suspends inside a Wasm import. It keeps its own
// stack, memory, file descriptors and graphics waits until it returns.
async function checkWasmWorker(host) {
  let sessionId = 5;
  const cmd = (op, extra = {}) => host.post({ type: "debug_cmd", sessionId, op, ...extra });
  const next = async (status) => {
    const { data } = await host.event(sessionId);
    assert.equal(data.status, status, JSON.stringify(data));
    return data;
  };
  const start = (files, extra = {}) =>
    host.post({ type: "debug_start", sessionId, engine: "wasm", files, ...extra });

  const main = `#include <stdio.h>
int inner(int);
int outer(int n) {
  volatile int x = n + 10;
  int answer = inner(x);
  return answer;
}
int main(void) {
  int value = outer(28);
  printf("%d\\n", value);
  return 0;
}
`;
  const inner = `int inner(int arg) {
  volatile int n = arg + 4;

  return n;
}
`;
  start([{ name: "main.c", content: main }, { name: "inner.c", content: inner }], { flags: "-O" });
  if (!canRunWasm) {
    assert.match((await host.event(sessionId)).data.error, /WebAssembly.Suspending/);
    return;
  }
  assert.equal((await next("ready")).engine, "wasm");
  cmd("breakable_lines");
  const lines = (await host.reply(sessionId, "breakable_lines")).data.lines;
  assert.ok(lines["main.c"].includes(9) && lines["inner.c"].includes(4));
  cmd("begin", { startAction: "pause" });
  const entry = await next("paused");
  assert.equal(entry.reason, "entry");
  assert.equal(entry.location.line, 9);
  cmd("step_into");
  assert.equal((await next("paused")).frames[0].function, "outer");
  cmd("step_over");
  assert.equal((await next("paused")).location.line, 5);
  cmd("set_breakpoints", { breakpoints: [{ file: "inner.c", line: 3 }, { file: "missing.c", line: 4 }] });
  assert.deepEqual((await host.reply(sessionId, "set_breakpoints")).data.breakpoints.map((b) => b.resolved_line), [4, null]);
  cmd("continue");
  const hit = await next("paused");
  assert.equal(hit.reason, "breakpoint");
  assert.deepEqual(hit.location, { file: "inner.c", line: 4 });
  assert.deepEqual(hit.frames.map((f) => f.function), ["inner", "outer", "main"]);
  const n = findVar(hit.variables.locals, "n");
  assert.equal(n.value, "42");
  assert.ok(n.addr > 0);
  assert.deepEqual(evaluateDebugCondition("n == 42", hit), { ok: true, matched: true });
  const arg = findVar(hit.variables.params, "arg");
  if (arg.addr == null) assert.equal(arg.value, "<unavailable>");
  else assert.equal(arg.value, "38");
  cmd("frame_vars", { frameIndex: 1 });
  const caller = (await host.reply(sessionId, "frame_vars")).data;
  assert.equal(findVar(caller.variables.locals, "x").value, "38");
  cmd("set_breakpoints", { breakpoints: [] });
  assert.deepEqual((await host.reply(sessionId, "set_breakpoints")).data.breakpoints, []);
  cmd("step_out");
  assert.deepEqual((await next("paused")).location, { file: "main.c", line: 6 });
  cmd("continue");
  assert.equal((await next("exited")).exit_code, 0);
  assert.equal(host.streamText("debug_stream", "sessionId", sessionId), "42\n");

  sessionId++;
  const gfx = `#include <stdio.h>
#include <playground.h>
int main(void) {
  FILE *input = fopen("/data/test.bin", "rb");
  if (!input) return 1;
  volatile int color = fgetc(input);
  pg_init(8, 8, "dbg");
  if (pg_frame()) {
    pg_clear(color);
    pg_present();
  }
  return color;
}
`;
  const dataFiles = [{ path: "/data/test.bin", bytes: new Uint8Array([42]) }];
  start([{ name: "main.c", content: gfx }], { dataFiles });
  await next("ready");
  cmd("begin", { startAction: "continue" });
  await next("host_suspended");
  await host.take((m) => m.type === "debug_gfx_frame" && m.sessionId === sessionId, "first debug frame");
  cmd("resume_frame", { pauseAfter: true });
  const pause = await next("paused");
  assert.equal(pause.reason, "pause");
  assert.equal(findVar(pause.variables.locals, "color").value, "42");
  cmd("continue");
  await next("host_suspended");
  cmd("resume_frame");
  assert.equal((await next("exited")).exit_code, 42);

  sessionId++;
  start([{ name: "main.c", content: "int main(void) { return 0; }" }]);
  await next("ready");
  cmd("begin", { startAction: "pause" });
  await next("paused");
  cmd("stop");
  await next("stopped");
  cmd("continue");
  await host.drained(96);
  host.assertNone(sessionId, "a stopped WebAssembly session cannot resume");

  // A flag that requires the interpreter must not silently run user code.
  sessionId++;
  start([{ name: "main.c", content: main }], { flags: "--track-pointers" });
  const unsupported = (await host.event(sessionId)).data;
  assert.equal(unsupported.ok, false);
  assert.match(unsupported.error, /--track-pointers/);
  console.log("18. WebAssembly debugger: source steps, call stack, locals, data, graphics waits and stop: ok");
}

await checkWorker();

console.log("all playground debugger checks passed");
