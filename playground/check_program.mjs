// The Wasm engine: programs compiled for wasm32-wasi by the module -- the calls
// of <playground.h> by their operands, what the link imports, and when the
// interpreter runs a program instead.
//   node playground/check_program.mjs
// Needs site/badc_playground.wasm (build.py).
import assert from "node:assert/strict";
import { Playground } from "./engines.mjs";

const pg = await Playground.load();
const HEADERS = ["playground", "stdio", "stdlib", "string", "time", "unistd"].map((h) => `#include <${h}.h>\n`).join("");
const c = (body, flags = "-O") => ({ flags, files: [{ name: "main.c", content: HEADERS + body }] });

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

// 2. The module built for a project: valid, with the graphics as imports of
//    `playground` unless the project defines the function.
{
  const importsOf = (body) => {
    const { meta, binary } = pg.request("run-wasm", c(body));
    assert.equal(meta.ok, true, meta.error);
    assert.equal(meta.engine_target, "wasm32-wasi");
    return WebAssembly.Module.imports(new WebAssembly.Module(binary)).map((i) => `${i.module}.${i.name}`);
  };
  const drawn = importsOf("int main(void) { pg_clear(1); pg_unclip(); return 0; }");
  assert.ok(drawn.includes("playground.pg_clear") && drawn.includes("playground.pg_unclip"));
  assert.ok(drawn.every((i) => i.startsWith("playground.pg_") || i.startsWith("wasi_snapshot_preview1.")), drawn);
  const own = importsOf("void pg_clear(uint32_t c) { exit((int)c); }\nint main(void) { pg_clear(1); return 0; }");
  assert.ok(!own.some((i) => i.startsWith("playground.")));
  const { meta } = pg.request("run-wasm", c("int undefined_function(void);\nint main(void) { return undefined_function(); }"));
  assert.match(meta.error, /undefined_function/);
  console.log("2. a project linked for wasm32-wasi: ok");
}

// 3. The interpreter runs what asks for it or does not build for
//    wasm32-wasi, and says why; an error of the program is reported once.
{
  const engineOf = (request, mode = "run-auto") => pg.request(mode, request).meta;
  const plain = "int main(void) { return 7; }\n";
  assert.equal(engineOf(c(plain)).engine, "wasm");
  assert.equal(engineOf(c(plain), "run").engine, "interp");
  for (const [flags, why] of [
    ["--track-pointers", /--track-pointers/],
    ["--trace", /--trace/],
    ["--target=windows-x64", /the flags name the target windows-x64/],
  ]) {
    const meta = engineOf(c(plain, flags));
    assert.equal(meta.engine, "interp");
    assert.match(meta.engine_note, why);
    assert.match(engineOf(c(plain, flags), "run-wasm").error, why);
  }
  assert.equal(engineOf({ ...c(plain), target: "windows-x64" }).engine, "wasm");
  const wide = c('_Static_assert(sizeof(long) == 8, "wide long");\nint main(void) { return 7; }\n');
  assert.match(engineOf(wide).engine_note, /wide long/);
  assert.equal(engineOf(wide).exit_code, 7);
  assert.match(engineOf(wide, "run-wasm").error, /wide long/);
  const broken = engineOf(c("int main(void) { return x; }\n"));
  assert.equal(broken.ok, false);
  assert.equal(broken.engine_note, "");
  assert.equal(broken.diagnostics.length, 1);
  console.log("3. the choice of the engine: ok");
}

console.log("all Wasm engine checks passed");
