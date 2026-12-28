// The debug adapter through its stdio framing, in each language, and the
// debugger's registration in the mock.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import path from "node:path";
import { PassThrough } from "node:stream";
import { attachDapStreams, frame, readFrames } from "../src/dapServer.mjs";
import { parseExpression } from "../src/dapSession.mjs";
import { activated } from "./run.test.mjs";

// A client of a session on framed streams; `take` waits for a message.
function client(ctx, send = null) {
  const input = new PassThrough();
  const queue = [];
  let wake = null;
  if (!send) {
    const output = new PassThrough();
    attachDapStreams({ input, output, extRoot: ctx.extRoot });
    let buf = Buffer.alloc(0);
    output.on("data", (chunk) => {
      const { messages, rest } = readFrames(Buffer.concat([buf, chunk]));
      buf = rest;
      queue.push(...messages);
      wake?.();
    });
    send = (msg) => input.write(frame(msg));
    ctx.onExit(() => input.end());
  }
  const take = async (pred, label, ms = 20000) => {
    const deadline = Date.now() + ms;
    for (;;) {
      const at = queue.findIndex(pred);
      if (at >= 0) return queue.splice(at, 1)[0];
      if (Date.now() > deadline) throw new Error(`no ${label} in ${JSON.stringify(queue).slice(0, 2000)}`);
      await new Promise((r) => setTimeout((wake = r), 50));
    }
  };
  let seq = 1;
  const req = (command, args = {}) => {
    const id = seq++;
    send({ seq: id, type: "request", command, arguments: args });
    return take((m) => m.type === "response" && m.request_seq === id, `response to ${command}`);
  };
  const ok = async (command, args) => {
    const r = await req(command, args);
    assert.ok(r.success, `${command}: ${r.message}`);
    return r.body;
  };
  const event = (name) => take((m) => m.type === "event" && m.event === name, `${name} event`);
  const output = (category) =>
    queue.filter((m) => m.event === "output" && m.body.category === category).map((m) => m.body.output).join("");
  return { req, ok, event, output, receive: (msg) => (queue.push(msg), wake?.()) };
}

// Launch `args` with `breakpoints` ({path: [line]}) set before the start.
async function launch(d, args, breakpoints = {}) {
  await d.ok("initialize", { adapterID: "badc" });
  await d.ok("launch", args);
  await d.event("initialized");
  const set = {};
  for (const [p, lines] of Object.entries(breakpoints)) {
    set[p] = (await d.ok("setBreakpoints", { source: { path: p }, breakpoints: lines.map((line) => ({ line })) })).breakpoints;
  }
  await d.ok("configurationDone");
  return set;
}

const evaluate = async (d, expression, frameId = 1) => (await d.ok("evaluate", { expression, frameId })).result;

function program(ctx, name, text) {
  const dir = ctx.tempDir();
  writeFileSync(path.join(dir, name), text);
  return path.join(dir, name);
}

const LIST = `#include <stdio.h>
struct Node { int val; struct Node *next; };
int g_total = 0;
int sum_list(struct Node *p) {
    if (!p) return 0;
    int sub = sum_list(p->next);
    g_total += p->val;
    return p->val + sub;
}
int main(void) {
    struct Node b = { 30, 0 };
    struct Node a = { 12, &b };
    int arr[3] = { 4, 5, 6 };
    int ans = sum_list(&a) + arr[1];
    printf("ans=%d\\n", ans);
    return 0;
}
`;

