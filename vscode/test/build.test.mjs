// Builds: the binary kinds, the CLI's diagnostics and arguments through a
// stub, the module's build with a signature, and the `badc` task.
import assert from "node:assert/strict";
import { chmodSync, existsSync, readFileSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { DIAGNOSTIC, KINDS, cliArgs, cliExecutable, parseCliDiagnostics, splitWords } from "../src/build.mjs";
import { loadSiteModules } from "../src/runtime.mjs";
import { until } from "./diagnostics.test.mjs";
import { activated } from "./run.test.mjs";

const problems = (mock, file) => mock.collections[0].entries.get(mock.vscode.Uri.file(file).toString()) || [];
const pkg = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8"));

// The three forms badc prints, with an excerpt and a caret after each.
const C_ERR = (f) => `${f}:3: error: undefined variable y [B2022] [undeclared-identifier]\n  return y;`;
const F_ERR = (f) => `${f}:3:9: error: expected expression\n    x = 1 +\n          ^`;
const Z_ERR = (f) => `${f}:2:19: error: undeclared identifier \`nope\`\n  |\n   2 |     const q: u8 = nope;\n  |                   ^^^^`;
const W_WARN = (f) => `${f}:3: warning: unused variable \`unused\` [B2001] [-Wunused-variable]\n  int unused;`;

// A badc that records its arguments in argv.json, prints a diagnostic in
// each form against its inputs, and writes `-o`'s file unless one is an
// error. A shebang script: Windows runs none.
function stubCli(dir) {
  const stub = path.join(dir, "badc-stub");
  const forms = { ".c": [W_WARN, C_ERR], ".f90": [F_ERR], ".zig": [Z_ERR], ".rs": [] };
  writeFileSync(
    stub,
    `#!${process.execPath}
const fs = require("fs"), path = require("path");
const argv = process.argv.slice(2);
fs.writeFileSync(${JSON.stringify(path.join(dir, "argv.json"))}, JSON.stringify(argv));
const forms = { ".c": [${forms[".c"].map((f) => JSON.stringify(f("@"))).join(", ")}], ".f90": [${JSON.stringify(F_ERR("@"))}], ".zig": [${JSON.stringify(Z_ERR("@"))}], ".rs": [] };
const inputs = argv.filter((a) => path.isAbsolute(a) && forms[path.extname(a)] && a !== argv[argv.indexOf("-o") + 1]);
const fail = inputs.some((f) => path.basename(f).startsWith("bad"));
for (const f of inputs) for (const form of forms[path.extname(f)]) if (fail || /warning/.test(form)) process.stderr.write(form.replace("@", f) + "\\n");
if (fail) process.exit(1);
fs.writeFileSync(argv[argv.indexOf("-o") + 1], "IMAGE");
process.stdout.write("info: wrote file\\n");
`
  );
  chmodSync(stub, 0o755);
  return stub;
}

const CLI_TESTS = [
  [
    "the CLI backend: badc's arguments, and its diagnostics in each form reach the Problems panel",
    async (ctx) => {
      const sources = { "main.c": "int main(void) {\n  int unused;\n  return 0;\n}\n", "lib.f90": "x\n", "util.zig": "y\n", "inc.h": "\n", "main.rs": "mod part;\n", "part.rs": "\n", "loose.rs": "\n" };
      const { dir, mock } = await activated(ctx, sources, { "build.backend": "cli", flags: "-Wall -DNAME='a b'", libraries: ["m", "-lz"], libraryPaths: ["${workspaceFolder}/lib"], includePaths: ["${workspaceFolder}"] });
      mock.values["cli.path"] = stubCli(dir);
      const ed = await mock.openEditor(path.join(dir, "main.c"));
      // The check opening the file starts, done before the build's.
      await until(() => problems(mock, ed.document.uri.fsPath).length);
      ed.document.setText(`${ed.document.text}\n`);
      ed.document.isDirty = true;
      mock.quickPicks.push((items) => items.find((i) => i.kind === "obj"));
      mock.saveDialogs.push(mock.vscode.Uri.file(path.join(dir, "out.o")));
      const result = await mock.commands.get("badc.buildBinary")();
      assert.equal(result.ok, true, result.error);
      assert.equal(readFileSync(path.join(dir, "out.o"), "utf8"), "IMAGE");
      assert.equal(readFileSync(path.join(dir, "main.c"), "utf8"), ed.document.text, "a dirty project file is saved first");
      const argv = JSON.parse(readFileSync(path.join(dir, "argv.json"), "utf8"));
      // Of the Rust files, the root of the crate is an input.
      const inputs = ["main.c", "main.rs", "lib.f90", "util.zig"].map((f) => path.join(dir, f));
      assert.deepEqual(argv, ["--target=linux-x64", "-c", "-I", dir, "-L", path.join(dir, "lib"), "-O", "-Wall", "-DNAME=a b", ...inputs, "-lm", "-lz", "-o", path.join(dir, "out.o")]);
      const warn = problems(mock, inputs[0]);
      assert.deepEqual(warn.map((d) => [d.range.start.line, d.code, d.severity]), [[2, "B2001", 1]]);
      assert.match(mock.messages.at(-1), /^INFO:badc: built out\.o: Relocatable object \(linux-x64\), 5 bytes\.$/);

      for (const name of ["lib.f90", "util.zig"]) writeFileSync(path.join(dir, `bad_${name}`), "z\n");
      mock.quickPicks.push((items) => items[0]);
      mock.saveDialogs.push(mock.vscode.Uri.file(path.join(dir, "main")));
      const failed = await mock.commands.get("badc.buildBinary")();
      assert.equal(failed.ok, false);
      assert.match(mock.messages.at(-1), /^ERR:badc: the build failed: .*undeclared identifier `nope`$/);
      const at = (f) => problems(mock, path.join(dir, f)).map((d) => [d.range.start.line, d.range.start.character, d.message]);
      assert.deepEqual(at("bad_lib.f90"), [[2, 8, "expected expression"]]);
      assert.deepEqual(at("bad_util.zig"), [[1, 18, "undeclared identifier `nope`"]]);
      assert.deepEqual(at("main.c").map(([l, , m]) => [l, m]), [[2, "unused variable `unused`"], [2, "undefined variable y"]]);
    },
  ],
];

export const tests = [
  [
    "a binary kind for each of the page's, built with the options badc's usage gives",
    async (ctx) => {
      const site = await loadSiteModules(ctx.extRoot);
      assert.deepEqual(Object.keys(KINDS), Object.keys(site.starters.BINARY_KINDS));
      assert.deepEqual(pkg.contributes.taskDefinitions[0].properties.binaryKind.enum, Object.keys(KINDS));
      const args = (kind) => cliArgs({ target: "windows-x64", kind, includePaths: [], libraryPaths: [], flags: "", inputs: ["a.c"], libraries: [], output: "a" });
      assert.deepEqual(args("win-driver"), ["--target=windows-x64", "--subsystem=driver", "a.c", "-o", "a"]);
      assert.deepEqual(args("exe"), ["--target=windows-x64", "a.c", "-o", "a"]);
      assert.deepEqual(splitWords(`-O "-DA=\\"x y\\"" 'b c' d\\ e -- 1`), ["-O", '-DA="x y"', "b c", "d e", "--", "1"]);
      assert.deepEqual(cliArgs({ target: "linux-x64", kind: "exe", includePaths: [], libraryPaths: [], flags: "-O -- 1 2", inputs: ["a.c"], libraries: [], output: "a" }), ["--target=linux-x64", "-O", "a.c", "-o", "a"]);
      assert.equal(cliExecutable("", ["/p/a.c", "/p/s.S"]), "badc");
      assert.equal(cliExecutable("", ["/p/a.c", "/p/m.zig"]), "badx");
      assert.equal(cliExecutable("badc-dev", ["/p/m.zig"]), "badc-dev");
      assert.equal(cliExecutable("${workspaceFolder}/bin/badc", [], "/w"), path.resolve("/w/bin/badc"));
    },
  ],
  [
    "CLI diagnostics: C, Fortran and Zig forms, a drive letter, and no excerpt or caret line",
    () => {
      const text = [C_ERR("/p/a.c"), F_ERR("/p/b.f90"), Z_ERR("/p/c.zig"), W_WARN("C:\\src\\d.c"), "C:\\src\\e.c:7:2: note: declared here", "badc: error: undefined reference to `f` [B6010] [undefined-symbol]", "note: produced a Linux/x86_64 ELF on a different host; it won't run here [B7009] [cross-target-output]"].join("\r\n");
      const got = parseCliDiagnostics(text).map((d) => [d.file, d.line, d.column, d.severity, d.text, d.code, d.name]);
      assert.deepEqual(got, [
        ["/p/a.c", 3, undefined, "error", "undefined variable y", "B2022", "undeclared-identifier"],
        ["/p/b.f90", 3, 9, "error", "expected expression", "", ""],
        ["/p/c.zig", 2, 19, "error", "undeclared identifier `nope`", "", ""],
        ["C:\\src\\d.c", 3, undefined, "warning", "unused variable `unused`", "B2001", "unused-variable"],
        ["C:\\src\\e.c", 7, 2, "note", "declared here", "", ""],
      ]);
      const matcher = pkg.contributes.problemMatchers[0];
      assert.equal(matcher.pattern.regexp, DIAGNOSTIC.source);
      const m = new RegExp(matcher.pattern.regexp).exec("C:\\src\\b.f90:3:9: error: expected expression");
      assert.deepEqual(["file", "line", "column", "severity", "message"].map((k) => m[matcher.pattern[k]]), ["C:\\src\\b.f90", "3", "9", "error", "expected expression"]);
    },
  ],
  ...(process.platform === "win32" ? [] : CLI_TESTS),
  [
    "the module builds a PE image and signs it with a self-signed certificate",
    async (ctx) => {
      const { dir, mock } = await activated(ctx, { "app.c": "int main(void) { return 0; }\n" }, { target: "windows-x64", libraries: ["kernel32"] });
      await mock.openEditor(path.join(dir, "app.c"));
      mock.quickPicks.push((items) => items.find((i) => i.kind === "exe"), (items) => items.find((i) => i.mode === "selfSigned"));
      mock.saveDialogs.push(mock.vscode.Uri.file(path.join(dir, "app.exe")));
      const r = await mock.commands.get("badc.buildBinary")();
      assert.equal(r.ok, true, r.error);
      const bytes = readFileSync(path.join(dir, "app.exe"));
      assert.equal(bytes.subarray(0, 2).toString("latin1"), "MZ");
      const pe = bytes.readUInt32LE(0x3c);
      const securityDir = bytes.readUInt32LE(pe + 24 + 112 + 4 * 8 + 4);
      assert.ok(securityDir > 0 && securityDir === r.size - bytes.readUInt32LE(pe + 24 + 112 + 4 * 8), "the certificate table ends the image");
      assert.match(r.signature, /^PE Authenticode SHA-256 \(badc local code signing, RSA-2048\)$/);
      assert.match(mock.messages.at(-1), /^INFO:badc: built app\.exe: PE32\+ .*signed: PE Authenticode/);
    },
  ],
  [
    "the badc task builds through its terminal; the module refuses library directories",
    async (ctx) => {
      const { dir, mock, api } = await activated(ctx, { "main.c": "int main(void) { return 0; }\n", "bad.c": "int f(void) { return y; }\n" });
      const provided = api.buildTasks.provideTasks();
      assert.deepEqual(provided.map((t) => t.definition.binaryKind), ["exe", "shared", "obj", "freestanding"]);
      assert.deepEqual([provided[0].name, provided[0].group, provided[0].problemMatchers], ["Executable for linux-x64", "build", "$badc"]);
      const runTask = async (def) => {
        const task = api.buildTasks.resolveTask({ definition: { type: "badc", ...def }, name: "t" });
        const pty = await task.execution.callback(task.definition);
        let text = "";
        pty.onDidWrite((t) => (text += t));
        const code = new Promise((r) => pty.onDidClose(r));
        pty.open();
        return { code: await code, text };
      };
      const ok = await runTask({ binaryKind: "exe", program: "${workspaceFolder}/main.c", flags: "-O0" });
      assert.equal(ok.code, 1);
      assert.match(ok.text, new RegExp(`${path.join(dir, "bad.c").replace(/[\\.]/g, "\\$&")}:1:22: error: undefined variable y`));
      writeFileSync(path.join(dir, "bad.c"), "int f(void) { return 1; }\n");
      const good = await runTask({ binaryKind: "exe", program: "${workspaceFolder}/main.c", output: "${workspaceFolder}/prog" });
      assert.equal(good.code, 0, good.text);
      assert.match(good.text, /^wrote prog: ELF64 PIE executable \(x86_64\), \d+ bytes\r\n$/);
      assert.equal(statSync(path.join(dir, "prog")).mode & 0o111, 0o111);
      const refused = await runTask({ binaryKind: "obj", program: "${workspaceFolder}/main.c", libraryPaths: ["/usr/lib"] });
      assert.equal(refused.code, 1);
      assert.match(refused.text, /library directories \(-L\) need the CLI backend/);
      const unsigned = await runTask({ binaryKind: "exe", program: "${workspaceFolder}/main.c", sign: "selfSigned" });
      assert.match(unsigned.text, /linux-x64 exe images are not signed/);
      assert.equal(existsSync(path.join(dir, "main")), false);
    },
  ],
];
