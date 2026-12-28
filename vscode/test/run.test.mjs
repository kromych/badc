// The module client and the Run command, against the playground's module.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { activate, deactivate } from "../src/main.mjs";
import { BadcWasmClient } from "../src/wasmClient.mjs";
import { createMockVscode } from "./mock_vscode.mjs";

let client = null;
function sharedClient(ctx) {
  if (!client) {
    client = new BadcWasmClient({ extensionRoot: ctx.extRoot });
    ctx.onExit(() => client.dispose());
  }
  return client;
}

const files = (name, content) => ({ files: [{ name, content }], activeFile: name });

// A mock VS Code with the extension active on a workspace of `sources`.
export async function activated(ctx, sources, settings = {}) {
  const dir = ctx.tempDir();
  for (const [name, text] of Object.entries(sources)) {
    mkdirSync(path.dirname(path.join(dir, name)), { recursive: true });
    writeFileSync(path.join(dir, name), text);
  }
  const mock = createMockVscode(dir, settings);
  const api = await activate(mock.context, mock.vscode);
  ctx.onExit(async () => {
    await Promise.all(mock.context.subscriptions.map((d) => d.dispose?.()));
    deactivate();
  });
  return { dir, mock, api };
}

// A Node process running `body` as a module with `client` and `files` in
// scope: its exit code, or "running" after 20 s, and its output.
async function clientProcess(ctx, body) {
  const url = new URL("../src/wasmClient.mjs", import.meta.url).href;
  const head = `import { BadcWasmClient } from ${JSON.stringify(url)};
const client = new BadcWasmClient({ extensionRoot: ${JSON.stringify(ctx.extRoot)} });
const files = [{ name: "main.c", content: "int main(void) { return 7; }\\n" }];
`;
  const child = spawn(process.execPath, ["--input-type=module", "-e", head + body], { stdio: ["ignore", "pipe", "inherit"] });
  ctx.onExit(() => child.kill());
  let out = "";
  child.stdout.on("data", (b) => (out += b));
  const code = await Promise.race([new Promise((r) => child.on("exit", r)), new Promise((r) => setTimeout(() => r("running"), 20000).unref())]);
  return { code, out };
}

