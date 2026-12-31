// Semantic tokens from the playground's highlighter.
import assert from "node:assert/strict";
import { LANGUAGES } from "../src/languages.mjs";
import { loadSiteModules } from "../src/runtime.mjs";
import { TOKEN_TYPES, encodeTokens } from "../src/semanticTokens.mjs";
import { activated } from "./run.test.mjs";

// Semantic token data as [line, character, length, type] per token.
function decode(data) {
  const out = [];
  let line = 0;
  let col = 0;
  for (let i = 0; i < data.length; i += 5) {
    line += data[i];
    col = data[i] === 0 ? col + data[i + 1] : data[i + 1];
    out.push([line, col, data[i + 2], TOKEN_TYPES[data[i + 3]]]);
  }
  return out;
}

const tokensOf = (mock, doc) => decode(mock.providers.get("semanticTokens").provider.provideDocumentSemanticTokens(doc).data);
const textOf = (doc, [line, col, len]) => doc.lineAt(line).text.slice(col, col + len);

export const tests = [
  [
    "a token over several lines is split at each line's end",
    () => {
      const src = "x /* a\r\nbb\r\n*/ y\n\"s\\n\"";
      const toks = [{ kind: "cmt", start: 2, end: 14 }, { kind: "str", start: 18, end: 19 }, { kind: "esc", start: 19, end: 21 }];
      const index = (t) => TOKEN_TYPES.indexOf({ cmt: "comment", str: "string", esc: "escapeSequence" }[t.kind]);
      assert.deepEqual(decode(encodeTokens(src, toks, index)), [
        [0, 2, 4, "comment"],
        [1, 0, 2, "comment"],
        [2, 0, 2, "comment"],
        [3, 1, 1, "string"],
        [3, 2, 2, "escapeSequence"],
      ]);
    },
  ],
  [
    "each language's sample is colored as the page colors it",
    async (ctx) => {
      const { mock } = await activated(ctx, {});
      const { highlight } = await loadSiteModules(ctx.extRoot);
      for (const { lang } of Object.values(LANGUAGES)) assert.ok(Object.hasOwn(highlight.LANGUAGES, lang), lang);
      const cases = [
        ["badc-modula2", "MODULE M; (* c *)\nBEGIN WriteString('a') END M.", [["MODULE", "keyword"], ["(* c *)", "comment"]]],
        ["badc-hare", "@symbol(\"x\") fn f() void = {\n\treturn \"a\\n\";\n};", [["@symbol", "decorator"], ["\\n", "escapeSequence"]]],
        ["badc-c3", "fn void main() {\n  int x = 0x1f; /* a\n b */\n}", [["fn", "keyword"], ["0x1f", "number"], ["/* a", "comment"], [" b */", "comment"]]],
        ["badc-zig", "const std = @import(\"std\");", [["const", "keyword"], ["@import", "function"], ["\"std\"", "string"]]],
        ["badc-fortran", "program p ! c\n  print *, 'x'\nend program p", [["program", "keyword"], ["! c", "comment"]]],
        ["badc-asm", ".globl main\nmain:\n  ret", [[".globl", "macro"]]],
        ["rust", "#[inline]\nfn f() { println!(\"a\\n\"); } /* a /* b */ */", [["#[inline", "decorator"], ["fn", "keyword"], ["println!", "macro"], ["\\n", "escapeSequence"], ["/* a /* b */ */", "comment"]]],
      ];
      for (const [id, src, want] of cases) {
        const doc = mock.makeDoc(mock.vscode.Uri.parse(`untitled:${id}`), src, id);
        const got = tokensOf(mock, doc).map((t) => [textOf(doc, t), t[3]]);
        for (const pair of want) assert.ok(got.some((g) => g[0] === pair[0] && g[1] === pair[1]), `${id}: ${pair} in ${JSON.stringify(got)}`);
      }
    },
  ],
  [
    "tokens of the examples stay within their lines",
    async (ctx) => {
      const { mock } = await activated(ctx, {});
      const { starters } = await loadSiteModules(ctx.extRoot);
      const ids = { modula2: "badc-modula2", hare: "badc-hare", c3: "badc-c3", zig: "badc-zig", fortran: "badc-fortran", rust: "rust", asm: "badc-asm" };
      let count = 0;
      for (const ex of starters.EXAMPLES) {
        for (const lang of starters.exampleLanguages(ex)) {
          if (lang === "c") continue;
          for (const f of starters.exampleVariant(ex, lang, "linux-x64").files) {
            const doc = mock.makeDoc(mock.vscode.Uri.parse(`untitled:${f.name}`), f.content, ids[lang]);
            for (const t of tokensOf(mock, doc)) {
              assert.ok(t[2] > 0 && t[1] + t[2] <= doc.lineAt(t[0]).text.length, `${f.name}: ${t}`);
              count++;
            }
          }
        }
      }
      assert.ok(count > 1000, `${count} tokens`);
    },
  ],
  [
    "C, Rust, and fixed-form Fortran are left to their grammars unless asked",
    async (ctx) => {
      const { mock } = await activated(ctx, {});
      const languages = () => mock.providers.get("semanticTokens")?.selector.map((s) => s.language);
      assert.deepEqual(languages(), ["badc-modula2", "badc-hare", "badc-c3", "badc-zig", "badc-fortran", "badc-asm"]);
      await mock.vscode.workspace.getConfiguration("badc").update("semanticHighlighting.includeC", true);
      assert.ok(languages().includes("c") && !languages().includes("rust"));
      await mock.vscode.workspace.getConfiguration("badc").update("semanticHighlighting.includeRust", true);
      assert.ok(languages().includes("c") && languages().includes("rust"));
      await mock.vscode.workspace.getConfiguration("badc").update("semanticHighlighting.enable", false);
      assert.equal(languages(), undefined);
    },
  ],
];
