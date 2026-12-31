import { adjustBreakpointsForEdit } from "./debugger_ui.js";
import {
  ControlsStrip,
  InputTracker,
  PG_INIT_PIXELATED,
  PG_INIT_RESIZABLE,
  SUSP_PRESENT,
  createRenderer,
} from "./gfx.js";
import { exampleBase } from "./example_edits.js";
import { splitHeadAndProgArgs } from "./cli_words.js";
import { DataFiles, clearDataFiles, savedDataFiles } from "./data.js";
import { LANGUAGES, highlightCode } from "./highlight.js";
import { canRunWasm } from "./program.js";
import { MAX_PROJECT_BYTES, MAX_PROJECT_FILES, MAX_SAVED_BYTES, MAX_SAVED_FILES } from "./limits.js";
import {
  MAX_FILENAME_LEN,
  MAX_PROJECTS,
  defaultContentForNewFile,
  defaultFilenameForLang,
  langForFilename,
  loadProjectStore,
  makeDefaultProject,
  nextAvailableFilename,
  normalizeProjectMode,
  fileBytes,
  projectTotalBytes,
  sanitizeFilename,
  sanitizeProjectName,
  savedProjectCount,
  saveProjectStore,
  uniqueProjectName as uniqueProjectNameInList,
  utf8ByteLength,
} from "./projects.js";
import {
  VALID_MODES,
  decodeExampleHash,
  decodeShareHash,
  encodeExampleHash,
  encodeShareHash,
  exampleDefaultLang,
  hasExampleHash,
  hasShareHash,
} from "./share.js";
import { generateSelfSignedIdentity, importPemIdentity, signBinary, signingKindFor } from "./sign.js";
import { savedAiData } from "./ai_ui.js";
import { createExamplePicker } from "./example_picker.js";
import { createThemeMenu } from "./theme_menu.js";
import {
  BINARY_KINDS,
  EXAMPLES,
  LANGUAGE_STARTERS,
  TARGET_META,
  buildExampleTree,
  exampleLanguages,
  exampleVariant,
  loadExampleVariant,
  getAsmStarter,
  getStarter,
  isKindCompatible,
  isStarterSource,
} from "./starters.js";
import {
  buildBinaryZip,
  computeSha256Hex,
  buildProjectZip,
  importProjectFile,
  serializeBackupJson,
  serializeUnopenedJson,
  serializeProjectJson,
  slugifyFilename,
} from "./transfer.js";
import { els } from "./app_elements.js";
import { createProjectContext } from "./project_context.js";
import { createSourceView } from "./source_view.js";
import { createDebugSession } from "./debug_session.js";
import { createAssistant } from "./app_assistant.js";

// Every key the page stores in localStorage and sessionStorage starts with this.
const STORAGE_PREFIX = "badc_playground_";
const SETTINGS_KEY = "badc_playground_settings_v1";
// The theme choice saved before SETTINGS_KEY existed; read once to migrate.
const LEGACY_THEME_KEY = "badc_playground_theme_v1";
// Select-backed values are the select's option values.
const DEFAULT_SETTINGS = Object.freeze({
  theme: "system",
  uiScale: "1",
  editorFont: "system",
  editorFontSize: "13",
  runTimeoutSec: 20,
  runEngine: "auto",
  debugEngine: "interp",
});
const WORKER_URL = new URL("./worker.js", import.meta.url);
const WASM_URL = new URL("./badc_playground.wasm", import.meta.url).href;

const systemLightQuery = window.matchMedia?.("(prefers-color-scheme: light)") ?? null;
const moreContrastQuery = window.matchMedia?.("(prefers-contrast: more)") ?? null;

let projectStore = { cliOpen: false, activeProjectId: "p_default", projects: [makeDefaultProject({ id: "p_default", name: "Default" })], unopened: [] };
let sharedPreviewProject = null;
let projectFormMode = null; // "new" | "rename" | null
let worker = null;
let workerGen = 0;
let compiledWasmModule = null;
let pendingAfterReady = null;
let streamRaf = 0;
let wasmReady = false;
let activeMode = "run";
let activeLang = "c";
// The example the current project was loaded from, with the files it was
// given, so a language switch can swap in the example's version while they
// are unchanged.
let loadedExample = null;
// Counts the projects opened, so that an example whose source arrives late
// does not replace one opened after it.
let projectLoads = 0;
let settings = { ...DEFAULT_SETTINGS };
let cliOpen = false;
let signMode = "off"; // "off" | "self-signed" | "existing" (in-memory only)
let selfSignedIdentity = null;
let selfSignedPromise = null;
let keygenSeq = 0;
let existingIdentity = null;
let buildRenderSeq = 0;
const copyTimers = new WeakMap();
let loadedFromShare = false;
// The bundled example a link opened as the preview, or null.
let previewExampleId = null;
let nextReqId = 1;
let inflightId = 0;
let inflightRev = 0;
let editorRev = 0;
let pendingDownload = false;
let buildInputs = null;
let lastProgram = null;
let runTimeout = null;
let autoTimer = null;
let saveTimer = null;
let noticeTimer = null;
let lastAsmText = "";
let lastSsaText = "";
let lastPpText = "";
let lastStdout = "";
let lastStderr = "";
let lastDiagnostics = [];
let lastBinary = null; // { name, format, kind, bytes, target, hexPreview }

// Playground graphics canvas, controls, and interactive frame loop state.
const gfxState = {
  renderer: null,
  dbgRenderer: null,
  input: els.gfxCanvas ? new InputTracker(els.gfxCanvas) : null,
  controls: new ControlsStrip(els.gfxControls),
  visible: false,
  suspendedId: 0,
  // The run waits in pg_frame (SUSP_WAIT_FRAME) or in pg_present (SUSP_PRESENT).
  suspendTag: 0,
  rafId: 0,
  // A page frame passed since the last tick.
  tickDue: false,
  dbgRafId: 0,
  paused: false,
  stepPending: false,
  nativeScale: false,
  elapsedSec: 0,
  lastTickMs: 0,
  fpsFrames: 0,
  fpsStartMs: 0,
  fps: 0,
  stopFallbackTimer: null,
  pendingResize: null,
  contextLost: false,
};

function cancelGfxLoop() {
  if (gfxState.rafId) {
    cancelAnimationFrame(gfxState.rafId);
    gfxState.rafId = 0;
  }
  if (gfxState.stopFallbackTimer) {
    clearTimeout(gfxState.stopFallbackTimer);
    gfxState.stopFallbackTimer = null;
  }
  gfxState.suspendedId = 0;
  gfxState.suspendTag = 0;
  gfxState.tickDue = false;
}

function cancelDbgGfxLoop() {
  if (gfxState.dbgRafId) {
    cancelAnimationFrame(gfxState.dbgRafId);
    gfxState.dbgRafId = 0;
  }
}

function stopSuspendedGfxRun() {
  if (gfxState.suspendedId !== 0 && gfxState.suspendedId === inflightId && worker) {
    cancelGfxLoop();
    worker.postMessage({ type: "run_stop" });
    inflightId = 0;
    pendingDownload = false;
    setBusy(false);
    return true;
  }
  return false;
}

function updateGfxToolbar() {
  if (!els.gfxStage) return;
  const active = gfxState.suspendedId !== 0 || (inflightId !== 0 && gfxState.visible);
  els.gfxPauseBtn.classList.toggle("hidden", !active);
  els.gfxPauseBtn.textContent = gfxState.paused ? "Resume" : "Pause";
  els.gfxStepBtn.classList.toggle("hidden", !active || !gfxState.paused);
  els.gfxScaleBtn.textContent = gfxState.nativeScale ? "1:1" : "Fit";
  els.gfxCanvas.classList.toggle("is-native", gfxState.nativeScale);
}

function updateGfxInfoText() {
  if (!els.gfxInfo || !gfxState.renderer) return;
  const w = gfxState.renderer.width;
  const h = gfxState.renderer.height;
  const backend = gfxState.renderer.kind === "webgl2" ? "WebGL2" : "2D";
  const fpsPart = gfxState.fps > 0 ? ` \u00b7 ${gfxState.fps.toFixed(0)} fps` : "";
  els.gfxInfo.textContent = `${w}\u00d7${h} \u00b7 ${backend}${fpsPart}`;
}

function ensureGfxRenderer() {
  if (gfxState.renderer || !els.gfxCanvas) return gfxState.renderer;
  gfxState.renderer = createRenderer(els.gfxCanvas, {
    onInit: ({ width, height, flags, title }) => {
      els.gfxTitle.textContent = title || "Canvas";
      els.gfxCanvas.classList.toggle("is-pixelated", Boolean(flags & PG_INIT_PIXELATED));
      if (gfxState.input) {
        gfxState.input.resizable = Boolean(flags & PG_INIT_RESIZABLE);
        if (gfxState.input.resizable) {
          gfxState.input.resizeWidth = width;
          gfxState.input.resizeHeight = height;
        }
      }
      updateGfxInfoText();
    },
    onControlSpec: (spec) => {
      gfxState.controls.registerSpec(spec);
    },
    onError: (msg) => {
      lastStderr += msg;
      scheduleStreamDom();
    },
  });
  return gfxState.renderer;
}

function ensureDbgGfxRenderer() {
  if (gfxState.dbgRenderer || !els.dbgGfxCanvas) return gfxState.dbgRenderer;
  gfxState.dbgRenderer = createRenderer(els.dbgGfxCanvas, {
    onInit: ({ width, height }) => {
      if (els.dbgGfxInfo) els.dbgGfxInfo.textContent = `${width}\u00d7${height}`;
    },
    onError: (msg) => {
      debugSession.debugState.stderr += msg;
      debugSession.scheduleDebugStreamDom();
    },
  });
  return gfxState.dbgRenderer;
}

function resetGfxStage() {
  cancelGfxLoop();
  gfxState.visible = false;
  gfxState.paused = false;
  gfxState.stepPending = false;
  gfxState.elapsedSec = 0;
  gfxState.lastTickMs = 0;
  gfxState.fpsFrames = 0;
  gfxState.fpsStartMs = 0;
  gfxState.fps = 0;
  gfxState.pendingResize = null;
  gfxState.controls.clear();
  if (gfxState.input) gfxState.input.reset();
  if (gfxState.renderer && !gfxState.contextLost) {
    gfxState.renderer.resetSession();
  }
  if (els.gfxStage) {
    els.gfxStage.classList.add("hidden");
    els.gfxTitle.textContent = "Canvas";
    els.gfxInfo.textContent = "";
    els.gfxPauseBtn.classList.add("hidden");
    els.gfxStepBtn.classList.add("hidden");
  }
}

function armRunWatchdog(id, mode) {
  clearTimeout(runTimeout);
  const limitSec = settings.runTimeoutSec;
  runTimeout = setTimeout(() => {
    if (inflightId !== id) return;
    cancelGfxLoop();
    if (streamRaf) {
      cancelAnimationFrame(streamRaf);
      flushStreamDom();
    }
    showAbortMessage(
      "err",
      "timed out",
      `Execution stopped after the ${limitSec}s time limit (possible infinite loop; the limit is in Settings).`
    );
    assistant.notifyRunWaiters({
      ok: false,
      mode,
      target: els.targetSelect.value,
      binary_kind: els.binarySelect.value,
      error: `Execution timed out after ${limitSec}s.`,
      diagnostics: [],
    });
    spawnWorker({ autoRun: false });
  }, limitSec * 1000);
}

// A run continues at the page's first frame after it suspends, or at once
// when a page frame passed while it computed: a run slower than the display
// waits for no further frame.
function scheduleGfxFrame() {
  if (gfxState.rafId || inflightId === 0 || !worker) return;
  if (gfxState.paused && !gfxState.stepPending) return;
  if (gfxState.contextLost) return;
  gfxState.rafId = requestAnimationFrame((now) => {
    gfxState.rafId = 0;
    gfxState.tickDue = true;
    sendGfxTick(now);
  });
}

function sendGfxTick(now) {
  if (gfxState.suspendedId === 0 || gfxState.suspendedId !== inflightId || !worker) return;
  if (gfxState.paused && !gfxState.stepPending) return;
  gfxState.tickDue = false;
  const stepOnce = gfxState.stepPending;
  gfxState.stepPending = false;
  let dt = gfxState.lastTickMs > 0 ? (now - gfxState.lastTickMs) * 0.001 : 1 / 60;
  if (!Number.isFinite(dt) || dt < 0 || dt > 0.1) dt = 1 / 60;
  gfxState.lastTickMs = now;
  gfxState.elapsedSec += dt;

  const id = gfxState.suspendedId;
  gfxState.suspendedId = 0;
  armRunWatchdog(id, "run");
  const caps = gfxState.renderer ? gfxState.renderer.caps : 0;
  const snap = gfxState.input
    ? gfxState.input.drainSnapshot({
        caps,
        dt,
        time: gfxState.elapsedSec,
        stop: false,
        controls: gfxState.controls.drainUpdates(),
      })
    : { stop: false, caps, dt, time: gfxState.elapsedSec, controls: gfxState.controls.drainUpdates() };
  if (snap.width > 0 && snap.height > 0 && gfxState.renderer) {
    if (snap.width !== gfxState.renderer.width || snap.height !== gfxState.renderer.height) {
      gfxState.pendingResize = { w: snap.width, h: snap.height };
    }
  }
  worker.postMessage({ type: "gfx_tick", id, input: snap });
  if (stepOnce) updateGfxToolbar();
  scheduleGfxFrame();
}

const projectContext = createProjectContext({
  get projectStore() { return projectStore; },
  get sharedPreviewProject() { return sharedPreviewProject; },
  get activeLang() { return activeLang; },
  get loadedFromShare() { return loadedFromShare; },
});

const sourceView = createSourceView({
  get debugSession() { return debugSession; },
  projectContext,
  get activeMode() { return activeMode; },
  get editorRev() { return editorRev; },
  set editorRev(value) { editorRev = value; },
  get lastAsmText() { return lastAsmText; },
  get lastSsaText() { return lastSsaText; },
  get lastDiagnostics() { return lastDiagnostics; },
  escapeHtml,
  editorMetrics,
  jumpToLine,
  syncEditorScroll,
  switchToFile,
});

const debugSession = createDebugSession({
  get assistant() { return assistant; },
  sourceView,
  projectContext,
  get worker() { return worker; },
  get pendingAfterReady() { return pendingAfterReady; },
  set pendingAfterReady(value) { pendingAfterReady = value; },
  get wasmReady() { return wasmReady; },
  get activeMode() { return activeMode; },
  get inflightId() { return inflightId; },
  get lastDiagnostics() { return lastDiagnostics; },
  set lastDiagnostics(value) { lastDiagnostics = value; },
  gfxState,
  cancelDbgGfxLoop,
  stopSuspendedGfxRun,
  flashNotice,
  editorMetrics,
  setStatus,
  hideSharedRunGate,
  showAbortMessage,
  spawnWorker,
  syncEditorScroll,
  get debugEngine() { return settings.debugEngine; },
  get dataFiles() { return dataFiles; },
  canRunWasm,
  execute,
  selectMode,
  renderFileTabs,
  switchToFile,
  closeProjectNameForm,
  closeNewFileForm,
});

const assistant = createAssistant({
  debugSession,
  sourceView,
  projectContext,
  get projectStore() { return projectStore; },
  get worker() { return worker; },
  get wasmReady() { return wasmReady; },
  get activeMode() { return activeMode; },
  get activeLang() { return activeLang; },
  get settings() { return settings; },
  get cliOpen() { return cliOpen; },
  get signMode() { return signMode; },
  set signMode(value) { signMode = value; },
  get loadedFromShare() { return loadedFromShare; },
  get inflightId() { return inflightId; },
  get lastDiagnostics() { return lastDiagnostics; },
  set lastDiagnostics(value) { lastDiagnostics = value; },
  flashNotice,
  saveSettings,
  applySettings,
  setLang,
  updateBinaryDropdownLabels,
  updateSigningControls,
  setCliOpen,
  updateCliCountBadge,
  updateCodeHighlight,
  setEditorSource,
  execute,
  selectMode,
  syncControlsFromFlags,
  stripBinaryKindFlagsFromInput,
  stripTargetFlagsFromInput,
  leaveSharePreview,
  markUserChange,
  syncCurrentProjectFromUI,
  saveState,
  renderProjectSelect,
  renderFileTabs,
  switchToFile,
  removeFileFromProject,
  loadProjectIntoUI,
  loadExample,
});

function truncateUtf8(str, maxBytes) {
  if (utf8ByteLength(str) <= maxBytes) return str;
  let lo = 0;
  let hi = str.length;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (utf8ByteLength(str.slice(0, mid)) <= maxBytes) lo = mid;
    else hi = mid - 1;
  }
  if (lo > 0) {
    const code = str.charCodeAt(lo - 1);
    if (code >= 0xd800 && code <= 0xdbff) lo--;
  }
  return str.slice(0, lo);
}

