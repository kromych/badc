// End-to-end test suite for the badc VS Code extension.
// Runs directly under Node.js with zero external npm dependencies against the
// built playground WASM module (`playground/site/badc_playground.wasm`).
//   node vscode/test/run_tests.mjs
import assert from "node:assert/strict";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import os from "node:os";
import path from "node:path";
import { PassThrough } from "node:stream";
import { fileURLToPath } from "node:url";

import { buildNativeCliArgs, parseCliDiagnostics, runNativeCliBuild } from "../src/builder.mjs";
import { composeFlags, expandPathVariables, prependCompilerFlags } from "../src/config.mjs";
import { attachDapStreams } from "../src/dapServer.mjs";
import { BadcDapSession } from "../src/dapSession.mjs";
import { BadcExplainCodeActionProvider } from "../src/diagnostics.mjs";
import { buildLineMapIndex, lookupOutputLines } from "../src/inspectViews.mjs";
import { activate, deactivate } from "../src/main.mjs";
import { collectProject, findEntryPoints } from "../src/projectCollector.mjs";
import { loadRuntimeModules } from "../src/runtimePaths.mjs";
import { encodeSemanticTokens } from "../src/semanticTokens.mjs";
import { TRAINER_LESSONS } from "../src/trainer.mjs";
import { BadcWasmClient } from "../src/wasmClient.mjs";

const TEST_DIR = path.dirname(fileURLToPath(import.meta.url));
const EXT_ROOT = path.resolve(TEST_DIR, "..");

const tmpDirs = [];
function makeTempDir(prefix = "badc-vscode-test-") {
  const dir = mkdtempSync(path.join(os.tmpdir(), prefix));
  tmpDirs.push(dir);
  return dir;
}

function stripHtmlAndUnescape(html) {
  return html
    .replace(/<[^>]+>/g, "")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&");
}

// ---------------------------------------------------------------------------
// 1. Manifest, TextMate grammars, language configs, snippets, problemMatcher
// ---------------------------------------------------------------------------
function testManifestAndGrammars() {
  const pkg = JSON.parse(readFileSync(path.join(EXT_ROOT, "package.json"), "utf8"));
  assert.equal(pkg.name, "badc-vscode");
  assert.ok(existsSync(path.join(EXT_ROOT, pkg.main)));
  assert.ok(existsSync(path.join(EXT_ROOT, pkg.icon)));

  const c = pkg.contributes;
  assert.equal(c.languages.length, 5);
  assert.equal(c.grammars.length, 5);
  assert.equal(c.snippets.length, 4);

  for (const lang of c.languages) {
    const cfg = JSON.parse(readFileSync(path.join(EXT_ROOT, lang.configuration), "utf8"));
    assert.ok(cfg.comments, `${lang.id} configuration has comments`);
  }
  for (const g of c.grammars) {
    const tm = JSON.parse(readFileSync(path.join(EXT_ROOT, g.path), "utf8"));
    assert.equal(tm.scopeName, g.scopeName);
    assert.ok(Array.isArray(tm.patterns) && tm.patterns.length > 0);
  }
  for (const s of c.snippets) {
    const snip = JSON.parse(readFileSync(path.join(EXT_ROOT, s.path), "utf8"));
    assert.ok(Object.keys(snip).length > 0);
  }
  assert.equal(c.walkthroughs.length, 1);
  assert.equal(c.walkthroughs[0].steps.length, 5);
  for (const step of c.walkthroughs[0].steps) {
    assert.ok(existsSync(path.join(EXT_ROOT, step.media.markdown)), `missing ${step.media.markdown}`);
  }

  const cmdIds = new Set(c.commands.map((x) => x.command));
  const submenuIds = new Set((c.submenus || []).map((x) => x.id));
  for (const [menuName, entries] of Object.entries(c.menus)) {
    for (const item of entries) {
      if (item.command) assert.ok(cmdIds.has(item.command), `unknown command ${item.command} in menu ${menuName}`);
      if (item.submenu) assert.ok(submenuIds.has(item.submenu), `unknown submenu ${item.submenu}`);
    }
  }
  for (const kb of c.keybindings) {
    assert.ok(cmdIds.has(kb.command), `unknown keybinding command ${kb.command}`);
  }

  // Verify $badc problemMatcher matches real badc diagnostics.
  const pm = c.problemMatchers.find((m) => m.name === "badc");
  const re = new RegExp(pm.pattern.regexp);
  const m1 = re.exec("unit.c:3: warning: unused variable `x` [B2001] [-Wunused-variable]");
  assert.ok(m1);
  assert.equal(m1[1], "unit.c");
  assert.equal(m1[2], "3");
  assert.equal(m1[3], "warning");
  assert.equal(m1[5], "B2001");

  assert.equal(composeFlags("-Wall", true), "-O -Wall");
  assert.equal(composeFlags("-Wall", false), "-O0 -Wall");
  assert.equal(composeFlags("-O -Wall", false), "-O0 -Wall");
  assert.equal(composeFlags("-O0 -Wall", true), "-O -Wall");
  console.log("1. Manifest, grammars, configs, snippets, problemMatcher: ok");
}

// ---------------------------------------------------------------------------
// 2. Shared highlight.js tokenizeCode + semantic token encoder
// ---------------------------------------------------------------------------
async function testHighlighterAndSemanticTokens(runtime) {
  const { highlightCode, tokenizeCode, langForFilename } = runtime.highlight;
  assert.equal(langForFilename("foo.m2"), "modula2");
  assert.equal(langForFilename("foo.mi"), "modula2");
  assert.equal(langForFilename("foo.ha"), "hare");
  assert.equal(langForFilename("foo.c3i"), "c3");
  assert.equal(langForFilename("foo.S"), "asm");

  // Nested comments in Modula-2
  const m2 = "(* outer (* inner *) still comment *)\nMODULE M;\n<* LINK \"m\" *>\nVAR x: INTEGER;\nBEGIN\n  x := 0FFH;\nEND M.\n";
  const m2Tokens = tokenizeCode(m2, "modula2");
  assert.equal(m2Tokens[0].kind, "cmt");
  assert.equal(m2.slice(m2Tokens[0].start, m2Tokens[0].end), "(* outer (* inner *) still comment *)");
  assert.ok(m2Tokens.some((t) => t.kind === "pp" && m2.slice(t.start, t.end) === '<* LINK "m" *>'));
  assert.ok(m2Tokens.some((t) => t.kind === "num" && m2.slice(t.start, t.end) === "0FFH"));
  assert.equal(stripHtmlAndUnescape(highlightCode(m2, "modula2")), `${m2} `);

  // Hare: @symbol decorator, size(...) keyword vs size type, raw backtick string
  const ha = '@symbol("puts") fn puts(s: *const u8) int;\nlet n: size = size(int);\nlet r = `line1\nline2`;\n';
  const haTokens = tokenizeCode(ha, "hare");
  assert.ok(haTokens.some((t) => t.kind === "pp" && ha.slice(t.start, t.end) === "@symbol"));
  const sizeTokens = haTokens.filter((t) => ha.slice(t.start, t.end) === "size");
  assert.deepEqual(sizeTokens.map((t) => t.kind), ["type", "kw"]);
  assert.equal(stripHtmlAndUnescape(highlightCode(ha, "hare")), `${ha} `);

  // C3: nested /* /* */ */, doc contract <* @require *>, $if, @inline, b64'...'
  const c3 = "/* a /* b */ c */\n<* @require n > 0 *>\nfn int f(int n) @inline {\n  $if env::LINUX:\n  return 1;\n  $endif\n}\n";
  const c3Tokens = tokenizeCode(c3, "c3");
  assert.equal(c3Tokens[0].kind, "cmt");
  assert.equal(c3.slice(c3Tokens[0].start, c3Tokens[0].end), "/* a /* b */ c */");
  assert.ok(c3Tokens.some((t) => t.kind === "pp" && c3.slice(t.start, t.end) === "@inline"));
  assert.ok(c3Tokens.some((t) => t.kind === "pp" && c3.slice(t.start, t.end) === "$if"));
  assert.equal(stripHtmlAndUnescape(highlightCode(c3, "c3")), `${c3} `);

  // Assembly: x86 %reg + AArch64 reg + #imm vs #comment + label + mnemonic
  const asm = "# full line comment\n.globl foo\nfoo:\n  add x0, x1, #42 ; trailing\n  movq $7, %rax\n";
  const asmTokens = tokenizeCode(asm, "asm");
  assert.equal(asmTokens[0].kind, "cmt");
  assert.ok(asmTokens.some((t) => t.kind === "pp" && asm.slice(t.start, t.end) === ".globl"));
  assert.ok(asmTokens.some((t) => t.kind === "fn" && asm.slice(t.start, t.end) === "foo:"));
  assert.ok(asmTokens.some((t) => t.kind === "kw" && asm.slice(t.start, t.end) === "add"));
  assert.ok(asmTokens.some((t) => t.kind === "type" && asm.slice(t.start, t.end) === "x0"));
  assert.ok(asmTokens.some((t) => t.kind === "num" && asm.slice(t.start, t.end) === "#42"));
  assert.ok(asmTokens.some((t) => t.kind === "type" && asm.slice(t.start, t.end) === "%rax"));

  // Semantic tokens split multi-line tokens cleanly and maintain monotonic delta encoding.
  const multi = "(* line1\n   line2\n   line3 *)\nMODULE X;\nEND X.\n";
  const encoded = encodeSemanticTokens(multi, "modula2", tokenizeCode);
  assert.equal(encoded.length % 5, 0);
  let curLine = 0;
  let curCol = 0;
  let commentLineCount = 0;
  for (let i = 0; i < encoded.length; i += 5) {
    const [dLine, dCol, len, typeIdx] = encoded.subarray(i, i + 5);
    assert.ok(dLine >= 0 && len > 0);
    curLine += dLine;
    curCol = dLine === 0 ? curCol + dCol : dCol;
    assert.ok(curCol >= 0);
    if (typeIdx === 0) commentLineCount++;
  }
  assert.equal(commentLineCount, 3, "3-line comment split into 3 single-line semantic tokens");

  // Verify highlightCode preserves text verbatim on all playground starter sources.
  for (const [lang, src] of Object.entries(runtime.starters.LANGUAGE_STARTERS)) {
    const html = highlightCode(src, lang);
    assert.equal(stripHtmlAndUnescape(html), src.endsWith("\n") ? `${src} ` : src);
  }
  console.log("2. Shared highlight.js tokenizeCode & semantic token encoder: ok");
}

