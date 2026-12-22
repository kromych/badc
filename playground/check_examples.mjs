// Run every example the playground offers, in every language it comes in,
// through the built module: a run example's output in each language must be
// the C version's, unless its languages print their own (`sameOutput`), with
// the part that differs between runs (`varies`, a regular expression) masked,
// and one that shows an error must stop with it (`expectError`); an assembly
// version is built for each target of the example's OS.
//   node playground/check_examples.mjs [example-id...]
// Needs site/badc_playground.wasm and site/examples.js (build.py).
import { readFile } from "node:fs/promises";
import { callExport, decodeRunReply, encodeInputSnapshot, encodeRunRequest } from "./site/protocol.js";
import { ProgramHost } from "./site/program.js";
import { EXAMPLES, TARGET_META, exampleLanguages, exampleVariant, isKindCompatible } from "./site/starters.js";

const SITE = new URL("./site/", import.meta.url);
const TARGETS = Object.keys(TARGET_META);

let wasm;
const out = { 1: "", 2: "" };
let gfxFrames = 0;
// One streaming decoder per stream, as site/worker.js decodes: a write may end
// inside a multibyte sequence.
let decoders = null;
const { instance } = await WebAssembly.instantiate(await readFile(new URL("badc_playground.wasm", SITE)), {
  env: {
    ...new ProgramHost().moduleImports(),
    host_now_ms: () => performance.now(),
    host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
    host_write: (fd, ptr, len) => {
      const key = fd === 2 ? 2 : 1;
      out[key] += decoders[key].decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice(), { stream: true });
    },
    host_gfx_submit: (_ptr, len) => {
      if (len >= 16) gfxFrames++;
    },
  },
});
wasm = instance.exports;

function run(mode, target, flags, binaryKind, files, numGfxFrames = 0) {
  out[1] = out[2] = "";
  gfxFrames = 0;
  decoders = { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") };
  const req = encodeRunRequest({ mode, target, flags, binaryKind, files, activeFile: files[0].name });
  if (mode === "run" && numGfxFrames > 0) {
    let { meta } = decodeRunReply(callExport(wasm, wasm.wasm_run_start, req));
    for (let f = 0; f < numGfxFrames && meta.suspended; f++) {
      const stop = f + 1 === numGfxFrames;
      const snap = encodeInputSnapshot({ stop, dt: 1 / 60, time: (f + 1) / 60 });
      meta = decodeRunReply(callExport(wasm, wasm.wasm_run_resume, snap)).meta;
    }
    if (meta.suspended) {
      callExport(wasm, wasm.wasm_run_stop, new Uint8Array(0));
    }
    out[1] += decoders[1].decode();
    out[2] += decoders[2].decode();
    return { meta, stdout: out[1], gfxFrames };
  }
  const { meta } = decodeRunReply(callExport(wasm, wasm.wasm_run, req));
  out[1] += decoders[1].decode();
  out[2] += decoders[2].decode();
  return { meta, stdout: out[1], gfxFrames };
}

const only = process.argv.slice(2);
let failed = 0;
for (const ex of EXAMPLES) {
  if (only.length && !only.includes(ex.id)) continue;
  const target = ex.target || "linux-x64";
  let expect = null;
  for (const lang of exampleLanguages(ex)) {
    const v = exampleVariant(ex, lang, target);
    // An assembly version is built for every target its binary kind fits,
    // of the example's OS when it names a target; the others for the
    // example's own.
    const os = ex.target && TARGET_META[ex.target].family;
    const fits = (t) => isKindCompatible(v.binaryKind, t) && (!os || TARGET_META[t].family === os);
    const targets = lang === "asm" ? TARGETS.filter(fits) : [target];
    for (const t of targets) {
      const r = run(v.mode, t, v.flags, v.binaryKind, exampleVariant(ex, lang, t).files, ex.gfxFrames || 0);
      const gfxOk = !ex.gfxFrames || r.gfxFrames >= ex.gfxFrames;
      const ok = ex.expectError
        ? (r.meta.error || "").includes(ex.expectError)
        : r.meta.ok && (v.mode !== "run" || r.meta.exit_code === 0) && gfxOk;
      const stdout = ex.varies ? r.stdout.replace(new RegExp(ex.varies, "g"), "<varies>") : r.stdout;
      const same = v.mode !== "run" || ex.sameOutput === false || expect === null ||
        stdout === expect;
      if (v.mode === "run" && lang === "c") expect = stdout;
      if (!ok || !same) failed++;
      const what = !ok ? `FAILED: ${(r.meta.error || "").slice(0, 200)}` : same ? "ok" : "OUTPUT DIFFERS from C";
      console.log(`${ex.id} ${lang} ${v.mode} ${t}: ${what}`);
      if (!ok) {
        for (const d of r.meta.diagnostics || []) console.log(`    ${d.rendered}`);
      }
    }
  }
}
// A multibyte character written one byte per write decodes whole.
{
  const src = '#include <stdio.h>\n#include <unistd.h>\nint main(void) { const char *s = "\\xc2\\xa1Hola, \\xe4\\xb8\\x96\\xe7\\x95\\x8c\\n";\n  for (; *s; s++) write(1, s, 1);\n  return 0; }\n';
  const r = run("run", "linux-x64", "-O", "exe", [{ name: "main.c", content: src }]);
  const ok = r.meta.ok && r.stdout === "\u00a1Hola, \u4e16\u754c\n";
  if (!ok) failed++;
  console.log(`utf-8 across writes: ${ok ? "ok" : `FAILED: ${JSON.stringify(r.stdout)}`}`);
}
// A Hare module that draws a warning and fails a check reports both.
{
  const src = "fn f(p: nullable *int) int = {\n\tmatch (p) {\n\tcase null => return 0;\n\t};\n\treturn 1;\n};\n" +
    'export fn main() void = { let x: int = "s"; };\n';
  const r = run("run", "linux-x64", "-O", "exe", [{ name: "main.ha", content: src }]);
  const d = (r.meta.diagnostics || []).map((x) => `${x.severity} ${x.name} ${x.line}`);
  const ok = !r.meta.ok && d[0] === "warning match-not-exhaustive 2" && d.some((x) => x.startsWith("error ") && x.endsWith(" 7"));
  if (!ok) failed++;
  console.log(`hare warning before an error: ${ok ? "ok" : `FAILED: ${JSON.stringify(d)}`}`);
}
console.log(failed ? `${failed} failed` : "every example ran");
process.exit(failed ? 1 : 0);
