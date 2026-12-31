import {
  bpKey,
  collectPendingExpands,
  renderBreakpointsHtml,
  renderStackHtml,
  renderVariablesHtml,
  snapshotVarValues,
  sortedBreakpointsList,
} from "./debugger_ui.js";
import { MAX_PROJECT_BYTES } from "./limits.js";
import { projectTotalBytes } from "./projects.js";
import { els } from "./app_elements.js";

export function createDebugSession(host) {
  // The interpreter and WebAssembly use the same session protocol.
  const breakpoints = new Map(); // filename -> Set<number>
  let nextDebugSessionId = 1;
  let loadingSession = 0;
  let debugStreamRaf = 0;
  // A stop posted to a running session is answered once the worker ends its
  // slice. A worker that does not answer within STOP_ACK_MS is replaced; the
  // request made in the meantime runs after the answer or on the replacement.
  const STOP_ACK_MS = 800;
  let stopAck = null; // { sessionId, timer, next: { mode, opts } | null }
  const debugState = {
    status: "idle", // "idle" | "starting" | "running" | "paused" | "exited" | "faulted"
    sessionId: 0,
    engine: "interp",
    startAction: null, // the action asked for, or null to follow the breakpoints
    stepSeq: 0,
    pauseRequested: false,
    reason: "",
    location: null, // { file, line }
    frames: [],
    selectedFrameIdx: 0,
    variables: null,
    prevValues: new Map(),
    resolvedBps: new Map(), // "file:line" -> ResolvedBreakpoint
    openPaths: new Set(),
    expandedNodes: new Map(),
    loadingPaths: new Set(),
    scopeOpen: { params: true, locals: true, globals: true },
    stdout: "",
    stderr: "",
    error: "",
    exitCode: null,
    steps: 0,
    stale: false,
  };

  function isDebugActive() {
    return (
      debugState.status === "starting" ||
      debugState.status === "running" ||
      debugState.status === "paused" ||
      debugState.status === "faulted"
    );
  }

  function isDebugRunning() {
    return debugState.status === "running" || debugState.status === "starting";
  }

  function collectBreakpointsList() {
    return sortedBreakpointsList(breakpoints);
  }

  function scrollEditorToLine(lineNo) {
    const lines = host.sourceView.countLines(els.codeEditor.value);
    const clamped = Math.max(1, Math.min(lineNo, lines));
    const { line } = host.editorMetrics();
    const lineTop = (clamped - 1) * line;
    const viewTop = els.codeEditor.scrollTop;
    const viewH = els.codeEditor.clientHeight || 300;
    if (lineTop < viewTop + line || lineTop > viewTop + viewH - 3 * line) {
      els.codeEditor.scrollTop = Math.max(0, lineTop - Math.floor(viewH / 3));
      host.syncEditorScroll();
    }
  }

  function navigateToDebugLocation(loc) {
    if (!loc || !loc.file || !loc.line) return;
    const proj = host.projectContext.currentProject();
    if (proj.files.some((f) => f.name === loc.file)) {
      if (proj.activeFile !== loc.file) {
        host.switchToFile(loc.file, false);
      }
      scrollEditorToLine(loc.line);
    }
  }

  function flushDebugStreamDom() {
    debugStreamRaf = 0;
    els.dbgStdoutPre.textContent = debugState.stdout;
    els.dbgStderrPre.textContent = debugState.stderr;
    els.dbgStderrSection.classList.toggle("hidden", !debugState.stderr);
    els.dbgOutEmpty.classList.toggle("hidden", Boolean(debugState.stdout || debugState.stderr));
  }

  function scheduleDebugStreamDom() {
    if (debugStreamRaf) return;
    debugStreamRaf = requestAnimationFrame(flushDebugStreamDom);
  }

  function selectedDebugFrame() {
    return debugState.frames.find((f) => f.index === debugState.selectedFrameIdx) || null;
  }

  function updateRunButtonLabel() {
    const labelMap = {
      run: ["\u25b6", "Run"],
      debug: ["\u25b6", "Debug"],
      asm: ["\u25b6", "Compile Asm"],
      ssa: ["\u25b6", "Dump SSA"],
      pp: ["\u25b6", "Preprocess"],
      build: ["\u21e9", "Build & Download"],
    };
    let [icon, label] = labelMap[host.activeMode] || labelMap.run;
    if (host.activeMode === "debug") {
      if (debugState.status === "paused") {
        icon = "\u25b6";
        label = "Continue";
      } else if (debugState.status === "faulted") {
        icon = "\u21bb";
        label = "Restart";
      }
    }
    els.runBtnIcon.textContent = icon;
    els.runBtnLabel.textContent = label;
  }

  let lastDebugActive = false;
  let lastReadonlyNoticeAt = 0;
  function notifyReadonlyEditor() {
    const now = Date.now();
    if (now - lastReadonlyNoticeAt < 2500) return;
    lastReadonlyNoticeAt = now;
    host.flashNotice("Editor is read-only while debugging -- click Stop & Edit to modify code");
  }

  function confirmEndDebugSession(message, okLabel = "End Session") {
    if (!isDebugActive()) return Promise.resolve(true);
    if (els.dbgConfirmDialog.open) return Promise.resolve(false);
    return new Promise((resolve) => {
      let settled = false;
      const finish = (confirmed) => {
        if (settled) return;
        settled = true;
        els.dbgConfirmOk.removeEventListener("click", onOk);
        els.dbgConfirmCancel.removeEventListener("click", onCancel);
        els.dbgConfirmDialog.removeEventListener("close", onClose);
        resolve(confirmed);
      };
      const onOk = () => {
        finish(true);
        if (els.dbgConfirmDialog.open) els.dbgConfirmDialog.close();
      };
      // A hidden tab can defer the close event until after the dialog reopens.
      const onCancel = () => finish(false);
      const onClose = () => {
        if (!els.dbgConfirmDialog.open) finish(false);
      };
      els.dbgConfirmMsg.textContent = message;
      els.dbgConfirmOk.textContent = okLabel;
      els.dbgConfirmOk.addEventListener("click", onOk);
      els.dbgConfirmCancel.addEventListener("click", onCancel);
      els.dbgConfirmDialog.addEventListener("close", onClose);
      els.dbgConfirmDialog.showModal();
      els.dbgConfirmCancel.focus();
    });
  }

  function syncDebugEditorLock() {
    const active = isDebugActive();
    els.codeEditor.readOnly = active;
    els.codeEditor.setAttribute("aria-readonly", String(active));
    els.editorWrap.classList.toggle("is-readonly", active);
    els.editorReadonlyBar.classList.toggle("hidden", !active);
    els.debugBtn.classList.toggle("is-active-session", active);
    els.debugBtn.title = active
      ? "Return to active debug session"
      : "Start interactive debugger (F5)";
    if (active !== lastDebugActive) {
      lastDebugActive = active;
      if (active) {
        host.closeNewFileForm();
        host.closeProjectNameForm();
      }
      host.renderFileTabs();
    }
  }

  // A control that is disabled or hidden under the keyboard focus loses it
  // (HTML, focus fixup rule). The focus moves to the control that takes its
  // place, else to the toolbar, and returns to the control once it is usable.
  let toolbarFocusReturn = null;

  function debugControlStandIn(btn) {
    if (btn === els.dbgContinueBtn) return els.dbgPauseBtn;
    if (btn === els.dbgPauseBtn || btn === els.dbgStopBtn) return els.dbgContinueBtn;
    return null;
  }

  function keepToolbarFocus(had) {
    const usable = (b) => Boolean(b) && !b.disabled && !b.classList.contains("hidden");
    let want = null;
    if (had !== els.dbgToolbar && els.dbgToolbar.contains(had) && !usable(had)) want = had;
    else if (had === els.dbgToolbar) want = toolbarFocusReturn;
    if (!want) {
      toolbarFocusReturn = null;
      return;
    }
    const standIn = debugControlStandIn(want);
    const target = usable(want) ? want : usable(standIn) ? standIn : null;
    toolbarFocusReturn = target ? null : want;
    (target || els.dbgToolbar).focus({ preventScroll: true });
  }

  function updateDebugControls() {
    const hadFocus = document.activeElement;
    const st = debugState.status;
    const ready = host.wasmReady && host.inflightId === 0;
    const paused = st === "paused";
    const running = isDebugRunning();
    const active = isDebugActive();

    els.dbgContinueBtn.disabled = !ready || running || st === "faulted";
    els.dbgContinueBtn.classList.toggle("hidden", running);
    els.dbgPauseBtn.classList.toggle("hidden", !running);
    els.dbgPauseBtn.disabled = st !== "running" || debugState.pauseRequested;
    els.dbgContinueLabel.textContent = paused ? "Continue" : "Start";
    els.dbgContinueIcon.textContent = "\u25b6";

    els.dbgStepOverBtn.disabled = !ready || running || st === "faulted";
    els.dbgStepIntoBtn.disabled = !ready || running || st === "faulted";
    els.dbgStepOutBtn.disabled = !ready || !paused;
    els.dbgRestartBtn.disabled = !ready || !active;
    els.dbgStopBtn.disabled = !active;
    if (host.activeMode === "debug") {
      updateRunButtonLabel();
      els.runBtn.disabled = !host.wasmReady || host.inflightId !== 0 || running;
    }
    keepToolbarFocus(hadFocus);
    syncDebugEditorLock();
  }

  // A rebuilt panel keeps the keyboard focus on the control with the same
  // `data-focus-key`, or else on the control now at its position, or on the
  // panel, so focus does not return to the document (WCAG 2.4.3).
  const panelHtml = new WeakMap();

  function setPanelHtml(container, html) {
    if (panelHtml.get(container) === html) return;
    panelHtml.set(container, html);
    const focused = document.activeElement;
    const key = container.contains(focused) ? focused.dataset.focusKey : undefined;
    const at = key === undefined ? -1 : [...container.querySelectorAll("[data-focus-key]")].indexOf(focused);
    container.innerHTML = html;
    if (key === undefined) return;
    const after = [...container.querySelectorAll("[data-focus-key]")];
    const target = after.find((el) => el.dataset.focusKey === key) || after[Math.min(at, after.length - 1)];
    (target || container).focus({ preventScroll: true });
  }

  // One polite status message per stop, fault, exit, or breakpoint change. A
  // message equal to the last one differs by a trailing no-break space, so it
  // is a change to the live region and is read again.
  let announceAlt = false;

  function announce(text) {
    announceAlt = !announceAlt;
    els.dbgAnnounce.textContent = announceAlt ? text : `${text}\u00a0`;
  }

  function debugStopLocation() {
    const loc = debugState.location;
    return loc ? `${loc.file}:${loc.line}` : "";
  }

  function renderDebugUI() {
    updateDebugControls();

    const st = debugState.status;
    let locText = "Click a line number to set a breakpoint";
    if (st === "starting") {
      locText = "compiling\u2026";
    } else if (st === "running") {
      locText = debugState.steps > 0 ? `running (${debugState.steps.toLocaleString()} steps)\u2026` : "running\u2026";
    } else if (st === "paused") {
      const fn = debugState.frames[0]?.function ? `${debugState.frames[0].function}()` : "";
      const reason = debugState.reason ? ` \u00b7 ${debugState.reason}` : "";
      locText = [fn, debugStopLocation()].filter(Boolean).join(" at ") + reason;
    } else if (st === "faulted") {
      const loc = debugStopLocation();
      locText = loc ? `fault at ${loc}` : "runtime fault";
    } else if (st === "exited") {
      locText = `exited with code ${debugState.exitCode ?? 0}`;
    }
    els.dbgLocText.textContent = locText;

    if ((isDebugActive() ? debugState.engine : host.debugEngine) === "wasm") {
      els.dbgNote.textContent =
        "Debugging unoptimized wasm32-wasi. Only memory-backed scalars are visible. Pause takes effect at a graphics wait. For memory checks and full variables, choose the interpreter in Settings.";
      els.dbgNote.classList.remove("hidden");
    } else if (els.optSelect.value === "O") {
      els.dbgNote.textContent =
        "Note: Debug runs badc's unoptimized SSA interpreter so source lines and variables stay exact. -O applies to Assembly, SSA IR, and Download Binary.";
      els.dbgNote.classList.remove("hidden");
    } else {
      els.dbgNote.classList.add("hidden");
    }

    els.dbgStaleBanner.classList.toggle("hidden", !(debugState.stale && isDebugActive()));
    if (debugState.error) {
      els.dbgError.textContent = debugState.error;
      els.dbgError.classList.remove("hidden");
    } else {
      els.dbgError.classList.add("hidden");
    }

    // Variables card
    const selFrame = selectedDebugFrame();
    if (selFrame && (st === "paused" || st === "faulted")) {
      const floc = selFrame.file && selFrame.line > 0 ? ` (${selFrame.file}:${selFrame.line})` : "";
      els.dbgVarsFrame.textContent = `#${selFrame.index} ${selFrame.function}()${floc}`;
    } else {
      els.dbgVarsFrame.textContent = "";
    }
    const frameId = selFrame ? selFrame.id : 0;
    setPanelHtml(
      els.dbgVarsBody,
      renderVariablesHtml(st === "paused" || st === "faulted" ? debugState.variables : null, {
        frameId,
        prevValues: debugState.prevValues,
        openPaths: debugState.openPaths,
        expandedNodes: debugState.expandedNodes,
        loadingPaths: debugState.loadingPaths,
        scopeOpen: debugState.scopeOpen,
      })
    );

    // Call Stack card
    const stackFrames = st === "paused" || st === "faulted" ? debugState.frames : [];
    els.dbgStackCount.textContent = stackFrames.length > 0 ? `${stackFrames.length}` : "";
    setPanelHtml(els.dbgStackList, renderStackHtml(stackFrames, debugState.selectedFrameIdx));

    // Breakpoints card
    const bpRendered = renderBreakpointsHtml(breakpoints, debugState.resolvedBps, isDebugActive());
    els.dbgBpCount.textContent = bpRendered.count > 0 ? `${bpRendered.count}` : "";
    els.dbgBpClearBtn.classList.toggle("hidden", bpRendered.count === 0);
    setPanelHtml(els.dbgBpList, bpRendered.html);

    // Output card
    els.dbgStepsMeta.textContent = debugState.steps > 0 ? `${debugState.steps.toLocaleString()} steps` : "";
    flushDebugStreamDom();

    host.sourceView.renderEditorLineBands();
    host.sourceView.updateLineNumbers();
  }

  function clearDebugSessionFields(status, sessionId) {
    if (loadingSession) {
      loadingSession = 0;
      host.dataFiles.cancel();
      els.runDownload.classList.add("hidden");
    }
    host.cancelDbgGfxLoop();
    if (els.dbgGfxCard) els.dbgGfxCard.classList.add("hidden");
    if (host.gfxState.dbgRenderer) host.gfxState.dbgRenderer.resetSession();
    debugState.status = status;
    debugState.sessionId = sessionId;
    debugState.startAction = null;
    debugState.stepSeq++;
    debugState.pauseRequested = false;
    debugState.reason = "";
    debugState.location = null;
    debugState.frames = [];
    debugState.selectedFrameIdx = 0;
    debugState.variables = null;
    debugState.prevValues = new Map();
    debugState.resolvedBps = new Map();
    debugState.expandedNodes = new Map();
    debugState.loadingPaths = new Set();
    debugState.stdout = "";
    debugState.stderr = "";
    debugState.error = "";
    debugState.exitCode = null;
    debugState.steps = 0;
    debugState.stale = false;
  }

  function postDebugCmd(op, fields = {}) {
    host.worker.postMessage({ type: "debug_cmd", sessionId: debugState.sessionId, op, ...fields });
  }

  function awaitStopAck(sessionId) {
    const timer = setTimeout(() => {
      const next = stopAck.next;
      stopAck = null;
      host.spawnWorker({ queuedRequest: next, preserveQueuedWaiters: Boolean(next) });
    }, STOP_ACK_MS);
    stopAck = { sessionId, timer, next: null };
  }

  function cancelPendingCallbacks() {
    if (stopAck) {
      clearTimeout(stopAck.timer);
      stopAck = null;
    }
    if (debugStreamRaf) {
      cancelAnimationFrame(debugStreamRaf);
      debugStreamRaf = 0;
    }
  }

  function queueAfterStop(mode, opts) {
    if (!stopAck) return false;
    stopAck.next = { mode, opts };
    return true;
  }

  function cancelQueuedRun(mode) {
    if (stopAck && (mode === undefined || stopAck.next?.mode === mode)) stopAck.next = null;
  }

  function settleStopAck(sessionId) {
    if (!stopAck || stopAck.sessionId !== sessionId) return;
    clearTimeout(stopAck.timer);
    const next = stopAck.next;
    stopAck = null;
    if (next) host.execute(next.mode, next.opts);
  }

  function resetDebugState({ keepBreakpoints = true, notifyWorker = false, flushWaiters = true } = {}) {
    if (host.pendingAfterReady?.mode === "debug") host.pendingAfterReady = null;
    cancelQueuedRun("debug");
    if (notifyWorker && host.worker && host.wasmReady && debugState.sessionId !== 0) {
      postDebugCmd("stop");
      if (isDebugRunning() && !stopAck) awaitStopAck(debugState.sessionId);
    }
    if (!keepBreakpoints) {
      breakpoints.clear();
      debugState.openPaths.clear();
    }
    clearDebugSessionFields("idle", 0);
    if (flushWaiters) host.assistant.flushDebugWaiters("Debug session stopped.");
    renderDebugUI();
  }

  // Flags edited during a session apply from the next session on.
  function markDebugStale() {
    if (!isDebugActive() || debugState.stale) return;
    debugState.stale = true;
    renderDebugUI();
  }

  function reexpandOpenDebugVars() {
    if (debugState.status !== "paused" && debugState.status !== "faulted") return;
    const pending = collectPendingExpands(
      debugState.variables,
      debugState.openPaths,
      debugState.expandedNodes,
      debugState.loadingPaths
    );
    if (pending.length === 0) return;
    for (const item of pending) {
      requestExpandDebugVar(item.path, item.expand, false);
    }
    renderDebugUI();
  }

  // While the program compiles, `begin` is yet to carry the breakpoints.
  function syncLiveBreakpoints(meta = null) {
    if (!host.worker || !host.wasmReady || !isDebugActive() || debugState.status === "starting") return false;
    postDebugCmd("set_breakpoints", { breakpoints: collectBreakpointsList(), ...(meta ? { meta } : {}) });
    return true;
  }

  // The debugger's request format carries at most this many breakpoints.
  const MAX_BREAKPOINTS = 512;

  function toggleBreakpoint(file, line) {
    if (!file || !Number.isInteger(line) || line < 1) return;
    let set = breakpoints.get(file);
    if (!set) {
      set = new Set();
      breakpoints.set(file, set);
    }
    if (set.has(line)) {
      set.delete(line);
      if (set.size === 0) breakpoints.delete(file);
      debugState.resolvedBps.delete(bpKey(file, line));
      announce(`Breakpoint removed from ${file}:${line}`);
    } else {
      let total = 0;
      for (const lines of breakpoints.values()) total += lines.size;
      if (total >= MAX_BREAKPOINTS) {
        if (set.size === 0) breakpoints.delete(file);
        host.flashNotice(`At most ${MAX_BREAKPOINTS} breakpoints`, true);
        announce(`At most ${MAX_BREAKPOINTS} breakpoints`);
        return;
      }
      set.add(line);
      announce(`Breakpoint set at ${file}:${line}`);
    }
    renderDebugUI();
    syncLiveBreakpoints();
    host.assistant.schedulePush();
  }

  function editorCaretLine() {
    return host.sourceView.countLines(els.codeEditor.value.slice(0, els.codeEditor.selectionStart || 0));
  }

  function toggleBreakpointAtCaret() {
    toggleBreakpoint(host.projectContext.currentFile().name, editorCaretLine());
  }

  // The toggle button is pressed when the caret's line has a breakpoint.
  function syncBreakpointToggle() {
    const lines = breakpoints.get(host.projectContext.currentFile().name);
    els.bpToggleBtn.setAttribute("aria-pressed", String(Boolean(lines && lines.has(editorCaretLine()))));
  }

  function clearAllBreakpoints() {
    const hadFocus = document.activeElement === els.dbgBpClearBtn;
    breakpoints.clear();
    debugState.resolvedBps.clear();
    announce("All breakpoints removed");
    renderDebugUI();
    if (hadFocus) els.dbgBpList.focus({ preventScroll: true });
    syncLiveBreakpoints();
    host.assistant.schedulePush();
  }

  async function debugWithData(request, entries) {
    const { sessionId } = request;
    loadingSession = sessionId;
    host.setStatus("muted", "loading data…");
    try {
      const dataFiles = await host.dataFiles.load(entries);
      if (debugState.sessionId !== sessionId) return;
      host.setStatus("muted", "debugging…");
      host.worker.postMessage({ ...request, dataFiles });
    } catch (err) {
      handleDebugEvent({ sessionId, data: { ok: false, error: err.message } });
    } finally {
      if (loadingSession === sessionId) {
        loadingSession = 0;
        els.runDownload.classList.add("hidden");
      }
    }
  }

  function startDebugSession({ startAction = null } = {}) {
    const engine = host.debugEngine;
    const data = host.projectContext.currentProject().data;
    if (engine === "wasm" ? !host.canRunWasm : data) {
      // The page is left on Run, which the main button then does.
      host.hideSharedRunGate();
      host.selectMode("run", false);
      if (engine === "wasm") {
        debugState.error = data
          ? "Debugging this project requires a browser with WebAssembly.Suspending."
          : "This browser lacks WebAssembly.Suspending. Choose the interpreter under Debug programs in Settings.";
      } else {
        debugState.error = "This project needs downloaded files. In Settings, choose As WebAssembly under Debug programs.";
      }
      host.showAbortMessage("warn", "cannot debug", debugState.error);
      return false;
    }
    // Entering the mode shows the gate for shared code; starting the session
    // is the consent it asks for.
    if (host.activeMode !== "debug") {
      host.selectMode("debug", false, true);
    }
    host.hideSharedRunGate();
    const proj = host.projectContext.currentProject();
    host.projectContext.currentFile().content = els.codeEditor.value;

    if (!host.projectContext.isCompilableLang()) {
      debugState.error = "Current project has no compilable source files for the debugger.";
      host.setStatus("warn", "cannot debug");
      renderDebugUI();
      return false;
    }
    const totalBytes = projectTotalBytes(proj.files);
    if (totalBytes > MAX_PROJECT_BYTES) {
      debugState.error = `Project source is ${totalBytes} B (limit: ${MAX_PROJECT_BYTES} B)`;
      host.setStatus("err", "too large");
      host.flashNotice(debugState.error, true);
      renderDebugUI();
      return false;
    }
    debugState.error = "";
    host.stopSuspendedGfxRun();
    if (host.inflightId !== 0) {
      host.spawnWorker({ queuedRequest: { mode: "debug", opts: { startAction } } });
      return true;
    }
    if (!host.wasmReady) {
      host.pendingAfterReady = { mode: "debug", opts: { startAction } };
      return true;
    }
    if (queueAfterStop("debug", { startAction })) return true;

    const sid = nextDebugSessionId++;
    clearDebugSessionFields("starting", sid);
    debugState.engine = engine;
    debugState.startAction = startAction;

    host.setStatus("muted", "debugging\u2026");
    els.timingText.textContent = "";
    renderDebugUI();

    const request = {
      type: "debug_start",
      engine,
      sessionId: sid,
      target: els.targetSelect.value,
      flags: host.projectContext.effectiveFlags(),
      files: proj.files.map((f) => ({ name: f.name, content: f.content })),
      activeFile: proj.activeFile,
    };
    if (proj.data) debugWithData(request, proj.data);
    else host.worker.postMessage(request);
    return true;
  }

  // The program runs from here, with the breakpoints as they are now, so those
  // edited while it compiled apply from its first instruction.
  function beginDebugSession() {
    if (debugState.status !== "starting") return;
    const bps = collectBreakpointsList();
    debugState.status = "running";
    postDebugCmd("begin", {
      startAction: debugState.startAction || (bps.length > 0 ? "continue" : "pause"),
      breakpoints: bps,
    });
    host.setStatus("muted", "running\u2026");
    renderDebugUI();
  }

  function sendDebugStep(op) {
    if (!host.wasmReady || host.inflightId !== 0) return;
    if (debugState.status === "idle" || debugState.status === "exited") {
      const startAction = op === "step_over" || op === "step_into" ? "pause" : null;
      startDebugSession({ startAction });
      return;
    }
    if (debugState.status !== "paused") return;
    const selFrame = selectedDebugFrame();
    debugState.prevValues = snapshotVarValues(
      selFrame ? selFrame.id : 0,
      debugState.variables,
      debugState.expandedNodes
    );
    debugState.stepSeq++;
    debugState.pauseRequested = false;
    debugState.expandedNodes.clear();
    debugState.loadingPaths.clear();
    debugState.status = "running";
    host.setStatus("muted", "running\u2026");
    renderDebugUI();
    postDebugCmd(op);
  }

  function pauseDebugSession() {
    if (!host.worker || !host.wasmReady || debugState.status !== "running" || debugState.pauseRequested) return;
    debugState.pauseRequested = true;
    updateDebugControls();
    if (host.gfxState.dbgRafId) {
      host.cancelDbgGfxLoop();
      const caps = host.gfxState.dbgRenderer ? host.gfxState.dbgRenderer.caps : 0;
      postDebugCmd("resume_frame", {
        pauseAfter: true,
        input: { caps, dt: 1 / 60, time: performance.now() * 0.001 },
      });
      return;
    }
    postDebugCmd("pause");
  }

  function stopDebugSession() {
    resetDebugState({ keepBreakpoints: true, notifyWorker: true });
    if (host.activeMode === "debug") {
      host.setStatus("muted", "stopped");
    }
  }

  function selectDebugFrame(frameIdx, waiterId = null) {
    if (!host.worker || !host.wasmReady || (debugState.status !== "paused" && debugState.status !== "faulted")) return false;
    const frame = debugState.frames.find((f) => f.index === frameIdx);
    if (!frame) return false;
    debugState.selectedFrameIdx = frameIdx;
    debugState.stepSeq++;
    const seq = debugState.stepSeq;
    debugState.expandedNodes.clear();
    debugState.loadingPaths.clear();
    if (frame.file && frame.line > 0) {
      navigateToDebugLocation({ file: frame.file, line: frame.line });
    }
    renderDebugUI();
    postDebugCmd("frame_vars", { frameIndex: frameIdx, meta: { seq, ...(waiterId ? { waiterId } : {}) } });
    return true;
  }

  function requestExpandDebugVar(path, expandRef, shouldRender = true) {
    if (!host.worker || !host.wasmReady || (debugState.status !== "paused" && debugState.status !== "faulted")) {
      return;
    }
    debugState.loadingPaths.add(path);
    if (shouldRender) renderDebugUI();
    postDebugCmd("expand", { expand: expandRef, meta: { path, seq: debugState.stepSeq } });
  }

  function applyResolvedBreakpoints(list) {
    debugState.resolvedBps.clear();
    for (const bp of list) {
      debugState.resolvedBps.set(bpKey(bp.file, bp.requested_line), bp);
    }
  }

  function handleDebugEvent(msg) {
    const d = msg.data || {};
    if (d.status === "stopped" || d.status === "exited" || !d.ok) settleStopAck(msg.sessionId);
    if (msg.sessionId !== debugState.sessionId) return;
    if (Array.isArray(d.diagnostics)) {
      host.lastDiagnostics = d.diagnostics;
      host.sourceView.renderDiagnostics(host.lastDiagnostics);
    }
    if (Array.isArray(d.breakpoints)) applyResolvedBreakpoints(d.breakpoints);
    if (typeof d.compile_ms === "number" && d.compile_ms > 0) {
      els.timingText.textContent = `compile ${d.compile_ms.toFixed(1)} ms`;
    }
    if (typeof d.steps === "number") {
      debugState.steps = d.steps;
    }

    if (!d.ok) {
      debugState.status = "idle";
      debugState.sessionId = 0;
      debugState.pauseRequested = false;
      debugState.error = d.error || "Debug session failed";
      host.setStatus("err", "error");
      announce(`Debug session failed: ${debugState.error}`);
      renderDebugUI();
      host.assistant.notifyDebugEventWaiters();
      return;
    }

    if (d.status === "ready") {
      beginDebugSession();
      return;
    }

    if (d.status === "yielded") {
      debugState.status = "running";
      host.setStatus("muted", "running\u2026");
      renderDebugUI();
      return;
    }

    if (d.status === "host_suspended") {
      debugState.status = "running";
      host.setStatus("muted", "running\u2026");
      renderDebugUI();
      host.cancelDbgGfxLoop();
      const sid = debugState.sessionId;
      const pauseAfter = debugState.pauseRequested;
      const caps = host.gfxState.dbgRenderer ? host.gfxState.dbgRenderer.caps : 0;
      const resume = () => {
        host.gfxState.dbgRafId = 0;
        if (debugState.sessionId !== sid || debugState.status !== "running" || !host.worker) return;
        postDebugCmd("resume_frame", {
          pauseAfter: pauseAfter || debugState.pauseRequested,
          input: { caps, dt: 1 / 60, time: performance.now() * 0.001 },
        });
      };
      if (pauseAfter) {
        resume();
      } else {
        host.gfxState.dbgRafId = requestAnimationFrame(resume);
      }
      return;
    }

    if (d.status === "paused" || d.status === "faulted") {
      const faulted = d.status === "faulted";
      debugState.status = d.status;
      debugState.pauseRequested = false;
      debugState.stepSeq++;
      debugState.reason = faulted ? "fault" : d.reason || "step";
      debugState.location = d.location || null;
      debugState.frames = Array.isArray(d.frames) ? d.frames : [];
      debugState.selectedFrameIdx = 0;
      debugState.variables = d.variables || null;
      debugState.error = faulted ? d.error || "Runtime fault" : "";
      host.setStatus(faulted ? "err" : "warn", faulted ? "fault" : `paused (${debugState.reason})`);
      const loc = debugStopLocation();
      const fn = debugState.frames[0]?.function;
      announce(
        faulted
          ? `Fault${loc ? ` at ${loc}` : ""}: ${debugState.error}`
          : `Paused, ${debugState.reason}${fn ? `, in ${fn}()` : ""}${loc ? ` at ${loc}` : ""}`
      );
      navigateToDebugLocation(debugState.location);
      renderDebugUI();
      reexpandOpenDebugVars();
      host.assistant.notifyDebugEventWaiters();
      return;
    }

    if (d.status === "exited") {
      debugState.status = "exited";
      debugState.pauseRequested = false;
      debugState.stepSeq++;
      debugState.reason = "";
      debugState.location = null;
      debugState.frames = [];
      debugState.selectedFrameIdx = 0;
      debugState.variables = null;
      debugState.exitCode = d.exit_code ?? 0;
      debugState.error = "";
      debugState.sessionId = 0;
      host.setStatus(debugState.exitCode === 0 ? "ok" : "warn", `exit ${debugState.exitCode}`);
      announce(`Exited with code ${debugState.exitCode}`);
      renderDebugUI();
      host.assistant.notifyDebugEventWaiters();
    }
  }

  function handleDebugReply(msg) {
    if (msg.sessionId !== debugState.sessionId) return;
    if (msg.meta && typeof msg.meta.seq === "number" && msg.meta.seq !== debugState.stepSeq) {
      return;
    }
    const d = msg.data || {};
    if (msg.op === "expand" && msg.meta?.path === "__ai_expand__") {
      host.assistant.notifyDebugReplyWaiters({ op: "expand", data: d, meta: msg.meta });
      return;
    }
    if (msg.op === "expand" && msg.meta?.path) {
      debugState.loadingPaths.delete(msg.meta.path);
      if (!d.ok) {
        renderDebugUI();
        host.assistant.notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
        return;
      }
      debugState.expandedNodes.set(msg.meta.path, Array.isArray(d.children) ? d.children : []);
      renderDebugUI();
      reexpandOpenDebugVars();
      host.assistant.notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
      return;
    }
    if (!d.ok) {
      if (msg.op === "set_breakpoints") host.flashNotice(`Breakpoints not applied: ${d.error || "error"}`, true);
      host.assistant.notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
      return;
    }
    if (msg.op === "set_breakpoints" && Array.isArray(d.breakpoints)) {
      applyResolvedBreakpoints(d.breakpoints);
      renderDebugUI();
    } else if (msg.op === "frame_vars") {
      if (d.frame_index === debugState.selectedFrameIdx) {
        debugState.variables = d.variables || null;
        debugState.prevValues = new Map();
        renderDebugUI();
        reexpandOpenDebugVars();
      }
    }
    host.assistant.notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
  }

  return {
    breakpoints,
    queueAfterStop,
    cancelQueuedRun,
    cancelPendingCallbacks,
    debugState,
    isDebugActive,
    isDebugRunning,
    collectBreakpointsList,
    scheduleDebugStreamDom,
    selectedDebugFrame,
    updateRunButtonLabel,
    notifyReadonlyEditor,
    confirmEndDebugSession,
    updateDebugControls,
    renderDebugUI,
    postDebugCmd,
    resetDebugState,
    markDebugStale,
    syncLiveBreakpoints,
    MAX_BREAKPOINTS,
    toggleBreakpoint,
    toggleBreakpointAtCaret,
    syncBreakpointToggle,
    clearAllBreakpoints,
    startDebugSession,
    sendDebugStep,
    pauseDebugSession,
    stopDebugSession,
    selectDebugFrame,
    requestExpandDebugVar,
    handleDebugEvent,
    handleDebugReply,
  };
}
