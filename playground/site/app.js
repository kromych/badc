import { LANGUAGES, highlightCode } from "./highlight.js";
import {
  MAX_FILENAME_LEN,
  MAX_PROJECT_FILES,
  MAX_PROJECT_NAME_LEN,
  MAX_PROJECTS,
  defaultFilenameForLang,
  isCompilableFilename,
  langForFilename,
  loadProjectStore,
  makeDefaultProject,
  nextAvailableFilename,
  projectTotalBytes,
  sanitizeFilename,
  sanitizeProjectName,
  saveProjectStore,
  utf8ByteLength,
} from "./projects.js";
import {
  MAX_SOURCE_BYTES,
  VALID_MODES,
  decodeShareHash,
  encodeShareHash,
  hasShareHash,
} from "./share.js";
import {
  generateSelfSignedIdentity,
  importPemIdentity,
  signBinary,
  signingKindFor,
} from "./sign.js";
import {
  BINARY_KINDS,
  EXAMPLES,
  LANGUAGE_STARTERS,
  TARGET_META,
  exampleLanguages,
  exampleVariant,
  getAsmStarter,
  getStarter,
  isKindCompatible,
  isStarterSource,
} from "./starters.js";
import {
  buildProjectZip,
  importProjectFile,
  serializeBackupJson,
  serializeProjectJson,
  slugifyFilename,
} from "./transfer.js";

const SETTINGS_KEY = "badc_playground_settings_v1";
// The theme choice saved before SETTINGS_KEY existed; read once to migrate.
const LEGACY_THEME_KEY = "badc_playground_theme_v1";
// Select-backed values are the select's option values.
const DEFAULT_SETTINGS = Object.freeze({
  theme: "system",
  uiScale: "1",
  editorFont: "system",
  editorFontSize: "13",
  runTimeoutSec: 10,
});
const WORKER_URL = new URL("./worker.js", import.meta.url);
const WASM_URL = new URL("./badc_playground.wasm", import.meta.url).href;

const systemLightQuery = window.matchMedia?.("(prefers-color-scheme: light)") ?? null;
const moreContrastQuery = window.matchMedia?.("(prefers-contrast: more)") ?? null;