function formatBytes(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KiB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MiB`;
}

function escapeHtml(s) {
  return s
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function clearNotice() {
  if (!noticeTimer) return;
  clearTimeout(noticeTimer);
  noticeTimer = null;
  els.editorNotice.textContent = projectContext.defaultEditorNotice();
  els.editorNotice.classList.remove("notice-err");
}

function flashNotice(text, isErr = false) {
  clearTimeout(noticeTimer);
  els.editorNotice.textContent = text;
  els.editorNotice.classList.toggle("notice-err", isErr);
  noticeTimer = setTimeout(() => {
    noticeTimer = null;
    els.editorNotice.textContent = projectContext.defaultEditorNotice();
    els.editorNotice.classList.remove("notice-err");
  }, 4000);
}

// "system" follows the device's appearance and its contrast preference.
function resolvedTheme(pref) {
  if (pref !== "system") return pref;
  const light = Boolean(systemLightQuery?.matches);
  if (moreContrastQuery?.matches) return light ? "high-contrast-light" : "high-contrast-dark";
  return light ? "light" : "dark";
}

function applyTheme() {
  const root = document.documentElement;
  root.dataset.theme = resolvedTheme(settings.theme);
  const style = getComputedStyle(root);
  const bar = style.getPropertyValue("--bg-elev").trim();
  if (bar && els.themeColorMeta) els.themeColorMeta.setAttribute("content", bar);
  const option = Array.from(els.setTheme.options).find((o) => o.value === settings.theme);
  themeMenu.sync({
    theme: settings.theme,
    label: option ? option.textContent : settings.theme,
    icon: settings.theme === "system" ? "system" : style.colorScheme === "light" ? "sun" : "moon",
  });
}

function selectOffers(select, value) {
  return typeof value === "string" && Array.from(select.options).some((o) => o.value === value);
}

function normalizeSettings(raw) {
  const s = raw && typeof raw === "object" ? raw : {};
  const pick = (select, key) => (selectOffers(select, s[key]) ? s[key] : DEFAULT_SETTINGS[key]);
  const min = Number(els.setRunTimeout.min);
  const max = Number(els.setRunTimeout.max);
  const secs = typeof s.runTimeoutSec === "number" ? s.runTimeoutSec : Number.parseFloat(s.runTimeoutSec);
  return {
    theme: pick(els.setTheme, "theme"),
    uiScale: pick(els.setUiScale, "uiScale"),
    editorFont: pick(els.setEditorFont, "editorFont"),
    editorFontSize: pick(els.setEditorSize, "editorFontSize"),
    runTimeoutSec: Number.isFinite(secs)
      ? Math.min(max, Math.max(min, Math.round(secs)))
      : DEFAULT_SETTINGS.runTimeoutSec,
    runEngine: pick(els.setRunEngine, "runEngine"),
    debugEngine: pick(els.setDebugEngine, "debugEngine"),
  };
}

function saveSettings() {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage errors.
  }
  assistant.schedulePush();
}

// The saved settings, or the defaults with the theme an earlier version
// saved under LEGACY_THEME_KEY or in the project store.
function loadSettings(legacyTheme) {
  try {
    const saved = localStorage.getItem(SETTINGS_KEY);
    if (saved !== null) return normalizeSettings(JSON.parse(saved));
  } catch {
    return normalizeSettings(null);
  }
  let theme = legacyTheme;
  try {
    theme = localStorage.getItem(LEGACY_THEME_KEY) ?? legacyTheme;
  } catch {
    // Ignore storage errors.
  }
  const migrated = normalizeSettings({ theme });
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(migrated));
    localStorage.removeItem(LEGACY_THEME_KEY);
  } catch {
    // Ignore storage errors.
  }
  return migrated;
}

function syncSettingsControls() {
  els.setTheme.value = settings.theme;
  els.setUiScale.value = settings.uiScale;
  els.setEditorFont.value = settings.editorFont;
  els.setEditorSize.value = settings.editorFontSize;
  els.setRunTimeout.value = String(settings.runTimeoutSec);
  els.setRunEngine.value = settings.runEngine;
  els.setDebugEngine.value = settings.debugEngine;
}

function applySettings(next) {
  settings = normalizeSettings(next);
  const style = document.documentElement.style;
  style.setProperty("--ui-scale", settings.uiScale);
  style.setProperty("--editor-font", settings.editorFontSize);
  const font = Array.from(els.setEditorFont.options).find((o) => o.value === settings.editorFont);
  if (font?.dataset.stack) style.setProperty("--code-family", font.dataset.stack);
  else style.removeProperty("--code-family");
  applyTheme();
  syncSettingsControls();
  // The editor's line height moved: re-place the line bands.
  sourceView.renderEditorLineBands();
}

function updateSetting(key, value) {
  applySettings({ ...settings, [key]: value });
  saveSettings();
}

// The editor's line height and top padding in px, as laid out.
function editorMetrics() {
  const cs = getComputedStyle(els.codeEditor);
  return { line: Number.parseFloat(cs.lineHeight) || 20, top: Number.parseFloat(cs.paddingTop) || 0 };
}

function setLang(lang) {
  activeLang = Object.hasOwn(LANGUAGES, lang) ? lang : "c";
  for (const radio of els.langRadios) {
    radio.checked = radio.value === activeLang;
  }
  els.editorFilename.textContent = projectContext.currentFile()?.name || LANGUAGES[activeLang].filename;
  if (!noticeTimer) {
    els.editorNotice.textContent = projectContext.defaultEditorNotice();
    els.editorNotice.classList.remove("notice-err");
  }
}

function updateBinaryDropdownLabels() {
  const target = Object.hasOwn(TARGET_META, els.targetSelect.value)
    ? els.targetSelect.value
    : "linux-x64";
  const meta = TARGET_META[target];
  const exeOpt = els.binarySelect.querySelector('option[value="exe"]');
  const sharedOpt = els.binarySelect.querySelector('option[value="shared"]');
  if (exeOpt) {
    exeOpt.textContent =
      meta.family === "windows"
        ? "Executable (.exe)"
        : meta.family === "macos"
          ? "Executable (Mach-O)"
          : "Executable (ELF)";
  }
  if (sharedOpt) {
    sharedOpt.textContent =
      meta.family === "windows"
        ? "Shared Library (.dll)"
        : meta.family === "macos"
          ? "Dynamic Library (.dylib)"
          : "Shared Library (.so)";
  }
  updateSigningControls();
}

function activeSigningIdentity() {
  if (signMode === "self-signed") return selfSignedIdentity;
  if (signMode === "existing") return existingIdentity;
  return null;
}

function updateSigningControls() {
  const sk = signingKindFor(els.targetSelect.value, els.binarySelect.value);
  const webCryptoOk = Boolean(globalThis.crypto?.subtle);
  const offOpt = els.signSelect.querySelector('option[value="off"]');
  if (offOpt) {
    offOpt.textContent =
      sk === "macho" ? "Off (ad-hoc)" : sk === "pe" ? "Off (unsigned)" : "N/A";
  }

  if (!sk || !webCryptoOk) {
    els.signSelect.disabled = true;
    els.signWrap.classList.add("disabled");
    els.signWrap.title = !sk
      ? "Code signing applies to macOS Mach-O (exe/.dylib/.bundle) and Windows/UEFI PE32+ (.exe/.dll/.sys/.efi)"
      : "Code signing requires a secure context (HTTPS or localhost/127.0.0.1)";
    els.signBar.classList.add("hidden");
    return;
  }

  els.signSelect.disabled = false;
  els.signWrap.classList.remove("disabled");
  els.signWrap.title =
    sk === "macho"
      ? "Sign macOS Mach-O binary with embedded CMS signature (LC_CODE_SIGNATURE)"
      : "Sign Windows/UEFI PE32+ binary with Authenticode SHA-256 signature";

  els.signBar.classList.toggle("hidden", signMode === "off");
  els.signSelfControls.classList.toggle("hidden", signMode !== "self-signed");
  els.signExistingControls.classList.toggle("hidden", signMode !== "existing");

  els.signDlCertBtn.disabled = !selfSignedIdentity;
  els.signDlKeyBtn.disabled = !selfSignedIdentity;
  els.signClearBtn.classList.toggle("hidden", !existingIdentity);

  const id = activeSigningIdentity();
  if (id) {
    els.signStatus.className = "badge badge-ok";
    els.signStatus.textContent = `${id.keyLabel} \u00b7 CN=${id.cn}`;
  } else if (signMode === "self-signed") {
    els.signStatus.className = "badge badge-muted";
    els.signStatus.textContent = "generating\u2026";
  } else if (signMode === "existing") {
    els.signStatus.className = "badge badge-warn";
    els.signStatus.textContent = "no key loaded";
  } else {
    els.signStatus.className = "badge badge-muted";
    els.signStatus.textContent = "off";
  }
}

async function ensureSelfSignedPair(forceNew = false) {
  if (!forceNew && selfSignedIdentity) return selfSignedIdentity;
  if (!forceNew && selfSignedPromise) return selfSignedPromise;
  const seq = ++keygenSeq;
  els.signGenBtn.disabled = true;
  els.signStatus.className = "badge badge-muted";
  els.signStatus.textContent = "generating RSA-2048\u2026";
  const job = (async () => {
    try {
      const id = await generateSelfSignedIdentity(els.signCnInput.value);
      if (seq !== keygenSeq) return selfSignedPromise ? await selfSignedPromise : selfSignedIdentity;
      selfSignedIdentity = id;
      updateSigningControls();
      return id;
    } catch (err) {
      if (seq === keygenSeq) {
        els.signStatus.className = "badge badge-err";
        els.signStatus.textContent = "keygen failed";
        flashNotice(`Key generation failed: ${err instanceof Error ? err.message : String(err)}`, true);
      }
      return null;
    } finally {
      if (seq === keygenSeq) {
        selfSignedPromise = null;
        els.signGenBtn.disabled = false;
      }
    }
  })();
  selfSignedPromise = job;
  return job;
}

function downloadBlob(filename, data, mimeType) {
  const blob = new Blob([data], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 5000);
}

async function copyWithFeedback(btn, text, defaultLabel, onError = null) {
  try {
    await navigator.clipboard.writeText(text);
    clearTimeout(copyTimers.get(btn));
    btn.textContent = "Copied";
    copyTimers.set(
      btn,
      setTimeout(() => {
        btn.textContent = defaultLabel;
        copyTimers.delete(btn);
      }, 1100)
    );
  } catch {
    if (onError) onError();
  }
}

function rebuildIfActive() {
  if (
    wasmReady &&
    projectContext.isCompilableLang() &&
    activeMode === "build" &&
    !debugSession.isDebugRunning() &&
    !(debugSession.isDebugActive() && inflightId !== 0)
  ) {
    execute("build", { download: false });
  }
}

function setCliOpen(open) {
  cliOpen = open;
  els.flagsbar.classList.toggle("hidden", !open);
  els.cliToggleBtn.setAttribute("aria-expanded", String(open));
  els.cliToggleBtn.classList.toggle("active", open);
  updateCliCountBadge();
}

function updateCliCountBadge() {
  const tokens = els.flagsInput.value.trim().split(/\s+/).filter(Boolean);
  const show = !cliOpen && tokens.length > 0;
  els.cliCount.textContent = String(tokens.length);
  els.cliCount.classList.toggle("hidden", !show);
}

function setStatus(kind, text) {
  els.statusPill.className = `badge badge-${kind}`;
  els.statusPill.textContent = text;
}

function setBusy(busy) {
  els.runBtn.disabled = !wasmReady || busy;
  els.debugBtn.disabled = !wasmReady || busy;
  els.downloadBtn.disabled = !wasmReady || busy;
  els.sharedRunBtn.disabled = !wasmReady || busy;
  els.dbgSharedStartBtn.disabled = !wasmReady || busy;
  els.stopBtn.classList.toggle("hidden", !busy);
  debugSession.updateDebugControls();
}

function hideSharedRunGate() {
  els.sharedRunGate.classList.add("hidden");
  els.dbgSharedGate.classList.add("hidden");
}

function clearRunOutput() {
  lastProgram = null;
  els.wasmDownloads.classList.add("hidden");
  lastStdout = "";
  lastStderr = "";
  els.stdoutPre.textContent = "";
  els.stderrPre.textContent = "";
  els.stderrSection.classList.add("hidden");
  els.runError.classList.add("hidden");
  els.runNote.classList.add("hidden");
  els.runDownload.classList.add("hidden");
  resetGfxStage();
}

function showSharedRunGate() {
  stopSuspendedGfxRun();
  clearRunOutput();
  els.runEmpty.classList.add("hidden");
  els.sharedRunGate.classList.remove("hidden");
  els.timingText.textContent = "";
  setStatus("warn", "shared \u00b7 review");
}

function showSharedDebugGate() {
  els.dbgSharedGate.classList.remove("hidden");
  els.timingText.textContent = "";
  setStatus("warn", "shared \u00b7 review");
}

function formatHexPreview(bytes, maxBytes = 256) {
  const len = Math.min(bytes.length, maxBytes);
  const lines = [];
  for (let off = 0; off < len; off += 16) {
    const addr = off.toString(16).padStart(6, "0");
    let hexLeft = "";
    let hexRight = "";
    let ascii = "";
    for (let j = 0; j < 16; j++) {
      if (off + j < len) {
        const b = bytes[off + j];
        const h = b.toString(16).padStart(2, "0") + " ";
        if (j < 8) hexLeft += h;
        else hexRight += h;
        ascii += b >= 0x20 && b <= 0x7e ? String.fromCharCode(b) : ".";
      } else if (j < 8) {
        hexLeft += "   ";
      } else {
        hexRight += "   ";
      }
    }
    lines.push(`${addr}  ${hexLeft} ${hexRight} |${ascii}|`);
  }
  if (bytes.length > maxBytes) {
    lines.push(`... (${bytes.length - maxBytes} more bytes)`);
  }
  return lines.join("\n");
}

function usageHintForBinary(bin) {
  const name = bin.name;
  if (bin.signed) {
    if (bin.target === "macos-aarch64") {
      return `codesign -dvvv --verify --strict ${name}`;
    }
    if (bin.target.startsWith("windows-")) {
      return `signtool verify /pa /v ${name}  # or Get-AuthenticodeSignature .\\${name}`;
    }
  }
  switch (bin.kind) {
    case "exe":
      return name.endsWith(".exe") ? `.\\${name}` : `chmod +x ${name} && ./${name}`;
    case "freestanding":
      return `chmod +x ${name} && ./${name}`;
    case "shared":
      if (name.endsWith(".so")) return `nm -D ${name}  # or dlopen("./${name}", RTLD_NOW)`;
      if (name.endsWith(".dylib")) return `otool -L ${name} && nm -gU ${name}`;
      return `dumpbin /exports ${name}`;
    case "macos-bundle":
      return `otool -hv ${name}  # Mach-O MH_BUNDLE (dlopen)`;
    case "obj":
      return `objdump -dr ${name}`;
    case "win-gui":
      return `.\\${name}  # PE32+ Windows GUI subsystem`;
    case "win-driver":
      return `dumpbin /headers ${name}  # PE32+ kernel driver (.sys)`;
    case "win-native":
      return `dumpbin /headers ${name}  # PE32+ NT native subsystem`;
    case "efi-app":
    case "efi-boot":
    case "efi-runtime":
    case "efi-rom":
      return bin.target === "windows-arm64"
        ? `qemu-system-aarch64 -bios AAVMF_CODE.fd ...  # AArch64 UEFI PE32+ image`
        : `qemu-system-x86_64 -bios OVMF.fd ...  # x86-64 UEFI PE32+ image`;
    default:
      return "";
  }
}

function flushStreamDom() {
  streamRaf = 0;
  if (lastStdout) {
    els.runEmpty.classList.add("hidden");
    els.stdoutPre.textContent = lastStdout;
  }
  if (lastStderr) {
    els.runEmpty.classList.add("hidden");
    els.stderrPre.textContent = lastStderr;
    els.stderrSection.classList.remove("hidden");
  }
}

function scheduleStreamDom() {
  if (!streamRaf) {
    streamRaf = requestAnimationFrame(flushStreamDom);
  }
}

function terminateWorker(reason = "WebAssembly worker restarted.", { preserveRunWaiters = false, preserveDebugWaiters = false } = {}) {
  clearTimeout(runTimeout);
  runTimeout = null;
  cancelGfxLoop();
  cancelDbgGfxLoop();
  debugSession.cancelPendingCallbacks();
  if (streamRaf) {
    cancelAnimationFrame(streamRaf);
    streamRaf = 0;
  }
  buildRenderSeq++;
  inflightId = 0;
  pendingDownload = false;
  debugSession.resetDebugState({ keepBreakpoints: true, notifyWorker: false, flushWaiters: false });
  assistant.abortAllWaiters(reason, { preserveRunWaiters, preserveDebugWaiters });
  if (worker) {
    worker.onmessage = null;
    worker.onerror = null;
    worker.terminate();
    worker = null;
  }
}

function showAbortMessage(statusKind, statusText, message) {
  setStatus(statusKind, statusText);
  if (activeMode === "run") {
    els.runError.textContent = message;
    els.runError.classList.remove("hidden");
    els.runEmpty.classList.add("hidden");
  } else if (activeMode === "debug") {
    debugSession.debugState.error = message;
    debugSession.renderDebugUI();
  } else if (activeMode === "build") {
    els.buildError.textContent = message;
    els.buildError.classList.remove("hidden");
    els.buildCard.classList.add("hidden");
    els.buildEmpty.classList.add("hidden");
  } else {
    flashNotice(message, statusKind === "err");
  }
}

const BADC_REPO_URL = "https://github.com/kromych/badc";

function parseBadcVersion(versionLine) {
  const raw = String(versionLine || "").trim();
  const label = raw.split("(")[0].trim() || raw || "badc";
  const gitMatch = raw.match(/\bgit\s+([0-9a-f]{7,40})\b/i);
  const commit = gitMatch ? gitMatch[1] : null;
  const url = commit ? `${BADC_REPO_URL}/commit/${commit}` : BADC_REPO_URL;
  return { label, commit, url, raw };
}

function renderVersionBadge(versionLine) {
  const info = parseBadcVersion(versionLine);
  els.versionBadge.textContent = info.label;
  els.versionBadge.href = info.url;
  els.versionBadge.title = info.raw;
  els.versionBadge.className = "badge badge-ok badge-link";

  if (els.aboutVersion) {
    els.aboutVersion.textContent = "";
    const link = document.createElement("a");
    link.href = info.url;
    link.target = "_blank";
    link.rel = "noopener noreferrer";
    link.textContent = info.label;
    link.title = info.raw;
    els.aboutVersion.appendChild(link);
  }
}

function spawnWorker({ autoRun = false, queuedRequest = null, preserveQueuedWaiters = false } = {}) {
  terminateWorker("WebAssembly worker restarted.", {
    preserveRunWaiters: preserveQueuedWaiters && Boolean(queuedRequest && queuedRequest.mode !== "debug"),
    preserveDebugWaiters: preserveQueuedWaiters && queuedRequest?.mode === "debug",
  });
  wasmReady = false;
  setBusy(false);
  if (!compiledWasmModule) {
    els.versionBadge.textContent = "loading wasm\u2026";
    els.versionBadge.removeAttribute("href");
    els.versionBadge.removeAttribute("title");
    els.versionBadge.className = "badge badge-muted badge-link";
  }

  pendingAfterReady = queuedRequest || (autoRun ? { boot: true } : null);

  const gen = ++workerGen;
  const w = new Worker(WORKER_URL, { type: "module" });
  worker = w;
  w.onmessage = (event) => {
    if (gen !== workerGen) return;
    handleWorkerMessage(event);
  };
  w.onerror = (err) => {
    if (gen !== workerGen) return;
    const msg = `WebAssembly trap: ${err.message || "execution aborted"}`;
    spawnWorker({ autoRun: false });
    showAbortMessage("err", "worker trap", msg);
  };

  try {
    w.postMessage({
      type: "init",
      wasmUrl: WASM_URL,
      module: compiledWasmModule,
    });
  } catch {
    compiledWasmModule = null;
    w.postMessage({ type: "init", wasmUrl: WASM_URL, module: null });
  }
}