// ---------------------------------------------------------------------------
// 3. Project collector & CodeLens entry point detection
// ---------------------------------------------------------------------------
function testProjectCollector() {
  const dir = makeTempDir();
  mkdirSync(path.join(dir, "inc"), { recursive: true });
  mkdirSync(path.join(dir, ".git"), { recursive: true });
  writeFileSync(path.join(dir, "main.c"), '#include "inc/defs.h"\nint helper(void);\nint main(void) { return helper() + VAL; }\n');
  writeFileSync(path.join(dir, "helper.c"), "int helper(void) { return 40; }\n");
  writeFileSync(path.join(dir, "inc", "defs.h"), "#define VAL 2\n");
  writeFileSync(path.join(dir, ".git", "ignored.c"), "int bad_syntax(;\n");

  // directory scope picks up main.c, helper.c, AND followed include inc/defs.h, ignoring .git
  const projDir = collectProject({ activeFilePath: path.join(dir, "main.c"), scope: "directory" });
  const namesDir = projDir.files.map((f) => f.name).sort();
  assert.deepEqual(namesDir, ["helper.c", "inc/defs.h", "main.c"]);

  // singleFile scope still follows local #include "inc/defs.h"
  const projSingle = collectProject({ activeFilePath: path.join(dir, "main.c"), scope: "singleFile" });
  assert.deepEqual(projSingle.files.map((f) => f.name).sort(), ["inc/defs.h", "main.c"]);

  // Dirty buffer overrides on-disk content without saving
  const dirty = new Map([[path.join(dir, "helper.c"), "int helper(void) { return 99; }\n"]]);
  const projDirty = collectProject({
    activeFilePath: path.join(dir, "main.c"),
    scope: "directory",
    dirtyBuffers: dirty,
  });
  assert.equal(projDirty.files.find((f) => f.name === "helper.c").content, "int helper(void) { return 99; }\n");

  // External `-I` includePaths (both angle-bracket <...> and transitive includes)
  const extIncDir = makeTempDir("badc-ext-inc-");
  writeFileSync(path.join(extIncDir, "ext_inner.h"), "#define EXT_MAGIC 33\n");
  writeFileSync(path.join(extIncDir, "ext_math.h"), '#include "ext_inner.h"\n#define EXT_TOTAL (EXT_MAGIC + 9)\n');
  const extSrcDir = makeTempDir("badc-ext-src-");
  const extMain = path.join(extSrcDir, "use_ext.c");
  writeFileSync(extMain, "#include <ext_math.h>\nint main(void) { return EXT_TOTAL; }\n");
  const projInc = collectProject({
    activeFilePath: extMain,
    scope: "singleFile",
    includePaths: [extIncDir],
  });
  assert.deepEqual(projInc.virtualIncludeDirs, ["__badc_inc_0"]);
  assert.ok(projInc.files.some((f) => f.name === "__badc_inc_0/ext_math.h"));
  assert.ok(projInc.files.some((f) => f.name === "__badc_inc_0/ext_inner.h"));
  assert.equal(
    expandPathVariables("${workspaceFolder}/include", { workspaceRoot: "/tmp/ws" }),
    path.resolve("/tmp/ws/include")
  );
  assert.equal(
    prependCompilerFlags("-O -Wall -- arg1", { virtualIncludeDirs: ["__badc_inc_0"], libraries: ["-lm", "pthread"] }),
    "-I __badc_inc_0 -lm -lpthread -O -Wall -- arg1"
  );

  // Entry point detection for CodeLens across C, Modula-2, Hare, C3
  assert.deepEqual(findEntryPoints("// int main(void) {}\nint main(void);\nint main(void) {\n  return 0;\n}\n", "c"), [
    { line: 2, label: "main" },
  ]);
  assert.deepEqual(findEntryPoints("(* intro *)\nMODULE Demo;\nBEGIN\nEND Demo.\n", "modula2"), [
    { line: 1, label: "MODULE Demo" },
  ]);
  assert.deepEqual(findEntryPoints("DEFINITION MODULE Stack;\nEND Stack.\n", "modula2"), []);
  assert.deepEqual(findEntryPoints("fn helper() void = {};\nexport fn main() void = {};\n", "hare"), [
    { line: 1, label: "main" },
  ]);
  assert.deepEqual(findEntryPoints("module m;\nfn int main() {\n  return 0;\n}\n", "c3"), [
    { line: 1, label: "main" },
  ]);
  console.log("3. Project collector, dirty buffers, #include discovery, CodeLens entry points: ok");
}

