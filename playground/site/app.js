import {
  adjustBreakpointsForEdit,
  bpKey,
  collectPendingExpands,
  renderBreakpointsHtml,
  renderStackHtml,
  renderVariablesHtml,
  snapshotVarValues,
  sortedBreakpointsList,
} from "./debugger_ui.js";
import {
  ControlsStrip,
  InputTracker,
  PG_INIT_PIXELATED,
  PG_INIT_RESIZABLE,
  SUSP_PRESENT,
  createRenderer,
} from "./gfx.js";
import { DataFiles, clearDataFiles, savedDataFiles } from "./data.js";
import { LANGUAGES, highlightCode } from "./highlight.js";
import { canRunWasm } from "./program.js";
import { MAX_PROJECT_BYTES, MAX_PROJECT_FILES, MAX_SAVED_BYTES, MAX_SAVED_FILES } from "./limits.js";
import {
  MAX_FILENAME_LEN,
  MAX_PROJECTS,
  defaultContentForNewFile,
  defaultFilenameForLang,
  isCompilableFilename,
  langForFilename,
  loadProjectStore,
  makeDefaultProject,
  nextAvailableFilename,
  normalizeProjectMode,
  fileBytes,
  fitsSavedProject,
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
import {
  generateSelfSignedIdentity,
  importPemIdentity,
  signBinary,
  signingKindFor,
} from "./sign.js";
import { createAiPanel, savedAiData } from "./ai_ui.js";
import {
  applyTextEdits,
  evaluateDebugCondition,
  formatNumberedLines,
  formatSourceContext,
  resolveBreakpointSpecs,
} from "./text_edit.js";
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
  resolveExampleMatch,
  searchExamples,
} from "./starters.js";
import {
  buildProjectZip,
  importProjectFile,
  serializeBackupJson,
  serializeUnopenedJson,
  serializeProjectJson,
  slugifyFilename,
} from "./transfer.js";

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
});
const WORKER_URL = new URL("./worker.js", import.meta.url);
const WASM_URL = new URL("./badc_playground.wasm", import.meta.url).href;

const systemLightQuery = window.matchMedia?.("(prefers-color-scheme: light)") ?? null;
const moreContrastQuery = window.matchMedia?.("(prefers-contrast: more)") ?? null;