function handleWorkerMessage(event) {
  const msg = event.data;

  if (msg.type === "ready") {
    if (msg.module && !compiledWasmModule) {
      compiledWasmModule = msg.module;
    }
    wasmReady = true;
    renderVersionBadge(msg.version);
    setBusy(false);

    const next = pendingAfterReady;
    pendingAfterReady = null;
    if (next) {
      if (next.boot) {
        if (projectContext.isCompilableLang()) {
          if (loadedFromShare && (activeMode === "debug" || (activeMode === "run" && !previewExampleId))) {
            if (activeMode === "run") showSharedRunGate();
            else showSharedDebugGate();
          } else if (activeMode !== "debug") {
            execute(activeMode, { download: false });
          }
        }
      } else {
        execute(next.mode, next.opts);
      }
    }
    return;
  }

  if (msg.type === "debug_stream") {
    if (msg.sessionId !== debugSession.debugState.sessionId) return;
    if (msg.fd === 1) debugSession.debugState.stdout += msg.text;
    else if (msg.fd === 2) debugSession.debugState.stderr += msg.text;
    debugSession.scheduleDebugStreamDom();
    return;
  }

  if (msg.type === "debug_gfx_frame") {
    if (msg.sessionId !== debugSession.debugState.sessionId) return;
    try {
      const r = ensureDbgGfxRenderer();
      if (r && els.dbgGfxCard) {
        els.dbgGfxCard.classList.remove("hidden");
        r.executeFrame(msg.cmdBuf);
        if (els.dbgGfxInfo) els.dbgGfxInfo.textContent = `${r.width}\u00d7${r.height}`;
      }
    } catch (err) {
      debugSession.debugState.stderr += `[playground debug gfx] ${err instanceof Error ? err.message : String(err)}\n`;
      debugSession.scheduleDebugStreamDom();
    }
    return;
  }

  if (msg.type === "gfx_frame") {
    if (msg.id !== inflightId) return;
    try {
      const r = ensureGfxRenderer();
      if (r && els.gfxStage) {
        els.gfxStage.classList.remove("hidden");
        els.runEmpty.classList.add("hidden");
        gfxState.visible = true;
        if (gfxState.input) gfxState.input.attach();
        const inp = gfxState.input;
        r.setFrameMeta(
          gfxState.elapsedSec,
          inp ? inp.mouseX : 0,
          inp ? inp.mouseY : 0,
          inp ? inp.mouseButtons : 0,
          inp ? inp.mouseWheel : 0
        );
        if (gfxState.pendingResize) {
          r.resize(gfxState.pendingResize.w, gfxState.pendingResize.h);
          gfxState.pendingResize = null;
        }
        r.executeFrame(msg.cmdBuf);
        const now = performance.now();
        if (gfxState.fpsStartMs === 0) gfxState.fpsStartMs = now;
        gfxState.fpsFrames++;
        const span = now - gfxState.fpsStartMs;
        if (span >= 500) {
          gfxState.fps = (gfxState.fpsFrames * 1000) / span;
          gfxState.fpsFrames = 0;
          gfxState.fpsStartMs = now;
        }
        updateGfxInfoText();
        updateGfxToolbar();
      }
    } catch (err) {
      lastStderr += `[playground gfx] ${err instanceof Error ? err.message : String(err)}\n`;
      scheduleStreamDom();
    }
    return;
  }

  if (msg.type === "wasm_program") {
    if (msg.id !== inflightId) return;
    lastProgram = {
      name: "program.wasm", kind: "exe", format: "WebAssembly", bytes: msg.binary,
      version: msg.version, target: msg.target, imports: msg.imports, inputs: buildInputs,
    };
    els.wasmDownloads.classList.remove("hidden");
    return;
  }

  if (msg.type === "run_suspended") {
    if (msg.id !== inflightId) return;
    clearTimeout(runTimeout);
    runTimeout = null;
    gfxState.suspendedId = msg.id;
    gfxState.suspendTag = msg.meta?.suspend_tag || 0;
    if (msg.meta && els.runNote.classList.contains("hidden")) showEngineNote(msg.meta);
    setStatus(gfxState.paused ? "warn" : "ok", gfxState.paused ? "paused" : "running");
    updateGfxToolbar();
    if (assistant.hasRunWaiters()) {
      assistant.notifyRunWaiters({
        ok: true,
        mode: msg.meta?.mode || activeMode,
        target: msg.meta?.target || els.targetSelect.value,
        binary_kind: msg.meta?.binary_kind || els.binarySelect.value,
        exit_code: null,
        suspended: true,
        gfx_used: true,
        stdout: lastStdout.slice(0, 8192),
        stderr: lastStderr.slice(0, 4096),
        error: null,
        diagnostics: (msg.meta?.diagnostics || []).slice(0, 40),
        binary_bytes: 0,
      });
    }
    if (gfxState.tickDue) sendGfxTick(performance.now());
    else scheduleGfxFrame();
    return;
  }

  if (msg.type === "debug_event") {
    debugSession.handleDebugEvent(msg);
    return;
  }

  if (msg.type === "debug_reply") {
    debugSession.handleDebugReply(msg);
    return;
  }

  if (msg.type === "stream") {
    if (msg.id !== inflightId) return;
    if (msg.fd === 1) lastStdout += msg.text;
    else if (msg.fd === 2) lastStderr += msg.text;
    scheduleStreamDom();
    return;
  }

  if (msg.type === "error") {
    if (msg.id && msg.id !== inflightId) return;
    clearTimeout(runTimeout);
    cancelGfxLoop();
    if (streamRaf) {
      cancelAnimationFrame(streamRaf);
      flushStreamDom();
    }
    inflightId = 0;
    pendingDownload = false;
    setBusy(false);
    if (!wasmReady) {
      els.versionBadge.textContent = "wasm load failed";
      els.versionBadge.removeAttribute("href");
      els.versionBadge.className = "badge badge-err";
    }
    showAbortMessage("err", "error", msg.message);
    assistant.notifyRunWaiters({
      ok: false,
      mode: activeMode,
      target: els.targetSelect.value,
      binary_kind: els.binarySelect.value,
      error: msg.message || "Worker error",
      diagnostics: [],
    });
    return;
  }

  if (msg.type === "result") {
    if (msg.id !== inflightId) return;
    clearTimeout(runTimeout);
    cancelGfxLoop();
    if (streamRaf) {
      cancelAnimationFrame(streamRaf);
      flushStreamDom();
    }
    const shouldDownload = pendingDownload;
    const resultRev = inflightRev;
    inflightId = 0;
    pendingDownload = false;
    setBusy(false);
    updateGfxToolbar();
    renderResult(msg.meta, msg.binary, shouldDownload, resultRev);
    assistant.notifyRunWaiters({
      ok: Boolean(msg.meta?.ok),
      mode: msg.meta?.mode || activeMode,
      target: msg.meta?.target || els.targetSelect.value,
      binary_kind: msg.meta?.binary_kind || els.binarySelect.value,
      exit_code: msg.meta?.exit_code ?? null,
      stdout: lastStdout.slice(0, 8192),
      stderr: lastStderr.slice(0, 4096),
      error: msg.meta?.error || null,
      diagnostics: (msg.meta?.diagnostics || []).slice(0, 40),
      binary_bytes: msg.binary ? msg.binary.length : 0,
      asm_excerpt: msg.meta?.asm ? String(msg.meta.asm).slice(0, 6000) : undefined,
      ssa_excerpt: msg.meta?.ssa ? String(msg.meta.ssa).slice(0, 6000) : undefined,
      pp_excerpt: msg.meta?.pp ? String(msg.meta.pp).slice(0, 4000) : undefined,
    });
  }
}

function renderResult(meta, binary, shouldDownload, resultRev = editorRev) {
  lastDiagnostics = meta.diagnostics || [];
  sourceView.renderDiagnostics(lastDiagnostics);
  sourceView.updateLineNumbers();

  const times = [];
  if (meta.compile_ms > 0) times.push(`compile ${meta.compile_ms.toFixed(1)} ms`);
  if (meta.run_ms > 0) times.push(`run ${meta.run_ms.toFixed(1)} ms`);
  els.timingText.textContent = times.join(" \u00b7 ");

  if (meta.mode === "build") {
    if (meta.ok && binary && binary.length > 0) {
      finalizeBuiltBinary(meta, binary, shouldDownload);
    } else {
      showAbortMessage("err", "build failed", meta.error || "Binary build failed");
    }
    return;
  }

  if (meta.mode && meta.mode !== activeMode) {
    selectMode(meta.mode, false, false);
  }

  if (meta.mode === "run") {
    els.runEmpty.classList.add("hidden");
    if (meta.stdout) {
      lastStdout += meta.stdout;
      els.stdoutPre.textContent = lastStdout;
    }
    if (meta.stderr) {
      lastStderr += meta.stderr;
      els.stderrPre.textContent = lastStderr;
      els.stderrSection.classList.remove("hidden");
    }
    if (meta.ok) {
      const code = meta.exit_code ?? 0;
      setStatus(code === 0 ? "ok" : "warn", `exit ${code}`);
      if (!lastStdout && !lastStderr && !gfxState.visible) els.stdoutPre.textContent = "(no output)";
    } else {
      setStatus("err", "failed");
      els.runError.textContent = meta.error || "Execution failed";
      els.runError.classList.remove("hidden");
    }
    showEngineNote(meta);
  } else if (meta.mode === "asm") {
    if (meta.ok) {
      lastAsmText = meta.asm || "";
      sourceView.showAsm(resultRev === editorRev ? meta.asm_line_map : null);
      const lines = lastAsmText ? lastAsmText.replace(/\n$/, "").split("\n").length : 0;
      setStatus("ok", `${meta.target} \u00b7 ${lines} lines`);
    } else {
      lastAsmText = "";
      sourceView.clearAsm(meta.error || "Compilation failed");
      setStatus("err", "compile error");
    }
  } else if (meta.mode === "ssa") {
    if (meta.ok) {
      lastSsaText = meta.ssa || "(no SSA functions emitted)";
      sourceView.showSsa(resultRev === editorRev ? meta.ssa_line_map : null);
      setStatus("ok", meta.target);
    } else {
      lastSsaText = "";
      sourceView.clearSsa(meta.error || "Compilation failed");
      setStatus("err", "compile error");
    }
  } else if (meta.mode === "pp") {
    if (meta.ok) {
      lastPpText = meta.pp || "";
      if (lastPpText.length <= 131072) {
        els.ppPre.innerHTML = highlightCode(
          lastPpText,
          activeLang === "asm" ? "asm" : activeLang === "fortran" ? "fortran" : "c",
          projectContext.currentProject().activeFile
        );
      } else {
        els.ppPre.textContent = lastPpText;
      }
      setStatus("ok", `${formatBytes(utf8ByteLength(lastPpText))}`);
    } else {
      lastPpText = "";
      els.ppPre.textContent = meta.error || "Preprocessing failed";
      setStatus("err", "preprocess error");
    }
  }
}

async function finalizeBuiltBinary(meta, rawBytes, shouldDownload) {
  const seq = ++buildRenderSeq;
  const inputs = buildInputs;
  const effectiveKind = meta.binary_kind || els.binarySelect.value;
  const sk = signingKindFor(meta.target, effectiveKind);
  let finalBytes = rawBytes;
  let signed = false;
  let signatureLabel = sk === "macho" ? "Ad-hoc (linker-signed)" : "Unsigned";

  if (sk && signMode !== "off" && globalThis.crypto?.subtle) {
    let identity = activeSigningIdentity();
    if (signMode === "self-signed" && !identity) {
      setStatus("muted", "generating key\u2026");
      identity = await ensureSelfSignedPair(false);
      if (seq !== buildRenderSeq) return;
    }
    if (!identity) {
      const msg =
        signMode === "existing"
          ? "Signing is set to Existing key, but no key is loaded. Click 'Load Cert & Key\u2026' or switch Sign to Off / Self-signed pair."
          : "Could not generate a self-signed key pair.";
      setStatus("warn", "no signing key");
      if (activeMode === "build") {
        els.buildError.textContent = msg;
        els.buildError.classList.remove("hidden");
        els.buildCard.classList.add("hidden");
        els.buildEmpty.classList.add("hidden");
      } else {
        flashNotice(msg, true);
      }
      if (shouldDownload && signMode === "existing") {
        openImportKeyDialog();
      }
      return;
    }

    try {
      setStatus("muted", "signing\u2026");
      const res = await signBinary(rawBytes, meta.target, effectiveKind, identity, meta.binary_name);
      if (seq !== buildRenderSeq) return;
      finalBytes = res.bytes;
      signatureLabel = res.summary;
      signed = true;
    } catch (err) {
      if (seq !== buildRenderSeq) return;
      const errMsg = `Signing failed: ${err instanceof Error ? err.message : String(err)}`;
      setStatus("err", "sign failed");
      if (activeMode === "build") {
        els.buildError.textContent = errMsg;
        els.buildError.classList.remove("hidden");
        els.buildCard.classList.add("hidden");
      } else {
        flashNotice(errMsg, true);
      }
      return;
    }
  }

  const displayFormat =
    signed && sk === "macho"
      ? meta.binary_format.replace(/,\s*ad-hoc signed/i, ", CMS signed")
      : meta.binary_format;

  setStatus("ok", `${signed ? "signed" : "built"} ${formatBytes(finalBytes.length)}`);
  lastBinary = {
    name: meta.binary_name,
    version: meta.version,
    inputs,
    format: displayFormat,
    kind: effectiveKind,
    bytes: finalBytes,
    target: meta.target,
    signed,
    signatureLabel,
    signing: signed ? signMode : sk === "macho" ? "ad-hoc" : "off",
    linkedUnits: Array.isArray(meta.linked_units) ? meta.linked_units : [],
    hexPreview: formatHexPreview(finalBytes, 256),
  };
  renderBuildCard(lastBinary);
  if (activeMode !== "build") showBinaryBanner(lastBinary);
  else els.binaryBanner.classList.add("hidden");
  if (shouldDownload) triggerDownload(lastBinary);
}

function renderBuildCard(bin) {
  els.buildError.classList.add("hidden");
  els.buildEmpty.classList.add("hidden");
  els.buildCardName.textContent = bin.name;
  els.buildCardFormat.textContent = bin.format;
  els.buildCardDownload.textContent = `\u21e9 Download ${bin.name}`;
  els.buildMetaTarget.textContent = bin.target;
  els.buildMetaKind.textContent = bin.kind;
  els.buildMetaSize.textContent = `${formatBytes(bin.bytes.length)} (${bin.bytes.length} B)`;
  if (bin.linkedUnits && bin.linkedUnits.length > 1) {
    els.buildMetaUnits.textContent = `${bin.linkedUnits.length} units: ${bin.linkedUnits.join(" + ")}`;
    els.buildMetaUnitsWrap.classList.remove("hidden");
  } else {
    els.buildMetaUnitsWrap.classList.add("hidden");
  }
  els.buildMetaSig.textContent = bin.signatureLabel || "Unsigned";
  els.buildMetaSig.classList.toggle("sig-signed", Boolean(bin.signed));
  els.buildMetaSha.textContent = "computing\u2026";
  els.buildMetaSha.title = "";
  const hint = usageHintForBinary(bin);
  if (hint) {
    els.buildCardHint.textContent = hint;
    els.buildCardHintWrap.classList.remove("hidden");
  } else {
    els.buildCardHintWrap.classList.add("hidden");
  }
  els.buildHexPre.textContent = bin.hexPreview;
  els.buildCard.classList.remove("hidden");

  const ref = bin;
  computeSha256Hex(bin.bytes).then((hex) => {
    if (lastBinary === ref) {
      els.buildMetaSha.textContent = hex ?? "(unavailable)";
      els.buildMetaSha.title = hex ?? "";
    }
  });
}

function jumpToLine(lineNo) {
  const lines = els.codeEditor.value.split("\n");
  const clamped = Math.max(1, Math.min(lineNo, lines.length));
  let offset = 0;
  for (let i = 0; i < clamped - 1; i++) offset += lines[i].length + 1;
  els.codeEditor.focus();
  els.codeEditor.setSelectionRange(offset, offset + lines[clamped - 1].length);
  els.codeEditor.scrollTop = Math.max(0, (clamped - 5) * editorMetrics().line);
  syncEditorScroll();
}

function updateCodeHighlight() {
  els.codeHighlight.innerHTML = highlightCode(els.codeEditor.value, activeLang, projectContext.currentProject().activeFile);
  syncEditorScroll();
}

function syncEditorScroll() {
  const top = els.codeEditor.scrollTop;
  const left = els.codeEditor.scrollLeft;
  els.lineNumbers.style.transform = `translate3d(0, ${-top}px, 0)`;
  els.editorLineBands.style.transform = `translate3d(0, ${-top}px, 0)`;
  els.codeHighlight.style.transform = `translate3d(${-left}px, ${-top}px, 0)`;
}

function setEditorSource(src, clearDiags = true) {
  projectContext.currentFile().content = src;
  els.codeEditor.value = src;
  if (clearDiags) {
    sourceView.invalidateAsmLineMap();
    lastDiagnostics = [];
    sourceView.renderDiagnostics([]);
  }
  updateSizeMeter();
  sourceView.updateLineNumbers();
  updateCodeHighlight();
}

function showBinaryBanner(bin) {
  els.binaryName.textContent = bin.name;
  const unitsSuffix =
    bin.linkedUnits && bin.linkedUnits.length > 1 ? ` \u00b7 ${bin.linkedUnits.length} units linked` : "";
  els.binaryMeta.textContent = `${formatBytes(bin.bytes.length)} \u00b7 ${bin.format}${unitsSuffix}`;
  const hint = usageHintForBinary(bin);
  if (hint) {
    els.binaryHint.textContent = hint;
    els.binaryHint.classList.remove("hidden");
  } else {
    els.binaryHint.classList.add("hidden");
  }
  els.binaryBanner.classList.remove("hidden");
}

function triggerDownload(bin) {
  downloadBlob(bin.name, bin.bytes, "application/octet-stream");
}

async function downloadBuildZip(bin) {
  if (!bin) return;
  try {
    const zip = await buildBinaryZip(bin);
    downloadBlob(`${bin.name}.zip`, zip, "application/zip");
  } catch (err) {
    flashNotice(`Could not export the build (${err.message})`, true);
  }
}

let examplePicker = null;
let lastTargetValue = "linux-x64";
let lastBinaryValue = "exe";

// What a run asks the worker for: the page's `?engine=` when it names an
// engine, else the setting.
function requestedEngine() {
  const named = new URLSearchParams(window.location.search).get("engine");
  return selectOffers(els.setRunEngine, named) ? named : settings.runEngine;
}

// The engine of a run, with the target a Wasm module was compiled for, whose
// types and predefined macros need not be the selected platform's.
function showEngineNote(meta) {
  let note = "";
  if (meta.engine === "wasm") {
    note = `Ran as ${meta.engine_target} (32-bit long and pointers), not as ${meta.target}.`;
    if (meta.keeps_files) note += " Files the program saves, such as saved games, last until it ends.";
  } else {
    const why = meta.engine_note ? `: ${meta.engine_note.split("\n")[0]}` : "";
    note = `Ran in badc's SSA interpreter for ${meta.target}${why}.`;
    if (els.optSelect.value === "O") note += " -O applies to WebAssembly runs, Assembly, SSA IR, and Download Binary.";
  }
  els.runNote.textContent = note;
  els.runNote.classList.toggle("hidden", !meta.ok);
}

function showDownload(label, received, total) {
  const done = Math.min(received, total);
  els.runDownload.classList.remove("hidden");
  els.runDownloadText.textContent =
    `Downloading ${label}: ${formatBytes(done)} of ${formatBytes(total)}, kept in this browser for later runs.`;
  els.runDownloadBar.max = total;
  els.runDownloadBar.value = done;
}

const dataFiles = new DataFiles(showDownload);

// Sends a run once the data its program reads is there. The time limit starts
// after the download, and a failed or stopped download ends the run.
async function sendRunWithData(request, data) {
  const { id, mode, target, binaryKind } = request;
  setStatus("muted", "loading data\u2026");
  let files;
  try {
    files = await dataFiles.load(data);
  } catch (err) {
    els.runDownload.classList.add("hidden");
    if (inflightId !== id) return;
    inflightId = 0;
    setBusy(false);
    const stopped = err.name === "AbortError";
    const error = stopped
      ? "The download was stopped; the program did not start."
      : `The program did not start: ${err.message}.`;
    showAbortMessage(stopped ? "warn" : "err", stopped ? "stopped" : "no data", error);
    assistant.notifyRunWaiters({ ok: false, mode, target, binary_kind: binaryKind, error, diagnostics: [] });
    return;
  }
  els.runDownload.classList.add("hidden");
  if (inflightId !== id) return;
  setStatus("muted", "running\u2026");
  armRunWatchdog(id, mode);
  worker.postMessage({ ...request, dataFiles: files });
}

