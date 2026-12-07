// Run every example the playground offers, in every language it comes in,
// through the built module: a run example's output in each language must be
// the C version's, unless its languages print their own (`sameOutput`), with
// the part that differs between runs (`varies`, a regular expression) masked,
// and one that shows an error must stop with it (`expectError`); an assembly
// version is built for each target.
//   node playground/check_examples.mjs [example-id...]
// Needs site/badc_playground.wasm and site/examples.js (build.py).
import { readFile } from "node:fs/promises";
import { EXAMPLES, TARGET_META, exampleLanguages, exampleVariant, isKindCompatible } from "./site/starters.js";

const SITE = new URL("./site/", import.meta.url);
const TARGETS = Object.keys(TARGET_META);
const enc = new TextEncoder();
const dec = new TextDecoder();

// The request site/worker.js sends: five strings, then the project's files.
function request(mode, target, flags, binaryKind, files) {
  const head = [mode, target, flags, "", binaryKind].map((s) => enc.encode(s));
  const body = files.map((f) => [enc.encode(f.name), enc.encode(f.content)]);
  const active = enc.encode(files[0].name);
  const size = [...head, active].reduce((n, p) => n + 4 + p.length, 4) +
    body.reduce((n, [a, b]) => n + 8 + a.length + b.length, 0);
  const buf = new Uint8Array(size);
  const view = new DataView(buf.buffer);
  let at = 0;
  const put = (p) => {
    view.setUint32(at, p.length, true);
    buf.set(p, at + 4);
    at += 4 + p.length;
  };
  [...head, active].forEach(put);
  view.setUint32(at, body.length, true);
  at += 4;
  body.forEach(([a, b]) => (put(a), put(b)));
  return buf;
}

let wasm;
const out = { 1: "", 2: "" };
// One streaming decoder per stream, as site/worker.js decodes: a write may end
// inside a multibyte sequence.
let decoders = null;
const { instance } = await WebAssembly.instantiate(await readFile(new URL("badc_playground.wasm", SITE)), {
  env: {
    host_now_ms: () => performance.now(),
    host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
    host_write: (fd, ptr, len) => {
      const key = fd === 2 ? 2 : 1;
      out[key] += decoders[key].decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice(), { stream: true });
    },
  },
});
wasm = instance.exports;

function run(mode, target, flags, binaryKind, files) {
  out[1] = out[2] = "";
  decoders = { 1: new TextDecoder("utf-8"), 2: new TextDecoder("utf-8") };
  const req = request(mode, target, flags, binaryKind, files);
  const p = wasm.wasm_alloc(req.length);
  new Uint8Array(wasm.memory.buffer, p, req.length).set(req);
  const packed = wasm.wasm_run(p, req.length);
  wasm.wasm_dealloc(p, req.length);
  const rp = Number(packed & 0xffffffffn);
  const rl = Number(packed >> 32n);
  const ml = new DataView(wasm.memory.buffer, rp, rl).getUint32(0, true);
  out[1] += decoders[1].decode();
  out[2] += decoders[2].decode();
  const meta = JSON.parse(dec.decode(new Uint8Array(wasm.memory.buffer, rp + 4, ml).slice()));
  wasm.wasm_dealloc(rp, rl);
  return { meta, stdout: out[1] };
}

const only = process.argv.slice(2);
let failed = 0;
for (const ex of EXAMPLES) {
  if (only.length && !only.includes(ex.id)) continue;
  const target = ex.target || "linux-x64";
  let expect = null;
  for (const lang of exampleLanguages(ex)) {
    const v = exampleVariant(ex, lang, target);
    // An assembly version is built for every target its binary kind fits;
    // the others for the example's own.
    const targets = lang === "asm" ? TARGETS.filter((t) => isKindCompatible(v.binaryKind, t)) : [target];
    for (const t of targets) {
      const r = run(v.mode, t, ex.flags, v.binaryKind, exampleVariant(ex, lang, t).files);
      const ok = ex.expectError
        ? (r.meta.error || "").includes(ex.expectError)
        : r.meta.ok && (v.mode !== "run" || r.meta.exit_code === 0);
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
