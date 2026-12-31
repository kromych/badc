// Checks the MCP server: over stdio in a child process, the tools, resources
// and prompts, the example catalog and a PE driver build, file edits and the
// output modes, the SSA debugger, the worker's restart after a time limit,
// quick runs in Zig and Fortran, share links; over HTTP, the Host and Origin
// checks and the sync of state with a page in a headless browser.
// Usage: node playground/check_mcp.mjs
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdtemp, rm } from "node:fs/promises";
import { request as httpRequest } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { MAX_PROJECT_BYTES, MAX_SAVED_BYTES } from "./site/limits.js";
import { fileURLToPath } from "node:url";
import { MCP_TOOLS, createPlaygroundMcp } from "./mcp_core.mjs";
import { EXAMPLES } from "./site/starters.js";
import { startHttpServer } from "./mcp_server.mjs";

const MCP_SERVER_PATH = fileURLToPath(new URL("./mcp_server.mjs", import.meta.url));
const BROWSERS = [
  process.env.CHROME,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
];

// --- Stdio JSON-RPC client ---
class StdioMcpClient {
  constructor() {
    this.proc = spawn(process.execPath, [MCP_SERVER_PATH], {
      stdio: ["pipe", "pipe", "pipe"],
    });
    this.nextId = 1;
    this.pending = new Map();
    this.stderr = "";
    let buf = "";

    this.proc.stderr.setEncoding("utf8");
    this.proc.stderr.on("data", (d) => {
      this.stderr += d;
    });
    this.proc.stdout.setEncoding("utf8");
    this.proc.stdout.on("data", (chunk) => {
      buf += chunk;
      let nl;
      while ((nl = buf.indexOf("\n")) !== -1) {
        const line = buf.slice(0, nl).trim();
        buf = buf.slice(nl + 1);
        if (!line) continue;
        const msg = JSON.parse(line);
        const entry = this.pending.get(msg.id);
        if (entry) {
          this.pending.delete(msg.id);
          entry.resolve(msg);
        }
      }
    });
  }

  request(method, params = {}) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`stdio MCP request "${method}" timed out. stderr: ${this.stderr}`));
      }, 20000);
      this.pending.set(id, {
        resolve: (msg) => {
          clearTimeout(timer);
          resolve(msg);
        },
      });
      this.proc.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
    });
  }

  notify(method, params = {}) {
    this.proc.stdin.write(JSON.stringify({ jsonrpc: "2.0", method, params }) + "\n");
  }

  async callTool(name, args = {}) {
    const res = await this.request("tools/call", { name, arguments: args });
    assert.ok(!res.error, `JSON-RPC error calling ${name}: ${JSON.stringify(res.error)}`);
    return res.result;
  }

  async close() {
    this.proc.stdin.end();
    await new Promise((resolve) => (this.proc.exitCode !== null ? resolve() : this.proc.once("exit", resolve)));
  }
}

