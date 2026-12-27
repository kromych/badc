// Shell words in the playground command line.
export function splitShellWords(input) {
  const s = String(input || "");
  const out = [];
  let cur = "";
  let inWord = false;
  let quote = null;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (quote === "'") {
      if (c === "'") quote = null;
      else cur += c;
    } else if (quote === '"') {
      if (c === '"') quote = null;
      else if (c === "\\" && i + 1 < s.length && ['"', "\\", "$", "`"].includes(s[i + 1])) {
        cur += s[++i];
      } else cur += c;
    } else if (/\s/.test(c)) {
      if (inWord) {
        out.push(cur);
        cur = "";
        inWord = false;
      }
    } else if (c === "'" || c === '"') {
      quote = c;
      inWord = true;
    } else if (c === "\\" && i + 1 < s.length) {
      inWord = true;
      cur += s[++i];
    } else {
      inWord = true;
      cur += c;
    }
  }
  if (inWord) out.push(cur);
  return out;
}

export function splitHeadAndProgArgs(flagsStr) {
  const toks = splitShellWords(flagsStr);
  const idx = toks.indexOf("--");
  if (idx < 0) return { head: toks, progArgs: [] };
  return { head: toks.slice(0, idx), progArgs: toks.slice(idx + 1) };
}