// ---------------------------------------------------------------------------
// 4. BadcWasmClient: check, run, >32 KiB limits, asm/ssa line maps, -E,
//    --explain, cross-target binary build & signing, cancel runaway loop
// ---------------------------------------------------------------------------
async function testWasmClient(client, runtime) {
  const { version } = await client.init();
  assert.match(version, /badc/);

  // Fast `check` mode returns warnings & errors and NEVER runs guest code
  const chk = await client.run({
    mode: "check",
    flags: "-Wall --interp",
    files: [{ name: "t.c", content: '#include <stdio.h>\nint main(void) { int unused = 1; puts("NO"); return 0; }\n' }],
    activeFile: "t.c",
  });
  assert.equal(chk.meta.ok, true);
  assert.equal(chk.meta.mode, "check");
  assert.equal(chk.stdout, "");
  assert.ok(chk.meta.diagnostics.some((d) => d.code === "B2001"));

  // >32 KiB source works in VS Code client because wasm_set_limits lifted the cap
  const bigComment = `/* ${"x".repeat(40 * 1024)} */\nint main(void) { return 7; }\n`;
  assert.ok(bigComment.length > 32 * 1024);
  const bigRun = await client.run({
    mode: "run",
    files: [{ name: "big.c", content: bigComment }],
    activeFile: "big.c",
  });
  assert.equal(bigRun.meta.ok, true);
  assert.equal(bigRun.meta.exit_code, 7);

  // Live streaming stdout across C, Modula-2, Hare, C3
  let streamed = "";
  const runC = await client.run({
    mode: "run",
    flags: "-O",
    files: [{ name: "main.c", content: '#include <stdio.h>\nint main(void){printf("hi %d\\n", 42);return 0;}\n' }],
    activeFile: "main.c",
    onStream: (fd, t) => {
      if (fd === 1) streamed += t;
    },
  });
  assert.equal(runC.meta.ok, true);
  assert.equal(streamed, "hi 42\n");

  const runM2 = await client.run({
    mode: "run",
    files: [{ name: "Hi.mod", content: 'MODULE Hi;\nFROM STextIO IMPORT WriteString, WriteLn;\nBEGIN\n  WriteString("m2-ok");\n  WriteLn\nEND Hi.\n' }],
    activeFile: "Hi.mod",
  });
  assert.equal(runM2.meta.ok, true);
  assert.equal(runM2.stdout.trim(), "m2-ok");

  // Assembly (-S) + SSA + line map lookup + Preprocess (-E) + --explain
  const asmRes = await client.run({
    mode: "asm",
    target: "linux-x64",
    flags: "-O",
    files: [{ name: "f.c", content: "int sq(int x) {\n  return x * x;\n}\n" }],
    activeFile: "f.c",
  });
  assert.equal(asmRes.meta.ok, true);
  assert.ok(asmRes.meta.asm.length > 10);
  assert.ok(asmRes.meta.asm_line_map && asmRes.meta.asm_line_map.rows.length > 0);
  const idx = buildLineMapIndex(asmRes.meta.asm_line_map);
  assert.ok(lookupOutputLines(idx, "f.c", 2).length > 0);

  const ssaRes = await client.run({
    mode: "ssa",
    target: "macos-aarch64",
    flags: "-O",
    files: [{ name: "f.c", content: "int sq(int x) {\n  return x * x;\n}\n" }],
    activeFile: "f.c",
  });
  assert.equal(ssaRes.meta.ok, true);
  assert.ok(ssaRes.meta.ssa.includes("fn "));
  assert.ok(ssaRes.meta.ssa_line_map && ssaRes.meta.ssa_line_map.rows.length > 0);

  const ppRes = await client.run({
    mode: "pp",
    files: [{ name: "f.c", content: "#define K 123\nint v = K;\n" }],
    activeFile: "f.c",
  });
  assert.equal(ppRes.meta.ok, true);
  assert.match(ppRes.meta.pp, /int v = 123;/);

  const expRes = await client.run({
    mode: "run",
    flags: "--explain B2001",
    source: "",
  });
  assert.equal(expRes.meta.ok, true);
  assert.match(expRes.meta.stdout, /B2001|unused-variable/);

  // Cross-platform native binary build (ELF, Mach-O + CMS sign, PE + Authenticode sign)
  const simpleC = [{ name: "main.c", content: "int main(void) { return 0; }\n" }];
  const elf = await client.run({ mode: "build", target: "linux-x64", binaryKind: "exe", files: simpleC, activeFile: "main.c" });
  assert.equal(elf.meta.ok, true);
  assert.equal(elf.binary[0], 0x7f);
  assert.equal(elf.binary[1], 0x45); // 'E'

  const macho = await client.run({ mode: "build", target: "macos-aarch64", binaryKind: "exe", files: simpleC, activeFile: "main.c" });
  assert.equal(macho.meta.ok, true);
  const identity = await runtime.sign.generateSelfSignedIdentity("badc Test Cert");
  const signedMachO = await runtime.sign.signBinary(macho.binary, "macos-aarch64", "exe", identity, "main");
  assert.ok(signedMachO.bytes.length >= macho.binary.length);
  assert.match(signedMachO.summary, /Mach-O CMS/);

  const pe = await client.run({ mode: "build", target: "windows-x64", binaryKind: "exe", files: simpleC, activeFile: "main.c" });
  assert.equal(pe.meta.ok, true);
  assert.equal(pe.binary[0], 0x4d); // 'M'
  assert.equal(pe.binary[1], 0x5a); // 'Z'
  const signedPe = await runtime.sign.signBinary(pe.binary, "windows-x64", "exe", identity, "main.exe");
  assert.ok(signedPe.bytes.length > pe.binary.length);
  assert.match(signedPe.summary, /PE Authenticode/);

  // Canceling an infinite loop terminates cleanly and worker respawns for the next request
  const spinPromise = client.run({
    mode: "run",
    files: [{ name: "spin.c", content: "int main(void) { volatile int k = 0; while (1) k++; return k; }\n" }],
    activeFile: "spin.c",
    timeoutMs: 10000,
  });
  await new Promise((r) => setTimeout(r, 80));
  await client.cancelActive("test stop");
  await assert.rejects(spinPromise, /test stop/);

  const afterCancel = await client.run({
    mode: "run",
    files: [{ name: "ok.c", content: "int main(void) { return 11; }\n" }],
    activeFile: "ok.c",
  });
  assert.equal(afterCancel.meta.ok, true);
  assert.equal(afterCancel.meta.exit_code, 11);

  // Virtual `-I` include path works end-to-end in WASM run & build!
  const incDir = makeTempDir("badc-wasm-inc-");
  writeFileSync(path.join(incDir, "inner.h"), "#define INNER_VAL 19\n");
  writeFileSync(path.join(incDir, "outer.h"), '#include "inner.h"\n#define OUTER_VAL (INNER_VAL + 23)\n');
  const srcDir = makeTempDir("badc-wasm-src-");
  const srcPath = path.join(srcDir, "app.c");
  writeFileSync(srcPath, "#include <outer.h>\nint main(void) { return OUTER_VAL; }\n");
  const incProj = collectProject({ activeFilePath: srcPath, scope: "singleFile", includePaths: [incDir] });
  const incFlags = prependCompilerFlags("-O", { virtualIncludeDirs: incProj.virtualIncludeDirs });
  const incRun = await client.run({
    mode: "run",
    flags: incFlags,
    files: incProj.files,
    activeFile: incProj.activeFile,
  });
  assert.equal(incRun.meta.ok, true, incRun.meta.error);
  assert.equal(incRun.meta.exit_code, 42);

  // Native CLI argument construction, diagnostic parsing, and spawn execution
  const cliArgs = buildNativeCliArgs({
    target: "linux-x64",
    binaryKind: "shared",
    flags: "-O -Wall",
    includePaths: ["/opt/inc1", "/opt/inc2"],
    libraryPaths: ["/opt/lib1"],
    libraries: ["m", "-lpthread"],
    inputFiles: ["a.c", "b.c"],
    outputPath: "/tmp/libdemo.so",
  });
  assert.deepEqual(cliArgs, [
    "--target=linux-x64",
    "--shared",
    "-I", "/opt/inc1",
    "-I", "/opt/inc2",
    "-L", "/opt/lib1",
    "-O",
    "-Wall",
    "a.c",
    "b.c",
    "-lm",
    "-lpthread",
    "-o", "/tmp/libdemo.so",
  ]);

  const parsedDiags = parseCliDiagnostics(
    "main.c:4: warning: unused variable `k` [B2001] [-Wunused-variable]\nmain.c:9: error: undeclared [B2020] [syntax]\n"
  );
  assert.equal(parsedDiags.length, 2);
  assert.equal(parsedDiags[0].code, "B2001");
  assert.equal(parsedDiags[0].name, "unused-variable");
  assert.equal(parsedDiags[1].severity, "error");

  // Fake CLI script verifies real process spawn, -I/-L/-l delivery, and output read
  const cliDir = makeTempDir("badc-cli-stub-");
  const stubCli = path.join(cliDir, "fake-badc.mjs");
  const stubOut = path.join(cliDir, "out.bin");
  writeFileSync(
    stubCli,
    `#!${process.execPath}\n` +
      'import { writeFileSync } from "node:fs";\n' +
      "const args = process.argv.slice(2);\n" +
      'const oIdx = args.indexOf("-o");\n' +
      'writeFileSync(args[oIdx + 1], JSON.stringify(args));\n' +
      'process.stderr.write("stub.c:2: warning: stub warn [B2001] [-Wunused-variable]\\n");\n'
  );
  chmodSync(stubCli, 0o755);
  const cliRes = await runNativeCliBuild({
    cliPath: stubCli,
    target: "macos-aarch64",
    binaryKind: "exe",
    flags: "-O",
    includePaths: ["/inc/a"],
    libraryPaths: ["/lib/b"],
    libraries: ["z"],
    inputFiles: [srcPath],
    outputPath: stubOut,
    cwd: cliDir,
  });
  assert.equal(cliRes.ok, true, cliRes.error);
  const receivedArgs = JSON.parse(Buffer.from(cliRes.bytes).toString("utf8"));
  assert.ok(receivedArgs.includes("-I") && receivedArgs.includes("/inc/a"));
  assert.ok(receivedArgs.includes("-L") && receivedArgs.includes("/lib/b"));
  assert.ok(receivedArgs.includes("-lz"));
  assert.equal(cliRes.diagnostics[0].code, "B2001");

  const missingCli = await runNativeCliBuild({
    cliPath: "/nonexistent/badc-does-not-exist",
    inputFiles: [srcPath],
    outputPath: stubOut,
    cwd: cliDir,
  });
  assert.equal(missingCli.ok, false);
  assert.match(missingCli.error, /not found on PATH/i);

  console.log("4. BadcWasmClient + virtual -I + Native CLI builder (-I/-L/-l): ok");
}

