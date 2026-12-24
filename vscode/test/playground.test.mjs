// The playground's caps, share links, project files and examples.
import assert from "node:assert/strict";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { PLAYGROUND_URL, pageProblems } from "../src/playground.mjs";
import { loadSiteModules } from "../src/runtime.mjs";
import { activated } from "./run.test.mjs";

const MAIN = '#include "util.h"\nint main(void) { return twice(2); }\n';
const UTIL = "static int twice(int x) { return 2 * x; }\n";
const project = (files, skipped = []) => ({ files: files.map(([name, n = 1]) => ({ name, content: "x".repeat(n) })), skipped });

export const tests = [
  [
    "the page's caps: files, bytes, refused names, names apart only in case, and skipped files",
    async (ctx) => {
      const site = await loadSiteModules(ctx.extRoot);
      assert.deepEqual(pageProblems(site, project([["main.c"], ["sub/util.h"]])), []);
      const many = project(Array.from({ length: 33 }, (_, i) => [`f${i}.c`]));
      assert.deepEqual(pageProblems(site, many), ["33 files, past the page's 32"]);
      assert.deepEqual(pageProblems(site, project([["main.c", 256 * 1024 + 1]])), ["257 KiB, past the page's 256 KiB"]);
      assert.deepEqual(pageProblems(site, project([["my file.c"], ["Main.c"], ["main.c"]], ["/w/big.c"])), [
        "names the page refuses (letters, digits and ._+- only): my file.c",
        "names that differ only in case: Main.c, main.c",
        "files past the extension's caps: /w/big.c",
      ]);
    },
  ],
  [
    "a share link carries the project to the page; a project the page cannot hold is refused",
    async (ctx) => {
      const site = await loadSiteModules(ctx.extRoot);
      const { dir, mock } = await activated(ctx, { "main.c": MAIN, "util.h": UTIL });
      await mock.openEditor(path.join(dir, "main.c"));
      const url = await mock.commands.get("badc.copyShareLink")();
      assert.equal(mock.vscode.env.clipboard.text, url);
      assert.ok(url.startsWith(`${PLAYGROUND_URL}#v1`));
      const { ok, state } = await site.share.decodeShareHash(url.slice(PLAYGROUND_URL.length));
      assert.equal(ok, true);
      assert.deepEqual(state.files.map((f) => [f.name, f.content]), [["main.c", MAIN], ["util.h", UTIL]]);
      assert.deepEqual([state.activeFile, state.target, state.mode, state.flags], ["main.c", "linux-x64", "run", "-O -Wall"]);
      assert.match(mock.messages.at(-1), /^INFO:badc: copied a playground link to 2 files/);

      writeFileSync(path.join(dir, "my notes.c"), "int f(void) { return 1; }\n");
      assert.equal(await mock.commands.get("badc.copyShareLink")(), null);
      assert.equal(mock.messages.at(-1), "ERR:badc: the project does not fit the playground: names the page refuses (letters, digits and ._+- only): my notes.c.");
      assert.equal(mock.vscode.env.clipboard.text, url);
      assert.equal(await mock.commands.get("badc.exportProject")(), null);
      assert.match(mock.messages.at(-1), /^ERR:badc: the project does not fit the playground/);
    },
  ],
  [
    "a project exported for the page imports back; a folder's files are not overwritten",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, { "main.c": MAIN, "util.h": UTIL });
      await mock.openEditor(path.join(dir, "util.h"));
      const json = path.join(dir, "p.badc.json");
      mock.saveDialogs.push(mock.vscode.Uri.file(json));
      assert.equal(await mock.commands.get("badc.exportProject")(), json);
      const saved = JSON.parse(readFileSync(json, "utf8"));
      assert.deepEqual([saved.format, saved.name, saved.activeFile, saved.files.length], ["badc-playground-project", path.basename(dir), "util.h", 2]);

      const into = ctx.tempDir();
      const pickImport = () => mock.openDialogs.push([mock.vscode.Uri.file(json)], [mock.vscode.Uri.file(into)]);
      pickImport();
      const imported = await mock.commands.get("badc.importProject")();
      const slug = path.basename(dir).toLowerCase();
      assert.equal(imported.dir, path.join(into, slug));
      assert.equal(readFileSync(path.join(into, slug, "main.c"), "utf8"), MAIN);
      assert.equal(mock.visibleEditors.at(-1).document.uri.fsPath, path.join(into, slug, "util.h"));
      assert.match(mock.messages.at(-1), /^INFO:badc: wrote 2 files to .*; the page ran it for linux-x64 with `-O -Wall`\.$/);
      pickImport();
      assert.equal(await mock.commands.get("badc.importProject")(), null);
      assert.match(mock.messages.at(-1), /^ERR:badc: .*util\.h exists; choose another folder\.$/);

      writeFileSync(json, JSON.stringify({ name: "Odd", files: [{ name: "main.c", content: MAIN }, { name: "a b.c", content: "" }, { name: "MAIN.c", content: "" }] }));
      pickImport();
      await mock.commands.get("badc.importProject")();
      assert.match(mock.messages.at(-1), /the page's importer left out a b\.c, MAIN\.c\.$/);
      assert.equal(existsSync(path.join(into, "odd", "main.c")), true);

      writeFileSync(json, JSON.stringify({ projects: [{ name: "One", files: [{ name: "a.c", content: "" }] }, { name: "Two", files: [{ name: "b.c", content: "" }] }, { name: "Bad", files: [] }] }));
      pickImport();
      mock.quickPicks.push((items) => items.find((i) => i.label === "Two"));
      const two = await mock.commands.get("badc.importProject")();
      assert.deepEqual(two.files, [path.join(into, "two", "b.c")]);
      assert.match(mock.messages.at(-1), /1 invalid projects in the backup were not offered\.$/);
    },
  ],
  [
    "an example becomes a folder of files, its target the session's, its flags offered",
    async (ctx) => {
      const site = await loadSiteModules(ctx.extRoot);
      const { mock, api } = await activated(ctx, {});
      const into = ctx.tempDir();
      mock.quickPicks.push((items) => items.find((i) => i.ex.id === "win-gui"), (items) => items.find((i) => i.lang === "c"));
      mock.openDialogs.push([mock.vscode.Uri.file(into)]);
      mock.answers.push("Add to badc.flags");
      const made = await mock.commands.get("badc.newFromExample")();
      const ex = site.starters.EXAMPLES.find((e) => e.id === "win-gui");
      const variant = site.starters.exampleVariant(ex, "c", "windows-x64");
      assert.equal(made.dir, path.join(into, "win-gui-c"));
      assert.deepEqual(made.files.map((f) => readFileSync(f, "utf8")), variant.files.map((f) => f.content));
      assert.equal(api.ctx.session.target, "windows-x64");
      assert.match(mock.messages.at(-1), /Build Binary builds it as win-gui for windows-x64; the page passes -luser32, which badc\.flags lacks\.$/);
      assert.equal(mock.values.flags, "-Wall -luser32");
      mock.quickPicks.push((items) => items.find((i) => i.ex.id === "win-gui"), (items) => items.find((i) => i.lang === "c"));
      mock.openDialogs.push([mock.vscode.Uri.file(into)]);
      assert.equal(await mock.commands.get("badc.newFromExample")(), null);
      assert.match(mock.messages.at(-1), /^ERR:badc: .*exists; choose another folder\.$/);
    },
  ],
];
