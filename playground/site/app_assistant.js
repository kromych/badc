import { bpKey } from "./debugger_ui.js";
import { MAX_PROJECT_BYTES } from "./limits.js";
import {
  MAX_PROJECTS,
  langForFilename,
  makeDefaultProject,
  normalizeProjectMode,
  projectTotalBytes,
  sanitizeFilename,
  saveProjectStore,
  utf8ByteLength,
} from "./projects.js";
import { VALID_MODES } from "./share.js";
import { createAiPanel } from "./ai_ui.js";
import {
  applyTextEdits,
  evaluateDebugCondition,
  formatNumberedLines,
  formatSourceContext,
  resolveBreakpointSpecs,
} from "./text_edit.js";
import {
  BINARY_KINDS,
  TARGET_META,
  exampleLanguages,
  isKindCompatible,
  resolveExampleMatch,
  searchExamples,
} from "./starters.js";
import { els } from "./app_elements.js";

export function createAssistant(host) {
  let lastRunSummary = null;
  let runWaiters = [];
  let debugEventWaiters = [];
  let debugReplyWaiters = [];
  let aiPanel = null;
  let mcpBridge = null;
  function notifyRunWaiters(summary) {
    lastRunSummary = summary;
    if (!runWaiters.length) return;
    const pending = runWaiters;
    runWaiters = [];
    for (const resolve of pending) {
      resolve(summary);
    }
  }

  function runAndWaitForAi(requestedMode) {
    const mode =
      requestedMode && VALID_MODES.has(requestedMode) && requestedMode !== "debug"
        ? requestedMode
        : host.activeMode === "debug"
          ? "run"
          : host.activeMode;

    const proj = host.projectContext.currentProject();
    host.projectContext.currentFile().content = els.codeEditor.value;

    if (host.debugSession.isDebugActive() && mode === "run") {
      return Promise.resolve({
        ok: false,
        mode,
        error: "Active debug session is running. Stop debugging before running.",
        diagnostics: [],
      });
    }
    if (!host.projectContext.isCompilableLang()) {
      return Promise.resolve({
        ok: false,
        mode,
        error: "Project has no compilable source files.",
        diagnostics: [],
      });
    }
    if (projectTotalBytes(proj.files) > MAX_PROJECT_BYTES) {
      return Promise.resolve({
        ok: false,
        mode,
        error: `Project exceeds ${MAX_PROJECT_BYTES} B (${MAX_PROJECT_BYTES / 1024} KiB) source limit.`,
        diagnostics: [],
      });
    }

    host.selectMode(mode, false, false);
    return new Promise((resolve) => {
      let settled = false;
      const finish = (summary) => {
        if (settled) return;
        settled = true;
        clearTimeout(guard);
        resolve(summary);
      };
      // A download takes its own time; its failure and the time limit after it
      // both answer.
      const guard = mode === "run" && proj.data ? null : setTimeout(() => {
        const idx = runWaiters.indexOf(finish);
        if (idx >= 0) runWaiters.splice(idx, 1);
        finish({ ok: false, mode, error: "Timed out waiting for compiler worker.", diagnostics: [] });
      }, (host.settings.runTimeoutSec + 6) * 1000);
      host.execute(mode, { download: false });
      runWaiters.push(finish);
    });
  }

  let nextReplyWaiterId = 1;

  function flushDebugWaiters(reason) {
    if (debugEventWaiters.length) {
      const list = debugEventWaiters;
      debugEventWaiters = [];
      const snap = { ...buildDebugSnapshotForAi(), ok: false, error: reason };
      for (const fn of list) {
        try {
          fn(snap);
        } catch {
          // Ignore waiter errors.
        }
      }
    }
    if (debugReplyWaiters.length) {
      const list = debugReplyWaiters;
      debugReplyWaiters = [];
      for (const w of list) {
        try {
          w.resolve({ op: w.op, data: { ok: false, error: reason } });
        } catch {
          // Ignore waiter errors.
        }
      }
    }
  }

  function abortAllWaiters(reason, { preserveRunWaiters = false, preserveDebugWaiters = false } = {}) {
    if (!preserveRunWaiters && runWaiters.length) {
      const list = runWaiters;
      runWaiters = [];
      for (const fn of list) {
        try {
          fn({ ok: false, mode: host.activeMode, error: reason, diagnostics: [] });
        } catch {
          // Ignore waiter errors.
        }
      }
    }
    if (!preserveDebugWaiters) flushDebugWaiters(reason);
  }

  function notifyDebugEventWaiters() {
    if (!debugEventWaiters.length) return;
    const list = debugEventWaiters;
    debugEventWaiters = [];
    const snap = buildDebugSnapshotForAi();
    for (const fn of list) {
      try {
        fn(snap);
      } catch {
        // Ignore waiter errors.
      }
    }
  }

  function notifyDebugReplyWaiters(reply) {
    if (!debugReplyWaiters.length) return;
    const rest = [];
    for (const w of debugReplyWaiters) {
      const matched = w.waiterId ? reply.meta?.waiterId === w.waiterId : w.op === reply.op;
      if (matched) {
        try {
          w.resolve(reply);
        } catch {
          // Ignore waiter errors.
        }
      } else {
        rest.push(w);
      }
    }
    debugReplyWaiters = rest;
  }

  function buildDebugSnapshotForAi() {
    const bps = host.debugSession.collectBreakpointsList().map((bp) => {
      const res = host.debugSession.debugState.resolvedBps.get(bpKey(bp.file, bp.line));
      return res
        ? { file: bp.file, requested_line: bp.line, resolved_line: res.resolved_line, verified: Boolean(res.verified) }
        : { file: bp.file, requested_line: bp.line, verified: false };
    });
    return {
      ok: !(host.debugSession.debugState.status === "idle" && host.debugSession.debugState.error),
      status: host.debugSession.debugState.status,
      reason: host.debugSession.debugState.reason || null,
      location: host.debugSession.debugState.location || null,
      source_context: formatSourceContext(host.projectContext.currentProject().files, host.debugSession.debugState.location, 2) || null,
      steps: host.debugSession.debugState.steps,
      exit_code: host.debugSession.debugState.exitCode,
      error: host.debugSession.debugState.error || null,
      breakpoints: bps,
      frames: host.debugSession.debugState.frames.slice(0, 32),
      selected_frame: host.debugSession.debugState.selectedFrameIdx,
      variables: host.debugSession.debugState.variables || null,
      stdout: host.debugSession.debugState.stdout.slice(0, 8192),
      stderr: host.debugSession.debugState.stderr.slice(0, 4096),
      diagnostics: host.lastDiagnostics.slice(0, 20),
    };
  }

  function waitForDebugEvent(timeoutMs = Math.max(5000, host.settings.runTimeoutSec * 1000)) {
    const clampedMs = Math.max(250, timeoutMs);
    return new Promise((resolve) => {
      let settled = false;
      const done = (val) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        const idx = debugEventWaiters.indexOf(done);
        if (idx >= 0) debugEventWaiters.splice(idx, 1);
        resolve(val);
      };
      const timer = setTimeout(() => {
        const secs = (clampedMs / 1000).toFixed(clampedMs < 1000 ? 1 : 0);
        done({ ...buildDebugSnapshotForAi(), ok: false, error: `Debugger timed out after ${secs}s.` });
        if (host.debugSession.isDebugRunning()) host.debugSession.stopDebugSession();
      }, clampedMs);
      debugEventWaiters.push(done);
    });
  }

  function waitForDebugReply(op, waiterId = null, timeoutMs = 5000) {
    return new Promise((resolve) => {
      let settled = false;
      const entry = {
        op,
        waiterId,
        resolve: (reply) => {
          if (settled) return;
          settled = true;
          clearTimeout(timer);
          resolve(reply);
        },
      };
      const timer = setTimeout(() => {
        if (settled) return;
        settled = true;
        const idx = debugReplyWaiters.indexOf(entry);
        if (idx >= 0) debugReplyWaiters.splice(idx, 1);
        resolve({ op, data: { ok: false, error: `Debugger ${op} timed out.` } });
      }, timeoutMs);
      debugReplyWaiters.push(entry);
    });
  }

  function applyBreakpointsFromList(list, { replace = true } = {}) {
    if (replace) {
      host.debugSession.breakpoints.clear();
      host.debugSession.debugState.resolvedBps.clear();
    }
    let total = 0;
    for (const lines of host.debugSession.breakpoints.values()) total += lines.size;
    for (const bp of list) {
      if (total >= host.debugSession.MAX_BREAKPOINTS) break;
      const cleanFile = sanitizeFilename(bp?.file);
      if (!cleanFile || !Number.isInteger(bp.line) || bp.line < 1) continue;
      let set = host.debugSession.breakpoints.get(cleanFile);
      if (!set) {
        set = new Set();
        host.debugSession.breakpoints.set(cleanFile, set);
      }
      if (!set.has(bp.line)) {
        set.add(bp.line);
        total++;
      }
    }
    host.debugSession.renderDebugUI();
  }

  function initAiAssistant() {
    if (!els.aiPanel) return;

    const bridge = {
      snapshot() {
        host.syncCurrentProjectFromUI();
        const proj = host.projectContext.currentProject();
        return {
          files: proj.files.map((f) => ({ name: f.name, content: f.content })),
          activeFile: proj.activeFile,
          target: els.targetSelect.value,
          binaryKind: els.binarySelect.value,
          flags: els.flagsInput.value,
          mode: host.activeMode,
          lang: host.activeLang,
          data: proj.data,
          base: proj.base,
        };
      },

      restoreSnapshot(snap) {
        if (!snap || !Array.isArray(snap.files) || !snap.files.length) {
          return { ok: false, error: "Nothing to restore." };
        }
        if (host.debugSession.isDebugActive()) {
          return { ok: false, error: "Stop the active debug session before undoing AI edits." };
        }
        if (snap.base !== host.projectContext.currentProject().base) {
          return { ok: false, error: "Open the original project before undoing these edits." };
        }
        const proj = host.projectContext.currentProject();
        proj.files = snap.files.map((f) => ({ name: f.name, content: f.content }));
        proj.data = snap.data;
        proj.activeFile = snap.activeFile;
        proj.target = snap.target;
        proj.binaryKind = snap.binaryKind;
        proj.flags = snap.flags;
        proj.mode = snap.mode;
        proj.lang = snap.lang;
        host.loadProjectIntoUI(proj, { triggerRun: false, persist: true });
        host.flashNotice("Restored project state from before AI edits");
        return { ok: true };
      },

      getProjectContext() {
        host.syncCurrentProjectFromUI();
        const proj = host.projectContext.currentProject();
        const lines = [
          `Target: ${els.targetSelect.value}`,
          `Binary kind: ${els.binarySelect.value}`,
          `Mode: ${host.activeMode}`,
          `Flags: ${host.projectContext.effectiveFlags() || "(none)"}`,
          `Active file: ${proj.activeFile}`,
          `Files (${proj.files.length}, ${projectTotalBytes(proj.files)} / ${host.projectContext.maxProjectBytes(proj)} B):`,
        ];
        let budget = 24000;
        for (const f of proj.files) {
          const chunk = f.content.slice(0, budget);
          budget -= chunk.length;
          const truncated = chunk.length < f.content.length ? "\n/* ...truncated; call read_file for full text... */" : "";
          lines.push(`\n--- ${f.name} (${utf8ByteLength(f.content)} B) ---\n${chunk}${truncated}`);
          if (budget <= 0) break;
        }
        if (host.lastDiagnostics.length) {
          const diagLines = host.lastDiagnostics
            .slice(0, 20)
            .map((d) => `${d.file || proj.activeFile}:${d.line || 0}: ${d.severity}: ${d.text || d.rendered || d.message || ""}`);
          lines.push(`\nLatest diagnostics:\n${diagLines.join("\n")}`);
        }
        if (lastRunSummary && lastRunSummary.error) {
          lines.push(`\nLatest error: ${lastRunSummary.error}`);
        }
        const curBps = host.debugSession.collectBreakpointsList();
        if (curBps.length || host.debugSession.isDebugActive()) {
          const bpStr = curBps.map((b) => `${b.file}:${b.line}`).join(", ") || "(none)";
          lines.push(`\nDebugger: status=${host.debugSession.debugState.status}, breakpoints=[${bpStr}]`);
          if (host.debugSession.debugState.location) {
            lines.push(`Stopped at: ${host.debugSession.debugState.location.file}:${host.debugSession.debugState.location.line} (${host.debugSession.debugState.reason || host.debugSession.debugState.status})`);
          }
          if (host.debugSession.debugState.frames.length) {
            lines.push(
              `Call stack: ${host.debugSession.debugState.frames.slice(0, 8).map((fr) => `#${fr.index} ${fr.function}() at ${fr.file}:${fr.line}`).join(" -> ")}`
            );
          }
        }
        return lines.join("\n");
      },

      async executeTool(name, args = {}) {
        host.syncCurrentProjectFromUI();
        const proj = host.projectContext.currentProject();

        if (name === "search_examples") {
          const matches = searchExamples({
            query: args.query,
            group: args.group,
            language: args.language,
          });
          return { ok: true, count: matches.length, examples: matches };
        }

        if (name === "load_example") {
          const resolved = resolveExampleMatch({
            id: args.id,
            query: args.query,
            group: args.group,
            language: args.language,
          });
          if (!resolved.ok) {
            return {
              ok: false,
              ambiguous: Boolean(resolved.ambiguous),
              error: resolved.error,
              matches: resolved.matches || [],
            };
          }
          const ex = resolved.example;
          const langs = exampleLanguages(ex);
          const wantLang = args.language && langs.includes(args.language)
            ? args.language
            : langs.includes(host.activeLang)
              ? host.activeLang
              : langs.includes("c")
                ? "c"
                : langs[0];
          if (!(await host.loadExample(ex.id, false, wantLang))) {
            return { ok: false, error: `Could not load the source of "${ex.id}".` };
          }
          host.saveState();
          const curProj = host.projectContext.currentProject();
          return {
            ok: true,
            id: ex.id,
            name: ex.name,
            group_path: Array.isArray(ex.group) && ex.group.length ? ex.group.join("/") : "root",
            language: host.activeLang,
            available_languages: langs,
            target: els.targetSelect.value,
            binary_kind: els.binarySelect.value,
            flags: host.projectContext.effectiveFlags(),
            mode: host.activeMode,
            active_file: curProj.activeFile,
            files: curProj.files.map((f) => ({ name: f.name, bytes: utf8ByteLength(f.content) })),
          };
        }

        if (name === "list_files") {
          return {
            ok: true,
            target: els.targetSelect.value,
            binary_kind: els.binarySelect.value,
            mode: host.activeMode,
            flags: host.projectContext.effectiveFlags(),
            active_file: proj.activeFile,
            total_bytes: projectTotalBytes(proj.files),
            max_bytes: host.projectContext.maxProjectBytes(proj),
            files: proj.files.map((f) => ({
              name: f.name,
              bytes: utf8ByteLength(f.content),
              lines: f.content ? f.content.split("\n").length : 0,
            })),
            diagnostics: host.lastDiagnostics.slice(0, 30),
          };
        }

        if (name === "read_file") {
          const req = String(args.name || "").trim();
          const found =
            proj.files.find((f) => f.name === req) ||
            proj.files.find((f) => f.name.toLowerCase() === req.toLowerCase());
          if (!found) {
            return {
              ok: false,
              error: `File "${req}" not found. Existing files: ${proj.files.map((f) => f.name).join(", ")}`,
            };
          }
          const lines = found.content ? found.content.split("\n").length : 0;
          return {
            ok: true,
            name: found.name,
            bytes: utf8ByteLength(found.content),
            total_lines: lines,
            numbered_content: formatNumberedLines(found.content),
            content: found.content,
          };
        }

        if (name === "write_file") {
          if (host.debugSession.isDebugActive()) {
            return { ok: false, error: "Editor is read-only while debugging. Stop the debug session first." };
          }
          const clean = sanitizeFilename(args.name);
          if (!clean) {
            return { ok: false, error: "Invalid filename (use letters, digits, ., _, -, /)." };
          }
          const content = typeof args.content === "string" ? args.content : "";
          const existing = proj.files.find((f) => f.name.toLowerCase() === clean.toLowerCase());
          if (!existing && proj.files.length >= host.projectContext.maxProjectFiles(proj)) {
            return { ok: false, error: `Project already has the maximum ${host.projectContext.maxProjectFiles(proj)} files.` };
          }
          const newBytes = utf8ByteLength(content);
          const most = host.projectContext.maxFileBytes(proj, existing?.name ?? clean);
          if (newBytes > most) {
            return {
              ok: false,
              error: `${clean} (${newBytes} B) would exceed the ${most} B the project's limit leaves it.`,
            };
          }

          host.markUserChange();
          const curProj = host.projectContext.currentProject();
          const targetEntry = curProj.files.find((f) => f.name.toLowerCase() === clean.toLowerCase());
          if (targetEntry) {
            targetEntry.content = content;
            if (curProj.activeFile === targetEntry.name) {
              host.setEditorSource(content, true);
            } else {
              host.switchToFile(targetEntry.name, false);
              host.setEditorSource(content, true);
            }
          } else {
            curProj.files.push({ name: clean, content });
            curProj.activeFile = clean;
            host.setLang(langForFilename(clean, host.activeLang));
            els.codeEditor.scrollTop = 0;
            els.codeEditor.scrollLeft = 0;
            host.setEditorSource(content, true);
          }
          host.renderFileTabs();
          host.renderProjectSelect();
          host.saveState();
          return {
            ok: true,
            name: targetEntry ? targetEntry.name : clean,
            bytes: newBytes,
            total_bytes: projectTotalBytes(curProj.files),
          };
        }

        if (name === "edit_file") {
          if (host.debugSession.isDebugActive()) {
            return { ok: false, error: "Editor is read-only while debugging. Stop the debug session first." };
          }
          const req = String(args.name || "").trim();
          const found =
            proj.files.find((f) => f.name === req) ||
            proj.files.find((f) => f.name.toLowerCase() === req.toLowerCase());
          if (!found) {
            return {
              ok: false,
              error: `File "${req}" not found. Existing files: ${proj.files.map((f) => f.name).join(", ")}`,
            };
          }
          const patched = applyTextEdits(found.content, {
            old_text: args.old_text,
            new_text: args.new_text,
            edits: args.edits,
            replace_all: Boolean(args.replace_all),
            fileName: found.name,
          });
          if (!patched.ok) {
            return { ok: false, error: patched.error };
          }
          const nextText = patched.content;
          const editsApplied = patched.edits_applied;
          const newBytes = utf8ByteLength(nextText);
          const most = host.projectContext.maxFileBytes(proj, found.name);
          if (newBytes > most) {
            return {
              ok: false,
              error: `${found.name} (${newBytes} B) would exceed the ${most} B the project's limit leaves it.`,
            };
          }
          host.markUserChange();
          const curProj = host.projectContext.currentProject();
          const targetEntry = curProj.files.find((f) => f.name.toLowerCase() === found.name.toLowerCase());
          targetEntry.content = nextText;
          if (curProj.activeFile === targetEntry.name) {
            host.setEditorSource(nextText, true);
          } else {
            host.switchToFile(targetEntry.name, false);
            host.setEditorSource(nextText, true);
          }
          host.renderFileTabs();
          host.renderProjectSelect();
          host.saveState();
          return {
            ok: true,
            name: targetEntry.name,
            edits_applied: editsApplied,
            bytes: newBytes,
            total_bytes: projectTotalBytes(curProj.files),
          };
        }

        if (name === "rename_file") {
          if (host.debugSession.isDebugActive()) {
            return { ok: false, error: "Cannot rename files while debugging." };
          }
          const oldReq = String(args.old_name || "").trim();
          const found =
            proj.files.find((f) => f.name === oldReq) ||
            proj.files.find((f) => f.name.toLowerCase() === oldReq.toLowerCase());
          if (!found) return { ok: false, error: `File "${oldReq}" not found.` };
          const clean = sanitizeFilename(args.new_name);
          if (!clean) return { ok: false, error: "Invalid new_name." };
          if (proj.files.some((f) => f !== found && f.name.toLowerCase() === clean.toLowerCase())) {
            return { ok: false, error: `File "${clean}" already exists.` };
          }
          host.markUserChange();
          const curProj = host.projectContext.currentProject();
          const entry = curProj.files.find((f) => f.name === found.name);
          const prevName = entry.name;
          entry.name = clean;
          if (host.debugSession.breakpoints.has(prevName)) {
            const moved = host.debugSession.breakpoints.get(prevName);
            host.debugSession.breakpoints.delete(prevName);
            host.debugSession.breakpoints.set(clean, moved);
          }
          host.debugSession.debugState.resolvedBps.clear();
          host.sourceView.invalidateAsmLineMap();
          host.lastDiagnostics = [];
          host.sourceView.renderDiagnostics([]);
          if (curProj.activeFile === prevName) {
            curProj.activeFile = clean;
            els.editorFilename.textContent = clean;
            host.setLang(langForFilename(clean, host.activeLang));
            host.updateCodeHighlight();
          }
          host.debugSession.renderDebugUI();
          host.renderFileTabs();
          host.renderProjectSelect();
          host.saveState();
          return { ok: true, old_name: prevName, new_name: clean };
        }

        if (name === "delete_file") {
          if (host.debugSession.isDebugActive()) {
            return { ok: false, error: "Cannot delete files while debugging." };
          }
          if (proj.files.length <= 1) {
            return { ok: false, error: "Cannot delete the last remaining file in the project." };
          }
          const req = String(args.name || "").trim();
          const found =
            proj.files.find((f) => f.name === req) ||
            proj.files.find((f) => f.name.toLowerCase() === req.toLowerCase());
          if (!found) {
            return { ok: false, error: `File "${req}" not found.` };
          }
          host.removeFileFromProject(found.name);
          return { ok: true, deleted: found.name };
        }

        if (name === "set_config") {
          if (host.debugSession.isDebugActive()) {
            return { ok: false, error: "Cannot change build configuration while debugging." };
          }
          const nextTarget = args.target || els.targetSelect.value;
          if (args.target && !Object.hasOwn(TARGET_META, args.target)) {
            return { ok: false, error: `Unknown target "${args.target}".` };
          }
          if (args.binary_kind) {
            if (!Object.hasOwn(BINARY_KINDS, args.binary_kind)) {
              return { ok: false, error: `Unknown binary_kind "${args.binary_kind}".` };
            }
            if (!isKindCompatible(args.binary_kind, nextTarget)) {
              return {
                ok: false,
                error: `Binary kind "${args.binary_kind}" is not compatible with target "${nextTarget}".`,
              };
            }
          }
          if (args.mode && (!VALID_MODES.has(args.mode) || args.mode === "debug")) {
            return { ok: false, error: `Unsupported mode "${args.mode}".` };
          }
          host.markUserChange();
          if (args.target) {
            els.targetSelect.value = args.target;
            host.stripTargetFlagsFromInput();
            if (!args.binary_kind && !isKindCompatible(els.binarySelect.value, args.target)) {
              els.binarySelect.value = "exe";
              host.stripBinaryKindFlagsFromInput();
            }
          }
          if (args.binary_kind) {
            els.binarySelect.value = args.binary_kind;
            host.stripBinaryKindFlagsFromInput();
          }
          if (typeof args.flags === "string") {
            els.flagsInput.value = args.flags;
            host.syncControlsFromFlags();
          } else {
            host.updateBinaryDropdownLabels();
            host.updateCliCountBadge();
          }
          if (args.mode) {
            host.selectMode(args.mode, false, false);
          }
          host.saveState();
          return {
            ok: true,
            target: els.targetSelect.value,
            binary_kind: els.binarySelect.value,
            flags: host.projectContext.effectiveFlags(),
            mode: host.activeMode,
          };
        }

        if (name === "compile_or_run") {
          return await runAndWaitForAi(args.mode);
        }

        if (name === "debug_get_state") {
          return buildDebugSnapshotForAi();
        }

        const runAiDebugLoop = async ({ op, condition, maxHits, count, initialSnap = null, extra = {} }) => {
          const totalBudgetMs = Math.max(5000, host.settings.runTimeoutSec * 1000);
          const deadline = Date.now() + totalBudgetMs;
          const stepOnce = async () => {
            if (!host.wasmReady || host.inflightId !== 0) {
              return { ...buildDebugSnapshotForAi(), ok: false, error: "Compiler worker is busy; retry once ready." };
            }
            const rem = deadline - Date.now();
            if (rem <= 0) {
              if (host.debugSession.isDebugRunning()) host.debugSession.stopDebugSession();
              return { ...buildDebugSnapshotForAi(), ok: false, error: `Debugger condition/step loop timed out after ${Math.round(totalBudgetMs / 1000)}s.` };
            }
            const waitPromise = waitForDebugEvent(rem);
            host.debugSession.sendDebugStep(op);
            return await waitPromise;
          };

          if (condition) {
            let hits = initialSnap ? 1 : 0;
            let snap = initialSnap;
            while (true) {
              if (!snap) {
                snap = await stepOnce();
                hits++;
              }
              if (!snap.ok) {
                return { ...snap, condition, condition_matched: false, hits, ...extra };
              }
              if (snap.status !== "paused") {
                return {
                  ...snap,
                  condition,
                  condition_matched: false,
                  hits,
                  note: `Program ${snap.status} before condition "${condition}" matched.`,
                  ...extra,
                };
              }
              const ev = evaluateDebugCondition(condition, { ...snap, hits });
              if (!ev.ok) return { ...snap, ok: false, error: ev.error, condition, hits, ...extra };
              if (ev.matched) {
                return { ...snap, condition, condition_matched: true, hits, ...extra };
              }
              if (hits >= maxHits) {
                return {
                  ...snap,
                  condition,
                  condition_matched: false,
                  hits,
                  note: `Condition "${condition}" did not match within ${maxHits} ${initialSnap ? "breakpoint hits" : "steps"}.`,
                  ...extra,
                };
              }
              snap = null;
            }
          }

          let snap = initialSnap;
          let doneCount = 0;
          for (let k = 0; k < count; k++) {
            snap = await stepOnce();
            doneCount++;
            if (!snap.ok || snap.status !== "paused") break;
          }
          return count > 1 ? { ...snap, hits: doneCount, ...extra } : { ...snap, ...extra };
        };

        if (name === "debug_start") {
          if (host.debugSession.isDebugActive()) {
            host.debugSession.resetDebugState({ keepBreakpoints: true, notifyWorker: true });
          }
          let resolvedFunctions = [];
          if (args.breakpoints !== undefined) {
            const resolved = resolveBreakpointSpecs(proj.files, args.breakpoints, proj.activeFile);
            if (resolved.errors.length && !resolved.breakpoints.length) {
              return { ok: false, error: resolved.errors.join(" ") };
            }
            applyBreakpointsFromList(resolved.breakpoints, { replace: args.replace_breakpoints !== false });
            resolvedFunctions = resolved.resolved_functions;
          }
          const startAction =
            args.start_action === "pause" || args.start_action === "continue"
              ? args.start_action
              : host.debugSession.collectBreakpointsList().length > 0
                ? "continue"
                : "pause";
          const started = host.debugSession.startDebugSession({ startAction });
          const snap = started ? await waitForDebugEvent() : buildDebugSnapshotForAi();
          const extra = resolvedFunctions.length ? { resolved_functions: resolvedFunctions } : {};
          const cond = typeof args.condition === "string" ? args.condition.trim() : "";
          if (cond && snap.ok && snap.status === "paused") {
            return await runAiDebugLoop({
              op: "continue",
              condition: cond,
              maxHits: Math.max(1, Math.min(2000, Number(args.max_hits) || 500)),
              count: 1,
              initialSnap: snap,
              extra,
            });
          }
          return { ...snap, ...extra };
        }

        if (name === "debug_step") {
          const op = String(args.op || "").trim();
          const validOps = [
            "continue",
            "step_over",
            "step_into",
            "step_out",
            "set_breakpoints",
            "frame_vars",
            "expand",
            "stop",
          ];
          if (!validOps.includes(op)) {
            return { ok: false, error: `Unknown debug_step op "${op}". Use one of: ${validOps.join(", ")}.` };
          }
          if (op === "stop") {
            host.debugSession.stopDebugSession();
            return { ok: true, status: "stopped" };
          }
          if (op === "set_breakpoints") {
            const resolved = resolveBreakpointSpecs(proj.files, args.breakpoints ?? [], proj.activeFile);
            if (resolved.errors.length && !resolved.breakpoints.length) {
              return { ok: false, error: resolved.errors.join(" ") };
            }
            applyBreakpointsFromList(resolved.breakpoints, { replace: true });
            if (host.debugSession.isDebugActive() && host.debugSession.debugState.status !== "starting") {
              const wid = nextReplyWaiterId++;
              if (host.debugSession.syncLiveBreakpoints({ waiterId: wid })) {
                const reply = await waitForDebugReply("set_breakpoints", wid);
                if (!reply.data?.ok) {
                  return { ok: false, error: reply.data?.error || "Failed to apply breakpoints." };
                }
              }
            }
            const snap = buildDebugSnapshotForAi();
            return {
              ok: true,
              status: snap.status,
              breakpoints: snap.breakpoints,
              ...(resolved.resolved_functions.length ? { resolved_functions: resolved.resolved_functions } : {}),
            };
          }
          if (op === "frame_vars") {
            if (host.debugSession.debugState.status !== "paused" && host.debugSession.debugState.status !== "faulted") {
              return { ok: false, error: `Debugger is ${host.debugSession.debugState.status}; must be paused or faulted to inspect frame_vars.` };
            }
            const idx = Math.max(0, Number(args.frame_index) || 0);
            if (!host.debugSession.debugState.frames.some((f) => f.index === idx)) {
              return { ok: false, error: `Frame #${idx} not found (available frames: 0..${Math.max(0, host.debugSession.debugState.frames.length - 1)}).` };
            }
            const wid = nextReplyWaiterId++;
            if (!host.debugSession.selectDebugFrame(idx, wid)) {
              return { ok: false, error: "Debugger worker is not ready." };
            }
            const reply = await waitForDebugReply("frame_vars", wid);
            if (!reply.data?.ok) {
              return { ok: false, error: reply.data?.error || "Failed to read frame variables." };
            }
            return buildDebugSnapshotForAi();
          }
          if (op === "expand") {
            if (host.debugSession.debugState.status !== "paused" && host.debugSession.debugState.status !== "faulted") {
              return { ok: false, error: `Debugger is ${host.debugSession.debugState.status}; must be paused or faulted to expand variables.` };
            }
            if (!host.worker || !host.wasmReady) {
              return { ok: false, error: "Debugger worker is not ready." };
            }
            let ref = args.expand;
            if (typeof ref === "string") {
              try { ref = JSON.parse(ref); } catch { ref = null; }
            }
            if (!ref || typeof ref !== "object") {
              return { ok: false, error: "Provide an 'expand' handle object from a variable returned in variables." };
            }
            const wid = nextReplyWaiterId++;
            const replyPromise = waitForDebugReply("expand", wid);
            host.debugSession.postDebugCmd("expand", { expand: ref, meta: { path: "__ai_expand__", seq: host.debugSession.debugState.stepSeq, waiterId: wid } });
            const reply = await replyPromise;
            if (!reply.data?.ok) {
              return { ok: false, error: reply.data?.error || "Failed to expand variable." };
            }
            return { ok: true, children: Array.isArray(reply.data.children) ? reply.data.children : [] };
          }
          // continue | step_over | step_into | step_out
          if (host.debugSession.debugState.status !== "paused") {
            return {
              ok: false,
              error: `Debugger is ${host.debugSession.debugState.status}; call debug_start first or stop a finished session.`,
            };
          }
          const cond = typeof args.condition === "string" ? args.condition.trim() : "";
          return await runAiDebugLoop({
            op,
            condition: cond,
            maxHits: Math.max(1, Math.min(2000, Number(args.max_hits) || 500)),
            count: cond ? 1 : Math.max(1, Math.min(500, Number(args.count) || 1)),
          });
        }

        return { ok: false, error: `Unknown tool "${name}".` };
      },
      getTarget: () => els.targetSelect.value,
    };

    aiPanel = createAiPanel({
      els: {
        workspace: els.workspace,
        toggleBtn: els.aiToggleBtn,
        statusDot: els.aiStatusDot,
        panel: els.aiPanel,
        modeBadge: els.aiModeBadge,
        setupToggleBtn: els.aiSetupToggleBtn,
        clearBtn: els.aiClearBtn,
        closeBtn: els.aiCloseBtn,
        setupPanel: els.aiSetup,
        providerSelect: els.aiProviderSelect,
        endpointInput: els.aiEndpointInput,
        modelInput: els.aiModelInput,
        modelList: els.aiModelList,
        fetchModelsBtn: els.aiFetchModelsBtn,
        keyWrap: els.aiKeyWrap,
        keyLabel: els.aiKeyLabel,
        keyInput: els.aiKeyInput,
        rememberKeyCheck: els.aiRememberKey,
        pkceBtn: els.aiPkceBtn,
        toolsCheck: els.aiToolsCheck,
        contextCheck: els.aiContextCheck,
        testBtn: els.aiTestBtn,
        corsHint: els.aiCorsHint,
        testStatus: els.aiTestStatus,
        messages: els.aiMessages,
        emptyState: els.aiEmpty,
        quickChips: els.aiQuickChips,
        input: els.aiInput,
        sendBtn: els.aiSendBtn,
        stopBtn: els.aiStopBtn,
      },
      bridge,
    });
  }

  function initMcpBridge() {
    if (!document.querySelector('meta[name="badc-mcp-bridge"]')) return;
    const clientId = `tab_${Math.random().toString(36).slice(2, 10)}`;
    let applying = false;
    let lastRev = 0;
    let pushTimer = null;

    function setBadge(kind, text) {
      if (!els.mcpBadge) return;
      els.mcpBadge.className = `badge badge-${kind}`;
      els.mcpBadge.textContent = text;
      els.mcpBadge.classList.remove("hidden");
    }

    function currentPayload() {
      host.syncCurrentProjectFromUI();
      return {
        cliOpen: host.cliOpen,
        activeProjectId: host.projectStore.activeProjectId,
        projects: host.projectStore.projects.filter((p) => !p.base).map((p) => ({
          id: p.id,
          name: p.name,
          files: p.files.map((f) => ({ name: f.name, content: f.content })),
          activeFile: p.activeFile,
          target: p.target,
          binaryKind: p.binaryKind,
          mode: p.mode,
          flags: p.flags,
          lang: p.lang,
          updatedAt: p.updatedAt,
        })),
        signing: {
          mode: host.signMode,
          cn: els.signCnInput.value.trim() || "badc Playground Code Signing",
        },
        breakpoints: host.debugSession.collectBreakpointsList(),
        ui: {
          theme: host.settings.theme,
          uiScale: host.settings.uiScale,
          editorFontSize: host.settings.editorFontSize,
          runTimeoutSec: host.settings.runTimeoutSec,
          aiOpen: Boolean(aiPanel?.isOpen()),
        },
      };
    }

    async function pushNow() {
      if (applying || host.projectContext.currentProject().base) return;
      try {
        const res = await fetch("/_mcp_state", {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ clientId, state: currentPayload() }),
        });
        if (res.ok) {
          const data = await res.json();
          if (typeof data.rev === "number" && data.rev > lastRev) {
            lastRev = data.rev;
          }
        }
      } catch {
        // EventSource reconnects by itself.
      }
    }

    function schedulePush() {
      if (applying) return;
      clearTimeout(pushTimer);
      pushTimer = setTimeout(() => {
        pushTimer = null;
        pushNow();
      }, 120);
    }

    function projectSig(proj) {
      if (!proj) return "";
      return JSON.stringify([
        proj.id,
        proj.target,
        proj.binaryKind,
        proj.flags,
        normalizeProjectMode(proj.mode),
        proj.activeFile,
        proj.files.map((f) => [f.name, f.content]),
      ]);
    }

    function applySnapshot(ev) {
      const snap = ev?.snapshot;
      if (!snap || !Array.isArray(snap.projects) || !snap.projects.length) return;
      // The server cannot hold an example's data or the full expanded source.
      const local = host.projectStore.projects.filter((p) => p.base);
      if (host.projectContext.currentProject().base || snap.projects.length + local.length > MAX_PROJECTS) return;
      if (ev.reason === "hello") {
        if (host.loadedFromShare) {
          lastRev = snap.rev;
          return;
        }
        if (snap.rev <= 1) {
          lastRev = snap.rev;
          pushNow();
          return;
        }
      }
      if (typeof snap.rev === "number" && snap.rev <= lastRev) return;
      lastRev = snap.rev || lastRev + 1;

      applying = true;
      clearTimeout(pushTimer);
      pushTimer = null;
      try {
        const wasShared = host.loadedFromShare;
        if (wasShared) host.leaveSharePreview();
        else host.syncCurrentProjectFromUI();
        const prevSig = wasShared ? "" : projectSig(host.projectContext.currentProject());
        host.projectStore.projects = [...snap.projects.map((p) => makeDefaultProject(p)), ...local];
        host.projectStore.activeProjectId = host.projectStore.projects.some((p) => p.id === snap.activeProjectId)
          ? snap.activeProjectId
          : host.projectStore.projects[0].id;
        const nextProj = host.projectContext.currentProject();
        const projectChanged = wasShared || prevSig !== projectSig(nextProj);
        if (typeof snap.cliOpen === "boolean" && snap.cliOpen !== host.cliOpen) {
          host.setCliOpen(snap.cliOpen);
        }
        if (snap.signing && typeof snap.signing === "object") {
          if (typeof snap.signing.cn === "string" && snap.signing.cn.trim()) {
            els.signCnInput.value = snap.signing.cn.trim();
          }
          if (["off", "self-signed", "existing"].includes(snap.signing.mode)) {
            host.signMode = snap.signing.mode;
            els.signSelect.value = host.signMode;
            host.updateSigningControls();
          }
        }
        if (snap.ui && typeof snap.ui === "object") {
          const nextSettings = { ...host.settings };
          let changedSettings = false;
          if (typeof snap.ui.theme === "string" && snap.ui.theme !== host.settings.theme) {
            nextSettings.theme = snap.ui.theme;
            changedSettings = true;
          }
          if (typeof snap.ui.uiScale === "string" && snap.ui.uiScale !== host.settings.uiScale) {
            nextSettings.uiScale = snap.ui.uiScale;
            changedSettings = true;
          }
          if (typeof snap.ui.editorFontSize === "string" && snap.ui.editorFontSize !== host.settings.editorFontSize) {
            nextSettings.editorFontSize = snap.ui.editorFontSize;
            changedSettings = true;
          }
          if (
            typeof snap.ui.runTimeoutSec === "number" &&
            Number.isFinite(snap.ui.runTimeoutSec) &&
            snap.ui.runTimeoutSec >= 1 &&
            snap.ui.runTimeoutSec <= 120 &&
            snap.ui.runTimeoutSec !== host.settings.runTimeoutSec
          ) {
            nextSettings.runTimeoutSec = Math.round(snap.ui.runTimeoutSec);
            changedSettings = true;
          }
          if (changedSettings) {
            host.applySettings(nextSettings);
            host.saveSettings();
          }
          if (typeof snap.ui.aiOpen === "boolean" && aiPanel && aiPanel.isOpen() !== snap.ui.aiOpen) {
            aiPanel.setOpen(snap.ui.aiOpen, { persist: true, focus: false });
          }
        }
        if (projectChanged || ev.autoRun) {
          host.loadProjectIntoUI(nextProj, { triggerRun: Boolean(ev.autoRun), persist: false });
        } else {
          host.renderProjectSelect();
        }
        if (Array.isArray(snap.breakpoints)) {
          applyBreakpointsFromList(snap.breakpoints, { replace: true });
          host.debugSession.syncLiveBreakpoints();
        }
        host.updateSigningControls();
        host.projectStore.cliOpen = host.cliOpen;
        saveProjectStore(host.projectStore);
      } finally {
        applying = false;
      }
    }

    const es = new EventSource(`/_mcp_events?clientId=${encodeURIComponent(clientId)}`);
    es.addEventListener("open", () => setBadge("ok", "MCP"));
    es.addEventListener("error", () => setBadge("warn", "MCP\u2026"));
    es.addEventListener("state", (e) => {
      try {
        applySnapshot(JSON.parse(e.data));
      } catch {
        // Ignore malformed SSE payloads.
      }
    });

    mcpBridge = { schedulePush, pushNow };
  }

  return {
    hasRunWaiters() { return runWaiters.length > 0; },
    hasMcpBridge() { return mcpBridge !== null; },
    schedulePush() { mcpBridge?.schedulePush(); },
    notifyRunWaiters,
    flushDebugWaiters,
    abortAllWaiters,
    notifyDebugEventWaiters,
    notifyDebugReplyWaiters,
    initAiAssistant,
    initMcpBridge,
  };
}