function execute(mode, opts = {}) {
  if (mode === "debug") {
    debugSession.startDebugSession({ startAction: opts.startAction || null });
    return;
  }
  // Keep a paused/faulted debug session intact when inspecting passive tabs (Asm/SSA/-E/Binary).
  if (debugSession.isDebugActive() && (mode === "run" || debugSession.isDebugRunning())) {
    debugSession.resetDebugState({ keepBreakpoints: true, notifyWorker: true });
  }
  buildRenderSeq++;
  hideSharedRunGate();
  const proj = projectContext.currentProject();
  projectContext.currentFile().content = els.codeEditor.value;

  if (!projectContext.isCompilableLang()) {
    const label = LANGUAGES[activeLang]?.label || activeLang;
    showAbortMessage(
      "warn",
      "highlight only",
      proj.files.length > 1
        ? "Project has no compilable .c / .s / .S files. Add a .c or .s file to compile or link."
        : `badc compiles C and Asm; ${label} is currently syntax-highlight only. Switch Language to C or Asm to compile or run.`
    );
    return;
  }
  const totalBytes = projectTotalBytes(proj.files);
  if (totalBytes > MAX_PROJECT_BYTES) {
    debugSession.debugState.error = `Project source is ${totalBytes} B (limit: ${MAX_PROJECT_BYTES} B)`;
    setStatus("err", "too large");
    flashNotice(debugSession.debugState.error, true);
    debugSession.renderDebugUI();
    return;
  }

  const data = mode === "run" ? proj.data : null;
  if (data && !canRunWasm) {
    const error = "This program reads downloaded data, which only a WebAssembly run has, and this browser cannot suspend one: it has no WebAssembly.Suspending.";
    showAbortMessage("err", "cannot run", error);
    assistant.notifyRunWaiters({ ok: false, mode, target: els.targetSelect.value, binary_kind: els.binarySelect.value, error, diagnostics: [] });
    return;
  }

  // A suspended graphics run is idle between frames: drop it in place without respawning the worker.
  stopSuspendedGfxRun();
  // If the worker is stuck in a previous run, kill it and run the new request on a fresh worker.
  if (inflightId !== 0) {
    spawnWorker({ queuedRequest: { mode, opts } });
    return;
  }
  if (!wasmReady) {
    pendingAfterReady = { mode, opts };
    return;
  }
  if (debugSession.queueAfterStop(mode, opts)) return;

  const id = nextReqId++;
  inflightId = id;
  inflightRev = editorRev;
  pendingDownload = Boolean(opts.download);
  setBusy(true);
  setStatus("muted", mode === "run" ? "running\u2026" : mode === "build" ? "building\u2026" : "compiling\u2026");
  els.timingText.textContent = "";

  if (mode === "run") {
    clearRunOutput();
  } else if (mode === "build") {
    els.buildError.classList.add("hidden");
  }

  const request = {
    type: "run",
    id,
    mode,
    engine: data ? "wasm" : requestedEngine(),
    exportProgram: mode === "run",
    target: els.targetSelect.value,
    binaryKind: els.binarySelect.value,
    flags: projectContext.effectiveFlags(),
    source: projectContext.currentFile().content,
    activeFile: proj.activeFile,
    files: proj.files.map((f) => ({ name: f.name, content: f.content })),
  };
  // Keep the same inputs even if the editor changes while the worker runs.
  buildInputs = {
    files: request.files,
    activeFile: request.activeFile,
    flags: splitHeadAndProgArgs(request.flags).head,
    data: data?.map(({ path, sha256 }) => ({ path, sha256 })),
  };
  if (data) {
    sendRunWithData(request, data);
    return;
  }
  armRunWatchdog(id, mode);
  worker.postMessage(request);
}

function selectMode(mode, triggerRun = true, persist = true) {
  activeMode = VALID_MODES.has(mode) ? mode : "run";
  if (activeMode !== "debug") {
    if (pendingAfterReady?.mode === "debug") pendingAfterReady = null;
    debugSession.cancelQueuedRun("debug");
  }
  els.outputSelect.value = activeMode;
  for (const tab of els.tabs) {
    const isAct = tab.dataset.mode === activeMode;
    tab.classList.toggle("active", isAct);
    tab.setAttribute("aria-selected", String(isAct));
  }
  els.runView.classList.toggle("hidden", activeMode !== "run");
  els.debugView.classList.toggle("hidden", activeMode !== "debug");
  els.asmView.classList.toggle("hidden", activeMode !== "asm");
  els.ssaView.classList.toggle("hidden", activeMode !== "ssa");
  els.ppView.classList.toggle("hidden", activeMode !== "pp");
  els.buildView.classList.toggle("hidden", activeMode !== "build");
  els.asmHexWrap.classList.toggle("hidden", activeMode !== "asm");
  els.asmNopWrap.classList.toggle("hidden", activeMode !== "asm");
  els.asmColorWrap.classList.toggle("hidden", activeMode !== "asm" && activeMode !== "ssa");
  if (activeMode !== "run" && activeMode !== "debug") {
    hideSharedRunGate();
  }
  if (activeMode !== "asm" && activeMode !== "ssa") {
    sourceView.resetTracking();
  }
  if (activeMode === "build") els.binaryBanner.classList.add("hidden");
  els.downloadBtn.classList.toggle("hidden", activeMode === "build");
  els.debugBtn.classList.toggle("hidden", activeMode === "debug");

  debugSession.updateRunButtonLabel();
  if (activeMode !== "debug") {
    els.runBtn.disabled = !wasmReady || inflightId !== 0;
    sourceView.renderEditorLineBands();
    sourceView.updateLineNumbers();
  }

  if (activeMode === "debug") {
    debugSession.renderDebugUI();
    if (debugSession.debugState.status === "paused") {
      setStatus("warn", `paused (${debugSession.debugState.reason})`);
    } else if (debugSession.debugState.status === "faulted") {
      setStatus("err", "fault");
    } else if (debugSession.debugState.status === "exited") {
      setStatus(debugSession.debugState.exitCode === 0 ? "ok" : "warn", `exit ${debugSession.debugState.exitCode}`);
    } else if (loadedFromShare && projectContext.isCompilableLang() && !debugSession.isDebugActive()) {
      showSharedDebugGate();
    }
  }

  if (persist) saveState();
  if (triggerRun && wasmReady && projectContext.isCompilableLang()) {
    if (activeMode === "debug") {
      if (!debugSession.isDebugActive() && !loadedFromShare) {
        debugSession.startDebugSession();
      }
    } else {
      execute(activeMode, { download: false });
    }
  }
}

function updateSizeMeter() {
  const proj = projectContext.currentProject();
  const bytes = projectTotalBytes(proj.files);
  const most = projectContext.maxProjectBytes(proj);
  els.sizeMeter.textContent = `${bytes} / ${most} B`;
  els.sizeMeter.classList.toggle("warn", bytes >= most * 0.875 && bytes < most);
  els.sizeMeter.classList.toggle("full", bytes >= most);
  if (proj.files.length > MAX_SAVED_FILES) {
    els.sizeMeter.title = `Total size of ${proj.files.length} files (max ${most} B)`;
  } else if (proj.files.length > 1) {
    const breakdown = proj.files.map((f) => `${f.name}: ${fileBytes(f)} B`).join(" \u00b7 ");
    els.sizeMeter.title = `Total project size (max ${most} B): ${breakdown}`;
  } else {
    els.sizeMeter.title = `Maximum source size is ${most} UTF-8 bytes (${most / 1024} KiB)`;
  }
}

function parseSubsystemToken(val) {
  const map = {
    console: "exe",
    cui: "exe",
    windows: "win-gui",
    gui: "win-gui",
    native: "win-native",
    nt: "win-native",
    driver: "win-driver",
    efi_application: "efi-app",
    efi_app: "efi-app",
    efi_boot_service_driver: "efi-boot",
    efi_boot: "efi-boot",
    efi_runtime_driver: "efi-runtime",
    efi_runtime: "efi-runtime",
    efi_rom: "efi-rom",
  };
  const key = val.trim().toLowerCase().replace(/-/g, "_");
  return Object.hasOwn(map, key) ? map[key] : null;
}

function splitFlagTokens() {
  const all = els.flagsInput.value.trim().split(/\s+/).filter(Boolean);
  const dash = all.indexOf("--");
  return dash >= 0 ? { head: all.slice(0, dash), tail: all.slice(dash) } : { head: all, tail: [] };
}

function syncControlsFromFlags() {
  const { head: tokens } = splitFlagTokens();
  const set = new Set(tokens);
  for (const chip of els.chips) {
    chip.classList.toggle("active", set.has(chip.dataset.flag));
  }

  let opt = "O0";
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    if (tok === "-D" || tok === "-U" || tok === "--entry" || tok === "-e" || tok === "-x" || tok === "--explain") {
      i++;
    } else if (/^-O(?:[123sz])?$/.test(tok)) opt = "O";
    else if (tok === "-O0") opt = "O0";
    else if (tok.startsWith("--target=")) {
      const t = tok.slice("--target=".length);
      if (Object.hasOwn(TARGET_META, t)) els.targetSelect.value = t;
    } else if (tok === "--target" && i + 1 < tokens.length) {
      const t = tokens[++i];
      if (Object.hasOwn(TARGET_META, t)) els.targetSelect.value = t;
    } else if (tok === "--shared" || tok === "-shared" || tok === "-dynamiclib") {
      els.binarySelect.value = "shared";
    } else if (tok === "-bundle") {
      els.binarySelect.value = "macos-bundle";
    } else if (tok === "-c") {
      els.binarySelect.value = "obj";
    } else if (tok === "--freestanding") {
      els.binarySelect.value = "freestanding";
    } else if (tok === "-mwindows") {
      els.binarySelect.value = "win-gui";
    } else if (tok === "-mconsole") {
      els.binarySelect.value = "exe";
    } else if (tok.startsWith("--subsystem=")) {
      const k = parseSubsystemToken(tok.slice("--subsystem=".length));
      if (k) els.binarySelect.value = k;
    } else if (tok === "--subsystem" && i + 1 < tokens.length) {
      const k = parseSubsystemToken(tokens[++i]);
      if (k) els.binarySelect.value = k;
    }
  }
  els.optSelect.value = opt;
  lastTargetValue = els.targetSelect.value;
  lastBinaryValue = els.binarySelect.value;
  updateBinaryDropdownLabels();
  updateCliCountBadge();
}

function stripFlags(predicate) {
  const { head, tail } = splitFlagTokens();
  const out = [];
  for (let i = 0; i < head.length; i++) {
    const skip = predicate(head[i]);
    if (skip === 2) i++;
    else if (!skip) out.push(head[i]);
  }
  els.flagsInput.value = [...out, ...tail].join(" ");
}

function stripBinaryKindFlagsFromInput() {
  stripFlags((tok) => {
    if (tok === "--subsystem") return 2;
    if (
      tok === "-c" ||
      tok === "--shared" ||
      tok === "-shared" ||
      tok === "-dynamiclib" ||
      tok === "-bundle" ||
      tok === "--freestanding" ||
      tok === "-mwindows" ||
      tok === "-mconsole" ||
      tok.startsWith("--subsystem=")
    ) {
      return 1;
    }
    return 0;
  });
}

function stripTargetFlagsFromInput() {
  stripFlags((tok) => (tok === "--target" ? 2 : tok.startsWith("--target=") ? 1 : 0));
}

function hasLinkHash(hash) {
  return hasShareHash(hash) || hasExampleHash(hash);
}

function clearShareHash() {
  if (hasLinkHash(window.location.hash)) {
    history.replaceState(null, "", window.location.pathname + window.location.search);
  }
}

// Puts the link to the example that the open project holds unchanged in the
// address. The entry names a saved project, which a reload opens again.
function showExampleLink(exampleId, lang) {
  const savedId = loadedFromShare ? null : projectContext.currentProject().id;
  history.replaceState({ savedId }, "", encodeExampleHash({ exampleId, lang }));
}

// At the start of the page: when the address has the link that the page put
// there for the active project, opens the project, and not the link beside it.
async function openLinkedProject() {
  const { activeProjectId } = projectStore;
  if (!activeProjectId || history.state?.savedId !== activeProjectId) return false;
  const link = await decodeExampleHash(window.location.hash);
  const proj = projectContext.currentProject();
  loadProjectIntoUI(proj, { triggerRun: false, persist: false });
  const isExample = link?.ok && link.state.files.length === proj.files.length &&
    link.state.files.every((f, i) => f.name === proj.files[i].name && f.content === proj.files[i].content);
  if (!isExample) {
    // Another tab has changed the project.
    clearShareHash();
    return true;
  }
  setLoadedExample(link.state.exampleId, proj, link.state.files);
  examplePicker?.setValue(link.state.exampleId);
  return true;
}

// A project shown beside the saved ones; `data` is what its example downloads.
function makePreviewProject({ base, data, ...fields }) {
  return { ...makeDefaultProject({ ...fields, id: "__shared__" }), base, data };
}

function leaveSharePreview() {
  loadedFromShare = false;
  sharedPreviewProject = null;
  previewExampleId = null;
  hideSharedRunGate();
  if (els.statusPill.textContent === "shared \u00b7 review") {
    setStatus("muted", "ready");
  }
  if (activeMode === "run" && !lastStdout && !lastStderr && els.runError.classList.contains("hidden")) {
    els.runEmpty.classList.remove("hidden");
  }
  els.shareBar.classList.add("hidden");
  els.shareSaveProjectBtn.classList.add("hidden");
  clearShareHash();
}

function uniqueProjectName(baseName, excludeId = null) {
  return uniqueProjectNameInList(projectStore.projects, baseName, excludeId);
}

function adoptSharedPreviewAsProject(preferredName = "Shared Snippet") {
  if (!loadedFromShare || !sharedPreviewProject) return false;
  if (projectStore.projects.length >= MAX_PROJECTS) {
    flashNotice(`Cannot save edits. Delete a project to make room (limit ${MAX_PROJECTS}).`, true);
    return false;
  }
  const name = uniqueProjectName(preferredName);
  const savedCopy = makeDefaultProject({ ...sharedPreviewProject, id: undefined, name });
  if (sharedPreviewProject.base) {
    savedCopy.base = sharedPreviewProject.base;
    savedCopy.data = sharedPreviewProject.data;
  }
  if (loadedExample?.project === sharedPreviewProject) loadedExample.project = savedCopy;
  projectStore.projects.unshift(savedCopy);
  projectStore.activeProjectId = savedCopy.id;
  leaveSharePreview();
  renderProjectSelect();
  renderExampleBar();
  if (!noticeTimer) els.editorNotice.textContent = projectContext.defaultEditorNotice();
  return saveState();
}

function markUserChange() {
  els.shareBar.classList.add("hidden");
  examplePicker?.setValue("");
  if (loadedFromShare) {
    adoptSharedPreviewAsProject(sharedPreviewProject?.name || "Shared Snippet");
  } else {
    clearShareHash();
  }
}

function syncCurrentProjectFromUI() {
  const proj = projectContext.currentProject();
  projectContext.currentFile().content = els.codeEditor.value;
  proj.flags = els.flagsInput.value;
  proj.target = els.targetSelect.value;
  proj.binaryKind = els.binarySelect.value;
  // A debug session is not saved: a project keeps the mode it had before.
  proj.mode = activeMode !== "debug" ? normalizeProjectMode(activeMode) : normalizeProjectMode(proj.mode);
  proj.lang = activeLang;
  proj.updatedAt = Date.now();
}

function saveState() {
  clearTimeout(saveTimer);
  saveTimer = null;
  if (loadedFromShare) return;
  syncCurrentProjectFromUI();
  projectStore.cliOpen = cliOpen;
  const res = saveProjectStore(projectStore);
  if (!res.ok) {
    flashNotice(`Could not save to localStorage (${res.error})`, true);
  }
  assistant.schedulePush();
  return res.ok;
}

function scheduleSaveState() {
  if (loadedFromShare) return;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => {
    saveTimer = null;
    saveState();
  }, 250);
}

function renderProjectSelect() {
  els.projectSelect.innerHTML = "";
  if (loadedFromShare && sharedPreviewProject) {
    const opt = document.createElement("option");
    opt.value = "__shared__";
    opt.textContent = "Shared snippet (unsaved)";
    opt.selected = true;
    els.projectSelect.appendChild(opt);
  }
  for (const proj of projectStore.projects) {
    const opt = document.createElement("option");
    opt.value = proj.id;
    const suffix = proj.files.length > 1 ? ` (${proj.files.length} files)` : "";
    opt.textContent = `${proj.name}${suffix}`;
    if (!loadedFromShare && proj.id === projectStore.activeProjectId) {
      opt.selected = true;
    }
    els.projectSelect.appendChild(opt);
  }
  els.projectDeleteBtn.disabled = loadedFromShare || projectStore.projects.length <= 1;
  els.projectRenameBtn.disabled = loadedFromShare;
}

// What the file tabs were built for: they are built anew when the files or the
// lock change, and only marked when another file is opened.
let fileTabsKey = "";

// Marks the open file's tab, the one Tab reaches (the arrow keys move along
// the others), and brings it into view.
function markActiveFileTab() {
  const { activeFile } = projectContext.currentProject();
  for (const tab of els.fileTabs.children) {
    const isActive = tab.dataset.file === activeFile;
    tab.classList.toggle("active", isActive);
    tab.setAttribute("aria-selected", String(isActive));
    tab.tabIndex = isActive ? 0 : -1;
    const close = tab.querySelector(".file-tab-close");
    if (close) close.tabIndex = tab.tabIndex;
    if (isActive) revealFileTab(tab);
  }
}

// Scrolls the strip, and not the page, until `tab` shows beside the first
// tab, which stays at the left.
function revealFileTab(tab) {
  const strip = els.fileTabs;
  const first = strip.firstElementChild;
  if (tab === first) return;
  const left = tab.offsetLeft - first.offsetWidth;
  const right = tab.offsetLeft + tab.offsetWidth - strip.clientWidth;
  if (strip.scrollLeft > left) strip.scrollLeft = left;
  else if (strip.scrollLeft < right) strip.scrollLeft = right;
}

function moveAlongFileTabs(tab, key) {
  const tabs = els.fileTabs.children;
  const at = Array.prototype.indexOf.call(tabs, tab);
  const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: tabs.length - 1 }[key];
  if (to === undefined) return false;
  const next = tabs[to];
  if (next) {
    next.focus({ preventScroll: true });
    revealFileTab(next);
  }
  return true;
}

