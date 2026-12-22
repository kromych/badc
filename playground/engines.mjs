// The playground's module in node, for the checks, with the output bytes and
// the frames of the program it runs.
import { readFile } from "node:fs/promises";
import { ProgramHost } from "./site/program.js";
import { callExport, decodeRunReply, encodeRunRequest } from "./site/protocol.js";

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
}
