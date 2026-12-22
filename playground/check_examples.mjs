// Run every example the playground offers, in every language it comes in,
// through the built module: a run example's output in each language must be
// the C version's, unless its languages print their own (`sameOutput`), with
// the part that differs between runs (`varies`, a regular expression) masked,
// and one that shows an error must stop with it (`expectError`); an assembly
// version is built for each target of the example's OS. A run example runs
// under both engines, which must print the same and send the same frames; one
// that reads data runs as WebAssembly, with the data of site/.
//   node playground/check_examples.mjs [example-id...]
// Needs site/badc_playground.wasm and site/examples.js (build.py), and
// WebAssembly.Suspending (node 26).
import { readFile } from "node:fs/promises";
import { gunzipSync } from "node:zlib";
import { Playground, assertSameRun } from "./engines.mjs";
import { langForFilename } from "./site/highlight.js";
import { EXAMPLES, TARGET_META, exampleLanguages, isKindCompatible, loadExampleVariant } from "./site/starters.js";

const TARGETS = Object.keys(TARGET_META);
// What an example prints of its target: the interpreter runs it for the
// platform, the Wasm engine for WASI.
const NAMES_TARGET = { "hello-fib": ["Hello from C3 on Linux!", "Hello from Zig on Linux!"] };

const pg = await Playground.load();

function run(mode, target, flags, binaryKind, files, gfxFrames = 0) {
  const request = { target, flags, binaryKind, files };
  if (mode !== "run") return pg.result(pg.request(mode, request).meta);
  return pg.runInterp(request, frameInput(gfxFrames));
}

const frameInput = (count) => (n) => ({ stop: n + 1 >= count, dt: 1 / 60, time: (n + 1) / 60 });

// The Wasm engine's run of what `interp` was, compared with it; an example
// for a flag only the interpreter implements has no such run.
async function checkWasmRun(ex, name, request, interp) {
  if (request.flags.includes("--track-pointers")) return;
  const wasm = await pg.runWasm(request, frameInput(ex.gfxFrames || 0));
  assertSameRun(name, interp, wasm, (text) => {
    for (const line of NAMES_TARGET[ex.id] || []) text = text.replace(line, line.replace(" on Linux", ""));
    return ex.varies ? text.replace(new RegExp(ex.varies, "g"), "<varies>") : text;
  });
}

// The data files of an example, where the site has them.
async function readData(entries) {
  return Promise.all(entries.map(async ({ path, url, size }) => {
    let bytes = await readFile(new URL(`./site/${url}`, import.meta.url));
    if (bytes[0] === 0x1f && bytes[1] === 0x8b) bytes = gunzipSync(bytes);
    if (bytes.length !== size) throw new Error(`${url} has ${bytes.length} bytes, not ${size}`);
    return { path, bytes: new Uint8Array(bytes) };
  }));
}

// A program that reads data runs under the Wasm engine alone.
async function checkDataRun(ex, lang, target) {
  const v = await loadExampleVariant(ex, lang, target);
  const data = await readData(ex.data);
  const r = await pg.runWasm({ files: v.files, target, flags: v.flags, data }, frameInput(ex.gfxFrames || 0));
  if (!r.meta.ok || r.meta.exit_code !== 0) throw new Error(r.meta.error || `exit ${r.meta.exit_code}: ${r.stderr.slice(0, 200)}`);
  if (r.frames.length < (ex.gfxFrames || 0)) throw new Error(`${r.frames.length} frames`);
}

const only = process.argv.slice(2);
let failed = 0;
for (const ex of EXAMPLES) {
  if (only.length && !only.includes(ex.id)) continue;
  const target = ex.target || "linux-x64";
  // The page opens a version at its first file, which sets the language.
  for (const lang of exampleLanguages(ex)) {
    const [first] = (await loadExampleVariant(ex, lang, target)).files;
    if (langForFilename(first.name) === lang) continue;
    failed++;
    console.log(`${ex.id} ${lang}: FAILED: opens at ${first.name}`);
  }
  let expect = null;
  for (const lang of ex.data ? exampleLanguages(ex) : []) {
    const result = await checkDataRun(ex, lang, target).then(() => "ok", (err) => {
      failed++;
      return `FAILED: ${err.message}`;
    });
    console.log(`${ex.id} ${lang} with its data: ${result}`);
  }
  if (ex.data) continue;
  for (const lang of exampleLanguages(ex)) {
    const v = await loadExampleVariant(ex, lang, target);
    // An assembly version is built for every target its binary kind fits,
    // of the example's OS when it names a target; the others for the
    // example's own.
    const os = ex.target && TARGET_META[ex.target].family;
    const fits = (t) => isKindCompatible(v.binaryKind, t) && (!os || TARGET_META[t].family === os);
    const targets = lang === "asm" ? TARGETS.filter(fits) : [target];
    for (const t of targets) {
      const { files } = await loadExampleVariant(ex, lang, t);
      const r = run(v.mode, t, v.flags, v.binaryKind, files, ex.gfxFrames);
      const gfxOk = !ex.gfxFrames || r.frames.length >= ex.gfxFrames;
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
      } else if (v.mode === "run") {
        const request = { target: t, flags: v.flags, binaryKind: v.binaryKind, files };
        await checkWasmRun(ex, `${ex.id} ${lang}`, request, r).catch((err) => {
          failed++;
          console.log(`${ex.id} ${lang} under the Wasm engine: FAILED: ${err.message}`);
        });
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