// ---------------------------------------------------------------------------
// 5. DAP Debugger (BadcDapSession + framed stdio dapServer.mjs)
// ---------------------------------------------------------------------------
function createDapHarness(client) {
  const input = new PassThrough();
  const output = new PassThrough();
  const session = attachDapStreams({ input, output, wasmClient: client });
  const queue = [];
  let wake = null;
  let seq = 1;
  let buf = Buffer.alloc(0);

  output.on("data", (chunk) => {
    buf = Buffer.concat([buf, chunk]);
    for (;;) {
      const idx = buf.indexOf("\r\n\r\n");
      if (idx < 0) return;
      const m = /Content-Length:\s*(\d+)/i.exec(buf.subarray(0, idx).toString("ascii"));
      if (!m) {
        buf = buf.subarray(idx + 4);
        continue;
      }
      const len = Number(m[1]);
      if (buf.length < idx + 4 + len) return;
      const msg = JSON.parse(buf.subarray(idx + 4, idx + 4 + len).toString("utf8"));
      buf = buf.subarray(idx + 4 + len);
      queue.push(msg);
      if (wake) wake();
    }
  });

  const send = (command, args = {}) => {
    const id = seq++;
    const payload = JSON.stringify({ seq: id, type: "request", command, arguments: args });
    input.write(`Content-Length: ${Buffer.byteLength(payload, "utf8")}\r\n\r\n${payload}`);
    return id;
  };

  const waitFor = async (pred, label, ms = 15000) => {
    const deadline = Date.now() + ms;
    for (;;) {
      const at = queue.findIndex(pred);
      if (at >= 0) return queue.splice(at, 1)[0];
      const left = deadline - Date.now();
      if (left <= 0) throw new Error(`DAP timeout waiting for ${label}; queued=${JSON.stringify(queue)}`);
      await new Promise((resolve) => {
        const t = setTimeout(resolve, left);
        wake = () => {
          clearTimeout(t);
          resolve();
        };
      });
      wake = null;
    }
  };

  const req = async (command, args = {}) => {
    const id = send(command, args);
    return await waitFor((m) => m.type === "response" && m.request_seq === id, `response:${command}`);
  };

  const event = (name) => waitFor((m) => m.type === "event" && m.event === name, `event:${name}`);

  const drainStdout = () => {
    let out = "";
    for (let i = queue.length - 1; i >= 0; i--) {
      if (queue[i].type === "event" && queue[i].event === "output" && queue[i].body.category === "stdout") {
        out = queue.splice(i, 1)[0].body.output + out;
      }
    }
    return out;
  };

  return { session, req, event, drainStdout, close: () => session.dispose() };
}