// --- 1..7: Stdio MCP server tests ---
const client = new StdioMcpClient();
try {
  // 1. Handshake, tools, resources, prompts
  const init = await client.request("initialize", {
    protocolVersion: "2025-03-26",
    capabilities: {},
    clientInfo: { name: "check-mcp", version: "1.0.0" },
  });
  assert.equal(init.result.protocolVersion, "2025-03-26");
  assert.equal(init.result.serverInfo.name, "badc-playground");
  client.notify("notifications/initialized");
  assert.deepEqual((await client.request("ping")).result, {});

  const tools = (await client.request("tools/list")).result.tools;
  assert.equal(tools.length, MCP_TOOLS.length);
  assert.ok(tools.some((t) => t.name === "playground_edit_file"));
  assert.ok(tools.some((t) => t.name === "playground_compile_or_run"));
  assert.ok(tools.some((t) => t.name === "playground_create_project"));
  assert.ok(tools.some((t) => t.name === "playground_rename_file"));
  assert.ok(tools.some((t) => t.name === "playground_update_cli"));
  assert.ok(tools.some((t) => t.name === "playground_check_flags"));
  assert.ok(tools.some((t) => t.name === "playground_explain_diagnostic"));
  assert.ok(tools.some((t) => t.name === "playground_configure_signing"));
  assert.ok(tools.some((t) => t.name === "playground_inspect_binary"));
  assert.ok(tools.some((t) => t.name === "playground_probe_target"));
  assert.ok(tools.some((t) => t.name === "playground_load_starter"));
  assert.ok(tools.some((t) => t.name === "playground_set_ui"));
  assert.ok(tools.some((t) => t.name === "playground_debug_get_state"));

  const resources = (await client.request("resources/list")).result.resources;
  assert.deepEqual(
    resources.map((r) => r.uri),
    ["playground://state", "playground://projects", "playground://signing", "playground://examples", "playground://capabilities"]
  );
  const stateRes = (await client.request("resources/read", { uri: "playground://state" })).result;
  const parsedState = JSON.parse(stateRes.contents[0].text);
  assert.ok(typeof parsedState.compiler === "string" && parsedState.compiler.startsWith("badc"), "compiler version reported");
  const fileRes = (await client.request("resources/read", { uri: "playground://file/main.c" })).result;
  assert.ok(fileRes.contents[0].text.includes("main"), "default starter readable as resource");

  const prompts = (await client.request("prompts/list")).result.prompts;
  assert.deepEqual(
    prompts.map((x) => x.name),
    ["debug_current_project", "port_to_target", "explain_generated_asm", "build_signed_binary"]
  );
  const p = (await client.request("prompts/get", { name: "build_signed_binary", arguments: { target: "windows-x64" } })).result;
  assert.ok(p.messages[0].content.text.includes("playground_configure_signing"));
  console.log("1. stdio MCP handshake, tools, resources, prompts: ok");

  // 2. Hierarchical examples + keyword search + query-based load + PE32+ Windows driver build
  const drivers = (await client.callTool("playground_list_examples", { group: "Windows/Drivers" })).structuredContent;
  assert.equal(drivers.count, 8, `expected 8 Windows/Drivers examples, got ${drivers.count}`);
  const mfSearch = (await client.callTool("playground_list_examples", { query: "minifilter" })).structuredContent;
  assert.equal(mfSearch.count, 1);
  assert.equal(mfSearch.examples[0].id, "win-driver-minifilter");
  const loadByQuery = (await client.callTool("playground_load_example", { query: "minifilter" })).structuredContent;
  assert.equal(loadByQuery.ok, true);
  assert.equal(loadByQuery.loaded, "win-driver-minifilter");
  const ambig = await client.callTool("playground_load_example", { query: "driver" });
  assert.equal(ambig.isError, true);
  assert.equal(ambig.structuredContent.ambiguous, true);
  assert.ok(ambig.structuredContent.matches.length >= 2);
  const loadDrv = (await client.callTool("playground_load_example", { id: "win-driver-ioctl" })).structuredContent;
  assert.equal(loadDrv.target, "windows-x64");
  assert.equal(loadDrv.binary_kind, "win-driver");
  assert.deepEqual(loadDrv.files.map((f) => f.name), ["driver.c", "ioctl_shared.h"]);

  const builtDrv = (
    await client.callTool("playground_compile_or_run", { mode: "build", include_binary_base64: true })
  ).structuredContent;
  assert.equal(builtDrv.ok, true, `driver build failed: ${builtDrv.error}`);
  assert.ok(builtDrv.binary_bytes > 4000, `driver too small: ${builtDrv.binary_bytes}`);
  assert.match(builtDrv.binary_sha256, /^[0-9a-f]{64}$/);
  assert.ok(builtDrv.header_hex.startsWith("000000  4d 5a"), "PE MZ header hex preview");
  const rawPe = Buffer.from(builtDrv.binary_base64, "base64");
  assert.equal(rawPe.length, builtDrv.binary_bytes);
  const peOff = rawPe.readUInt32LE(0x3c);
  assert.equal(rawPe.subarray(peOff, peOff + 4).toString("ascii"), "PE\0\0", "valid PE32+ header");
  console.log("2. hierarchical examples + PE32+ Windows driver (.sys) build via MCP: ok");

  // 3. Multi-file editing, diagnostics, run/asm/ssa/pp, delete_file
  const cfg = (
    await client.callTool("playground_set_config", {
      target: "linux-x64",
      binary_kind: "exe",
      mode: "run",
      flags: "-O -Wall",
    })
  ).structuredContent;
  assert.equal(cfg.target, "linux-x64");
  assert.equal(cfg.binary_kind, "exe");

  await client.callTool("playground_write_file", {
    name: "math_util.h",
    content: "#pragma once\nstatic inline int triple(int n) { return n * 3; }\n",
    set_active: false,
  });
  await client.callTool("playground_write_file", {
    name: "main.c",
    content: '#include <stdio.h>\n#include "math_util.h"\nint main(void) {\n    printf("v=%d\\n", triple(missing_sym));\n    return 0;\n}\n',
  });
  await client.callTool("playground_delete_file", { name: "driver.c" });
  await client.callTool("playground_delete_file", { name: "ioctl_shared.h" });

  const badRun = (await client.callTool("playground_compile_or_run", { mode: "run" })).structuredContent;
  assert.equal(badRun.ok, false);
  assert.ok(JSON.stringify(badRun).includes("missing_sym"), "real badc diagnostic returned");

  // The fix goes through playground_edit_file.
  const editRes = (
    await client.callTool("playground_edit_file", {
      name: "main.c",
      old_text: "triple(missing_sym)",
      new_text: "triple(14)",
    })
  ).structuredContent;
  assert.equal(editRes.ok, true);
  assert.equal(editRes.edits_applied, 1);
  const readSlice = (await client.callTool("playground_read_file", { name: "main.c", start_line: 3, end_line: 5 })).structuredContent;
  assert.equal(readSlice.start_line, 3);
  assert.ok(readSlice.content.includes("triple(14)"));

  const okRun = (await client.callTool("playground_compile_or_run", { mode: "run" })).structuredContent;
  assert.equal(okRun.ok, true);
  assert.equal(okRun.exit_code, 0);
  assert.equal(okRun.stdout, "v=42\n");

  const asmRes = (await client.callTool("playground_compile_or_run", { mode: "asm", annotate_lines: true })).structuredContent;
  assert.equal(asmRes.ok, true);
  assert.ok(asmRes.asm.includes("main:"), "x86-64 assembly emitted");
  assert.ok(asmRes.asm.includes("; @ main.c:"), "asm annotated with source line map");
  assert.ok(Array.isArray(asmRes.asm_line_map?.rows) && asmRes.asm_line_map.rows.length > 0, "raw asm_line_map included");

  const ssaRes = (await client.callTool("playground_compile_or_run", { mode: "ssa", annotate_lines: true })).structuredContent;
  assert.equal(ssaRes.ok, true);
  assert.ok(ssaRes.ssa.includes("name=main") && ssaRes.ssa.includes("block 0"), "SSA IR emitted");
  assert.ok(Array.isArray(ssaRes.ssa_line_map?.rows) && ssaRes.ssa_line_map.rows.length > 0, "raw ssa_line_map included");

  const ppRes = (await client.callTool("playground_compile_or_run", { mode: "pp" })).structuredContent;
  assert.equal(ppRes.ok, true);
  assert.ok(ppRes.pp.includes("triple"), "preprocessed source emitted");
  console.log("3. multi-file edit, diagnostics, run/asm/ssa/pp, delete_file: ok");

  // 4. Interactive SSA debugger via MCP (line/fn/line_text bp, conditional i==9, pointer expand, state)
  await client.callTool("playground_load_example", { query: "fibonacci", language: "modula2" });
  const condStart = (
    await client.callTool("playground_debug_start", {
      breakpoints: [{ file: "Fibonacci.mod", line_text: "t := a + b;" }],
      condition: "i == 9",
    })
  ).structuredContent;
  assert.equal(condStart.ok, true);
  assert.equal(condStart.status, "paused");
  assert.equal(condStart.condition_matched, true);
  assert.equal(condStart.location.line, 16);
  assert.equal(condStart.hits, 45, `expected 45 loop hits to reach i==9, got ${condStart.hits}`);
  assert.equal(condStart.variables.locals.find((v) => v.name === "i")?.value, "9");
  assert.equal(condStart.variables.params.find((v) => v.name === "n")?.value, "9");
  assert.ok(condStart.source_context.includes(">16 |"));
  await client.callTool("playground_debug_step", { op: "stop" });

  await client.callTool("playground_write_file", {
    name: "main.c",
    content: [
      "#include <stdio.h>",
      "struct Node { int val; struct Node *next; };",
      "int sum_list(struct Node *p) {",
      "    if (!p) return 0;",
      "    int sub = sum_list(p->next);",
      "    return p->val + sub;",
      "}",
      "int main(void) {",
      "    struct Node b = { 30, 0 };",
      "    struct Node a = { 12, &b };",
      '    printf("dbg=%d\\n", sum_list(&a));',
      "    return 0;",
      "}",
      "",
    ].join("\n"),
  });
  await client.callTool("playground_delete_file", { name: "Fibonacci.mod" });
  const dbgStart = (
    await client.callTool("playground_debug_start", {
      start_action: "continue",
      breakpoints: [{ file: "main.c", line: 6 }],
    })
  ).structuredContent;
  assert.equal(dbgStart.ok, true);
  assert.equal(dbgStart.status, "paused");
  assert.equal(dbgStart.location.line, 6);
  assert.equal(dbgStart.frames.length, 3);
  const pVar = dbgStart.variables.params.find((v) => v.name === "p");
  assert.ok(pVar?.expand, "pointer param has expand handle");

  const expanded = (await client.callTool("playground_debug_step", { op: "expand", expand: pVar.expand })).structuredContent;
  assert.equal(expanded.ok, true);
  assert.equal(expanded.children.find((c) => c.name === "val").value, "30");
  assert.equal(expanded.children.find((c) => c.name === "next").value, "NULL");

  const callerVars = (await client.callTool("playground_debug_step", { op: "frame_vars", frame_index: 1 })).structuredContent;
  assert.equal(callerVars.ok, true);
  const dbgState = (await client.callTool("playground_debug_get_state")).structuredContent;
  assert.equal(dbgState.debug_active, true);
  assert.equal(dbgState.status, "paused");
  assert.equal(dbgState.frames.length, 3);
  await client.callTool("playground_debug_step", { op: "set_breakpoints", breakpoints: [] });
  const dbgEnd = (await client.callTool("playground_debug_step", { op: "continue" })).structuredContent;
  assert.equal(dbgEnd.status, "exited");
  assert.equal(dbgEnd.exit_code, 0);
  assert.equal(dbgEnd.stdout, "dbg=42\n");

  // A breakpoint by function name ({ function: "sum_list" }).
  const fnBpStart = (
    await client.callTool("playground_debug_start", { breakpoints: [{ function: "sum_list" }] })
  ).structuredContent;
  assert.equal(fnBpStart.ok, true);
  assert.equal(fnBpStart.status, "paused");
  assert.equal(fnBpStart.frames[0].function, "sum_list");
  assert.equal(fnBpStart.resolved_functions[0].function, "sum_list");
  await client.callTool("playground_debug_step", { op: "stop" });

  // A Fortran function's breakpoint is on its first executable statement.
  const fortranSrc =
    "program p\n    implicit none\n    print '(I0)', fib(10)\ncontains\n" +
    "    recursive function fib(n) result(r)\n        integer, intent(in) :: n\n        integer :: r\n" +
    "        if (n < 2) then\n            r = n\n        else\n            r = fib(n - 1) + fib(n - 2)\n" +
    "        end if\n    end function fib\nend program p\n";
  const fortranProj = (
    await client.callTool("playground_create_project", { name: "Fortran", files: [{ name: "main.f90", content: fortranSrc }] })
  ).structuredContent;
  const fortranBp = (
    await client.callTool("playground_debug_start", { breakpoints: [{ function: "FIB" }] })
  ).structuredContent;
  assert.equal(fortranBp.status, "paused");
  assert.deepEqual(fortranBp.resolved_functions[0], { function: "FIB", file: "main.f90", line: 8 });
  await client.callTool("playground_debug_step", { op: "stop" });

  // One of Rust is found by its definition, not by a call in a macro before it.
  const rustSrc =
    'fn main() {\n    println!("{}", fib(10));\n}\n\npub(crate) fn fib(n: u32) -> u32 {\n' +
    "    if n < 2 { n } else { fib(n - 1) + fib(n - 2) }\n}\n";
  const rustProj = (
    await client.callTool("playground_create_project", { name: "Rust", files: [{ name: "main.rs", content: rustSrc }] })
  ).structuredContent;
  const rustBp = (
    await client.callTool("playground_debug_start", { breakpoints: [{ function: "fib" }] })
  ).structuredContent;
  assert.equal(rustBp.status, "paused", JSON.stringify(rustBp));
  assert.deepEqual(rustBp.resolved_functions[0], { function: "fib", file: "main.rs", line: 6 });
  await client.callTool("playground_debug_step", { op: "stop" });
  await client.callTool("playground_switch_project", { project: "Default" });
  for (const { project } of [fortranProj, rustProj]) {
    await client.callTool("playground_delete_project", { project: project.id });
  }
  console.log("4. interactive SSA debugger via MCP (line/fn/line_text bp, condition i==9, stack, vars, pointer expand, state): ok");

  // 5. Infinite-loop timeout worker recovery
  const timeoutRes = await client.callTool("playground_quick_run", {
    code: "int main(void) { for (;;) {} }",
    timeout_ms: 400,
  });
  assert.equal(timeoutRes.isError, true, "infinite loop returned error");
  assert.match(timeoutRes.structuredContent.error, /timed out/i);

  const afterTimeout = (
    await client.callTool("playground_quick_run", {
      code: '#include <stdio.h>\nint main(void) { puts("recovered"); return 0; }\n',
    })
  ).structuredContent;
  assert.equal(afterTimeout.ok, true);
  assert.equal(afterTimeout.stdout, "recovered\n");
  console.log("5. infinite-loop worker termination & respawn recovery: ok");

  // 6. quick_run in Zig, Fortran, and Rust leaves the project unchanged.
  const zigRes = (
    await client.callTool("playground_quick_run", {
      filename: "calc.zig",
      code: 'const std = @import("std");\npub fn main() void {\n    std.debug.print("zig={d}\\n", .{6 * 7});\n}\n',
    })
  ).structuredContent;
  assert.equal(zigRes.ok, true);
  assert.equal(zigRes.exit_code, 0);
  assert.ok((zigRes.stderr || zigRes.stdout || "").includes("zig=42"));
  const fortranRes = (
    await client.callTool("playground_quick_run", {
      filename: "calc.f90",
      code: "program calc\n    print '(A,I0)', 'fortran=', 6 * 7\nend program calc\n",
    })
  ).structuredContent;
  assert.equal(fortranRes.ok, true);
  assert.equal(fortranRes.stdout, "fortran=42\n");
  const rustRes = (
    await client.callTool("playground_quick_run", {
      filename: "calc.rs",
      code: 'fn main() {\n    println!("rust={}", 6 * 7);\n}\n',
    })
  ).structuredContent;
  assert.equal(rustRes.ok, true);
  assert.equal(rustRes.stdout, "rust=42\n");
  const stAfterQuick = (await client.callTool("playground_get_state")).structuredContent;
  assert.deepEqual(stAfterQuick.files.map((f) => f.name), ["main.c"]);
  console.log("6. quick_run in Zig, Fortran, and Rust: ok");

  // 7. Share URL round-trip
  const shared = (
    await client.callTool("playground_share_url", {
      base_url: "http://127.0.0.1:8099/",
      project_name: "ListDemo",
    })
  ).structuredContent;
  assert.ok(shared.hash.startsWith("#v1z=") || shared.hash.startsWith("#v1u="));
  assert.ok(shared.url.startsWith("http://127.0.0.1:8099/#v1"));

  await client.callTool("playground_write_file", { name: "main.c", content: "int main(void){return 9;}\n" });
  const byName = (await client.callTool("playground_load_share_url", {
    url_or_hash: "http://127.0.0.1:8099/#ex=nbody&l=zig&m=asm&f=-O0",
  })).structuredContent;
  assert.deepEqual([byName.files.map((f) => f.name), byName.mode, byName.flags], [["main.zig"], "asm", "-O0"]);
  const badName = await client.callTool("playground_load_share_url", { url_or_hash: "#ex=nbody&l=cobol" });
  assert.equal(badName.isError, true);
  assert.equal(badName.structuredContent.error, `unknown language "cobol"`);
  const restored = (await client.callTool("playground_load_share_url", { url_or_hash: shared.url })).structuredContent;
  assert.equal(restored.ok, true);
  const restoredFile = (await client.callTool("playground_read_file", { name: "main.c" })).structuredContent;
  assert.ok(restoredFile.content.includes("struct Node"), "share link round-trip restored code");
  console.log("7. #v1z= share URL encode/decode round-trip, an example's #ex= link: ok");

  // 8. Projects & file tabs lifecycle (create, add default tab, rename tab/project, ZIP export/import, switch, delete)
  const createdProj = (
    await client.callTool("playground_create_project", {
      name: "Driver Lab",
      target: "windows-x64",
      binary_kind: "win-driver",
    })
  ).structuredContent;
  assert.equal(createdProj.ok, true);
  assert.equal(createdProj.project.name, "Driver Lab");
  assert.equal(createdProj.project_count, 2);

  // Create a new tab without content -> default header template, then rename it.
  const newTab = (await client.callTool("playground_write_file", { name: "helper.h" })).structuredContent;
  assert.equal(newTab.created, true);
  const newTabText = (await client.callTool("playground_read_file", { name: "helper.h" })).structuredContent;
  assert.ok(newTabText.content.includes("#pragma once"));
  const renamedTab = (
    await client.callTool("playground_rename_file", { old_name: "helper.h", new_name: "drv_defs.h" })
  ).structuredContent;
  assert.equal(renamedTab.new_name, "drv_defs.h");
  assert.ok(renamedTab.files.includes("drv_defs.h") && !renamedTab.files.includes("helper.h"));

  const renamedProj = (
    await client.callTool("playground_rename_project", { new_name: "Signed Driver Lab" })
  ).structuredContent;
  assert.equal(renamedProj.name, "Signed Driver Lab");

  const exportedZip = (await client.callTool("playground_export_project", { format: "zip" })).structuredContent;
  assert.equal(exportedZip.ok, true);
  assert.ok(exportedZip.zip_base64.length > 40);
  const importedZip = (
    await client.callTool("playground_import_project", { zip_base64: exportedZip.zip_base64, filename: "lab.zip" })
  ).structuredContent;
  assert.equal(importedZip.ok, true);
  assert.equal(importedZip.kind, "zip");
  const projList = (await client.callTool("playground_list_projects")).structuredContent;
  assert.equal(projList.count, 3);

  await client.callTool("playground_delete_project", { project: importedZip.imported[0].id });
  await client.callTool("playground_switch_project", { project: "Default" });
  const switchedState = (await client.callTool("playground_get_state")).structuredContent;
  assert.equal(switchedState.active_project.name, "Default");
  console.log("8. multi-project CRUD, tab template & rename, ZIP export/import: ok");

  // 9. Flag checks, command-line edits with the program's arguments, --explain.
  const validFlags = (
    await client.callTool("playground_check_flags", { flags: "-O -std=c23 -fsanitize=undefined -march=x86-64-v4" })
  ).structuredContent;
  assert.equal(validFlags.valid, true);
  const badFlags = (await client.callTool("playground_check_flags", { flags: "-I /etc" })).structuredContent;
  assert.equal(badFlags.valid, false);
  const badTarget = await client.callTool("playground_check_flags", { flags: "-O", target: "vax" });
  assert.equal(badTarget.isError, true);

  await client.callTool("playground_set_config", { target: "linux-x64", binary_kind: "exe", mode: "run" });
  const cliEdit = (
    await client.callTool("playground_update_cli", {
      set: "-O -Wall",
      add: ["-O0", "-std=c23", "-DANSWER=42"],
      remove: ["-Wall"],
      program_args: ["alpha", "beta"],
      cli_bar_open: true,
    })
  ).structuredContent;
  assert.equal(cliEdit.ok, true);
  assert.equal(cliEdit.validated, true);
  assert.ok(!cliEdit.tokens.includes("-O") && cliEdit.tokens.includes("-O0"));
  assert.ok(!cliEdit.tokens.includes("-Wall") && cliEdit.tokens.includes("-std=c23"));
  assert.deepEqual(cliEdit.program_args, ["alpha", "beta"]);
  assert.equal(cliEdit.cli_bar_open, true);

  await client.callTool("playground_write_file", {
    name: "main.c",
    content: '#include <stdio.h>\nint main(int argc, char **argv) {\n    bool ok = true;\n    printf("ans=%d ok=%d a1=%s a2=%s\\n", ANSWER, (int)ok, argc > 1 ? argv[1] : "", argc > 2 ? argv[2] : "");\n    return 0;\n}\n',
  });
  const cliRun = (await client.callTool("playground_compile_or_run", { mode: "run" })).structuredContent;
  assert.equal(cliRun.ok, true);
  assert.equal(cliRun.stdout, "ans=42 ok=1 a1=alpha a2=beta\n");

  const explain = (await client.callTool("playground_explain_diagnostic", { selector: "B2020" })).structuredContent;
  assert.equal(explain.ok, true);
  assert.ok(explain.explanation.includes("B2020"));
  console.log("9. flag checks, update_cli with the program's arguments, --explain: ok");

  // 10. Cryptographic code signing: PE32+ Authenticode (self-signed) + Mach-O CMS (existing PEM import)
  const selfSign = (
    await client.callTool("playground_configure_signing", {
      mode: "self-signed",
      common_name: "badc MCP Test Signer",
      include_private_key_pem: true,
    })
  ).structuredContent;
  assert.equal(selfSign.ok, true);
  assert.equal(selfSign.mode, "self-signed");
  assert.ok(selfSign.cert_pem.includes("BEGIN CERTIFICATE"));
  assert.ok(selfSign.key_pem.includes("BEGIN PRIVATE KEY"));

  await client.callTool("playground_switch_project", { project: "Signed Driver Lab" });
  await client.callTool("playground_load_example", { id: "win-driver-ioctl" });
  const signedPe = (
    await client.callTool("playground_compile_or_run", { mode: "build", include_binary_base64: true })
  ).structuredContent;
  assert.equal(signedPe.ok, true, `signed PE build failed: ${signedPe.error}`);
  assert.equal(signedPe.signed, true);
  assert.ok(signedPe.signature.includes("PE Authenticode SHA-256 (badc MCP Test Signer, RSA-2048)"));
  assert.ok(signedPe.binary_bytes > signedPe.unsigned_bytes, "Authenticode WIN_CERTIFICATE appended");
  const peBytes = Buffer.from(signedPe.binary_base64, "base64");
  const peOff2 = peBytes.readUInt32LE(0x3c);
  const secDirOff = peOff2 + 24 + 112 + 4 * 8;
  const certOff = peBytes.readUInt32LE(secDirOff);
  const certSize = peBytes.readUInt32LE(secDirOff + 4);
  assert.ok(certOff > 0 && certSize > 256 && certOff + certSize === peBytes.length, "valid PE Security DataDirectory");
  assert.equal(peBytes.readUInt16LE(certOff + 4), 0x0200, "WIN_CERT_REVISION_2_0");
  assert.equal(peBytes.readUInt16LE(certOff + 6), 0x0002, "WIN_CERT_TYPE_PKCS_SIGNED_DATA");
  assert.equal(peBytes[certOff + 8], 0x30, "DER ASN.1 SEQUENCE PKCS#7");

  // Import existing PEM pair and build a CMS-signed macOS Mach-O executable.
  const existingSign = (
    await client.callTool("playground_configure_signing", {
      mode: "existing",
      cert_pem: selfSign.cert_pem,
      key_pem: selfSign.key_pem,
    })
  ).structuredContent;
  assert.equal(existingSign.ok, true);
  assert.equal(existingSign.mode, "existing");
  const signedMacho = (
    await client.callTool("playground_quick_run", {
      code: '#include <stdio.h>\nint main(void) { puts("signed-macos"); return 0; }\n',
      target: "macos-aarch64",
      binary_kind: "exe",
      mode: "build",
      sign: true,
      include_binary_base64: true,
    })
  ).structuredContent;
  assert.equal(signedMacho.ok, true, `signed Mach-O failed: ${signedMacho.error}`);
  assert.equal(signedMacho.signed, true);
  assert.ok(signedMacho.signature.includes("Mach-O CMS (badc MCP Test Signer, RSA-2048)"));
  const machoBytes = Buffer.from(signedMacho.binary_base64, "base64");
  assert.ok(machoBytes.includes(Buffer.from([0xfa, 0xde, 0x0b, 0x01])), "Mach-O CMS CSMAGIC_BLOBWRAPPER present");
  const drawn = (
    await client.callTool("playground_quick_run", {
      code: "#include <playground.h>\nint main(void) { pg_clear(1); pg_unclip(); return 0; }\n",
      mode: "build",
    })
  ).structuredContent;
  assert.deepEqual([drawn.ok, drawn.error.match(/Not implemented for this program just yet\. Check back later!/g)?.length], [false, 1], drawn.error);
  assert.ok(!drawn.error.includes("pg_"), drawn.error);
  console.log("10. code signing (self-signed PE32+ Authenticode & PEM-imported Mach-O CMS): ok");

  // 10b. Binary structural inspector (PE32+ SEH + Authenticode, Mach-O CMS, ELF64), Target probe, Load starter
  await client.callTool("playground_load_example", { id: "win-driver-ioctl" });
  await client.callTool("playground_configure_signing", { mode: "self-signed", common_name: "Inspect Driver Test" });
  const signedDrv = (await client.callTool("playground_compile_or_run", { mode: "build" })).structuredContent;
  assert.equal(signedDrv.ok, true);
  const peInsp = (await client.callTool("playground_inspect_binary")).structuredContent;
  assert.equal(peInsp.format, "PE32+");
  assert.equal(peInsp.machine, "AMD64");
  assert.equal(peInsp.subsystem, "NATIVE");
  assert.ok(peInsp.seh.present && peInsp.seh.runtime_functions > 0 && peInsp.seh.with_ehandler > 0, `PE SEH inspected: ${JSON.stringify(peInsp.seh)}`);
  assert.ok(peInsp.imports.some((i) => i.dll.toLowerCase() === "ntoskrnl.exe"), "ntoskrnl.exe import detected");
  assert.equal(peInsp.authenticode.signed, true, "Authenticode signature verified in binary structure");

  const macStart = (
    await client.callTool("playground_load_starter", { target: "macos-aarch64", binary_kind: "shared", language: "c" })
  ).structuredContent;
  assert.equal(macStart.ok, true);
  assert.equal(macStart.target, "macos-aarch64");
  assert.equal(macStart.binary_kind, "shared");
  const signedDylib = (await client.callTool("playground_compile_or_run", { mode: "build" })).structuredContent;
  assert.equal(signedDylib.ok, true);
  const machInsp = (await client.callTool("playground_inspect_binary")).structuredContent;
  assert.equal(machInsp.format, "Mach-O 64");
  assert.equal(machInsp.cpu, "ARM64");
  assert.equal(machInsp.filetype, "MH_DYLIB");
  assert.equal(machInsp.code_signature.mode, "cms-signed", "Mach-O CMS signature verified");

  await client.callTool("playground_configure_signing", { mode: "off" });
  const zigStart = (
    await client.callTool("playground_load_starter", { target: "linux-x64", binary_kind: "exe", language: "zig" })
  ).structuredContent;
  assert.equal(zigStart.ok, true);
  assert.equal(zigStart.language, "zig");
  const elfBuild = (await client.callTool("playground_compile_or_run", { mode: "build" })).structuredContent;
  assert.equal(elfBuild.ok, true);
  const elfInsp = (await client.callTool("playground_inspect_binary")).structuredContent;
  assert.equal(elfInsp.format, "ELF64");
  assert.equal(elfInsp.machine, "x86_64");
  assert.equal(elfInsp.nx_stack, true);

  const probeWin = (
    await client.callTool("playground_probe_target", {
      target: "windows-x64",
      flags: "-O -march=x86-64-v3 -std=c23",
      check_headers: ["excpt.h", "winioctl.h", "nonexistent_badc_hdr.h"],
    })
  ).structuredContent;
  assert.equal(probeWin.ok, true);
  assert.equal(probeWin.macros._WIN64, "1");
  assert.equal(probeWin.macros.__AVX2__, "1");
  assert.equal(probeWin.checked_headers.find((h) => h.header === "excpt.h")?.available, true);
  assert.equal(probeWin.checked_headers.find((h) => h.header === "nonexistent_badc_hdr.h")?.available, false);

  // 10c. The limits: a compile's source, a project's, and the default time limit.
  const capsRes = (await client.request("resources/read", { uri: "playground://capabilities" })).result;
  const caps = JSON.parse(capsRes.contents[0].text);
  assert.equal(caps.max_source_bytes, MAX_PROJECT_BYTES);
  assert.equal(caps.max_source_kib, MAX_PROJECT_BYTES / 1024);
  assert.equal(caps.max_saved_bytes, MAX_SAVED_BYTES);
  assert.equal(caps.default_timeout_ms, 20000, "capabilities default_timeout_ms is 20s");
  assert.equal(caps.default_timeout_sec, 20);
  assert.equal(caps.max_timeout_ms, 120000);

  const stLimits = (await client.callTool("playground_get_state")).structuredContent;
  assert.equal(stLimits.max_bytes, MAX_SAVED_BYTES);
  assert.equal(stLimits.run_timeout_sec, 20);
  assert.equal(stLimits.default_timeout_ms, 20000);

  // A project past the size of a saved one compiles and runs.
  const padComment = `/* ${"x".repeat(MAX_SAVED_BYTES)} */\n`;
  const largeRun = (
    await client.callTool("playground_quick_run", {
      files: [
        { name: "pad.h", content: `${padComment}#define BIG_ANS 256\n` },
        { name: "main.c", content: `${padComment}#include <stdio.h>\n#include "pad.h"\nint main(void) { printf("big=%d\\n", BIG_ANS); return 0; }\n` },
      ],
      mode: "run",
    })
  ).structuredContent;
  assert.equal(largeRun.ok, true, `the large multi-file run failed: ${largeRun.error}`);
  assert.equal(largeRun.exit_code, 0);
  assert.ok(largeRun.stdout.includes("big=256"), `unexpected stdout: ${largeRun.stdout}`);

  // One past the limit of a compile is refused, and a write that would take
  // a project past the size of a saved one.
  const tooLarge = (
    await client.callTool("playground_quick_run", {
      code: `/* ${"y".repeat(MAX_PROJECT_BYTES)} */\nint main(void) { return 0; }\n`,
      mode: "run",
    })
  ).structuredContent;
  assert.equal(tooLarge.ok, false);
  assert.ok(tooLarge.error.includes(`${MAX_PROJECT_BYTES} B`), `unexpected oversize error: ${tooLarge.error}`);
  const tooLong = await client.callTool("playground_write_file", { name: "pad.h", content: "z".repeat(MAX_SAVED_BYTES) });
  assert.equal(tooLong.isError, true);
  assert.match(tooLong.content[0].text, /total project limit/);

  // playground_set_ui updates run_timeout_sec and default_timeout_ms.
  const uiTimeout = (await client.callTool("playground_set_ui", { run_timeout_sec: 35 })).structuredContent;
  assert.equal(uiTimeout.ok, true);
  assert.equal(uiTimeout.ui.runTimeoutSec, 35);
  assert.equal((await client.callTool("playground_get_state")).structuredContent.default_timeout_ms, 35000);
  await client.callTool("playground_set_ui", { run_timeout_sec: 20 });

  console.log("10b. binary inspector (PE32+ SEH/Authenticode, Mach-O CMS, ELF64), target probe, starter loader, limits: ok");
} finally {
  await client.close();
}

