// The Wasm engine: programs compiled for wasm32-wasi by the module and run
// through site/program.js -- the calls of <playground.h> by their operands,
// WASI's streams, files, clocks and waits, how a fault is reported, when the
// interpreter runs a program instead, and both engines in site/worker.js.
//   node playground/check_program.mjs
// Needs site/badc_playground.wasm (build.py) and WebAssembly.Suspending
// (node 26).
import assert from "node:assert/strict";
import { Playground, assertSameRun } from "./engines.mjs";
import { startSiteWorker } from "./worker_thread.mjs";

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

// 2a. The linker reports a call whose signature is not the definition's, at the
//     level that the flags set. The entry that a flag names takes no arguments.
{
  const files = [
    { name: "main.c", content: "double twice(double);\nint main(void) { return (int)twice(21); }\n" },
    { name: "twice.c", content: "int twice(int x) { return 2 * x; }\nint begin(void) { return twice(4); }\n" },
  ];
  const run = async (flags) => (await pg.runWasm({ flags, files })).meta;
  const warned = await run("-O");
  assert.deepEqual(warned.diagnostics.map((d) => d.severity), ["warning"]);
  assert.match(warned.diagnostics[0].text, /signature mismatch: `twice` is `\(i32\) -> i32` in `twice.c`/);
  assert.match(warned.error, /unreachable/);
  assert.deepEqual((await run("-O -w")).diagnostics, []);
  assert.equal(pg.request("run-wasm", { flags: "-O -Werror", files }).meta.error, "badc: error: warnings treated as errors");
  const begun = await run("-O -w --entry=begin");
  assert.deepEqual([begun.exit_code, begun.diagnostics], [8, []]);
  console.log("2a. a call with another signature than the definition's: ok");
}

// 2b. A build for a platform says once that a program that draws has none,
//     beside what else is undefined, where the link has to resolve the names.
{
  const why = "Not implemented for this program just yet. Check back later!";
  const count = (text, part) => text.split(part).length - 1;
  const refused = (request) => {
    const { meta } = pg.request("build", request);
    assert.equal(meta.ok, false);
    assert.equal(count(meta.error, why), 1, meta.error);
    assert.ok(!meta.error.includes("pg_"), meta.error);
    assert.deepEqual(meta.diagnostics.map((d) => [d.severity, d.text]), [["error", meta.error]]);
    return meta.error;
  };
  const drawing = "pg_clear(1); pg_rect(0, 0, 1, 1, 2); pg_unclip();";
  const draws = c(`int main(void) { ${drawing} return 0; }`);
  const zig = { files: [{ name: "main.zig", content: `const pg = @import("playground");
pub fn main() void {
    _ = pg.pg_init(64, 48, "zig");
    while (pg.pg_frame() != 0) pg.pg_clear(1);
}
` }] };
  for (const request of [draws, zig]) {
    for (const target of ["linux-x64", "linux-aarch64", "macos-aarch64", "windows-x64", "windows-arm64"]) {
      assert.equal(refused({ ...request, target }).split("\n").length, 1);
      assert.equal(pg.request("build", { ...request, target, binaryKind: "obj" }).meta.ok, true, target);
    }
  }
  const mixed = refused(c(`int absent(void);\nint main(void) { ${drawing} return absent(); }`));
  assert.equal(count(mixed, "undefined reference to `absent`"), 1, mixed);
  assert.equal(mixed.split("\n").length, 2, mixed);

  const lib = c(`int f(void) { ${drawing} return 0; }`);
  const start = c(`void _start(void) { ${drawing} for (;;) {} }`);
  refused({ ...lib, target: "windows-x64", binaryKind: "shared" });
  refused({ ...lib, target: "macos-aarch64", binaryKind: "shared" });
  refused({ ...lib, target: "macos-aarch64", binaryKind: "macos-bundle" });
  refused({ ...draws, target: "windows-x64", binaryKind: "win-gui" });
  refused({ ...start, binaryKind: "freestanding" });
  // An ELF shared library may leave names to the program that loads it.
  assert.equal(pg.request("build", { ...lib, binaryKind: "shared" }).meta.ok, true);
  const own = "void pg_clear(uint32_t c) { exit((int)c); }\nint main(void) { pg_clear(1); return 0; }";
  assert.equal(pg.request("build", c(own)).meta.ok, true);
  const mistyped = pg.request("build", c("void pg_cleer(int);\nint main(void) { pg_cleer(1); return 0; }")).meta.error;
  assert.match(mistyped, /^[^\n]*undefined reference to `pg_cleer`[^\n]*$/);
  console.log("2b. a build of a program that draws: ok");
}