async function testDapDebugger(client) {
  // 5a. Framed stdio DAP: C breakpoints, breakpointLocations, stack, scopes,
  //     lazy pointer expand, evaluate (p->val, *p, &ans, g_total), stepping, stdout
  {
    const dir = makeTempDir();
    const mainPath = path.join(dir, "main.c");
    writeFileSync(
      mainPath,
      [
        "#include <stdio.h>",
        "struct Node { int val; struct Node *next; };",
        "int g_total = 0;",
        "int sum_list(struct Node *p) {",
        "    if (!p) return 0;",
        "    int sub = sum_list(p->next);",
        "    g_total += p->val;",
        "    return p->val + sub;",
        "}",
        "int main(void) {",
        "    struct Node b = { 30, 0 };",
        "    struct Node a = { 12, &b };",
        "    int ans = sum_list(&a);",
        '    printf("ans=%d\\n", ans);',
        "    return 0;",
        "}",
        "",
      ].join("\n")
    );

    const dap = createDapHarness(client);
    const init = await dap.req("initialize", { adapterID: "badc" });
    assert.equal(init.success, true);
    assert.equal(init.body.supportsBreakpointLocationsRequest, true);
    assert.equal(init.body.supportsEvaluateForHovers, true);

    const launch = await dap.req("launch", { program: mainPath, stopOnEntry: false });
    assert.equal(launch.success, true);
    await dap.event("initialized");

    const locs = await dap.req("breakpointLocations", { source: { path: mainPath }, line: 4, endLine: 9 });
    assert.equal(locs.success, true);
    assert.ok(locs.body.breakpoints.some((b) => b.line === 7));

    // Line 7 is executable; line 99 is past EOF (unverified)
    const bps = await dap.req("setBreakpoints", {
      source: { path: mainPath },
      breakpoints: [{ line: 7 }, { line: 99 }],
    });
    assert.equal(bps.success, true);
    assert.equal(bps.body.breakpoints[0].verified, true);
    assert.equal(bps.body.breakpoints[0].line, 7);
    assert.equal(bps.body.breakpoints[1].verified, false);

    assert.equal((await dap.req("configurationDone")).success, true);
    const stopped = await dap.event("stopped");
    assert.equal(stopped.body.reason, "breakpoint");

    const threads = await dap.req("threads");
    assert.equal(threads.body.threads[0].id, 1);

    const stack = await dap.req("stackTrace", { threadId: 1 });
    assert.equal(stack.body.stackFrames.length, 3);
    assert.equal(stack.body.stackFrames[0].name, "sum_list");
    assert.equal(stack.body.stackFrames[0].line, 7);
    assert.equal(stack.body.stackFrames[0].source.path, mainPath);

    // Inspect frame #0 scopes & lazy-expand `p`
    const scopes = await dap.req("scopes", { frameId: stack.body.stackFrames[0].id });
    const paramsScope = scopes.body.scopes.find((s) => s.name === "Parameters");
    assert.ok(paramsScope);
    const paramVars = await dap.req("variables", { variablesReference: paramsScope.variablesReference });
    const pVar = paramVars.body.variables.find((v) => v.name === "p");
    assert.ok(pVar && pVar.variablesReference > 0);
    const pKids = await dap.req("variables", { variablesReference: pVar.variablesReference });
    assert.equal(pKids.body.variables.find((v) => v.name === "val").value, "30");

    // Evaluate hover/watch expressions in frame #0 and caller frame #1
    const evalVal0 = await dap.req("evaluate", { expression: "p->val", frameId: stack.body.stackFrames[0].id });
    assert.equal(evalVal0.success, true);
    assert.equal(evalVal0.body.result, "30");

    const evalVal1 = await dap.req("evaluate", { expression: "p->val", frameId: stack.body.stackFrames[1].id });
    assert.equal(evalVal1.body.result, "12");

    const evalNext = await dap.req("evaluate", { expression: "p->next->val", frameId: stack.body.stackFrames[1].id });
    assert.equal(evalNext.body.result, "30");

    const evalAddr = await dap.req("evaluate", { expression: "&g_total", frameId: stack.body.stackFrames[0].id });
    assert.match(evalAddr.body.result, /^0x[0-9a-f]+$/);

    // Step Over line 7 -> g_total becomes 30
    assert.equal((await dap.req("next", { threadId: 1 })).success, true);
    const stepped = await dap.event("stopped");
    assert.equal(stepped.body.reason, "step");
    const evalGlobal = await dap.req("evaluate", { expression: "g_total", frameId: 1 });
    assert.equal(evalGlobal.body.result, "30");

    // Clear breakpoints and continue to exit
    await dap.req("setBreakpoints", { source: { path: mainPath }, breakpoints: [] });
    await dap.req("continue", { threadId: 1 });
    const exited = await dap.event("exited");
    assert.equal(exited.body.exitCode, 0);
    await dap.event("terminated");
    assert.equal(dap.drainStdout(), "ans=42\n");
    await dap.close();
  }

  // 5b. Post-mortem fault inspection (--track-pointers use-after-free)
  {
    const dir = makeTempDir();
    const uafPath = path.join(dir, "uaf.c");
    writeFileSync(
      uafPath,
      "#include <stdlib.h>\nint boom(int n) {\n  int *p = malloc(sizeof(int));\n  *p = n;\n  free(p);\n  return *p;\n}\nint main(void) { return boom(77); }\n"
    );
    const dap = createDapHarness(client);
    await dap.req("initialize");
    await dap.req("launch", { program: uafPath, trackPointers: true });
    await dap.event("initialized");
    await dap.req("configurationDone");
    const stopped = await dap.event("stopped");
    assert.equal(stopped.body.reason, "exception");
    const exc = await dap.req("exceptionInfo", { threadId: 1 });
    assert.match(exc.body.description, /use-after-free/i);
    const evalN = await dap.req("evaluate", { expression: "n", frameId: 1 });
    assert.equal(evalN.body.result, "77");
    await dap.req("disconnect");
    await dap.close();
  }

  // 5c. Multi-language DAP: Modula-2, Hare, C3
  {
    const dir = makeTempDir();
    const m2Path = path.join(dir, "Main.mod");
    writeFileSync(
      m2Path,
      "MODULE Main;\nVAR r: INTEGER;\nPROCEDURE P(x: INTEGER): INTEGER;\nVAR tmp: INTEGER;\nBEGIN\n  tmp := x + r;\n  RETURN tmp\nEND P;\nBEGIN\n  r := 2;\n  r := P(10)\nEND Main.\n"
    );
    const dapM2 = createDapHarness(client);
    await dapM2.req("initialize");
    await dapM2.req("launch", { program: m2Path, projectScope: "singleFile" });
    await dapM2.event("initialized");
    await dapM2.req("setBreakpoints", { source: { path: m2Path }, breakpoints: [{ line: 7 }] });
    await dapM2.req("configurationDone");
    assert.equal((await dapM2.event("stopped")).body.reason, "breakpoint");
    assert.equal((await dapM2.req("evaluate", { expression: "tmp", frameId: 1 })).body.result, "12");
    assert.equal((await dapM2.req("evaluate", { expression: "Main.r", frameId: 1 })).body.result, "2");
    await dapM2.req("continue", { threadId: 1 });
    assert.equal((await dapM2.event("exited")).body.exitCode, 0);
    await dapM2.close();

    const c3Path = path.join(dir, "main.c3");
    writeFileSync(
      c3Path,
      "module main;\nint g_bias = 5;\nfn int inc(int x) {\n  int y = x + g_bias;\n  return y;\n}\nfn int main() { return inc(37); }\n"
    );
    const dapC3 = createDapHarness(client);
    await dapC3.req("initialize");
    await dapC3.req("launch", { program: c3Path, projectScope: "singleFile" });
    await dapC3.event("initialized");
    await dapC3.req("setBreakpoints", { source: { path: c3Path }, breakpoints: [{ line: 5 }] });
    await dapC3.req("configurationDone");
    assert.equal((await dapC3.event("stopped")).body.reason, "breakpoint");
    assert.equal((await dapC3.req("evaluate", { expression: "y", frameId: 1 })).body.result, "42");
    assert.equal((await dapC3.req("evaluate", { expression: "main::g_bias", frameId: 1 })).body.result, "5");
    await dapC3.req("continue", { threadId: 1 });
    assert.equal((await dapC3.event("exited")).body.exitCode, 42);
    await dapC3.close();

    const haPath = path.join(dir, "main.ha");
    writeFileSync(
      haPath,
      "let g_scale: int = 3;\nfn mul(n: int) int = {\n\tlet out = n * g_scale;\n\treturn out;\n};\nexport fn main() void = {\n\tlet v = mul(5);\n\tg_scale = v;\n};\n"
    );
    const dapHa = createDapHarness(client);
    await dapHa.req("initialize");
    await dapHa.req("launch", { program: haPath, projectScope: "singleFile" });
    await dapHa.event("initialized");
    await dapHa.req("setBreakpoints", { source: { path: haPath }, breakpoints: [{ line: 4 }] });
    await dapHa.req("configurationDone");
    assert.equal((await dapHa.event("stopped")).body.reason, "breakpoint");
    assert.equal((await dapHa.req("evaluate", { expression: "out", frameId: 1 })).body.result, "15");
    await dapHa.req("continue", { threadId: 1 });
    assert.equal((await dapHa.event("exited")).body.exitCode, 0);
    await dapHa.close();
  }

  // 5d. Multi-file C stepping across files (stepIn -> math.c, stepOut -> main.c)
  {
    const dir = makeTempDir();
    const mainPath = path.join(dir, "main.c");
    const mathPath = path.join(dir, "math.c");
    writeFileSync(mainPath, "int triple(int x);\nint main(void) {\n  int v = triple(7);\n  return v;\n}\n");
    writeFileSync(mathPath, "int triple(int x) {\n  int y = x * 3;\n  return y;\n}\n");

    const dap = createDapHarness(client);
    await dap.req("initialize");
    await dap.req("launch", { program: mainPath, stopOnEntry: true });
    await dap.event("initialized");
    await dap.req("configurationDone");
    assert.equal((await dap.event("stopped")).body.reason, "entry");

    await dap.req("stepIn", { threadId: 1 });
    assert.equal((await dap.event("stopped")).body.reason, "step");
    const st1 = await dap.req("stackTrace", { threadId: 1 });
    assert.equal(st1.body.stackFrames[0].name, "triple");
    assert.equal(st1.body.stackFrames[0].source.path, mathPath);
    assert.equal((await dap.req("evaluate", { expression: "x", frameId: 1 })).body.result, "7");

    await dap.req("stepOut", { threadId: 1 });
    assert.equal((await dap.event("stopped")).body.reason, "step");
    const st2 = await dap.req("stackTrace", { threadId: 1 });
    assert.equal(st2.body.stackFrames[0].source.path, mainPath);

    await dap.req("continue", { threadId: 1 });
    assert.equal((await dap.event("exited")).body.exitCode, 21);
    await dap.close();
  }

  // 5e. Infinite loop pause & terminate
  {
    const dir = makeTempDir();
    const spinPath = path.join(dir, "spin.c");
    writeFileSync(spinPath, "int main(void) {\n  volatile int k = 0;\n  while (1) { k++; }\n}\n");
    const dap = createDapHarness(client);
    await dap.req("initialize");
    await dap.req("launch", { program: spinPath });
    await dap.event("initialized");
    await dap.req("configurationDone");
    await new Promise((r) => setTimeout(r, 80));
    await dap.req("pause", { threadId: 1 });
    const stopped = await dap.event("stopped");
    assert.equal(stopped.body.reason, "pause");
    const kVal = await dap.req("evaluate", { expression: "k", frameId: 1 });
    assert.ok(Number(kVal.body.result) > 0);
    await dap.req("terminate");
    await dap.close();
  }
  console.log("5. DAP debugger & stdio server (C, M2, C3, Hare, expand, evaluate, fault, pause): ok");
}

