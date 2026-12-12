// Check requests in the Problems panel, Explain, and Run's diagnostics.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import path from "node:path";
import { activated } from "./run.test.mjs";

// `fn()`'s value once it is truthy, polled until `ms` pass.
export async function until(fn, ms = 10000) {
  const deadline = Date.now() + ms;
  for (;;) {
    const v = fn();
    if (v) return v;
    if (Date.now() > deadline) throw new Error(`timed out waiting for ${fn}`);
    await new Promise((r) => setTimeout(r, 10));
  }
}

const problems = (mock, file) => mock.collections[0].entries.get(mock.vscode.Uri.file(file).toString());
const summary = (list) => (list || []).map((d) => [d.range.start.line, d.code, d.severity]);

export const tests = [
  [
    "a check reports each file's diagnostics, and a save replaces them",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, {
        "main.c": '#include "util.h"\nint main(void) {\n    int unused;\n    return helper();\n}\n',
        "util.h": "static int helper(void) { int h; return 0; }\n",
        "other.c": "int other(void) { return y; }\n",
      });
      const [main, util, other] = ["main.c", "util.h", "other.c"].map((f) => path.join(dir, f));
      await mock.openEditor(main);
      await until(() => problems(mock, main)?.length);
      assert.deepEqual(summary(problems(mock, main)), [[2, "B2001", 1]]);
      assert.deepEqual(problems(mock, main)[0].range.start, { line: 2, character: 4 });
      assert.equal(problems(mock, main)[0].source, "badc");
      assert.deepEqual(summary(problems(mock, util)), [[0, "B2001", 1]]);
      assert.deepEqual(summary(problems(mock, other)), [[0, "B2022", 0]]);

      writeFileSync(other, "int other(void) { return 0; }\n");
      mock.emitters.save.fire(await mock.vscode.workspace.openTextDocument(mock.vscode.Uri.file(other)));
      await until(() => problems(mock, other)?.length === 0);
      assert.deepEqual(summary(problems(mock, main)), [[2, "B2001", 1]]);
    },
  ],
  [
    "an unsaved buffer's diagnostics go to it, and a header's outside the project to its first line",
    async (ctx) => {
      const { mock, api } = await activated(ctx, {});
      const doc = await mock.vscode.workspace.openTextDocument({ content: "int main(void) { int u; return 0; }\n", language: "c" });
      await api.diagnostics.check(doc);
      assert.deepEqual(summary(mock.collections[0].entries.get(doc.uri.toString())), [[0, "B2001", 1]]);
      const bad = await mock.vscode.workspace.openTextDocument({ content: "#define size_t int*\n#include <stdio.h>\n", language: "c" });
      await api.diagnostics.check(bad);
      const [d] = mock.collections[0].entries.get(bad.uri.toString());
      assert.match(d.message, /^stddef\.h:\d+: identifier expected/);
      assert.equal(d.range.start.line, 0);
    },
  ],
  [
    "on type, off, and a change of target",
    async (ctx) => {
      const src = "#ifdef _WIN32\n#error not on Windows\n#endif\nint main(void) { return 0; }\n";
      const { dir, mock } = await activated(ctx, { "w.c": src }, { "diagnostics.mode": "onType" });
      const file = path.join(dir, "w.c");
      const ed = await mock.openEditor(file);
      await until(() => problems(mock, file));
      assert.deepEqual(problems(mock, file), []);
      mock.quickPicks.push((items) => items.find((i) => i.id === "windows-x64"));
      await mock.commands.get("badc.selectTarget")();
      await until(() => problems(mock, file)?.length);
      assert.match(problems(mock, file)[0].message, /not on Windows/);
      assert.equal(problems(mock, file)[0].range.start.line, 1);

      writeFileSync(file, "int main(void) { int t; return 0; }\n");
      const edited = await mock.vscode.workspace.openTextDocument(mock.vscode.Uri.file(file));
      mock.emitters.change.fire({ document: edited });
      await until(() => problems(mock, file)?.[0]?.code === "B2001");

      await mock.vscode.workspace.getConfiguration("badc").update("diagnostics.mode", "off");
      assert.equal(mock.collections[0].entries.size, 0);
      mock.emitters.save.fire(ed.document);
      await new Promise((r) => setTimeout(r, 100));
      assert.equal(mock.collections[0].entries.size, 0);
    },
  ],
  [
    "Explain offers a badc diagnostic's catalog entry",
    async (ctx) => {
      const { mock } = await activated(ctx, {});
      const { Diagnostic, Range } = mock.vscode;
      const ours = Object.assign(new Diagnostic(new Range(0, 0, 0, 1), "unused", 1), { source: "badc", code: "B2001" });
      const twice = Object.assign(new Diagnostic(new Range(1, 0, 1, 1), "unused", 1), { source: "badc", code: "B2001" });
      const theirs = Object.assign(new Diagnostic(new Range(0, 0, 0, 1), "x", 1), { source: "other", code: "B2001" });
      const actions = mock.providers.get("codeActions").provideCodeActions(null, null, { diagnostics: [ours, twice, theirs] });
      assert.deepEqual(actions.map((a) => [a.title, a.command.command, a.command.arguments]), [
        ["Explain B2001", "badc.explainDiagnostic", ["B2001"]],
      ]);
      assert.match(await mock.commands.get("badc.explainDiagnostic")("B2001"), /^B2001 unused-variable\n/);
      mock.inputBoxes.push("undeclared-identifier");
      assert.match(await mock.commands.get("badc.explainDiagnostic")(), /^B2022 undeclared-identifier\n/);
      assert.match(await mock.commands.get("badc.explainDiagnostic")("a;b"), /is not a diagnostic code or name/);
    },
  ],
  [
    "Run's diagnostics reach the Problems panel unless diagnostics are off",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, { "r.c": "int main(void) { int u; return 0; }\n" }, { "diagnostics.mode": "off" });
      const file = path.join(dir, "r.c");
      await mock.openEditor(file);
      await mock.commands.get("badc.runFile")();
      assert.equal(problems(mock, file), undefined);
      await mock.vscode.workspace.getConfiguration("badc").update("diagnostics.mode", "onSave");
      mock.collections[0].clear();
      await mock.commands.get("badc.runFile")();
      assert.deepEqual(summary(problems(mock, file)), [[0, "B2001", 1]]);
    },
  ],
];
