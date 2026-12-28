// The runtime that build.py stages for a package, away from the repository.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";
import { loadSiteModules, runtimeRoot } from "../src/runtime.mjs";
import { BadcWasmClient } from "../src/wasmClient.mjs";

export const tests = [
  [
    "a package's runtime loads the page's scripts and runs a program",
    async (ctx) => {
      const root = path.join(ctx.tempDir(), "extension");
      const python = process.platform === "win32" ? "python" : "python3";
      const staged = spawnSync(python, [path.join(ctx.extRoot, "build.py"), "--runtime", path.join(root, "runtime")], { encoding: "utf8" });
      assert.equal(staged.status, 0, staged.stderr);
      assert.equal(runtimeRoot(root), path.join(root, "runtime"));
      const site = await loadSiteModules(root);
      assert.ok(Object.keys(site.highlight.LANGUAGES).length >= 8);
      const client = new BadcWasmClient({ extensionRoot: root });
      ctx.onExit(() => client.dispose());
      const files = [{ name: "main.c", content: "int main(void) { return 9; }\n" }];
      const { meta } = await client.run({ files, activeFile: "main.c" });
      assert.equal(meta.exit_code, 9, meta.error);
    },
  ],
];
