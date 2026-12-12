// Checks of what a host other than the page uses: the module's exports and
// requests called directly, and site/worker.js in a worker thread.
//   node playground/check_host.mjs
// Needs site/badc_playground.wasm (built by `python3 playground/build.py`).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { callExport, decodeRunReply, encodeRunRequest } from "./site/protocol.js";
import { startSiteWorker } from "./worker_thread.mjs";

const SITE = new URL("./site/", import.meta.url);
const wasmModule = await WebAssembly.compile(await readFile(new URL("badc_playground.wasm", SITE)));

let stdout = "";
const decoder = new TextDecoder("utf-8");
const wasm = (
  await WebAssembly.instantiate(wasmModule, {
    env: {
      host_now_ms: () => performance.now(),
      host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
      host_write: (fd, ptr, len) => {
        if (fd === 1) stdout += decoder.decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice(), { stream: true });
      },
    },
  })
).exports;

function request({ mode = "run", flags = "", files, activeFile = files[0].name }) {
  stdout = "";
  const req = encodeRunRequest({ mode, target: "linux-x64", flags, source: "", binaryKind: "exe", files, activeFile });
  const { meta } = decodeRunReply(callExport(wasm, wasm.wasm_run, req));
  return { meta, stdout };
}

const RETURN_7 = "int main(void) { return 7; }\n";

// 1. A project's source bytes and file count: the page's caps, a host's
//    caps from wasm_set_limits, the hard caps, and 0 for the page's again.
{
  const big = [{ name: "main.c", content: `/* ${"x".repeat(300 * 1024)} */\n${RETURN_7}` }];
  assert.match(request({ files: big }).meta.error, /exceeds the 262144-byte \(256 KiB\) limit/);
  const many = Array.from({ length: 40 }, (_, i) => ({ name: `f${i}.h`, content: "" }));
  many.unshift({ name: "main.c", content: RETURN_7 });
  assert.match(request({ files: many }).meta.error, /maximum of 32 files/);

  wasm.wasm_set_limits(1 << 20, 64);
  assert.equal(request({ files: big }).meta.exit_code, 7);
  assert.equal(request({ files: many }).meta.exit_code, 7);

  wasm.wasm_set_limits(0xffffffff, 0xffffffff);
  const past = [{ name: "main.c", content: `/* ${"x".repeat(16 << 20)} */\n${RETURN_7}` }];
  assert.match(request({ files: past }).meta.error, /exceeds the 16777216-byte/);

  wasm.wasm_set_limits(0, 0);
  assert.match(request({ files: big }).meta.error, /256 KiB/);
  console.log("1. project limits: page caps, host caps, hard caps, reset: ok");
}

// 2. A project path takes spaces and up to 256 bytes.
{
  const dir = `${"d".repeat(200)}/my dir`;
  const files = [
    { name: `${dir}/main.c`, content: '#include "my header.h"\nint main(void) { return K; }\n' },
    { name: `${dir}/my header.h`, content: "#define K 5\n" },
  ];
  assert.equal(request({ files }).meta.exit_code, 5);
  assert.match(request({ files: [{ name: `${"d".repeat(257)}.c`, content: RETURN_7 }] }).meta.error, /invalid filename/);
  console.log("2. project paths with spaces, 256-byte cap: ok");
}

// 3. -I, -iquote and -isystem name a directory of the project, `.` its root;
//    a path outside the project is refused.
{
  const files = [
    { name: "main.c", content: '#include "a.h"\n#include <b.h>\n#include "c.h"\nint main(void) { return A + B + C; }\n' },
    { name: "inc/a.h", content: "#define A 1\n" },
    { name: "sys dir/b.h", content: "#define B 2\n" },
    { name: "q/c.h", content: "#define C 4\n" },
  ];
  assert.equal(request({ files, flags: '-Iinc -isystem "sys dir" -iquote ./q' }).meta.exit_code, 7);
  const sub = [
    { name: "src/main.c", content: '#include "a.h"\nint main(void) { return A; }\n' },
    { name: "a.h", content: "#define A 3\n" },
  ];
  assert.equal(request({ files: sub, flags: "-I." }).meta.exit_code, 3);
  for (const flags of ["-I /etc", "-I../x", "-iquote C:/x", "-I"]) {
    assert.equal(request({ files, flags }).meta.ok, false, flags);
  }
  console.log("3. include directories in the project: ok");
}

function startWorker() {
  const thread = startSiteWorker();
  const next = (type) =>
    new Promise((resolve, reject) => {
      const onMessage = (msg) => {
        if (msg.type === type) {
          thread.off("message", onMessage);
          resolve(msg);
        }
      };
      thread.on("message", onMessage);
      thread.once("error", reject);
    });
  return { thread, next };
}

// 4. The worker applies the caps an init message carries.
{
  const { thread, next } = startWorker();
  await next("loaded");
  thread.postMessage({ type: "init", module: wasmModule, limits: { maxSourceBytes: 1 << 20, maxProjectFiles: 64 } });
  await next("ready");
  const files = [{ name: "main.c", content: `/* ${"x".repeat(300 * 1024)} */\n${RETURN_7}` }];
  thread.postMessage({ type: "run", id: 1, mode: "run", flags: "", files, activeFile: "main.c" });
  const result = await next("result");
  assert.equal(result.meta.exit_code, 7, JSON.stringify(result.meta));
  await thread.terminate();
  console.log("4. worker: init limits: ok");
}

console.log("all playground host checks passed");
