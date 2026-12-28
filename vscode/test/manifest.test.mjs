// The manifest and the files it names: grammars, language configurations
// and snippets.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { LANGUAGES, languageIdForPath } from "../src/languages.mjs";

const readJson = (ctx, rel) => JSON.parse(readFileSync(path.join(ctx.extRoot, rel), "utf8"));
const manifest = (ctx) => readJson(ctx, "package.json");

// The grammar's rules in a list: `include`s resolved, `patterns`-only rules
// flattened.
function rules(grammar, list, seen = new Set()) {
  const out = [];
  for (const r of list) {
    if (r.include) {
      const key = r.include.slice(1);
      if (r.include === "$self") out.push(...rules(grammar, grammar.patterns, seen));
      else if (!seen.has(key)) out.push(...rules(grammar, [grammar.repository[key]], new Set([...seen, key])));
    } else if (!r.match && !r.begin && r.patterns) {
      out.push(...rules(grammar, r.patterns, seen));
    } else {
      out.push(r);
    }
  }
  return out;
}

function execAt(source, line, pos) {
  const re = new RegExp(source, "gd");
  re.lastIndex = pos;
  return re.exec(line);
}

// The end of the region a begin rule opens at `pos`: its inner rules consume
// text before the end rule can match it.
function regionEnd(grammar, rule, line, pos) {
  const inner = rules(grammar, rule.patterns || []);
  for (;;) {
    const e = execAt(rule.end, line, pos);
    let best = e ? { m: e } : null;
    for (const r of inner) {
      const m = execAt(r.match || r.begin, line, pos);
      if (m && m[0].length > 0 && (!best || m.index < best.m.index)) best = { m, r };
    }
    if (!best) return line.length;
    const after = best.m.index + best.m[0].length;
    if (!best.r) return after;
    pos = best.r.begin ? regionEnd(grammar, best.r, line, after) : after;
  }
}

// The scopes the top-level rules give one line: at each position the
// earliest match wins, a match rule's captures scope their groups, and a
// begin rule's scope runs to its region's end.
function scanLine(grammar, line) {
  const top = rules(grammar, grammar.patterns);
  const out = [];
  let pos = 0;
  while (pos < line.length) {
    let best = null;
    for (const r of top) {
      const m = execAt(r.match || r.begin, line, pos);
      if (m && m[0].length > 0 && (!best || m.index < best.m.index)) best = { r, m };
    }
    if (!best) break;
    const { r, m } = best;
    const after = m.index + m[0].length;
    const end = r.begin ? regionEnd(grammar, r, line, after) : after;
    const caps = r.captures || r.beginCaptures;
    if (r.match && !r.name && caps) {
      for (const [k, cap] of Object.entries(caps)) {
        const span = m.indices[Number(k)];
        if (span) out.push([line.slice(span[0], span[1]), cap.name || ""]);
      }
    } else {
      out.push([line.slice(m.index, end), r.name || caps?.["0"]?.name || ""]);
    }
    pos = end;
  }
  return out;
}

// The request each command that a menu or key offers per language sends.
const COMMAND_MODES = {
  "badc.runFile": "run",
  "badc.debugFile": "debug",
  "badc.debugWithTrackPointers": "debug",
  "badc.showAsm": "asm",
  "badc.showSsa": "ssa",
  "badc.showPreprocessed": "pp",
  "badc.buildBinary": "build",
};

const scopeOf = (grammar, line, text) => scanLine(grammar, line).find(([t]) => t === text)?.[1] || "";