// 3. The C library over the page's imports does what the interpreter does.
{
  const cases = {
    "arguments, environment and end of input":
      'int main(int n, char **v) { printf("%d %s %s %d %d\\n", n, v[0], v[1], getenv("HOME") == 0, getchar()); return 3; }',
    "output past its limit": 'int main(void) { for (int i = 0; i < 40000; i++) printf("line %d\\n", i); fputs("e\\n", stderr); return 0; }',
    "a temporary file, and no other": `int main(void) {
      FILE *f = tmpfile(); char b[20] = {0};
      fprintf(f, "abc %d", 5); fseek(f, 2, SEEK_SET); fgets(b, 20, f); fclose(f);
      printf("%s %d %d\\n", b, fopen("/tmp/x", "w") == 0, fopen("a.txt", "r") == 0);
      return 0; }`,
    "exit and abort": 'static void bye(void) { puts("bye"); }\nint main(void) { atexit(bye); if (getenv("X")) abort(); exit(42); }',
    abort: 'int main(void) { fputs("stop\\n", stderr); abort(); }',
  };
  for (const [name, body] of Object.entries(cases)) {
    const request = c(body, "-O -- one");
    assertSameRun(name, pg.runInterp(request), await pg.runWasm(request));
  }
  const slept = await pg.runWasm(c("int main(void) { struct timespec t = {0, 30000000}; return nanosleep(&t, 0); }"));
  assert.equal(slept.meta.exit_code, 0, slept.meta.error);
  assert.ok(slept.meta.run_ms < 25, `a sleep is not time the program ran: ${slept.meta.run_ms} ms`);
  const clocks = await pg.runWasm(c(`int main(void) { struct timespec a, b;
    clock_gettime(CLOCK_MONOTONIC, &a); struct timespec t = {0, 20000000}; nanosleep(&t, 0); clock_gettime(CLOCK_MONOTONIC, &b);
    return (b.tv_sec - a.tv_sec) * 1000 + (b.tv_nsec - a.tv_nsec) / 1000000 >= 19 && time(0) > 1700000000 ? 0 : 1; }`));
  assert.equal(clocks.meta.exit_code, 0);
  const dir = await pg.runWasm({ files: [{ name: "main.c", content: "#include <sys/stat.h>\nint main(void) { return mkdir(\"/tmp/d\", 0700); }\n" }] });
  assert.equal(dir.meta.error, "error: runtime: the playground does not supply `path_create_directory` of `wasi_snapshot_preview1`");
  // With data, a program reads it, and creates, reopens, appends to, truncates
  // and renames files of its own; /data takes no change.
  const files = `int main(void) {
    char b[32] = {0};
    FILE *f = fopen("/data/a.bin", "rb");
    fseek(f, 3, SEEK_SET); fread(b, 1, 4, f); fseek(f, 0, SEEK_END); printf("%s %ld\\n", b, ftell(f)); fclose(f);
    printf("%d", fopen("/data/a.bin", "r+") == 0 && errno == EROFS);
    printf("%d", fopen("/data/b.bin", "w") == 0 && errno == EROFS);
    printf("%d", fopen("/data/b.bin", "r") == 0 && errno == ENOENT);
    printf("%d", remove("/data/a.bin") != 0 && errno == EROFS);
    printf("%d\\n", rename("/data/a.bin", "/tmp/a") != 0 && errno == EROFS);
    f = fopen("/tmp/save.tmp", "wb"); fputs("first save", f); fclose(f);
    printf("%d\\n", rename("/tmp/save.tmp", "/tmp/save") == 0 && fopen("/tmp/save.tmp", "r") == 0 && errno == ENOENT);
    f = fopen("/tmp/save", "ab"); fputs("!", f); fclose(f);
    memset(b, 0, 32); f = fopen("/tmp/save", "rb"); fread(b, 1, 31, f); printf("%s\\n", b);
    printf("%d\\n", fputc('x', f) == EOF || fflush(f) != 0); fclose(f);
    f = fopen("/tmp/save", "wb"); fputs("2", f); fclose(f);
    memset(b, 0, 32); f = fopen("/tmp/save", "rb"); fread(b, 1, 31, f); printf("%s\\n", b); fclose(f);
    f = fopen("/tmp/other", "wb"); fputs("other", f); fclose(f);
    printf("%d", rename("/tmp/other", "/tmp/save") == 0);
    memset(b, 0, 32); f = fopen("/tmp/save", "rb"); fread(b, 1, 31, f); printf("%s", b);
    remove("/tmp/save"); printf("%d%s\\n", fopen("/tmp/save", "rb") == 0, fgets(b, 8, f) == 0 ? " open" : "");
    char *big = calloc(1, 9 << 20); f = fopen("/tmp/x", "wb");
    printf("%d", fwrite(big, 1, 9 << 20, f) == 9 << 20); printf("%d\\n", fwrite(big, 1, 9 << 20, f) < 9 << 20 && errno == ENOSPC);
    return 0; }`;
  const withFiles = c(files);
  withFiles.files[0].content = `#include <errno.h>\n${withFiles.files[0].content}`;
  const bytes = new TextEncoder().encode("abcdefghij");
  const kept = await pg.runWasm({ ...withFiles, data: [{ path: "/data/a.bin", bytes }] });
  assert.equal(kept.meta.error, "");
  assert.equal(kept.stdout, "defg 10\n11111\n1\nfirst save!\n1\n2\n1other1 open\n11\n");
  assert.equal(new TextDecoder().decode(bytes), "abcdefghij");
  console.log("3. WASI streams, files, clocks and exits: ok");
}

