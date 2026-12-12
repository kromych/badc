// Tests of the VS Code extension, under Node without npm packages:
//   node vscode/test/run_tests.mjs [group...]
// Each test/<group>.test.mjs exports `tests`, a list of [name, fn]; fn gets
// the context below. Groups that run the playground's module need
// playground/site/badc_playground.wasm (python3 playground/build.py).
import { mkdtempSync, readdirSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const TEST_DIR = path.dirname(fileURLToPath(import.meta.url));
const tmpDirs = [];
const disposers = [];
const ctx = {
  extRoot: path.resolve(TEST_DIR, ".."),
  repoRoot: path.resolve(TEST_DIR, "..", ".."),
  tempDir() {
    const dir = mkdtempSync(path.join(os.tmpdir(), "badc-vscode-test-"));
    tmpDirs.push(dir);
    return dir;
  },
  onExit(fn) {
    disposers.push(fn);
  },
};

const wanted = process.argv.slice(2);
const groups = readdirSync(TEST_DIR)
  .filter((f) => f.endsWith(".test.mjs"))
  .map((f) => f.slice(0, -".test.mjs".length))
  .filter((g) => wanted.length === 0 || wanted.includes(g))
  .sort();

let passed = 0;
let failed = 0;
try {
  for (const group of groups) {
    const { tests } = await import(pathToFileURL(path.join(TEST_DIR, `${group}.test.mjs`)).href);
    for (const [name, fn] of tests) {
      try {
        await fn(ctx);
        passed++;
        console.log(`${group}: ${name}: ok`);
      } catch (err) {
        failed++;
        console.log(`${group}: ${name}: FAILED\n${err?.stack || err}`);
      }
    }
  }
} finally {
  for (const fn of disposers.reverse()) await fn();
  for (const dir of tmpDirs) rmSync(dir, { recursive: true, force: true });
}
console.log(`${passed} passed, ${failed} failed in ${groups.length} groups`);
process.exitCode = failed > 0 ? 1 : 0;
