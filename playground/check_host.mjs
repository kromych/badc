// Checks of what a host other than the page uses: the module's exports and
// requests called directly, the highlighter's tokens, and site/worker.js in
// a worker thread.
//   node playground/check_host.mjs
// Needs site/badc_playground.wasm (built by `python3 playground/build.py`).
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { callExport, decodeRunReply, encodeRunRequest } from "./site/protocol.js";
import { ProgramHost } from "./site/program.js";
import * as hl from "./site/highlight.js";
import { isCompilableFilename } from "./site/projects.js";
import { MAX_PROJECT_BYTES, MAX_PROJECT_FILES } from "./site/limits.js";
import { Playground, assertSameRun } from "./engines.mjs";
import { startSiteWorker } from "./worker_thread.mjs";

const SITE = new URL("./site/", import.meta.url);
const wasmModule = await WebAssembly.compile(await readFile(new URL("badc_playground.wasm", SITE)));

let stdout = "";
const decoder = new TextDecoder("utf-8");
const wasm = (
  await WebAssembly.instantiate(wasmModule, {
    env: {
      ...new ProgramHost().moduleImports(),
      host_now_ms: () => performance.now(),
      host_epoch_secs: () => BigInt(Math.floor(Date.now() / 1000)),
      host_write: (fd, ptr, len) => {
        if (fd === 1) stdout += decoder.decode(new Uint8Array(wasm.memory.buffer, ptr, len).slice(), { stream: true });
      },
      host_gfx_submit: () => {},
    },
  })
).exports;

function request({ mode = "run", flags = "", files, activeFile = files[0].name }) {
  stdout = "";
  const req = encodeRunRequest({ mode, target: "linux-x64", flags, source: "", binaryKind: "exe", files, activeFile });
  const { meta } = decodeRunReply(callExport(wasm, wasm.wasm_run, req));
  return { meta, stdout };
}

for (const ext of ["mod", "def", "m2", "mi", "M2", "MI"]) {
  const name = `Main.${ext}`;
  assert.equal(hl.langForFilename(name), "modula2");
  assert.equal(isCompilableFilename(name), true);
  const { meta } = request({ mode: "check", files: [{ name, content: "MODULE Main; BEGIN END Main." }] });
  assert.equal(meta.ok, true, `${name}: ${meta.error}`);
}
assert.equal(hl.langForFilename("p.h", "zig"), "c");
assert.equal(isCompilableFilename("p.h"), false);
assert.equal(isCompilableFilename("p.sx"), true);
assert.equal(isCompilableFilename("p.SX"), false);

const RETURN_7 = "int main(void) { return 7; }\n";

