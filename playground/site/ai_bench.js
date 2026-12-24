// The assistant panel's helpers without DOM access: Markdown rendering of a
// reply, the token and rate figures of a turn, the verdict the turn's compile
// and run results give, and the table of turns exported as Markdown or JSON.

export function escapeHtml(str) {
  return String(str ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function renderInlineMarkdown(escapedLine) {
  const parts = escapedLine.split(/(`[^`\n]+`)/g);
  return parts
    .map((part, idx) => {
      if (idx % 2 === 1) return `<code>${part.slice(1, -1)}</code>`;
      return part.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
    })
    .join("");
}

function renderTextBlocks(rawText) {
  const lines = rawText.replace(/\r\n/g, "\n").split("\n");
  const out = [];
  let para = [];
  let listItems = [];

  const flushPara = () => {
    if (!para.length) return;
    out.push(`<p>${para.map((l) => renderInlineMarkdown(escapeHtml(l))).join("<br>")}</p>`);
    para = [];
  };
  const flushList = () => {
    if (!listItems.length) return;
    out.push(
      `<ul>${listItems.map((item) => `<li>${renderInlineMarkdown(escapeHtml(item))}</li>`).join("")}</ul>`
    );
    listItems = [];
  };

  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed) {
      flushPara();
      flushList();
      continue;
    }
    const hMatch = trimmed.match(/^(#{1,4})\s+(.+)$/);
    if (hMatch) {
      flushPara();
      flushList();
      out.push(`<h4 class="ai-md-h">${renderInlineMarkdown(escapeHtml(hMatch[2]))}</h4>`);
      continue;
    }
    const liMatch = line.match(/^\s*(?:[-*]|\d+\.)\s+(.+)$/);
    if (liMatch) {
      flushPara();
      listItems.push(liMatch[1]);
      continue;
    }
    flushList();
    para.push(line);
  }
  flushPara();
  flushList();
  return out.join("");
}

export function renderMarkdownSafe(markdown) {
  const src = String(markdown || "");
  if (!src.trim()) return "";
  const fenceRe = /```([A-Za-z0-9_+-]*)\n?([\s\S]*?)```/g;
  let lastIdx = 0;
  let html = "";
  let m;

  while ((m = fenceRe.exec(src)) !== null) {
    if (m.index > lastIdx) {
      html += renderTextBlocks(src.slice(lastIdx, m.index));
    }
    const lang = escapeHtml((m[1] || "code").trim());
    const code = m[2].replace(/\n$/, "");
    html +=
      `<div class="ai-code-block">` +
      `<div class="ai-code-head">` +
      `<span class="ai-code-lang">${lang}</span>` +
      `<button type="button" class="btn btn-xs btn-ghost ai-copy-code">Copy</button>` +
      `</div>` +
      `<pre><code>${escapeHtml(code)}</code></pre>` +
      `</div>`;
    lastIdx = m.index + m[0].length;
  }
  if (lastIdx < src.length) {
    html += renderTextBlocks(src.slice(lastIdx));
  }
  return html;
}

function formatTokCount(n) {
  const v = Math.round(Number(n) || 0);
  if (v >= 10000) return `${(v / 1000).toFixed(1)}k`;
  if (v >= 1000) return `${(v / 1000).toFixed(2).replace(/\.?0+$/, "")}k`;
  return String(v);
}

export function formatTokRate(v) {
  if (typeof v !== "number" || !Number.isFinite(v) || v <= 0) return "";
  return v >= 100 ? `${Math.round(v)}` : v.toFixed(1);
}

export function formatMs(ms) {
  const v = Number(ms) || 0;
  const rounded = Math.round(v);
  if (rounded < 1000) return `${rounded}ms`;
  return `${(v / 1000).toFixed(1)}s`;
}

export function formatBytesCompact(n) {
  if (typeof n !== "number" || !Number.isFinite(n) || n <= 0) return "";
  return n >= 1024 ? `${(n / 1024).toFixed(1)} KiB` : `${n} B`;
}

export function formatMetricsSummary(m) {
  if (!m) return null;
  const parts = [];
  if (m.tokPerSec > 0) {
    parts.push(`${m.exact ? "" : "~"}${formatTokRate(m.tokPerSec)} tok/s`);
  }
  if (m.completionTokens > 0) {
    parts.push(`${m.exact ? "" : "~"}${formatTokCount(m.completionTokens)} out`);
  }
  const ctxTok = m.lastPromptTokens || m.promptTokens;
  if (ctxTok > 0) {
    const ctxCached = m.lastPromptTokens ? (m.lastCachedTokens ?? 0) : (m.cachedTokens || 0);
    const cacheNote = ctxCached > 0 ? ` (${formatTokCount(Math.min(ctxCached, ctxTok))} cached)` : "";
    parts.push(`${formatTokCount(ctxTok)} in${cacheNote}`);
  }
  if (typeof m.ttftMs === "number" && m.ttftMs > 0) {
    parts.push(`TTFT ${formatMs(m.ttftMs)}`);
  }
  if (m.totalMs > 0) {
    parts.push(formatMs(m.totalMs));
  }
  if (m.steps > 1) {
    parts.push(`${m.steps} steps`);
  }
  if (!parts.length) return null;

  const tip = [];
  if (m.model) tip.push(`Model: ${m.model}`);
  if (m.tokPerSec > 0) {
    tip.push(
      `Generation: ${m.exact ? "" : "~"}${m.tokPerSec.toFixed(1)} tok/s (${m.completionTokens} tok in ${formatMs(m.predictedMs)})`
    );
  }
  if (m.promptTokPerSec > 0) {
    tip.push(
      `Prompt eval: ${m.promptTokPerSec.toFixed(1)} tok/s (${m.promptTokens} tok in ${formatMs(m.promptMs)})`
    );
  } else if (m.promptTokens > 0) {
    tip.push(`Prompt tokens: ${m.promptTokens}${m.cachedTokens > 0 ? ` (${m.cachedTokens} cached)` : ""}`);
  }
  if (typeof m.ttftMs === "number") tip.push(`TTFT: ${formatMs(m.ttftMs)}`);
  if (m.toolMs > 0) tip.push(`Tools/WASM: ${formatMs(m.toolMs)}`);
  tip.push(`Total: ${formatMs(m.totalMs)} (${m.steps} step${m.steps === 1 ? "" : "s"})`);

  return { text: parts.join(" \u00b7 "), tooltip: tip.join("\n") };
}

/**
 * The verdict of a turn: the result of its last compile or run in the tool log.
 * Returns { status: "ok"|"err"|"warn"|"none", label: string, detail: string }.
 */
export function extractVerificationVerdict(toolLog) {
  if (!Array.isArray(toolLog) || !toolLog.length) {
    return { status: "none", label: "\u2014", detail: "No compile or run executed in this turn" };
  }
  const compiles = toolLog.filter((ev) => ev?.name === "compile_or_run");
  if (!compiles.length) {
    const debugs = toolLog.filter(
      (ev) => ev?.name === "debug_start" || ev?.name === "debug_step" || ev?.name === "debug_get_state"
    );
    if (debugs.length) {
      const last = debugs[debugs.length - 1];
      const r = last.result || {};
      if (r.ok === false) {
        return { status: "err", label: "DBG \u00b7 err", detail: r.error || "Debugger failed" };
      }
      if (r.status === "paused") {
        const loc = r.location ? ` ${r.location.file}:${r.location.line}` : "";
        return { status: "ok", label: "DBG \u00b7 paused", detail: `Debugger paused${loc}` };
      }
      if (r.status === "exited") {
        const code = typeof r.exit_code === "number" ? r.exit_code : 0;
        return { status: code === 0 ? "ok" : "warn", label: `DBG \u00b7 exit ${code}`, detail: `Debug session exited with ${code}` };
      }
      if (r.status === "faulted") {
        return { status: "warn", label: "DBG \u00b7 fault", detail: r.error || "Paused on runtime fault" };
      }
      return { status: "ok", label: `DBG \u00b7 ${r.status || "ok"}`, detail: "SSA debugger tool succeeded" };
    }
    const errs = toolLog.filter((ev) => ev?.result?.ok === false).length;
    if (errs > 0) {
      return { status: "warn", label: `${errs} tool err`, detail: `${errs} tool call(s) returned errors` };
    }
    return {
      status: "none",
      label: `${toolLog.length} tool${toolLog.length === 1 ? "" : "s"}`,
      detail: "Edited or inspected files without running badc",
    };
  }
  const last = compiles[compiles.length - 1];
  const r = last.result || {};
  const mode = r.mode || last.args?.mode || "run";
  const diags = Array.isArray(r.diagnostics) ? r.diagnostics : [];
  const errCount = diags.filter((d) => d?.severity === "error").length;

  if (r.ok === false) {
    const label = errCount > 0 ? `FAIL \u00b7 ${errCount} err` : "FAIL";
    return { status: "err", label, detail: r.error || "Compilation/run failed" };
  }
  if (mode === "run") {
    const exit = typeof r.exit_code === "number" ? r.exit_code : 0;
    if (exit === 0) {
      const ms = typeof r.run_ms === "number" ? ` (${Math.round(r.run_ms)}ms)` : "";
      return { status: "ok", label: "PASS \u00b7 exit 0", detail: `Compiled and ran cleanly with exit code 0${ms}` };
    }
    return { status: "warn", label: `exit ${exit}`, detail: `Ran with non-zero exit code ${exit}` };
  }
  if (mode === "build") {
    const bytes = typeof r.binary_bytes === "number" ? r.binary_bytes : r.binary_size;
    const sz = formatBytesCompact(bytes);
    const label = sz ? `BUILT \u00b7 ${sz}` : "BUILT";
    return { status: "ok", label, detail: `${r.binary_format || "binary"} ${r.binary_name || ""}`.trim() };
  }
  if (mode === "asm") {
    const lines = typeof r.asm === "string" ? r.asm.split("\n").filter(Boolean).length : 0;
    return { status: "ok", label: lines ? `ASM \u00b7 ${lines}L` : "ASM OK", detail: "Compiled to target assembly" };
  }
  if (mode === "ssa") {
    return { status: "ok", label: "SSA OK", detail: "Lowered to SSA IR" };
  }
  return { status: "ok", label: `${String(mode).toUpperCase()} OK`, detail: `badc ${mode} succeeded` };
}

export function buildBenchmarkEntry({
  id,
  model,
  provider,
  target,
  prompt,
  metrics,
  toolLog,
  aborted = false,
  error = "",
}) {
  const verdict = error
    ? { status: "err", label: aborted ? "STOPPED" : "ERROR", detail: error }
    : extractVerificationVerdict(toolLog);
  const m = metrics || {};
  return {
    id,
    timestamp: new Date().toISOString(),
    model: m.model || model || "(unknown)",
    provider: provider || "",
    target: target || "",
    prompt: String(prompt || "").trim().slice(0, 140),
    tokPerSec: m.tokPerSec > 0 ? +m.tokPerSec.toFixed(2) : null,
    promptTokPerSec: m.promptTokPerSec > 0 ? +m.promptTokPerSec.toFixed(2) : null,
    ttftMs: typeof m.ttftMs === "number" && m.ttftMs >= 0 ? Math.round(m.ttftMs) : null,
    totalMs: typeof m.totalMs === "number" && m.totalMs > 0 ? Math.round(m.totalMs) : null,
    promptTokens: m.lastPromptTokens || m.promptTokens || 0,
    cachedTokens: m.lastPromptTokens ? (m.lastCachedTokens ?? 0) : (m.cachedTokens || 0),
    completionTokens: m.completionTokens || 0,
    steps: m.steps || 1,
    toolCalls: Array.isArray(toolLog) ? toolLog.length : 0,
    exact: Boolean(m.exact),
    verdict,
  };
}

export function renderBenchmarkMarkdown(runs) {
  if (!Array.isArray(runs) || !runs.length) return "";
  const escCell = (s) => String(s ?? "").replaceAll("|", "\\|").replaceAll("\n", " ");
  const header = [
    "| # | Model | Target | Gen tok/s | Prompt tok/s | TTFT | Tokens (out/in) | badc Verify | Wall |",
    "|---:|---|---|---:|---:|---:|---:|---|---:|",
  ];
  const rows = runs.map((r, idx) => {
    const gen = r.tokPerSec ? `${r.exact ? "" : "~"}${formatTokRate(r.tokPerSec)}` : "-";
    const pr = r.promptTokPerSec ? formatTokRate(r.promptTokPerSec) : "-";
    const ttft = r.ttftMs != null ? formatMs(r.ttftMs) : "-";
    const toks =
      r.completionTokens || r.promptTokens
        ? `${r.completionTokens || 0} / ${r.promptTokens || 0}`
        : "-";
    const wall = r.totalMs != null ? formatMs(r.totalMs) : "-";
    return `| ${idx + 1} | \`${escCell(r.model)}\` | ${escCell(r.target || "-")} | ${gen} | ${pr} | ${ttft} | ${toks} | ${escCell(r.verdict?.label || "-")} | ${wall} |`;
  });
  return [...header, ...rows].join("\n");
}
