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
import { largeWorkload } from "./large.mjs";
import { locations } from "./locations.mjs";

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
  async run(pg, image, count, tick) {
    const outcome = await pg.program.run(image, {
      argv: ["wave"],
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

// Compile with the CLI so the normal playground needs no DWARF reader.
// Keep the same JS import in both builds, without shifting function indices.
async function build() {
  const compiler = process.env.BADC || join(root, "target/release", process.platform === "win32" ? "badc.exe" : "badc");
  const dir = await mkdtemp(join(tmpdir(), "badc-debug-probe-"));
  try {
    const shim = join(dir, "probe.c");
    await writeFile(shim, `
      __attribute__((import_module("playground"), import_name("__debug_stop")))
      extern void __debug_stop(unsigned site, unsigned fp);
      void __keep_debug_stop(void) { __debug_stop(0, 0); }
    `);
    const inputs = await workload.sources(dir);
    const output = join(dir, "probe.wasm");
    execFileSync(compiler, ["-q", "--target=wasm32-wasi", "-O0", "-g", ...inputs, shim,
      "--export=__keep_debug_stop", "-o", output]);
    const dump = execFileSync(process.env.LLVM_DWARFDUMP || "llvm-dwarfdump",
      ["--debug-info", "--debug-line", output], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
    return { binary: await readFile(output), sites: locations(dump) };
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
}

const { binary, sites } = await build();
const breakpoint = sites.findIndex((s) => s.fn === workload.fn && s.line === workload.line);
assert.notEqual(breakpoint, -1, `no line record for ${workload.fn}:${workload.line}`);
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
        const addr = (fp >>> 0) + offset;
        if (type === "int" || type === "long") locals[name] = view.getInt32(addr, true);
        if (type === "float") locals[name] = view.getFloat32(addr, true);
        if (type === "unsigned long long") locals[name] = "0x" + view.getBigUint64(addr, true).toString(16);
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
  const result = await workload.run(pg, image, frames + 1, (elapsed) => {
    // Exclude startup and the first eight frame intervals from the timing.
    if (n > 8) samples?.push(elapsed - last);
    last = elapsed;
    return n++;
  });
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
check("resumed", await run(armed));
assert.equal(stops.length, 1);
assert.equal(stops[0].id, breakpoint + 1);
for (const [name, value] of Object.entries(workload.expected)) {
  assert.equal(stops[0].locals[name], value, `unexpected value of ${name}`);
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