function renderFileTabs() {
  const proj = projectContext.currentProject();
  const dbgActive = debugSession.isDebugActive();
  const canClose = proj.files.length > 1 && !dbgActive;
  const key = [dbgActive, ...proj.files.map((f) => f.name)].join("\n");
  const most = projectContext.maxProjectFiles(proj);
  els.addFileBtn.disabled = dbgActive || proj.files.length >= most;
  els.addFileBtn.title = dbgActive
    ? "Stop debugging to add files"
    : "Add a file (.c, .h, .s, .S) to compile or #include";
  if (key === fileTabsKey) {
    markActiveFileTab();
    return;
  }
  fileTabsKey = key;
  const tabs = document.createDocumentFragment();

  for (const file of proj.files) {
    const tab = document.createElement("div");
    tab.className = "file-tab";
    tab.dataset.file = file.name;
    tab.setAttribute("role", "tab");
    tab.title = dbgActive
      ? `${file.name} -- stop debugging to rename`
      : `${file.name} \u2014 double-click to rename`;

    const nameSpan = document.createElement("span");
    nameSpan.className = "file-tab-name";
    nameSpan.textContent = file.name;
    tab.appendChild(nameSpan);

    tab.addEventListener("click", (e) => {
      if (e.target.closest(".file-tab-close") || e.target.closest(".file-tab-rename")) return;
      if (file.name !== projectContext.currentProject().activeFile) {
        switchToFile(file.name, true);
      }
    });
    tab.addEventListener("keydown", (e) => {
      if ((e.key === "Enter" || e.key === " ") && !e.target.closest("input")) {
        e.preventDefault();
        if (file.name !== projectContext.currentProject().activeFile) switchToFile(file.name, true);
      } else if (e.target === tab && moveAlongFileTabs(tab, e.key)) {
        e.preventDefault();
      }
    });
    tab.addEventListener("dblclick", (e) => {
      if (e.target.closest(".file-tab-close") || e.target.closest(".file-tab-rename")) return;
      e.stopPropagation();
      if (debugSession.isDebugActive()) {
        debugSession.notifyReadonlyEditor();
        return;
      }
      startInlineFileRename(tab, file.name);
    });

    if (canClose) {
      const closeBtn = document.createElement("button");
      closeBtn.type = "button";
      closeBtn.className = "file-tab-close";
      closeBtn.setAttribute("aria-label", `Remove ${file.name}`);
      closeBtn.title = `Remove ${file.name}`;
      closeBtn.textContent = "\u00d7";
      closeBtn.addEventListener("click", (e) => {
        e.stopPropagation();
        removeFileFromProject(file.name);
      });
      tab.appendChild(closeBtn);
    }

    tabs.appendChild(tab);
  }
  els.fileTabs.replaceChildren(tabs);
  els.fileTabs.scrollLeft = 0;
  markActiveFileTab();
}

function startInlineFileRename(tabEl, oldName) {
  fileTabsKey = ""; // the tab holds an input until the tabs are built anew
  if (debugSession.isDebugActive()) {
    debugSession.notifyReadonlyEditor();
    return;
  }
  closeNewFileForm();
  const nameSpan = tabEl.querySelector(".file-tab-name");
  if (!nameSpan || tabEl.querySelector(".file-tab-rename")) return;
  const input = document.createElement("input");
  input.type = "text";
  input.className = "file-tab-rename";
  input.value = oldName;
  input.maxLength = MAX_FILENAME_LEN;
  input.spellcheck = false;
  input.setAttribute("aria-label", `Rename ${oldName}`);
  nameSpan.replaceWith(input);
  input.focus();
  input.select();

  let done = false;
  const finish = (commit) => {
    if (done) return;
    done = true;
    if (!commit) {
      renderFileTabs();
      return;
    }
    const clean = sanitizeFilename(input.value);
    if (!clean) {
      flashNotice("Invalid filename (use letters, digits, ., _, -, /)", true);
      renderFileTabs();
      return;
    }
    if (clean === oldName) {
      renderFileTabs();
      return;
    }
    const proj = projectContext.currentProject();
    if (proj.files.some((f) => f.name.toLowerCase() === clean.toLowerCase() && f.name !== oldName)) {
      flashNotice(`File "${clean}" already exists in this project`, true);
      renderFileTabs();
      return;
    }
    markUserChange();
    const curProj = projectContext.currentProject();
    const entry = curProj.files.find((f) => f.name === oldName);
    if (!entry) {
      renderFileTabs();
      return;
    }
    entry.name = clean;
    if (debugSession.breakpoints.has(oldName)) {
      const moved = debugSession.breakpoints.get(oldName);
      debugSession.breakpoints.delete(oldName);
      debugSession.breakpoints.set(clean, moved);
    }
    for (const k of Array.from(debugSession.debugState.resolvedBps.keys())) {
      if (k.startsWith(`${oldName}:`)) debugSession.debugState.resolvedBps.delete(k);
    }
    if (curProj.activeFile === oldName) {
      curProj.activeFile = clean;
      setLang(langForFilename(clean, activeLang));
      updateCodeHighlight();
    }
    sourceView.invalidateAsmLineMap();
    lastDiagnostics = [];
    sourceView.renderDiagnostics([]);
    debugSession.renderDebugUI();
    renderFileTabs();
    renderProjectSelect();
    updateSizeMeter();
    saveState();
    if (wasmReady && projectContext.isCompilableLang() && activeMode !== "run" && activeMode !== "debug") {
      execute(activeMode, { download: false });
    }
  };

  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      finish(true);
    } else if (e.key === "Escape") {
      e.preventDefault();
      finish(false);
    }
  });
  input.addEventListener("blur", () => finish(true));
}

function switchToFile(filename, persist = true) {
  const proj = projectContext.currentProject();
  const prev = projectContext.currentFile();
  prev.content = els.codeEditor.value;
  const next = proj.files.find((f) => f.name === filename);
  if (!next) return;
  proj.activeFile = next.name;
  setLang(langForFilename(next.name, activeLang));
  els.codeEditor.value = next.content;
  els.codeEditor.scrollTop = 0;
  els.codeEditor.scrollLeft = 0;
  updateSizeMeter();
  sourceView.refreshGutter();
  updateCodeHighlight();
  renderFileTabs();
  if (persist) saveState();
  if (
    activeMode === "pp" &&
    wasmReady &&
    projectContext.isCompilableLang() &&
    !debugSession.isDebugRunning() &&
    !(debugSession.isDebugActive() && inflightId !== 0)
  ) {
    execute("pp", { download: false });
  }
}

function defaultNewFilenameForLang(lang) {
  switch (lang) {
    case "zig":
      return "helper.zig";
    case "c3":
      return "helper.c3";
    case "hare":
      return "helper.ha";
    case "modula2":
      return "Helper.mod";
    case "fortran":
      return "helper.f90";
    case "rust":
      return "helper.rs";
    case "asm":
      return "helper.s";
    default:
      return "helper.c";
  }
}

function addFileToProject(rawName) {
  if (debugSession.isDebugActive()) {
    debugSession.notifyReadonlyEditor();
    return false;
  }
  const clean = sanitizeFilename(rawName);
  if (!clean) {
    flashNotice("Invalid filename (use letters, digits, ., _, -, /; no '..')", true);
    return false;
  }
  const checkProj = projectContext.currentProject();
  if (checkProj.files.length >= projectContext.maxProjectFiles(checkProj)) {
    flashNotice(`Maximum of ${projectContext.maxProjectFiles(checkProj)} files per project reached`, true);
    return false;
  }
  if (checkProj.files.some((f) => f.name.toLowerCase() === clean.toLowerCase())) {
    flashNotice(`File "${clean}" already exists in this project`, true);
    return false;
  }
  markUserChange();
  const proj = projectContext.currentProject();
  projectContext.currentFile().content = els.codeEditor.value;
  let initial = defaultContentForNewFile(clean, proj.files);
  const remain = projectContext.maxFileBytes(proj, clean);
  if (utf8ByteLength(initial) > remain) initial = "";
  proj.files.push({ name: clean, content: initial });
  proj.activeFile = clean;
  setLang(langForFilename(clean, activeLang));
  els.codeEditor.value = initial;
  els.codeEditor.scrollTop = 0;
  els.codeEditor.scrollLeft = 0;
  sourceView.invalidateAsmLineMap();
  updateSizeMeter();
  sourceView.updateLineNumbers();
  updateCodeHighlight();
  renderFileTabs();
  renderProjectSelect();
  saveState();
  els.codeEditor.focus();
  return true;
}

function removeFileFromProject(filename) {
  if (debugSession.isDebugActive()) {
    debugSession.notifyReadonlyEditor();
    return;
  }
  const checkProj = projectContext.currentProject();
  if (checkProj.files.length <= 1) return;
  markUserChange();
  const proj = projectContext.currentProject();
  projectContext.currentFile().content = els.codeEditor.value;
  const idx = proj.files.findIndex((f) => f.name === filename);
  if (idx < 0) return;
  proj.files.splice(idx, 1);
  debugSession.breakpoints.delete(filename);
  if (proj.activeFile === filename) {
    const nextFile = proj.files[Math.max(0, idx - 1)];
    proj.activeFile = nextFile.name;
    setLang(langForFilename(nextFile.name, activeLang));
    els.codeEditor.value = nextFile.content;
    els.codeEditor.scrollTop = 0;
    els.codeEditor.scrollLeft = 0;
  } else if (!noticeTimer) {
    els.editorNotice.textContent = projectContext.defaultEditorNotice();
  }
  sourceView.invalidateAsmLineMap();
  lastDiagnostics = [];
  sourceView.renderDiagnostics([]);
  updateSizeMeter();
  debugSession.renderDebugUI();
  updateCodeHighlight();
  renderFileTabs();
  renderProjectSelect();
  saveState();
  if (wasmReady && projectContext.isCompilableLang() && activeMode !== "run" && activeMode !== "debug") {
    execute(activeMode, { download: false });
  }
}

function loadProjectIntoUI(proj, { triggerRun = false, persist = false } = {}) {
  projectLoads++;
  if (!proj.data) dataFiles.cancel();
  clearNotice();
  closeProjectNameForm();
  closeNewFileForm();
  hideSharedRunGate();
  if (pendingAfterReady && !pendingAfterReady.boot) pendingAfterReady = null;
  debugSession.cancelQueuedRun();
  debugSession.resetDebugState({ keepBreakpoints: false, notifyWorker: true });
  examplePicker?.setValue("");
  const active = proj.files.find((f) => f.name === proj.activeFile) || proj.files[0];
  proj.activeFile = active.name;
  const lang = langForFilename(active.name, proj.lang || "c");
  els.targetSelect.value = Object.hasOwn(TARGET_META, proj.target) ? proj.target : "linux-x64";
  const kind =
    Object.hasOwn(BINARY_KINDS, proj.binaryKind) && isKindCompatible(proj.binaryKind, els.targetSelect.value)
      ? proj.binaryKind
      : "exe";
  els.binarySelect.value = kind;
  els.flagsInput.value = typeof proj.flags === "string" ? proj.flags : "-O -Wall";
  setLang(lang);
  els.codeEditor.scrollTop = 0;
  els.codeEditor.scrollLeft = 0;
  setEditorSource(active.content, true);
  syncControlsFromFlags();
  renderProjectSelect();
  renderFileTabs();
  if (proj.base) setLoadedExample(proj.base.id, proj, proj.base.files);
  else renderExampleBar();
  const rawMode = !loadedFromShare && proj.mode === "debug" ? "run" : proj.mode || "run";
  const bootMode =
    projectContext.projectHasAsmUnits() && (rawMode === "run" || rawMode === "debug")
      ? "build"
      : rawMode;
  selectMode(bootMode, triggerRun, persist);
}

function maybeSwapStarterForSelection() {
  const proj = projectContext.currentProject();
  if (proj.files.length !== 1 || !isStarterSource(els.codeEditor.value)) return;
  if (activeLang !== "asm" && activeLang !== "c") return;
  const nextKind = els.binarySelect.value;
  const nextTarget = els.targetSelect.value;
  const nextSrc =
    activeLang === "asm" ? getAsmStarter(nextTarget) : getStarter(nextKind, nextTarget);
  debugSession.breakpoints.clear();
  debugSession.debugState.resolvedBps.clear();
  setEditorSource(nextSrc);
  debugSession.renderDebugUI();
  if (activeLang === "c" && nextKind !== "exe" && (activeMode === "run" || activeMode === "debug")) {
    selectMode("build", false, false);
  }
}

function initExamples() {
  examplePicker = createExamplePicker({
    rootEl: els.examplePicker,
    triggerEl: els.exampleSelect,
    triggerTextEl: els.exampleTriggerText,
    menuEl: els.exampleMenu,
    tree: buildExampleTree(EXAMPLES),
    getLanguagesLabel: (ex) => exampleLanguages(ex).map((l) => LANGUAGES[l].label).join(", "),
    onCopyLink: copyExampleLink,
    onSelect: async (nextEx) => {
      if (!nextEx) return;
      if (debugSession.isDebugActive()) {
        const ok = await debugSession.confirmEndDebugSession(
          "Loading an example will end your active debug session and replace the current project.",
          "End & Load"
        );
        if (!ok) return;
      }
      loadExample(nextEx, true);
    },
  });
}

// Load the example in `lang`, or in the first language it comes in when it
// has no version in `lang`. False when its source could not be loaded, or
// another project was opened meanwhile: the current project stays.
async function loadExample(id, autoRun = true, lang = activeLang) {
  clearNotice();
  const load = ++projectLoads;
  const ex = EXAMPLES.find((e) => e.id === id) || EXAMPLES[0];
  const target = ex.target || "linux-x64";
  let variant = exampleVariant(ex, lang, target);
  if (!variant) {
    const own = exampleLanguages(ex).find((l) => exampleVariant(ex, l, target));
    variant = exampleVariant(ex, own, target);
  }
  if (!variant.files) {
    flashNotice(`Loading ${ex.name}\u2026`);
    try {
      variant = await loadExampleVariant(ex, variant.lang, target);
    } catch (err) {
      if (load === projectLoads) {
        setLang(activeLang);
        examplePicker?.setValue(unchangedExample()?.id ?? "");
        flashNotice(`Could not load ${ex.name} (${err.message})`, true);
      }
      return false;
    }
    if (load !== projectLoads) return false;
  }
  dataFiles.cancel();
  openExample(ex, variant, target, autoRun);
  if (variant.lang !== lang) {
    flashNotice(`${ex.name} has no ${LANGUAGES[lang].label} version; showing ${LANGUAGES[variant.lang].label}`);
  }
  return true;
}

function openExample(ex, variant, target, autoRun) {
  closeProjectNameForm();
  closeNewFileForm();
  if (projectContext.needsExampleBase({ files: variant.files, data: ex.data })) {
    openExamplePreview(ex, variant, target, autoRun);
    return;
  }
  debugSession.resetDebugState({ keepBreakpoints: false, notifyWorker: true });
  const nextFiles = variant.files.map((f) => ({ name: f.name, content: f.content }));
  // Keep the edited example, its data and its version together.
  if (projectContext.currentProject().base) {
    if (projectStore.projects.length >= MAX_PROJECTS) {
      flashNotice(`Maximum of ${MAX_PROJECTS} saved projects reached`, true);
      return;
    }
    if (!loadedFromShare) saveState();
    leaveSharePreview();
    const fresh = makeDefaultProject({ name: uniqueProjectName(ex.name), files: nextFiles });
    projectStore.projects.unshift(fresh);
    projectStore.activeProjectId = fresh.id;
  }
  markUserChange();
  const proj = projectContext.currentProject();
  proj.files = nextFiles;
  proj.activeFile = nextFiles[0].name;
  setLoadedExample(ex.id, proj, nextFiles);
  showExampleLink(ex.id, variant.lang);
  els.flagsInput.value = variant.flags;
  examplePicker?.setValue(ex.id);
  els.targetSelect.value = target;
  els.binarySelect.value = variant.binaryKind;
  setLang(variant.lang);
  setEditorSource(nextFiles[0].content, true);
  syncControlsFromFlags();
  renderFileTabs();
  renderProjectSelect();
  selectMode(variant.mode, autoRun);
}

// A large example opens beside the saved projects until the first edit.
function openExamplePreview(ex, variant, target, autoRun) {
  if (loadedFromShare) leaveSharePreview();
  else saveState();
  const { lang, mode, binaryKind, flags } = variant;
  loadedFromShare = true;
  previewExampleId = ex.id;
  sharedPreviewProject = makePreviewProject({
    name: ex.name, files: variant.files, target, binaryKind, mode, flags, lang, data: ex.data,
    base: exampleBase(ex, variant, target),
  });
  showExampleLink(ex.id, lang);
  loadProjectIntoUI(sharedPreviewProject, { triggerRun: autoRun, persist: false });
  examplePicker?.setValue(ex.id);
}

function setLoadedExample(id, project, files) {
  loadedExample = { id, project, files: files.map((f) => ({ name: f.name, content: f.content })) };
  renderExampleBar();
}

// The example's own pages, such as its source and licenses, and the data it
// downloads with their license: shown in every view while its project, edited
// or not, is open.
function renderExampleBar() {
  const proj = projectContext.currentProject();
  const id = loadedExample?.project === proj ? loadedExample.id : null;
  const { name, links = [], data = [] } = EXAMPLES.find((e) => e.id === id) || {};
  const link = (label, url) =>
    Object.assign(document.createElement("a"), { textContent: label, href: url, target: "_blank", rel: "noopener noreferrer" });
  const group = (label, ...anchors) => {
    const span = document.createElement("span");
    span.append(`${label}: `, ...anchors.flatMap((a, i) => (i ? [", ", a] : [a])));
    return span;
  };
  const parts = links.length ? [group(name, ...links.map((l) => link(l.label, l.url)))] : [];
  for (const d of data) parts.push(d.license ? group(d.label, link("license", d.license)) : d.label);
  if (proj.base && !loadedFromShare) {
    const reset = Object.assign(document.createElement("button"), {
      type: "button", id: "reset-example-btn", className: "btn btn-sm btn-secondary", textContent: "Reset example",
    });
    reset.addEventListener("click", () => resetExample(proj));
    parts.push(reset);
  }
  els.exampleBar.replaceChildren(...parts);
  els.exampleBar.classList.toggle("hidden", parts.length === 0);
}

function resetExample(proj) {
  const { base } = proj;
  const ex = EXAMPLES.find((e) => e.id === base.id);
  if (!window.confirm(`Discard all edits to "${proj.name}" and restore "${ex.name}"?`)) return;
  const variant = exampleVariant(ex, base.lang, base.target);
  Object.assign(proj, makeDefaultProject({
    ...variant, id: proj.id, name: proj.name, target: base.target,
  }));
  els.shareBar.classList.add("hidden");
  loadProjectIntoUI(proj, { persist: true });
  examplePicker?.setValue(base.id);
  showExampleLink(base.id, base.lang);
  flashNotice(`Restored "${ex.name}"`);
}

// The example the current project still holds unchanged, or null.
function unchangedExample() {
  const proj = projectContext.currentProject();
  if (!loadedExample || loadedExample.project !== proj) return null;
  const now = proj.files.map((f) =>
    f.name === proj.activeFile ? { name: f.name, content: els.codeEditor.value } : f);
  const same = now.length === loadedExample.files.length &&
    now.every((f, i) => f.name === loadedExample.files[i].name &&
      f.content === loadedExample.files[i].content);
  return same ? EXAMPLES.find((e) => e.id === loadedExample.id) || null : null;
}

