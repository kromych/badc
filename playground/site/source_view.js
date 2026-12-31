import { bpKey } from "./debugger_ui.js";
import { els } from "./app_elements.js";

export function createSourceView(host) {
  let asmLineMap = null; // { files, asmToSrc, srcToBand, srcByFile } -- valid only until next edit
  let ssaLineMap = null; // the same for the SSA view
  let activeTrackedKey = null;
  let asmElemsByKey = new Map();
  let ssaElemsByKey = new Map();
  let bandElemByLine = new Map();
  let activeTrackedElems = [];
  let lastLineNumberKey = "";
  let ownCodeTop = 0; // the position scrollToOwnCode gave the output
  function srcLineKey(file, line) {
    return `${file}:${line}`;
  }

  function buildAsmLineMap(rawMap) {
    if (!rawMap || !Array.isArray(rawMap.files) || !Array.isArray(rawMap.rows) || rawMap.rows.length === 0) {
      return null;
    }
    const files = rawMap.files.map((f) => String(f || ""));
    const asmToSrc = new Map();
    const srcToBand = new Map();
    const srcByFile = new Map();

    for (const row of rawMap.rows) {
      if (!Array.isArray(row) || row.length < 3) continue;
      const [asmIdx, fileIdx, srcLine] = row;
      if (!Number.isInteger(asmIdx) || !Number.isInteger(srcLine) || srcLine <= 0) continue;
      const file = files[fileIdx];
      if (!file) continue;
      const key = srcLineKey(file, srcLine);
      // The band follows the source line, so the assembly and the SSA view
      // color a line alike and neighboring lines apart.
      const band = srcLine % 8;
      srcToBand.set(key, band);
      asmToSrc.set(asmIdx, { file, line: srcLine, key, band });
      let perFile = srcByFile.get(file);
      if (!perFile) {
        perFile = new Map();
        srcByFile.set(file, perFile);
      }
      if (!perFile.has(srcLine)) perFile.set(srcLine, band);
    }
    return asmToSrc.size > 0 ? { files, asmToSrc, srcToBand, srcByFile } : null;
  }

  // The line map and the mapped rows of the output view on show.
  function trackedMap() {
    return host.activeMode === "asm" ? asmLineMap : host.activeMode === "ssa" ? ssaLineMap : null;
  }

  function trackedElems() {
    return host.activeMode === "ssa" ? ssaElemsByKey : asmElemsByKey;
  }

  function isLineTrackingVisible() {
    return Boolean(trackedMap() && els.asmColorToggle.checked);
  }

  function clearActiveTrackedHighlight() {
    for (const el of activeTrackedElems) {
      el.classList.remove("active-track");
    }
    activeTrackedElems = [];
    activeTrackedKey = null;
  }

  function setActiveTrackedKey(key, { scrollAsm = false, force = false } = {}) {
    const next = isLineTrackingVisible() && key && trackedMap().srcToBand.has(key) ? key : null;
    if (next === activeTrackedKey && !scrollAsm && !force) return;
    clearActiveTrackedHighlight();
    activeTrackedKey = next;
    if (!next) return;

    const asmNodes = trackedElems().get(next);
    if (asmNodes && asmNodes.length > 0) {
      for (const el of asmNodes) {
        el.classList.add("active-track");
        activeTrackedElems.push(el);
      }
      if (scrollAsm) {
        asmNodes[0].scrollIntoView({ block: "nearest" });
      }
    }
    const sep = next.lastIndexOf(":");
    const file = next.slice(0, sep);
    const line = Number(next.slice(sep + 1));
    if (file === host.projectContext.currentFile().name) {
      const bandEl = bandElemByLine.get(line);
      if (bandEl) {
        bandEl.classList.add("active-track");
        activeTrackedElems.push(bandEl);
      }
      const lnEl = els.lineNumbers.children[line - 1];
      if (lnEl) {
        lnEl.classList.add("active-track");
        activeTrackedElems.push(lnEl);
      }
    }
  }

  function renderEditorLineBands() {
    els.editorLineBands.innerHTML = "";
    bandElemByLine = new Map();
    const fileName = host.projectContext.currentFile().name;
    const maxLines = countLines(els.codeEditor.value);
    const metrics = host.editorMetrics();
    let html = "";
    if (isLineTrackingVisible()) {
      const perFile = trackedMap().srcByFile.get(fileName);
      if (perFile && perFile.size > 0) {
        for (const [line, band] of perFile) {
          if (line < 1 || line > maxLines) continue;
          const top = (line - 1) * metrics.line + metrics.top;
          const active = activeTrackedKey === srcLineKey(fileName, line) ? " active-track" : "";
          html += `<div class="editor-band band-${band}${active}" data-line="${line}" style="top:${top}px"></div>`;
        }
      }
    }

    // Execution and selected caller frame highlights while paused or faulted.
    if (host.debugSession.debugState.status === "paused" || host.debugSession.debugState.status === "faulted") {
      const topLoc = host.debugSession.debugState.location;
      if (topLoc && topLoc.file === fileName && topLoc.line >= 1 && topLoc.line <= maxLines) {
        const top = (topLoc.line - 1) * metrics.line + metrics.top;
        html += `<div class="editor-band dbg-current-band" style="top:${top}px"></div>`;
      }
      if (host.debugSession.debugState.selectedFrameIdx > 0) {
        const selFrame = host.debugSession.selectedDebugFrame();
        if (
          selFrame &&
          selFrame.file === fileName &&
          selFrame.line >= 1 &&
          selFrame.line <= maxLines &&
          (!topLoc || topLoc.file !== fileName || topLoc.line !== selFrame.line)
        ) {
          const top = (selFrame.line - 1) * metrics.line + metrics.top;
          html += `<div class="editor-band dbg-caller-band" style="top:${top}px"></div>`;
        }
      }
    }

    els.editorLineBands.innerHTML = html;
    for (const el of els.editorLineBands.children) {
      if (el.dataset.line) {
        const ln = Number(el.dataset.line);
        bandElemByLine.set(ln, el);
        if (el.classList.contains("active-track")) activeTrackedElems.push(el);
      }
    }
    host.syncEditorScroll();
  }

  function invalidateAsmLineMap() {
    host.editorRev++;
    if (!asmLineMap && !ssaLineMap && !activeTrackedKey) return;
    clearActiveTrackedHighlight();
    const hadSsa = ssaLineMap !== null;
    asmLineMap = null;
    ssaLineMap = null;
    asmElemsByKey = new Map();
    ssaElemsByKey = new Map();
    if (hadSsa) renderSsa();
    bandElemByLine = new Map();
    if (host.debugSession.debugState.status === "paused" || host.debugSession.debugState.status === "faulted") {
      renderEditorLineBands();
    } else {
      els.editorLineBands.innerHTML = "";
    }
    for (const el of els.asmPre.querySelectorAll(".asm-line.asm-mapped, .asm-line.active-track")) {
      el.className = "asm-line";
      delete el.dataset.srcFile;
      delete el.dataset.srcLine;
      el.removeAttribute("title");
    }
    for (const el of els.lineNumbers.querySelectorAll(".ln.src-mapped, .ln.active-track")) {
      el.classList.remove("src-mapped", "active-track");
    }
    lastLineNumberKey = "";
    updateLineNumbers();
  }

  function highlightOperands(ops) {
    const tokens = ops.split(/(\s+|,|[(]|[)])/);
    return tokens
      .map((tok) => {
        if (!tok) return "";
        if (/^%[a-z0-9]+$/i.test(tok) || /^(?:[xwvqdsbh]\d+|sp|lr|xzr|wzr|fp)(?:\.[a-z0-9]+)?$/i.test(tok)) {
          return `<span class="asm-reg">${host.escapeHtml(tok)}</span>`;
        }
        if (/^(?:\$|#)?-?(?:0x[0-9a-f]+|\d+)$/i.test(tok)) {
          return `<span class="asm-imm">${host.escapeHtml(tok)}</span>`;
        }
        return host.escapeHtml(tok);
      })
      .join("");
  }

  function renderAsm() {
    const showHex = els.asmHexToggle.checked;
    const hideNops = els.asmNopToggle.checked;
    const showLines = isLineTrackingVisible();
    const rawLines = host.lastAsmText.split("\n");
    // Drop trailing empty split entry from final newline so line count stays exact.
    if (rawLines.length > 0 && rawLines[rawLines.length - 1] === "") {
      rawLines.pop();
    }

    const parts = [];
    for (let idx = 0; idx < rawLines.length; idx++) {
      const line = rawLines[idx];
      if (hideNops && /^\s*[0-9a-f]+:\s+(?:90|1f 20 03 d5|d503201f)\s+nop\s*$/i.test(line)) {
        continue;
      }
      let inner;
      if (/^\s*\./.test(line)) inner = `<span class="asm-sec">${host.escapeHtml(line)}</span>`;
      else if (/^[A-Za-z_.$][A-Za-z0-9_.$]*:\s*$/.test(line)) inner = `<span class="asm-lbl">${host.escapeHtml(line)}</span>`;
      else {
        const m = line.match(/^(\s*[0-9a-f]+:\s+)([0-9a-f]{2}(?: [0-9a-f]{2})*|[0-9a-f]{8})(\s+)(\S+)([\t ]+.*)?$/i);
        if (m) {
          const [, addr, hex, gap, op, rest = ""] = m;
          const prefix = showHex ? `<span class="asm-hex">${host.escapeHtml(addr + hex + gap)}</span>` : "    ";
          inner = `${prefix}<span class="asm-op">${host.escapeHtml(op)}</span>${highlightOperands(rest)}`;
        } else if (/^\s*(?:#|\/\/|;)/.test(line)) {
          inner = `<span class="asm-cmt">${host.escapeHtml(line)}</span>`;
        } else {
          inner = host.escapeHtml(line);
        }
      }
      const loc = showLines ? asmLineMap.asmToSrc.get(idx) : null;
      if (loc) {
        const active = activeTrackedKey === loc.key ? " active-track" : "";
        const fileAttr = host.escapeHtml(loc.file);
        parts.push(
          `<span class="asm-line asm-mapped band-${loc.band}${active}" data-src-file="${fileAttr}" data-src-line="${loc.line}" title="${fileAttr}:${loc.line} (click to jump)">${inner}</span>`
        );
      } else {
        parts.push(`<span class="asm-line">${inner || " "}</span>`);
      }
    }

    els.asmPre.innerHTML = parts.join("") || `<span class="asm-cmt">(empty assembly listing)</span>`;
    asmElemsByKey = new Map();
    if (showLines) {
      for (const el of els.asmPre.children) {
        const f = el.dataset.srcFile;
        const ln = el.dataset.srcLine;
        if (!f || !ln) continue;
        const k = srcLineKey(f, Number(ln));
        let list = asmElemsByKey.get(k);
        if (!list) {
          list = [];
          asmElemsByKey.set(k, list);
        }
        list.push(el);
        if (el.classList.contains("active-track")) activeTrackedElems.push(el);
      }
    }
  }

  // One SSA dump line as HTML: comments, the function and block headers,
  // the value an instruction defines, its operation, the values, blocks and
  // numbers it names, and the place the allocator gave it.
  function highlightSsaLine(line) {
    const rest = (s) =>
      s.split(/(\bv\d+\b|\bb\d+\b|-?\b\d+\b|\b[a-z_]+=)/)
        .map((tok) => {
          if (/^v\d+$/.test(tok)) return `<span class="ssa-val">${tok}</span>`;
          if (/^b\d+$/.test(tok)) return `<span class="asm-lbl">${tok}</span>`;
          if (/^-?\d+$/.test(tok)) return `<span class="asm-imm">${tok}</span>`;
          if (/^[a-z_]+=$/.test(tok)) return `<span class="ssa-key">${tok}</span>`;
          return host.escapeHtml(tok);
        })
        .join("");
    if (/^\s*;/.test(line)) return `<span class="asm-cmt">${host.escapeHtml(line)}</span>`;
    let m = line.match(/^(\s*)(fn|block)\b(.*)$/);
    if (m) return `${m[1]}<span class="asm-sec">${m[2]}</span>${rest(m[3])}`;
    m = line.match(/^(\s*)(v\d+)(\s+)([A-Za-z][A-Za-z0-9_]*)(.*?)(\s+->\s+)(\S+)(.*)$/);
    if (m) {
      const [, pad, val, gap, op, args, arrow, place, marks] = m;
      return `${pad}<span class="ssa-val">${val}</span>${gap}<span class="asm-op">${op}</span>` +
        `${rest(args)}<span class="asm-cmt">${host.escapeHtml(arrow)}</span>` +
        `<span class="asm-reg">${host.escapeHtml(place)}</span><span class="asm-cmt">${host.escapeHtml(marks)}</span>`;
    }
    m = line.match(/^(\s*)(terminator)(\s+)([A-Za-z]+)(.*)$/);
    if (m) return `${m[1]}<span class="asm-sec">${m[2]}</span>${m[3]}<span class="asm-op">${m[4]}</span>${rest(m[5])}`;
    return rest(line);
  }

  function renderSsa() {
    const showLines = Boolean(ssaLineMap && els.asmColorToggle.checked);
    const lines = host.lastSsaText.split("\n");
    if (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
    // A very large dump is shown as text.
    const plain = host.lastSsaText.length > 524288;
    const parts = [];
    for (let idx = 0; idx < lines.length; idx++) {
      const inner = plain ? host.escapeHtml(lines[idx]) : highlightSsaLine(lines[idx]);
      const loc = showLines ? ssaLineMap.asmToSrc.get(idx) : null;
      if (loc) {
        const active = activeTrackedKey === loc.key ? " active-track" : "";
        const fileAttr = host.escapeHtml(loc.file);
        parts.push(
          `<span class="asm-line asm-mapped band-${loc.band}${active}" data-src-file="${fileAttr}" data-src-line="${loc.line}" title="${fileAttr}:${loc.line} (click to jump)">${inner}</span>`
        );
      } else {
        parts.push(`<span class="asm-line">${inner || " "}</span>`);
      }
    }
    els.ssaPre.innerHTML = parts.join("");
    ssaElemsByKey = new Map();
    if (!showLines) return;
    for (const el of els.ssaPre.children) {
      const f = el.dataset.srcFile;
      const ln = el.dataset.srcLine;
      if (!f || !ln) continue;
      const k = srcLineKey(f, Number(ln));
      let list = ssaElemsByKey.get(k);
      if (!list) {
        list = [];
        ssaElemsByKey.set(k, list);
      }
      list.push(el);
      if (el.classList.contains("active-track")) activeTrackedElems.push(el);
    }
  }

  function diagMatchesActiveFile(d) {
    const file = host.projectContext.currentFile();
    if (!d.file) return true;
    if (d.file === file.name) return true;
    if (host.projectContext.currentProject().files.length === 1 && (d.file === "playground.c" || d.file === "playground.s")) {
      return true;
    }
    return false;
  }

  function renderDiagnostics(diags) {
    els.diagList.innerHTML = "";
    if (!diags || diags.length === 0) {
      els.diagPanel.classList.add("hidden");
      return;
    }
    const errCount = diags.filter((d) => d.severity === "error").length;
    const warnCount = diags.filter((d) => d.severity === "warning").length;
    const parts = [];
    if (errCount) parts.push(`${errCount} error${errCount > 1 ? "s" : ""}`);
    if (warnCount) parts.push(`${warnCount} warning${warnCount > 1 ? "s" : ""}`);
    els.diagTitle.textContent = parts.length ? `Diagnostics (${parts.join(", ")})` : "Diagnostics";

    const proj = host.projectContext.currentProject();
    const multi = proj.files.length > 1;
    for (const d of diags) {
      const li = document.createElement("li");
      li.className = "diag-item";

      const sev = document.createElement("span");
      const sevClass =
        d.severity === "error" || d.severity === "warning" || d.severity === "note" || d.severity === "info"
          ? d.severity
          : "note";
      sev.className = `diag-sev-${sevClass}`;
      sev.textContent = d.severity;
      li.appendChild(sev);

      const validLine = Number.isInteger(d.line) && d.line > 0;
      const matchedFile = d.file
        ? proj.files.find((f) => f.name === d.file)
        : null;
      if (validLine) {
        const loc = document.createElement("span");
        loc.className = "diag-loc";
        const at = Number.isInteger(d.column) && d.column > 0 ? `${d.line}:${d.column}` : `${d.line}`;
        loc.textContent =
          d.file && (multi || (matchedFile && matchedFile.name !== proj.activeFile))
            ? `${d.file}:${at}`
            : `line ${at}`;
        li.appendChild(loc);
      }
      if (d.code) {
        const code = document.createElement("span");
        code.className = "diag-code";
        code.textContent = `[${d.code}]`;
        li.appendChild(code);
      }
      const msg = document.createElement("span");
      msg.className = "diag-msg";
      msg.textContent = d.text || d.rendered;
      li.appendChild(msg);

      if (validLine) {
        li.addEventListener("click", () => {
          if (matchedFile && matchedFile.name !== host.projectContext.currentProject().activeFile) {
            host.switchToFile(matchedFile.name, false);
          }
          host.jumpToLine(d.line);
        });
      }
      els.diagList.appendChild(li);
    }
    els.diagPanel.classList.remove("hidden");
  }

  function countLines(str) {
    let count = 1;
    let idx = -1;
    while ((idx = str.indexOf("\n", idx + 1)) !== -1) count++;
    return count;
  }

  function updateLineNumbers() {
    host.debugSession.syncBreakpointToggle();
    const count = countLines(els.codeEditor.value);
    const activeFileName = host.projectContext.currentProject().activeFile;
    const mappedLines = isLineTrackingVisible() ? trackedMap().srcByFile.get(activeFileName) : null;
    const fileBps = host.debugSession.breakpoints.get(activeFileName) || null;
    const dbgActive = host.debugSession.isDebugActive();
    const curDbgLine =
      (host.debugSession.debugState.status === "paused" || host.debugSession.debugState.status === "faulted") &&
      host.debugSession.debugState.location &&
      host.debugSession.debugState.location.file === activeFileName
        ? host.debugSession.debugState.location.line
        : 0;
    const callerFrame =
      (host.debugSession.debugState.status === "paused" || host.debugSession.debugState.status === "faulted") &&
      host.debugSession.debugState.selectedFrameIdx > 0
        ? host.debugSession.selectedDebugFrame()
        : null;
    const callerDbgLine =
      callerFrame && callerFrame.file === activeFileName && callerFrame.line !== curDbgLine
        ? callerFrame.line
        : 0;
    const lineTracking = isLineTrackingVisible();
    const diagByLine = new Map();
    for (const d of host.lastDiagnostics) {
      if (!Number.isInteger(d.line) || d.line <= 0) continue;
      if (!diagMatchesActiveFile(d)) continue;
      if (diagByLine.get(d.line) !== "error") diagByLine.set(d.line, d.severity);
    }
    let key = `${activeFileName}|${count}|${mappedLines ? mappedLines.size : 0}|${curDbgLine}|${callerDbgLine}|${dbgActive ? 1 : 0}|${lineTracking ? 1 : 0}|${activeTrackedKey || ""}`;
    if (fileBps) {
      for (const ln of fileBps) {
        const res = dbgActive ? host.debugSession.debugState.resolvedBps.get(bpKey(activeFileName, ln)) : null;
        key += `|bp:${ln}:${res ? (res.verified ? 1 : 0) : 2}`;
      }
    }
    for (const [ln, sev] of diagByLine) key += `|${ln}:${sev}`;
    if (key === lastLineNumberKey) {
      host.syncEditorScroll();
      return;
    }
    lastLineNumberKey = key;
    const lnTitle = lineTracking
      ? "Click dot or Shift+click to toggle breakpoint; click number to highlight line"
      : "Click to toggle breakpoint";
    let html = "";
    for (let i = 1; i <= count; i++) {
      const sev = diagByLine.get(i);
      let cls = sev === "error" ? "ln diag-err" : sev === "warning" ? "ln diag-warn" : "ln";
      if (mappedLines && mappedLines.has(i)) cls += " src-mapped";
      if (activeTrackedKey === srcLineKey(activeFileName, i)) cls += " active-track";
      if (fileBps && fileBps.has(i)) {
        cls += " has-bp";
        const res = dbgActive ? host.debugSession.debugState.resolvedBps.get(bpKey(activeFileName, i)) : null;
        if (res && !res.verified) cls += " bp-unverified";
      }
      if (i === curDbgLine) cls += " dbg-current";
      else if (i === callerDbgLine) cls += " dbg-caller";
      html += `<div class="${cls}" data-line="${i}" title="${lnTitle}"><span class="ln-bp"></span>${i}</div>`;
    }
    els.lineNumbers.innerHTML = html;
    const activeLn = els.lineNumbers.querySelector(".ln.active-track");
    if (activeLn) activeTrackedElems.push(activeLn);
    host.syncEditorScroll();
  }

  function refreshGutter() {
    renderEditorLineBands();
    lastLineNumberKey = "";
    updateLineNumbers();
  }

  function resetTracking() {
    activeTrackedKey = null;
  }

  function refreshColors() {
    resetTracking();
    renderAsm();
    renderSsa();
    refreshGutter();
  }

  // Opens a new listing at the first function from the file in the editor: those
  // of a library can come before it. A position the reader chose is kept.
  function scrollToOwnCode(pre) {
    const body = pre.closest(".output-body");
    if (body.scrollTop !== 0 && body.scrollTop !== ownCodeTop) return;
    const name = host.projectContext.currentFile().name;
    const rows = [...pre.children];
    let at = rows.findIndex((el) => el.dataset.srcFile === name);
    while (at > 0 && !/^(?:[^\s.].*:|fn\b.*)\s*$/.test(rows[at].textContent)) at--;
    body.scrollTop = at > 0 ? rows[at].offsetTop - rows[0].offsetTop : 0;
    ownCodeTop = body.scrollTop;
  }

  function showAsm(rawMap) {
    asmLineMap = buildAsmLineMap(rawMap);
    resetTracking();
    renderAsm();
    refreshGutter();
    scrollToOwnCode(els.asmPre);
  }

  function showSsa(rawMap) {
    ssaLineMap = buildAsmLineMap(rawMap);
    resetTracking();
    renderSsa();
    refreshGutter();
    scrollToOwnCode(els.ssaPre);
  }

  function clearAsm(message) {
    asmLineMap = null;
    resetTracking();
    els.editorLineBands.innerHTML = "";
    els.asmPre.textContent = message;
  }

  function clearSsa(message) {
    ssaLineMap = null;
    ssaElemsByKey = new Map();
    els.ssaPre.textContent = message;
  }

  return {
    showAsm,
    showSsa,
    clearAsm,
    clearSsa,
    resetTracking,
    refreshGutter,
    refreshColors,
    srcLineKey,
    isLineTrackingVisible,
    setActiveTrackedKey,
    renderEditorLineBands,
    invalidateAsmLineMap,
    renderAsm,
    renderDiagnostics,
    countLines,
    updateLineNumbers,
  };
}