// [file, source, breakpoint line, {expression: value}, exit code]
const LANGUAGE_SESSIONS = [
  ["Main.mod", "MODULE Main;\nVAR r: INTEGER;\nPROCEDURE P(x: INTEGER): INTEGER;\nVAR tmp: INTEGER;\nBEGIN\n  tmp := x + r;\n  RETURN tmp\nEND P;\nBEGIN\n  r := 2;\n  r := P(10)\nEND Main.\n", 7, { tmp: "12", x: "10", "Main.r": "2" }, 0],
  ["main.c3", "module main;\nint g_bias = 5;\nfn int inc(int x) {\n  int y = x + g_bias;\n  return y;\n}\nfn int main() { return inc(37); }\n", 5, { y: "42", "main::g_bias": "5", g_bias: "5" }, 42],
  ["main.zig", "var g_bias: i32 = 5;\nfn inc(x: i32) i32 {\n    const y: i32 = x + g_bias;\n    return y;\n}\npub fn main() u8 {\n    return @intCast(inc(37));\n}\n", 4, { y: "42", x: "37", g_bias: "5" }, 42],
  ["main.f90", "module m_dbg\n    implicit none\n    integer :: g_bias = 5\ncontains\n    integer function inc(x) result(y)\n        integer, value :: x\n        y = x + g_bias\n        return\n    end function inc\nend module m_dbg\nprogram main\n    use m_dbg, only: inc\n    implicit none\n    print '(I0)', inc(37)\nend program main\n", 8, { y: "42", x: "37", g_bias: "5" }, 0],
  ["main.ha", "let g_scale: int = 3;\nfn mul(n: int) int = {\n\tlet out = n * g_scale;\n\treturn out;\n};\nexport fn main() void = {\n\tlet v = mul(5);\n\tg_scale = v;\n};\n", 4, { out: "15", n: "5", g_scale: "3" }, 0],
  ["main.rs", "static BIAS: i32 = 5;\nfn inc(x: i32) -> i32 {\n    let y = x + BIAS;\n    y\n}\nfn main() {\n    std::process::exit(inc(37));\n}\n", 4, { y: "42", x: "37", BIAS: "5" }, 42],
];