async function toggleFlag(flag) {
  const willExecute =
    wasmReady &&
    projectContext.isCompilableLang() &&
    ((activeMode !== "run" && activeMode !== "debug") ||
      flag === "--track-pointers" ||
      flag === "--trace");
  const willRestart =
    debugSession.isDebugActive() &&
    ((activeMode === "debug" && (flag === "--track-pointers" || flag === "--trace")) ||
      (willExecute && (activeMode === "run" || debugSession.isDebugRunning() || inflightId !== 0)));
  if (willRestart) {
    const ok = await debugSession.confirmEndDebugSession(
      activeMode === "debug"
        ? `Toggling ${flag} will restart your active debug session.`
        : `Toggling ${flag} will end your active debug session.`,
      activeMode === "debug" ? "Restart Debug" : "End & Toggle"
    );
    if (!ok) return;
  }
  markUserChange();
  const { head, tail } = splitFlagTokens();
  const idx = head.indexOf(flag);
  if (idx >= 0) head.splice(idx, 1);
  else head.push(flag);
  els.flagsInput.value = [...head, ...tail].join(" ");
  syncControlsFromFlags();
  saveState();
  if (!willRestart) debugSession.markDebugStale();
  if (willExecute) {
    execute(activeMode, { download: false });
  }
}

function scheduleAutoCompile() {
  if (
    activeMode === "run" ||
    activeMode === "debug" ||
    debugSession.isDebugRunning() ||
    !projectContext.isCompilableLang()
  ) {
    return;
  }
  clearTimeout(autoTimer);
  autoTimer = setTimeout(() => {
    if (wasmReady && inflightId === 0 && !debugSession.isDebugRunning()) {
      execute(activeMode, { download: false });
    }
  }, 280);
}

async function createAndCopyShareLink() {
  try {
    const proj = projectContext.currentProject();
    projectContext.currentFile().content = els.codeEditor.value;
    const settingsNow = {
      target: els.targetSelect.value,
      mode: activeMode,
      binaryKind: els.binarySelect.value,
      flags: els.flagsInput.value,
    };
    const match = exampleInProject();
    const hash = match
      ? encodeExampleHash({ exampleId: match.ex.id, lang: match.lang, ...settingsNow })
      : await encodeShareHash({
        source: projectContext.currentFile().content,
        base: proj.base,
        files: proj.files,
        activeFile: proj.activeFile,
        projectName: proj.name,
        lang: activeLang,
        ...settingsNow,
      });
    const url = new URL(hash, window.location.href).href;
    history.replaceState(null, "", hash);

    els.shareUrlInput.value = url;
    els.shareSaveProjectBtn.classList.toggle("hidden", !loadedFromShare);
    els.shareBar.classList.remove("hidden");
    els.shareUrlInput.focus();
    els.shareUrlInput.select();

    let copied = false;
    try {
      await navigator.clipboard.writeText(url);
      copied = true;
    } catch {
      // Clipboard unavailable; input is pre-selected for Ctrl/Cmd+C.
    }
    els.shareStatus.textContent = copied
      ? `Link copied (${url.length} chars)`
      : `Share link (${url.length} chars)`;
  } catch (err) {
    flashNotice(`Could not create share link: ${err instanceof Error ? err.message : String(err)}`, true);
  }
}

// Opens the link in the URL's fragment: true when it opened, else the
// message an invalid link was rejected with, or null without a link.
async function applyShareFromHash(triggerRun) {
  const hash = window.location.hash;
  const load = ++projectLoads;
  const fromExample = hasExampleHash(hash);
  const res = await (fromExample ? decodeExampleHash(hash) : decodeShareHash(hash));
  if (!res || load !== projectLoads || hash !== window.location.hash) return null;
  if (!res.ok) {
    const message = `Invalid ${fromExample ? "example" : "share"} link: ${res.reason}`;
    flashNotice(message, true);
    return message;
  }
  const s = res.state;
  if (saveTimer) saveState();
  loadedFromShare = true;
  previewExampleId = s.exampleId ?? null;
  sharedPreviewProject = makePreviewProject({
    name: s.projectName || (s.files.length > 1 ? "Shared Project" : "Shared Snippet"),
    files: s.files,
    activeFile: s.activeFile,
    target: s.target,
    binaryKind: s.binaryKind,
    mode: s.mode,
    flags: s.flags,
    lang: s.lang,
    data: s.data,
    base: s.base,
  });
  // A share preview, which is not saved, keeps a link's "debug" mode until the user runs it.
  if (s.mode === "debug") sharedPreviewProject.mode = "debug";
  // A bundled example runs as the example menu runs it; shared code waits.
  const waits = (mode) => mode === "debug" || (mode === "run" && !previewExampleId);
  loadProjectIntoUI(sharedPreviewProject, { triggerRun: triggerRun && !waits(s.mode), persist: false });
  if (previewExampleId) {
    if (!s.base) setLoadedExample(previewExampleId, sharedPreviewProject, s.files);
    examplePicker?.setValue(previewExampleId);
  }
  const pausedRun = waits(activeMode) && projectContext.isCompilableLang();
  if (pausedRun) {
    if (activeMode === "debug") showSharedDebugGate();
    else showSharedRunGate();
  }
  els.shareUrlInput.value = window.location.href;
  const pausedNote = pausedRun ? " (auto-run paused)" : "";
  const what = previewExampleId
    ? `example "${s.projectName}" in ${LANGUAGES[s.lang].label}`
    : s.files.length > 1 ? `shared ${s.files.length}-file project` : "shared snippet";
  els.shareStatus.textContent = `Viewing ${what}${pausedNote}`;
  els.shareSaveProjectBtn.classList.remove("hidden");
  els.shareBar.classList.remove("hidden");
  flashNotice(`Loaded ${what} from link`);
  return true;
}

// The bundled example, and its language, whose files for the current
// platform the project holds unchanged, or null.
function exampleInProject() {
  const proj = projectContext.currentProject();
  const files = proj.files.map((f) =>
    f.name === proj.activeFile ? { name: f.name, content: els.codeEditor.value } : f);
  const target = els.targetSelect.value;
  const same = (v) => v?.files && v.files.length === files.length &&
    v.files.every((f, i) => f.name === files[i].name && f.content === files[i].content);
  if (proj.base) {
    const ex = EXAMPLES.find((e) => e.id === proj.base.id);
    const lang = proj.base.lang;
    return ex && same(exampleVariant(ex, lang, target)) ? { ex, lang } : null;
  }
  const first = EXAMPLES.find((e) => e.id === loadedExample?.id);
  for (const ex of first ? [first, ...EXAMPLES] : EXAMPLES) {
    const lang = exampleLanguages(ex).find((l) => same(exampleVariant(ex, l, target)));
    if (lang) return { ex, lang };
  }
  return null;
}

// The link to an example in the language the example menu would load it in.
async function copyExampleLink(id) {
  const ex = EXAMPLES.find((e) => e.id === id);
  if (!ex) return;
  const lang = exampleVariant(ex, activeLang, ex.target || "linux-x64") ? activeLang : exampleDefaultLang(ex);
  const url = new URL(encodeExampleHash({ exampleId: ex.id, lang }), window.location.href).href;
  try {
    await navigator.clipboard.writeText(url);
    flashNotice(`Copied the link to "${ex.name}" in ${LANGUAGES[lang].label}`);
  } catch {
    flashNotice(`Could not copy the link: ${url}`, true);
  }
}

// The splitter sets --split, the left pane's share of a side-by-side
// workspace; the stacked layout ignores it and hides the splitter.
function setupSplitter() {
  const sp = els.splitter;
  sp.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    sp.setPointerCapture(e.pointerId);
    sp.classList.add("dragging");
    e.preventDefault();
  });
  sp.addEventListener("pointermove", (e) => {
    if (!sp.hasPointerCapture(e.pointerId)) return;
    const rect = els.workspace.getBoundingClientRect();
    const aiWidth = els.aiPanel && !els.aiPanel.classList.contains("hidden")
      ? els.aiPanel.getBoundingClientRect().width
      : 0;
    const availW = Math.max(240, rect.width - aiWidth);
    const pct = ((e.clientX - rect.left) / availW) * 100;
    els.workspace.style.setProperty("--split", `${Math.max(20, Math.min(80, pct))}%`);
  });
  sp.addEventListener("lostpointercapture", () => sp.classList.remove("dragging"));
}

function openImportKeyDialog() {
  els.importKeyError.classList.add("hidden");
  els.importKeyText.value = "";
  els.importKeyFile.value = "";
  els.signKeyDialog.showModal();
}

function wireDialog(dialog) {
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) dialog.close();
  });
  for (const btn of dialog.querySelectorAll("[data-close-dialog]")) {
    btn.addEventListener("click", () => dialog.close());
  }
}

wireDialog(els.helpDialog);
wireDialog(els.aboutDialog);
wireDialog(els.signKeyDialog);
wireDialog(els.settingsDialog);
wireDialog(els.dbgConfirmDialog);
wireDialog(els.clearDataDialog);

els.signKeyDialog.addEventListener("close", () => {
  // Never retain raw private key PEM text in the DOM after dialog closes.
  els.importKeyText.value = "";
  els.importKeyFile.value = "";
});

els.helpBtn.addEventListener("click", () => els.helpDialog.showModal());
els.aboutBtn.addEventListener("click", () => els.aboutDialog.showModal());

els.signSelect.addEventListener("change", async () => {
  signMode = els.signSelect.value;
  updateSigningControls();
  assistant.schedulePush();
  if (signMode === "self-signed") {
    await ensureSelfSignedPair(false);
    if (signMode === "self-signed") rebuildIfActive();
  } else if (signMode === "existing") {
    if (!existingIdentity) openImportKeyDialog();
    else rebuildIfActive();
  } else {
    rebuildIfActive();
  }
});

els.signGenBtn.addEventListener("click", async () => {
  const id = await ensureSelfSignedPair(true);
  if (id && signMode === "self-signed") rebuildIfActive();
});

els.signCnInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    els.signGenBtn.click();
  }
});

els.signDlCertBtn.addEventListener("click", () => {
  if (selfSignedIdentity) downloadBlob("badc-codesign-cert.pem", selfSignedIdentity.certPem, "application/x-pem-file");
});

els.signDlKeyBtn.addEventListener("click", () => {
  if (selfSignedIdentity) downloadBlob("badc-codesign-key.pem", selfSignedIdentity.keyPem, "application/x-pem-file");
});

els.signLoadBtn.addEventListener("click", openImportKeyDialog);

els.signClearBtn.addEventListener("click", () => {
  existingIdentity = null;
  els.importCertText.value = "";
  updateSigningControls();
  rebuildIfActive();
});

function readFileInto(fileInput, textarea) {
  fileInput.addEventListener("change", async () => {
    const file = fileInput.files?.[0];
    if (!file) return;
    if (file.size > 128 * 1024) {
      els.importKeyError.textContent = "PEM file is too large (max 128 KiB).";
      els.importKeyError.classList.remove("hidden");
      return;
    }
    textarea.value = await file.text();
  });
}

readFileInto(els.importCertFile, els.importCertText);
readFileInto(els.importKeyFile, els.importKeyText);

els.importKeySubmit.addEventListener("click", async () => {
  els.importKeyError.classList.add("hidden");
  els.importKeySubmit.disabled = true;
  try {
    const id = await importPemIdentity(els.importCertText.value, els.importKeyText.value);
    existingIdentity = id;
    signMode = "existing";
    els.signSelect.value = "existing";
    els.signKeyDialog.close();
    updateSigningControls();
    flashNotice(`Loaded signing key (${id.keyLabel}, CN=${id.cn})`);
    rebuildIfActive();
  } catch (err) {
    els.importKeyError.textContent = err instanceof Error ? err.message : String(err);
    els.importKeyError.classList.remove("hidden");
  } finally {
    els.importKeySubmit.disabled = false;
  }
});

const MODE_LABELS = {
  run: "Run",
  debug: "Debug",
  asm: "Assembly (-S)",
  ssa: "SSA IR",
  pp: "Preprocess (-E)",
  build: "Binary",
};

async function requestModeSwitch(nextMode) {
  if (nextMode === activeMode) return;
  const willEndDebug =
    debugSession.isDebugActive() &&
    nextMode !== "debug" &&
    (nextMode === "run" || debugSession.isDebugRunning() || inflightId !== 0);
  if (willEndDebug) {
    els.outputSelect.value = activeMode;
    const label = MODE_LABELS[nextMode] || nextMode;
    const ok = await debugSession.confirmEndDebugSession(
      `Switching to ${label} will end your active debug session.`,
      "End & Switch"
    );
    if (!ok) return;
  }
  if (loadedFromShare && sharedPreviewProject) {
    sharedPreviewProject.mode = nextMode;
    selectMode(nextMode, true, false);
    return;
  }
  selectMode(nextMode, true);
}

// Event wiring
els.targetSelect.addEventListener("change", async () => {
  const nextTarget = els.targetSelect.value;
  if (debugSession.isDebugActive()) {
    els.targetSelect.value = lastTargetValue;
    const ok = await debugSession.confirmEndDebugSession(
      `Switching platform to ${nextTarget} will end your active debug session.`,
      "End & Switch"
    );
    if (!ok) return;
    els.targetSelect.value = nextTarget;
    debugSession.resetDebugState({ keepBreakpoints: true, notifyWorker: true });
  }
  markUserChange();
  stripTargetFlagsFromInput();
  const target = els.targetSelect.value;
  if (!isKindCompatible(els.binarySelect.value, target)) {
    els.binarySelect.value = "exe";
    stripBinaryKindFlagsFromInput();
    flashNotice(`Switched binary type to Executable for ${target}`);
  }
  updateBinaryDropdownLabels();
  syncControlsFromFlags();
  maybeSwapStarterForSelection();
  saveState();
  if (wasmReady && projectContext.isCompilableLang() && activeMode !== "debug") execute(activeMode, { download: false });
});

els.outputSelect.addEventListener("change", () => {
  requestModeSwitch(els.outputSelect.value);
});

els.binarySelect.addEventListener("change", async () => {
  const nextKind = els.binarySelect.value;
  if (debugSession.isDebugActive()) {
    els.binarySelect.value = lastBinaryValue;
    const ok = await debugSession.confirmEndDebugSession(
      "Changing binary type will end your active debug session.",
      "End & Change"
    );
    if (!ok) return;
    els.binarySelect.value = nextKind;
    debugSession.resetDebugState({ keepBreakpoints: true, notifyWorker: true });
  }
  markUserChange();
  stripBinaryKindFlagsFromInput();
  const kind = els.binarySelect.value;
  const target = els.targetSelect.value;
  if (!isKindCompatible(kind, target)) {
    const nextTarget = BINARY_KINDS[kind]?.defaultTarget || "linux-x64";
    els.targetSelect.value = nextTarget;
    stripTargetFlagsFromInput();
    const optLabel = els.binarySelect.selectedOptions[0]?.textContent || kind;
    flashNotice(`Switched platform to ${nextTarget} for ${optLabel}`);
  }
  updateBinaryDropdownLabels();
  syncControlsFromFlags();
  maybeSwapStarterForSelection();
  saveState();
  if (wasmReady && projectContext.isCompilableLang() && (activeMode === "build" || activeMode === "asm" || activeMode === "ssa")) {
    execute(activeMode, { download: false });
  }
});

els.optSelect.addEventListener("change", () => {
  markUserChange();
  const { head, tail } = splitFlagTokens();
  const cleaned = head.filter((t) => !/^-O(?:[0123sz])?$/.test(t));
  if (els.optSelect.value === "O") cleaned.unshift("-O");
  els.flagsInput.value = [...cleaned, ...tail].join(" ");
  syncControlsFromFlags();
  saveState();
  debugSession.markDebugStale();
  if (activeMode === "debug") {
    debugSession.renderDebugUI();
  }
  if (
    wasmReady &&
    projectContext.isCompilableLang() &&
    activeMode !== "run" &&
    activeMode !== "debug" &&
    !debugSession.isDebugRunning() &&
    !(debugSession.isDebugActive() && inflightId !== 0)
  ) {
    execute(activeMode, { download: false });
  }
});

function openProjectNameForm(mode) {
  projectFormMode = mode;
  const proj = projectContext.currentProject();
  els.projectNameInput.value =
    mode === "rename" ? proj.name : `Project ${projectStore.projects.length + 1}`;
  els.projectNameForm.classList.remove("hidden");
  els.projectNewBtn.classList.add("hidden");
  els.projectRenameBtn.classList.add("hidden");
  els.projectDeleteBtn.classList.add("hidden");
  els.projectNameInput.focus();
  els.projectNameInput.select();
}

function closeProjectNameForm() {
  projectFormMode = null;
  els.projectNameForm.classList.add("hidden");
  els.projectNewBtn.classList.remove("hidden");
  els.projectRenameBtn.classList.remove("hidden");
  els.projectDeleteBtn.classList.remove("hidden");
}

async function submitProjectNameForm() {
  const mode = projectFormMode;
  if (!mode) return;
  const cleanName = sanitizeProjectName(els.projectNameInput.value, "");
  if (!cleanName) {
    flashNotice("Enter a non-empty project name", true);
    return;
  }
  if (mode === "new" && debugSession.isDebugActive()) {
    const ok = await debugSession.confirmEndDebugSession(
      "Creating a new project will end your active debug session.",
      "End & Create"
    );
    if (!ok) return;
  }
  closeProjectNameForm();
  if (mode === "rename") {
    if (loadedFromShare) return;
    const cur = projectContext.currentProject();
    const finalName = uniqueProjectName(cleanName, cur.id);
    cur.name = finalName;
    renderProjectSelect();
    saveState();
    flashNotice(`Renamed project to "${finalName}"`);
  } else if (mode === "new") {
    if (projectStore.projects.length >= MAX_PROJECTS) {
      flashNotice(`Maximum of ${MAX_PROJECTS} saved projects reached`, true);
      return;
    }
    if (!loadedFromShare) saveState();
    leaveSharePreview();
    const target = els.targetSelect.value;
    const finalName = uniqueProjectName(cleanName);
    const fresh = makeDefaultProject({
      name: finalName,
      target,
      binaryKind: "exe",
      mode: "run",
      flags: "-O -Wall",
      lang: "c",
    });
    projectStore.projects.unshift(fresh);
    projectStore.activeProjectId = fresh.id;
    loadProjectIntoUI(fresh, { triggerRun: wasmReady, persist: true });
    flashNotice(`Created project "${finalName}"`);
  }
}

els.projectSelect.addEventListener("change", async () => {
  const selectedId = els.projectSelect.value;
  if (selectedId === "__shared__") return;
  const prevId = loadedFromShare ? "__shared__" : projectStore.activeProjectId;
  if (debugSession.isDebugActive()) {
    els.projectSelect.value = prevId;
    const ok = await debugSession.confirmEndDebugSession(
      "Switching projects will end your active debug session.",
      "End & Switch"
    );
    if (!ok) return;
  }
  if (!loadedFromShare) saveState();
  leaveSharePreview();
  const next = projectStore.projects.find((p) => p.id === selectedId);
  if (!next) return;
  projectStore.activeProjectId = next.id;
  loadProjectIntoUI(next, { triggerRun: wasmReady, persist: true });
});

