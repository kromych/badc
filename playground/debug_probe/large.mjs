// Reuse the pinned headless compiler benchmark. Neither its sources nor
// the data file are copied into the deployed playground.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { access, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

export async function largeWorkload(root) {
  const demo = join(root, "demos/doom");
  const src = join(demo, ".cache/doomgeneric");
  const wad = join(demo, ".cache/freedoom1.wad");
  try {
    await Promise.all([access(join(src, "doomgeneric.h")), access(wad)]);
  } catch (cause) {
    throw new Error("Missing benchmark inputs. Run python3 demos/doom/setup.py first.", { cause });
  }
  // Use exactly the translation units and resolution of the native smoke.
  const python = process.env.PYTHON || (process.platform === "win32" ? "python" : "python3");
  const [units, defines] = JSON.parse(execFileSync(python, [
    "-B", "-c", "import json, smoke; print(json.dumps([smoke.UNITS, smoke.DEFINES]))",
  ], { cwd: demo, encoding: "utf8" }));
  const path = "/data/freedoom1.wad";
  const data = [{ path, bytes: await readFile(wad) }];
  return {
    name: "doom-headless", driver: join(demo, "headless.c"),
    fn: "hash_frame", line: 40,
    expected: { i: 0, h: "0xcbf29ce484222325" },
    async sources(dir) {
      // Time the same synchronous frame boundary in both builds. The
      // simulated clock and the hash writer stay in the original driver.
      const driver = join(dir, "frame.c");
      await writeFile(driver, `
        #define DG_DrawFrame draw_for_probe
        #include "headless.c"
        #undef DG_DrawFrame
        __attribute__((import_module("playground"))) extern void __debug_tick(void);
        void DG_DrawFrame(void) { __debug_tick(); draw_for_probe(); }
      `);
      return ["-I" + src, "-I" + demo, ...defines.map((d) => "-D" + d),
        ...units.map((u) => join(src, u + ".c")), driver];
    },
    async run(pg, image, count, tick, debug) {
      let files;
      const imports = pg.program.graphicsImport;
      pg.program.graphicsImport = (name, next) =>
        name === "__debug_tick" ? () => tick(performance.now()) : imports.call(pg.program, name, next);
      try {
        const outcome = await pg.program.run(image, {
          argv: ["benchmark", "-iwad", path, "-hl-frames", String(count),
            "-hl-out", "/tmp/hashes.txt", "-playdemo", "demo1"],
          data, debug,
          write: (fd, bytes) => pg.write(fd, bytes),
          onCompiled() { files = pg.program.current.files; },
        });
        const result = pg.result(outcome);
        assert.equal(outcome.exit_code, 0, outcome.error || result.stderr);
        const log = files.dirs[0].files.get("hashes.txt");
        assert.ok(log, "headless driver did not write frame hashes");
        const hashes = new TextDecoder().decode(log.data.subarray(0, log.size));
        assert.equal(hashes.trimEnd().split("\n").length, count);
        assert.match(hashes, /demo=1/, "demo playback never started");
        return { ...result, hashes };
      } finally {
        pg.program.graphicsImport = imports;
      }
    },
  };
}