// 4. A fault names what happened and the function it happened in.
{
  const faults = {
    "integer division by zero in `quotient`": "__attribute__((noinline)) int quotient(int a) { return 10 / a; }\nint main(int n, char **v) { return quotient(n - 1); }",
    "out-of-bounds: memory access outside the program's memory in `peek`":
      "__attribute__((noinline)) int peek(int *p) { return *p; }\nint main(void) { return peek((int *)0x70000000); }",
    "unreachable point reached) in `stop`": "__attribute__((noinline)) int stop(int a) { if (a) __builtin_trap(); return 1; }\nint main(int n, char **v) { return stop(n); }",
    "call through an invalid function pointer in `main`": "int main(int n, char **v) { int (*f)(void) = (int (*)(void))(long)(12345 * n); return f(); }",
    // The stack is below the program's data, and a frame past it is outside
    // memory.
    "out-of-bounds: memory access outside the program's memory in `deeper`":
      "int deeper(int n) { volatile char b[1000]; b[0] = n; return deeper(n + 1) + b[0]; }\nint main(void) { return deeper(1); }",
    "null pointer dereference: load of 64 bytes at 0x0": "int main(void) { pg_init(8, 8, \"n\"); pg_blit(0, 4, 4); return 0; }",
  };
  for (const [want, body] of Object.entries(faults)) {
    const { meta } = await pg.runWasm(c(`${body}\n`));
    assert.equal(meta.ok, false);
    assert.ok(meta.error.startsWith("error: runtime: ") && meta.error.endsWith(want), `${meta.error} for ${want}`);
  }
  // What the engine does not detect, and the interpreter does.
  const nullRead = c("__attribute__((noinline)) int peek(int *p) { return *p; }\nint main(int n, char **v) { return peek((int *)(long)(n - 1)) & 0; }");
  assert.match(pg.runInterp(nullRead).meta.error, /null pointer dereference/);
  assert.equal((await pg.runWasm(nullRead)).meta.exit_code, 0);
  console.log("4. faults: ok");
}

// 5. The interpreter runs what asks for it or does not build for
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
  console.log("5. the choice of the engine: ok");
}

// site/worker.js with the module loaded: `next` resolves to its next message
// of a type, and `inbox` holds those not asked for.
async function openWorker(url) {
  const worker = startSiteWorker(url);
  const inbox = [];
  let wake = null;
  worker.on("message", (m) => (inbox.push(m), wake?.()));
  const next = async (type) => {
    for (;;) {
      const at = inbox.findIndex((m) => m.type === type || m.type === "error");
      if (at >= 0) return inbox.splice(at, 1)[0];
      await new Promise((resolve) => (wake = resolve));
    }
  };
  await next("loaded");
  worker.postMessage({ type: "init", module: pg.module });
  assert.equal((await next("ready")).type, "ready");
  return { worker, inbox, next };
}

