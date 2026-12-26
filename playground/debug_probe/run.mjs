// Offline experiment. The page and its interpreter debugger never load this file.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setImmediate } from "node:timers/promises";
import { Playground, assertSameRun } from "../engines.mjs";
import { encodeInputSnapshot } from "../site/protocol.js";
import { instrument } from "./instrument.mjs";
import { locations } from "./locations.mjs";

// Compile with the CLI so the normal playground needs no DWARF reader.
// Keep the same JS import in both builds, without shifting function indices.
async function build() {
  const root = resolve(import.meta.dirname, "../..");
  const compiler = process.env.BADC || join(root, "target/release", process.platform === "win32" ? "badc.exe" : "badc");
  const dir = await mkdtemp(join(tmpdir(), "badc-debug-probe-"));
  try {
    const header = await readFile(join(root, "tools/libplayground/include/playground.h"), "utf8");
    await writeFile(join(dir, "playground.h"), header.replace(/^extern /gm, '__attribute__((import_module("playground"))) extern '));
    const shim = join(dir, "probe.c");
    await writeFile(shim, `
      __attribute__((import_module("playground"), import_name("__debug_stop")))
      extern void __debug_stop(unsigned site, unsigned fp);
      void __keep_debug_stop(void) { __debug_stop(0, 0); }
    `);
    const src = join(root, "playground/examples/gfx-wave-pde/c/main.c");
    const output = join(dir, "wave.wasm");
    execFileSync(compiler, ["-q", "--target=wasm32-wasi", "-O0", "-g", "-I" + dir, src, shim,
      "--export=__keep_debug_stop", "-o", output]);
    const dump = execFileSync(process.env.LLVM_DWARFDUMP || "llvm-dwarfdump",
      ["--debug-info", "--debug-line", output], { encoding: "utf8" });
    return { binary: await readFile(output), sites: locations(dump) };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

const { binary, sites } = await build();
const breakpoint = sites.findIndex((s) => s.fn === "drop_ripple" && s.line === 22);
assert.notEqual(breakpoint, -1, "no line record for drop_ripple:22");
const plain = instrument(binary, []);
const idle = instrument(binary, sites);
const armed = instrument(binary, sites, breakpoint + 1);
const pg = await Playground.load();
const graphics = pg.program.graphicsImport.bind(pg.program);
const stops = [];
pg.program.graphicsImport = (name, nextFrame) => {
  if (name !== "__debug_stop") return graphics(name, nextFrame);
  return new WebAssembly.Suspending((id, fp) => {
    const run = pg.program.current;
    return run.suspended(async () => {
      // Cross an event-loop turn while the Wasm activation is suspended.
      await setImmediate();
      const site = sites[id - 1];
      const view = new DataView(run.memory.buffer);
      const locals = {};
      for (const { name, type, offset } of site.locals) {
        if (type === "int") locals[name] = view.getInt32((fp >>> 0) + offset, true);
        if (type === "float") locals[name] = view.getFloat32((fp >>> 0) + offset, true);
      }
      stops.push({ id, fn: site.fn, line: site.line, locals });
    });
  });
};

const frames = 64;
async function run(image, samples) {
  pg.reset();
  let n = 0;
  let last = 0;
  const outcome = await pg.program.run(image, {
    argv: ["wave"],
    write: (fd, bytes) => pg.write(fd, bytes),
    waitFrame: async (_tag, elapsed) => {
      // Exclude startup and the first eight frames from the timing.
      if (n > 8) samples?.push(elapsed - last);
      last = elapsed;
      const input = { stop: n === frames, time: n / 60, dt: 1 / 60, width: 640, height: 480 };
      n++;
      return encodeInputSnapshot(input);
    },
  });
  assert.equal(outcome.exit_code, 0, outcome.error);
  assert.equal(n, frames + 1);
  assert.ok(pg.frames.length >= frames);
  return pg.result(outcome);
}

const reference = await run(plain);
assertSameRun("warm-up", reference, await run(idle));
const baseline = [], guarded = [];
const cases = [[plain, baseline], [idle, guarded]];
for (let i = 0; i < 10; i++) {
  for (const [image, samples] of cases) assertSameRun("wave", reference, await run(image, samples));
  cases.reverse();
}
assert.equal(stops.length, 0, "disarmed hook called JavaScript");
assertSameRun("resumed", reference, await run(armed));
assert.equal(stops.length, 1);
assert.equal(stops[0].id, breakpoint + 1);
assert.equal(stops[0].locals.x, 36);
assert.equal(stops[0].locals.y, 42);
function timing(samples) {
  samples.sort((a, b) => a - b);
  const quantile = (p) => samples[Math.ceil(samples.length * p) - 1];
  return { frames: samples.length, medianMs: quantile(0.5), p95Ms: quantile(0.95) };
}
console.log(JSON.stringify({
  example: "gfx-wave-pde", sites: sites.length, stop: stops[0],
  baseline: { bytes: plain.length, ...timing(baseline) },
  guarded: { bytes: idle.length, ...timing(guarded) },
}, null, 2));
