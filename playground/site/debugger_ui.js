// Pure rendering and state helpers for the playground SSA debugger UI.

function escapeHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

export function bpKey(file, line) {
  return `${file}:${line}`;
}

export function classifyDebugValue(val) {
  const s = String(val ?? "");
  if (
    s === "NULL" ||
    s === "<unavailable>" ||
    s === "<unreadable>" ||
    s === "<incomplete>" ||
    s === "<uninitialized>"
  ) {
    return "dbg-val-null";
  }
  if (s === "true" || s === "false" || s.startsWith("true (")) {
    return "dbg-val-bool";
  }
  if (s.startsWith("\"") || s.includes(" \"")) {
    return "dbg-val-str";
  }
  if (s.startsWith("0x") || s.startsWith("&")) {
    return "dbg-val-ptr";
  }
  if (/^-?(?:\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|NaN|-?inf)(?:\s*\('.*'\))?$/.test(s)) {
    return "dbg-val-num";
  }
  return "";
}

function countNewlinesIn(str, start, end) {
  let n = 0;
  for (let i = start; i < end; i++) {
    if (str.charCodeAt(i) === 10) n++;
  }
  return n;
}

/**
 * Shift breakpoints for a file when lines are inserted or removed around an edit.
 */
export function adjustBreakpointsForEdit(bpSet, oldText, newText, cursorEnd) {
  if (!bpSet || bpSet.size === 0 || oldText === newText) return false;
  const oldLen = oldText.length;
  const newLen = newText.length;

  let prefixCap = Math.min(oldLen, newLen);
  if (cursorEnd !== undefined && cursorEnd !== null) {
    const c = Math.max(0, Math.min(cursorEnd, newLen));
    const maxStart = newLen > oldLen ? Math.max(0, c - (newLen - oldLen)) : c;
    prefixCap = Math.min(prefixCap, maxStart);
  }
  let prefix = 0;
  while (prefix < prefixCap && oldText.charCodeAt(prefix) === newText.charCodeAt(prefix)) {
    prefix++;
  }
  let suffix = 0;
  const maxSuffix = Math.min(oldLen - prefix, newLen - prefix);
  while (
    suffix < maxSuffix &&
    oldText.charCodeAt(oldLen - 1 - suffix) === newText.charCodeAt(newLen - 1 - suffix)
  ) {
    suffix++;
  }

  const oldStart = prefix;
  const oldEnd = oldLen - suffix;
  const newEnd = newLen - suffix;
  const removed = countNewlinesIn(oldText, oldStart, oldEnd);
  const added = countNewlinesIn(newText, prefix, newEnd);
  const delta = added - removed;
  if (delta === 0 && removed === 0) return false;

  const newLines = 1 + countNewlinesIn(newText, 0, newLen);
  const startLine = 1 + countNewlinesIn(oldText, 0, oldStart);
  const atCol0 = oldStart === 0 || oldText.charCodeAt(oldStart - 1) === 10;
  const endsAtLineBoundary = oldEnd > oldStart && oldText.charCodeAt(oldEnd - 1) === 10;

  const next = new Set();
  for (const ln of bpSet) {
    if (removed === 0) {
      const shift = atCol0 ? ln >= startLine : ln > startLine;
      const target = shift ? ln + delta : ln;
      if (target >= 1 && target <= newLines) next.add(target);
    } else if (atCol0 && endsAtLineBoundary) {
      if (ln < startLine) {
        next.add(ln);
      } else if (ln >= startLine + removed) {
        const target = ln + delta;
        if (target >= 1 && target <= newLines) next.add(target);
      }
    } else if (ln <= startLine) {
      if (ln <= newLines) next.add(ln);
    } else if (ln > startLine + removed) {
      const target = ln + delta;
      if (target >= 1 && target <= newLines) next.add(target);
    }
  }

  bpSet.clear();
  for (const ln of next) bpSet.add(ln);
  return true;
}

function makePathSeg(seen, name) {
  const occ = seen.get(name) || 0;
  seen.set(name, occ + 1);
  return occ === 0 ? name : `${name}#${occ}`;
}

/**
 * Snapshot top-level and expanded variable values for changed-value highlighting across steps.
 */