export const tests = [
  [
    "a worker whose start a cancel or a dispose overtakes is ended",
    async (ctx) => {
      const { code, out } = await clientProcess(
        ctx,
        `const first = client.run({ files, activeFile: "main.c" }).catch((e) => e.message);
await client.cancelActive("cancelled");
const second = await client.run({ files, activeFile: "main.c" });
console.log(await first, second.meta.exit_code);
await client.cancelActive();
client.run({ files, activeFile: "main.c" }).catch(() => {});
await client.dispose();`
      );
      assert.deepEqual([code, out], [0, "cancelled 7\n"]);
    },
  ],
  [
    "requests run in order and stream their output",
    async (ctx) => {
      const c = sharedClient(ctx);
      const out = [];
      const hello = '#include <stdio.h>\nint main(void) { puts("one"); return 3; }\n';
      const [a, b] = await Promise.all([
        c.run({ ...files("main.c", hello), onStream: (fd, t) => out.push(t) }),
        c.run({ ...files("main.zig", 'const std = @import("std");\npub fn main() void { std.debug.print("two\\n", .{}); }\n') }),
      ]);
      assert.equal(a.meta.exit_code, 3);
      assert.equal(out.join(""), "one\n");
      assert.equal(b.meta.ok, true, b.meta.error);
      const f = await c.run({ ...files("p.f90", "program p\n  print '(a)', 'three'\nend program p\n"), onStream: (fd, t) => out.push(t) });
      assert.equal(f.meta.ok, true, f.meta.error);
      assert.equal(out.join(""), "one\nthree\n");
      const r = await c.run({ ...files("tool.rs", 'fn main() {\n    println!("four");\n}\n'), onStream: (fd, t) => out.push(t) });
      assert.equal(r.meta.ok, true, r.meta.error);
      assert.equal(out.join(""), "one\nthree\nfour\n");
    },
  ],
  [
    "a project past the page's caps runs under the host's",
    async (ctx) => {
      const big = `/* ${"x".repeat(300 * 1024)} */\nint main(void) { return 4; }\n`;
      const many = Array.from({ length: 40 }, (_, i) => ({ name: `h${i}.h`, content: "" }));
      const { meta } = await sharedClient(ctx).run({ files: [{ name: "main.c", content: big }, ...many], activeFile: "main.c" });
      assert.equal(meta.exit_code, 4, meta.error);
    },
  ],
  [
    "a timeout and a stop end a program that does not return",
    async (ctx) => {
      const c = sharedClient(ctx);
      const loop = files("main.c", "int main(void) { for (;;) {} }\n");
      await assert.rejects(c.run({ ...loop, timeoutMs: 300 }), /stopped after 0.3 s/);
      const pending = c.run({ ...loop, timeoutMs: 0 });
      setTimeout(() => c.cancelActive("stopped by the test"), 300);
      await assert.rejects(pending, (err) => err.cancelled && /stopped by the test/.test(err.message));
      const after = await c.run(files("main.c", "int main(void) { return 5; }\n"));
      assert.equal(after.meta.exit_code, 5);
    },
  ],
  [
    "Run writes the program's output and exit status to the terminal",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, {
        "main.c": '#include <stdio.h>\n#include "msg.h"\nint main(void) { int unused; puts(MSG); return 2; }\n',
        "msg.h": '#define MSG "from a header"\n',
      });
      await mock.openEditor(path.join(dir, "main.c"));
      const meta = await mock.commands.get("badc.runFile")();
      assert.equal(meta.exit_code, 2);
      const out = mock.terminals[0].output;
      assert.match(out, /> badc --interp --target=linux-x64 -O -Wall main\.c/);
      assert.match(out, /from a header\r\n/);
      assert.match(out, /unused variable/);
      assert.match(out, /\[exit 2\]/);
      assert.equal(mock.contexts.get("badc.isRunning"), false);

      await mock.commands.get("badc.toggleOptimize")();
      await mock.commands.get("badc.runWithTrackPointers")();
      assert.match(mock.terminals[0].output, /--track-pointers -O0 -Wall main\.c/);
    },
  ],
  [
    "Run in a module of Rust runs its crate, and a program beside it runs alone",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, {
        "src/main.rs": 'mod shape;\nfn main() {\n    println!("area {}", shape::square::area(3));\n}\n',
        "src/shape.rs": "pub mod square;\n",
        "src/shape/square.rs": "pub fn area(side: u32) -> u32 {\n    side * side\n}\n",
        "src/other.rs": 'fn main() {\n    println!("other");\n}\n',
      });
      await mock.openEditor(path.join(dir, "src/shape/square.rs"));
      assert.equal((await mock.commands.get("badc.runFile")()).exit_code, 0);
      assert.match(mock.terminals[0].output, /area 9\r\n/);
      await mock.openEditor(path.join(dir, "src/other.rs"));
      assert.equal((await mock.commands.get("badc.runFile")()).exit_code, 0);
      assert.match(mock.terminals[0].output, /other\r\n/);
    },
  ],
  [
    "Run refuses assembly, and CodeLens marks entry points",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, {
        "start.S": ".globl main\nmain:\n ret\n",
        "prog.f": "C     FIXED FORM\n      PROGRAM DEMO\n      END\n",
      });
      await mock.openEditor(path.join(dir, "start.S"));
      assert.equal(await mock.commands.get("badc.runFile")(), null);
      assert.match(mock.messages.at(-1), /assembly does not run/);
      const doc = await mock.vscode.workspace.openTextDocument(mock.vscode.Uri.file(path.join(dir, "prog.f")));
      const lenses = mock.providers.get("codeLens").provideCodeLenses(doc);
      assert.deepEqual(lenses.map((l) => [l.range.start.line, l.command.command]), [[1, "badc.runFile"], [1, "badc.debugFile"]]);
      mock.values["codeLens.enable"] = false;
      assert.deepEqual(mock.providers.get("codeLens").provideCodeLenses(doc), []);
    },
  ],
];