export const tests = [
  [
    "referenced files exist and parse",
    (ctx) => {
      const pkg = manifest(ctx);
      const c = pkg.contributes;
      const files = [
        ...c.languages.map((l) => l.configuration),
        ...c.grammars.map((g) => g.path),
        ...c.snippets.map((s) => s.path),
      ];
      for (const rel of files) assert.ok(existsSync(path.join(ctx.extRoot, rel)), rel);
      for (const rel of files) readJson(ctx, rel);
      for (const rel of files) assert.ok(/^[\x00-\x7f]*$/.test(readFileSync(path.join(ctx.extRoot, rel), "utf8")), rel);
    },
  ],
  [
    "each language has one grammar and no extension has two languages",
    (ctx) => {
      const c = manifest(ctx).contributes;
      const byExt = new Map();
      for (const lang of c.languages) {
        const gs = c.grammars.filter((g) => g.language === lang.id);
        assert.equal(gs.length, 1, lang.id);
        assert.equal(readJson(ctx, gs[0].path).scopeName, gs[0].scopeName);
        for (const ext of lang.extensions) {
          assert.ok(!byExt.has(ext), `${ext}: ${byExt.get(ext)} and ${lang.id}`);
          byExt.set(ext, lang.id);
        }
      }
    },
  ],
  [
    "the playground classifies each extension as the manifest does",
    async (ctx) => {
      const hl = await import(pathToFileURL(path.join(ctx.repoRoot, "playground/site/highlight.js")).href);
      const expect = {
        "badc-modula2": "modula2",
        "badc-hare": "hare",
        "badc-c3": "c3",
        "badc-zig": "zig",
        "badc-fortran": "fortran",
        "badc-fortran-fixed": "fortran",
        "badc-asm": "asm",
      };
      for (const lang of manifest(ctx).contributes.languages) {
        if (!expect[lang.id]) continue;
        for (const ext of lang.extensions) assert.equal(hl.langForFilename(`a${ext}`), expect[lang.id], ext);
      }
      // VS Code has the languages C and Rust, so the manifest only uses them.
      for (const [ext, id] of [[".c", "c"], [".rs", "rust"]]) {
        assert.equal(languageIdForPath(`a${ext}`), id);
        assert.equal(hl.langForFilename(`a${ext}`), LANGUAGES[id].lang);
        assert.ok(!manifest(ctx).contributes.languages.some((l) => l.id === id || l.extensions.includes(ext)));
      }
    },
  ],
  [
    "grammar and configuration regexes compile",
    (ctx) => {
      const c = manifest(ctx).contributes;
      let count = 0;
      const visit = (node) => {
        if (Array.isArray(node)) return node.forEach(visit);
        if (!node || typeof node !== "object") return;
        for (const k of ["match", "begin", "end", "while"]) {
          if (typeof node[k] === "string") {
            new RegExp(node[k]);
            count++;
          }
        }
        Object.values(node).forEach(visit);
      };
      for (const g of c.grammars) visit(readJson(ctx, g.path));
      for (const l of c.languages) {
        const cfg = readJson(ctx, l.configuration);
        assert.ok(cfg.comments, l.id);
        for (const rule of Object.values(cfg.indentationRules || {})) {
          new RegExp(typeof rule === "string" ? rule : rule.pattern, rule.flags || "");
          count++;
        }
        if (cfg.wordPattern) new RegExp(cfg.wordPattern);
      }
      assert.ok(count > 200, `${count} regexes`);
    },
  ],
  [
    "grammars scope a sample of each language",
    (ctx) => {
      const g = (id) => readJson(ctx, manifest(ctx).contributes.grammars.find((x) => x.language === id).path);
      const cases = [
        ["badc-modula2", "MODULE Hello; (* c *)", "MODULE", /^keyword/],
        ["badc-modula2", "MODULE Hello; (* c *)", "(* c *)", /^comment/],
        ["badc-hare", "export fn main() void = { // c", "export", /^keyword/],
        ["badc-hare", "export fn main() void = { // c", "// c", /^comment/],
        ["badc-c3", 'fn void main() { io::printn("x"); }', "fn", /^keyword/],
        ["badc-c3", 'fn void main() { io::printn("x"); }', '"x"', /^string/],
        ["badc-zig", 'const std = @import("std"); // c', "const", /^keyword/],
        ["badc-zig", 'const std = @import("std"); // c', "@import", /^support\.function/],
        ["badc-zig", 'const std = @import("std"); // c', "// c", /^comment/],
        ["badc-zig", "    \\\\multi line", "\\\\multi line", /^string/],
        ["badc-fortran", "PROGRAM p ! c", "PROGRAM", /^keyword/],
        ["badc-fortran", "PROGRAM p ! c", "! c", /^comment/],
        ["badc-fortran", "print *, 'it''s', 1.5d0, .true.", "'it''s'", /^string/],
        ["badc-fortran", "print *, 'it''s', 1.5d0, .true.", "1.5d0", /^constant\.numeric/],
        ["badc-fortran", "print *, 'it''s', 1.5d0, .true.", ".true.", /^constant\.language/],
        ["badc-fortran-fixed", "C     comment line", "C     comment line", /^comment/],
        ["badc-fortran-fixed", "*     comment line", "*     comment line", /^comment/],
        ["badc-asm", "  movq $7, %rax # c", "%rax", /register/],
        ["badc-asm", "  movq $7, %rax # c", "# c", /^comment/],
      ];
      for (const [id, line, text, scope] of cases) {
        assert.match(scopeOf(g(id), line, text), scope, `${id}: ${text} in ${line}`);
      }
      const fixed = g("badc-fortran-fixed");
      const long = `      X = 1.0${" ".repeat(59)}OVERFLOW`;
      assert.equal(long.indexOf("OVERFLOW"), 72);
      assert.match(scanLine(fixed, long).at(-1)[1], /^comment/);
      assert.ok(!scanLine(fixed, "      X = 1.0").some(([, s]) => s.startsWith("comment")));
    },
  ],
  [
    "a menu or key offers a command only in the languages that serve its request",
    (ctx) => {
      const c = manifest(ctx).contributes;
      const entries = [...Object.values(c.menus).flat(), ...c.keybindings].filter((e) => /editorLangId/.test(e.when || ""));
      for (const { command, when } of entries) {
        const mode = COMMAND_MODES[command];
        assert.ok(mode, `${command}: ${when}`);
        const re = new RegExp(/editorLangId =~ \/(.+?)\/(?=\s|$)/.exec(when)[1]);
        const want = Object.keys(LANGUAGES).filter((id) => LANGUAGES[id].modes.includes(mode));
        assert.deepEqual(Object.keys(LANGUAGES).filter((id) => re.test(id)), want, `${command}: ${when}`);
      }
      assert.ok(entries.length >= 8, `${entries.length} entries`);
    },
  ],
  [
    "the walkthrough's steps complete on and link to the extension's commands, in ASCII",
    (ctx) => {
      const pkg = manifest(ctx);
      const commands = new Set(pkg.contributes.commands.map((c) => c.command));
      const steps = pkg.contributes.walkthroughs.flatMap((w) => w.steps);
      assert.deepEqual(steps.map((s) => s.id), ["run", "debug", "views", "diagnostics", "build"]);
      for (const s of steps) {
        const named = [...s.description.matchAll(/\(command:([\w.]+)/g)].map((m) => m[1]);
        const events = s.completionEvents.map((e) => e.replace(/^onCommand:/, ""));
        for (const cmd of [...named, ...events]) assert.ok(commands.has(cmd), `${s.id}: ${cmd}`);
        assert.ok(named.length > 0 && events.every((e) => commands.has(e)), s.id);
        assert.match(readFileSync(path.join(ctx.extRoot, s.media.markdown), "utf8"), /^[\x09\x0a\x20-\x7e]*$/, s.id);
      }
    },
  ],
  [
    "each language that runs has snippets, breakpoints, a debugger, and an activation event",
    (ctx) => {
      const { contributes: c, activationEvents } = manifest(ctx);
      const ids = Object.keys(LANGUAGES).filter((id) => LANGUAGES[id].modes.includes("run")).sort();
      assert.deepEqual(c.snippets.map((s) => s.language).sort(), ids);
      assert.deepEqual(c.breakpoints.map((b) => b.language).sort(), ids);
      assert.deepEqual([...c.debuggers[0].languages].sort(), ids);
      for (const id of Object.keys(LANGUAGES)) assert.ok(activationEvents.includes(`onLanguage:${id}`), id);
    },
  ],
  [
    "snippets have a prefix and a body",
    (ctx) => {
      for (const s of manifest(ctx).contributes.snippets) {
        const snippets = Object.entries(readJson(ctx, s.path));
        assert.ok(snippets.length > 0, s.path);
        for (const [name, sn] of snippets) {
          assert.ok(sn.prefix && Array.isArray(sn.body) && sn.body.every((l) => typeof l === "string"), name);
        }
      }
    },
  ],
];
