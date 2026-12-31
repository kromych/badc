// Exact search-and-replace edits of a project's files, the lookup of a
// definition's line, and the debugger's breakpoint conditions, shared by the
// page's assistant (app_assistant.js) and the MCP server (mcp_core.mjs).

function parseEditsArg(raw) {
  if (Array.isArray(raw)) return raw;
  if (typeof raw === "string") {
    try {
      const parsed = JSON.parse(raw);
      if (Array.isArray(parsed)) return parsed;
    } catch {
      // Malformed JSON gives no edits; the caller reports that.
    }
  }
  return null;
}

export function applyTextEdits(
  source,
  { old_text, new_text, edits, replace_all = false, fileName = "file" } = {}
) {
  const parsedEdits = parseEditsArg(edits);
  const editList =
    parsedEdits && parsedEdits.length
      ? parsedEdits
      : typeof old_text === "string"
        ? [{ old_text, new_text: String(new_text ?? "") }]
        : [];

  if (!editList.length) {
    return {
      ok: false,
      error: "Provide old_text/new_text or a non-empty edits array.",
    };
  }

  let text = String(source ?? "");
  let applied = 0;

  for (let i = 0; i < editList.length; i++) {
    const item = editList[i] || {};
    const target = typeof item.old_text === "string" ? item.old_text : "";
    const repl = typeof item.new_text === "string" ? item.new_text : "";
    if (!target) {
      return { ok: false, error: `Edit #${i + 1} has empty old_text.` };
    }
    const first = text.indexOf(target);
    if (first === -1) {
      return {
        ok: false,
        error: `Edit #${i + 1}: old_text not found in ${fileName}. Read the file to verify exact text.`,
      };
    }
    const second = text.indexOf(target, first + 1);
    if (second !== -1 && !replace_all) {
      return {
        ok: false,
        error: `Edit #${i + 1}: old_text matched multiple times in ${fileName}; include more surrounding context or set replace_all=true.`,
      };
    }
    if (replace_all) {
      const parts = text.split(target);
      applied += parts.length - 1;
      text = parts.join(repl);
    } else {
      text = text.slice(0, first) + repl + text.slice(first + target.length);
      applied += 1;
    }
  }

  return { ok: true, content: text, edits_applied: applied };
}

