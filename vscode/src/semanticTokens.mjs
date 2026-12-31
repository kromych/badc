// Semantic tokens from the playground highlighter's tokenizeCode, so an
// editor colors a file as the page does. Fixed-form Fortran is left to its
// TextMate grammar: the highlighter reads Fortran as free form.
import { LANGUAGES, languageOf } from "./languages.mjs";
import { readSettings } from "./settings.mjs";

export const TOKEN_TYPES = ["comment", "keyword", "type", "function", "macro", "decorator", "string", "escapeSequence", "number", "operator"];
const KIND_TYPES = { cmt: "comment", kw: "keyword", type: "type", fn: "function", macro: "macro", str: "string", esc: "escapeSequence", num: "number", op: "operator" };

// A `pp` token is a C or Fortran preprocessor line, an assembler
// directive, a Modula-2 pragma, a Hare, C3 or Rust attribute, or a Zig
// builtin.
function tokenType(kind, src, start, lang) {
  if (kind !== "pp") return KIND_TYPES[kind];
  if (src[start] !== "@") return lang === "rust" ? "decorator" : "macro";
  return lang === "zig" ? "function" : "decorator";
}

// `tokens` as VS Code's semantic token data; a token that spans lines is
// split at each line's end, without the line's terminator.
export function encodeTokens(src, tokens, typeIndex) {
  const data = [];
  let prevLine = 0;
  let prevChar = 0;
  let line = 0;
  let lineStart = 0;
  const push = (col, len, type) => {
    data.push(line - prevLine, line === prevLine ? col - prevChar : col, len, type, 0);
    [prevLine, prevChar] = [line, col];
  };
  for (const tok of tokens) {
    const type = typeIndex(tok);
    if (type < 0) continue;
    for (let nl = src.indexOf("\n", lineStart); nl >= 0 && nl < tok.start; nl = src.indexOf("\n", lineStart)) {
      line++;
      lineStart = nl + 1;
    }
    for (let start = tok.start; start < tok.end; ) {
      const nl = src.indexOf("\n", start);
      const stop = nl < 0 || nl >= tok.end ? tok.end : nl;
      const end = stop > start && src[stop - 1] === "\r" ? stop - 1 : stop;
      if (end > start) push(start - lineStart, end - start, type);
      if (stop === tok.end) break;
      line++;
      lineStart = start = stop + 1;
    }
  }
  return new Uint32Array(data);
}

// Every language but fixed-form Fortran; of C and Rust, which VS Code colors
// itself, those in `include`.
export function semanticSelector(include) {
  return Object.keys(LANGUAGES)
    .filter((id) => id !== "badc-fortran-fixed" && (id.startsWith("badc-") || include.includes(id)))
    .map((language) => ({ language }));
}

class TokensProvider {
  constructor(vscode, highlight) {
    this.vscode = vscode;
    this.highlight = highlight;
  }

  provideDocumentSemanticTokens(doc) {
    const lang = languageOf(doc)?.lang;
    if (!Object.hasOwn(this.highlight.LANGUAGES, lang)) return null;
    const src = doc.getText();
    const index = (t) => TOKEN_TYPES.indexOf(tokenType(t.kind, src, t.start, lang));
    return new this.vscode.SemanticTokens(encodeTokens(src, this.highlight.tokenizeCode(src, lang), index));
  }
}

export function register(ctx) {
  const { vscode } = ctx;
  const provider = new TokensProvider(vscode, ctx.site.highlight);
  const legend = new vscode.SemanticTokensLegend(TOKEN_TYPES, []);
  let registration = null;
  const apply = () => {
    registration?.dispose();
    const s = readSettings(vscode);
    registration = s.semanticHighlighting
      ? vscode.languages.registerDocumentSemanticTokensProvider(semanticSelector(s.semanticHighlightingAlso), provider, legend)
      : null;
  };
  apply();
  ctx.subscribe(
    { dispose: () => registration?.dispose() },
    vscode.workspace.onDidChangeConfiguration((e) => e.affectsConfiguration("badc.semanticHighlighting") && apply())
  );
  return {};
}