const els = {
  versionBadge: document.getElementById("version-badge"),
  mcpBadge: document.getElementById("mcp-badge"),
  examplePicker: document.getElementById("example-picker"),
  exampleSelect: document.getElementById("example-select"),
  exampleTriggerText: document.getElementById("example-trigger-text"),
  exampleMenu: document.getElementById("example-menu"),
  projectSelect: document.getElementById("project-select"),
  projectNameForm: document.getElementById("project-name-form"),
  projectNameInput: document.getElementById("project-name-input"),
  projectNameOk: document.getElementById("project-name-ok"),
  projectNameCancel: document.getElementById("project-name-cancel"),
  projectNewBtn: document.getElementById("project-new-btn"),
  projectRenameBtn: document.getElementById("project-rename-btn"),
  projectDeleteBtn: document.getElementById("project-delete-btn"),
  projectExportJsonBtn: document.getElementById("project-export-json-btn"),
  projectExportZipBtn: document.getElementById("project-export-zip-btn"),
  projectImportBtn: document.getElementById("project-import-btn"),
  projectImportInput: document.getElementById("project-import-input"),
  targetSelect: document.getElementById("target-select"),
  outputSelect: document.getElementById("output-select"),
  binarySelect: document.getElementById("binary-select"),
  optSelect: document.getElementById("opt-select"),
  signWrap: document.getElementById("sign-wrap"),
  signSelect: document.getElementById("sign-select"),
  signBar: document.getElementById("sign-bar"),
  signSelfControls: document.getElementById("sign-self-controls"),
  signExistingControls: document.getElementById("sign-existing-controls"),
  signCnInput: document.getElementById("sign-cn-input"),
  signGenBtn: document.getElementById("sign-gen-btn"),
  signDlCertBtn: document.getElementById("sign-dl-cert-btn"),
  signDlKeyBtn: document.getElementById("sign-dl-key-btn"),
  signLoadBtn: document.getElementById("sign-load-btn"),
  signClearBtn: document.getElementById("sign-clear-btn"),
  signStatus: document.getElementById("sign-status"),
  runBtn: document.getElementById("run-btn"),
  runBtnIcon: document.getElementById("run-btn-icon"),
  runBtnLabel: document.getElementById("run-btn-label"),
  debugBtn: document.getElementById("debug-btn"),
  stopBtn: document.getElementById("stop-btn"),
  downloadBtn: document.getElementById("download-btn"),
  shareBtn: document.getElementById("share-btn"),
  cliToggleBtn: document.getElementById("cli-toggle-btn"),
  cliCount: document.getElementById("cli-count"),
  aiToggleBtn: document.getElementById("ai-toggle-btn"),
  aiStatusDot: document.getElementById("ai-status-dot"),
  aiPanel: document.getElementById("ai-panel"),
  aiModeBadge: document.getElementById("ai-mode-badge"),
  aiSetupToggleBtn: document.getElementById("ai-setup-toggle-btn"),
  aiClearBtn: document.getElementById("ai-clear-btn"),
  aiCloseBtn: document.getElementById("ai-close-btn"),
  aiSetup: document.getElementById("ai-setup"),
  aiProviderSelect: document.getElementById("ai-provider-select"),
  aiEndpointInput: document.getElementById("ai-endpoint-input"),
  aiModelInput: document.getElementById("ai-model-input"),
  aiModelList: document.getElementById("ai-model-list"),
  aiFetchModelsBtn: document.getElementById("ai-fetch-models-btn"),
  aiKeyWrap: document.getElementById("ai-key-wrap"),
  aiKeyLabel: document.getElementById("ai-key-label"),
  aiKeyInput: document.getElementById("ai-key-input"),
  aiRememberKey: document.getElementById("ai-remember-key"),
  aiPkceBtn: document.getElementById("ai-pkce-btn"),
  aiToolsCheck: document.getElementById("ai-tools-check"),
  aiContextCheck: document.getElementById("ai-context-check"),
  aiTestBtn: document.getElementById("ai-test-btn"),
  aiCorsHint: document.getElementById("ai-cors-hint"),
  aiTestStatus: document.getElementById("ai-test-status"),
  aiMessages: document.getElementById("ai-messages"),
  aiEmpty: document.getElementById("ai-empty"),
  aiQuickChips: Array.from(document.querySelectorAll(".ai-quick-chip")),
  aiInput: document.getElementById("ai-input"),
  aiSendBtn: document.getElementById("ai-send-btn"),
  aiStopBtn: document.getElementById("ai-stop-btn"),
  themeColorMeta: document.querySelector('meta[name="theme-color"]'),
  themePicker: document.getElementById("theme-picker"),
  themeBtn: document.getElementById("theme-btn"),
  themeMenu: document.getElementById("theme-menu"),
  themeItemNamed: document.getElementById("theme-item-named"),
  themeItemNamedLabel: document.getElementById("theme-item-named-label"),
  themeItemMore: document.getElementById("theme-item-more"),
  settingsBtn: document.getElementById("settings-btn"),
  settingsDialog: document.getElementById("settings-dialog"),
  setTheme: document.getElementById("set-theme"),
  setUiScale: document.getElementById("set-ui-scale"),
  setEditorFont: document.getElementById("set-editor-font"),
  setEditorSize: document.getElementById("set-editor-size"),
  setRunTimeout: document.getElementById("set-run-timeout"),
  setRunEngine: document.getElementById("set-run-engine"),
  settingsReset: document.getElementById("settings-reset"),
  savedDataList: document.getElementById("saved-data-list"),
  clearDataBtn: document.getElementById("clear-data-btn"),
  clearDataDialog: document.getElementById("clear-data-dialog"),
  clearDataList: document.getElementById("clear-data-list"),
  clearDataMcp: document.getElementById("clear-data-mcp"),
  clearDataCancel: document.getElementById("clear-data-cancel"),
  clearDataOk: document.getElementById("clear-data-ok"),
  helpBtn: document.getElementById("help-btn"),
  aboutBtn: document.getElementById("about-btn"),
  helpDialog: document.getElementById("help-dialog"),
  aboutDialog: document.getElementById("about-dialog"),
  aboutVersion: document.getElementById("about-version"),
  signKeyDialog: document.getElementById("sign-key-dialog"),
  dbgConfirmDialog: document.getElementById("dbg-confirm-dialog"),
  dbgConfirmMsg: document.getElementById("dbg-confirm-msg"),
  dbgConfirmCancel: document.getElementById("dbg-confirm-cancel"),
  dbgConfirmOk: document.getElementById("dbg-confirm-ok"),
  importCertText: document.getElementById("import-cert-text"),
  importKeyText: document.getElementById("import-key-text"),
  importCertFile: document.getElementById("import-cert-file"),
  importKeyFile: document.getElementById("import-key-file"),
  importKeyError: document.getElementById("import-key-error"),
  importKeySubmit: document.getElementById("import-key-submit"),
  shareBar: document.getElementById("share-bar"),
  shareStatus: document.getElementById("share-status"),
  shareUrlInput: document.getElementById("share-url-input"),
  shareSaveProjectBtn: document.getElementById("share-save-project-btn"),
  shareCopyBtn: document.getElementById("share-copy-btn"),
  shareCloseBtn: document.getElementById("share-close-btn"),
  unopenedBar: document.getElementById("unopened-bar"),
  unopenedStatus: document.getElementById("unopened-status"),
  unopenedDownloadBtn: document.getElementById("unopened-download-btn"),
  unopenedDeleteBtn: document.getElementById("unopened-delete-btn"),
  unopenedCloseBtn: document.getElementById("unopened-close-btn"),
  flagsbar: document.getElementById("flagsbar"),
  flagsInput: document.getElementById("flags-input"),
  chips: Array.from(document.querySelectorAll(".chip")),
  sizeMeter: document.getElementById("size-meter"),
  editorFilename: document.getElementById("editor-filename"),
  langRadios: Array.from(document.querySelectorAll('input[name="lang"]')),
  editorNotice: document.getElementById("editor-notice"),
  fileTabs: document.getElementById("file-tabs"),
  newFileForm: document.getElementById("new-file-form"),
  newFileInput: document.getElementById("new-file-input"),
  newFileOk: document.getElementById("new-file-ok"),
  newFileCancel: document.getElementById("new-file-cancel"),
  addFileBtn: document.getElementById("add-file-btn"),
  bpToggleBtn: document.getElementById("bp-toggle-btn"),
  editorReadonlyBar: document.getElementById("editor-readonly-bar"),
  editorStopDebugBtn: document.getElementById("editor-stop-debug-btn"),
  editorWrap: document.getElementById("editor-wrap"),
  lineNumbers: document.getElementById("line-numbers"),
  editorLineBands: document.getElementById("editor-line-bands"),
  codeHighlight: document.getElementById("code-highlight"),
  codeEditor: document.getElementById("code-editor"),
  workspace: document.getElementById("workspace"),
  splitter: document.getElementById("splitter"),
  tabs: Array.from(document.querySelectorAll(".tab")),
  asmHexWrap: document.getElementById("asm-hex-wrap"),
  asmHexToggle: document.getElementById("asm-hex-toggle"),
  asmNopWrap: document.getElementById("asm-nop-wrap"),
  asmNopToggle: document.getElementById("asm-nop-toggle"),
  asmColorWrap: document.getElementById("asm-color-wrap"),
  asmColorToggle: document.getElementById("asm-color-toggle"),
  statusPill: document.getElementById("status-pill"),
  timingText: document.getElementById("timing-text"),
  copyBtn: document.getElementById("copy-btn"),
  binaryBanner: document.getElementById("binary-banner"),
  binaryName: document.getElementById("binary-name"),
  binaryMeta: document.getElementById("binary-meta"),
  binaryHint: document.getElementById("binary-hint"),
  redownloadBtn: document.getElementById("redownload-btn"),
  runView: document.getElementById("run-view"),
  sharedRunGate: document.getElementById("shared-run-gate"),
  sharedRunBtn: document.getElementById("shared-run-btn"),
  sharedInspectAsmBtn: document.getElementById("shared-inspect-asm-btn"),
  exampleBar: document.getElementById("example-bar"),
  runDownload: document.getElementById("run-download"),
  runDownloadText: document.getElementById("run-download-text"),
  runDownloadBar: document.getElementById("run-download-bar"),
  runNote: document.getElementById("run-note"),
  runError: document.getElementById("run-error"),
  gfxStage: document.getElementById("gfx-stage"),
  gfxTitle: document.getElementById("gfx-title"),
  gfxInfo: document.getElementById("gfx-info"),
  gfxPauseBtn: document.getElementById("gfx-pause-btn"),
  gfxStepBtn: document.getElementById("gfx-step-btn"),
  gfxScaleBtn: document.getElementById("gfx-scale-btn"),
  gfxFullBtn: document.getElementById("gfx-full-btn"),
  gfxSaveBtn: document.getElementById("gfx-save-btn"),
  gfxViewport: document.getElementById("gfx-viewport"),
  gfxCanvas: document.getElementById("gfx-canvas"),
  gfxControls: document.getElementById("gfx-controls"),
  stdoutPre: document.getElementById("stdout-pre"),
  stderrSection: document.getElementById("stderr-section"),
  stderrPre: document.getElementById("stderr-pre"),
  runEmpty: document.getElementById("run-empty"),
  debugView: document.getElementById("debug-view"),
  dbgToolbar: document.getElementById("dbg-toolbar"),
  dbgContinueBtn: document.getElementById("dbg-continue-btn"),
  dbgContinueIcon: document.getElementById("dbg-continue-icon"),
  dbgContinueLabel: document.getElementById("dbg-continue-label"),
  dbgPauseBtn: document.getElementById("dbg-pause-btn"),
  dbgStepOverBtn: document.getElementById("dbg-step-over-btn"),
  dbgStepIntoBtn: document.getElementById("dbg-step-into-btn"),
  dbgStepOutBtn: document.getElementById("dbg-step-out-btn"),
  dbgRestartBtn: document.getElementById("dbg-restart-btn"),
  dbgStopBtn: document.getElementById("dbg-stop-btn"),
  dbgLocText: document.getElementById("dbg-loc-text"),
  dbgSharedGate: document.getElementById("dbg-shared-gate"),
  dbgSharedStartBtn: document.getElementById("dbg-shared-start-btn"),
  dbgSharedAsmBtn: document.getElementById("dbg-shared-asm-btn"),
  dbgNote: document.getElementById("dbg-note"),
  dbgStaleBanner: document.getElementById("dbg-stale-banner"),
  dbgAnnounce: document.getElementById("dbg-announce"),
  dbgError: document.getElementById("dbg-error"),
  dbgVarsFrame: document.getElementById("dbg-vars-frame"),
  dbgVarsBody: document.getElementById("dbg-vars-body"),
  dbgStackCount: document.getElementById("dbg-stack-count"),
  dbgStackList: document.getElementById("dbg-stack-list"),
  dbgBpCount: document.getElementById("dbg-bp-count"),
  dbgBpClearBtn: document.getElementById("dbg-bp-clear-btn"),
  dbgBpList: document.getElementById("dbg-bp-list"),
  dbgStepsMeta: document.getElementById("dbg-steps-meta"),
  dbgStdoutPre: document.getElementById("dbg-stdout-pre"),
  dbgStderrSection: document.getElementById("dbg-stderr-section"),
  dbgStderrPre: document.getElementById("dbg-stderr-pre"),
  dbgOutEmpty: document.getElementById("dbg-out-empty"),
  dbgGfxCard: document.getElementById("dbg-gfx-card"),
  dbgGfxInfo: document.getElementById("dbg-gfx-info"),
  dbgGfxCanvas: document.getElementById("dbg-gfx-canvas"),
  asmView: document.getElementById("asm-view"),
  asmPre: document.getElementById("asm-pre"),
  ssaView: document.getElementById("ssa-view"),
  ssaPre: document.getElementById("ssa-pre"),
  ppView: document.getElementById("pp-view"),
  ppPre: document.getElementById("pp-pre"),
  buildView: document.getElementById("build-view"),
  buildError: document.getElementById("build-error"),
  buildCard: document.getElementById("build-card"),
  buildCardName: document.getElementById("build-card-name"),
  buildCardFormat: document.getElementById("build-card-format"),
  buildCardDownload: document.getElementById("build-card-download"),
  buildMetaTarget: document.getElementById("build-meta-target"),
  buildMetaKind: document.getElementById("build-meta-kind"),
  buildMetaSize: document.getElementById("build-meta-size"),
  buildMetaUnitsWrap: document.getElementById("build-meta-units-wrap"),
  buildMetaUnits: document.getElementById("build-meta-units"),
  buildMetaSig: document.getElementById("build-meta-sig"),
  buildMetaSha: document.getElementById("build-meta-sha"),
  buildCardHintWrap: document.getElementById("build-card-hint-wrap"),
  buildCardHint: document.getElementById("build-card-hint"),
  buildHexPre: document.getElementById("build-hex-pre"),
  buildEmpty: document.getElementById("build-empty"),
  diagPanel: document.getElementById("diag-panel"),
  diagTitle: document.getElementById("diag-title"),
  diagList: document.getElementById("diag-list"),
};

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
let runTimeout = null;
let autoTimer = null;
let saveTimer = null;
let noticeTimer = null;
let lastAsmText = "";
let asmLineMap = null; // { files, asmToSrc, srcToBand, srcByFile } -- valid only until next edit
let ssaLineMap = null; // the same for the SSA view
let activeTrackedKey = null;
let asmElemsByKey = new Map();
let ssaElemsByKey = new Map();
let bandElemByLine = new Map();
let activeTrackedElems = [];
let lastSsaText = "";
let lastPpText = "";
let lastStdout = "";
let lastStderr = "";
let lastDiagnostics = [];
let lastLineNumberKey = "";
let lastBinary = null; // { name, format, kind, bytes, target, hexPreview }
let lastRunSummary = null;
let runWaiters = [];
let debugEventWaiters = [];
let debugReplyWaiters = [];
let aiPanel = null;
let mcpBridge = null;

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
      debugState.stderr += msg;
      scheduleDebugStreamDom();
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
    notifyRunWaiters({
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

function notifyRunWaiters(summary) {
  lastRunSummary = summary;
  if (!runWaiters.length) return;
  const pending = runWaiters;
  runWaiters = [];
  for (const resolve of pending) {
    resolve(summary);
  }
}

// Interactive SSA debugger state
const breakpoints = new Map(); // filename -> Set<number>
let nextDebugSessionId = 1;
let debugStreamRaf = 0;
// A stop posted to a running session is answered once the worker ends its
// slice. A worker that does not answer within STOP_ACK_MS is replaced; the
// request made in the meantime runs after the answer or on the replacement.
const STOP_ACK_MS = 800;
let stopAck = null; // { sessionId, timer, next: { mode, opts } | null }
const debugState = {
  status: "idle", // "idle" | "starting" | "running" | "paused" | "exited" | "faulted"
  sessionId: 0,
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
  return activeMode === "asm" ? asmLineMap : activeMode === "ssa" ? ssaLineMap : null;
}

function trackedElems() {
  return activeMode === "ssa" ? ssaElemsByKey : asmElemsByKey;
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
  if (file === currentFile().name) {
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
  const fileName = currentFile().name;
  const maxLines = countLines(els.codeEditor.value);
  const metrics = editorMetrics();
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
  if (debugState.status === "paused" || debugState.status === "faulted") {
    const topLoc = debugState.location;
    if (topLoc && topLoc.file === fileName && topLoc.line >= 1 && topLoc.line <= maxLines) {
      const top = (topLoc.line - 1) * metrics.line + metrics.top;
      html += `<div class="editor-band dbg-current-band" style="top:${top}px"></div>`;
    }
    if (debugState.selectedFrameIdx > 0) {
      const selFrame = selectedDebugFrame();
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
  syncEditorScroll();
}

function invalidateAsmLineMap() {
  editorRev++;
  if (!asmLineMap && !ssaLineMap && !activeTrackedKey) return;
  clearActiveTrackedHighlight();
  const hadSsa = ssaLineMap !== null;
  asmLineMap = null;
  ssaLineMap = null;
  asmElemsByKey = new Map();
  ssaElemsByKey = new Map();
  if (hadSsa) renderSsa();
  bandElemByLine = new Map();
  if (debugState.status === "paused" || debugState.status === "faulted") {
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

function currentProject() {
  if (loadedFromShare && sharedPreviewProject) return sharedPreviewProject;
  const found = projectStore.projects.find((p) => p.id === projectStore.activeProjectId);
  return found || projectStore.projects[0];
}

function currentFile() {
  const proj = currentProject();
  const found = proj.files.find((f) => f.name === proj.activeFile);
  if (found) return found;
  proj.activeFile = proj.files[0].name;
  return proj.files[0];
}

// An example that stays a preview: too large to save, or to share by a link
// that carries its source, or a program of downloaded data (`data`), which
// neither would name.
function isPreviewOnly(proj) {
  return Boolean(proj.data) || !fitsSavedProject(proj.files);
}

const SAVED_LIMITS = `${MAX_SAVED_BYTES / 1024} KiB in ${MAX_SAVED_FILES} files`;

function maxProjectFiles(proj) {
  return isPreviewOnly(proj) ? MAX_PROJECT_FILES : MAX_SAVED_FILES;
}

function maxProjectBytes(proj) {
  return isPreviewOnly(proj) ? MAX_PROJECT_BYTES : MAX_SAVED_BYTES;
}

// The bytes the file `name` of `proj` may have. An edit does not take a
// project that can be saved past the size of one.
function maxFileBytes(proj, name) {
  const left = Math.max(0, maxProjectBytes(proj) - otherFilesBytes(proj, name));
  return Math.min(MAX_SAVED_BYTES, left);
}

function otherFilesBytes(proj, excludeName) {
  let total = 0;
  for (const f of proj.files) {
    if (f.name !== excludeName) total += fileBytes(f);
  }
  return total;
}

function isCompilableLang() {
  const proj = currentProject();
  if (proj.files.length > 1) {
    return proj.files.some((f) => isCompilableFilename(f.name));
  }
  return Object.hasOwn(LANGUAGES, activeLang);
}

function projectHasAsmUnits() {
  const proj = currentProject();
  if (proj.files.length > 1) {
    return proj.files.some(
      (f) => f.name.endsWith(".S") || f.name.endsWith(".sx") || /\.(?:s|asm)$/i.test(f.name)
    );
  }
  return activeLang === "asm";
}

function effectiveFlags() {
  const raw = els.flagsInput.value.trim();
  const proj = currentProject();
  if (proj.files.length > 1) return raw;
  const compilerPart = raw.split(/(?:^|\s)--(?:\s|$)/)[0];
  if (activeLang === "asm" && !/(?:^|\s)-x(?:\s|$)/.test(compilerPart)) {
    const file = currentFile();
    const xFlag = file.name.endsWith(".S") || file.name.endsWith(".sx") ? "-x assembler-with-cpp" : "-x assembler";
    return raw ? `${xFlag} ${raw}` : xFlag;
  }
  return raw;
}

function defaultEditorNotice() {
  const proj = currentProject();
  if (isPreviewOnly(proj)) {
    const why = proj.data ? "runs with downloaded data" : `past the ${SAVED_LIMITS} of a saved project`;
    return `${proj.files.length} file${proj.files.length === 1 ? "" : "s"} \u00b7 ${why}: edits are not saved`;
  }
  if (proj.files.length > 1) {
    const compCount = proj.files.filter((f) => isCompilableFilename(f.name)).length;
    return `${proj.files.length} files (${compCount} compilable) \u00b7 Ctrl/Cmd+Enter \u00b7 ${MAX_SAVED_BYTES / 1024} KiB total`;
  }
  if (activeLang === "asm") {
    return "Assembled by badc (-x assembler) \u00b7 Ctrl/Cmd+Enter";
  }
  if (activeLang !== "c") {
    return `${LANGUAGES[activeLang].label} frontend \u00b7 Ctrl/Cmd+Enter \u00b7 ${MAX_SAVED_BYTES / 1024} KiB max`;
  }
  return `Ctrl/Cmd+Enter to execute \u00b7 ${MAX_SAVED_BYTES / 1024} KiB max`;
}

function clearNotice() {
  if (!noticeTimer) return;
  clearTimeout(noticeTimer);
  noticeTimer = null;
  els.editorNotice.textContent = defaultEditorNotice();
  els.editorNotice.classList.remove("notice-err");
}

function flashNotice(text, isErr = false) {
  clearTimeout(noticeTimer);
  els.editorNotice.textContent = text;
  els.editorNotice.classList.toggle("notice-err", isErr);
  noticeTimer = setTimeout(() => {
    noticeTimer = null;
    els.editorNotice.textContent = defaultEditorNotice();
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
  };
}

function saveSettings() {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage errors.
  }
  mcpBridge?.schedulePush();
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
  renderEditorLineBands();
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
  els.editorFilename.textContent = currentFile()?.name || LANGUAGES[activeLang].filename;
  if (!noticeTimer) {
    els.editorNotice.textContent = defaultEditorNotice();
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
    isCompilableLang() &&
    activeMode === "build" &&
    !isDebugRunning() &&
    !(isDebugActive() && inflightId !== 0)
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
  updateDebugControls();
}

function hideSharedRunGate() {
  els.sharedRunGate.classList.add("hidden");
  els.dbgSharedGate.classList.add("hidden");
}

function clearRunOutput() {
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

async function computeSha256Hex(bytes) {
  if (!crypto?.subtle) return "(unavailable in non-secure context)";
  try {
    const digest = await crypto.subtle.digest("SHA-256", bytes);
    return Array.from(new Uint8Array(digest))
      .map((b) => b.toString(16).padStart(2, "0"))
      .join("");
  } catch {
    return "(unavailable)";
  }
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
  if (stopAck) {
    clearTimeout(stopAck.timer);
    stopAck = null;
  }
  if (streamRaf) {
    cancelAnimationFrame(streamRaf);
    streamRaf = 0;
  }
  if (debugStreamRaf) {
    cancelAnimationFrame(debugStreamRaf);
    debugStreamRaf = 0;
  }
  buildRenderSeq++;
  inflightId = 0;
  pendingDownload = false;
  resetDebugState({ keepBreakpoints: true, notifyWorker: false, flushWaiters: false });
  abortAllWaiters(reason, { preserveRunWaiters, preserveDebugWaiters });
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
    debugState.error = message;
    renderDebugUI();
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
        if (isCompilableLang()) {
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
    if (msg.sessionId !== debugState.sessionId) return;
    if (msg.fd === 1) debugState.stdout += msg.text;
    else if (msg.fd === 2) debugState.stderr += msg.text;
    scheduleDebugStreamDom();
    return;
  }

  if (msg.type === "debug_gfx_frame") {
    if (msg.sessionId !== debugState.sessionId) return;
    try {
      const r = ensureDbgGfxRenderer();
      if (r && els.dbgGfxCard) {
        els.dbgGfxCard.classList.remove("hidden");
        r.executeFrame(msg.cmdBuf);
        if (els.dbgGfxInfo) els.dbgGfxInfo.textContent = `${r.width}\u00d7${r.height}`;
      }
    } catch (err) {
      debugState.stderr += `[playground debug gfx] ${err instanceof Error ? err.message : String(err)}\n`;
      scheduleDebugStreamDom();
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

  if (msg.type === "run_suspended") {
    if (msg.id !== inflightId) return;
    clearTimeout(runTimeout);
    runTimeout = null;
    gfxState.suspendedId = msg.id;
    gfxState.suspendTag = msg.meta?.suspend_tag || 0;
    if (msg.meta && els.runNote.classList.contains("hidden")) showEngineNote(msg.meta);
    setStatus(gfxState.paused ? "warn" : "ok", gfxState.paused ? "paused" : "running");
    updateGfxToolbar();
    if (runWaiters.length > 0) {
      notifyRunWaiters({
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
    handleDebugEvent(msg);
    return;
  }

  if (msg.type === "debug_reply") {
    handleDebugReply(msg);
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
    notifyRunWaiters({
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
    notifyRunWaiters({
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
  renderDiagnostics(lastDiagnostics);
  updateLineNumbers();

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
      asmLineMap = resultRev === editorRev ? buildAsmLineMap(meta.asm_line_map) : null;
      activeTrackedKey = null;
      renderAsm();
      renderEditorLineBands();
      lastLineNumberKey = "";
      updateLineNumbers();
      const lines = lastAsmText ? lastAsmText.replace(/\n$/, "").split("\n").length : 0;
      setStatus("ok", `${meta.target} \u00b7 ${lines} lines`);
    } else {
      lastAsmText = "";
      asmLineMap = null;
      activeTrackedKey = null;
      els.editorLineBands.innerHTML = "";
      els.asmPre.textContent = meta.error || "Compilation failed";
      setStatus("err", "compile error");
    }
  } else if (meta.mode === "ssa") {
    if (meta.ok) {
      lastSsaText = meta.ssa || "(no SSA functions emitted)";
      ssaLineMap = resultRev === editorRev ? buildAsmLineMap(meta.ssa_line_map) : null;
      activeTrackedKey = null;
      renderSsa();
      renderEditorLineBands();
      lastLineNumberKey = "";
      updateLineNumbers();
      setStatus("ok", meta.target);
    } else {
      lastSsaText = "";
      ssaLineMap = null;
      ssaElemsByKey = new Map();
      els.ssaPre.textContent = meta.error || "Compilation failed";
      setStatus("err", "compile error");
    }
  } else if (meta.mode === "pp") {
    if (meta.ok) {
      lastPpText = meta.pp || "";
      if (lastPpText.length <= 131072) {
        els.ppPre.innerHTML = highlightCode(
          lastPpText,
          activeLang === "asm" ? "asm" : activeLang === "fortran" ? "fortran" : "c",
          currentProject().activeFile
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
    format: displayFormat,
    kind: effectiveKind,
    bytes: finalBytes,
    target: meta.target,
    signed,
    signatureLabel,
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
      els.buildMetaSha.textContent = hex;
      els.buildMetaSha.title = hex;
    }
  });
}

function highlightOperands(ops) {
  const tokens = ops.split(/(\s+|,|[(]|[)])/);
  return tokens
    .map((tok) => {
      if (!tok) return "";
      if (/^%[a-z0-9]+$/i.test(tok) || /^(?:[xwvqdsbh]\d+|sp|lr|xzr|wzr|fp)(?:\.[a-z0-9]+)?$/i.test(tok)) {
        return `<span class="asm-reg">${escapeHtml(tok)}</span>`;
      }
      if (/^(?:\$|#)?-?(?:0x[0-9a-f]+|\d+)$/i.test(tok)) {
        return `<span class="asm-imm">${escapeHtml(tok)}</span>`;
      }
      return escapeHtml(tok);
    })
    .join("");
}

function renderAsm() {
  const showHex = els.asmHexToggle.checked;
  const hideNops = els.asmNopToggle.checked;
  const showLines = isLineTrackingVisible();
  const rawLines = lastAsmText.split("\n");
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
    if (/^\s*\./.test(line)) inner = `<span class="asm-sec">${escapeHtml(line)}</span>`;
    else if (/^[A-Za-z_.$][A-Za-z0-9_.$]*:\s*$/.test(line)) inner = `<span class="asm-lbl">${escapeHtml(line)}</span>`;
    else {
      const m = line.match(/^(\s*[0-9a-f]+:\s+)([0-9a-f]{2}(?: [0-9a-f]{2})*|[0-9a-f]{8})(\s+)(\S+)([\t ]+.*)?$/i);
      if (m) {
        const [, addr, hex, gap, op, rest = ""] = m;
        const prefix = showHex ? `<span class="asm-hex">${escapeHtml(addr + hex + gap)}</span>` : "    ";
        inner = `${prefix}<span class="asm-op">${escapeHtml(op)}</span>${highlightOperands(rest)}`;
      } else if (/^\s*(?:#|\/\/|;)/.test(line)) {
        inner = `<span class="asm-cmt">${escapeHtml(line)}</span>`;
      } else {
        inner = escapeHtml(line);
      }
    }
    const loc = showLines ? asmLineMap.asmToSrc.get(idx) : null;
    if (loc) {
      const active = activeTrackedKey === loc.key ? " active-track" : "";
      const fileAttr = escapeHtml(loc.file);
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
        return escapeHtml(tok);
      })
      .join("");
  if (/^\s*;/.test(line)) return `<span class="asm-cmt">${escapeHtml(line)}</span>`;
  let m = line.match(/^(\s*)(fn|block)\b(.*)$/);
  if (m) return `${m[1]}<span class="asm-sec">${m[2]}</span>${rest(m[3])}`;
  m = line.match(/^(\s*)(v\d+)(\s+)([A-Za-z][A-Za-z0-9_]*)(.*?)(\s+->\s+)(\S+)(.*)$/);
  if (m) {
    const [, pad, val, gap, op, args, arrow, place, marks] = m;
    return `${pad}<span class="ssa-val">${val}</span>${gap}<span class="asm-op">${op}</span>` +
      `${rest(args)}<span class="asm-cmt">${escapeHtml(arrow)}</span>` +
      `<span class="asm-reg">${escapeHtml(place)}</span><span class="asm-cmt">${escapeHtml(marks)}</span>`;
  }
  m = line.match(/^(\s*)(terminator)(\s+)([A-Za-z]+)(.*)$/);
  if (m) return `${m[1]}<span class="asm-sec">${m[2]}</span>${m[3]}<span class="asm-op">${m[4]}</span>${rest(m[5])}`;
  return rest(line);
}

function renderSsa() {
  const showLines = Boolean(ssaLineMap && els.asmColorToggle.checked);
  const lines = lastSsaText.split("\n");
  if (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  // A very large dump is shown as text.
  const plain = lastSsaText.length > 524288;
  const parts = [];
  for (let idx = 0; idx < lines.length; idx++) {
    const inner = plain ? escapeHtml(lines[idx]) : highlightSsaLine(lines[idx]);
    const loc = showLines ? ssaLineMap.asmToSrc.get(idx) : null;
    if (loc) {
      const active = activeTrackedKey === loc.key ? " active-track" : "";
      const fileAttr = escapeHtml(loc.file);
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
  const file = currentFile();
  if (!d.file) return true;
  if (d.file === file.name) return true;
  if (currentProject().files.length === 1 && (d.file === "playground.c" || d.file === "playground.s")) {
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

  const proj = currentProject();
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
        if (matchedFile && matchedFile.name !== currentProject().activeFile) {
          switchToFile(matchedFile.name, false);
        }
        jumpToLine(d.line);
      });
    }
    els.diagList.appendChild(li);
  }
  els.diagPanel.classList.remove("hidden");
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
  els.codeHighlight.innerHTML = highlightCode(els.codeEditor.value, activeLang, currentProject().activeFile);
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
  currentFile().content = src;
  els.codeEditor.value = src;
  if (clearDiags) {
    invalidateAsmLineMap();
    lastDiagnostics = [];
    renderDiagnostics([]);
  }
  updateSizeMeter();
  updateLineNumbers();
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
  const lines = countLines(els.codeEditor.value);
  const clamped = Math.max(1, Math.min(lineNo, lines));
  const { line } = editorMetrics();
  const lineTop = (clamped - 1) * line;
  const viewTop = els.codeEditor.scrollTop;
  const viewH = els.codeEditor.clientHeight || 300;
  if (lineTop < viewTop + line || lineTop > viewTop + viewH - 3 * line) {
    els.codeEditor.scrollTop = Math.max(0, lineTop - Math.floor(viewH / 3));
    syncEditorScroll();
  }
}

function navigateToDebugLocation(loc) {
  if (!loc || !loc.file || !loc.line) return;
  const proj = currentProject();
  if (proj.files.some((f) => f.name === loc.file)) {
    if (proj.activeFile !== loc.file) {
      switchToFile(loc.file, false);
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
  let [icon, label] = labelMap[activeMode] || labelMap.run;
  if (activeMode === "debug") {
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
let examplePicker = null;
let lastTargetValue = "linux-x64";
let lastBinaryValue = "exe";

function notifyReadonlyEditor() {
  const now = Date.now();
  if (now - lastReadonlyNoticeAt < 2500) return;
  lastReadonlyNoticeAt = now;
  flashNotice("Editor is read-only while debugging -- click Stop & Edit to modify code");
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
    : "Start interactive SSA debugger (F5)";
  if (active !== lastDebugActive) {
    lastDebugActive = active;
    if (active) {
      closeNewFileForm();
      closeProjectNameForm();
    }
    renderFileTabs();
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
  const ready = wasmReady && inflightId === 0;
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
  if (activeMode === "debug") {
    updateRunButtonLabel();
    els.runBtn.disabled = !wasmReady || inflightId !== 0 || running;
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

  if (els.optSelect.value === "O") {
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

  renderEditorLineBands();
  updateLineNumbers();
}

function clearDebugSessionFields(status, sessionId) {
  cancelDbgGfxLoop();
  if (els.dbgGfxCard) els.dbgGfxCard.classList.add("hidden");
  if (gfxState.dbgRenderer) gfxState.dbgRenderer.resetSession();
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
  worker.postMessage({ type: "debug_cmd", sessionId: debugState.sessionId, op, ...fields });
}

function awaitStopAck(sessionId) {
  const timer = setTimeout(() => {
    const next = stopAck.next;
    stopAck = null;
    spawnWorker({ queuedRequest: next, preserveQueuedWaiters: Boolean(next) });
  }, STOP_ACK_MS);
  stopAck = { sessionId, timer, next: null };
}

function settleStopAck(sessionId) {
  if (!stopAck || stopAck.sessionId !== sessionId) return;
  clearTimeout(stopAck.timer);
  const next = stopAck.next;
  stopAck = null;
  if (next) execute(next.mode, next.opts);
}

function resetDebugState({ keepBreakpoints = true, notifyWorker = false, flushWaiters = true } = {}) {
  if (pendingAfterReady?.mode === "debug") pendingAfterReady = null;
  if (stopAck?.next?.mode === "debug") stopAck.next = null;
  if (notifyWorker && worker && wasmReady && debugState.sessionId !== 0) {
    postDebugCmd("stop");
    if (isDebugRunning() && !stopAck) awaitStopAck(debugState.sessionId);
  }
  if (!keepBreakpoints) {
    breakpoints.clear();
    debugState.openPaths.clear();
  }
  clearDebugSessionFields("idle", 0);
  if (flushWaiters) flushDebugWaiters("Debug session stopped.");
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
  if (!worker || !wasmReady || !isDebugActive() || debugState.status === "starting") return false;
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
      flashNotice(`At most ${MAX_BREAKPOINTS} breakpoints`, true);
      announce(`At most ${MAX_BREAKPOINTS} breakpoints`);
      return;
    }
    set.add(line);
    announce(`Breakpoint set at ${file}:${line}`);
  }
  renderDebugUI();
  syncLiveBreakpoints();
  mcpBridge?.schedulePush();
}

function editorCaretLine() {
  return countLines(els.codeEditor.value.slice(0, els.codeEditor.selectionStart || 0));
}

function toggleBreakpointAtCaret() {
  toggleBreakpoint(currentFile().name, editorCaretLine());
}

// The toggle button is pressed when the caret's line has a breakpoint.
function syncBreakpointToggle() {
  const lines = breakpoints.get(currentFile().name);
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
  mcpBridge?.schedulePush();
}

function startDebugSession({ startAction = null } = {}) {
  if (currentProject().data) {
    // The page is left on Run, which the main button then does.
    hideSharedRunGate();
    selectMode("run", false);
    debugState.error = NOT_IMPLEMENTED;
    showAbortMessage("warn", "cannot debug", NOT_IMPLEMENTED);
    return false;
  }
  // Entering the mode shows the gate for shared code; starting the session
  // is the consent it asks for.
  if (activeMode !== "debug") {
    selectMode("debug", false, true);
  }
  hideSharedRunGate();
  const proj = currentProject();
  currentFile().content = els.codeEditor.value;

  if (!isCompilableLang()) {
    debugState.error = "Current project has no compilable source files for the SSA debugger.";
    setStatus("warn", "cannot debug");
    renderDebugUI();
    return false;
  }
  const totalBytes = projectTotalBytes(proj.files);
  if (totalBytes > MAX_PROJECT_BYTES) {
    debugState.error = `Project source is ${totalBytes} B (limit: ${MAX_PROJECT_BYTES} B)`;
    setStatus("err", "too large");
    flashNotice(debugState.error, true);
    renderDebugUI();
    return false;
  }
  debugState.error = "";
  stopSuspendedGfxRun();
  if (inflightId !== 0) {
    spawnWorker({ queuedRequest: { mode: "debug", opts: { startAction } } });
    return true;
  }
  if (!wasmReady) {
    pendingAfterReady = { mode: "debug", opts: { startAction } };
    return true;
  }
  if (stopAck) {
    stopAck.next = { mode: "debug", opts: { startAction } };
    return true;
  }

  const sid = nextDebugSessionId++;
  clearDebugSessionFields("starting", sid);
  debugState.startAction = startAction;

  setStatus("muted", "debugging\u2026");
  els.timingText.textContent = "";
  renderDebugUI();

  worker.postMessage({
    type: "debug_start",
    sessionId: sid,
    target: els.targetSelect.value,
    flags: effectiveFlags(),
    files: proj.files.map((f) => ({ name: f.name, content: f.content })),
  });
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
  setStatus("muted", "running\u2026");
  renderDebugUI();
}

function sendDebugStep(op) {
  if (!wasmReady || inflightId !== 0) return;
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
  setStatus("muted", "running\u2026");
  renderDebugUI();
  postDebugCmd(op);
}

function pauseDebugSession() {
  if (!worker || !wasmReady || debugState.status !== "running" || debugState.pauseRequested) return;
  debugState.pauseRequested = true;
  updateDebugControls();
  if (gfxState.dbgRafId) {
    cancelDbgGfxLoop();
    const caps = gfxState.dbgRenderer ? gfxState.dbgRenderer.caps : 0;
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
  if (activeMode === "debug") {
    setStatus("muted", "stopped");
  }
}

function selectDebugFrame(frameIdx, waiterId = null) {
  if (!worker || !wasmReady || (debugState.status !== "paused" && debugState.status !== "faulted")) return false;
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
  if (!worker || !wasmReady || (debugState.status !== "paused" && debugState.status !== "faulted")) {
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
    lastDiagnostics = d.diagnostics;
    renderDiagnostics(lastDiagnostics);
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
    setStatus("err", "error");
    announce(`Debug session failed: ${debugState.error}`);
    renderDebugUI();
    notifyDebugEventWaiters();
    return;
  }

  if (d.status === "ready") {
    beginDebugSession();
    return;
  }

  if (d.status === "yielded") {
    debugState.status = "running";
    setStatus("muted", "running\u2026");
    renderDebugUI();
    return;
  }

  if (d.status === "host_suspended") {
    debugState.status = "running";
    setStatus("muted", "running\u2026");
    renderDebugUI();
    cancelDbgGfxLoop();
    const sid = debugState.sessionId;
    const pauseAfter = debugState.pauseRequested;
    const caps = gfxState.dbgRenderer ? gfxState.dbgRenderer.caps : 0;
    const resume = () => {
      gfxState.dbgRafId = 0;
      if (debugState.sessionId !== sid || debugState.status !== "running" || !worker) return;
      postDebugCmd("resume_frame", {
        pauseAfter: pauseAfter || debugState.pauseRequested,
        input: { caps, dt: 1 / 60, time: performance.now() * 0.001 },
      });
    };
    if (pauseAfter) {
      resume();
    } else {
      gfxState.dbgRafId = requestAnimationFrame(resume);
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
    setStatus(faulted ? "err" : "warn", faulted ? "fault" : `paused (${debugState.reason})`);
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
    notifyDebugEventWaiters();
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
    setStatus(debugState.exitCode === 0 ? "ok" : "warn", `exit ${debugState.exitCode}`);
    announce(`Exited with code ${debugState.exitCode}`);
    renderDebugUI();
    notifyDebugEventWaiters();
  }
}

function handleDebugReply(msg) {
  if (msg.sessionId !== debugState.sessionId) return;
  if (msg.meta && typeof msg.meta.seq === "number" && msg.meta.seq !== debugState.stepSeq) {
    return;
  }
  const d = msg.data || {};
  if (msg.op === "expand" && msg.meta?.path === "__ai_expand__") {
    notifyDebugReplyWaiters({ op: "expand", data: d, meta: msg.meta });
    return;
  }
  if (msg.op === "expand" && msg.meta?.path) {
    debugState.loadingPaths.delete(msg.meta.path);
    if (!d.ok) {
      renderDebugUI();
      notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
      return;
    }
    debugState.expandedNodes.set(msg.meta.path, Array.isArray(d.children) ? d.children : []);
    renderDebugUI();
    reexpandOpenDebugVars();
    notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
    return;
  }
  if (!d.ok) {
    if (msg.op === "set_breakpoints") flashNotice(`Breakpoints not applied: ${d.error || "error"}`, true);
    notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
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
  notifyDebugReplyWaiters({ op: msg.op, data: d, meta: msg.meta });
}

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

// The debugger's answer to a program that reads downloaded data, which the
// interpreter does not have.
const NOT_IMPLEMENTED = "Not implemented for this program just yet. Check back later!";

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
    notifyRunWaiters({ ok: false, mode, target, binary_kind: binaryKind, error, diagnostics: [] });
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
    startDebugSession({ startAction: opts.startAction || null });
    return;
  }
  // Keep a paused/faulted debug session intact when inspecting passive tabs (Asm/SSA/-E/Binary).
  if (isDebugActive() && (mode === "run" || isDebugRunning())) {
    resetDebugState({ keepBreakpoints: true, notifyWorker: true });
  }
  buildRenderSeq++;
  hideSharedRunGate();
  const proj = currentProject();
  currentFile().content = els.codeEditor.value;

  if (!isCompilableLang()) {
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
    debugState.error = `Project source is ${totalBytes} B (limit: ${MAX_PROJECT_BYTES} B)`;
    setStatus("err", "too large");
    flashNotice(debugState.error, true);
    renderDebugUI();
    return;
  }

  const data = mode === "run" ? proj.data : null;
  if (data && !canRunWasm) {
    const error = "This program reads downloaded data, which only a WebAssembly run has, and this browser cannot suspend one: it has no WebAssembly.Suspending.";
    showAbortMessage("err", "cannot run", error);
    notifyRunWaiters({ ok: false, mode, target: els.targetSelect.value, binary_kind: els.binarySelect.value, error, diagnostics: [] });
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
  if (stopAck) {
    stopAck.next = { mode, opts };
    return;
  }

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
    target: els.targetSelect.value,
    binaryKind: els.binarySelect.value,
    flags: effectiveFlags(),
    source: currentFile().content,
    activeFile: proj.activeFile,
    files: proj.files.map((f) => ({ name: f.name, content: f.content })),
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
    if (stopAck?.next?.mode === "debug") stopAck.next = null;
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
    activeTrackedKey = null;
  }
  if (activeMode === "build") els.binaryBanner.classList.add("hidden");
  els.downloadBtn.classList.toggle("hidden", activeMode === "build");
  els.debugBtn.classList.toggle("hidden", activeMode === "debug");

  updateRunButtonLabel();
  if (activeMode !== "debug") {
    els.runBtn.disabled = !wasmReady || inflightId !== 0;
    renderEditorLineBands();
    updateLineNumbers();
  }

  if (activeMode === "debug") {
    renderDebugUI();
    if (debugState.status === "paused") {
      setStatus("warn", `paused (${debugState.reason})`);
    } else if (debugState.status === "faulted") {
      setStatus("err", "fault");
    } else if (debugState.status === "exited") {
      setStatus(debugState.exitCode === 0 ? "ok" : "warn", `exit ${debugState.exitCode}`);
    } else if (loadedFromShare && isCompilableLang() && !isDebugActive()) {
      showSharedDebugGate();
    }
  }

  if (persist) saveState();
  if (triggerRun && wasmReady && isCompilableLang()) {
    if (activeMode === "debug") {
      if (!isDebugActive() && !loadedFromShare) {
        startDebugSession();
      }
    } else {
      execute(activeMode, { download: false });
    }
  }
}

function updateSizeMeter() {
  const proj = currentProject();
  const bytes = projectTotalBytes(proj.files);
  const most = maxProjectBytes(proj);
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

function countLines(str) {
  let count = 1;
  let idx = -1;
  while ((idx = str.indexOf("\n", idx + 1)) !== -1) count++;
  return count;
}

function updateLineNumbers() {
  syncBreakpointToggle();
  const count = countLines(els.codeEditor.value);
  const activeFileName = currentProject().activeFile;
  const mappedLines = isLineTrackingVisible() ? trackedMap().srcByFile.get(activeFileName) : null;
  const fileBps = breakpoints.get(activeFileName) || null;
  const dbgActive = isDebugActive();
  const curDbgLine =
    (debugState.status === "paused" || debugState.status === "faulted") &&
    debugState.location &&
    debugState.location.file === activeFileName
      ? debugState.location.line
      : 0;
  const callerFrame =
    (debugState.status === "paused" || debugState.status === "faulted") &&
    debugState.selectedFrameIdx > 0
      ? selectedDebugFrame()
      : null;
  const callerDbgLine =
    callerFrame && callerFrame.file === activeFileName && callerFrame.line !== curDbgLine
      ? callerFrame.line
      : 0;
  const lineTracking = isLineTrackingVisible();
  const diagByLine = new Map();
  for (const d of lastDiagnostics) {
    if (!Number.isInteger(d.line) || d.line <= 0) continue;
    if (!diagMatchesActiveFile(d)) continue;
    if (diagByLine.get(d.line) !== "error") diagByLine.set(d.line, d.severity);
  }
  let key = `${activeFileName}|${count}|${mappedLines ? mappedLines.size : 0}|${curDbgLine}|${callerDbgLine}|${dbgActive ? 1 : 0}|${lineTracking ? 1 : 0}|${activeTrackedKey || ""}`;
  if (fileBps) {
    for (const ln of fileBps) {
      const res = dbgActive ? debugState.resolvedBps.get(bpKey(activeFileName, ln)) : null;
      key += `|bp:${ln}:${res ? (res.verified ? 1 : 0) : 2}`;
    }
  }
  for (const [ln, sev] of diagByLine) key += `|${ln}:${sev}`;
  if (key === lastLineNumberKey) {
    syncEditorScroll();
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
      const res = dbgActive ? debugState.resolvedBps.get(bpKey(activeFileName, i)) : null;
      if (res && !res.verified) cls += " bp-unverified";
    }
    if (i === curDbgLine) cls += " dbg-current";
    else if (i === callerDbgLine) cls += " dbg-caller";
    html += `<div class="${cls}" data-line="${i}" title="${lnTitle}"><span class="ln-bp"></span>${i}</div>`;
  }
  els.lineNumbers.innerHTML = html;
  const activeLn = els.lineNumbers.querySelector(".ln.active-track");
  if (activeLn) activeTrackedElems.push(activeLn);
  syncEditorScroll();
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

// A project shown beside the saved ones; `data` is what its example downloads.
function makePreviewProject({ data, ...fields }) {
  return { ...makeDefaultProject({ ...fields, id: "__shared__" }), data };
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
  const name = uniqueProjectName(preferredName);
  const savedCopy = makeDefaultProject({
    ...sharedPreviewProject,
    id: undefined,
    name,
    files: sharedPreviewProject.files.map((f) => ({ name: f.name, content: f.content })),
  });
  if (projectStore.projects.length >= MAX_PROJECTS) {
    projectStore.projects.pop();
  }
  projectStore.projects.unshift(savedCopy);
  projectStore.activeProjectId = savedCopy.id;
  leaveSharePreview();
  renderProjectSelect();
  saveState();
  return true;
}

function markUserChange() {
  els.shareBar.classList.add("hidden");
  examplePicker?.setValue("");
  if (loadedFromShare && isPreviewOnly(sharedPreviewProject)) {
    clearShareHash();
  } else if (loadedFromShare) {
    adoptSharedPreviewAsProject(sharedPreviewProject?.name || "Shared Snippet");
  } else {
    clearShareHash();
  }
}

function syncCurrentProjectFromUI() {
  const proj = currentProject();
  currentFile().content = els.codeEditor.value;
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
  mcpBridge?.schedulePush();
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
  const { activeFile } = currentProject();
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
  const proj = currentProject();
  const dbgActive = isDebugActive();
  const canClose = proj.files.length > 1 && !dbgActive;
  const key = [dbgActive, ...proj.files.map((f) => f.name)].join("\n");
  const most = maxProjectFiles(proj);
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
      if (file.name !== currentProject().activeFile) {
        switchToFile(file.name, true);
      }
    });
    tab.addEventListener("keydown", (e) => {
      if ((e.key === "Enter" || e.key === " ") && !e.target.closest("input")) {
        e.preventDefault();
        if (file.name !== currentProject().activeFile) switchToFile(file.name, true);
      } else if (e.target === tab && moveAlongFileTabs(tab, e.key)) {
        e.preventDefault();
      }
    });
    tab.addEventListener("dblclick", (e) => {
      if (e.target.closest(".file-tab-close") || e.target.closest(".file-tab-rename")) return;
      e.stopPropagation();
      if (isDebugActive()) {
        notifyReadonlyEditor();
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
  if (isDebugActive()) {
    notifyReadonlyEditor();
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
    const proj = currentProject();
    if (proj.files.some((f) => f.name.toLowerCase() === clean.toLowerCase() && f.name !== oldName)) {
      flashNotice(`File "${clean}" already exists in this project`, true);
      renderFileTabs();
      return;
    }
    markUserChange();
    const curProj = currentProject();
    const entry = curProj.files.find((f) => f.name === oldName);
    if (!entry) {
      renderFileTabs();
      return;
    }
    entry.name = clean;
    if (breakpoints.has(oldName)) {
      const moved = breakpoints.get(oldName);
      breakpoints.delete(oldName);
      breakpoints.set(clean, moved);
    }
    for (const k of Array.from(debugState.resolvedBps.keys())) {
      if (k.startsWith(`${oldName}:`)) debugState.resolvedBps.delete(k);
    }
    if (curProj.activeFile === oldName) {
      curProj.activeFile = clean;
      setLang(langForFilename(clean, activeLang));
      updateCodeHighlight();
    }
    invalidateAsmLineMap();
    lastDiagnostics = [];
    renderDiagnostics([]);
    renderDebugUI();
    renderFileTabs();
    renderProjectSelect();
    updateSizeMeter();
    saveState();
    if (wasmReady && isCompilableLang() && activeMode !== "run" && activeMode !== "debug") {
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
  const proj = currentProject();
  const prev = currentFile();
  prev.content = els.codeEditor.value;
  const next = proj.files.find((f) => f.name === filename);
  if (!next) return;
  proj.activeFile = next.name;
  setLang(langForFilename(next.name, activeLang));
  els.codeEditor.value = next.content;
  els.codeEditor.scrollTop = 0;
  els.codeEditor.scrollLeft = 0;
  updateSizeMeter();
  renderEditorLineBands();
  lastLineNumberKey = "";
  updateLineNumbers();
  updateCodeHighlight();
  renderFileTabs();
  if (persist) saveState();
  if (
    activeMode === "pp" &&
    wasmReady &&
    isCompilableLang() &&
    !isDebugRunning() &&
    !(isDebugActive() && inflightId !== 0)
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
    case "asm":
      return "helper.s";
    default:
      return "helper.c";
  }
}

function addFileToProject(rawName) {
  if (isDebugActive()) {
    notifyReadonlyEditor();
    return false;
  }
  const clean = sanitizeFilename(rawName);
  if (!clean) {
    flashNotice("Invalid filename (use letters, digits, ., _, -, /; no '..')", true);
    return false;
  }
  const checkProj = currentProject();
  if (checkProj.files.length >= maxProjectFiles(checkProj)) {
    flashNotice(`Maximum of ${maxProjectFiles(checkProj)} files per project reached`, true);
    return false;
  }
  if (checkProj.files.some((f) => f.name.toLowerCase() === clean.toLowerCase())) {
    flashNotice(`File "${clean}" already exists in this project`, true);
    return false;
  }
  markUserChange();
  const proj = currentProject();
  currentFile().content = els.codeEditor.value;
  let initial = defaultContentForNewFile(clean, proj.files);
  const remain = maxFileBytes(proj, clean);
  if (utf8ByteLength(initial) > remain) initial = "";
  proj.files.push({ name: clean, content: initial });
  proj.activeFile = clean;
  setLang(langForFilename(clean, activeLang));
  els.codeEditor.value = initial;
  els.codeEditor.scrollTop = 0;
  els.codeEditor.scrollLeft = 0;
  invalidateAsmLineMap();
  updateSizeMeter();
  updateLineNumbers();
  updateCodeHighlight();
  renderFileTabs();
  renderProjectSelect();
  saveState();
  els.codeEditor.focus();
  return true;
}

function removeFileFromProject(filename) {
  if (isDebugActive()) {
    notifyReadonlyEditor();
    return;
  }
  const checkProj = currentProject();
  if (checkProj.files.length <= 1) return;
  markUserChange();
  const proj = currentProject();
  currentFile().content = els.codeEditor.value;
  const idx = proj.files.findIndex((f) => f.name === filename);
  if (idx < 0) return;
  proj.files.splice(idx, 1);
  breakpoints.delete(filename);
  if (proj.activeFile === filename) {
    const nextFile = proj.files[Math.max(0, idx - 1)];
    proj.activeFile = nextFile.name;
    setLang(langForFilename(nextFile.name, activeLang));
    els.codeEditor.value = nextFile.content;
    els.codeEditor.scrollTop = 0;
    els.codeEditor.scrollLeft = 0;
  } else if (!noticeTimer) {
    els.editorNotice.textContent = defaultEditorNotice();
  }
  invalidateAsmLineMap();
  lastDiagnostics = [];
  renderDiagnostics([]);
  updateSizeMeter();
  renderDebugUI();
  updateCodeHighlight();
  renderFileTabs();
  renderProjectSelect();
  saveState();
  if (wasmReady && isCompilableLang() && activeMode !== "run" && activeMode !== "debug") {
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
  if (stopAck) stopAck.next = null;
  resetDebugState({ keepBreakpoints: false, notifyWorker: true });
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
  renderExampleBar();
  const rawMode = !loadedFromShare && proj.mode === "debug" ? "run" : proj.mode || "run";
  const bootMode =
    projectHasAsmUnits() && (rawMode === "run" || rawMode === "debug")
      ? "build"
      : rawMode;
  selectMode(bootMode, triggerRun, persist);
}

function maybeSwapStarterForSelection() {
  const proj = currentProject();
  if (proj.files.length !== 1 || !isStarterSource(els.codeEditor.value)) return;
  if (activeLang !== "asm" && activeLang !== "c") return;
  const nextKind = els.binarySelect.value;
  const nextTarget = els.targetSelect.value;
  const nextSrc =
    activeLang === "asm" ? getAsmStarter(nextTarget) : getStarter(nextKind, nextTarget);
  breakpoints.clear();
  debugState.resolvedBps.clear();
  setEditorSource(nextSrc);
  renderDebugUI();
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
      if (isDebugActive()) {
        const ok = await confirmEndDebugSession(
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
  if (isPreviewOnly({ files: variant.files, data: ex.data })) {
    openExamplePreview(ex, variant, target, autoRun);
    return;
  }
  resetDebugState({ keepBreakpoints: false, notifyWorker: true });
  const nextFiles = variant.files.map((f) => ({ name: f.name, content: f.content }));
  // The example takes the place of one that is no saved project.
  if (loadedFromShare && isPreviewOnly(sharedPreviewProject)) {
    sharedPreviewProject = makePreviewProject({ name: ex.name, files: nextFiles });
  }
  markUserChange();
  const proj = currentProject();
  proj.files = nextFiles;
  proj.activeFile = nextFiles[0].name;
  setLoadedExample(ex.id, proj, nextFiles);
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

// Opens an example that cannot be saved as its link does: a preview beside the
// saved projects, with the link in the address.
function openExamplePreview(ex, variant, target, autoRun) {
  if (loadedFromShare) leaveSharePreview();
  else saveState();
  const { lang, mode, binaryKind, flags } = variant;
  const files = variant.files.map((f) => ({ ...f }));
  loadedFromShare = true;
  previewExampleId = ex.id;
  sharedPreviewProject = makePreviewProject({ name: ex.name, files, target, binaryKind, mode, flags, lang, data: ex.data });
  history.replaceState(null, "", encodeExampleHash({ exampleId: ex.id, lang }));
  loadProjectIntoUI(sharedPreviewProject, { triggerRun: autoRun, persist: false });
  setLoadedExample(ex.id, sharedPreviewProject, files);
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
  const id = loadedExample?.project === currentProject() ? loadedExample.id : null;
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
  els.exampleBar.replaceChildren(...parts);
  els.exampleBar.classList.toggle("hidden", parts.length === 0);
}

// The example the current project still holds unchanged, or null.
function unchangedExample() {
  const proj = currentProject();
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
    isCompilableLang() &&
    ((activeMode !== "run" && activeMode !== "debug") ||
      flag === "--track-pointers" ||
      flag === "--trace");
  const willRestart =
    isDebugActive() &&
    ((activeMode === "debug" && (flag === "--track-pointers" || flag === "--trace")) ||
      (willExecute && (activeMode === "run" || isDebugRunning() || inflightId !== 0)));
  if (willRestart) {
    const ok = await confirmEndDebugSession(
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
  if (!willRestart) markDebugStale();
  if (willExecute) {
    execute(activeMode, { download: false });
  }
}

function scheduleAutoCompile() {
  if (
    activeMode === "run" ||
    activeMode === "debug" ||
    isDebugRunning() ||
    !isCompilableLang()
  ) {
    return;
  }
  clearTimeout(autoTimer);
  autoTimer = setTimeout(() => {
    if (wasmReady && inflightId === 0 && !isDebugRunning()) {
      execute(activeMode, { download: false });
    }
  }, 280);
}

async function createAndCopyShareLink() {
  try {
    const proj = currentProject();
    currentFile().content = els.codeEditor.value;
    const settingsNow = {
      target: els.targetSelect.value,
      mode: activeMode,
      binaryKind: els.binarySelect.value,
      flags: els.flagsInput.value,
    };
    const match = exampleInProject();
    if (!match && isPreviewOnly(proj)) {
      const why = proj.data
        ? "a link to changed source does not name the data the program reads"
        : `a link carries at most ${SAVED_LIMITS}`;
      flashNotice(`Cannot share: ${why}`, true);
      return;
    }
    const hash = match
      ? encodeExampleHash({ exampleId: match.ex.id, lang: match.lang, ...settingsNow })
      : await encodeShareHash({
        source: currentFile().content,
        files: proj.files,
        activeFile: proj.activeFile,
        projectName: proj.name,
        lang: activeLang,
        ...settingsNow,
      });
    const url = new URL(hash, window.location.href).href;
    history.replaceState(null, "", hash);

    els.shareUrlInput.value = url;
    els.shareSaveProjectBtn.classList.toggle("hidden", !loadedFromShare || isPreviewOnly(proj));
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
  const fromExample = hasExampleHash(hash);
  const res = await (fromExample ? decodeExampleHash(hash) : decodeShareHash(hash));
  if (!res) return null;
  if (!res.ok) {
    const message = `Invalid ${fromExample ? "example" : "share"} link: ${res.reason}`;
    flashNotice(message, true);
    return message;
  }
  const s = res.state;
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
  });
  // A share preview, which is not saved, keeps a link's "debug" mode until the user runs it.
  if (s.mode === "debug") sharedPreviewProject.mode = "debug";
  // A bundled example runs as the example menu runs it; shared code waits.
  const waits = (mode) => mode === "debug" || (mode === "run" && !previewExampleId);
  loadProjectIntoUI(sharedPreviewProject, { triggerRun: triggerRun && !waits(s.mode), persist: false });
  if (previewExampleId) {
    setLoadedExample(previewExampleId, sharedPreviewProject, s.files);
    examplePicker?.setValue(previewExampleId);
  }
  const pausedRun = waits(activeMode) && isCompilableLang();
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
  els.shareSaveProjectBtn.classList.toggle("hidden", isPreviewOnly(sharedPreviewProject));
  els.shareBar.classList.remove("hidden");
  flashNotice(`Loaded ${what} from link`);
  return true;
}

// The bundled example, and its language, whose files for the current
// platform the project holds unchanged, or null.
function exampleInProject() {
  const proj = currentProject();
  const files = proj.files.map((f) =>
    f.name === proj.activeFile ? { name: f.name, content: els.codeEditor.value } : f);
  const target = els.targetSelect.value;
  const same = (v) => v?.files && v.files.length === files.length &&
    v.files.every((f, i) => f.name === files[i].name && f.content === files[i].content);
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
  mcpBridge?.schedulePush();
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
    isDebugActive() &&
    nextMode !== "debug" &&
    (nextMode === "run" || isDebugRunning() || inflightId !== 0);
  if (willEndDebug) {
    els.outputSelect.value = activeMode;
    const label = MODE_LABELS[nextMode] || nextMode;
    const ok = await confirmEndDebugSession(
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
  if (isDebugActive()) {
    els.targetSelect.value = lastTargetValue;
    const ok = await confirmEndDebugSession(
      `Switching platform to ${nextTarget} will end your active debug session.`,
      "End & Switch"
    );
    if (!ok) return;
    els.targetSelect.value = nextTarget;
    resetDebugState({ keepBreakpoints: true, notifyWorker: true });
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
  if (wasmReady && isCompilableLang() && activeMode !== "debug") execute(activeMode, { download: false });
});

els.outputSelect.addEventListener("change", () => {
  requestModeSwitch(els.outputSelect.value);
});

els.binarySelect.addEventListener("change", async () => {
  const nextKind = els.binarySelect.value;
  if (isDebugActive()) {
    els.binarySelect.value = lastBinaryValue;
    const ok = await confirmEndDebugSession(
      "Changing binary type will end your active debug session.",
      "End & Change"
    );
    if (!ok) return;
    els.binarySelect.value = nextKind;
    resetDebugState({ keepBreakpoints: true, notifyWorker: true });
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
  if (wasmReady && isCompilableLang() && (activeMode === "build" || activeMode === "asm" || activeMode === "ssa")) {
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
  markDebugStale();
  if (activeMode === "debug") {
    renderDebugUI();
  }
  if (
    wasmReady &&
    isCompilableLang() &&
    activeMode !== "run" &&
    activeMode !== "debug" &&
    !isDebugRunning() &&
    !(isDebugActive() && inflightId !== 0)
  ) {
    execute(activeMode, { download: false });
  }
});

function openProjectNameForm(mode) {
  projectFormMode = mode;
  const proj = currentProject();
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
  if (mode === "new" && isDebugActive()) {
    const ok = await confirmEndDebugSession(
      "Creating a new project will end your active debug session.",
      "End & Create"
    );
    if (!ok) return;
  }
  closeProjectNameForm();
  if (mode === "rename") {
    if (loadedFromShare) return;
    const cur = currentProject();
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
  if (isDebugActive()) {
    els.projectSelect.value = prevId;
    const ok = await confirmEndDebugSession(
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
  if (isDebugActive()) {
    const ok = await confirmEndDebugSession(
      "Deleting this project will end your active debug session.",
      "End & Delete"
    );
    if (!ok) return;
  }
  const doomed = currentProject();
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
  const proj = currentProject();
  const json = serializeProjectJson(proj);
  downloadBlob(`${slugifyFilename(proj.name)}.badc.json`, json, "application/json");
  flashNotice(`Exported "${proj.name}" (.json)`);
});

els.projectExportZipBtn.addEventListener("click", () => {
  syncCurrentProjectFromUI();
  const proj = currentProject();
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
  if (isDebugActive()) {
    const ok = await confirmEndDebugSession(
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
  if (wasmReady) startDebugSession();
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
  if (adoptSharedPreviewAsProject(sharedPreviewProject?.name || "Shared Project")) {
    els.shareBar.classList.add("hidden");
    flashNotice(`Saved as local project "${currentProject().name}"`);
  }
});

function openNewFileForm() {
  if (isDebugActive()) {
    notifyReadonlyEditor();
    return;
  }
  const proj = currentProject();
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
    if (isDebugActive()) {
      setLang(activeLang);
      const nextLabel = LANGUAGES[nextLang]?.label || nextLang;
      const ok = await confirmEndDebugSession(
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
    const proj = currentProject();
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
      resetDebugState({ keepBreakpoints: false, notifyWorker: true });
      proj.files[0].name = nextName;
      proj.activeFile = nextName;
      els.editorFilename.textContent = nextName;
      setEditorSource(nextSrc, true);
      renderFileTabs();
    } else {
      if (isDebugActive()) {
        resetDebugState({ keepBreakpoints: true, notifyWorker: true });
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
          if (breakpoints.has(curName)) {
            const moved = breakpoints.get(curName);
            breakpoints.delete(curName);
            breakpoints.set(cleanNext, moved);
          }
          debugState.resolvedBps.clear();
          proj.files[0].name = cleanNext;
          proj.activeFile = cleanNext;
          els.editorFilename.textContent = cleanNext;
          renderFileTabs();
          renderDebugUI();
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
    } else if (wasmReady && isCompilableLang() && activeMode !== "debug") {
      execute(activeMode, { download: false });
    }
    saveState();
  });
}

async function runPrimaryAction() {
  if (activeMode === "debug") {
    if (debugState.status === "paused") {
      sendDebugStep("continue");
    } else if (!isDebugRunning()) {
      startDebugSession();
    }
    return;
  }
  if (isDebugActive() && (activeMode === "run" || isDebugRunning() || inflightId !== 0)) {
    const label = MODE_LABELS[activeMode] || activeMode;
    const ok = await confirmEndDebugSession(
      `Running ${label} now will end your active debug session.`,
      "End & Run"
    );
    if (!ok) return;
  }
  execute(activeMode, { download: activeMode === "build" });
}

els.runBtn.addEventListener("click", runPrimaryAction);

els.debugBtn.addEventListener("click", () => {
  if (isDebugActive()) {
    selectMode("debug", false, true);
    return;
  }
  startDebugSession();
});

els.editorStopDebugBtn.addEventListener("click", () => {
  stopDebugSession();
  els.codeEditor.focus();
});

els.dbgContinueBtn.addEventListener("click", () => sendDebugStep("continue"));
els.dbgPauseBtn.addEventListener("click", pauseDebugSession);
els.dbgStepOverBtn.addEventListener("click", () => sendDebugStep("step_over"));
els.dbgStepIntoBtn.addEventListener("click", () => sendDebugStep("step_into"));
els.dbgStepOutBtn.addEventListener("click", () => sendDebugStep("step_out"));
els.dbgRestartBtn.addEventListener("click", () => startDebugSession());
els.dbgStopBtn.addEventListener("click", stopDebugSession);
els.dbgBpClearBtn.addEventListener("click", clearAllBreakpoints);
els.bpToggleBtn.addEventListener("click", toggleBreakpointAtCaret);

els.dbgVarsBody.addEventListener("click", (e) => {
  const toggleBtn = e.target.closest(".dbg-var-toggle[data-var-path]");
  if (!toggleBtn) return;
  const path = toggleBtn.dataset.varPath;
  if (!path) return;
  if (debugState.openPaths.has(path)) {
    debugState.openPaths.delete(path);
    renderDebugUI();
    return;
  }
  debugState.openPaths.add(path);
  if (toggleBtn.dataset.expand && !debugState.expandedNodes.has(path)) {
    try {
      const ref = JSON.parse(toggleBtn.dataset.expand);
      requestExpandDebugVar(path, ref);
      return;
    } catch {
      // Ignore malformed expand attribute.
    }
  }
  renderDebugUI();
});

els.dbgVarsBody.addEventListener(
  "toggle",
  (e) => {
    const details = e.target;
    if (details instanceof HTMLDetailsElement && details.dataset.scope) {
      debugState.scopeOpen[details.dataset.scope] = details.open;
    }
  },
  true
);

els.dbgStackList.addEventListener("click", (e) => {
  const row = e.target.closest(".dbg-stack-row[data-frame-idx]");
  if (!row) return;
  selectDebugFrame(Number(row.dataset.frameIdx));
});

els.dbgBpList.addEventListener("click", (e) => {
  const rm = e.target.closest(".dbg-bp-rm[data-bp-rm-file]");
  if (rm) {
    toggleBreakpoint(rm.dataset.bpRmFile, Number(rm.dataset.bpRmLine));
    return;
  }
  const jump = e.target.closest(".dbg-bp-jump[data-bp-file]");
  if (!jump) return;
  const file = jump.dataset.bpFile;
  const line = Number(jump.dataset.bpLine);
  const proj = currentProject();
  if (proj.files.some((f) => f.name === file)) {
    if (proj.activeFile !== file) switchToFile(file, false);
    jumpToLine(line);
  }
});

els.stopBtn.addEventListener("click", async () => {
  if (isDebugActive()) {
    const ok = await confirmEndDebugSession(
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
  if (isDebugRunning() || (isDebugActive() && inflightId !== 0)) {
    const ok = await confirmEndDebugSession(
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
els.settingsReset.addEventListener("click", () => {
  applySettings(DEFAULT_SETTINGS);
  saveSettings();
});
els.clearDataBtn.addEventListener("click", () => {
  renderSavedData(els.clearDataList);
  els.clearDataMcp.classList.toggle("hidden", !mcpBridge);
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
  markDebugStale();
  scheduleSaveState();
  scheduleAutoCompile();
});

els.flagsInput.addEventListener("keydown", async (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    const willEnd =
      isDebugActive() &&
      (activeMode === "debug" || activeMode === "run" || isDebugRunning() || inflightId !== 0);
    if (willEnd) {
      const ok = await confirmEndDebugSession(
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

els.asmHexToggle.addEventListener("change", renderAsm);
els.asmNopToggle.addEventListener("change", renderAsm);
els.asmColorToggle.addEventListener("change", () => {
  activeTrackedKey = null;
  renderAsm();
  renderSsa();
  renderEditorLineBands();
  lastLineNumberKey = "";
  updateLineNumbers();
});

// Both output views link their mapped rows to the source lines.
for (const pre of [els.asmPre, els.ssaPre]) {
  pre.addEventListener("mouseover", (e) => {
    const row = e.target.closest(".asm-line[data-src-file][data-src-line]");
    setActiveTrackedKey(row ? srcLineKey(row.dataset.srcFile, Number(row.dataset.srcLine)) : null);
  });
  pre.addEventListener("mouseleave", () => setActiveTrackedKey(null));
  pre.addEventListener("click", (e) => {
    const row = e.target.closest(".asm-line[data-src-file][data-src-line]");
    if (!row || !isLineTrackingVisible()) return;
    const targetFile = row.dataset.srcFile;
    const targetLine = Number(row.dataset.srcLine);
    if (!targetFile || !Number.isInteger(targetLine) || targetLine <= 0) return;
    const proj = currentProject();
    if (proj.files.some((f) => f.name === targetFile)) {
      if (proj.activeFile !== targetFile) {
        switchToFile(targetFile, false);
      }
      setActiveTrackedKey(srcLineKey(targetFile, targetLine), { force: true });
      jumpToLine(targetLine);
    }
  });
}

els.lineNumbers.addEventListener("mouseover", (e) => {
  if (!isLineTrackingVisible()) return;
  const ln = e.target.closest(".ln[data-line]");
  if (!ln) return;
  setActiveTrackedKey(srcLineKey(currentFile().name, Number(ln.dataset.line)));
});
els.lineNumbers.addEventListener("mouseleave", () => setActiveTrackedKey(null));
// On a touch screen a tap on a line number toggles its breakpoint, as the dot
// is smaller than a finger; tapping the code selects the line to track.
const coarsePointer = window.matchMedia?.("(pointer: coarse)");

els.lineNumbers.addEventListener("click", (e) => {
  const ln = e.target.closest(".ln[data-line]");
  if (!ln) return;
  const line = Number(ln.dataset.line);
  const hitDot = Boolean(e.target.closest(".ln-bp")) || Boolean(coarsePointer?.matches);
  if (isLineTrackingVisible() && !hitDot && !e.shiftKey) {
    setActiveTrackedKey(srcLineKey(currentFile().name, line), { scrollAsm: true });
    return;
  }
  toggleBreakpoint(currentFile().name, line);
});

function trackEditorCursorLine(scrollAsm = false) {
  if (!isLineTrackingVisible()) return;
  const pos = els.codeEditor.selectionStart || 0;
  const line = countLines(els.codeEditor.value.slice(0, pos));
  setActiveTrackedKey(srcLineKey(currentFile().name, line), { scrollAsm });
}

els.codeEditor.addEventListener("click", () => {
  trackEditorCursorLine(true);
  syncBreakpointToggle();
});
els.codeEditor.addEventListener("keyup", (e) => {
  syncBreakpointToggle();
  if (e.key === "ArrowUp" || e.key === "ArrowDown" || e.key === "ArrowLeft" || e.key === "ArrowRight" || e.key === "Home" || e.key === "End" || e.key === "PageUp" || e.key === "PageDown") {
    trackEditorCursorLine(true);
  }
});
els.codeEditor.addEventListener("mousemove", (e) => {
  if (!isLineTrackingVisible()) return;
  const rect = els.codeEditor.getBoundingClientRect();
  const metrics = editorMetrics();
  const y = e.clientY - rect.top + els.codeEditor.scrollTop - metrics.top;
  if (y < 0) {
    setActiveTrackedKey(null);
    return;
  }
  const line = Math.floor(y / metrics.line) + 1;
  setActiveTrackedKey(srcLineKey(currentFile().name, line));
});
els.codeEditor.addEventListener("mouseleave", () => setActiveTrackedKey(null));

els.copyBtn.addEventListener("click", () => {
  const text =
    activeMode === "asm"
      ? lastAsmText
      : activeMode === "ssa"
        ? lastSsaText
        : activeMode === "pp"
          ? lastPpText
          : activeMode === "debug"
            ? debugState.stdout + (debugState.stderr ? `\n--- stderr ---\n${debugState.stderr}` : "")
            : activeMode === "build" && lastBinary
              ? `${lastBinary.name} (${lastBinary.format}, ${lastBinary.bytes.length} B)\n\n${lastBinary.hexPreview}`
              : lastStdout + (lastStderr ? `\n--- stderr ---\n${lastStderr}` : "");
  copyWithFeedback(els.copyBtn, text, "Copy");
});

els.codeEditor.addEventListener("input", () => {
  if (els.codeEditor.readOnly) {
    els.codeEditor.value = currentFile().content;
    notifyReadonlyEditor();
    return;
  }
  invalidateAsmLineMap();
  const preProj = currentProject();
  const preFile = currentFile();
  const prevText = preFile.content;
  const maxForThisFile = maxFileBytes(preProj, preFile.name);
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
  const fileBps = breakpoints.get(preFile.name);
  if (fileBps && adjustBreakpointsForEdit(fileBps, prevText, nextText, els.codeEditor.selectionEnd)) {
    if (fileBps.size === 0) breakpoints.delete(preFile.name);
    if (activeMode === "debug") renderDebugUI();
  }
  currentFile().content = nextText;
  updateSizeMeter();
  updateLineNumbers();
  updateCodeHighlight();
  scheduleSaveState();
  scheduleAutoCompile();
});

els.codeEditor.addEventListener("paste", (e) => {
  if (els.codeEditor.readOnly) {
    e.preventDefault();
    notifyReadonlyEditor();
  }
});

els.codeEditor.addEventListener("cut", (e) => {
  if (els.codeEditor.readOnly) {
    e.preventDefault();
    notifyReadonlyEditor();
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
      notifyReadonlyEditor();
      return;
    }
    const isEditKey =
      !e.ctrlKey &&
      !e.metaKey &&
      !e.altKey &&
      (e.key.length === 1 || e.key === "Backspace" || e.key === "Delete" || e.key === "Enter");
    if (isEditKey) {
      notifyReadonlyEditor();
    }
    return;
  }
  if (e.key === "Tab") {
    e.preventDefault();
    const start = els.codeEditor.selectionStart;
    const end = els.codeEditor.selectionEnd;
    const val = els.codeEditor.value;
    const next = val.slice(0, start) + "    " + val.slice(end);
    const maxForThisFile = maxFileBytes(currentProject(), currentFile().name);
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
    toggleBreakpointAtCaret();
    return;
  }
  // Only capture F5/F10/F11 when a debug session is active so F5 keeps normal browser reload when idle.
  if (!isDebugActive() || inFormControl) return;
  if (e.key === "F5" && e.shiftKey) {
    e.preventDefault();
    stopDebugSession();
  } else if (e.key === "F5") {
    e.preventDefault();
    sendDebugStep("continue");
  } else if (e.key === "F10") {
    e.preventDefault();
    sendDebugStep("step_over");
  } else if (e.key === "F11" && e.shiftKey) {
    e.preventDefault();
    sendDebugStep("step_out");
  } else if (e.key === "F11") {
    e.preventDefault();
    sendDebugStep("step_into");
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
    if (isDebugActive()) {
      const ok = await confirmEndDebugSession(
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

function runAndWaitForAi(requestedMode) {
  const mode =
    requestedMode && VALID_MODES.has(requestedMode) && requestedMode !== "debug"
      ? requestedMode
      : activeMode === "debug"
        ? "run"
        : activeMode;

  const proj = currentProject();
  currentFile().content = els.codeEditor.value;

  if (isDebugActive() && mode === "run") {
    return Promise.resolve({
      ok: false,
      mode,
      error: "Active debug session is running. Stop debugging before running.",
      diagnostics: [],
    });
  }
  if (!isCompilableLang()) {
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

  selectMode(mode, false, false);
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
    }, (settings.runTimeoutSec + 6) * 1000);
    execute(mode, { download: false });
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
        fn({ ok: false, mode: activeMode, error: reason, diagnostics: [] });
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
  const bps = collectBreakpointsList().map((bp) => {
    const res = debugState.resolvedBps.get(bpKey(bp.file, bp.line));
    return res
      ? { file: bp.file, requested_line: bp.line, resolved_line: res.resolved_line, verified: Boolean(res.verified) }
      : { file: bp.file, requested_line: bp.line, verified: false };
  });
  return {
    ok: !(debugState.status === "idle" && debugState.error),
    status: debugState.status,
    reason: debugState.reason || null,
    location: debugState.location || null,
    source_context: formatSourceContext(currentProject().files, debugState.location, 2) || null,
    steps: debugState.steps,
    exit_code: debugState.exitCode,
    error: debugState.error || null,
    breakpoints: bps,
    frames: debugState.frames.slice(0, 32),
    selected_frame: debugState.selectedFrameIdx,
    variables: debugState.variables || null,
    stdout: debugState.stdout.slice(0, 8192),
    stderr: debugState.stderr.slice(0, 4096),
    diagnostics: lastDiagnostics.slice(0, 20),
  };
}

function waitForDebugEvent(timeoutMs = Math.max(5000, settings.runTimeoutSec * 1000)) {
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
      if (isDebugRunning()) stopDebugSession();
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
    breakpoints.clear();
    debugState.resolvedBps.clear();
  }
  let total = 0;
  for (const lines of breakpoints.values()) total += lines.size;
  for (const bp of list) {
    if (total >= MAX_BREAKPOINTS) break;
    const cleanFile = sanitizeFilename(bp?.file);
    if (!cleanFile || !Number.isInteger(bp.line) || bp.line < 1) continue;
    let set = breakpoints.get(cleanFile);
    if (!set) {
      set = new Set();
      breakpoints.set(cleanFile, set);
    }
    if (!set.has(bp.line)) {
      set.add(bp.line);
      total++;
    }
  }
  renderDebugUI();
}

function initAiAssistant() {
  if (!els.aiPanel) return;

  const bridge = {
    snapshot() {
      syncCurrentProjectFromUI();
      const proj = currentProject();
      return {
        files: proj.files.map((f) => ({ name: f.name, content: f.content })),
        activeFile: proj.activeFile,
        target: els.targetSelect.value,
        binaryKind: els.binarySelect.value,
        flags: els.flagsInput.value,
        mode: activeMode,
        lang: activeLang,
        data: proj.data,
      };
    },

    restoreSnapshot(snap) {
      if (!snap || !Array.isArray(snap.files) || !snap.files.length) {
        return { ok: false, error: "Nothing to restore." };
      }
      if (isDebugActive()) {
        return { ok: false, error: "Stop the active debug session before undoing AI edits." };
      }
      if (!loadedFromShare && isPreviewOnly(snap)) {
        return { ok: false, error: "These edits were to an example that is not saved. Open it again instead." };
      }
      const proj = currentProject();
      proj.files = snap.files.map((f) => ({ name: f.name, content: f.content }));
      proj.data = snap.data;
      proj.activeFile = snap.activeFile;
      proj.target = snap.target;
      proj.binaryKind = snap.binaryKind;
      proj.flags = snap.flags;
      proj.mode = snap.mode;
      proj.lang = snap.lang;
      loadProjectIntoUI(proj, { triggerRun: false, persist: true });
      flashNotice("Restored project state from before AI edits");
      return { ok: true };
    },

    getProjectContext() {
      syncCurrentProjectFromUI();
      const proj = currentProject();
      const lines = [
        `Target: ${els.targetSelect.value}`,
        `Binary kind: ${els.binarySelect.value}`,
        `Mode: ${activeMode}`,
        `Flags: ${effectiveFlags() || "(none)"}`,
        `Active file: ${proj.activeFile}`,
        `Files (${proj.files.length}, ${projectTotalBytes(proj.files)} / ${maxProjectBytes(proj)} B):`,
      ];
      let budget = 24000;
      for (const f of proj.files) {
        const chunk = f.content.slice(0, budget);
        budget -= chunk.length;
        const truncated = chunk.length < f.content.length ? "\n/* ...truncated; call read_file for full text... */" : "";
        lines.push(`\n--- ${f.name} (${utf8ByteLength(f.content)} B) ---\n${chunk}${truncated}`);
        if (budget <= 0) break;
      }
      if (lastDiagnostics.length) {
        const diagLines = lastDiagnostics
          .slice(0, 20)
          .map((d) => `${d.file || proj.activeFile}:${d.line || 0}: ${d.severity}: ${d.text || d.rendered || d.message || ""}`);
        lines.push(`\nLatest diagnostics:\n${diagLines.join("\n")}`);
      }
      if (lastRunSummary && lastRunSummary.error) {
        lines.push(`\nLatest error: ${lastRunSummary.error}`);
      }
      const curBps = collectBreakpointsList();
      if (curBps.length || isDebugActive()) {
        const bpStr = curBps.map((b) => `${b.file}:${b.line}`).join(", ") || "(none)";
        lines.push(`\nDebugger: status=${debugState.status}, breakpoints=[${bpStr}]`);
        if (debugState.location) {
          lines.push(`Stopped at: ${debugState.location.file}:${debugState.location.line} (${debugState.reason || debugState.status})`);
        }
        if (debugState.frames.length) {
          lines.push(
            `Call stack: ${debugState.frames.slice(0, 8).map((fr) => `#${fr.index} ${fr.function}() at ${fr.file}:${fr.line}`).join(" -> ")}`
          );
        }
      }
      return lines.join("\n");
    },

    async executeTool(name, args = {}) {
      syncCurrentProjectFromUI();
      const proj = currentProject();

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
          : langs.includes(activeLang)
            ? activeLang
            : langs.includes("c")
              ? "c"
              : langs[0];
        if (!(await loadExample(ex.id, false, wantLang))) {
          return { ok: false, error: `Could not load the source of "${ex.id}".` };
        }
        saveState();
        const curProj = currentProject();
        return {
          ok: true,
          id: ex.id,
          name: ex.name,
          group_path: Array.isArray(ex.group) && ex.group.length ? ex.group.join("/") : "root",
          language: activeLang,
          available_languages: langs,
          target: els.targetSelect.value,
          binary_kind: els.binarySelect.value,
          flags: effectiveFlags(),
          mode: activeMode,
          active_file: curProj.activeFile,
          files: curProj.files.map((f) => ({ name: f.name, bytes: utf8ByteLength(f.content) })),
        };
      }

      if (name === "list_files") {
        return {
          ok: true,
          target: els.targetSelect.value,
          binary_kind: els.binarySelect.value,
          mode: activeMode,
          flags: effectiveFlags(),
          active_file: proj.activeFile,
          total_bytes: projectTotalBytes(proj.files),
          max_bytes: maxProjectBytes(proj),
          files: proj.files.map((f) => ({
            name: f.name,
            bytes: utf8ByteLength(f.content),
            lines: f.content ? f.content.split("\n").length : 0,
          })),
          diagnostics: lastDiagnostics.slice(0, 30),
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
        if (isDebugActive()) {
          return { ok: false, error: "Editor is read-only while debugging. Stop the debug session first." };
        }
        const clean = sanitizeFilename(args.name);
        if (!clean) {
          return { ok: false, error: "Invalid filename (use letters, digits, ., _, -, /)." };
        }
        const content = typeof args.content === "string" ? args.content : "";
        const existing = proj.files.find((f) => f.name.toLowerCase() === clean.toLowerCase());
        if (!existing && proj.files.length >= maxProjectFiles(proj)) {
          return { ok: false, error: `Project already has the maximum ${maxProjectFiles(proj)} files.` };
        }
        const newBytes = utf8ByteLength(content);
        const most = maxFileBytes(proj, existing?.name ?? clean);
        if (newBytes > most) {
          return {
            ok: false,
            error: `${clean} (${newBytes} B) would exceed the ${most} B the project's limit leaves it.`,
          };
        }

        markUserChange();
        const curProj = currentProject();
        const targetEntry = curProj.files.find((f) => f.name.toLowerCase() === clean.toLowerCase());
        if (targetEntry) {
          targetEntry.content = content;
          if (curProj.activeFile === targetEntry.name) {
            setEditorSource(content, true);
          } else {
            switchToFile(targetEntry.name, false);
            setEditorSource(content, true);
          }
        } else {
          curProj.files.push({ name: clean, content });
          curProj.activeFile = clean;
          setLang(langForFilename(clean, activeLang));
          els.codeEditor.scrollTop = 0;
          els.codeEditor.scrollLeft = 0;
          setEditorSource(content, true);
        }
        renderFileTabs();
        renderProjectSelect();
        saveState();
        return {
          ok: true,
          name: targetEntry ? targetEntry.name : clean,
          bytes: newBytes,
          total_bytes: projectTotalBytes(curProj.files),
        };
      }

      if (name === "edit_file") {
        if (isDebugActive()) {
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
        const most = maxFileBytes(proj, found.name);
        if (newBytes > most) {
          return {
            ok: false,
            error: `${found.name} (${newBytes} B) would exceed the ${most} B the project's limit leaves it.`,
          };
        }
        markUserChange();
        const curProj = currentProject();
        const targetEntry = curProj.files.find((f) => f.name.toLowerCase() === found.name.toLowerCase());
        targetEntry.content = nextText;
        if (curProj.activeFile === targetEntry.name) {
          setEditorSource(nextText, true);
        } else {
          switchToFile(targetEntry.name, false);
          setEditorSource(nextText, true);
        }
        renderFileTabs();
        renderProjectSelect();
        saveState();
        return {
          ok: true,
          name: targetEntry.name,
          edits_applied: editsApplied,
          bytes: newBytes,
          total_bytes: projectTotalBytes(curProj.files),
        };
      }

      if (name === "rename_file") {
        if (isDebugActive()) {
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
        markUserChange();
        const curProj = currentProject();
        const entry = curProj.files.find((f) => f.name === found.name);
        const prevName = entry.name;
        entry.name = clean;
        if (breakpoints.has(prevName)) {
          const moved = breakpoints.get(prevName);
          breakpoints.delete(prevName);
          breakpoints.set(clean, moved);
        }
        debugState.resolvedBps.clear();
        invalidateAsmLineMap();
        lastDiagnostics = [];
        renderDiagnostics([]);
        if (curProj.activeFile === prevName) {
          curProj.activeFile = clean;
          els.editorFilename.textContent = clean;
          setLang(langForFilename(clean, activeLang));
          updateCodeHighlight();
        }
        renderDebugUI();
        renderFileTabs();
        renderProjectSelect();
        saveState();
        return { ok: true, old_name: prevName, new_name: clean };
      }

      if (name === "delete_file") {
        if (isDebugActive()) {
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
        removeFileFromProject(found.name);
        return { ok: true, deleted: found.name };
      }

      if (name === "set_config") {
        if (isDebugActive()) {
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
        markUserChange();
        if (args.target) {
          els.targetSelect.value = args.target;
          stripTargetFlagsFromInput();
          if (!args.binary_kind && !isKindCompatible(els.binarySelect.value, args.target)) {
            els.binarySelect.value = "exe";
            stripBinaryKindFlagsFromInput();
          }
        }
        if (args.binary_kind) {
          els.binarySelect.value = args.binary_kind;
          stripBinaryKindFlagsFromInput();
        }
        if (typeof args.flags === "string") {
          els.flagsInput.value = args.flags;
          syncControlsFromFlags();
        } else {
          updateBinaryDropdownLabels();
          updateCliCountBadge();
        }
        if (args.mode) {
          selectMode(args.mode, false, false);
        }
        saveState();
        return {
          ok: true,
          target: els.targetSelect.value,
          binary_kind: els.binarySelect.value,
          flags: effectiveFlags(),
          mode: activeMode,
        };
      }

      if (name === "compile_or_run") {
        return await runAndWaitForAi(args.mode);
      }

      if (name === "debug_get_state") {
        return buildDebugSnapshotForAi();
      }

      const runAiDebugLoop = async ({ op, condition, maxHits, count, initialSnap = null, extra = {} }) => {
        const totalBudgetMs = Math.max(5000, settings.runTimeoutSec * 1000);
        const deadline = Date.now() + totalBudgetMs;
        const stepOnce = async () => {
          if (!wasmReady || inflightId !== 0) {
            return { ...buildDebugSnapshotForAi(), ok: false, error: "Compiler worker is busy; retry once ready." };
          }
          const rem = deadline - Date.now();
          if (rem <= 0) {
            if (isDebugRunning()) stopDebugSession();
            return { ...buildDebugSnapshotForAi(), ok: false, error: `Debugger condition/step loop timed out after ${Math.round(totalBudgetMs / 1000)}s.` };
          }
          const waitPromise = waitForDebugEvent(rem);
          sendDebugStep(op);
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
        if (isDebugActive()) {
          resetDebugState({ keepBreakpoints: true, notifyWorker: true });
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
            : collectBreakpointsList().length > 0
              ? "continue"
              : "pause";
        const started = startDebugSession({ startAction });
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
          stopDebugSession();
          return { ok: true, status: "stopped" };
        }
        if (op === "set_breakpoints") {
          const resolved = resolveBreakpointSpecs(proj.files, args.breakpoints ?? [], proj.activeFile);
          if (resolved.errors.length && !resolved.breakpoints.length) {
            return { ok: false, error: resolved.errors.join(" ") };
          }
          applyBreakpointsFromList(resolved.breakpoints, { replace: true });
          if (isDebugActive() && debugState.status !== "starting") {
            const wid = nextReplyWaiterId++;
            if (syncLiveBreakpoints({ waiterId: wid })) {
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
          if (debugState.status !== "paused" && debugState.status !== "faulted") {
            return { ok: false, error: `Debugger is ${debugState.status}; must be paused or faulted to inspect frame_vars.` };
          }
          const idx = Math.max(0, Number(args.frame_index) || 0);
          if (!debugState.frames.some((f) => f.index === idx)) {
            return { ok: false, error: `Frame #${idx} not found (available frames: 0..${Math.max(0, debugState.frames.length - 1)}).` };
          }
          const wid = nextReplyWaiterId++;
          if (!selectDebugFrame(idx, wid)) {
            return { ok: false, error: "Debugger worker is not ready." };
          }
          const reply = await waitForDebugReply("frame_vars", wid);
          if (!reply.data?.ok) {
            return { ok: false, error: reply.data?.error || "Failed to read frame variables." };
          }
          return buildDebugSnapshotForAi();
        }
        if (op === "expand") {
          if (debugState.status !== "paused" && debugState.status !== "faulted") {
            return { ok: false, error: `Debugger is ${debugState.status}; must be paused or faulted to expand variables.` };
          }
          if (!worker || !wasmReady) {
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
          postDebugCmd("expand", { expand: ref, meta: { path: "__ai_expand__", seq: debugState.stepSeq, waiterId: wid } });
          const reply = await replyPromise;
          if (!reply.data?.ok) {
            return { ok: false, error: reply.data?.error || "Failed to expand variable." };
          }
          return { ok: true, children: Array.isArray(reply.data.children) ? reply.data.children : [] };
        }
        // continue | step_over | step_into | step_out
        if (debugState.status !== "paused") {
          return {
            ok: false,
            error: `Debugger is ${debugState.status}; call debug_start first or stop a finished session.`,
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
    syncCurrentProjectFromUI();
    return {
      cliOpen,
      activeProjectId: projectStore.activeProjectId,
      projects: projectStore.projects.map((p) => ({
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
        mode: signMode,
        cn: els.signCnInput.value.trim() || "badc Playground Code Signing",
      },
      breakpoints: collectBreakpointsList(),
      ui: {
        theme: settings.theme,
        uiScale: settings.uiScale,
        editorFontSize: settings.editorFontSize,
        runTimeoutSec: settings.runTimeoutSec,
        aiOpen: Boolean(aiPanel?.isOpen()),
      },
    };
  }

  async function pushNow() {
    if (applying) return;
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
    if (ev.reason === "hello") {
      if (loadedFromShare) {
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
      const wasShared = loadedFromShare;
      if (wasShared) leaveSharePreview();
      else syncCurrentProjectFromUI();
      const prevSig = wasShared ? "" : projectSig(currentProject());
      projectStore.projects = snap.projects.map((p) => makeDefaultProject(p));
      projectStore.activeProjectId = projectStore.projects.some((p) => p.id === snap.activeProjectId)
        ? snap.activeProjectId
        : projectStore.projects[0].id;
      const nextProj = currentProject();
      const projectChanged = wasShared || prevSig !== projectSig(nextProj);
      if (typeof snap.cliOpen === "boolean" && snap.cliOpen !== cliOpen) {
        setCliOpen(snap.cliOpen);
      }
      if (snap.signing && typeof snap.signing === "object") {
        if (typeof snap.signing.cn === "string" && snap.signing.cn.trim()) {
          els.signCnInput.value = snap.signing.cn.trim();
        }
        if (["off", "self-signed", "existing"].includes(snap.signing.mode)) {
          signMode = snap.signing.mode;
          els.signSelect.value = signMode;
          updateSigningControls();
        }
      }
      if (snap.ui && typeof snap.ui === "object") {
        const nextSettings = { ...settings };
        let changedSettings = false;
        if (typeof snap.ui.theme === "string" && snap.ui.theme !== settings.theme) {
          nextSettings.theme = snap.ui.theme;
          changedSettings = true;
        }
        if (typeof snap.ui.uiScale === "string" && snap.ui.uiScale !== settings.uiScale) {
          nextSettings.uiScale = snap.ui.uiScale;
          changedSettings = true;
        }
        if (typeof snap.ui.editorFontSize === "string" && snap.ui.editorFontSize !== settings.editorFontSize) {
          nextSettings.editorFontSize = snap.ui.editorFontSize;
          changedSettings = true;
        }
        if (
          typeof snap.ui.runTimeoutSec === "number" &&
          Number.isFinite(snap.ui.runTimeoutSec) &&
          snap.ui.runTimeoutSec >= 1 &&
          snap.ui.runTimeoutSec <= 120 &&
          snap.ui.runTimeoutSec !== settings.runTimeoutSec
        ) {
          nextSettings.runTimeoutSec = Math.round(snap.ui.runTimeoutSec);
          changedSettings = true;
        }
        if (changedSettings) {
          applySettings(nextSettings);
          saveSettings();
        }
        if (typeof snap.ui.aiOpen === "boolean" && aiPanel && aiPanel.isOpen() !== snap.ui.aiOpen) {
          aiPanel.setOpen(snap.ui.aiOpen, { persist: true, focus: false });
        }
      }
      if (projectChanged || ev.autoRun) {
        loadProjectIntoUI(nextProj, { triggerRun: Boolean(ev.autoRun), persist: false });
      } else {
        renderProjectSelect();
      }
      if (Array.isArray(snap.breakpoints)) {
        applyBreakpointsFromList(snap.breakpoints, { replace: true });
        syncLiveBreakpoints();
      }
      updateSigningControls();
      projectStore.cliOpen = cliOpen;
      saveProjectStore(projectStore);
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

// Boot
async function boot() {
  initExamples();
  document.getElementById("help-saved-limit").textContent = SAVED_LIMITS;
  document.getElementById("help-project-limit").textContent = `${MAX_PROJECT_BYTES / 1024} KiB in ${MAX_PROJECT_FILES} files`;
  setupSplitter();
  initAiAssistant();

  const loaded = loadProjectStore(MAX_SAVED_BYTES);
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

  const shared = await applyShareFromHash(false);
  if (shared !== true) {
    loadProjectIntoUI(currentProject(), { triggerRun: false, persist: false });
    // Loading the project clears the notice that rejected the link.
    if (shared) flashNotice(shared, true);
  }

  initMcpBridge();
  spawnWorker({ autoRun: true });
}

boot();
