// The assembly, SSA and preprocessed views and their line highlighting.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import path from "node:path";
import { indexLineMap } from "../src/views.mjs";
import { until } from "./diagnostics.test.mjs";
import { activated } from "./run.test.mjs";

const ADD = "int add(int a, int b) {\n  return a + b;\n}\nint main(void) {\n  return add(1, 2);\n}\n";

const marked = (api, editor) => (editor.decorations.get(api.views.highlight) || []).map((r) => r.start.line);

function moveTo(mock, editor, line) {
  editor.selection = { active: { line, character: 0 } };
  mock.emitters.selection.fire({ textEditor: editor });
}

export const tests = [
  [
    "a line map indexes both ways",
    () => {
      const { toOut, toSrc } = indexLineMap({ files: ["a.c", "b.c"], rows: [[4, 0, 2], [5, 0, 2], [9, 1, 1], [10, 0, 0]] });
      assert.deepEqual(toOut.get("a.c:2"), [4, 5]);
      assert.deepEqual(toOut.get("b.c:1"), [9]);
      assert.deepEqual(toSrc.get(5), { file: "a.c", line: 2 });
      assert.equal(toSrc.has(10), false);
      assert.equal(indexLineMap(null).toOut.size, 0);
    },
  ],
  [
    "the assembly view highlights a source line's instructions, and an instruction's line",
    async (ctx) => {
      const { dir, mock, api } = await activated(ctx, { "main.c": ADD, "sq.c": "int sq(int x) {\n  return x * x;\n}\n" });
      const sq = await mock.vscode.window.showTextDocument(await mock.vscode.workspace.openTextDocument(mock.vscode.Uri.file(path.join(dir, "sq.c"))));
      const src = await mock.openEditor(path.join(dir, "main.c"));
      const view = await mock.commands.get("badc.showAsm")();
      assert.equal(view.document.languageId, "badc-asm");
      assert.match(view.document.getText(), /^add:$/m);
      assert.equal(view.document.uri.path, "/main.c.s");

      moveTo(mock, src, 1);
      const lines = marked(api, view);
      assert.ok(lines.length > 0);
      moveTo(mock, src, 0);
      assert.deepEqual(marked(api, view), []);

      moveTo(mock, view, lines[0]);
      assert.deepEqual(marked(api, src), [1]);
      assert.deepEqual(marked(api, sq), []);
      const sqLine = view.document.getText().split("\n").findIndex((l) => /imul/.test(l));
      moveTo(mock, view, sqLine);
      assert.deepEqual(marked(api, sq), [1]);
      assert.deepEqual(marked(api, src), []);
    },
  ],
  [
    "views follow edits, saves and the target",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, { "main.c": ADD });
      const file = path.join(dir, "main.c");
      await mock.openEditor(file);
      const asm = await mock.commands.get("badc.showAsm")();
      const ssa = await mock.commands.get("badc.showSsa")();
      assert.equal(ssa.document.languageId, "badc-ssa");
      assert.match(asm.document.getText(), /retq/);

      mock.quickPicks.push((items) => items.find((i) => i.id === "linux-aarch64"));
      await mock.commands.get("badc.selectTarget")();
      await until(() => !/retq/.test(asm.document.getText()));
      assert.match(asm.document.getText(), /\bret\b/);

      writeFileSync(file, ADD.replace("add", "plus").replace("add(", "plus("));
      mock.emitters.change.fire({ document: await mock.vscode.workspace.openTextDocument(mock.vscode.Uri.file(file)) });
      await until(() => /^plus:$/m.test(asm.document.getText()) && /plus/.test(ssa.document.getText()));

      writeFileSync(file, "int main(void) { return x; }\n");
      mock.emitters.save.fire(await mock.vscode.workspace.openTextDocument(mock.vscode.Uri.file(file)));
      await until(() => /error: undefined variable x/.test(asm.document.getText()));
    },
  ],
  [
    "the preprocessed view keeps the source's language, where there is one",
    async (ctx) => {
      const { dir, mock, api } = await activated(ctx, {
        "p.F90": "#define N 3\nprogram p\n  print *, N\nend program p\n",
        "M.mod": "MODULE M;\nBEGIN\nEND M.\n",
      });
      await mock.openEditor(path.join(dir, "p.F90"));
      const pp = await mock.commands.get("badc.showPreprocessed")();
      assert.equal(pp.document.languageId, "badc-fortran");
      assert.match(pp.document.getText(), /print \*, 3/);

      await mock.openEditor(path.join(dir, "M.mod"));
      assert.equal(await mock.commands.get("badc.showPreprocessed")(), null);
      assert.match(mock.messages.at(-1), /no preprocessed output view/);
      const ssa = await mock.commands.get("badc.showSsa")();
      assert.match(ssa.document.getText(), /M/);

      mock.emitters.close.fire(pp.document);
      assert.equal(api.views.views.size, 1);
    },
  ],
];
