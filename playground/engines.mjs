// The playground's module in node, for the checks: a run by the interpreter
// and a run by the Wasm engine, each with its output bytes, its frames and
// the inputs it was given.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { ProgramHost } from "./site/program.js";
import { callExport, decodeRunReply, encodeInputSnapshot, encodeRunRequest } from "./site/protocol.js";

const WASM = new URL("./site/badc_playground.wasm", import.meta.url);

export class Playground {
  static async load(module = null) {
    const pg = new Playground();
    module ??= await WebAssembly.compile(await readFile(WASM));
    const env = {
      ...pg.program.moduleImports(),
      host_now_ms: () => performance.now(),
      host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
      host_write: (fd, ptr, len) => pg.write(fd, pg.bytes(ptr, len)),
      host_gfx_submit: (ptr, len) => pg.frames.push(pg.bytes(ptr, len)),
    };
    pg.module = module;
    pg.wasm = (await WebAssembly.instantiate(module, { env })).exports;
    pg.program.attach(pg.wasm);
    return pg;
  }

  constructor() {
    this.program = new ProgramHost();
    this.wasm = null;
    this.reset();
  }

  reset() {
    this.out = { 1: [], 2: [] };
    this.frames = [];
  }

  bytes(ptr, len) {
    return Buffer.from(new Uint8Array(this.wasm.memory.buffer, ptr, len));
  }

  write(fd, bytes) {
    this.out[fd].push(Buffer.from(bytes));
  }

  request(mode, request) {
    this.reset();
    const { files, target = "linux-x64", flags = "", binaryKind = "exe" } = request;
    const req = encodeRunRequest({ mode, target, flags, binaryKind, files, activeFile: files[0].name });
    return decodeRunReply(callExport(this.wasm, this.wasm.wasm_run_start, req));
  }

  result(meta) {
    const text = (fd) => Buffer.concat(this.out[fd]).toString();
    return { meta, stdout: text(1), stderr: text(2), frames: this.frames };
  }

  // Runs to the end; `input(n, tag)` is the input of the wait number `n`,
  // counted from 0, or null to leave the program there.
  runInterp(request, input = () => ({ stop: true })) {
    let { meta } = this.request("run", request);
    for (let n = 0; meta.suspended; n++) {
      const snapshot = input(n, meta.suspend_tag);
      if (!snapshot) break;
      const snap = encodeInputSnapshot(snapshot);
      meta = decodeRunReply(callExport(this.wasm, this.wasm.wasm_run_resume, snap)).meta;
    }
    return this.result(meta);
  }

  async runWasm(request, input = () => ({ stop: true })) {
    const { meta, binary } = this.request("run-wasm", request);
    if (!meta.ok) return this.result(meta);
    let n = 0;
    const outcome = await new Promise((resolve, reject) => {
      const waitFrame = (tag) => {
        const snapshot = input(n++, tag);
        if (snapshot) return Promise.resolve(encodeInputSnapshot(snapshot));
        this.program.drop();
        resolve({ suspended: true, suspend_tag: tag, exit_code: null });
        return new Promise(() => {});
      };
      const write = (fd, bytes) => this.write(fd, bytes);
      this.program.run(binary, { argv: meta.argv, write, waitFrame, data: request.data }).then(resolve, reject);
    });
    return this.result({ ...meta, ...outcome });
  }
}

// What a program did under one engine is what it did under the other: its
// output, how it ended, and every byte of every frame.
export function assertSameRun(name, interp, wasm, mask = (s) => s) {
  assert.equal(wasm.meta.error, interp.meta.error, `${name}: error`);
  assert.equal(wasm.meta.exit_code, interp.meta.exit_code, `${name}: exit code`);
  assert.equal(mask(wasm.stdout), mask(interp.stdout), `${name}: stdout`);
  assert.equal(mask(wasm.stderr), mask(interp.stderr), `${name}: stderr`);
  assert.equal(wasm.frames.length, interp.frames.length, `${name}: frame count`);
  for (const [i, frame] of interp.frames.entries()) {
    assert.ok(Buffer.compare(frame, wasm.frames[i]) === 0, `${name}: the commands of frame ${i} differ`);
  }
}