export function snapshotVarValues(frameId, variables, expandedNodes = null) {
  const out = new Map();
  if (!variables) return out;
  const record = (scope, list, prefix = "") => {
    const seen = new Map();
    for (const v of list || []) {
      const seg = makePathSeg(seen, v.name);
      const path = `${scope}:${prefix}${seg}`;
      out.set(`${frameId}:${path}`, v.value);
      const children = (expandedNodes && expandedNodes.get(path)) || v.children;
      if (children && children.length > 0) {
        record(scope, children, `${prefix}${seg}.`);
      }
    }
  };
  record("params", variables.params);
  record("locals", variables.locals);
  record("globals", variables.globals);
  return out;
}

/**
 * Find open lazy-expandable nodes that need a fresh `expand` call after a step or frame switch.
 */
export function collectPendingExpands(variables, openPaths, expandedNodes, loadingPaths) {
  const out = [];
  if (!variables || !openPaths || openPaths.size === 0) return out;
  const walk = (scope, list, prefix = "") => {
    const seen = new Map();
    for (const v of list || []) {
      const seg = makePathSeg(seen, v.name);
      const path = `${scope}:${prefix}${seg}`;
      const cached = expandedNodes.get(path);
      if (openPaths.has(path) && v.expand && !cached && !loadingPaths.has(path)) {
        out.push({ path, expand: v.expand });
      }
      const children = cached || v.children;
      if (children && children.length > 0 && openPaths.has(path)) {
        walk(scope, children, `${prefix}${seg}.`);
      }
    }
  };
  walk("params", variables.params);
  walk("locals", variables.locals);
  walk("globals", variables.globals);
  return out;
}

function renderVarNodes(vars, opts) {
  const { scope, frameId, depth, prefix, prevValues, openPaths, expandedNodes, loadingPaths } = opts;
  let html = "";
  const seen = new Map();
  for (const v of vars) {
    const seg = makePathSeg(seen, v.name);
    const path = `${scope}:${prefix}${seg}`;
    const valueKey = `${frameId}:${path}`;
    const changed =
      prevValues && prevValues.size > 0 && prevValues.has(valueKey) && prevValues.get(valueKey) !== v.value;
    const cachedChildren = expandedNodes.get(path);
    const children = cachedChildren || v.children || [];
    const hasStaticChildren = children.length > 0;
    const canLazyExpand = Boolean(v.expand && !cachedChildren);
    const expandable = hasStaticChildren || canLazyExpand;
    const isOpen = expandable && openPaths.has(path);
    const isLoading = loadingPaths.has(path);
    const padLeft = 0.625 + depth * 0.875;
    const valCls = classifyDebugValue(v.value);

    html += `<div class="dbg-var-row${changed ? " dbg-var-changed" : ""}" style="padding-left:${padLeft}rem">`;
    if (expandable) {
      const expAttr = canLazyExpand
        ? ` data-expand="${escapeHtml(JSON.stringify(v.expand))}"`
        : "";
      // A disclosure button is named by what it shows; `aria-expanded`
      // carries its state (WAI-ARIA APG, Disclosure pattern).
      html += `<button type="button" class="dbg-var-toggle" data-var-path="${escapeHtml(path)}" data-focus-key="var:${escapeHtml(path)}"${expAttr} aria-label="${escapeHtml(v.name)}" aria-expanded="${isOpen ? "true" : "false"}">${isOpen ? "&#9662;" : "&#9656;"}</button>`;
    } else {
      html += `<span class="dbg-var-spacer"></span>`;
    }
    html += `<span class="dbg-var-name">${escapeHtml(v.name)}</span>`;
    if (v.type_name) {
      html += `<span class="dbg-var-type">${escapeHtml(v.type_name)}</span>`;
    }
    if (v.value !== "") {
      html += `<span class="dbg-var-eq">=</span>`;
      html += `<span class="dbg-var-val${valCls ? ` ${valCls}` : ""}">${escapeHtml(v.value)}</span>`;
    }
    if (changed) html += `<span class="sr-only"> (changed)</span>`;
    html += `</div>`;

    if (isOpen) {
      if (isLoading) {
        html += `<div class="dbg-var-row" style="padding-left:${padLeft + 1.125}rem"><span class="dbg-val-null">loading&hellip;</span></div>`;
      } else if (children.length > 0) {
        html += renderVarNodes(children, {
          ...opts,
          depth: depth + 1,
          prefix: `${prefix}${seg}.`,
        });
      }
    }
  }
  return html;
}