// --- 8. Streamable HTTP MCP (/mcp) + Origin guard + live bidirectional browser sync ---
let httpBridge = null;
const mcp = createPlaygroundMcp({
  onStateChange: (ev) => {
    if (httpBridge) httpBridge.broadcastState(ev);
  },
});
httpBridge = await startHttpServer(mcp, 0);
const mcpEndpoint = `${httpBridge.baseUrl}mcp`;

async function httpRpc(method, params = {}, extraHeaders = {}) {
  const res = await fetch(mcpEndpoint, {
    method: "POST",
    headers: { "content-type": "application/json", ...extraHeaders },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }),
  });
  return { status: res.status, body: res.status === 202 ? null : await res.json() };
}

try {
  // The server's projects hold no example past their size, and none that reads
  // data the page downloads; the project stays as it was.
  const c = { files: [{ name: "main.c", content: "int main(void) { return 0; }\n" }] };
  const added = [
    { id: "t-large", name: "t-large", mode: "run", variants: { c: { src: "examples/none.json", bytes: MAX_SAVED_BYTES + 1 } } },
    { id: "t-data", name: "t-data", mode: "run", data: [{}], variants: { c } },
  ];
  EXAMPLES.push(...added);
  const call = async (name, args = {}) =>
    (await httpRpc("tools/call", { name, arguments: args })).body.result;
  const was = (await call("playground_get_state")).structuredContent.files;
  for (const [tool, args, reason] of [
    ["playground_load_example", { id: "t-large" }, "is larger than the 256 KiB in 32 files a project holds"],
    ["playground_load_example", { id: "t-data" }, "reads data that only the page downloads"],
    ["playground_load_share_url", { url_or_hash: "#ex=t-data" }, "reads data that only the page downloads"],
  ]) {
    const refused = await call(tool, args);
    assert.equal(refused.isError, true, `${tool} ${JSON.stringify(args)}`);
    assert.ok(JSON.stringify(refused).includes(reason), JSON.stringify(refused));
  }
  assert.deepEqual((await call("playground_get_state")).structuredContent.files, was);
  EXAMPLES.splice(-added.length);

  // Only the server's own pages may call it from a browser: another site, or
  // another port on the loopback interface, is refused.
  const evil = await httpRpc("ping", {}, { origin: "https://evil.example" });
  assert.equal(evil.status, 403, "cross-origin POST /mcp blocked");
  const otherPort = httpBridge.port === 65535 ? 65534 : httpBridge.port + 1;
  const loopbackOther = await httpRpc("ping", {}, { origin: `http://127.0.0.1:${otherPort}` });
  assert.equal(loopbackOther.status, 403, "another loopback origin is blocked");
  const ownOrigin = await httpRpc("ping", {}, { origin: `http://localhost:${httpBridge.port}` });
  assert.equal(ownOrigin.status, 200, "the server's own origin is allowed");
  const reboundStatus = await new Promise((done, fail) => {
    const req = httpRequest(
      { host: "127.0.0.1", port: httpBridge.port, path: "/mcp", method: "POST", headers: { host: "attacker.example" } },
      (res) => {
        res.resume();
        done(res.statusCode);
      }
    );
    req.on("error", fail);
    req.end(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "ping" }));
  });
  assert.equal(reboundStatus, 403, "a non-loopback Host is blocked");

  const initHttp = await httpRpc("initialize", { protocolVersion: "2025-03-26", capabilities: {} });
  assert.equal(initHttp.status, 200);
  assert.equal(initHttp.body.result.serverInfo.name, "badc-playground");

  // Launch headless Chromium/Brave to test real bidirectional live browser sync.
  const browserBin = BROWSERS.find((p) => p && existsSync(p));
  assert.ok(browserBin, "Chromium/Chrome/Brave required to verify live browser MCP sync");
  const profile = await mkdtemp(join(tmpdir(), "badc-check-mcp-"));
  const proc = spawn(
    browserBin,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-gpu",
      "--disable-extensions",
      "--disable-renderer-backgrounding",
      "--no-first-run",
      "--remote-debugging-port=0",
      "--window-size=1280,820",
      `--user-data-dir=${profile}`,
      "about:blank",
    ],
    { stdio: ["ignore", "ignore", "pipe"] }
  );

  try {
    const devPort = await new Promise((resolvePort, rejectPort) => {
      let errText = "";
      proc.stderr.on("data", (c) => {
        errText += c;
        const m = errText.match(/DevTools listening on ws:\/\/[^:]+:(\d+)/);
        if (m) resolvePort(Number(m[1]));
      });
      proc.once("exit", (code) => rejectPort(new Error(`browser exited (${code}): ${errText}`)));
    });

    let page = null;
    for (let attempt = 0; attempt < 50 && !page; attempt++) {
      const pages = await (await fetch(`http://127.0.0.1:${devPort}/json/list`)).json();
      page = pages.find((t) => t.type === "page") || null;
      if (!page) await new Promise((r) => setTimeout(r, 80));
    }
    assert.ok(page?.webSocketDebuggerUrl, "page DevTools target ready");
    const ws = new WebSocket(page.webSocketDebuggerUrl);
    await new Promise((r) => ws.addEventListener("open", r, { once: true }));
    let cdpId = 0;
    const cdpPending = new Map();
    ws.addEventListener("message", (ev) => {
      const m = JSON.parse(ev.data);
      if (m.id && cdpPending.has(m.id)) {
        const p = cdpPending.get(m.id);
        cdpPending.delete(m.id);
        m.error ? p.reject(new Error(m.error.message)) : p.resolve(m.result);
      }
    });
    const send = (method, params = {}) =>
      new Promise((resolveCdp, rejectCdp) => {
        const id = ++cdpId;
        cdpPending.set(id, { resolve: resolveCdp, reject: rejectCdp });
        ws.send(JSON.stringify({ id, method, params }));
      });
    const evalJs = async (expression) => {
      const r = await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
      if (r.exceptionDetails) throw new Error(r.exceptionDetails.text);
      return r.result.value;
    };
    const waitFor = async (expr, label, ms = 12000) => {
      const deadline = Date.now() + ms;
      while (Date.now() < deadline) {
        if (await evalJs(expr)) return;
        await new Promise((r) => setTimeout(r, 60));
      }
      throw new Error(`timeout waiting for: ${label}`);
    };

    await send("Page.enable");
    await send("Page.navigate", { url: httpBridge.baseUrl });
    await waitFor(
      `document.getElementById("version-badge")?.textContent?.startsWith("badc") && !document.getElementById("mcp-badge").classList.contains("hidden")`,
      "playground booted with MCP badge"
    );
    assert.equal(await evalJs(`document.getElementById("mcp-badge").textContent`), "MCP");

    const liveState = (await httpRpc("tools/call", { name: "playground_get_state", arguments: {} })).body.result.structuredContent;
    assert.equal(liveState.live_browsers, 1, "MCP server sees 1 connected browser tab");

    // A project, a renamed tab, the command-line bar, signing and a run made through MCP appear in the page.
    await httpRpc("tools/call", {
      name: "playground_create_project",
      arguments: { name: "MCP Live Proj", target: "linux-x64", binary_kind: "exe", mode: "run" },
    });
    await httpRpc("tools/call", {
      name: "playground_write_file",
      arguments: { name: "util.h", content: '#pragma once\n#define LIVE_MSG "mcp-live-ok"\n', set_active: false },
    });
    await httpRpc("tools/call", {
      name: "playground_rename_file",
      arguments: { old_name: "util.h", new_name: "msg.h" },
    });
    await httpRpc("tools/call", {
      name: "playground_update_cli",
      arguments: { add: ["-std=c23"], cli_bar_open: true },
    });
    await httpRpc("tools/call", {
      name: "playground_configure_signing",
      arguments: { mode: "self-signed", common_name: "Live Browser Signer" },
    });
    const agentCode = '#include <stdio.h>\n#include "msg.h"\nint main(void) { puts(LIVE_MSG); return 0; }\n';
    await httpRpc("tools/call", {
      name: "playground_write_file",
      arguments: { name: "main.c", content: agentCode },
    });
    const runViaHttp = (
      await httpRpc("tools/call", { name: "playground_compile_or_run", arguments: { mode: "run" } })
    ).body.result.structuredContent;
    assert.equal(runViaHttp.ok, true);
    assert.equal(runViaHttp.stdout, "mcp-live-ok\n");

    await waitFor(
      `document.getElementById("code-editor").value.includes("LIVE_MSG") && document.getElementById("stdout-pre").textContent.includes("mcp-live-ok") && !document.getElementById("flagsbar").classList.contains("hidden")`,
      "live browser tab mirrored MCP project, tabs, CLI bar, and run"
    );
    await httpRpc("tools/call", {
      name: "playground_set_ui",
      arguments: { theme: "tokyo-night", ui_scale: "1.15", ai_open: true },
    });

    await waitFor(
      `document.documentElement.dataset.theme === "tokyo-night" && !document.getElementById("ai-panel").classList.contains("hidden")`,
      "live UI theme & AI drawer synced"
    );
    const liveUi = await evalJs(`({
      proj: document.getElementById("project-select").selectedOptions[0]?.textContent,
      tabs: [...document.querySelectorAll(".file-tab-name")].map((e) => e.textContent),
      flags: document.getElementById("flags-input").value,
      signMode: document.getElementById("sign-select").value,
      signCn: document.getElementById("sign-cn-input").value,
      theme: document.documentElement.dataset.theme,
      aiOpen: !document.getElementById("ai-panel").classList.contains("hidden"),
    })`);
    assert.ok(liveUi.proj.startsWith("MCP Live Proj"), `live project select: ${liveUi.proj}`);
    assert.deepEqual(liveUi.tabs, ["main.c", "msg.h"]);
    assert.ok(liveUi.flags.includes("-std=c23"));
    assert.equal(liveUi.signMode, "self-signed");
    assert.equal(liveUi.signCn, "Live Browser Signer");
    assert.equal(liveUi.theme, "tokyo-night");
    assert.equal(liveUi.aiOpen, true);

    // An edit made in the page reaches the server.
    await evalJs(`(() => {
      const ed = document.getElementById("code-editor");
      ed.value = '#include <stdio.h>\\nint main(void) { puts("from-browser"); return 0; }\\n';
      ed.dispatchEvent(new Event("input"));
    })()`);

    let syncedFromBrowser = false;
    const deadline = Date.now() + 5000;
    while (Date.now() < deadline) {
      const rf = (
        await httpRpc("tools/call", { name: "playground_read_file", arguments: { name: "main.c" } })
      ).body.result.structuredContent;
      if (rf.content.includes("from-browser")) {
        syncedFromBrowser = true;
        break;
      }
      await new Promise((r) => setTimeout(r, 80));
    }
    assert.ok(syncedFromBrowser, "user edit in browser synced back to MCP server");

    // A setting changed in the page reaches the server with no project edit:
    // the scheme from the header menu, the scale from Settings.
    const serverUi = async (key, value) => {
      const until = Date.now() + 5000;
      while (Date.now() < until) {
        if (mcp.getPublicSnapshot().ui?.[key] === value) return true;
        await new Promise((r) => setTimeout(r, 80));
      }
      return false;
    };
    await evalJs(`(() => {
      document.getElementById("theme-btn").click();
      document.querySelector('#theme-menu [data-theme-choice="light"]').click();
    })()`);
    assert.ok(await serverUi("theme", "light"), "a scheme chosen in the header menu reaches the server");
    await evalJs(`(() => {
      const sel = document.getElementById("set-ui-scale");
      sel.value = "1.3";
      sel.dispatchEvent(new Event("change"));
    })()`);
    assert.ok(await serverUi("uiScale", "1.3"), "a scale chosen in Settings reaches the server");
    ws.close();
    console.log("11. Streamable HTTP (/mcp), Origin guard, live browser sync (projects/tabs/CLI/signing/settings): ok");
  } finally {
    proc.kill();
    await new Promise((r) => (proc.exitCode !== null ? r() : proc.once("exit", r)));
    await rm(profile, { recursive: true, force: true, maxRetries: 5 });
  }
} finally {
  await httpBridge.close();
  await mcp.close();
}

console.log("all playground MCP checks passed");
process.exit(0);
