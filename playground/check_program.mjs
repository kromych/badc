// The Wasm engine: a program's calls of <playground.h> by their operands.
//   node playground/check_program.mjs
// Needs site/badc_playground.wasm (build.py).
import assert from "node:assert/strict";
import { Playground } from "./engines.mjs";

const pg = await Playground.load();

// 1. A call reads its operands from the program's memory and stops the
//    program where one lies outside it.
{
  const memory = new WebAssembly.Memory({ initial: 1 });
  const { program } = pg;
  program.wasm.wasm_program_start();
  program.current = { memory };
  const call = (name, ...args) => program.graphicsImport(name, () => assert.fail("no wait"))(...args);
  pg.reset();
  Buffer.from(memory.buffer).write("title\0", 64);
  assert.equal(call("pg_init", 32, 16, 64), 1);
  assert.equal(call("pg_width"), 32);
  call("pg_mouse", 128, 132, 136);
  call("pg_blit", 65536 - 32 * 16 * 4, 32, 16);
  assert.throws(() => call("pg_blit", 65536 - 32 * 16 * 4 + 4, 32, 16), /out-of-bounds: load of 2048 bytes/);
  assert.throws(() => call("pg_text", 0, 0, 8, 0xff, 65535 + 1), /out-of-bounds/);
  assert.equal(program.graphicsImport("pg_no_such", null), null);
  assert.equal(program.wasm.wasm_program_finish(), 1);
  assert.equal(pg.frames.length, 1);
  program.current = null;
  console.log("1. calls of <playground.h> over a program's memory: ok");
}

console.log("all Wasm engine checks passed");