export function renderVariablesHtml(variables, { frameId, prevValues, openPaths, expandedNodes, loadingPaths, scopeOpen }) {
  if (!variables) {
    return `<div class="dbg-empty">Start debugging to inspect parameters, locals, and globals.</div>`;
  }
  const sections = [
    { key: "params", label: "Parameters", items: variables.params || [] },
    { key: "locals", label: "Locals", items: variables.locals || [] },
    { key: "globals", label: "Globals", items: variables.globals || [] },
  ];
  const nonEmpty = sections.filter((s) => s.items.length > 0);
  if (nonEmpty.length === 0) {
    return `<div class="dbg-empty">No debug variable metadata for this frame.</div>`;
  }
  let html = "";
  for (const sec of nonEmpty) {
    const isOpen = scopeOpen[sec.key] !== false;
    html += `<details class="dbg-scope-group" data-scope="${sec.key}"${isOpen ? " open" : ""}>`;
    html += `<summary class="dbg-scope-head" data-focus-key="scope:${sec.key}"><span class="dbg-scope-chev" aria-hidden="true">&#9656;</span><span>${sec.label}</span><span class="dbg-scope-count">${sec.items.length}</span></summary>`;
    html += renderVarNodes(sec.items, {
      scope: sec.key,
      frameId,
      depth: 0,
      prefix: "",
      prevValues,
      openPaths,
      expandedNodes,
      loadingPaths,
    });
    html += `</details>`;
  }
  return html;
}

export function renderStackHtml(frames, selectedFrameIdx) {
  if (!frames || frames.length === 0) {
    return `<div class="dbg-empty">No active frames.</div>`;
  }
  let html = "";
  for (let i = 0; i < frames.length; i++) {
    const f = frames[i];
    if (i > 0 && f.index > frames[i - 1].index + 1) {
      const omitted = f.index - frames[i - 1].index - 1;
      html += `<div class="dbg-stack-gap">&hellip; ${omitted} frames omitted &hellip;</div>`;
    }
    const active = f.index === selectedFrameIdx;
    const dim = !f.is_user;
    const loc = f.file && f.line > 0 ? `${f.file}:${f.line}` : f.file || "<runtime>";
    html += `<button type="button" class="dbg-stack-row${active ? " active" : ""}${dim ? " dim" : ""}" data-frame-idx="${f.index}" data-focus-key="frame:${f.index}"${active ? ` aria-current="true"` : ""}>`;
    html += `<span class="dbg-stack-idx">#${f.index}</span>`;
    html += `<span class="dbg-stack-fn">${escapeHtml(f.function)}()</span>`;
    html += `<span class="dbg-stack-loc">${escapeHtml(loc)}</span>`;
    html += `</button>`;
  }
  return html;
}

export function sortedBreakpointsList(breakpointsMap) {
  const entries = [];
  for (const [file, lines] of breakpointsMap.entries()) {
    for (const line of lines) {
      entries.push({ file, line });
    }
  }
  entries.sort((a, b) => a.file.localeCompare(b.file) || a.line - b.line);
  return entries;
}

export function renderBreakpointsHtml(breakpointsMap, resolvedMap, sessionActive) {
  const entries = sortedBreakpointsList(breakpointsMap);
  if (entries.length === 0) {
    return {
      count: 0,
      html: `<div class="dbg-empty">Click a line number in the editor gutter, or press <kbd>F9</kbd> or <strong>Breakpoint</strong> for the cursor's line, to toggle a breakpoint.</div>`,
    };
  }
  let html = "";
  for (const { file, line } of entries) {
    const key = bpKey(file, line);
    const res = sessionActive ? resolvedMap.get(key) : null;
    const unverified = Boolean(res && !res.verified);
    let note = "";
    if (res && res.verified && res.resolved_line && res.resolved_line !== line) {
      note = ` &rarr; line ${res.resolved_line}`;
    } else if (unverified) {
      note = " (unverified)";
    }
    html += `<div class="dbg-bp-row">`;
    const where = escapeHtml(`${file}:${line}`);
    html += `<button type="button" class="dbg-bp-jump" data-bp-file="${escapeHtml(file)}" data-bp-line="${line}" data-focus-key="bp:${where}">`;
    html += `<span class="dbg-bp-dot${unverified ? " unverified" : ""}" aria-hidden="true"></span>`;
    html += `<span>${escapeHtml(file)}:${line}</span>`;
    if (note) html += `<span class="dbg-bp-note">${note}</span>`;
    html += `</button>`;
    html += `<button type="button" class="dbg-bp-rm" data-bp-rm-file="${escapeHtml(file)}" data-bp-rm-line="${line}" data-focus-key="bp-rm:${where}" title="Remove breakpoint" aria-label="Remove breakpoint ${where}">&times;</button>`;
    html += `</div>`;
  }
  return { count: entries.length, html };
}
