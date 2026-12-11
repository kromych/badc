// Semantic token encoder powered directly by `playground/site/highlight.js`'s
// single-pass O(n) `tokenizeCode` scanners.

export const SEMANTIC_TOKEN_TYPES = [
  "comment",
  "keyword",
  "type",
  "function",
  "macro",
  "string",
  "number",
  "operator",
  "decorator",
];

export const SEMANTIC_TOKEN_MODIFIERS = [];

const KIND_TO_INDEX = {
  cmt: 0,
  kw: 1,
  type: 2,
  fn: 3,
  macro: 4,
  str: 5,
  num: 6,
  op: 7,
  esc: 7,
  pp: 4,
};

function tokenTypeIndex(kind, text, lang) {
  if (kind === "pp" && (lang === "hare" || lang === "c3") && text.startsWith("@")) {
    return 8; // decorator
  }
  const idx = KIND_TO_INDEX[kind];
  return idx === undefined ? -1 : idx;
}

/**
 * Compute line start byte/UTF-16 offsets for a source string.
 */
function computeLineStarts(src) {
  const starts = [0];
  for (let i = 0; i < src.length; i++) {
    if (src.charCodeAt(i) === 10) starts.push(i + 1);
  }
  return starts;
}

function offsetToLineCol(lineStarts, offset, hintLine) {
  let line = hintLine;
  while (line + 1 < lineStarts.length && lineStarts[line + 1] <= offset) {
    line++;
  }
  return [line, offset - lineStarts[line]];
}

/**
 * Produce VS Code delta-encoded Uint32Array semantic token data directly from
 * `playground/site/highlight.js`'s `tokenizeCode(src, lang)`.
 * Multi-line tokens (such as nested comments and raw strings) are split per
 * line so every emitted token lies on a single line as required by VS Code.
 */
export function encodeSemanticTokens(src, lang, tokenizeCode) {
  const rawTokens = tokenizeCode(src, lang);
  const lineStarts = computeLineStarts(src);
  const data = [];

  let prevLine = 0;
  let prevChar = 0;
  let lineHint = 0;

  const pushSpan = (line, col, len, typeIdx) => {
    if (len <= 0 || typeIdx < 0) return;
    const deltaLine = line - prevLine;
    const deltaStart = deltaLine === 0 ? col - prevChar : col;
    data.push(deltaLine, deltaStart, len, typeIdx, 0);
    prevLine = line;
    prevChar = col;
  };

  for (const tok of rawTokens) {
    const typeIdx = tokenTypeIndex(tok.kind, src.slice(tok.start, tok.end), lang);
    if (typeIdx < 0) continue;

    const [startLine, startCol] = offsetToLineCol(lineStarts, tok.start, lineHint);
    lineHint = startLine;
    const [endLine] = offsetToLineCol(lineStarts, tok.end - 1, lineHint);

    if (startLine === endLine) {
      let len = tok.end - tok.start;
      if (len > 0 && src.charCodeAt(tok.end - 1) === 13) len--;
      pushSpan(startLine, startCol, len, typeIdx);
      continue;
    }

    // Split multi-line token line by line.
    for (let ln = startLine; ln <= endLine; ln++) {
      const segStart = ln === startLine ? tok.start : lineStarts[ln];
      const lineEnd = ln + 1 < lineStarts.length ? lineStarts[ln + 1] - 1 : src.length;
      let segEnd = Math.min(tok.end, lineEnd);
      if (segEnd > segStart && src.charCodeAt(segEnd - 1) === 13) segEnd--;
      const col = segStart - lineStarts[ln];
      pushSpan(ln, col, segEnd - segStart, typeIdx);
    }
    lineHint = endLine;
  }

  return new Uint32Array(data);
}

export function createSemanticTokensProvider(vscode, tokenizeCode, langResolver) {
  const legend = new vscode.SemanticTokensLegend(SEMANTIC_TOKEN_TYPES, SEMANTIC_TOKEN_MODIFIERS);
  const provider = {
    provideDocumentSemanticTokens(document) {
      const lang = langResolver(document);
      if (!lang) return null;
      const encoded = encodeSemanticTokens(document.getText(), lang, tokenizeCode);
      return new vscode.SemanticTokens(encoded);
    },
  };
  return { legend, provider };
}
