// Offline measurements using the page's Wasm debugger and its hooks.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { Playground, assertSameRun } from "../engines.mjs";
import { encodeInputSnapshot } from "../site/protocol.js";
import { instrument } from "../site/debug_instrument.js";
import { largeWorkload } from "./large.mjs";
import { WasmDebugSession } from "../site/debug_wasm.js";

const root = resolve(import.meta.dirname, "../..");
const wave = {
  name: "gfx-wave-pde",
  fn: "drop_ripple", line: 22,
  expected: { x: 36, y: 42 },
  async sources(dir) {
    const header = await readFile(join(root, "tools/libplayground/include/playground.h"), "utf8");
    await writeFile(join(dir, "playground.h"), header.replace(/^extern /gm, '__attribute__((import_module("playground"))) extern '));
    return ["-I" + dir, join(root, "playground/examples/gfx-wave-pde/c/main.c")];
  },
  async run(pg, image, count, tick, debug) {
    const outcome = await pg.program.run(image, {
      argv: ["wave"], debug,
      write: (fd, bytes) => pg.write(fd, bytes),
      waitFrame: async (_tag, elapsed) => {
        const n = tick(elapsed);
        return encodeInputSnapshot({ stop: n === count - 1, time: n / 60, dt: 1 / 60, width: 640, height: 480 });
      },
    });
    assert.equal(outcome.exit_code, 0, outcome.error);
    assert.ok(pg.frames.length >= count - 1);
    return pg.result(outcome);
  },
};
if (process.argv.length > 3 || (process.argv.length === 3 && process.argv[2] !== "--large")) {
  throw new Error("Usage: node playground/debug_probe/run.mjs [--large]");
}
const workload = process.argv[2] === "--large" ? await largeWorkload(root) : wave;

// Compile with the CLI to use the local benchmark inputs directly.
// Keep the same JS import in both builds, without shifting function indices.
async function build() {
  const compiler = process.env.BADC || join(root, "target/release", process.platform === "win32" ? "badc.exe" : "badc");
  const dir = await mkdtemp(join(tmpdir(), "badc-debug-probe-"));
  try {
    const inputs = await workload.sources(dir);
    const output = join(dir, "probe.wasm");
    const hooks = join(root, "playground/wasm/src/debug_hooks.c");
    const helpers = join(dir, "debug_hooks.o");
    // Match wasm_build.rs: optimize the hook table, keep user code at -O0.
    execFileSync(compiler, ["-q", "--target=wasm32-wasi", "-O", "-c", hooks, "-o", helpers]);
    const exports = ["enter", "leave", "line", "arm", "frame"].map((fn) => "--export=__badc_dbg_" + fn);
    execFileSync(compiler, ["-q", "--target=wasm32-wasi", "-O0", "-g", ...inputs, helpers, ...exports, "-o", output]);
    const sources = inputs.filter((name) => name.endsWith(".c"));
    if (workload.driver) sources.push(workload.driver);
    return { binary: await readFile(output), files: sources.map((name) => ({ name })) };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

const { binary, files } = await build();
const pg = await Playground.load();
const stops = [];
const debug = new WasmDebugSession(pg.program, binary, files, {}, (event) => {
  const { frames, variables, location } = event;
  const locals = Object.fromEntries(variables.locals.map(({ name, value }) => [name, value]));
  stops.push({ fn: frames[0].function, line: location.line, locals });
  debug.setBreakpoints([]);
  setImmediate(() => debug.command({ op: "continue" }));
});
const { sites, binary: idle } = debug;
const site = sites.find((s) => s.fn === workload.fn && s.line === workload.line);
assert.ok(site, `no line record for ${workload.fn}:${workload.line}`);
const plain = instrument(binary, []);

const frames = 64;
async function run(image, samples) {
  pg.reset();
  let n = 0;
  let last = 0;
  const result = await workload.run(pg, image, frames + 1, (elapsed) => {
    // Exclude startup and the first eight frame intervals from the timing.
    if (n > 8) samples?.push(elapsed - last);
    last = elapsed;
    return n++;
  }, image === plain ? null : debug);
  assert.equal(n, frames + 1);
  return result;
}

const reference = await run(plain);
function check(label, result) {
  assertSameRun(label, reference, result);
  assert.equal(result.hashes, reference.hashes, `${label}: frame hashes differ`);
}
check("warm-up", await run(idle));
const baseline = [], guarded = [];
const cases = [[plain, baseline], [idle, guarded]];
for (let i = 0; i < 10; i++) {
  for (const [image, samples] of cases) check(workload.name, await run(image, samples));
  cases.reverse();
}
assert.equal(stops.length, 0, "disarmed hook called JavaScript");
debug.setBreakpoints([{ file: site.file, line: site.line }]);
check("resumed", await run(idle));
assert.equal(stops.length, 1);
assert.equal(stops[0].fn, workload.fn);
assert.equal(stops[0].line, workload.line);
for (const [name, value] of Object.entries(workload.expected)) {
  assert.equal(BigInt(stops[0].locals[name]), BigInt(value), `unexpected value of ${name}`);
}
function timing(samples) {
  samples.sort((a, b) => a - b);
  const quantile = (p) => samples[Math.ceil(samples.length * p) - 1];
  return { frames: samples.length, medianMs: quantile(0.5), p95Ms: quantile(0.95) };
}
console.log(JSON.stringify({
  example: workload.name, sites: sites.length, stop: stops[0],
  baseline: { bytes: plain.length, ...timing(baseline) },
  guarded: { bytes: idle.length, ...timing(guarded) },
}, null, 2));