// ---------------------------------------------------------------------------
// 6. Full VS Code extension activation & commands with mock VS Code API
// ---------------------------------------------------------------------------
function createMockVscode(workspaceDir) {
  const commands = new Map();
  const contentProviders = new Map();
  const diagCollections = [];
  const terminals = [];
  const infoMessages = [];
  const clipboard = { text: "" };
  const quickPickQueue = [];
  const openDialogQueue = [];
  const saveDialogQueue = [];
  const visibleEditors = [];
  const openDocs = new Map();

  class EventEmitter {
    constructor() {
      this._listeners = new Set();
      this.event = (fn) => {
        this._listeners.add(fn);
        return { dispose: () => this._listeners.delete(fn) };
      };
    }
    fire(v) {
      for (const fn of [...this._listeners]) fn(v);
    }
    dispose() {
      this._listeners.clear();
    }
  }

  class Uri {
    constructor(scheme, fsPath, raw) {
      this.scheme = scheme;
      this.fsPath = fsPath;
      this._raw = raw;
    }
    toString() {
      return this._raw || `${this.scheme}://${this.fsPath}`;
    }
    static file(p) {
      return new Uri("file", path.resolve(p), `file://${path.resolve(p)}`);
    }
    static parse(str) {
      const idx = str.indexOf(":");
      const scheme = idx >= 0 ? str.slice(0, idx) : "file";
      return new Uri(scheme, str.slice(idx + 1), str);
    }
  }

  class Range {
    constructor(sl, sc, el, ec) {
      this.start = { line: sl, character: sc };
      this.end = { line: el, character: ec };
    }
  }

  class Diagnostic {
    constructor(range, message, severity) {
      this.range = range;
      this.message = message;
      this.severity = severity;
    }
  }

  class CodeLens {
    constructor(range, command) {
      this.range = range;
      this.command = command;
    }
  }

  class CodeAction {
    constructor(title, kind) {
      this.title = title;
      this.kind = kind;
    }
  }

  class SemanticTokensLegend {
    constructor(types, modifiers) {
      this.tokenTypes = types;
      this.tokenModifiers = modifiers;
    }
  }

  class SemanticTokens {
    constructor(data) {
      this.data = data;
    }
  }

  class ThemeColor {
    constructor(id) {
      this.id = id;
    }
  }

  class DebugAdapterInlineImplementation {
    constructor(impl) {
      this.implementation = impl;
    }
  }

  class CustomExecution {
    constructor(cb) {
      this.callback = cb;
    }
  }

  class Task {
    constructor(definition, scope, name, source, execution, problemMatchers) {
      this.definition = definition;
      this.scope = scope;
      this.name = name;
      this.source = source;
      this.execution = execution;
      this.problemMatchers = problemMatchers;
    }
  }

  function makeDoc(uri, text, languageId) {
    const lines = text.split(/\r?\n/);
    return {
      uri,
      fileName: uri.fsPath,
      languageId,
      lineCount: lines.length,
      getText: () => text,
      lineAt: (i) => ({ text: lines[i] || "" }),
    };
  }

  function makeEditor(doc) {
    const decorations = new Map();
    return {
      document: doc,
      selection: { active: { line: 0, character: 0 } },
      decorations,
      setDecorations(type, ranges) {
        decorations.set(type, ranges);
      },
      revealRange() {},
    };
  }

  const selectionEmitter = new EventEmitter();
  const activeEditorEmitter = new EventEmitter();
  const saveEmitter = new EventEmitter();
  const changeEmitter = new EventEmitter();
  const closeEmitter = new EventEmitter();
  const configEmitter = new EventEmitter();

  const settingsValues = {
    target: "linux-x64",
    flags: "-Wall",
    optimize: true,
    projectScope: "directory",
    "diagnostics.mode": "onSave",
    runTimeoutSeconds: 10,
    "codeLens.enable": true,
    "semanticHighlighting.enable": true,
    "semanticHighlighting.includeC": false,
    "limits.maxSourceKiB": 4096,
    "limits.maxProjectFiles": 256,
    "native.backend": "auto",
    "native.cliPath": "badc",
    "native.includePaths": [],
    "native.libraryPaths": [],
    "native.libraries": [],
    showWelcomeOnInstall: true,
  };
  const globalStateStore = new Map();
  const inputBoxQueue = [];
  const infoMessageQueue = [];

  let activeTextEditor = null;
  const statusItems = [];

  class Position {
    constructor(line, character) {
      this.line = line;
      this.character = character;
    }
  }

  class Selection {
    constructor(anchor, active) {
      this.anchor = anchor;
      this.active = active;
    }
  }

  const vscode = {
    EventEmitter,
    Uri,
    Range,
    Position,
    Selection,
    Diagnostic,
    CodeLens,
    CodeAction,
    CodeActionKind: { QuickFix: "quickfix" },
    ConfigurationTarget: { Global: 1, Workspace: 2 },
    DiagnosticSeverity: { Error: 0, Warning: 1, Information: 2, Hint: 3 },
    SemanticTokensLegend,
    SemanticTokens,
    ThemeColor,
    DebugAdapterInlineImplementation,
    CustomExecution,
    Task,
    TaskScope: { Workspace: 2 },
    TaskGroup: { Build: "build" },
    StatusBarAlignment: { Left: 1, Right: 2 },
    ViewColumn: { Beside: -2 },
    TextEditorRevealType: { InCenterIfOutsideViewport: 2 },
    OverviewRulerLane: { Center: 2 },
    env: {
      clipboard: {
        async writeText(t) {
          clipboard.text = t;
        },
      },
      async openExternal() {},
    },
    commands: {
      registerCommand(id, fn) {
        commands.set(id, fn);
        return { dispose: () => commands.delete(id) };
      },
      async executeCommand(id, ...args) {
        if (commands.has(id)) return await commands.get(id)(...args);
        return undefined;
      },
    },
    languages: {
      createDiagnosticCollection(name) {
        const entries = new Map();
        const col = {
          name,
          entries,
          set(uri, list) {
            entries.set(uri.toString(), list);
          },
          delete(uri) {
            entries.delete(uri.toString());
          },
          clear() {
            entries.clear();
          },
          dispose() {
            entries.clear();
          },
        };
        diagCollections.push(col);
        return col;
      },
      registerDocumentSemanticTokensProvider() {
        return { dispose() {} };
      },
      registerCodeLensProvider() {
        return { dispose() {} };
      },
      registerCodeActionsProvider() {
        return { dispose() {} };
      },
      async setTextDocumentLanguage(doc, langId) {
        doc.languageId = langId;
        return doc;
      },
    },
    debug: {
      registerDebugConfigurationProvider() {
        return { dispose() {} };
      },
      registerDebugAdapterDescriptorFactory() {
        return { dispose() {} };
      },
      async startDebugging() {
        return true;
      },
    },
    tasks: {
      registerTaskProvider() {
        return { dispose() {} };
      },
    },
    workspace: {
      workspaceFolders: [{ uri: Uri.file(workspaceDir) }],
      get textDocuments() {
        return [...openDocs.values()];
      },
      getConfiguration() {
        return {
          get(k, def) {
            return Object.hasOwn(settingsValues, k) ? settingsValues[k] : def;
          },
          async update(k, val) {
            settingsValues[k] = val;
          },
        };
      },
      getWorkspaceFolder() {
        return { uri: Uri.file(workspaceDir) };
      },
      registerTextDocumentContentProvider(scheme, provider) {
        contentProviders.set(scheme, provider);
        return { dispose: () => contentProviders.delete(scheme) };
      },
      async openTextDocument(arg) {
        if (arg instanceof Uri || arg?.scheme) {
          const provider = contentProviders.get(arg.scheme);
          if (provider) {
            const text = await provider.provideTextDocumentContent(arg);
            const doc = makeDoc(arg, text, "plaintext");
            openDocs.set(arg.toString(), doc);
            return doc;
          }
          const text = readFileSync(arg.fsPath, "utf8");
          const ext = path.extname(arg.fsPath).toLowerCase();
          const lang = ext === ".mod" ? "badc-modula2" : ext === ".ha" ? "badc-hare" : ext === ".c3" ? "badc-c3" : "c";
          const doc = makeDoc(arg, text, lang);
          openDocs.set(arg.toString(), doc);
          return doc;
        }
        const uri = Uri.parse(`untitled:doc-${openDocs.size + 1}`);
        const doc = makeDoc(uri, arg.content || "", arg.language || "c");
        openDocs.set(uri.toString(), doc);
        return doc;
      },
      onDidSaveTextDocument: saveEmitter.event,
      onDidChangeTextDocument: changeEmitter.event,
      onDidCloseTextDocument: closeEmitter.event,
      onDidChangeConfiguration: configEmitter.event,
    },
    window: {
      get activeTextEditor() {
        return activeTextEditor;
      },
      set activeTextEditor(e) {
        activeTextEditor = e;
      },
      get visibleTextEditors() {
        return visibleEditors;
      },
      createStatusBarItem() {
        const item = { text: "", tooltip: "", command: "", visible: false, show() { this.visible = true; }, hide() { this.visible = false; }, dispose() {} };
        statusItems.push(item);
        return item;
      },
      createTerminal(opts) {
        let output = "";
        const term = {
          name: opts.name,
          pty: opts.pty,
          get output() {
            return output;
          },
          show() {},
          dispose() {},
        };
        opts.pty.onDidWrite((chunk) => {
          output += chunk;
        });
        opts.pty.open();
        terminals.push(term);
        return term;
      },
      createTextEditorDecorationType(opts) {
        return { opts, dispose() {} };
      },
      async showTextDocument(doc) {
        const ed = makeEditor(doc);
        const existingIdx = visibleEditors.findIndex((e) => e.document.uri.toString() === doc.uri.toString());
        if (existingIdx >= 0) visibleEditors[existingIdx] = ed;
        else visibleEditors.push(ed);
        return ed;
      },
      async showQuickPick(items) {
        const picker = quickPickQueue.shift();
        return picker ? picker(items) : items[0];
      },
      async showInputBox(opts) {
        if (inputBoxQueue.length > 0) return inputBoxQueue.shift();
        return opts.value || "B2001";
      },
      async showOpenDialog() {
        return openDialogQueue.shift() || null;
      },
      async showSaveDialog() {
        return saveDialogQueue.shift() || null;
      },
      showInformationMessage(msg, ...buttons) {
        infoMessages.push(msg);
        if (infoMessageQueue.length > 0) {
          const next = infoMessageQueue.shift();
          return Promise.resolve(typeof next === "function" ? next(buttons) : next);
        }
        return Promise.resolve(undefined);
      },
      showWarningMessage(msg) {
        infoMessages.push(`WARN:${msg}`);
        return Promise.resolve(undefined);
      },
      showErrorMessage(msg) {
        infoMessages.push(`ERR:${msg}`);
        return Promise.resolve(undefined);
      },
      onDidChangeActiveTextEditor: activeEditorEmitter.event,
      onDidChangeTextEditorSelection: selectionEmitter.event,
    },
  };

  return {
    vscode,
    commands,
    diagCollections,
    terminals,
    clipboard,
    statusItems,
    settingsValues,
    globalStateStore,
    quickPickQueue,
    inputBoxQueue,
    infoMessageQueue,
    openDialogQueue,
    saveDialogQueue,
    visibleEditors,
    makeEditor,
    selectionEmitter,
  };
}