const els = {
  versionBadge: document.getElementById("version-badge"),
  exampleSelect: document.getElementById("example-select"),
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
  stopBtn: document.getElementById("stop-btn"),
  downloadBtn: document.getElementById("download-btn"),
  shareBtn: document.getElementById("share-btn"),
  cliToggleBtn: document.getElementById("cli-toggle-btn"),
  cliCount: document.getElementById("cli-count"),
  themeColorMeta: document.querySelector('meta[name="theme-color"]'),
  settingsBtn: document.getElementById("settings-btn"),
  settingsDialog: document.getElementById("settings-dialog"),
  setTheme: document.getElementById("set-theme"),
  setUiScale: document.getElementById("set-ui-scale"),
  setEditorFont: document.getElementById("set-editor-font"),
  setEditorSize: document.getElementById("set-editor-size"),
  setRunTimeout: document.getElementById("set-run-timeout"),
  settingsReset: document.getElementById("settings-reset"),
  helpBtn: document.getElementById("help-btn"),
  aboutBtn: document.getElementById("about-btn"),
  helpDialog: document.getElementById("help-dialog"),
  aboutDialog: document.getElementById("about-dialog"),
  aboutVersion: document.getElementById("about-version"),
  signKeyDialog: document.getElementById("sign-key-dialog"),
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
  runNote: document.getElementById("run-note"),
  runError: document.getElementById("run-error"),
  stdoutPre: document.getElementById("stdout-pre"),
  stderrSection: document.getElementById("stderr-section"),
  stderrPre: document.getElementById("stderr-pre"),
  runEmpty: document.getElementById("run-empty"),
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

let projectStore = { cliOpen: false, activeProjectId: "p_default", projects: [makeDefaultProject({ id: "p_default", name: "Default" })] };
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
  if (!isLineTrackingVisible()) return;
  const fileName = currentFile().name;
  const perFile = trackedMap().srcByFile.get(fileName);
  if (!perFile || perFile.size === 0) return;
  const maxLines = countLines(els.codeEditor.value);
  const metrics = editorMetrics();
  let html = "";
  for (const [line, band] of perFile) {
    if (line < 1 || line > maxLines) continue;
    const top = (line - 1) * metrics.line + metrics.top;
    const active = activeTrackedKey === srcLineKey(fileName, line) ? " active-track" : "";
    html += `<div class="editor-band band-${band}${active}" data-line="${line}" style="top:${top}px"></div>`;
  }
  els.editorLineBands.innerHTML = html;
  for (const el of els.editorLineBands.children) {
    const ln = Number(el.dataset.line);
    bandElemByLine.set(ln, el);
    if (el.classList.contains("active-track")) activeTrackedElems.push(el);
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
  els.editorLineBands.innerHTML = "";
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

function otherFilesBytes(proj, excludeName) {
  let total = 0;
  for (const f of proj.files) {
    if (f.name !== excludeName) total += utf8ByteLength(f.content);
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
  if (proj.files.length > 1) {
    const compCount = proj.files.filter((f) => isCompilableFilename(f.name)).length;
    return `${proj.files.length} files (${compCount} compilable) \u00b7 Ctrl/Cmd+Enter \u00b7 32 KiB total`;
  }
  if (activeLang === "asm") {
    return "Assembled by badc (-x assembler) \u00b7 Ctrl/Cmd+Enter";
  }
  if (activeLang !== "c") {
    return `${LANGUAGES[activeLang].label} frontend \u00b7 Ctrl/Cmd+Enter \u00b7 32 KiB max`;
  }
  return "Ctrl/Cmd+Enter to execute \u00b7 32 KiB max";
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
  const bar = getComputedStyle(root).getPropertyValue("--bg-elev").trim();
  if (bar && els.themeColorMeta) els.themeColorMeta.setAttribute("content", bar);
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
  };
}

function saveSettings() {
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage errors.
  }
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
  if (wasmReady && isCompilableLang() && activeMode === "build") {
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
  els.downloadBtn.disabled = !wasmReady || busy;
  els.sharedRunBtn.disabled = !wasmReady || busy;
  els.stopBtn.classList.toggle("hidden", !busy);
}

function hideSharedRunGate() {
  els.sharedRunGate.classList.add("hidden");
}

function clearRunOutput() {
  lastStdout = "";
  lastStderr = "";
  els.stdoutPre.textContent = "";
  els.stderrPre.textContent = "";
  els.stderrSection.classList.add("hidden");
  els.runError.classList.add("hidden");
  els.runNote.classList.add("hidden");
}

function showSharedRunGate() {
  clearRunOutput();
  els.runEmpty.classList.add("hidden");
  els.sharedRunGate.classList.remove("hidden");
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

function terminateWorker() {
  clearTimeout(runTimeout);
  runTimeout = null;
  if (streamRaf) {
    cancelAnimationFrame(streamRaf);
    streamRaf = 0;
  }
  buildRenderSeq++;
  inflightId = 0;
  pendingDownload = false;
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

function spawnWorker({ autoRun = false, queuedRequest = null } = {}) {
  terminateWorker();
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
  const w = new Worker(WORKER_URL);
  worker = w;
  w.onmessage = (event) => {
    if (gen !== workerGen) return;
    handleWorkerMessage(event);
  };
  w.onerror = (err) => {
    if (gen !== workerGen) return;
    showAbortMessage("err", "worker trap", `WebAssembly trap: ${err.message || "execution aborted"}`);
    spawnWorker({ autoRun: false });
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
          if (loadedFromShare && activeMode === "run") {
            showSharedRunGate();
          } else {
            execute(activeMode, { download: false });
          }
        }
      } else {
        execute(next.mode, next.opts);
      }
    }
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
    return;
  }

  if (msg.type === "result") {
    if (msg.id !== inflightId) return;
    clearTimeout(runTimeout);
    if (streamRaf) {
      cancelAnimationFrame(streamRaf);
      flushStreamDom();
    }
    const shouldDownload = pendingDownload;
    const resultRev = inflightRev;
    inflightId = 0;
    pendingDownload = false;
    setBusy(false);
    renderResult(msg.meta, msg.binary, shouldDownload, resultRev);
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
      if (!lastStdout && !lastStderr) els.stdoutPre.textContent = "(no output)";
    } else {
      setStatus("err", "failed");
      els.runError.textContent = meta.error || "Execution failed";
      els.runError.classList.remove("hidden");
    }
    if (els.optSelect.value === "O") {
      els.runNote.textContent =
        "Note: Run uses badc's SSA interpreter (unoptimized SSA). -O applies to Assembly, SSA IR, and Download Binary.";
      els.runNote.classList.remove("hidden");
    } else {
      els.runNote.classList.add("hidden");
    }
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
        els.ppPre.innerHTML = highlightCode(lastPpText, activeLang === "asm" ? "asm" : "c");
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
      loc.textContent =
        d.file && (multi || (matchedFile && matchedFile.name !== proj.activeFile))
          ? `${d.file}:${d.line}`
          : `line ${d.line}`;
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
  els.codeHighlight.innerHTML = highlightCode(els.codeEditor.value, activeLang);
  syncEditorScroll();
}

function syncEditorScroll() {
  const top = els.codeEditor.scrollTop;
  const left = els.codeEditor.scrollLeft;
  els.lineNumbers.scrollTop = top;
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

function execute(mode, opts = {}) {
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
  if (totalBytes > MAX_SOURCE_BYTES) {
    setStatus("err", "too large");
    flashNotice(`Project source is ${totalBytes} B (limit: ${MAX_SOURCE_BYTES} B)`, true);
    return;
  }

  // If the worker is stuck in a previous run, kill it and run the new request on a fresh worker.
  if (inflightId !== 0) {
    spawnWorker({ queuedRequest: { mode, opts } });
    return;
  }
  if (!wasmReady) {
    pendingAfterReady = { mode, opts };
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

  clearTimeout(runTimeout);
  const limitSec = settings.runTimeoutSec;
  runTimeout = setTimeout(() => {
    if (inflightId !== id) return;
    if (streamRaf) {
      cancelAnimationFrame(streamRaf);
      flushStreamDom();
    }
    showAbortMessage(
      "err",
      "timed out",
      `Execution stopped after the ${limitSec}s time limit (possible infinite loop; the limit is in Settings).`
    );
    spawnWorker({ autoRun: false });
  }, limitSec * 1000);

  worker.postMessage({
    type: "run",
    id,
    mode,
    target: els.targetSelect.value,
    binaryKind: els.binarySelect.value,
    flags: effectiveFlags(),
    source: currentFile().content,
    activeFile: proj.activeFile,
    files: proj.files.map((f) => ({ name: f.name, content: f.content })),
  });
}

function selectMode(mode, triggerRun = true, persist = true) {
  activeMode = VALID_MODES.has(mode) ? mode : "run";
  els.outputSelect.value = activeMode;
  for (const tab of els.tabs) {
    const isAct = tab.dataset.mode === activeMode;
    tab.classList.toggle("active", isAct);
    tab.setAttribute("aria-selected", String(isAct));
  }
  els.runView.classList.toggle("hidden", activeMode !== "run");
  els.asmView.classList.toggle("hidden", activeMode !== "asm");
  els.ssaView.classList.toggle("hidden", activeMode !== "ssa");
  els.ppView.classList.toggle("hidden", activeMode !== "pp");
  els.buildView.classList.toggle("hidden", activeMode !== "build");
  els.asmHexWrap.classList.toggle("hidden", activeMode !== "asm");
  els.asmNopWrap.classList.toggle("hidden", activeMode !== "asm");
  els.asmColorWrap.classList.toggle("hidden", activeMode !== "asm" && activeMode !== "ssa");
  if (activeMode !== "run") {
    hideSharedRunGate();
  }
  if (activeMode !== "asm" && activeMode !== "ssa") {
    els.editorLineBands.innerHTML = "";
    activeTrackedKey = null;
    lastLineNumberKey = "";
    updateLineNumbers();
  } else {
    renderEditorLineBands();
    lastLineNumberKey = "";
    updateLineNumbers();
  }
  if (activeMode === "build") els.binaryBanner.classList.add("hidden");
  els.downloadBtn.classList.toggle("hidden", activeMode === "build");

  const labelMap = {
    run: ["\u25b6", "Run"],
    asm: ["\u25b6", "Compile Asm"],
    ssa: ["\u25b6", "Dump SSA"],
    pp: ["\u25b6", "Preprocess"],
    build: ["\u21e9", "Build & Download"],
  };
  const [icon, label] = labelMap[activeMode];
  els.runBtnIcon.textContent = icon;
  els.runBtnLabel.textContent = label;

  if (persist) saveState();
  if (triggerRun && wasmReady && isCompilableLang()) {
    execute(activeMode, { download: false });
  }
}

function updateSizeMeter() {
  const proj = currentProject();
  const bytes = projectTotalBytes(proj.files);
  els.sizeMeter.textContent = `${bytes} / ${MAX_SOURCE_BYTES} B`;
  els.sizeMeter.classList.toggle("warn", bytes >= MAX_SOURCE_BYTES * 0.875 && bytes < MAX_SOURCE_BYTES);
  els.sizeMeter.classList.toggle("full", bytes >= MAX_SOURCE_BYTES);
  if (proj.files.length > 1) {
    const breakdown = proj.files.map((f) => `${f.name}: ${utf8ByteLength(f.content)} B`).join(" \u00b7 ");
    els.sizeMeter.title = `Total project size (max ${MAX_SOURCE_BYTES} B): ${breakdown}`;
  } else {
    els.sizeMeter.title = `Maximum source size is ${MAX_SOURCE_BYTES} UTF-8 bytes (32 KiB)`;
  }
}

function countLines(str) {
  let count = 1;
  let idx = -1;
  while ((idx = str.indexOf("\n", idx + 1)) !== -1) count++;
  return count;
}

function updateLineNumbers() {
  const count = countLines(els.codeEditor.value);
  const activeFileName = currentProject().activeFile;
  const mappedLines = isLineTrackingVisible() ? trackedMap().srcByFile.get(activeFileName) : null;
  const diagByLine = new Map();
  for (const d of lastDiagnostics) {
    if (!Number.isInteger(d.line) || d.line <= 0) continue;
    if (!diagMatchesActiveFile(d)) continue;
    if (diagByLine.get(d.line) !== "error") diagByLine.set(d.line, d.severity);
  }
  let key = `${activeFileName}|${count}|${mappedLines ? mappedLines.size : 0}`;
  for (const [ln, sev] of diagByLine) key += `|${ln}:${sev}`;
  if (key === lastLineNumberKey) {
    els.lineNumbers.scrollTop = els.codeEditor.scrollTop;
    return;
  }
  lastLineNumberKey = key;
  let html = "";
  for (let i = 1; i <= count; i++) {
    const sev = diagByLine.get(i);
    let cls = sev === "error" ? "ln diag-err" : sev === "warning" ? "ln diag-warn" : "ln";
    if (mappedLines && mappedLines.has(i)) cls += " src-mapped";
    if (activeTrackedKey === srcLineKey(activeFileName, i)) cls += " active-track";
    html += `<div class="${cls}" data-line="${i}">${i}</div>`;
  }
  els.lineNumbers.innerHTML = html;
  const activeLn = els.lineNumbers.querySelector(".ln.active-track");
  if (activeLn) activeTrackedElems.push(activeLn);
  els.lineNumbers.scrollTop = els.codeEditor.scrollTop;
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

function clearShareHash() {
  if (hasShareHash(window.location.hash)) {
    history.replaceState(null, "", window.location.pathname + window.location.search);
  }
}

function leaveSharePreview() {
  loadedFromShare = false;
  sharedPreviewProject = null;
  hideSharedRunGate();
  if (activeMode === "run" && !lastStdout && !lastStderr && els.runError.classList.contains("hidden")) {
    els.runEmpty.classList.remove("hidden");
  }
  els.shareBar.classList.add("hidden");
  els.shareSaveProjectBtn.classList.add("hidden");
  clearShareHash();
}

function uniqueProjectName(baseName, excludeId = null) {
  const clean = sanitizeProjectName(baseName, "Untitled");
  const used = new Set(
    projectStore.projects
      .filter((p) => p.id !== excludeId)
      .map((p) => p.name.toLowerCase())
  );
  if (!used.has(clean.toLowerCase())) return clean;
  for (let n = 2; n <= 99; n++) {
    const suffix = ` ${n}`;
    const cand = `${clean.slice(0, MAX_PROJECT_NAME_LEN - suffix.length).trimEnd()}${suffix}`;
    if (!used.has(cand.toLowerCase())) return cand;
  }
  const tail = ` ${Date.now() % 1000}`;
  return `${clean.slice(0, MAX_PROJECT_NAME_LEN - tail.length).trimEnd()}${tail}`;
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
  els.exampleSelect.value = "";
  if (loadedFromShare) {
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
  proj.mode = activeMode;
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

function renderFileTabs() {
  const proj = currentProject();
  els.fileTabs.innerHTML = "";
  const canClose = proj.files.length > 1;

  for (const file of proj.files) {
    const isActive = file.name === proj.activeFile;
    const tab = document.createElement("div");
    tab.className = `file-tab${isActive ? " active" : ""}`;
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-selected", String(isActive));
    tab.tabIndex = 0;
    tab.title = `${file.name} \u2014 double-click to rename`;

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
      }
    });
    nameSpan.addEventListener("dblclick", (e) => {
      e.stopPropagation();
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

    els.fileTabs.appendChild(tab);
  }
  els.addFileBtn.disabled = proj.files.length >= MAX_PROJECT_FILES;
}

function startInlineFileRename(tabEl, oldName) {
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
    if (curProj.activeFile === oldName) {
      curProj.activeFile = clean;
      setLang(langForFilename(clean, activeLang));
      updateCodeHighlight();
    }
    invalidateAsmLineMap();
    lastDiagnostics = [];
    renderDiagnostics([]);
    updateLineNumbers();
    renderFileTabs();
    renderProjectSelect();
    updateSizeMeter();
    saveState();
    if (wasmReady && isCompilableLang() && activeMode !== "run") {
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
  if (activeMode === "pp" && wasmReady && isCompilableLang()) {
    execute("pp", { download: false });
  }
}

function defaultContentForNewFile(name, existingFiles) {
  const lower = name.toLowerCase();
  if (lower.endsWith(".h") || lower.endsWith(".hpp")) {
    return `#pragma once\n\n`;
  }
  if (name.endsWith(".S") || name.endsWith(".sx")) {
    return `#if defined(__APPLE__)\n#  define SYM(x) _##x\n#else\n#  define SYM(x) x\n#endif\n\n.text\n.globl SYM(helper_asm)\nSYM(helper_asm):\n    ret\n`;
  }
  if (lower.endsWith(".s") || lower.endsWith(".asm")) {
    return `.text\n.globl helper_asm\nhelper_asm:\n    ret\n`;
  }
  if (lower.endsWith(".c")) {
    const firstHeader = existingFiles.find((f) => f.name.toLowerCase().endsWith(".h"));
    return firstHeader ? `#include "${firstHeader.name}"\n\n` : `/* ${name} */\n`;
  }
  return "";
}

function addFileToProject(rawName) {
  const clean = sanitizeFilename(rawName);
  if (!clean) {
    flashNotice("Invalid filename (use letters, digits, ., _, -, /; no '..')", true);
    return false;
  }
  const checkProj = currentProject();
  if (checkProj.files.length >= MAX_PROJECT_FILES) {
    flashNotice(`Maximum of ${MAX_PROJECT_FILES} files per project reached`, true);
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
  const remain = Math.max(0, MAX_SOURCE_BYTES - projectTotalBytes(proj.files));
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
  const checkProj = currentProject();
  if (checkProj.files.length <= 1) return;
  markUserChange();
  const proj = currentProject();
  currentFile().content = els.codeEditor.value;
  const idx = proj.files.findIndex((f) => f.name === filename);
  if (idx < 0) return;
  proj.files.splice(idx, 1);
  if (proj.activeFile === filename) {
    const nextFile = proj.files[Math.max(0, idx - 1)];
    proj.activeFile = nextFile.name;
    setLang(langForFilename(nextFile.name, activeLang));
    els.codeEditor.value = nextFile.content;
    els.codeEditor.scrollTop = 0;
    els.codeEditor.scrollLeft = 0;
  }
  invalidateAsmLineMap();
  lastDiagnostics = [];
  renderDiagnostics([]);
  updateSizeMeter();
  updateLineNumbers();
  updateCodeHighlight();
  renderFileTabs();
  renderProjectSelect();
  saveState();
  if (wasmReady && isCompilableLang() && activeMode !== "run") {
    execute(activeMode, { download: false });
  }
}

function loadProjectIntoUI(proj, { triggerRun = false, persist = false } = {}) {
  closeProjectNameForm();
  closeNewFileForm();
  hideSharedRunGate();
  els.exampleSelect.value = "";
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
  const bootMode = projectHasAsmUnits() && proj.mode === "run" ? "build" : proj.mode || "run";
  selectMode(bootMode, triggerRun, persist);
}

function maybeSwapStarterForSelection() {
  const proj = currentProject();
  if (proj.files.length !== 1 || !isStarterSource(els.codeEditor.value)) return false;
  if (activeLang === "asm") {
    setEditorSource(getAsmStarter(els.targetSelect.value));
    return true;
  }
  if (activeLang !== "c") return false;
  const nextKind = els.binarySelect.value;
  const nextTarget = els.targetSelect.value;
  setEditorSource(getStarter(nextKind, nextTarget));
  if (nextKind !== "exe" && activeMode === "run") {
    selectMode("build", false, false);
  }
  return true;
}

function initExamples() {
  const placeholder = document.createElement("option");
  placeholder.value = "";
  placeholder.textContent = "Choose\u2026";
  placeholder.disabled = true;
  placeholder.selected = true;
  els.exampleSelect.appendChild(placeholder);
  for (const ex of EXAMPLES) {
    const opt = document.createElement("option");
    opt.value = ex.id;
    opt.textContent = ex.name;
    opt.title = exampleLanguages(ex).map((l) => LANGUAGES[l].label).join(", ");
    els.exampleSelect.appendChild(opt);
  }
}

// Load the example in `lang`, or in the first language it comes in when it
// has no version in `lang`.
function loadExample(id, autoRun = true, lang = activeLang) {
  const ex = EXAMPLES.find((e) => e.id === id) || EXAMPLES[0];
  const target = ex.target || "linux-x64";
  let variant = exampleVariant(ex, lang, target);
  if (!variant) {
    const own = exampleLanguages(ex).find((l) => exampleVariant(ex, l, target));
    variant = exampleVariant(ex, own, target);
    flashNotice(`${ex.name} has no ${LANGUAGES[lang].label} version; showing ${LANGUAGES[own].label}`);
  }
  closeProjectNameForm();
  closeNewFileForm();
  markUserChange();
  const proj = currentProject();
  const nextFiles = variant.files.map((f) => ({ name: f.name, content: f.content }));
  proj.files = nextFiles;
  proj.activeFile = nextFiles[0].name;
  loadedExample = {
    id: ex.id,
    project: proj,
    files: nextFiles.map((f) => ({ name: f.name, content: f.content })),
  };
  els.flagsInput.value = ex.flags;
  els.exampleSelect.value = ex.id;
  els.targetSelect.value = target;
  els.binarySelect.value = variant.binaryKind;
  setLang(variant.lang);
  setEditorSource(nextFiles[0].content, true);
  syncControlsFromFlags();
  renderFileTabs();
  renderProjectSelect();
  selectMode(variant.mode, autoRun);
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

function toggleFlag(flag) {
  markUserChange();
  const { head, tail } = splitFlagTokens();
  const idx = head.indexOf(flag);
  if (idx >= 0) head.splice(idx, 1);
  else head.push(flag);
  els.flagsInput.value = [...head, ...tail].join(" ");
  syncControlsFromFlags();
  saveState();
  if (wasmReady && isCompilableLang() && (activeMode !== "run" || flag === "--track-pointers" || flag === "--trace")) {
    execute(activeMode, { download: false });
  }
}

function scheduleAutoCompile() {
  if (activeMode === "run" || !isCompilableLang()) return;
  clearTimeout(autoTimer);
  autoTimer = setTimeout(() => {
    if (wasmReady && inflightId === 0) {
      execute(activeMode, { download: false });
    }
  }, 280);
}

async function createAndCopyShareLink() {
  try {
    const proj = currentProject();
    currentFile().content = els.codeEditor.value;
    const totalBytes = projectTotalBytes(proj.files);
    if (totalBytes > MAX_SOURCE_BYTES) {
      flashNotice(`Cannot share: project exceeds ${MAX_SOURCE_BYTES} B`, true);
      return;
    }
    const hash = await encodeShareHash({
      source: currentFile().content,
      files: proj.files,
      activeFile: proj.activeFile,
      projectName: proj.name,
      target: els.targetSelect.value,
      mode: activeMode,
      binaryKind: els.binarySelect.value,
      flags: els.flagsInput.value,
      lang: activeLang,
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

async function applyShareFromHash(triggerRun) {
  const res = await decodeShareHash(window.location.hash);
  if (!res) return false;
  if (!res.ok) {
    flashNotice(`Invalid share link: ${res.reason}`, true);
    return false;
  }
  const s = res.state;
  loadedFromShare = true;
  sharedPreviewProject = makeDefaultProject({
    id: "__shared__",
    name: s.projectName || (s.files.length > 1 ? "Shared Project" : "Shared Snippet"),
    files: s.files,
    activeFile: s.activeFile,
    target: s.target,
    binaryKind: s.binaryKind,
    mode: s.mode,
    flags: s.flags,
    lang: s.lang,
  });
  const shouldAutoRun = triggerRun && s.mode !== "run";
  loadProjectIntoUI(sharedPreviewProject, { triggerRun: shouldAutoRun, persist: false });
  const pausedRun = activeMode === "run" && isCompilableLang();
  if (pausedRun) {
    showSharedRunGate();
  }
  els.shareUrlInput.value = window.location.href;
  const pausedNote = pausedRun ? " (auto-run paused)" : "";
  els.shareStatus.textContent =
    s.files.length > 1
      ? `Viewing shared ${s.files.length}-file project${pausedNote}`
      : `Viewing shared snippet${pausedNote}`;
  els.shareSaveProjectBtn.classList.remove("hidden");
  els.shareBar.classList.remove("hidden");
  flashNotice(
    s.files.length > 1
      ? `Loaded shared ${s.files.length}-file project from link`
      : "Loaded shared snippet from link"
  );
  return true;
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
    const pct = ((e.clientX - rect.left) / rect.width) * 100;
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

// Event wiring
els.exampleSelect.addEventListener("change", () => {
  if (!els.exampleSelect.value) return;
  loadExample(els.exampleSelect.value, true);
});

els.targetSelect.addEventListener("change", () => {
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
  if (wasmReady && isCompilableLang()) execute(activeMode, { download: false });
});

els.outputSelect.addEventListener("change", () => {
  if (loadedFromShare && sharedPreviewProject) {
    sharedPreviewProject.mode = els.outputSelect.value;
    selectMode(els.outputSelect.value, true, false);
    return;
  }
  selectMode(els.outputSelect.value, true);
});

els.binarySelect.addEventListener("change", () => {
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
  if (wasmReady && isCompilableLang() && activeMode !== "run") {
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

function submitProjectNameForm() {
  const mode = projectFormMode;
  if (!mode) return;
  const cleanName = sanitizeProjectName(els.projectNameInput.value, "");
  if (!cleanName) {
    flashNotice("Enter a non-empty project name", true);
    return;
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

els.projectSelect.addEventListener("change", () => {
  const selectedId = els.projectSelect.value;
  if (selectedId === "__shared__") return;
  if (!loadedFromShare) saveState();
  leaveSharePreview();
  const next = projectStore.projects.find((p) => p.id === selectedId);
  if (!next) return;
  projectStore.activeProjectId = next.id;
  loadProjectIntoUI(next, { triggerRun: wasmReady, persist: true });
});

els.projectNewBtn.addEventListener("click", () => openProjectNameForm("new"));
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

els.projectDeleteBtn.addEventListener("click", () => {
  if (loadedFromShare || projectStore.projects.length <= 1) return;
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
  const res = await importProjectFile(file, MAX_SOURCE_BYTES);
  if (!res.ok) {
    flashNotice(`Import failed: ${res.error}`, true);
    return;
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
  // Passively compile Asm/SSA/PP/Build, but wait for explicit click before running imported code.
  const autoCompile = wasmReady && first.mode !== "run";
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

els.sharedInspectAsmBtn.addEventListener("click", () => {
  hideSharedRunGate();
  if (loadedFromShare && sharedPreviewProject) {
    sharedPreviewProject.mode = "asm";
    selectMode("asm", true, false);
  } else {
    selectMode("asm", true);
  }
});

els.shareSaveProjectBtn.addEventListener("click", () => {
  if (!loadedFromShare) return;
  if (adoptSharedPreviewAsProject(sharedPreviewProject?.name || "Shared Project")) {
    els.shareBar.classList.add("hidden");
    flashNotice(`Saved as local project "${currentProject().name}"`);
  }
});

function openNewFileForm() {
  const proj = currentProject();
  els.newFileInput.value = nextAvailableFilename(proj.files, "helper.c");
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
  radio.addEventListener("change", () => {
    if (!radio.checked) return;
    // An unchanged example switches to its version in the new language, and
    // stays in its language when it has none: relabeling its source would
    // detach the example, and a later switch would not find it again.
    const ex = unchangedExample();
    const target = els.targetSelect.value;
    if (ex && exampleVariant(ex, radio.value, target)) {
      loadExample(ex.id, true, radio.value);
      saveState();
      return;
    }
    if (ex) {
      setLang(activeLang);
      const has = exampleLanguages(ex).filter((l) => exampleVariant(ex, l, target));
      flashNotice(`${ex.name} has no ${LANGUAGES[radio.value].label} version; ` +
        `it comes in ${has.map((l) => LANGUAGES[l].label).join(", ")}`);
      return;
    }
    markUserChange();
    const proj = currentProject();
    const singleFile = proj.files.length === 1;
    const prevWasStarter = singleFile && isStarterSource(els.codeEditor.value);
    setLang(radio.value);
    if (prevWasStarter) {
      const nextName =
        activeLang === "c" ? "main.c" : defaultFilenameForLang(activeLang);
      const nextSrc =
        activeLang === "c"
          ? getStarter(els.binarySelect.value, els.targetSelect.value)
          : activeLang === "asm"
            ? getAsmStarter(els.targetSelect.value)
            : LANGUAGE_STARTERS[activeLang];
      proj.files[0].name = nextName;
      proj.activeFile = nextName;
      els.editorFilename.textContent = nextName;
      setEditorSource(nextSrc, true);
      renderFileTabs();
    } else {
      if (singleFile && langForFilename(proj.files[0].name, "") !== activeLang) {
        const targetExt = defaultFilenameForLang(activeLang).replace(/^[^.]*/, "");
        const curName = proj.files[0].name;
        const slash = curName.lastIndexOf("/");
        const hasExt = curName.indexOf(".", slash + 1) > slash + 1;
        const nextName = hasExt
          ? curName.replace(/\.[^./]+$/, targetExt)
          : `${curName}${targetExt}`;
        const cleanNext = sanitizeFilename(nextName);
        if (cleanNext) {
          proj.files[0].name = cleanNext;
          proj.activeFile = cleanNext;
          els.editorFilename.textContent = cleanNext;
          renderFileTabs();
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
      if (activeMode === "run" || activeMode === "asm") {
        selectMode("build", true);
        return;
      }
      if (wasmReady) execute(activeMode, { download: false });
    } else if (wasmReady && isCompilableLang()) {
      execute(activeMode, { download: false });
    }
    saveState();
  });
}

els.runBtn.addEventListener("click", () => {
  execute(activeMode, { download: activeMode === "build" });
});

els.stopBtn.addEventListener("click", () => {
  if (streamRaf) {
    cancelAnimationFrame(streamRaf);
    flushStreamDom();
  }
  showAbortMessage("warn", "stopped", "Execution terminated by user.");
  spawnWorker({ autoRun: false });
});

els.downloadBtn.addEventListener("click", () => execute("build", { download: true }));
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

els.shareCloseBtn.addEventListener("click", () => {
  els.shareBar.classList.add("hidden");
});

els.cliToggleBtn.addEventListener("click", () => {
  setCliOpen(!cliOpen);
  saveState();
});

els.settingsBtn.addEventListener("click", () => {
  syncSettingsControls();
  els.settingsDialog.showModal();
});
els.setTheme.addEventListener("change", () => updateSetting("theme", els.setTheme.value));
els.setUiScale.addEventListener("change", () => updateSetting("uiScale", els.setUiScale.value));
els.setEditorFont.addEventListener("change", () => updateSetting("editorFont", els.setEditorFont.value));
els.setEditorSize.addEventListener("change", () => updateSetting("editorFontSize", els.setEditorSize.value));
els.setRunTimeout.addEventListener("change", () => {
  const secs = els.setRunTimeout.valueAsNumber;
  updateSetting("runTimeoutSec", Number.isFinite(secs) ? secs : settings.runTimeoutSec);
});
els.settingsReset.addEventListener("click", () => {
  applySettings(DEFAULT_SETTINGS);
  saveSettings();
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
  scheduleSaveState();
  scheduleAutoCompile();
});

els.flagsInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    execute(activeMode, { download: activeMode === "build" });
  }
});

for (const chip of els.chips) {
  chip.addEventListener("click", () => toggleFlag(chip.dataset.flag));
}

for (const tab of els.tabs) {
  tab.addEventListener("click", () => {
    if (loadedFromShare && sharedPreviewProject) {
      sharedPreviewProject.mode = tab.dataset.mode;
      selectMode(tab.dataset.mode, true, false);
      return;
    }
    selectMode(tab.dataset.mode, true);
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
els.lineNumbers.addEventListener("click", (e) => {
  if (!isLineTrackingVisible()) return;
  const ln = e.target.closest(".ln[data-line]");
  if (!ln) return;
  setActiveTrackedKey(srcLineKey(currentFile().name, Number(ln.dataset.line)), { scrollAsm: true });
});

function trackEditorCursorLine(scrollAsm = false) {
  if (!isLineTrackingVisible()) return;
  const pos = els.codeEditor.selectionStart || 0;
  const line = countLines(els.codeEditor.value.slice(0, pos));
  setActiveTrackedKey(srcLineKey(currentFile().name, line), { scrollAsm });
}

els.codeEditor.addEventListener("click", () => trackEditorCursorLine(true));
els.codeEditor.addEventListener("keyup", (e) => {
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
          : activeMode === "build" && lastBinary
            ? `${lastBinary.name} (${lastBinary.format}, ${lastBinary.bytes.length} B)\n\n${lastBinary.hexPreview}`
            : lastStdout + (lastStderr ? `\n--- stderr ---\n${lastStderr}` : "");
  copyWithFeedback(els.copyBtn, text, "Copy");
});

els.codeEditor.addEventListener("input", () => {
  invalidateAsmLineMap();
  const preProj = currentProject();
  const preFile = currentFile();
  const maxForThisFile = Math.max(0, MAX_SOURCE_BYTES - otherFilesBytes(preProj, preFile.name));
  const val = els.codeEditor.value;
  if (utf8ByteLength(val) > maxForThisFile) {
    const pos = els.codeEditor.selectionStart;
    const clipped = truncateUtf8(val, maxForThisFile);
    els.codeEditor.value = clipped;
    els.codeEditor.setSelectionRange(Math.min(pos, clipped.length), Math.min(pos, clipped.length));
    flashNotice(`Truncated to fit ${MAX_SOURCE_BYTES} B (32 KiB total project limit)`, true);
  }
  markUserChange();
  currentFile().content = els.codeEditor.value;
  updateSizeMeter();
  updateLineNumbers();
  updateCodeHighlight();
  scheduleSaveState();
  scheduleAutoCompile();
});

els.codeEditor.addEventListener("scroll", syncEditorScroll);

els.codeEditor.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
    e.preventDefault();
    execute(activeMode, { download: activeMode === "build" });
    return;
  }
  if (e.key === "Tab") {
    e.preventDefault();
    const start = els.codeEditor.selectionStart;
    const end = els.codeEditor.selectionEnd;
    const val = els.codeEditor.value;
    const next = val.slice(0, start) + "    " + val.slice(end);
    const maxForThisFile = Math.max(
      0,
      MAX_SOURCE_BYTES - otherFilesBytes(currentProject(), currentFile().name)
    );
    if (utf8ByteLength(next) <= maxForThisFile) {
      els.codeEditor.value = next;
      els.codeEditor.setSelectionRange(start + 4, start + 4);
      els.codeEditor.dispatchEvent(new Event("input"));
    } else {
      flashNotice(`32 KiB total project limit (${MAX_SOURCE_BYTES} B) reached`, true);
    }
  }
});

window.addEventListener("pagehide", () => {
  if (saveTimer) saveState();
});
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "hidden" && saveTimer) saveState();
});

window.addEventListener("hashchange", () => {
  if (hasShareHash(window.location.hash)) {
    applyShareFromHash(wasmReady);
  }
});

// Boot
async function boot() {
  initExamples();
  setupSplitter();

  const loaded = loadProjectStore(MAX_SOURCE_BYTES);
  projectStore = {
    cliOpen: loaded.cliOpen,
    activeProjectId: loaded.activeProjectId,
    projects: loaded.projects,
  };
  // The saved settings apply before a shared link is opened, too.
  applySettings(loadSettings(loaded.legacyTheme));
  setCliOpen(projectStore.cliOpen);

  const loadedShare = await applyShareFromHash(false);
  if (!loadedShare) {
    loadProjectIntoUI(currentProject(), { triggerRun: false, persist: false });
  }

  spawnWorker({ autoRun: true });
}

boot();