export const tests = [
  [
    "an expression is a name with members, elements, * and &",
    () => {
      assert.deepEqual(parseExpression("p->next->val"), { addressOf: false, root: "p", steps: ["next", "val"] });
      assert.deepEqual(parseExpression(" *p . x [2]"), { addressOf: false, root: "p", steps: ["x", "[2]", "*"] });
      assert.deepEqual(parseExpression("&m::g"), { addressOf: true, root: "m::g", steps: [] });
      assert.equal(parseExpression("a + b"), null);
      assert.equal(parseExpression("f()"), null);
    },
  ],
  [
    "frames split across reads, and a header without a length",
    () => {
      const bytes = Buffer.from(`X-Junk: 1\r\n\r\n${frame({ a: 1 })}${frame({ b: "\u00e9" })}${frame({ c: 3 })}`);
      const got = [];
      let rest = Buffer.alloc(0);
      for (let i = 0; i < bytes.length; i += 7) {
        const r = readFrames(Buffer.concat([rest, bytes.subarray(i, i + 7)]));
        got.push(...r.messages);
        rest = r.rest;
      }
      assert.deepEqual(got, [{ a: 1 }, { b: "\u00e9" }, { c: 3 }]);
      assert.equal(rest.length, 0);
    },
  ],
  [
    "the server runs as a process on stdin and stdout",
    async (ctx) => {
      const file = program(ctx, "main.c", "int main(void) { return 6; }\n");
      const child = spawn(process.execPath, [path.join(ctx.extRoot, "src", "dapServer.mjs")], { stdio: ["pipe", "pipe", "inherit"] });
      ctx.onExit(() => child.kill());
      const d = client(ctx, (msg) => child.stdin.write(frame(msg)));
      let buf = Buffer.alloc(0);
      child.stdout.on("data", (chunk) => {
        const { messages, rest } = readFrames(Buffer.concat([buf, chunk]));
        buf = rest;
        for (const m of messages) d.receive(m);
      });
      await launch(d, { program: file });
      assert.equal((await d.event("exited")).body.exitCode, 6);
      child.stdin.end();
      assert.equal(await new Promise((r) => child.on("exit", r)), 0);

      // Input that ends while the launch starts its worker ends the worker too.
      const early = spawn(process.execPath, [path.join(ctx.extRoot, "src", "dapServer.mjs")], { stdio: ["pipe", "ignore", "inherit"] });
      ctx.onExit(() => early.kill());
      const exited = new Promise((r) => early.on("exit", r));
      early.stdin.end(frame({ seq: 1, type: "request", command: "launch", arguments: { program: file } }));
      assert.equal(await Promise.race([exited, new Promise((r) => setTimeout(() => r("running"), 15000).unref())]), 0);
    },
  ],
  [
    "C: breakpoints, the stack, variables, evaluation and stepping",
    async (ctx) => {
      const file = program(ctx, "main.c", LIST);
      const d = client(ctx);
      const set = await launch(d, { program: file }, { [file]: [7, 99] });
      assert.deepEqual(set[file].map((b) => [b.verified, b.line]), [[true, 7], [false, 99]]);
      assert.equal((await d.event("stopped")).body.reason, "breakpoint");
      const locs = await d.ok("breakpointLocations", { source: { path: file }, line: 4, endLine: 9 });
      assert.deepEqual(locs.breakpoints.map((b) => b.line), [5, 6, 7, 8]);

      const { stackFrames } = await d.ok("stackTrace", { threadId: 1 });
      assert.deepEqual(stackFrames.map((f) => [f.name, f.line]), [["sum_list", 7], ["sum_list", 6], ["main", 14]]);
      assert.equal(stackFrames[0].source.path, file);
      const { scopes } = await d.ok("scopes", { frameId: stackFrames[0].id });
      const params = await d.ok("variables", { variablesReference: scopes.find((s) => s.name === "Parameters").variablesReference });
      const p = params.variables.find((v) => v.name === "p");
      const fields = await d.ok("variables", { variablesReference: p.variablesReference });
      assert.equal(fields.variables.find((v) => v.name === "val").value, "30");

      const [inner, caller, main] = stackFrames.map((f) => f.id);
      assert.equal(await evaluate(d, "p->val", inner), "30");
      assert.equal(await evaluate(d, "p->val", caller), "12");
      assert.equal(await evaluate(d, "p->next->val", caller), "30");
      assert.match(await evaluate(d, "*p", inner), /val=30/);
      assert.equal(await evaluate(d, "arr[1]", main), "5");
      assert.match(await evaluate(d, "&g_total", inner), /^0x[0-9a-f]+$/);
      assert.match((await d.req("evaluate", { expression: "nope", frameId: inner })).message, /no `nope`/);
      assert.match((await d.req("evaluate", { expression: "p->nope", frameId: inner })).message, /has no `nope`/);

      await d.ok("next", { threadId: 1 });
      assert.equal((await d.event("stopped")).body.reason, "step");
      assert.equal(await evaluate(d, "g_total"), "30");
      await d.ok("setBreakpoints", { source: { path: file }, breakpoints: [] });
      await d.ok("continue", { threadId: 1 });
      assert.equal((await d.event("exited")).body.exitCode, 0);
      await d.event("terminated");
      assert.equal(d.output("stdout"), "ans=47\n");
    },
  ],
  [
    "stepping into and out of another file of the project",
    async (ctx) => {
      const main = program(ctx, "main.c", "int triple(int x);\nint main(void) {\n  int v = triple(7);\n  return v;\n}\n");
      const math = path.join(path.dirname(main), "math.c");
      writeFileSync(math, "int triple(int x) {\n  int y = x * 3;\n  return y;\n}\n");
      const d = client(ctx);
      await launch(d, { program: main, stopOnEntry: true });
      assert.equal((await d.event("stopped")).body.reason, "entry");
      await d.ok("stepIn", { threadId: 1 });
      await d.event("stopped");
      const inner = (await d.ok("stackTrace", { threadId: 1 })).stackFrames[0];
      assert.deepEqual([inner.name, inner.source.path, inner.line], ["triple", math, 2]);
      assert.equal(await evaluate(d, "x"), "7");
      await d.ok("stepOut", { threadId: 1 });
      await d.event("stopped");
      assert.equal((await d.ok("stackTrace", { threadId: 1 })).stackFrames[0].source.path, main);
      await d.ok("continue", { threadId: 1 });
      assert.equal((await d.event("exited")).body.exitCode, 21);
    },
  ],
  [
    "pointer tracking stops at a use after free",
    async (ctx) => {
      const file = program(ctx, "uaf.c", "#include <stdlib.h>\nint boom(int n) {\n  int *p = malloc(sizeof(int));\n  *p = n;\n  free(p);\n  return *p;\n}\nint main(void) { return boom(77); }\n");
      const d = client(ctx);
      await launch(d, { program: file, trackPointers: true });
      const stopped = await d.event("stopped");
      assert.equal(stopped.body.reason, "exception");
      assert.match((await d.ok("exceptionInfo", { threadId: 1 })).description, /use-after-free/);
      assert.equal((await d.ok("stackTrace", { threadId: 1 })).stackFrames[0].line, 6);
      assert.equal(await evaluate(d, "n"), "77");
      await d.ok("continue", { threadId: 1 });
      await d.event("terminated");
      assert.match(d.output("stderr"), /uaf\.c:6: .*use-after-free/);
    },
  ],
  [
    "Modula-2, C3, Zig, Fortran, Hare, and Rust sessions",
    async (ctx) => {
      for (const [name, text, line, values, exitCode] of LANGUAGE_SESSIONS) {
        const file = program(ctx, name, text);
        const d = client(ctx);
        const set = await launch(d, { program: file }, { [file]: [line] });
        assert.equal(set[file][0].verified, true, name);
        assert.equal((await d.event("stopped")).body.reason, "breakpoint", name);
        for (const [expr, want] of Object.entries(values)) assert.equal(await evaluate(d, expr), want, `${name}: ${expr}`);
        await d.ok("continue", { threadId: 1 });
        assert.equal((await d.event("exited")).body.exitCode, exitCode, name);
      }
    },
  ],
  [
    "a program that does not return pauses and terminates",
    async (ctx) => {
      const file = program(ctx, "spin.c", "int main(void) {\n  volatile int k = 0;\n  while (1) { k++; }\n}\n");
      const d = client(ctx);
      await launch(d, { program: file });
      await new Promise((r) => setTimeout(r, 100));
      await d.ok("pause", { threadId: 1 });
      assert.equal((await d.event("stopped")).body.reason, "pause");
      assert.ok(Number(await evaluate(d, "k")) > 0);
      await d.ok("terminate");
      await d.event("terminated");
    },
  ],
  [
    "arguments reach the program, and a compile error fails the launch",
    async (ctx) => {
      const file = program(ctx, "args.c", "int main(int argc, char **argv) {\n  return argc * 10 + (argv[2][0] - '0');\n}\n");
      const d = client(ctx);
      await launch(d, { program: file, args: ["a b", "4"] });
      assert.equal((await d.event("exited")).body.exitCode, 34);

      const bad = program(ctx, "bad.c", "int main(void) { return y; }\n");
      const e = client(ctx);
      await e.ok("initialize");
      const r = await e.req("launch", { program: bad });
      assert.equal(r.success, false);
      assert.match(e.output("stderr"), /bad\.c:1:25: error: undefined variable y/);
      await e.event("terminated");
    },
  ],
  [
    "F5, the commands and the lens; the inline adapter debugs an unsaved buffer",
    async (ctx) => {
      const { dir, mock, api } = await activated(ctx, { "main.c": "int main(void) {\n  return 3;\n}\n", "s.S": "ret\n" });
      const file = path.join(dir, "main.c");
      const ed = await mock.openEditor(file);
      const cfg = api.debugConfigs.resolveDebugConfiguration(undefined, {});
      assert.deepEqual([cfg.type, cfg.request, cfg.program, cfg.target, cfg.flags, cfg.cwd], ["badc", "launch", file, "linux-x64", "-O -Wall", dir]);
      await mock.commands.get("badc.debugWithTrackPointers")();
      assert.equal(mock.providers.get("lastDebugConfig").trackPointers, true);
      const lenses = mock.providers.get("codeLens").provideCodeLenses(ed.document);
      assert.deepEqual(lenses.map((l) => l.command.command), ["badc.runFile", "badc.debugFile"]);
      await mock.openEditor(path.join(dir, "s.S"));
      assert.equal(api.debugConfigs.resolveDebugConfiguration(undefined, {}), undefined);
      assert.match(mock.messages.at(-1), /assembly does not run/);

      const doc = await mock.vscode.workspace.openTextDocument({ content: "int main(void) {\n  int z = 5;\n  return z;\n}\n", language: "c" });
      const args = launchArgs(mock, api, doc);
      const adapter = api.debugAdapters.createDebugAdapterDescriptor().implementation;
      const d = client(ctx, (msg) => adapter.handleMessage(msg));
      adapter.onDidSendMessage((msg) => d.receive(msg));
      ctx.onExit(() => adapter.dispose());
      const set = await launch(d, args, { [doc.uri.toString()]: [3] });
      assert.equal(set[doc.uri.toString()][0].verified, true);
      await d.event("stopped");
      assert.equal((await d.ok("stackTrace", { threadId: 1 })).stackFrames[0].source.path, doc.uri.toString());
      assert.equal(await evaluate(d, "z"), "5");
      await d.ok("continue", { threadId: 1 });
      assert.equal((await d.event("exited")).body.exitCode, 5);
    },
  ],
];

function launchArgs(mock, api, doc) {
  mock.setActiveEditor(mock.makeEditor(doc));
  return api.debugConfigs.resolveDebugConfiguration(undefined, {});
}