// 6. site/worker.js: a run by each engine answers with the same messages, a
//    stop drops a waiting program, and a fault leaves the worker as it was.
{
  const { worker, inbox, next } = await openWorker();
  const run = (id, engine, body) =>
    worker.postMessage({ type: "run", id, mode: "run", engine, target: "linux-x64", binaryKind: "exe", activeFile: "main.c", ...c(body) });
  const loop = 'int main(void) { int f = 0; pg_init(8, 8, "loop"); while (pg_frame()) { pg_clear(f); printf("%d\\n", f++); } return f; }';
  const seen = {};
  for (const [id, engine] of [[1, "interp"], [2, "auto"], [3, "wasm"]]) {
    run(id, engine, loop);
    for (let f = 0; f < 3; f++) {
      const { meta } = await next("run_suspended");
      assert.equal(meta.suspend_tag, 1);
      worker.postMessage({ type: "gfx_tick", id, input: { dt: 0.016, stop: f === 2 } });
    }
    const { meta } = await next("result");
    const text = inbox.filter((m) => m.type === "stream").map((m) => m.text).join("");
    const frames = inbox.filter((m) => m.type === "gfx_frame").map((m) => Buffer.from(m.cmdBuf).toString("hex"));
    inbox.length = 0;
    seen[engine] = JSON.stringify([meta.exit_code, meta.gfx_used, text, frames]);
    assert.equal(meta.engine, engine === "interp" ? "interp" : "wasm");
    assert.equal(meta.exit_code, 2);
  }
  assert.equal(seen.auto, seen.interp);
  assert.equal(seen.wasm, seen.interp);

  run(4, "wasm", loop);
  await next("run_suspended");
  worker.postMessage({ type: "run_stop" });
  worker.postMessage({ type: "gfx_tick", id: 4, input: {} });
  run(5, "wasm", "int main(void) { return *(volatile int *)0x70000000; }");
  const fault = await next("result");
  assert.equal(fault.id, 5);
  assert.match(fault.meta.error, /out-of-bounds/);
  run(6, "auto", "int main(void) { return 9; }");
  assert.equal((await next("result")).meta.exit_code, 9);
  assert.ok(!inbox.some((m) => m.id === 4 && m.type === "result"), "a stopped run has no result");
  await worker.terminate();
  console.log("6. site/worker.js under each engine: ok");
}

// 7. Where WebAssembly.Suspending is missing the interpreter runs a program,
//    and a run that insists on WebAssembly is an error.
{
  const site = JSON.stringify(new URL("./site/worker.js", import.meta.url).href);
  const source = `self.location = { href: ${site} }; delete WebAssembly.Suspending; await import(${site});`;
  const { worker, next } = await openWorker(`data:text/javascript,${encodeURIComponent(source)}`);
  const run = { type: "run", mode: "run", target: "linux-x64", binaryKind: "exe", activeFile: "main.c", ...c("int main(void) { return 9; }") };
  worker.postMessage({ ...run, id: 1, engine: "auto" });
  const { meta } = await next("result");
  assert.deepEqual([meta.exit_code, meta.engine], [9, "interp"]);
  assert.match(meta.engine_note, /WebAssembly\.Suspending/);
  worker.postMessage({ ...run, id: 2, engine: "wasm" });
  assert.match((await next("error")).message, /the Wasm engine cannot run this: .*WebAssembly\.Suspending/);
  await worker.terminate();
  console.log("7. a browser without suspension: ok");
}