els.projectNewBtn.addEventListener("click", () => {
  openProjectNameForm("new");
});
els.projectRenameBtn.addEventListener("click", () => {
  if (!loadedFromShare) openProjectNameForm("rename");
});
els.projectNameOk.addEventListener("click", submitProjectNameForm);
els.projectNameCancel.addEventListener("click", closeProjectNameForm);
els.projectNameInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    submitProjectNameForm();
  } else if (e.key === "Escape") {
    e.preventDefault();
    closeProjectNameForm();
  }
});

els.projectDeleteBtn.addEventListener("click", async () => {
  if (loadedFromShare || projectStore.projects.length <= 1) return;
  if (debugSession.isDebugActive()) {
    const ok = await debugSession.confirmEndDebugSession(
      "Deleting this project will end your active debug session.",
      "End & Delete"
    );
    if (!ok) return;
  }
  const doomed = projectContext.currentProject();
  projectStore.projects = projectStore.projects.filter((p) => p.id !== doomed.id);
  projectStore.activeProjectId = projectStore.projects[0].id;
  loadProjectIntoUI(projectStore.projects[0], { triggerRun: wasmReady, persist: true });
  flashNotice(`Deleted project "${doomed.name}"`);
});

els.projectExportJsonBtn.addEventListener("click", (e) => {
  syncCurrentProjectFromUI();
  if (e.shiftKey && !loadedFromShare && projectStore.projects.length > 0) {
    const json = serializeBackupJson(projectStore.projects);
    downloadBlob("badc-playground-backup.json", json, "application/json");
    const n = projectStore.projects.length;
    flashNotice(`Exported backup of ${n} project${n > 1 ? "s" : ""} (.json)`);
    return;
  }
  const proj = projectContext.currentProject();
  const json = serializeProjectJson(proj);
  downloadBlob(`${slugifyFilename(proj.name)}.badc.json`, json, "application/json");
  flashNotice(`Exported "${proj.name}" (.json)`);
});

els.projectExportZipBtn.addEventListener("click", () => {
  syncCurrentProjectFromUI();
  const proj = projectContext.currentProject();
  const zipBytes = buildProjectZip(proj);
  downloadBlob(`${slugifyFilename(proj.name)}.zip`, zipBytes, "application/zip");
  const n = proj.files.length;
  flashNotice(`Exported "${proj.name}" (${n} file${n > 1 ? "s" : ""}, .zip)`);
});

els.projectImportBtn.addEventListener("click", () => {
  els.projectImportInput.value = "";
  els.projectImportInput.click();
});

els.projectImportInput.addEventListener("change", async () => {
  const file = els.projectImportInput.files?.[0];
  els.projectImportInput.value = "";
  if (!file) return;
  const res = await importProjectFile(file, MAX_SAVED_BYTES);
  if (!res.ok) {
    flashNotice(`Import failed: ${res.error}`, true);
    return;
  }
  if (debugSession.isDebugActive()) {
    const ok = await debugSession.confirmEndDebugSession(
      "Importing a project will end your active debug session.",
      "End & Import"
    );
    if (!ok) return;
  }
  if (!loadedFromShare) saveState();
  leaveSharePreview();

  const added = [];
  for (const rawProj of res.projects) {
    if (projectStore.projects.length >= MAX_PROJECTS) break;
    rawProj.name = uniqueProjectName(rawProj.name);
    projectStore.projects.unshift(rawProj);
    added.push(rawProj);
  }
  if (added.length === 0) {
    flashNotice(`Maximum of ${MAX_PROJECTS} saved projects reached \u2014 delete one before importing`, true);
    return;
  }
  const first = added[0];
  projectStore.activeProjectId = first.id;
  // Passively compile Asm/SSA/PP/Build, but wait for explicit click before running/debugging imported code.
  const autoCompile = wasmReady && first.mode !== "run" && first.mode !== "debug";
  loadProjectIntoUI(first, { triggerRun: autoCompile, persist: true });
  if (activeMode === "run") {
    clearRunOutput();
    els.runEmpty.classList.remove("hidden");
    els.timingText.textContent = "";
    setStatus("muted", "imported");
  }
  if (added.length === 1) {
    const nf = first.files.length;
    flashNotice(`Imported "${first.name}" (${nf} file${nf > 1 ? "s" : ""})`);
  } else {
    const skipNote = res.skipped > 0 ? ` (${res.skipped} skipped)` : "";
    flashNotice(`Imported ${added.length} projects from backup${skipNote}`);
  }
});

els.sharedRunBtn.addEventListener("click", () => {
  hideSharedRunGate();
  if (wasmReady) execute("run", { download: false });
  else pendingAfterReady = { mode: "run", opts: { download: false } };
});

els.dbgSharedStartBtn.addEventListener("click", () => {
  hideSharedRunGate();
  if (wasmReady) debugSession.startDebugSession();
  else pendingAfterReady = { mode: "debug", opts: {} };
});

const inspectSharedAsm = () => {
  hideSharedRunGate();
  if (loadedFromShare && sharedPreviewProject) {
    sharedPreviewProject.mode = "asm";
    selectMode("asm", true, false);
  } else {
    selectMode("asm", true);
  }
};
els.sharedInspectAsmBtn.addEventListener("click", inspectSharedAsm);
els.dbgSharedAsmBtn.addEventListener("click", inspectSharedAsm);

els.shareSaveProjectBtn.addEventListener("click", () => {
  if (!loadedFromShare) return;
  const link = hasExampleHash(window.location.hash) ? window.location.hash : null;
  if (adoptSharedPreviewAsProject(sharedPreviewProject?.name || "Shared Project")) {
    // The project still is the example.
    if (link) history.replaceState({ savedId: projectStore.activeProjectId }, "", link);
    els.shareBar.classList.add("hidden");
    flashNotice(`Saved as local project "${projectContext.currentProject().name}"`);
  }
});

function openNewFileForm() {
  if (debugSession.isDebugActive()) {
    debugSession.notifyReadonlyEditor();
    return;
  }
  const proj = projectContext.currentProject();
  els.newFileInput.value = nextAvailableFilename(proj.files, defaultNewFilenameForLang(activeLang));
  els.newFileForm.classList.remove("hidden");
  els.addFileBtn.classList.add("hidden");
  els.newFileInput.focus();
  els.newFileInput.select();
}

function closeNewFileForm() {
  els.newFileForm.classList.add("hidden");
  els.addFileBtn.classList.remove("hidden");
}

els.addFileBtn.addEventListener("click", openNewFileForm);
els.newFileCancel.addEventListener("click", closeNewFileForm);
els.newFileOk.addEventListener("click", () => {
  if (addFileToProject(els.newFileInput.value)) closeNewFileForm();
});
els.newFileInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    if (addFileToProject(els.newFileInput.value)) closeNewFileForm();
  } else if (e.key === "Escape") {
    e.preventDefault();
    closeNewFileForm();
  }
});

for (const radio of els.langRadios) {
  radio.addEventListener("change", async () => {
    if (!radio.checked) return;
    const nextLang = radio.value;
    // An unchanged example switches to its version in the new language, and
    // stays in its language when it has none: relabeling its source would
    // detach the example, and a later switch would not find it again.
    const ex = unchangedExample();
    const target = els.targetSelect.value;
    if (ex && !exampleVariant(ex, nextLang, target)) {
      setLang(activeLang);
      const has = exampleLanguages(ex).filter((l) => exampleVariant(ex, l, target));
      flashNotice(`${ex.name} has no ${LANGUAGES[nextLang].label} version; ` +
        `it comes in ${has.map((l) => LANGUAGES[l].label).join(", ")}`);
      return;
    }
    if (debugSession.isDebugActive()) {
      setLang(activeLang);
      const nextLabel = LANGUAGES[nextLang]?.label || nextLang;
      const ok = await debugSession.confirmEndDebugSession(
        `Switching language to ${nextLabel} will end your active debug session.`,
        "End & Switch"
      );
      if (!ok) return;
    }
    if (ex && exampleVariant(ex, nextLang, target)) {
      if (await loadExample(ex.id, true, nextLang)) saveState();
      return;
    }
    markUserChange();
    const proj = projectContext.currentProject();
    const singleFile = proj.files.length === 1;
    const prevLang = activeLang;
    const prevWasStarter = singleFile && isStarterSource(els.codeEditor.value);
    const leavingAsmStarter = prevWasStarter && prevLang === "asm" && nextLang !== "asm";
    setLang(nextLang);
    if (leavingAsmStarter && els.binarySelect.value === "obj") {
      stripBinaryKindFlagsFromInput();
      els.binarySelect.value = "exe";
      syncControlsFromFlags();
    }
    if (prevWasStarter) {
      const nextName =
        activeLang === "c" ? "main.c" : defaultFilenameForLang(activeLang);
      const nextSrc =
        activeLang === "c"
          ? getStarter(els.binarySelect.value, els.targetSelect.value)
          : activeLang === "asm"
            ? getAsmStarter(els.targetSelect.value)
            : LANGUAGE_STARTERS[activeLang];
      debugSession.resetDebugState({ keepBreakpoints: false, notifyWorker: true });
      proj.files[0].name = nextName;
      proj.activeFile = nextName;
      els.editorFilename.textContent = nextName;
      setEditorSource(nextSrc, true);
      renderFileTabs();
    } else {
      if (debugSession.isDebugActive()) {
        debugSession.resetDebugState({ keepBreakpoints: true, notifyWorker: true });
      }
      if (singleFile && langForFilename(proj.files[0].name, "") !== activeLang) {
        const targetExt = defaultFilenameForLang(activeLang).replace(/^[^.]*/, "");
        const curName = proj.files[0].name;
        const slash = curName.lastIndexOf("/");
        const hasExt = curName.indexOf(".", slash + 1) > slash + 1;
        const nextName = hasExt
          ? curName.replace(/\.[^./]+$/, targetExt)
          : `${curName}${targetExt}`;
        const cleanNext = sanitizeFilename(nextName);
        if (cleanNext && cleanNext !== curName) {
          if (debugSession.breakpoints.has(curName)) {
            const moved = debugSession.breakpoints.get(curName);
            debugSession.breakpoints.delete(curName);
            debugSession.breakpoints.set(cleanNext, moved);
          }
          debugSession.debugState.resolvedBps.clear();
          proj.files[0].name = cleanNext;
          proj.activeFile = cleanNext;
          els.editorFilename.textContent = cleanNext;
          renderFileTabs();
          debugSession.renderDebugUI();
        }
      }
      updateCodeHighlight();
    }
    if (activeLang === "asm" && singleFile) {
      if (prevWasStarter) {
        stripBinaryKindFlagsFromInput();
        els.binarySelect.value = "obj";
        syncControlsFromFlags();
      }
      if (activeMode === "run" || activeMode === "debug" || activeMode === "asm") {
        selectMode("build", true);
        return;
      }
      if (wasmReady) execute(activeMode, { download: false });
    } else if (leavingAsmStarter && activeMode === "build") {
      selectMode("run", true);
      return;
    } else if (wasmReady && projectContext.isCompilableLang() && activeMode !== "debug") {
      execute(activeMode, { download: false });
    }
    saveState();
  });
}

async function runPrimaryAction() {
  if (activeMode === "debug") {
    if (debugSession.debugState.status === "paused") {
      debugSession.sendDebugStep("continue");
    } else if (!debugSession.isDebugRunning()) {
      debugSession.startDebugSession();
    }
    return;
  }
  if (debugSession.isDebugActive() && (activeMode === "run" || debugSession.isDebugRunning() || inflightId !== 0)) {
    const label = MODE_LABELS[activeMode] || activeMode;
    const ok = await debugSession.confirmEndDebugSession(
      `Running ${label} now will end your active debug session.`,
      "End & Run"
    );
    if (!ok) return;
  }
  execute(activeMode, { download: activeMode === "build" });
}

els.runBtn.addEventListener("click", runPrimaryAction);

els.debugBtn.addEventListener("click", () => {
  if (debugSession.isDebugActive()) {
    selectMode("debug", false, true);
    return;
  }
  debugSession.startDebugSession();
});

els.editorStopDebugBtn.addEventListener("click", () => {
  debugSession.stopDebugSession();
  els.codeEditor.focus();
});

els.dbgContinueBtn.addEventListener("click", () => debugSession.sendDebugStep("continue"));
els.dbgPauseBtn.addEventListener("click", debugSession.pauseDebugSession);
els.dbgStepOverBtn.addEventListener("click", () => debugSession.sendDebugStep("step_over"));
els.dbgStepIntoBtn.addEventListener("click", () => debugSession.sendDebugStep("step_into"));
els.dbgStepOutBtn.addEventListener("click", () => debugSession.sendDebugStep("step_out"));
els.dbgRestartBtn.addEventListener("click", () => debugSession.startDebugSession());
els.dbgStopBtn.addEventListener("click", debugSession.stopDebugSession);
els.dbgBpClearBtn.addEventListener("click", debugSession.clearAllBreakpoints);
els.bpToggleBtn.addEventListener("click", debugSession.toggleBreakpointAtCaret);

els.dbgVarsBody.addEventListener("click", (e) => {
  const toggleBtn = e.target.closest(".dbg-var-toggle[data-var-path]");
  if (!toggleBtn) return;
  const path = toggleBtn.dataset.varPath;
  if (!path) return;
  if (debugSession.debugState.openPaths.has(path)) {
    debugSession.debugState.openPaths.delete(path);
    debugSession.renderDebugUI();
    return;
  }
  debugSession.debugState.openPaths.add(path);
  if (toggleBtn.dataset.expand && !debugSession.debugState.expandedNodes.has(path)) {
    try {
      const ref = JSON.parse(toggleBtn.dataset.expand);
      debugSession.requestExpandDebugVar(path, ref);
      return;
    } catch {
      // Ignore malformed expand attribute.
    }
  }
  debugSession.renderDebugUI();
});

els.dbgVarsBody.addEventListener(
  "toggle",
  (e) => {
    const details = e.target;
    if (details instanceof HTMLDetailsElement && details.dataset.scope) {
      debugSession.debugState.scopeOpen[details.dataset.scope] = details.open;
    }
  },
  true
);

els.dbgStackList.addEventListener("click", (e) => {
  const row = e.target.closest(".dbg-stack-row[data-frame-idx]");
  if (!row) return;
  debugSession.selectDebugFrame(Number(row.dataset.frameIdx));
});

els.dbgBpList.addEventListener("click", (e) => {
  const rm = e.target.closest(".dbg-bp-rm[data-bp-rm-file]");
  if (rm) {
    debugSession.toggleBreakpoint(rm.dataset.bpRmFile, Number(rm.dataset.bpRmLine));
    return;
  }
  const jump = e.target.closest(".dbg-bp-jump[data-bp-file]");
  if (!jump) return;
  const file = jump.dataset.bpFile;
  const line = Number(jump.dataset.bpLine);
  const proj = projectContext.currentProject();
  if (proj.files.some((f) => f.name === file)) {
    if (proj.activeFile !== file) switchToFile(file, false);
    jumpToLine(line);
  }
});

els.stopBtn.addEventListener("click", async () => {
  if (debugSession.isDebugActive()) {
    const ok = await debugSession.confirmEndDebugSession(
      "Stopping the worker will also end your active debug session.",
      "Stop Worker"
    );
    if (!ok) return;
  }
  // Ends the run that waits for the download.
  if (inflightId !== 0 && dataFiles.cancel()) return;
  // A run waiting in pg_present cannot see a stop: it ends at once.
  if (gfxState.suspendTag === SUSP_PRESENT && stopSuspendedGfxRun()) {
    showAbortMessage("warn", "stopped", "Execution terminated by user.");
    return;
  }
  if (gfxState.suspendedId !== 0 && gfxState.suspendedId === inflightId && worker) {
    const stopId = gfxState.suspendedId;
    cancelGfxLoop();
    const caps = gfxState.renderer ? gfxState.renderer.caps : 0;
    worker.postMessage({
      type: "gfx_tick",
      id: stopId,
      input: { stop: true, caps, dt: 0, time: gfxState.elapsedSec },
    });
    gfxState.stopFallbackTimer = setTimeout(() => {
      gfxState.stopFallbackTimer = null;
      if (inflightId !== stopId) return;
      spawnWorker({ autoRun: false });
      showAbortMessage("warn", "stopped", "Execution terminated by user.");
    }, 500);
    return;
  }
  if (streamRaf) {
    cancelAnimationFrame(streamRaf);
    flushStreamDom();
  }
  spawnWorker({ autoRun: false });
  showAbortMessage("warn", "stopped", "Execution terminated by user.");
});

if (els.gfxPauseBtn) {
  els.gfxPauseBtn.addEventListener("click", () => {
    gfxState.paused = !gfxState.paused;
    gfxState.lastTickMs = 0;
    if (gfxState.suspendedId !== 0) {
      setStatus(gfxState.paused ? "warn" : "ok", gfxState.paused ? "paused" : "running");
    }
    updateGfxToolbar();
    if (!gfxState.paused) scheduleGfxFrame();
  });
}

if (els.gfxStepBtn) {
  els.gfxStepBtn.addEventListener("click", () => {
    if (!gfxState.paused || gfxState.suspendedId === 0) return;
    gfxState.stepPending = true;
    scheduleGfxFrame();
  });
}

if (els.gfxScaleBtn) {
  els.gfxScaleBtn.addEventListener("click", () => {
    gfxState.nativeScale = !gfxState.nativeScale;
    updateGfxToolbar();
  });
}

if (els.gfxFullBtn) {
  els.gfxFullBtn.addEventListener("click", () => {
    if (!els.gfxStage) return;
    if (document.fullscreenElement === els.gfxStage) {
      document.exitFullscreen?.();
    } else {
      els.gfxStage.requestFullscreen?.();
    }
  });
}

if (els.gfxSaveBtn) {
  els.gfxSaveBtn.addEventListener("click", () => {
    if (!els.gfxCanvas) return;
    try {
      const url = els.gfxCanvas.toDataURL("image/png");
      const a = document.createElement("a");
      a.href = url;
      a.download = `${slugifyFilename(els.gfxTitle?.textContent || "canvas")}.png`;
      a.click();
    } catch {
      flashNotice("Could not export canvas PNG.", true);
    }
  });
}

if (els.gfxCanvas) {
  els.gfxCanvas.addEventListener("webglcontextlost", (e) => {
    e.preventDefault();
    gfxState.contextLost = true;
    cancelGfxLoop();
    lastStderr += "[playground] WebGL2 context lost; click Run to restart.\n";
    scheduleStreamDom();
  });
  els.gfxCanvas.addEventListener("webglcontextrestored", () => {
    gfxState.contextLost = false;
    if (gfxState.renderer) {
      gfxState.renderer.dispose();
      gfxState.renderer = null;
    }
  });
}

if (typeof ResizeObserver !== "undefined" && els.gfxViewport) {
  const gfxResizeObs = new ResizeObserver((entries) => {
    if (!gfxState.input || !gfxState.input.resizable || !gfxState.visible) return;
    for (const entry of entries) {
      const { width, height } = entry.contentRect;
      if (width > 16 && height > 16) {
        gfxState.input.onResize(width - 16, Math.min(height, window.innerHeight * 0.7));
      }
    }
  });
  gfxResizeObs.observe(els.gfxViewport);
}