// 1. A project's source bytes and file count: the page's caps, a host's
//    caps from wasm_set_limits, the hard caps, and 0 for the page's again.
{
  const padded = (bytes) => [{ name: "main.c", content: `/* ${"x".repeat(bytes)} */\n${RETURN_7}` }];
  assert.equal(request({ files: padded(MAX_PROJECT_BYTES - 1024) }).meta.exit_code, 7);
  const big = padded(MAX_PROJECT_BYTES);
  const refused = `exceeds the ${MAX_PROJECT_BYTES}-byte (${MAX_PROJECT_BYTES / 1024} KiB) limit`;
  assert.ok(request({ files: big }).meta.error.includes(refused));
  const many = Array.from({ length: MAX_PROJECT_FILES }, (_, i) => ({ name: `f${i}.h`, content: "" }));
  many.unshift({ name: "main.c", content: RETURN_7 });
  assert.ok(request({ files: many }).meta.error.includes(`maximum of ${MAX_PROJECT_FILES} files`));

  wasm.wasm_set_limits(2 * MAX_PROJECT_BYTES, 2 * MAX_PROJECT_FILES);
  assert.equal(request({ files: big }).meta.exit_code, 7);
  assert.equal(request({ files: many }).meta.exit_code, 7);

  // One module per file: 200 modules of two files, each importing the next.
  const modules = Array.from({ length: 200 }, (_, i) => {
    const [name, next] = [`Unit${i}`, `Unit${i + 1}`];
    const more = i < 199;
    return [
      { name: `${name}.def`, content: `DEFINITION MODULE ${name};\nPROCEDURE Sum(): INTEGER;\nEND ${name}.\n` },
      { name: `${name}.mod`, content: `IMPLEMENTATION MODULE ${name};\n${more ? `IMPORT ${next};\n` : ""}` +
        `PROCEDURE Sum(): INTEGER;\nBEGIN\n  RETURN ${i}${more ? ` + ${next}.Sum()` : ""}\nEND Sum;\nEND ${name}.\n` },
    ];
  }).flat();
  modules.unshift({ name: "Main.mod", content: "MODULE Main;\nFROM Unit0 IMPORT Sum;\nFROM SWholeIO IMPORT WriteInt;\nBEGIN\n  WriteInt(Sum(), 0)\nEND Main.\n" });
  wasm.wasm_set_limits(0, 0);
  const many200 = request({ files: modules });
  assert.equal(many200.meta.exit_code, 0, many200.meta.error);

  wasm.wasm_set_limits(0xffffffff, 0xffffffff);
  const past = [{ name: "main.c", content: `/* ${"x".repeat(16 << 20)} */\n${RETURN_7}` }];
  assert.match(request({ files: past }).meta.error, /exceeds the 16777216-byte/);

  wasm.wasm_set_limits(0, 0);
  assert.ok(request({ files: big }).meta.error.includes(refused));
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

// 4. A check request takes each unit through its front end: nothing runs, no
//    entry point is needed, and every unit's diagnostics come back.
//    `-fsyntax-only` turns a run into a check; `-E` takes precedence.
{
  const files = [
    { name: "main.c", content: 'int puts(const char *);\nint main(void) { puts("ran"); int unused; return 0; }\n' },
    { name: "bad.c", content: "int f(void) { return y; }\n" },
  ];
  const checked = request({ mode: "check", files, flags: "-Wall" });
  assert.equal(checked.meta.mode, "check");
  assert.equal(checked.meta.ok, false);
  assert.equal(checked.stdout, "");
  const where = checked.meta.diagnostics.map((d) => `${d.file}:${d.line}:${d.column}:${d.severity}:${d.code}`);
  assert.deepEqual(where, ["main.c:2:35:warning:B2001", "bad.c:1:22:error:B2022"]);
  assert.match(checked.meta.error, /1 error/);

  const lib = request({ mode: "check", files: [{ name: "lib.c", content: "int f(void) { return 1; }\n" }] });
  assert.equal(lib.meta.ok, true, JSON.stringify(lib.meta));
  assert.deepEqual(lib.meta.diagnostics, []);
  assert.equal(request({ files: files.slice(0, 1), flags: "-fsyntax-only" }).meta.mode, "check");
  assert.equal(request({ files: files.slice(0, 1), flags: "-fsyntax-only -E" }).meta.mode, "pp");
  assert.equal(request({ mode: "check", files: files.slice(0, 1), flags: "-S" }).meta.mode, "check");

  const zig = request({ mode: "check", files: [{ name: "main.zig", content: "pub fn main() void {\n    x = 1;\n}\n" }] });
  assert.equal(zig.meta.ok, false);
  const at = (d) => [d.file, d.line, d.column, d.code, d.rendered.split("\n")[0]];
  assert.deepEqual(at(zig.meta.diagnostics[0]), [
    "main.zig",
    2,
    5,
    "B2021",
    "main.zig:2:5: error: undeclared identifier `x` [B2021] [invalid-declaration]",
  ]);
  const rust = request({ mode: "check", files: [{ name: "main.rs", content: "fn main() {\n    x = 1;\n}\n" }] });
  assert.equal(rust.meta.ok, false);
  assert.deepEqual(at(rust.meta.diagnostics[0]).slice(0, 4), ["main.rs", 2, 5, "B2021"]);
  const f90 = request({ mode: "check", files: [{ name: "p.f90", content: "program p\n  x = = 1\nend program p\n" }] });
  assert.equal(f90.meta.ok, false);
  assert.deepEqual(at(f90.meta.diagnostics[0]).slice(0, 4), ["p.f90", 2, 7, "B2020"]);
  console.log("4. check requests: ok");
}

// 5. tokenizeCode: the tokens highlightCode renders, as offsets into the source.
{
  const samples = {
    c: ['// c\nint x = 0x1F; char *s = "a\\n";\n',
      [["cmt", "// c"], ["type", "int"], ["op", "="], ["num", "0x1F"], ["type", "char"], ["op", "*"], ["op", "="],
        ["str", '"a'], ["esc", "\\n"], ["str", '"']]],
    modula2: ["(* c *) VAR x: INTEGER; BEGIN x := 0FFH; WriteString('a') END M.\n",
      [["cmt", "(* c *)"], ["kw", "VAR"], ["op", ":"], ["type", "INTEGER"], ["kw", "BEGIN"], ["op", ":="],
        ["num", "0FFH"], ["fn", "WriteString"], ["str", "'a'"], ["kw", "END"]]],
    hare: ['// c\nlet s: str = "a\\tb"; let n = 1_000u32;\n',
      [["cmt", "// c"], ["kw", "let"], ["op", ":"], ["type", "str"], ["op", "="], ["str", '"a'], ["esc", "\\t"],
        ["str", 'b"'], ["kw", "let"], ["op", "="], ["num", "1_000u32"]]],
    c3: ['/* c */ fn int main() { String s = "a\\x41"; return 0x10; }\n',
      [["cmt", "/* c */"], ["kw", "fn"], ["type", "int"], ["fn", "main"], ["type", "String"], ["op", "="],
        ["str", '"a'], ["esc", "\\x41"], ["str", '"'], ["kw", "return"], ["num", "0x10"]]],
    zig: ["// c\nconst x: u8 = 'a'; const s = \"a\\u{41}\";\n",
      [["cmt", "// c"], ["kw", "const"], ["op", ":"], ["type", "u8"], ["op", "="], ["str", "'a'"], ["kw", "const"],
        ["op", "="], ["str", '"a'], ["esc", "\\u{41}"], ["str", '"']]],
    fortran: ["! c\nprogram p\n  real :: x = 1.5d0\n  print *, 'it''s', x .gt. 1.0\nend program\n",
      [["cmt", "! c"], ["kw", "program"], ["type", "real"], ["op", "::"], ["op", "="], ["num", "1.5d0"],
        ["kw", "print"], ["op", "*"], ["str", "'it''s'"], ["op", ".gt."], ["num", "1.0"], ["kw", "end"],
        ["kw", "program"]]],
    rust: ["// c\n#[inline]\nfn f<'a>(s: &'a str) -> char { println!(\"{}\\n\", 1_0u8); 'x' }\n",
      [["cmt", "// c"], ["pp", "#[inline"], ["kw", "fn"], ["op", "<"], ["macro", "'a"], ["op", ">"], ["op", ":"],
        ["op", "&"], ["macro", "'a"], ["type", "str"], ["op", "->"], ["type", "char"], ["macro", "println!"],
        ["str", '"{}'], ["esc", "\\n"], ["str", '"'], ["num", "1_0u8"], ["str", "'x'"]]],
    asm: ['# c\n  movq $7, %rax\n  .ascii "a\\n"\n1: b 1b\n',
      [["cmt", "# c"], ["kw", "movq"], ["num", "$7"], ["type", "%rax"], ["pp", ".ascii"], ["str", '"a'],
        ["esc", "\\n"], ["str", '"'], ["fn", "1:"], ["kw", "b"], ["num", "1b"]]],
  };
  assert.deepEqual(Object.keys(samples).sort(), Object.keys(hl.LANGUAGES).sort());
  for (const [lang, [src, want]] of Object.entries(samples)) {
    const tokens = hl.tokenizeCode(src, lang);
    let prev = 0;
    for (const t of tokens) {
      assert.ok(hl.TOKEN_KINDS.includes(t.kind) && prev <= t.start && t.start < t.end, `${lang}: ${JSON.stringify(t)}`);
      prev = t.end;
    }
    assert.deepEqual(tokens.map((t) => [t.kind, src.slice(t.start, t.end)]), want, lang);
  }
  assert.deepEqual(hl.tokenizeCode("int x;", "none"), hl.tokenizeCode("int x;", "c"));
  // Fixed form, chosen by the file name: column-1 and leading-`!` comments,
  // the label, the column-6 continuation mark, and the ignored columns past 72.
  const fixed = `C     PRINT THE SUM\n   10 X = 1\n     &  + 2\n      Y = 3${" ".repeat(61)}TRAILER\n   ! note\n`;
  const fixedTokens = (name) => hl.tokenizeCode(fixed, "fortran", name).map((t) => [t.kind, fixed.slice(t.start, t.end)]);
  assert.deepEqual(fixedTokens("old.f"), [
    ["cmt", "C     PRINT THE SUM"], ["num", "10"], ["op", "="], ["num", "1"], ["op", "&"], ["op", "+"],
    ["num", "2"], ["op", "="], ["num", "3"], ["cmt", "TRAILER"], ["cmt", "! note"],
  ]);
  assert.deepEqual(fixedTokens("OLD.FOR"), fixedTokens("old.f"));
  assert.notDeepEqual(fixedTokens("new.f90"), fixedTokens("old.f"));
  assert.ok(Object.isFrozen(hl.TOKEN_KINDS));
  console.log("5. tokenizeCode in each language: ok");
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

// 6. The worker applies the caps an init message carries.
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
  console.log("6. worker: init limits: ok");
}

// 7. Each directory that holds .ha files is a Hare module: what it does not
//    export is its own, @symbol names and `use` reach across, and a message
//    names the file with its directory.
{
  const ha = (files) => Object.entries(files).map(([name, content]) => ({ name, content }));
  const diags = (files) => {
    const { meta } = request({ files: ha(files) });
    assert.equal(meta.ok, false, JSON.stringify(meta));
    return meta.diagnostics.map((d) => d.rendered.replace(/ \[B\d+\][^]*/, ""));
  };
  const part = (name, n) => `let count: int = ${n};
fn step(by: int) int = { count += by; return count; };
@init fn setup() void = { step(1); };
export @symbol("${name}") fn ${name}() int = step(${n});
`;
  const main = `use area = geo::shape;
@symbol("left") fn left() int;
@symbol("right") fn right() int;
@symbol("putchar") fn putchar(c: int) int;
fn put(n: int) void = {
	if (n > 9) put(n / 10);
	putchar(48 + n % 10);
};
export fn main() void = {
	const s = area::square { side = area::UNIT * 3 };
const line = [left(), right(), area::cover(&s), 2];
	for (let n .. line) put(n);
};
`;
  const project = {
    "main.ha": main,
    "left/unit.ha": part("left", 10),
    "right/unit.ha": part("right", 20),
    "geo/shape/a.ha": "use geo::unit;\nexport def UNIT: int = unit::ONE;\nexport type square = struct { side: int };\n",
    "geo/shape/b.ha": "export fn cover(s: *square) int = s.side * s.side;\n",
    "geo/unit/unit.ha": "export def ONE: int = 1;\n",
  };
  const pg = await Playground.load(wasmModule);
  const interp = pg.runInterp({ files: ha(project) });
  assert.equal(interp.meta.exit_code, 0, JSON.stringify(interp.meta));
  assert.equal(interp.stdout, "214192");
  assertSameRun("Hare modules", interp, await pg.runWasm({ files: ha(project) }));

  // A runtime function one module defines serves them all.
  const runtime = { files: ha({
    "main.ha": `@symbol("same") fn same(a: str, b: str) bool;
export fn main() void = if (!same("a", "b")) abort("not the project's own runtime");
`,
    "text/text.ha": 'export @symbol("same") fn same(a: str, b: str) bool = a == b;\n',
    "runtime/runtime.ha": 'export @symbol("rt.strcmp") fn equal(a: str, b: str) bool = true;\n',
  }) };
  assert.equal(pg.runInterp(runtime).meta.exit_code, 0);
  assert.equal((await pg.runWasm(runtime)).meta.exit_code, 0);

  const twice = { files: ha({ ...project, "again/unit.ha": part("left", 20) }) };
  const refused = (await pg.runWasm(twice)).meta.error;
  assert.ok(refused.includes("duplicate symbol `left` (defined in `again/unit.ha` and `left/unit.ha`)"), refused);
  assert.deepEqual(diags({ ...project, "right/unit.ha": "\nfn f() int = nothing;\n" }),
    ["right/unit.ha:2: error: undefined identifier 'nothing'"]);
  assert.deepEqual(diags({ ...project, "right/unit.ha": "use fmt;\n" }),
    ["right/unit.ha:1: error: cannot find module 'fmt': the project has no such directory of .ha files"]);
  assert.deepEqual(diags({ ...project, "geo/unit/unit.ha": "use geo::shape;\nexport def ONE: int = 1;\n" }),
    ["geo/shape/a.ha:1: error: circular use of module 'geo::unit'"]);
  // A module no other uses exports plain names: `main`, and those C reads.
  const plain = { files: ha({
    "src/main.ha": "export let start: int = 5;\n@symbol(\"finish\") fn finish() void;\nexport fn main() void = { part(); finish(); };\n",
    "src/part.ha": "fn part() void = { start += 2; };\n",
    "end.c": "#include <stdlib.h>\nextern int start;\nvoid finish(void) { exit(start); }\n",
  }) };
  assert.equal(pg.runInterp(plain).meta.exit_code, 7);
  assert.equal((await pg.runWasm(plain)).meta.exit_code, 7);
  console.log("7. Hare modules by directory: private names, @symbol, use, messages: ok");
}

// 7b. A project has one Rust crate. It starts at the nearest `main.rs`, else
//     `lib.rs`, from the active file's directory up, else at the active file;
//     its modules are in files where the Reference says (items.mod.outlined).
{
  const rs = (tree) => Object.entries(tree).map(([name, content]) => ({ name, content }));
  const exit = (code) => `fn main() { std::process::exit(${code}); }\n`;
  const crate = rs({
    "app/main.rs": `mod shape; #[path = "odd/place.rs"] mod other;\n${exit("shape::square::area(3) + other::ONE")}`,
    "app/shape.rs": "pub mod square;\n",
    "app/shape/square.rs": 'pub fn area(side: i32) -> i32 { side * side * include!("one.in") }\n',
    "app/shape/one.in": "1",
    "app/odd/place.rs": "pub const ONE: i32 = 1;\n",
    "app/tool.rs": exit(5),
    "solo.rs": exit(6),
    "solo/lib.rs": "pub fn unused() {}\n",
  });
  const started = [
    ["app/main.rs", 10], ["app/shape/square.rs", 10], ["app/odd/place.rs", 10], ["app/tool.rs", 10], ["solo.rs", 6],
  ];
  for (const [activeFile, code] of started) {
    const { meta } = request({ files: crate, activeFile });
    assert.equal(meta.exit_code, code, `${activeFile}: ${meta.error}`);
  }
  assert.equal(request({ files: crate.filter((f) => f.name !== "app/main.rs"), activeFile: "app/tool.rs" }).meta.exit_code, 5);
  // Beside a program in C, the crate is the one with a root's name.
  const mixed = [
    { name: "main.c", content: "int seven(void);\nint main(void) { return seven(); }\n" },
    ...rs({ "a.rs": exit(1), "lib.rs": '#[unsafe(no_mangle)] pub extern "C" fn seven() -> i32 { 7 }\n' }),
  ];
  assert.equal(request({ files: mixed }).meta.exit_code, 7);
  const lost = request({ files: rs({ "main.rs": "mod gone;\nfn main() {}\n" }), mode: "check" }).meta.diagnostics[0];
  assert.deepEqual([lost.file, lost.line, lost.text], ["main.rs", 1, "file not found for module `gone`: neither `gone.rs` nor `gone/mod.rs` exists"]);
  console.log("7b. Rust crates by the active file: roots, files of modules, C beside: ok");
}

// 8. An option goes to the units whose language takes it. One that no unit
//    takes is reported once, unless the flags turn the warning off.
{
  const hare = { name: "main.ha", content: "export fn main() void = void;\n" };
  const c = { name: "part.c", content: "int part(void) { return N; }\n" };
  const run = (flags, files, mode) => request({ mode, flags, files }).meta;
  const warnings = (flags, files, mode) => {
    const meta = run(flags, files, mode);
    assert.ok(meta.ok, JSON.stringify(meta));
    return meta.diagnostics.map((d) => `${d.severity}: ${d.text}`);
  };
  const unused = (option, languages) => `warning: \`${option}\` has no effect here: it applies to ${languages} sources`;
  for (const mode of ["run", "run-wasm", "asm", "build", "check"]) {
    assert.deepEqual(warnings("-O -fwrapv -DN=1", [hare, c], mode), [], mode);
    assert.deepEqual(warnings("-O -Wall -fwrapv -fwrapv -D N=1 --m2-no-checks", [hare], mode), [
      unused("-fwrapv", "C"),
      unused("-D N=1", "C, preprocessed assembly, and Fortran"),
      unused("--m2-no-checks", "Modula-2"),
    ], mode);
  }
  for (const off of ["-w", "-Wno-unused-command-line-argument"]) assert.deepEqual(warnings(`-fwrapv ${off}`, [hare]), []);
  assert.equal(run("-fwrapv -Werror", [hare]).ok, false);
  console.log("8. options per language, and those no unit takes: ok");
}

// 9. Link a cold runtime, then change the entry without changing the
//    target or optimization level. Division needs a compiler-rt helper.
{
  const pg = await Playground.load(wasmModule);
  const files = (entry) => [{
    name: "main.c",
    content: `volatile unsigned __int128 a = 33, b = 4;
int ${entry}(void) { return (int)(a / b); }
`,
  }];
  for (const [target, magic] of [["windows-x64", "MZ"], ["linux-x64", "\x7fELF"]]) {
    for (const level of ["-O0", "-O"]) {
      for (const entry of ["custom_start", "main"]) {
        const flags = entry === "main" ? level : `${level} --entry ${entry}`;
        const { meta, binary } = pg.request("build", { target, flags, files: files(entry) });
        assert.ok(meta.ok, `${target} ${flags}: ${meta.error}`);
        assert.equal(Buffer.from(binary).subarray(0, magic.length).toString(), magic);
      }
    }
  }
  const wasi = await pg.runWasm({ flags: "--entry custom_start", files: files("custom_start") });
  assert.equal(wasi.meta.exit_code, 8, JSON.stringify(wasi.meta));
  console.log("9. runtime entry overrides and compiler-rt: ok");
}

console.log("all playground host checks passed");