// 8. A name that several files define: the engines take the definition the
//    native link takes, and refuse the files it refuses.
{
  const weak = "__attribute__((weak))";
  const calls = (name) => `int ${name}(void);\nint main(void) { return ${name}(); }\n`;
  const twice = null;
  const cases = {
    "function in a.c and b.c": [twice, calls("f"), "int f(void) { return 1; }", "int f(void) { return 2; }"],
    "function in main.c and a.c": [twice, "int f(void) { return 1; }\nint main(void) { return f(); }", "int f(void) { return 2; }"],
    "variable in a.c and b.c": [twice, "extern int v;\nint main(void) { return v; }", "int v = 1;", "int v = 2;"],
    "variable in main.c and a.c": [twice, "int v = 1;\nint main(void) { return v; }", "int v = 2;"],
    "tentative definitions": [twice, "int v;\nint main(void) { return v; }", "int v;"],
    "function and variable": [twice, calls("f"), "int f(void) { return 1; }", "int f = 2;"],
    "libc function in main.c": [42, '#include <string.h>\nint atoi(const char *s) { return 42; }\nint main(void) { return atoi("7"); }'],
    "libc function in a.c": [42, 'int atoi(const char *);\nint main(void) { return atoi("7"); }', "int atoi(const char *s) { return 42; }"],
    "libc function in a.c that the library calls": [97,
      '#include <stdio.h>\nint main(void) { char b[8]; sprintf(b, "%s", "abc"); return b[0]; }',
      "#include <stddef.h>\nsize_t strlen(const char *s) { size_t n = 0; while (s[n]) n++; return n; }"],
    "weak and strong": [2, calls("f"), `${weak} int f(void) { return 1; }`, "int f(void) { return 2; }"],
    "weak function in main.c": [2, `${weak} int f(void) { return 1; }\nint main(void) { return f(); }`, "int f(void) { return 2; }"],
    "weak variable in main.c": [2, `${weak} int v = 1;\nint main(void) { return v; }`, "int v = 2;"],
    "weak function beside its caller": [2, calls("g"), `${weak} int f(void) { return 1; }\nint g(void) { return f(); }`, "int f(void) { return 2; }"],
    "strong function before the weak one": [2, calls("g"), "int f(void) { return 2; }", `${weak} int f(void) { return 1; }\nint g(void) { return f(); }`],
    "weak variable beside its reader": [2, calls("g"), `${weak} int v = 1;\nint g(void) { return v; }`, "int v = 2;"],
    "weak in main.c, called from a.c": [2, `${weak} int f(void) { return 1; }\n${calls("g")}`, "int f(void);\nint g(void) { return f(); }", "int f(void) { return 2; }"],
    "two weak functions": [1, calls("f"), `${weak} int f(void) { return 1; }`, `${weak} int f(void) { return 2; }`],
    "static functions of one name": [12, "int g(void), h(void);\nint main(void) { return 10 * g() + h(); }",
      "static int f(void) { return 1; }\nint g(void) { return f(); }", "static int f(void) { return 2; }\nint h(void) { return f(); }"],
  };
  for (const [name, [want, ...texts]] of Object.entries(cases)) {
    const files = texts.map((content, i) => ({ name: ["main.c", "a.c", "b.c"][i], content: `${content}\n` }));
    const runs = { interp: pg.runInterp({ files }).meta, wasm: (await pg.runWasm({ files })).meta };
    const native = pg.request("build", { files }).meta;
    if (want === twice) {
      for (const [by, meta] of Object.entries({ ...runs, native })) assert.match(`${meta.error}`, /`[fv]`.*B6011/, `${name}: ${by}`);
      continue;
    }
    assert.ok(native.ok, `${name}: ${native.error}`);
    for (const [by, meta] of Object.entries(runs)) assert.equal(meta.exit_code, want, `${name}: ${by}: ${meta.error}`);
  }
  // A Fortran COMMON block is a weak definition; a C file or BLOCK DATA has a strong one.
  const block = "  integer :: n, k\n  common /blk/ n, k\n";
  const main = { name: "main.f90", content: `program p\n${block}  integer :: f\n  n = n + 1\n  stop f() + n\nend program\n` };
  const f90 = { name: "f.f90", content: `integer function f()\n${block}  k = 5\n  f = 10 * n + k\nend function\n` };
  const data = { name: "d.f90", content: `block data\n${block}  data n /6/\nend block data\n` };
  const c = (decl) => ({ name: "a.c", content: `${decl};\nint f_(void) { blk_.k = 5; return 10 * blk_.n + blk_.k; }\n` });
  const type = "struct { int n, k; } blk_";
  for (const [want, ...files] of [[16, main, f90], [16, main, c(`extern ${type}`)], [82, main, c(`${type} = {6, 0}`)], [82, main, f90, data]]) {
    const names = files.map((f) => f.name).join(" ");
    assert.equal(pg.runInterp({ files }).meta.exit_code, want, `COMMON in ${names}: interp`);
    assert.equal((await pg.runWasm({ files })).meta.exit_code, want, `COMMON in ${names}: wasm`);
  }
  console.log("8. a name that several files define: ok");
}

console.log("all Wasm engine checks passed");