els.downloadBtn.addEventListener("click", async () => {
  if (debugSession.isDebugRunning() || (debugSession.isDebugActive() && inflightId !== 0)) {
    const ok = await debugSession.confirmEndDebugSession(
      "Building a binary now will end your active debug session.",
      "End & Build"
    );
    if (!ok) return;
  }
  execute("build", { download: true });
});
els.buildCardDownload.addEventListener("click", () => {
  if (lastBinary) triggerDownload(lastBinary);
});
els.redownloadBtn.addEventListener("click", () => {
  if (lastBinary) triggerDownload(lastBinary);
});

els.binaryZipBtn.addEventListener("click", () => downloadBuildZip(lastBinary));
els.buildCardZip.addEventListener("click", () => downloadBuildZip(lastBinary));
els.wasmZipBtn.addEventListener("click", () => downloadBuildZip(lastProgram));
els.wasmDownloadBtn.addEventListener("click", () => {
  if (lastProgram) downloadBlob(lastProgram.name, lastProgram.bytes, "application/wasm");
});

els.shareBtn.addEventListener("click", () => {
  createAndCopyShareLink();
});

els.shareCopyBtn.addEventListener("click", () => {
  copyWithFeedback(els.shareCopyBtn, els.shareUrlInput.value, "Copy", () => {
    els.shareUrlInput.focus();
    els.shareUrlInput.select();
  });
});

// Names the saved projects the page could not open. They stay in the store
// until Delete, which a download makes available.
function showUnopenedProjects() {
  const { unopened } = projectStore;
  els.unopenedBar.classList.toggle("hidden", unopened.length === 0);
  if (unopened.length === 0) return;
  const listed = unopened.slice(0, 3).map((u) => `"${u.name}" ${u.problem}`);
  if (unopened.length > 3) listed.push(`and ${unopened.length - 3} more`);
  const [what, stay] = unopened.length === 1 ? ["A saved project", "It stays"] : [`${unopened.length} saved projects`, "They stay"];
  els.unopenedStatus.textContent = `${what} did not open: ${listed.join("; ")}. ${stay} in this browser's storage.`;
}

els.unopenedDownloadBtn.addEventListener("click", () => {
  downloadBlob("badc-playground-unopened.json", serializeUnopenedJson(projectStore.unopened), "application/json");
  els.unopenedDeleteBtn.classList.remove("hidden");
});
els.unopenedDeleteBtn.addEventListener("click", () => {
  projectStore.unopened = [];
  const res = saveProjectStore(projectStore);
  showUnopenedProjects();
  flashNotice(res.ok ? "Deleted the projects that did not open" : `Could not save (${res.error})`, !res.ok);
});
els.unopenedCloseBtn.addEventListener("click", () => {
  els.unopenedBar.classList.add("hidden");
});

els.shareCloseBtn.addEventListener("click", () => {
  els.shareBar.classList.add("hidden");
});

els.cliToggleBtn.addEventListener("click", () => {
  setCliOpen(!cliOpen);
  saveState();
});

async function renderSavedData(list) {
  const plural = (n, what) => `${n} ${what}${n === 1 ? "" : "s"}`;
  const ai = savedAiData();
  const items = [
    "Settings: color scheme, interface scale, editor font, time limit",
    plural(savedProjectCount(), "project"),
    `Assistant settings and ${plural(ai.presets, "preset")}`,
    `${plural(ai.keys, "API key")} kept for this tab, in sessionStorage`,
  ];
  const item = (text) => Object.assign(document.createElement("li"), { textContent: text });
  list.replaceChildren(...items.map(item));
  const data = await savedDataFiles();
  if (data) list.append(item(plural(data, "downloaded data file")));
}

// Deletes the page's keys from both stores and no other key of the origin.
async function clearSavedData() {
  for (const store of [localStorage, sessionStorage]) {
    const keys = [];
    for (let i = 0; i < store.length; i++) {
      const key = store.key(i);
      if (key?.startsWith(STORAGE_PREFIX)) keys.push(key);
    }
    for (const key of keys) store.removeItem(key);
  }
  await clearDataFiles();
}

function openSettings() {
  syncSettingsControls();
  renderSavedData(els.savedDataList);
  els.settingsDialog.showModal();
}

const themeMenu = createThemeMenu({
  rootEl: els.themePicker,
  buttonEl: els.themeBtn,
  menuEl: els.themeMenu,
  namedEl: els.themeItemNamed,
  namedLabelEl: els.themeItemNamedLabel,
  moreEl: els.themeItemMore,
  onChoose: (theme) => updateSetting("theme", theme),
  onMore: () => {
    openSettings();
    els.setTheme.focus();
  },
});

els.settingsBtn.addEventListener("click", openSettings);
els.setTheme.addEventListener("change", () => updateSetting("theme", els.setTheme.value));
els.setUiScale.addEventListener("change", () => updateSetting("uiScale", els.setUiScale.value));
els.setEditorFont.addEventListener("change", () => updateSetting("editorFont", els.setEditorFont.value));
els.setEditorSize.addEventListener("change", () => updateSetting("editorFontSize", els.setEditorSize.value));
els.setRunTimeout.addEventListener("change", () => {
  const secs = els.setRunTimeout.valueAsNumber;
  updateSetting("runTimeoutSec", Number.isFinite(secs) ? secs : settings.runTimeoutSec);
});
els.setRunEngine.addEventListener("change", () => updateSetting("runEngine", els.setRunEngine.value));
els.setDebugEngine.addEventListener("change", () => updateSetting("debugEngine", els.setDebugEngine.value));
els.settingsReset.addEventListener("click", () => {
  applySettings(DEFAULT_SETTINGS);
  saveSettings();
});
els.clearDataBtn.addEventListener("click", () => {
  renderSavedData(els.clearDataList);
  els.clearDataMcp.classList.toggle("hidden", !assistant.hasMcpBridge());
  els.clearDataDialog.showModal();
  els.clearDataCancel.focus();
});
els.clearDataOk.addEventListener("click", async () => {
  clearTimeout(saveTimer);
  saveTimer = null;
  try {
    await clearSavedData();
  } catch (err) {
    els.clearDataDialog.close();
    flashNotice(`Could not clear the saved data (${err instanceof Error ? err.message : err})`, true);
    return;
  }
  // The reload opens the defaults, not a shared link.
  history.replaceState(null, "", location.pathname + location.search);
  location.reload();
});

for (const query of [systemLightQuery, moreContrastQuery]) {
  if (!query) continue;
  const onChange = () => {
    if (settings.theme === "system") applyTheme();
  };
  if (query.addEventListener) query.addEventListener("change", onChange);
  else if (query.addListener) query.addListener(onChange);
}

els.flagsInput.addEventListener("input", () => {
  markUserChange();
  syncControlsFromFlags();
  debugSession.markDebugStale();
  scheduleSaveState();
  scheduleAutoCompile();
});

els.flagsInput.addEventListener("keydown", async (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    const willEnd =
      debugSession.isDebugActive() &&
      (activeMode === "debug" || activeMode === "run" || debugSession.isDebugRunning() || inflightId !== 0);
    if (willEnd) {
      const ok = await debugSession.confirmEndDebugSession(
        activeMode === "debug"
          ? "Applying CLI flags will restart your active debug session."
          : "Re-running with updated CLI flags will end your active debug session.",
        activeMode === "debug" ? "Restart Debug" : "End & Apply"
      );
      if (!ok) return;
    }
    execute(activeMode, { download: activeMode === "build" });
  }
});

for (const chip of els.chips) {
  chip.addEventListener("click", () => toggleFlag(chip.dataset.flag));
}

for (const tab of els.tabs) {
  tab.addEventListener("click", () => {
    requestModeSwitch(tab.dataset.mode);
  });
}

els.asmHexToggle.addEventListener("change", sourceView.renderAsm);
els.asmNopToggle.addEventListener("change", sourceView.renderAsm);
els.asmColorToggle.addEventListener("change", () => {
  sourceView.refreshColors();
});

// Both output views link their mapped rows to the source lines.
for (const pre of [els.asmPre, els.ssaPre]) {
  pre.addEventListener("mouseover", (e) => {
    const row = e.target.closest(".asm-line[data-src-file][data-src-line]");
    sourceView.setActiveTrackedKey(row ? sourceView.srcLineKey(row.dataset.srcFile, Number(row.dataset.srcLine)) : null);
  });
  pre.addEventListener("mouseleave", () => sourceView.setActiveTrackedKey(null));
  pre.addEventListener("click", (e) => {
    const row = e.target.closest(".asm-line[data-src-file][data-src-line]");
    if (!row || !sourceView.isLineTrackingVisible()) return;
    const targetFile = row.dataset.srcFile;
    const targetLine = Number(row.dataset.srcLine);
    if (!targetFile || !Number.isInteger(targetLine) || targetLine <= 0) return;
    const proj = projectContext.currentProject();
    if (proj.files.some((f) => f.name === targetFile)) {
      if (proj.activeFile !== targetFile) {
        switchToFile(targetFile, false);
      }
      sourceView.setActiveTrackedKey(sourceView.srcLineKey(targetFile, targetLine), { force: true });
      jumpToLine(targetLine);
    }
  });
}

els.lineNumbers.addEventListener("mouseover", (e) => {
  if (!sourceView.isLineTrackingVisible()) return;
  const ln = e.target.closest(".ln[data-line]");
  if (!ln) return;
  sourceView.setActiveTrackedKey(sourceView.srcLineKey(projectContext.currentFile().name, Number(ln.dataset.line)));
});
els.lineNumbers.addEventListener("mouseleave", () => sourceView.setActiveTrackedKey(null));
// On a touch screen a tap on a line number toggles its breakpoint, as the dot
// is smaller than a finger; tapping the code selects the line to track.
const coarsePointer = window.matchMedia?.("(pointer: coarse)");

els.lineNumbers.addEventListener("click", (e) => {
  const ln = e.target.closest(".ln[data-line]");
  if (!ln) return;
  const line = Number(ln.dataset.line);
  const hitDot = Boolean(e.target.closest(".ln-bp")) || Boolean(coarsePointer?.matches);
  if (sourceView.isLineTrackingVisible() && !hitDot && !e.shiftKey) {
    sourceView.setActiveTrackedKey(sourceView.srcLineKey(projectContext.currentFile().name, line), { scrollAsm: true });
    return;
  }
  debugSession.toggleBreakpoint(projectContext.currentFile().name, line);
});

function trackEditorCursorLine(scrollAsm = false) {
  if (!sourceView.isLineTrackingVisible()) return;
  const pos = els.codeEditor.selectionStart || 0;
  const line = sourceView.countLines(els.codeEditor.value.slice(0, pos));
  sourceView.setActiveTrackedKey(sourceView.srcLineKey(projectContext.currentFile().name, line), { scrollAsm });
}

els.codeEditor.addEventListener("click", () => {
  trackEditorCursorLine(true);
  debugSession.syncBreakpointToggle();
});
els.codeEditor.addEventListener("keyup", (e) => {
  debugSession.syncBreakpointToggle();
  if (e.key === "ArrowUp" || e.key === "ArrowDown" || e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "Home" || e.key === "End" || e.key === "PageUp" || e.key === "PageDown") {
    trackEditorCursorLine(true);
  }
});
els.codeEditor.addEventListener("mousemove", (e) => {
  if (!sourceView.isLineTrackingVisible()) return;
  const rect = els.codeEditor.getBoundingClientRect();
  const metrics = editorMetrics();
  const y = e.clientY - rect.top + els.codeEditor.scrollTop - metrics.top;
  if (y < 0) {
    sourceView.setActiveTrackedKey(null);
    return;
  }
  const line = Math.floor(y / metrics.line) + 1;
  sourceView.setActiveTrackedKey(sourceView.srcLineKey(projectContext.currentFile().name, line));
});
els.codeEditor.addEventListener("mouseleave", () => sourceView.setActiveTrackedKey(null));

els.copyBtn.addEventListener("click", () => {
  const text =
    activeMode === "asm"
      ? lastAsmText
      : activeMode === "ssa"
        ? lastSsaText
        : activeMode === "pp"
          ? lastPpText
          : activeMode === "debug"
            ? debugSession.debugState.stdout + (debugSession.debugState.stderr ? `\n--- stderr ---\n${debugSession.debugState.stderr}` : "")
            : activeMode === "build" && lastBinary
              ? `${lastBinary.name} (${lastBinary.format}, ${lastBinary.bytes.length} B)\n\n${lastBinary.hexPreview}`
              : lastStdout + (lastStderr ? `\n--- stderr ---\n${lastStderr}` : "");
  copyWithFeedback(els.copyBtn, text, "Copy");
});

els.codeEditor.addEventListener("input", () => {
  if (els.codeEditor.readOnly) {
    els.codeEditor.value = projectContext.currentFile().content;
    debugSession.notifyReadonlyEditor();
    return;
  }
  sourceView.invalidateAsmLineMap();
  const preProj = projectContext.currentProject();
  const preFile = projectContext.currentFile();
  const prevText = preFile.content;
  const maxForThisFile = projectContext.maxFileBytes(preProj, preFile.name);
  const val = els.codeEditor.value;
  if (utf8ByteLength(val) > maxForThisFile) {
    const pos = els.codeEditor.selectionStart;
    const clipped = truncateUtf8(val, maxForThisFile);
    els.codeEditor.value = clipped;
    els.codeEditor.setSelectionRange(Math.min(pos, clipped.length), Math.min(pos, clipped.length));
    flashNotice(`Truncated to the ${maxForThisFile} B this file may have`, true);
  }
  markUserChange();
  const nextText = els.codeEditor.value;
  const fileBps = debugSession.breakpoints.get(preFile.name);
  if (fileBps && adjustBreakpointsForEdit(fileBps, prevText, nextText, els.codeEditor.selectionEnd)) {
    if (fileBps.size === 0) debugSession.breakpoints.delete(preFile.name);
    if (activeMode === "debug") debugSession.renderDebugUI();
  }
  projectContext.currentFile().content = nextText;
  updateSizeMeter();
  sourceView.updateLineNumbers();
  updateCodeHighlight();
  scheduleSaveState();
  scheduleAutoCompile();
});

els.codeEditor.addEventListener("paste", (e) => {
  if (els.codeEditor.readOnly) {
    e.preventDefault();
    debugSession.notifyReadonlyEditor();
  }
});

els.codeEditor.addEventListener("cut", (e) => {
  if (els.codeEditor.readOnly) {
    e.preventDefault();
    debugSession.notifyReadonlyEditor();
  }
});

els.codeEditor.addEventListener("scroll", syncEditorScroll);
// A resize that shows or hides a scrollbar moves the editor's content.
if (typeof ResizeObserver === "function") {
  new ResizeObserver(syncEditorScroll).observe(els.codeEditor);
}

els.codeEditor.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
    e.preventDefault();
    runPrimaryAction();
    return;
  }
  if (els.codeEditor.readOnly) {
    if (e.key === "Tab") {
      e.preventDefault();
      debugSession.notifyReadonlyEditor();
      return;
    }
    const isEditKey =
      !e.ctrlKey &&
      !e.metaKey &&
      !e.altKey &&
      (e.key.length === 1 || e.key === "Backspace" || e.key === "Delete" || e.key === "Enter");
    if (isEditKey) {
      debugSession.notifyReadonlyEditor();
    }
    return;
  }
  if (e.key === "Tab") {
    e.preventDefault();
    const start = els.codeEditor.selectionStart;
    const end = els.codeEditor.selectionEnd;
    const val = els.codeEditor.value;
    const next = val.slice(0, start) + "    " + val.slice(end);
    const maxForThisFile = projectContext.maxFileBytes(projectContext.currentProject(), projectContext.currentFile().name);
    if (utf8ByteLength(next) <= maxForThisFile) {
      els.codeEditor.value = next;
      els.codeEditor.setSelectionRange(start + 4, start + 4);
      els.codeEditor.dispatchEvent(new Event("input"));
    } else {
      flashNotice(`This file may have at most ${maxForThisFile} B`, true);
    }
  }
});

window.addEventListener("keydown", (e) => {
  // A modal dialog or open example menu owns the keyboard.
  if (document.querySelector("dialog[open]") || examplePicker?.isOpen()) {
    return;
  }
  const tag = e.target?.tagName;
  const inFormControl =
    tag === "INPUT" ||
    tag === "SELECT" ||
    e.target === els.gfxCanvas ||
    (tag === "TEXTAREA" && e.target !== els.codeEditor);
  if (e.key === "F9" && !inFormControl) {
    e.preventDefault();
    debugSession.toggleBreakpointAtCaret();
    return;
  }
  // Only capture F5/F10/F11 when a debug session is active so F5 keeps normal browser reload when idle.
  if (!debugSession.isDebugActive() || inFormControl) return;
  if (e.key === "F5" && e.shiftKey) {
    e.preventDefault();
    debugSession.stopDebugSession();
  } else if (e.key === "F5") {
    e.preventDefault();
    debugSession.sendDebugStep("continue");
  } else if (e.key === "F10") {
    e.preventDefault();
    debugSession.sendDebugStep("step_over");
  } else if (e.key === "F11" && e.shiftKey) {
    e.preventDefault();
    debugSession.sendDebugStep("step_out");
  } else if (e.key === "F11") {
    e.preventDefault();
    debugSession.sendDebugStep("step_into");
  }
});

window.addEventListener("pagehide", () => {
  if (saveTimer) saveState();
});
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden") {
    if (saveTimer) saveState();
    gfxState.lastTickMs = 0;
  } else if (gfxState.suspendedId !== 0 && !gfxState.paused) {
    gfxState.lastTickMs = 0;
    scheduleGfxFrame();
  }
});

window.addEventListener("hashchange", async (e) => {
  if (hasLinkHash(window.location.hash)) {
    if (debugSession.isDebugActive()) {
      const ok = await debugSession.confirmEndDebugSession(
        "Opening this shared link will end your active debug session and replace the current project.",
        "End & Open"
      );
      if (!ok) {
        // The address stays the open program's: the link followed again is
        // then a change of the hash, which asks again.
        history.replaceState(null, "", e.oldURL);
        return;
      }
    }
    applyShareFromHash(wasmReady);
  }
});

// Boot
async function boot() {
  initExamples();
  document.getElementById("help-saved-limit").textContent = projectContext.SAVED_LIMITS;
  document.getElementById("help-project-limit").textContent = `${MAX_PROJECT_BYTES / 1024} KiB in ${MAX_PROJECT_FILES} files`;
  setupSplitter();
  assistant.initAiAssistant();

  const loaded = await loadProjectStore(MAX_SAVED_BYTES);
  projectStore = {
    cliOpen: loaded.cliOpen,
    activeProjectId: loaded.activeProjectId,
    projects: loaded.projects,
    unopened: loaded.unopened,
  };
  showUnopenedProjects();
  // The saved settings apply before a shared link is opened, too.
  applySettings(loadSettings(loaded.legacyTheme));
  setCliOpen(projectStore.cliOpen);

  const shared = (await openLinkedProject()) || (await applyShareFromHash(false));
  if (shared !== true) {
    loadProjectIntoUI(projectContext.currentProject(), { triggerRun: false, persist: false });
    // Loading the project clears the notice that rejected the link.
    if (shared) flashNotice(shared, true);
  }

  assistant.initMcpBridge();
  spawnWorker({ autoRun: true });
}

boot();
