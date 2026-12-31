// The project a request sends, entry points, and flag composition.
import assert from "node:assert/strict";
import { mkdirSync, writeFileSync } from "node:fs";
import path from "node:path";
import { findEntryPoints } from "../src/languages.mjs";
import { collectProject, isModula2Text } from "../src/project.mjs";
import { composeFlags, expandPath } from "../src/settings.mjs";

function tree(ctx, files) {
  const dir = ctx.tempDir();
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(dir, name)), { recursive: true });
    writeFileSync(path.join(dir, name), text);
  }
  return dir;
}

export const tests = [
  [
    "a directory's sources, an unsaved buffer, and the files they include",
    (ctx) => {
      const dir = tree(ctx, {
        "app/main.c": '#include "util.h"\n#include <ext.h>\nint main(void) { return 0; }\n',
        "app/util.h": '#include "deep/more.h"\n',
        "app/deep/more.h": "\n",
        "app/other.c": "int other;\n",
        "app/notes.txt": "x",
        "inc/ext.h": "#define EXT 1\n",
      });
      const main = path.join(dir, "app/main.c");
      const p = collectProject({
        activeFilePath: main,
        activeContent: '#include "util.h"\n#include <ext.h>\nint main(void) { return 1; }\n',
        includePaths: [path.join(dir, "inc")],
      });
      assert.equal(p.activeFile, "main.c");
      assert.deepEqual(p.files.map((f) => f.name).sort(), ["__badc_inc_0/ext.h", "deep/more.h", "main.c", "other.c", "util.h"]);
      assert.match(p.files.find((f) => f.name === "main.c").content, /return 1/);
      assert.deepEqual(p.includeDirs, ["__badc_inc_0"]);
      assert.equal(p.virtualToFs.get("__badc_inc_0/ext.h"), path.join(dir, "inc/ext.h"));

      const single = collectProject({ activeFilePath: main, scope: "singleFile" });
      assert.deepEqual(single.files.map((f) => f.name).sort(), ["deep/more.h", "main.c", "util.h"]);
      const ws = collectProject({ activeFilePath: main, workspaceRoot: dir, scope: "workspace" });
      assert.equal(ws.activeFile, "app/main.c");
      assert.ok(ws.files.some((f) => f.name === "inc/ext.h"));
    },
  ],
  [
    "Fortran INCLUDE, Zig @import, and Fortran module files",
    (ctx) => {
      const dir = tree(ctx, {
        "f/p.f90": "program p\n  include 'consts.fi'\nend program p\n",
        "f/consts.fi": "integer, parameter :: n = 3\n",
        "f/geom.mod": "!BADC_F90_MOD v1\n",
        "f/Lib.mod": "(* lib *) IMPLEMENTATION MODULE Lib;\nEND Lib.\n",
        "z/main.zig": 'const m = @import("sub/m.zig");\npub fn main() void {}\n',
        "z/sub/m.zig": 'pub const data = @embedFile("d.txt");\n',
        "z/sub/d.txt": "data",
      });
      const f = collectProject({ activeFilePath: path.join(dir, "f/p.f90") });
      assert.deepEqual(f.files.map((x) => x.name).sort(), ["Lib.mod", "consts.fi", "p.f90"]);
      const z = collectProject({ activeFilePath: path.join(dir, "z/main.zig"), scope: "singleFile" });
      assert.deepEqual(z.files.map((x) => x.name), ["main.zig", "sub/m.zig", "sub/d.txt"]);
      assert.equal(isModula2Text("(* a (* b *) *)\nDEFINITION MODULE X;"), false);
      assert.equal(isModula2Text("(* a *)\nDEFINITION MODULE X;"), true);
    },
  ],
  [
    "a Rust request has the files that the root of the active file's crate reaches",
    (ctx) => {
      const crate = {
        "c/main.rs": `// mod no; /* mod no; /* */ mod no; */
          /* mod no; /* mod no; */ mod no; */ const S: &str = r#"mod no; "quoted" mod no;"#; const C: char = '"';
          mod a; pub(crate) mod b; mod c { fn f<'a>(x: &'a str) { if x == "}" {} } mod d; #[path = "o.rs"] mod e; }
          #[cfg(unix)] #[path = "x/y.rs"] mod p; #[path = "dir"] mod i { mod j; } mod r#type;`,
        "c/a.rs": 'mod f; mod g { mod h; #[path = "z.rs"] mod z; } #[path = "k.rs"] mod k;',
        "c/a/f.rs": 'include!("part.in"); const T: &str = include_str!("../text.txt");',
        "c/a/part.in": "mod next;",
        "c/a/next.rs": "",
        "c/text.txt": "mod no;",
        "c/a/g/h.rs": "",
        "c/a/g/z.rs": "",
        "c/k.rs": "",
        "c/b/mod.rs": "mod f; mod g { mod h; }",
        "c/b/f.rs": "",
        "c/b/g/h.rs": "",
        "c/c/d.rs": "",
        "c/c/o.rs": "",
        "c/x/y.rs": "mod q;",
        "c/x/q.rs": "",
        "c/dir/j.rs": "",
        "c/type.rs": "",
      };
      const dir = tree(ctx, { ...crate, "c/no.rs": "", "c/tool.rs": "mod k;\nfn main() {}\n", "c/tool/k.rs": "", "c/helper.c": "int h;\n" });
      const names = (p) => p.files.map((f) => f.name).sort();
      const want = Object.keys(crate).map((f) => f.slice(2)).sort();
      for (const active of ["c/main.rs", "c/a/g/z.rs", "c/x/q.rs", "c/type.rs"]) {
        const p = collectProject({ activeFilePath: path.join(dir, active), scope: "singleFile" });
        assert.deepEqual([p.activeFile, p.crateRoot], ["main.rs", path.join(dir, "c/main.rs")], active);
        assert.deepEqual(names(p), want, active);
      }
      // One file beside a crate is a crate of its own, whose modules are beside
      // it as those of every root; C beside it is sent.
      const tool = collectProject({ activeFilePath: path.join(dir, "c/tool.rs") });
      assert.deepEqual([tool.activeFile, names(tool)], ["tool.rs", ["helper.c", "k.rs", "tool.rs"]]);
      const c = collectProject({ activeFilePath: path.join(dir, "c/helper.c") });
      assert.deepEqual([c.activeFile, c.crateRoot], ["helper.c", path.join(dir, "c/main.rs")]);
      assert.deepEqual(names(c), ["helper.c", ...want].sort());
    },
  ],
  [
    "a Rust crate with files above its root, unsaved modules, and two roots",
    (ctx) => {
      const dir = tree(ctx, {
        "shared/util.rs": "",
        "app/src/main.rs": '#[path = "../../shared/util.rs"] mod util;\nfn main() {}\n',
        "app/src/lib.rs": "mod only;",
        "app/src/only.rs": "",
        "app/src/new.rs": "",
      });
      const main = path.join(dir, "app/src/main.rs");
      const p = collectProject({ activeFilePath: path.join(dir, "shared/util.rs") });
      assert.deepEqual([p.activeFile, p.files.length], ["util.rs", 1], "no root above the file reaches it");
      const m = collectProject({ activeFilePath: main });
      assert.deepEqual([m.baseDir, m.activeFile], [dir, "app/src/main.rs"]);
      assert.deepEqual(m.files.map((f) => f.name), ["app/src/main.rs", "shared/util.rs"]);
      const l = collectProject({ activeFilePath: path.join(dir, "app/src/only.rs"), workspaceRoot: dir, scope: "workspace" });
      assert.deepEqual([l.activeFile, l.files.map((f) => f.name)], ["app/src/lib.rs", ["app/src/lib.rs", "app/src/only.rs"]]);
      const edited = collectProject({ activeFilePath: path.join(dir, "app/src/new.rs"), dirtyBuffers: new Map([[main, "mod new;"]]) });
      assert.deepEqual([edited.activeFile, edited.files[0].content], ["main.rs", "mod new;"]);
    },
  ],
  [
    "the caps leave files out and say which",
    (ctx) => {
      const dir = tree(ctx, { "a.c": "int main(void){return 0;}\n", "b.c": "int b;\n", "c.c": "int c;\n" });
      const p = collectProject({ activeFilePath: path.join(dir, "c.c"), maxFiles: 2 });
      assert.deepEqual(p.files.map((f) => f.name), ["c.c", "a.c"]);
      assert.deepEqual(p.skipped, [path.join(dir, "b.c")]);
    },
  ],
  [
    "an unsaved buffer is a file of the workspace's root",
    (ctx) => {
      const dir = tree(ctx, { "inc/h.h": "#define H 2\n" });
      const p = collectProject({
        activeContent: '#include "inc/h.h"\nint main(void) { return H; }\n',
        languageId: "badc-zig",
        workspaceRoot: dir,
      });
      assert.equal(p.activeFile, "main.zig");
      assert.equal(p.virtualToFs.has("main.zig"), false);
    },
  ],
  [
    "entry points in each language",
    () => {
      const cases = [
        ["c", "/* int main(void) { */\nint helper(void);\nint main(int argc, char **argv)\n{", [[2, "main"]]],
        ["c", "int main(void);\n", []],
        ["badc-modula2", "(* MODULE Fake; *)\nMODULE Hello;\nBEGIN END Hello.", [[1, "MODULE Hello"]]],
        ["badc-modula2", "DEFINITION MODULE Lib;\nEND Lib.", []],
        ["badc-hare", "// export fn main() void\nexport fn main() void = {", [[1, "main"]]],
        ["badc-c3", "fn void helper() {}\nfn void main() {", [[1, "main"]]],
        ["badc-zig", "const std = @import(\"std\");\npub fn main() !void {\n    fn_main();", [[1, "main"]]],
        ["badc-zig", "fn helper() void {\n    // fn main()\n}", []],
        ["badc-fortran", "! program fake\nPROGRAM demo\nend program demo", [[1, "PROGRAM demo"]]],
        ["badc-fortran-fixed", "C     PROGRAM FAKE\n      PROGRAM REAL\n      END", [[1, "PROGRAM REAL"]]],
        ["rust", "/* fn main() /* fn main() */\nfn main() */\n// fn main() {\nfn main_loop() {}\npub fn main() {", [[4, "main"]]],
        ["rust", 'pub unsafe extern "C" fn main(argc: i32) -> i32 {', [[0, "main"]]],
        ["badc-asm", ".globl main\nmain:", []],
      ];
      for (const [id, text, want] of cases) {
        assert.deepEqual(findEntryPoints(text, id).map((e) => [e.line, e.label]), want, `${id}: ${text}`);
      }
    },
  ],
  [
    "optimization flags and path expansion",
    () => {
      assert.equal(composeFlags("-Wall", true), "-O -Wall");
      assert.equal(composeFlags("-Wall", false), "-O0 -Wall");
      assert.equal(composeFlags("-O2 -Wall", true), "-O2 -Wall");
      assert.equal(composeFlags("-O2 -Wall", false), "-O0 -Wall");
      assert.equal(composeFlags("-O0 -Wall", true), "-O -Wall");
      assert.equal(composeFlags("", true), "-O");
      assert.equal(expandPath("${workspaceFolder}/inc", { workspaceRoot: "/w" }), path.resolve("/w/inc"));
      assert.equal(expandPath("rel", { workspaceRoot: "/w" }), path.resolve("/w/rel"));
      assert.equal(expandPath("${fileDirname}/x", { workspaceRoot: "/w", baseDir: "/w/d" }), path.resolve("/w/d/x"));
    },
  ],
];