function escapeRegExp(s) {
  return String(s).replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/**
 * Locate the 1-based line number of a function/procedure definition across
 * C, Modula-2, Zig, C3, Hare, Fortran, Rust, and assembly files in a playground
 * project. Prefers exact case matches, falling back to case-insensitive
 * matching; Fortran names match in any case.
 */
function findFunctionLine(files, fnName, preferredFile = null) {
  const clean = String(fnName || "").trim().replace(/\(\s*\)$/, "");
  if (!clean || !Array.isArray(files) || !files.length) return null;

  const ordered = [...files];
  if (preferredFile) {
    const idx = ordered.findIndex((f) => f.name.toLowerCase() === preferredFile.toLowerCase());
    if (idx > 0) {
      const [pref] = ordered.splice(idx, 1);
      ordered.unshift(pref);
    }
  }

  const esc = escapeRegExp(clean);
  const scan = (caseInsensitive) => {
    const flags = caseInsensitive ? "i" : "";
    // Modula-2: PROCEDURE Fib(...)
    const m2Re = new RegExp(`^\\s*PROCEDURE\\s+${esc}\\b`, flags);
    // Zig / C3 / Hare: [pub|export] fn [ret] name(
    const fnRe = new RegExp(`^\\s*(?:(?:pub|export|inline|static|extern)\\s+)*fn\\b[^;\\n]*?\\b${esc}\\s*\\(`, flags);
    // Rust: [pub(crate) const async unsafe extern "C"] fn name
    const rsRe = new RegExp(`^\\s*(?:[a-z]+(?:\\([^)]*\\))?\\s+(?:"[^"]*"\\s+)?)*fn\\s+${esc}\\b`, flags);
    // C: [quals/type] name( ...  (not a control keyword, not ending in ';')
    const cRe = new RegExp(`^\\s*(?!if\\b|else\\b|for\\b|while\\b|switch\\b|return\\b|sizeof\\b|#)[A-Za-z_][^;=]*?\\b${esc}\\s*\\(`, flags);
    // Asm label: name:
    const asmRe = new RegExp(`^\\s*_?${esc}\\s*:`, flags);
    // Fortran: [prefix...] SUBROUTINE name / [type] FUNCTION name
    const fRe = new RegExp(`^\\s*(?:[a-z0-9_(),=*\\s]*\\s)?(?:subroutine|function)\\s+${esc}\\b`, "i");
    // A Fortran specification statement precedes the first executable one.
    const fSpecRe =
      /^\s*(?:!|$|&|use\b|implicit\b|import\b|integer\b|real\b|double\b|complex\b|logical\b|character\b|type\s*\(|class\s*\(|procedure\b|external\b|intrinsic\b|parameter\b|dimension\b|save\b|data\b|common\b|equivalence\b|interface\b|end\s+interface\b)/i;

    for (const f of ordered) {
      const lines = String(f.content || "").split("\n");
      const lower = f.name.toLowerCase();
      const isM2 = /\.(mod|def|m2|mi)$/.test(lower);
      const isAsm = /\.(s|asm)$/.test(lower);
      const isFortran = /\.(f90|f95|f03|f08|f|for|f77|ftn)$/.test(lower);
      const isRust = lower.endsWith(".rs");

      for (let i = 0; i < lines.length; i++) {
        const line = lines[i];
        const trimmed = line.trim();
        if (!trimmed || trimmed.startsWith("//") || trimmed.startsWith("/*") || trimmed.startsWith("*")) {
          continue;
        }
        if (isM2 && m2Re.test(line)) {
          // Advance to the first executable line after BEGIN of this PROCEDURE.
          for (let j = i + 1; j < Math.min(lines.length, i + 40); j++) {
            if (/^\s*BEGIN\b/i.test(lines[j])) {
              for (let k = j + 1; k < Math.min(lines.length, j + 10); k++) {
                if (lines[k].trim()) return { file: f.name, line: k + 1 };
              }
              return { file: f.name, line: j + 1 };
            }
          }
          return { file: f.name, line: i + 1 };
        }
        if (isAsm && asmRe.test(line)) {
          return { file: f.name, line: i + 1 };
        }
        if (isFortran) {
          if (!fRe.test(line) || /^\s*end\b/i.test(line)) continue;
          let j = i;
          while (j < lines.length - 1 && /&\s*(?:!.*)?$/.test(lines[j])) j++;
          for (let k = j + 1; k < lines.length; k++) {
            if (!fSpecRe.test(lines[k])) return { file: f.name, line: k + 1 };
          }
          return { file: f.name, line: i + 1 };
        }
        if (isRust ? rsRe.test(line) : fnRe.test(line) || (!isM2 && !isAsm && cRe.test(line))) {
          // Skip forward declarations ending with ';' before any '{'.
          let bodyStart = -1;
          for (let j = i; j < Math.min(lines.length, i + 6); j++) {
            if (lines[j].includes("{")) {
              bodyStart = j;
              break;
            }
            if (lines[j].includes(";")) {
              bodyStart = -2; // prototype/declaration, not definition
              break;
            }
          }
          if (bodyStart === -2) continue;
          if (bodyStart >= 0) {
            // The first statement of the body.
            const afterBrace = lines[bodyStart].slice(lines[bodyStart].indexOf("{") + 1).trim();
            if (afterBrace && !afterBrace.startsWith("//") && !afterBrace.startsWith("/*")) {
              return { file: f.name, line: bodyStart + 1 };
            }
            for (let k = bodyStart + 1; k < Math.min(lines.length, bodyStart + 8); k++) {
              const t = lines[k].trim();
              if (t && !t.startsWith("//") && !t.startsWith("/*") && !t.startsWith("*")) {
                return { file: f.name, line: k + 1 };
              }
            }
            return { file: f.name, line: bodyStart + 1 };
          }
        }
      }
    }
    return null;
  };

  return scan(false) || scan(true);
}

/**
 * Breakpoints given by the assistant or an MCP client. Each one is:
 * - { file?, line }
 * - { file?, function } (or { fn } / { symbol })
 * - "file.c:42" or "functionName"
 */
export function resolveBreakpointSpecs(files, rawSpecs, defaultFile = "main.c") {
  let list = rawSpecs;
  if (typeof list === "string") {
    const trimmed = list.trim();
    if (trimmed.startsWith("[")) {
      try {
        list = JSON.parse(trimmed);
      } catch {
        try {
          list = JSON.parse(trimmed.replace(/'/g, '"'));
        } catch {
          list = [trimmed];
        }
      }
    } else if (trimmed) {
      list = [trimmed];
    } else {
      list = [];
    }
  }
  if (!Array.isArray(list)) list = list ? [list] : [];

  const fileList = Array.isArray(files) ? files : [];
  const matchFile = (req) => {
    const s = String(req || "").trim();
    if (!s) return defaultFile;
    const exact = fileList.find((f) => f.name === s);
    if (exact) return exact.name;
    const ci = fileList.find((f) => f.name.toLowerCase() === s.toLowerCase());
    return ci ? ci.name : s;
  };

  const breakpoints = [];
  const resolved_functions = [];
  const errors = [];
  const seen = new Set();

  for (const raw of list) {
    let file = null;
    let line = null;
    let fn = null;
    let lineText = null;

    if (typeof raw === "string") {
      const m = raw.trim().match(/^([^:]+):(\d+)$/);
      if (m) {
        file = matchFile(m[1]);
        line = Number(m[2]);
      } else if (/^\d+$/.test(raw.trim())) {
        file = matchFile(defaultFile);
        line = Number(raw.trim());
      } else {
        fn = raw.trim();
      }
    } else if (typeof raw === "number" && Number.isInteger(raw) && raw > 0) {
      file = matchFile(defaultFile);
      line = raw;
    } else if (raw && typeof raw === "object") {
      if (raw.file) file = matchFile(raw.file);
      if (raw.line !== undefined && raw.line !== null && raw.line !== "") {
        line = Number(raw.line);
      }
      fn = raw.function || raw.fn || raw.symbol || null;
      lineText = typeof raw.line_text === "string" && raw.line_text.trim() ? raw.line_text.trim() : null;
    }

    if (lineText && (!Number.isInteger(line) || line < 1)) {
      const targetFiles = file
        ? fileList.filter((f) => f.name.toLowerCase() === file.toLowerCase())
        : fileList;
      let hit = null;
      for (const f of targetFiles.length ? targetFiles : fileList) {
        const lines = String(f.content || "").split("\n");
        const idx = lines.findIndex((l) => l.includes(lineText));
        if (idx >= 0) {
          hit = { file: f.name, line: idx + 1 };
          break;
        }
      }
      if (!hit) {
        errors.push(`Could not find line matching "${lineText}" in project files.`);
        continue;
      }
      file = hit.file;
      line = hit.line;
    } else if (fn && (!Number.isInteger(line) || line < 1)) {
      const found = findFunctionLine(fileList, fn, file || defaultFile);
      if (!found) {
        errors.push(`Could not find function "${fn}" in project files.`);
        continue;
      }
      file = found.file;
      line = found.line;
      resolved_functions.push({ function: String(fn), file, line });
    } else if (Number.isInteger(line) && line >= 1) {
      file = file || matchFile(defaultFile);
    } else {
      errors.push(`Invalid breakpoint spec: ${JSON.stringify(raw)}`);
      continue;
    }

    const key = `${file}:${line}`;
    if (!seen.has(key)) {
      seen.add(key);
      breakpoints.push({ file, line });
    }
  }

  return { breakpoints, resolved_functions, errors };
}

export function formatNumberedLines(content, startLine = 1, endLine = null) {
  const lines = String(content ?? "").split("\n");
  const total = lines.length;
  const start = Math.max(1, Math.min(total, Number(startLine) || 1));
  const end = Math.max(start, Math.min(total, endLine ? Number(endLine) : total));
  const width = String(end).length;
  const out = [];
  for (let i = start; i <= end; i++) {
    out.push(`${String(i).padStart(width, " ")} | ${lines[i - 1]}`);
  }
  return out.join("\n");
}

export function formatSourceContext(files, location, radius = 2) {
  if (!location?.file || !Number.isInteger(location.line) || !Array.isArray(files)) return "";
  const f =
    files.find((x) => x.name === location.file) ||
    files.find((x) => x.name.toLowerCase() === String(location.file).toLowerCase());
  if (!f) return "";
  const lines = String(f.content || "").split("\n");
  const start = Math.max(1, location.line - radius);
  const end = Math.min(lines.length, location.line + radius);
  const width = String(end).length;
  const out = [];
  for (let i = start; i <= end; i++) {
    const mark = i === location.line ? ">" : " ";
    out.push(`${mark}${String(i).padStart(width, " ")} | ${lines[i - 1]}`);
  }
  return out.join("\n");
}

function parseDebugScalar(raw) {
  if (typeof raw === "number") return raw;
  if (typeof raw === "boolean") return raw ? 1 : 0;
  const s = String(raw ?? "").trim();
  if (!s || s === "NULL" || s === "null" || s === "nil") return 0;
  if (s === "true" || s === "TRUE") return 1;
  if (s === "false" || s === "FALSE") return 0;
  // Pointer with preview, e.g. `0x1000 "hello"` or `0x1000 -> ...`
  const hexLead = s.match(/^0x([0-9a-fA-F]+)\b/);
  if (hexLead) return Number.parseInt(hexLead[1], 16);
  // Char value with numeric prefix, e.g. `65 'A'` or `39 '\''`
  const charLead = s.match(/^(-?\d+)\s+'(?:\\.|[^'\\])*'$/);
  if (charLead) return Number(charLead[1]);
  if (/^-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?$/.test(s)) return Number(s);
  if (s.length >= 2 && ((s.startsWith('"') && s.endsWith('"')) || (s.startsWith("'") && s.endsWith("'")))) {
    return s.slice(1, -1);
  }
  return s;
}

function buildVarEnv(snapshot) {
  const env = new Map();
  const vars = snapshot?.variables || {};
  // Globals, then parameters, then locals: an inner scope's name hides an outer one's.
  const addGroup = (arr) => {
    if (!Array.isArray(arr)) return;
    for (const v of arr) {
      if (!v?.name) continue;
      const val = parseDebugScalar(v.value);
      env.set(v.name, val);
      const dot = v.name.lastIndexOf(".");
      if (dot > 0) {
        env.set(v.name.slice(dot + 1), val);
      }
    }
  };
  addGroup(vars.globals);
  addGroup(vars.params);
  addGroup(vars.locals);
  if (typeof snapshot?.location?.line === "number") env.set("$line", snapshot.location.line);
  if (typeof snapshot?.steps === "number") env.set("$steps", snapshot.steps);
  if (typeof snapshot?.hits === "number") env.set("$hits", snapshot.hits);
  return env;
}

function tokenizeCondition(expr) {
  const tokens = [];
  let i = 0;
  const s = String(expr || "");
  while (i < s.length) {
    const ch = s[i];
    if (/\s/.test(ch)) { i++; continue; }
    const two = s.slice(i, i + 2);
    if (["==", "!=", "<=", ">=", "&&", "||"].includes(two)) {
      tokens.push({ type: "op", value: two });
      i += 2;
      continue;
    }
    if ("=<>!+-*/%()".includes(ch)) {
      tokens.push({ type: "op", value: ch === "=" ? "==" : ch });
      i++;
      continue;
    }
    if (ch === '"' || ch === "'") {
      let str = "";
      i++;
      while (i < s.length && s[i] !== ch) {
        if (s[i] === "\\" && i + 1 < s.length) { i++; }
        str += s[i++];
      }
      if (i >= s.length) throw new Error(`Unterminated string literal in condition "${expr}"`);
      i++;
      tokens.push({ type: "lit", value: str });
      continue;
    }
    if (/[0-9]/.test(ch)) {
      const rest = s.slice(i);
      if (/^0[xX]/.test(rest)) {
        const hm = rest.match(/^0[xX]([0-9a-fA-F]+)(?![A-Za-z0-9_.])/);
        if (!hm) throw new Error(`Invalid hex literal in condition "${expr}"`);
        tokens.push({ type: "lit", value: Number.parseInt(hm[1], 16) });
        i += hm[0].length;
        continue;
      }
      const nm = rest.match(/^\d+(?:\.\d+)?(?:[eE][+-]?\d+)?(?![A-Za-z0-9_.])/);
      if (!nm) throw new Error(`Invalid numeric literal in condition "${expr}"`);
      const num = Number(nm[0]);
      if (!Number.isFinite(num)) throw new Error(`Invalid number "${nm[0]}" in condition "${expr}"`);
      tokens.push({ type: "lit", value: num });
      i += nm[0].length;
      continue;
    }
    if (/[A-Za-z_$]/.test(ch)) {
      let end = i;
      while (end < s.length && /[A-Za-z0-9_.$]/.test(s[end])) end++;
      const word = s.slice(i, end);
      const lower = word.toLowerCase();
      if (lower === "and") tokens.push({ type: "op", value: "&&" });
      else if (lower === "or") tokens.push({ type: "op", value: "||" });
      else if (lower === "not") tokens.push({ type: "op", value: "!" });
      else if (lower === "true") tokens.push({ type: "lit", value: 1 });
      else if (lower === "false" || lower === "null" || lower === "nil") tokens.push({ type: "lit", value: 0 });
      else tokens.push({ type: "id", value: word });
      i = end;
      continue;
    }
    throw new Error(`Unexpected character "${ch}" in condition "${expr}"`);
  }
  return tokens;
}

const MISSING_VAR = Symbol("missing_var");

function toConditionBool(v) {
  return v !== MISSING_VAR && Boolean(v);
}

function compareValues(a, op, b) {
  if (a === MISSING_VAR || b === MISSING_VAR) return MISSING_VAR;
  if (op === "==" || op === "!=") {
    let eq;
    if (typeof a === typeof b) {
      eq = a === b;
    } else if (
      (typeof a === "number" || typeof a === "boolean") &&
      (typeof b === "number" || typeof b === "boolean")
    ) {
      eq = Number(a) === Number(b);
    } else {
      eq = false;
    }
    return op === "==" ? eq : !eq;
  }
  if (typeof a === "string" && typeof b === "string") {
    if (op === "<") return a < b;
    if (op === "<=") return a <= b;
    if (op === ">") return a > b;
    return a >= b;
  }
  if (typeof a !== "number" || typeof b !== "number") return false;
  if (op === "<") return a < b;
  if (op === "<=") return a <= b;
  if (op === ">") return a > b;
  return a >= b;
}

/**
 * A breakpoint condition's evaluator; it parses the expression and does not use eval.
 * Supports ==, !=, <, <=, >, >= (including chained comparisons), &&/and, ||/or,
 * !/not, +-*\/%, parentheses, and params/locals/globals from the paused snapshot.
 */
export function evaluateDebugCondition(expr, snapshot) {
  const clean = String(expr || "").trim();
  if (!clean) return { ok: true, matched: true };
  try {
    const tokens = tokenizeCondition(clean);
    const env = buildVarEnv(snapshot);
    let pos = 0;
    const peek = () => tokens[pos] || null;
    const eat = (val) => {
      if (peek()?.type === "op" && peek().value === val) { pos++; return true; }
      return false;
    };

    const parseOr = () => {
      let v = parseAnd();
      while (eat("||")) {
        const r = parseAnd();
        const lv = v === MISSING_VAR ? MISSING_VAR : Boolean(v);
        const rv = r === MISSING_VAR ? MISSING_VAR : Boolean(r);
        if (lv === true || rv === true) v = true;
        else if (lv === MISSING_VAR || rv === MISSING_VAR) v = MISSING_VAR;
        else v = false;
      }
      return v;
    };
    const parseAnd = () => {
      let v = parseCmp();
      while (eat("&&")) {
        const r = parseCmp();
        const lv = v === MISSING_VAR ? MISSING_VAR : Boolean(v);
        const rv = r === MISSING_VAR ? MISSING_VAR : Boolean(r);
        if (lv === false || rv === false) v = false;
        else if (lv === MISSING_VAR || rv === MISSING_VAR) v = MISSING_VAR;
        else v = true;
      }
      return v;
    };
    const parseCmp = () => {
      let left = parseAdd();
      if (!(peek()?.type === "op" && ["==", "!=", "<", "<=", ">", ">="].includes(peek().value))) {
        return left;
      }
      let result = true;
      while (peek()?.type === "op" && ["==", "!=", "<", "<=", ">", ">="].includes(peek().value)) {
        const op = tokens[pos++].value;
        const right = parseAdd();
        const step = compareValues(left, op, right);
        if (step === false) result = false;
        else if (step === MISSING_VAR && result !== false) result = MISSING_VAR;
        left = right;
      }
      return result;
    };
    const parseAdd = () => {
      let v = parseMul();
      while (peek()?.type === "op" && (peek().value === "+" || peek().value === "-")) {
        const op = tokens[pos++].value;
        const r = parseMul();
        if (v === MISSING_VAR || r === MISSING_VAR) v = MISSING_VAR;
        else v = op === "+" ? Number(v) + Number(r) : Number(v) - Number(r);
      }
      return v;
    };
    const parseMul = () => {
      let v = parseUnary();
      while (peek()?.type === "op" && ["*", "/", "%"].includes(peek().value)) {
        const op = tokens[pos++].value;
        const r = parseUnary();
        if (v === MISSING_VAR || r === MISSING_VAR) v = MISSING_VAR;
        else if (op === "*") v = Number(v) * Number(r);
        else if (op === "/") v = Number(r) === 0 ? 0 : Number(v) / Number(r);
        else v = Number(r) === 0 ? 0 : Number(v) % Number(r);
      }
      return v;
    };
    const parseUnary = () => {
      if (eat("!")) {
        const u = parseUnary();
        return u === MISSING_VAR ? MISSING_VAR : !u;
      }
      if (eat("-")) {
        const u = parseUnary();
        return u === MISSING_VAR ? MISSING_VAR : -Number(u);
      }
      if (eat("+")) {
        const u = parseUnary();
        return u === MISSING_VAR ? MISSING_VAR : Number(u);
      }
      return parsePrimary();
    };
    const parsePrimary = () => {
      const t = peek();
      if (!t) throw new Error("Unexpected end of condition");
      if (eat("(")) {
        const v = parseOr();
        if (!eat(")")) throw new Error("Missing closing ')'");
        return v;
      }
      pos++;
      if (t.type === "lit") return t.value;
      if (t.type === "id") {
        if (env.has(t.value)) return env.get(t.value);
        // Then in any case, for Modula-2 and Fortran names.
        const lower = t.value.toLowerCase();
        for (const [k, val] of env.entries()) {
          if (k.toLowerCase() === lower) return val;
        }
        return MISSING_VAR;
      }
      throw new Error(`Unexpected token "${t.value}"`);
    };

    const result = parseOr();
    if (pos < tokens.length) {
      throw new Error(`Unexpected trailing token "${tokens[pos].value}"`);
    }
    return { ok: true, matched: toConditionBool(result) };
  } catch (err) {
    return { ok: false, matched: false, error: err?.message || String(err) };
  }
}