async function testExtensionIntegration(runtime) {
  const ws = makeTempDir();
  const cPath = path.join(ws, "demo.c");
  writeFileSync(
    cPath,
    '#include <stdio.h>\nint add(int a, int b) {\n  return a + b;\n}\nint main(void) {\n  int unused_var = 9;\n  printf("sum=%d\\n", add(20, 22));\n  return 0;\n}\n'
  );

  const mock = createMockVscode(ws);
  const { vscode } = mock;
  const doc = await vscode.workspace.openTextDocument(vscode.Uri.file(cPath));
  const editor = mock.makeEditor(doc);
  vscode.window.activeTextEditor = editor;
  mock.visibleEditors.push(editor);

  const trainerStorage = makeTempDir("badc-trainer-storage-");
  const ctx = {
    extensionPath: EXT_ROOT,
    globalStorageUri: vscode.Uri.file(trainerStorage),
    globalState: {
      get: (k, def) => (mock.globalStateStore.has(k) ? mock.globalStateStore.get(k) : def),
      update: async (k, v) => mock.globalStateStore.set(k, v),
    },
    subscriptions: [],
  };
  const ext = await activate(ctx, vscode);

  try {
    // CodeLens produces Run + Debug above main() (line 4, 0-based)
    const lenses = ext.codeLensProvider.provideCodeLenses(doc);
    assert.equal(lenses.length, 2);
    assert.equal(lenses[0].range.start.line, 4);
    assert.equal(lenses[0].command.command, "badc.runFile");
    assert.equal(lenses[1].command.command, "badc.debugFile");

    // Run Now streams stdout + exit badge to Pseudoterminal & populates diagnostics
    const runRes = await vscode.commands.executeCommand("badc.runFile");
    assert.equal(runRes.meta.ok, true);
    assert.equal(runRes.meta.exit_code, 0);
    assert.equal(mock.terminals.length, 1);
    assert.match(mock.terminals[0].output, /sum=42/);
    assert.match(mock.terminals[0].output, /\[exit 0\]/);

    // Diagnostics populated B2001 warning on unused_var
    const diags = mock.diagCollections[0].entries.get(doc.uri.toString()) || [];
    assert.ok(diags.some((d) => String(d.code).includes("B2001")));

    // QuickFix CodeActionProvider generates `--explain` fix only for badc diagnostics
    const cap = new BadcExplainCodeActionProvider(vscode);
    const otherDiag = new vscode.Diagnostic(new vscode.Range(0, 0, 0, 1), "other", 1);
    otherDiag.source = "other";
    otherDiag.code = "B2001";
    const actions = cap.provideCodeActions(doc, new vscode.Range(5, 0, 5, 1), {
      diagnostics: [...diags, otherDiag],
    });
    assert.equal(actions.length, 1);
    assert.equal(actions[0].command.command, "badc.explainDiagnostic");
    assert.deepEqual(actions[0].command.arguments, ["B2001"]);

    // Explain diagnostic command returns explanation text
    const expText = await vscode.commands.executeCommand("badc.explainDiagnostic", "B2001");
    assert.match(expText, /B2001|unused-variable/);

    // Export + Import `.badc.json` playground project round-trip
    const exportedPath = path.join(ws, "exported.badc.json");
    mock.saveDialogQueue.push(vscode.Uri.file(exportedPath));
    const savedExport = await vscode.commands.executeCommand("badc.exportPlaygroundProject");
    assert.equal(savedExport, exportedPath);
    assert.ok(existsSync(exportedPath));
    const importDest = makeTempDir();
    mock.openDialogQueue.push([vscode.Uri.file(exportedPath)], [vscode.Uri.file(importDest)]);
    const imported = await vscode.commands.executeCommand("badc.importPlaygroundProject");
    assert.ok(imported && imported.project.files.some((f) => f.name === "demo.c"));

    // CommonJS extension shim loads cleanly and exposes activate/deactivate
    const reqCjs = createRequire(import.meta.url);
    const cjsEntry = reqCjs(path.join(EXT_ROOT, "src", "extension.cjs"));
    assert.equal(typeof cjsEntry.activate, "function");
    assert.equal(typeof cjsEntry.deactivate, "function");

    // Open live Assembly (-S) split view and verify bidirectional line highlighting
    const asmEd = await vscode.commands.executeCommand("badc.showAsm");
    assert.ok(asmEd);
    assert.equal(asmEd.document.languageId, "badc-asm");
    assert.ok(asmEd.document.getText().includes("add"));

    // Move cursor to line 2 (`return a + b;`, 0-based index 2) -> highlights asm lines
    editor.selection = { active: { line: 2, character: 2 } };
    mock.selectionEmitter.fire({ textEditor: editor });
    const asmDecs = asmEd.decorations.get(ext.inspectManager.highlightDecoration) || [];
    assert.ok(asmDecs.length > 0, "cursor in C highlights generated assembly lines");

    // Move cursor onto one of those highlighted asm lines -> highlights C line 2
    asmEd.selection = { active: { line: asmDecs[0].start.line, character: 0 } };
    mock.selectionEmitter.fire({ textEditor: asmEd });
    const srcDecs = editor.decorations.get(ext.inspectManager.highlightDecoration) || [];
    assert.ok(srcDecs.length === 1 && srcDecs[0].start.line === 2, "cursor in asm highlights originating C line");

    // Status bar target switch & optimize toggle
    mock.quickPickQueue.push((items) => items.find((i) => i.id === "macos-aarch64"));
    const newTarget = await vscode.commands.executeCommand("badc.selectTarget");
    assert.equal(newTarget, "macos-aarch64");
    assert.ok(mock.statusItems[0].text.includes("macos-aarch64"));
    assert.equal(await vscode.commands.executeCommand("badc.toggleOptimize"), false);
    assert.ok(mock.statusItems[1].text.includes("-O0"));

    // Copy Playground Share Link round-trips cleanly through share.js
    const shareUrl = await vscode.commands.executeCommand("badc.copyShareLink");
    assert.ok(shareUrl && shareUrl.startsWith("https://badc.dev/playground/#"));
    assert.equal(mock.clipboard.text, shareUrl);
    const decoded = await runtime.share.decodeShareHash(shareUrl.slice(shareUrl.indexOf("#")));
    assert.equal(decoded.ok, true);
    assert.equal(decoded.state.target, "macos-aarch64");
    assert.match(decoded.state.source, /sum=%d/);

    // New from Playground Example scaffolds files into temp directory
    const exOut = makeTempDir();
    mock.quickPickQueue.push(
      (items) => items.find((i) => i.ex.id === "multifile-c"),
      (items) => items.find((i) => i.id === "modula2")
    );
    mock.openDialogQueue.push([vscode.Uri.file(exOut)]);
    const scaffolded = await vscode.commands.executeCommand("badc.newFromExample");
    assert.ok(scaffolded && scaffolded.files.length >= 2);
    assert.ok(existsSync(scaffolded.files[0]));

    // Task Provider executes a native ELF build task via CustomExecution PTY
    const tasks = ext.taskProvider.provideTasks();
    assert.equal(tasks.length, 4);
    const outBin = path.join(ws, "task_out_elf");
    const customTask = ext.taskProvider.resolveTask({
      name: "Build test ELF",
      definition: { type: "badc", action: "build", target: "linux-x64", binaryKind: "exe", program: cPath, output: outBin },
    });
    const pty = await customTask.execution.callback();
    const exitCode = await new Promise((resolve) => {
      pty.onDidWrite(() => {});
      pty.onDidClose((code) => resolve(code));
      pty.open();
    });
    assert.equal(exitCode, 0);
    assert.ok(existsSync(outBin));
    assert.equal(readFileSync(outBin)[0], 0x7f);

    // Zero-config F5 debug configuration resolution
    const resolvedDbg = ext.debugConfigProvider.resolveDebugConfiguration(
      { uri: vscode.Uri.file(ws) },
      {}
    );
    assert.equal(resolvedDbg.type, "badc");
    assert.equal(resolvedDbg.program, cPath);
    assert.equal(resolvedDbg.target, "macos-aarch64");

    // Interactive Include Paths (-I), Library Paths (-L), and Libraries (-l) commands
    const customIncDir = path.join(ws, "my_include");
    mkdirSync(customIncDir, { recursive: true });
    mock.quickPickQueue.push(
      (items) => items.find((i) => i.id === "__add_folder__"),
      (items) => items.find((i) => i.id === "__done__")
    );
    mock.openDialogQueue.push([vscode.Uri.file(customIncDir)]);
    const savedInc = await vscode.commands.executeCommand("badc.configureIncludePaths");
    assert.deepEqual(savedInc, ["${workspaceFolder}/my_include"]);

    const customLibDir = path.join(ws, "my_libs");
    mkdirSync(customLibDir, { recursive: true });
    mock.quickPickQueue.push(
      (items) => items.find((i) => i.id === "__add_folder__"),
      (items) => items.find((i) => i.id === "__done__")
    );
    mock.openDialogQueue.push([vscode.Uri.file(customLibDir)]);
    const savedLibDirs = await vscode.commands.executeCommand("badc.configureLibraryPaths");
    assert.deepEqual(savedLibDirs, ["${workspaceFolder}/my_libs"]);

    mock.quickPickQueue.push(
      (items) => items.find((i) => i.id === "__add__"),
      (items) => items.find((i) => i.id === "__done__")
    );
    mock.inputBoxQueue.push("-lsqlite3");
    const savedLibs = await vscode.commands.executeCommand("badc.configureLibraries");
    assert.deepEqual(savedLibs, ["sqlite3"]);

    // First-install welcome prompt fires once per version, not twice
    assert.equal(await ext.trainer.maybeShowWelcome("0.5.2"), true);
    assert.equal(await ext.trainer.maybeShowWelcome("0.5.2"), false);

    // Interactive Trainer opens lessons cleanly into isolated storage and tracks progress
    assert.equal(TRAINER_LESSONS.length, 5);
    const l1 = await vscode.commands.executeCommand("badc.trainerStartLesson", "run", { lang: "modula2" });
    assert.ok(l1 && existsSync(l1.leadPath));
    assert.ok(l1.leadPath.endsWith("Lesson1Run.mod"));

    const l3 = await vscode.commands.executeCommand("badc.trainerStartLesson", "inspect");
    assert.ok(l3 && existsSync(l3.leadPath));

    const l4 = await vscode.commands.executeCommand("badc.trainerStartLesson", "diagnostics");
    assert.ok(l4 && existsSync(l4.leadPath));
    const l4Diags = mock.diagCollections[0].entries.get(vscode.Uri.file(l4.leadPath).toString()) || [];
    assert.ok(l4Diags.some((d) => String(d.code).includes("B2001")));

    const l5 = await vscode.commands.executeCommand("badc.trainerStartLesson", "build");
    assert.ok(l5 && existsSync(path.join(l5.dir, "include", "greeter.h")));

    // Completed lessons were automatically recorded by running commands above
    const doneSet = ext.trainer.getCompletedLessons();
    assert.ok(doneSet.has("run") && doneSet.has("inspect") && doneSet.has("diagnostics") && doneSet.has("build"));
    await ext.trainer.resetProgress();
    assert.equal(ext.trainer.getCompletedLessons().size, 0);
  } finally {
    for (const d of ctx.subscriptions) d?.dispose?.();
    await deactivate();
  }
  console.log("6. Full VS Code extension integration (CodeLens, Run, Diags, Explain, Split Asm, Share, Examples, Tasks, -I/-L/-l, Trainer): ok");
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------
let wasmClient = null;
try {
  testManifestAndGrammars();
  const runtime = await loadRuntimeModules(EXT_ROOT);
  await testHighlighterAndSemanticTokens(runtime);
  testProjectCollector();
  wasmClient = new BadcWasmClient({ extensionRoot: EXT_ROOT });
  await testWasmClient(wasmClient, runtime);
  await testDapDebugger(wasmClient);
  await testExtensionIntegration(runtime);
  console.log("all badc VS Code extension tests passed");
} finally {
  if (wasmClient) await wasmClient.dispose();
  for (const dir of tmpDirs) {
    rmSync(dir, { recursive: true, force: true });
  }
}
