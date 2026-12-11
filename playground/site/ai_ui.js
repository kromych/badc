// AI coding assistant drawer controller for the badc playground.
// Keeps API keys strictly in RAM (or opt-in sessionStorage) and renders
// streaming responses, live tok/s telemetry HUD, 1-click model switcher,
// session benchmark scoreboard + Replay, tool badges, and one-click Undo.

import {
  AI_PROVIDERS,
  completeOpenRouterPkceFromUrl,
  fetchModels,
  isLocalEndpoint,
  runAgentTurn,
  startOpenRouterPkce,
  testConnection,
  trimSlash,
} from "./ai_client.js";
import {
  buildBenchmarkEntry,
  escapeHtml,
  extractVerificationVerdict,
  formatBytesCompact,
  formatMetricsSummary,
  formatMs,
  formatTokRate,
  renderBenchmarkMarkdown,
  renderMarkdownSafe,
} from "./ai_bench.js";

const AI_CONFIG_KEY = "badc_playground_ai_v1";
const AI_PRESETS_KEY = "badc_playground_ai_presets_v1";
const AI_SESSION_KEY = "badc_playground_ai_key_v1";
const AI_SESSION_KEYS_MAP = "badc_playground_ai_keys_v1";
const MAX_AI_PRESETS = 24;
const MAX_AI_PRESET_NAME_LEN = 48;
const MUTATING_TOOLS = new Set(["load_example", "write_file", "edit_file", "rename_file", "delete_file", "set_config"]);

function plural(n, word, suffix = "s") {
  return `${n} ${word}${n === 1 ? "" : suffix}`;
}

function makePresetId() {
  if (globalThis.crypto?.getRandomValues) {
    const bytes = new Uint8Array(6);
    crypto.getRandomValues(bytes);
    return "ap_" + Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  }
  return `ap_${Date.now().toString(36)}_${Math.floor(Math.random() * 1e6).toString(36)}`;
}

function sanitizePresetName(raw, fallback = "AI Setup") {
  if (typeof raw !== "string") return fallback;
  const cleaned = raw.replace(/[\x00-\x1f\x7f]+/g, " ").trim().slice(0, MAX_AI_PRESET_NAME_LEN);
  return cleaned || fallback;
}

function formatDefaultPresetName(provider, model) {
  const def = AI_PROVIDERS[provider] || AI_PROVIDERS.custom;
  const shortProv = def.label.split(" (")[0];
  const cleanModel = String(model || "").trim();
  return sanitizePresetName(cleanModel ? `${shortProv} \u00b7 ${cleanModel}` : shortProv, "AI Setup");
}

function keySlot(provider, endpoint) {
  const ep = trimSlash(endpoint);
  return ep ? `${provider || "custom"}|${ep}` : "";
}

function sanitizePresetRecord(raw) {
  if (!raw || typeof raw !== "object") return null;
  const provider = Object.hasOwn(AI_PROVIDERS, raw.provider) ? raw.provider : "custom";
  const def = AI_PROVIDERS[provider] || AI_PROVIDERS.custom;
  const endpoint = trimSlash(typeof raw.endpoint === "string" && raw.endpoint.trim() ? raw.endpoint : def.endpoint);
  const model = typeof raw.model === "string" ? raw.model.trim() : def.defaultModel;
  const id = typeof raw.id === "string" && raw.id.trim() ? raw.id.trim().slice(0, 48) : makePresetId();
  const name = sanitizePresetName(raw.name, formatDefaultPresetName(provider, model));
  // Explicitly whitelist ONLY non-secret fields; API keys are never persisted in localStorage.
  return {
    id,
    name,
    provider,
    endpoint,
    model,
    toolsEnabled: raw.toolsEnabled !== false,
    includeContext: raw.includeContext !== false,
    updatedAt: typeof raw.updatedAt === "number" ? raw.updatedAt : Date.now(),
  };
}

function loadSavedPresets() {
  try {
    const raw = localStorage.getItem(AI_PRESETS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    const list = Array.isArray(parsed) ? parsed : Array.isArray(parsed?.presets) ? parsed.presets : [];
    const out = [];
    const seenIds = new Set();
    for (const item of list) {
      if (out.length >= MAX_AI_PRESETS) break;
      const rec = sanitizePresetRecord(item);
      if (!rec || seenIds.has(rec.id)) continue;
      seenIds.add(rec.id);
      out.push(rec);
    }
    return out;
  } catch {
    return [];
  }
}

function savePresetsToStorage(presets) {
  try {
    const clean = presets.slice(0, MAX_AI_PRESETS).map((p) => sanitizePresetRecord(p)).filter(Boolean);
    localStorage.setItem(AI_PRESETS_KEY, JSON.stringify(clean));
  } catch {
    // Ignore storage quota / private-mode errors.
  }
}

function summarizeToolEvent(ev) {
  const { name, args = {}, result = {} } = ev;
  const ok = result.ok !== false;
  const withErr = (base) => (!ok && result.error ? `${base ? `${base} \u00b7 ` : ""}${result.error}` : base);
  let detail = "";
  if (name === "search_examples") {
    const count = typeof result.count === "number" ? result.count : Array.isArray(result.examples) ? result.examples.length : 0;
    detail = `${args.query ? `"${args.query}" \u00b7 ` : ""}${plural(count, "match", "es")}`;
  } else if (name === "load_example") {
    detail = ok
      ? `${result.name || result.id || args.id || args.query || ""}${result.language ? ` (${result.language})` : ""}`
      : String(result.error || "not found").slice(0, 48);
  } else if (name === "list_files") {
    detail = plural(Array.isArray(result.files) ? result.files.length : 0, "file");
  } else if (name === "read_file" || name === "delete_file") {
    detail = withErr(args.name ? String(args.name) : "");
  } else if (name === "write_file") {
    const bytes = typeof result.bytes === "number" ? ` (${result.bytes} B)` : "";
    detail = withErr(`${args.name || ""}${bytes}`);
  } else if (name === "edit_file") {
    const n = typeof result.edits_applied === "number" ? ` (${plural(result.edits_applied, "edit")})` : "";
    detail = withErr(`${args.name || ""}${n}`);
  } else if (name === "rename_file") {
    detail = withErr(`${args.old_name || ""} \u2192 ${args.new_name || ""}`);
  } else if (name === "set_config") {
    const bits = [];
    if (args.target) bits.push(args.target);
    if (args.binary_kind) bits.push(args.binary_kind);
    if (args.mode) bits.push(args.mode);
    if (typeof args.flags === "string") bits.push(args.flags || "(no flags)");
    detail = !ok && result.error ? result.error : bits.join(" \u00b7 ");
  } else if (name === "compile_or_run") {
    const m = result.mode || args.mode || "run";
    const errs = (Array.isArray(result.diagnostics) ? result.diagnostics : []).filter((d) => d.severity === "error").length;
    if (ok) {
      detail = m === "run" ? `run \u00b7 exit ${result.exit_code ?? 0}` : m === "build" ? `build \u00b7 ${result.binary_bytes ?? 0} B` : `${m} \u00b7 ok`;
    } else if (errs > 0) {
      detail = `${m} \u00b7 ${plural(errs, "error")}`;
    } else {
      detail = `${m} \u00b7 ${result.error ? String(result.error).slice(0, 48) : "failed"}`;
    }
  } else if (name === "debug_start") {
    if (!ok) detail = String(result.error || "debug failed").slice(0, 48);
    else if (result.status === "paused" && result.location) {
      const fn = result.frames?.[0]?.function ? `${result.frames[0].function}() ` : "";
      const hitsNote = result.hits > 1 ? ` \u00b7 ${result.hits} hits` : "";
      detail = `paused \u00b7 ${fn}${result.location.file}:${result.location.line}${hitsNote}`;
    } else if (result.status === "exited") detail = `exited \u00b7 exit ${result.exit_code ?? 0}`;
    else if (result.status === "faulted") detail = `fault \u00b7 ${String(result.error || "runtime fault").slice(0, 36)}`;
    else detail = result.status || "started";
  } else if (name === "debug_step") {
    const op = args.op || "step";
    if (!ok) detail = `${op} \u00b7 ${String(result.error || "failed").slice(0, 40)}`;
    else if (op === "expand") detail = `expand \u00b7 ${plural(Array.isArray(result.children) ? result.children.length : 0, "item")}`;
    else if (op === "frame_vars") detail = `frame #${result.selected_frame ?? args.frame_index ?? 0}`;
    else if (op === "set_breakpoints") detail = plural(Array.isArray(result.breakpoints) ? result.breakpoints.length : 0, "breakpoint");
    else if (op === "stop") detail = "stopped";
    else if (result.status === "paused" && result.location) detail = `${op}${result.hits > 1 ? ` (${result.hits}x)` : ""} \u00b7 ${result.location.file}:${result.location.line}`;
    else if (result.status === "exited") detail = `${op} \u00b7 exit ${result.exit_code ?? 0}`;
    else if (result.status === "faulted") detail = `${op} \u00b7 fault`;
    else detail = op;
  } else if (name === "debug_get_state") {
    detail = result.status === "paused" && result.location ? `paused \u00b7 ${result.location.file}:${result.location.line}` : result.status || "idle";
  } else {
    detail = ok ? "ok" : String(result.error || "failed").slice(0, 48);
  }
  return { ok, label: name, detail };
}

function loadSavedConfig() {
  const def = AI_PROVIDERS.ollama;
  const fallback = {
    provider: def.id,
    endpoint: def.endpoint,
    model: def.defaultModel,
    toolsEnabled: true,
    includeContext: true,
    rememberKey: false,
    configured: false,
    open: false,
    activePresetId: "",
  };
  try {
    const raw = localStorage.getItem(AI_CONFIG_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw);
    const provider = Object.hasOwn(AI_PROVIDERS, parsed.provider) ? parsed.provider : def.id;
    const preset = AI_PROVIDERS[provider];
    return {
      provider,
      endpoint:
        typeof parsed.endpoint === "string" && parsed.endpoint.trim()
          ? parsed.endpoint.trim()
          : preset.endpoint,
      model: typeof parsed.model === "string" ? parsed.model : preset.defaultModel,
      toolsEnabled: parsed.toolsEnabled !== false,
      includeContext: parsed.includeContext !== false,
      rememberKey: Boolean(parsed.rememberKey),
      configured: Boolean(parsed.configured),
      open: Boolean(parsed.open),
      activePresetId: typeof parsed.activePresetId === "string" ? parsed.activePresetId : "",
    };
  } catch {
    return fallback;
  }
}

function saveConfigToStorage(cfg) {
  try {
    localStorage.setItem(
      AI_CONFIG_KEY,
      JSON.stringify({
        provider: cfg.provider,
        endpoint: cfg.endpoint,
        model: cfg.model,
        toolsEnabled: cfg.toolsEnabled,
        includeContext: cfg.includeContext,
        rememberKey: cfg.rememberKey,
        configured: cfg.configured,
        open: cfg.open,
        activePresetId: cfg.activePresetId || "",
      })
    );
  } catch {
    // Ignore storage quota / private-mode errors.
  }
}

export function createAiPanel({ els, bridge }) {
  const state = loadSavedConfig();
  let presets = loadSavedPresets();
  if (state.activePresetId && !presets.some((p) => p.id === state.activePresetId)) {
    state.activePresetId = "";
  }

  // Per-endpoint API keys stay strictly in RAM (or opt-in tab-scoped sessionStorage).
  const keyRing = new Map();
  let activeKeySlot = keySlot(state.provider, state.endpoint);
  if (state.rememberKey) {
    try {
      const rawMap = sessionStorage.getItem(AI_SESSION_KEYS_MAP);
      if (rawMap) {
        const parsed = JSON.parse(rawMap);
        if (parsed && typeof parsed === "object") {
          for (const [k, v] of Object.entries(parsed)) {
            if (typeof k === "string" && k.includes("|") && typeof v === "string" && v) keyRing.set(k, v);
          }
        }
      }
      const legacyKey = sessionStorage.getItem(AI_SESSION_KEY) || "";
      if (legacyKey && activeKeySlot && !keyRing.has(activeKeySlot)) {
        keyRing.set(activeKeySlot, legacyKey);
      }
    } catch {
      // Ignore storage errors.
    }
  } else {
    try {
      sessionStorage.removeItem(AI_SESSION_KEYS_MAP);
      sessionStorage.removeItem(AI_SESSION_KEY);
    } catch {
      // Ignore storage errors.
    }
  }
  let apiKey = activeKeySlot ? keyRing.get(activeKeySlot) || "" : "";

  // Query telemetry, preset, & scoreboard sub-elements scoped to the AI drawer.
  const q = (sel) => els.panel.querySelector(sel);
  const presetEls = {
    select: q("#ai-preset-select"),
    saveBtn: q("#ai-preset-save-btn"),
    newBtn: q("#ai-preset-new-btn"),
    deleteBtn: q("#ai-preset-delete-btn"),
    form: q("#ai-preset-form"),
    nameInput: q("#ai-preset-name-input"),
    confirmBtn: q("#ai-preset-confirm-btn"),
    cancelBtn: q("#ai-preset-cancel-btn"),
  };
  const hud = {
    telemetryTop: q(".ai-telemetry-top"),
    quickModel: q("#ai-quick-model"),
    quickModelText: q("#ai-quick-model-text"),
    quickModelMenu: q("#ai-quick-model-menu"),
    replayBtn: q("#ai-replay-btn"),
    benchToggleBtn: q("#ai-bench-toggle-btn"),
    statsWrap: q("#ai-hud-stats"),
    genVal: q("#ai-hud-gen"),
    promptVal: q("#ai-hud-prompt"),
    ttftVal: q("#ai-hud-ttft"),
    verifyEl: q("#ai-hud-verify"),
    benchPanel: q("#ai-bench-panel"),
    benchTitle: q("#ai-bench-title"),
    benchBody: q("#ai-bench-body"),
    benchCopyMd: q("#ai-bench-copy-md"),
    benchCopyJson: q("#ai-bench-copy-json"),
    benchClear: q("#ai-bench-clear"),
  };

  let history = [];
  let busy = false;
  let abortController = null;
  let setupOpen = false;
  let benchOpen = false;
  let modelMenuOpen = false;
  let presetFormOpen = false;
  let availableModels = [];
  let autoFetchedSlot = "";
  let benchRuns = [];
  let lastRun = null; // { prompt, preSnapshot }

  // Populate provider dropdown.
  els.providerSelect.innerHTML = "";
  for (const preset of Object.values(AI_PROVIDERS)) {
    const opt = document.createElement("option");
    opt.value = preset.id;
    opt.textContent = preset.label;
    els.providerSelect.appendChild(opt);
  }

  function currentConfig() {
    return {
      provider: state.provider,
      endpoint: state.endpoint,
      model: state.model.trim(),
      apiKey,
      toolsEnabled: state.toolsEnabled,
      includeContext: state.includeContext,
    };
  }

  function syncSessionKeyRing() {
    try {
      if (state.rememberKey && keyRing.size > 0) {
        sessionStorage.setItem(AI_SESSION_KEYS_MAP, JSON.stringify(Object.fromEntries(keyRing)));
        sessionStorage.removeItem(AI_SESSION_KEY);
      } else {
        sessionStorage.removeItem(AI_SESSION_KEYS_MAP);
        sessionStorage.removeItem(AI_SESSION_KEY);
      }
    } catch {
      // Ignore storage failures.
    }
  }

  function persistKey() {
    if (activeKeySlot) {
      if (apiKey) keyRing.set(activeKeySlot, apiKey);
      else keyRing.delete(activeKeySlot);
    }
    syncSessionKeyRing();
  }

  function switchKeySlot(nextSlot) {
    activeKeySlot = nextSlot;
    apiKey = activeKeySlot ? keyRing.get(activeKeySlot) || "" : "";
    els.keyInput.value = apiKey;
  }

  function resetAvailableModels() {
    availableModels = [];
    autoFetchedSlot = "";
    els.modelList.innerHTML = "";
  }

  function getActivePreset() {
    return state.activePresetId ? presets.find((p) => p.id === state.activePresetId) || null : null;
  }

  function isPresetDirty(p) {
    if (!p) return false;
    return (
      p.provider !== state.provider ||
      trimSlash(p.endpoint) !== trimSlash(state.endpoint) ||
      p.model.trim() !== state.model.trim() ||
      Boolean(p.toolsEnabled) !== Boolean(state.toolsEnabled) ||
      Boolean(p.includeContext) !== Boolean(state.includeContext)
    );
  }

  function uniquePresetName(baseName, excludeId = null) {
    const clean = sanitizePresetName(baseName, "AI Setup");
    const used = new Set(
      presets.filter((p) => p.id !== excludeId).map((p) => p.name.toLowerCase())
    );
    if (!used.has(clean.toLowerCase())) return clean;
    for (let n = 2; n <= MAX_AI_PRESETS + 2; n++) {
      const suffix = ` ${n}`;
      const cand = `${clean.slice(0, MAX_AI_PRESET_NAME_LEN - suffix.length).trimEnd()}${suffix}`;
      if (!used.has(cand.toLowerCase())) return cand;
    }
    return clean;
  }

  function renderPresetControls() {
    if (!presetEls.select) return;
    const active = getActivePreset();
    const dirty = active ? isPresetDirty(active) : false;

    presetEls.select.innerHTML = "";
    if (!presets.length) {
      const emptyOpt = document.createElement("option");
      emptyOpt.value = "";
      emptyOpt.textContent = "No saved presets yet";
      presetEls.select.appendChild(emptyOpt);
      presetEls.select.value = "";
      presetEls.select.disabled = true;
    } else {
      presetEls.select.disabled = busy;
      if (!active) {
        const unsavedOpt = document.createElement("option");
        unsavedOpt.value = "";
        unsavedOpt.textContent = "Current (unsaved)";
        presetEls.select.appendChild(unsavedOpt);
      }
      for (const p of presets) {
        const opt = document.createElement("option");
        opt.value = p.id;
        opt.textContent = p.id === active?.id && dirty ? `${p.name} (modified)` : p.name;
        presetEls.select.appendChild(opt);
      }
      presetEls.select.value = active ? active.id : "";
    }

    if (presetEls.saveBtn) {
      presetEls.saveBtn.classList.toggle("hidden", !active);
      presetEls.saveBtn.disabled = busy || !active || !dirty;
      presetEls.saveBtn.classList.toggle("btn-primary", Boolean(active && dirty));
      presetEls.saveBtn.classList.toggle("btn-secondary", !(active && dirty));
    }
    if (presetEls.newBtn) {
      presetEls.newBtn.disabled = busy || presets.length >= MAX_AI_PRESETS;
      presetEls.newBtn.title =
        presets.length >= MAX_AI_PRESETS
          ? `Maximum of ${MAX_AI_PRESETS} presets reached`
          : "Save current AI setup as a reusable preset";
    }
    if (presetEls.deleteBtn) {
      presetEls.deleteBtn.disabled = busy || !active;
    }
  }

  function openPresetForm() {
    if (!presetEls.form || !presetEls.nameInput || busy) return;
    if (presets.length >= MAX_AI_PRESETS) {
      setTestStatus("warn", `Maximum of ${MAX_AI_PRESETS} presets reached. Delete one first.`);
      (presetEls.deleteBtn && !presetEls.deleteBtn.disabled ? presetEls.deleteBtn : presetEls.select)?.focus();
      return;
    }
    presetFormOpen = true;
    presetEls.form.classList.remove("hidden");
    presetEls.newBtn?.setAttribute("aria-expanded", "true");
    presetEls.nameInput.value = formatDefaultPresetName(state.provider, state.model);
    presetEls.nameInput.focus();
    presetEls.nameInput.select();
  }

  function closePresetForm({ focus = false } = {}) {
    if (!presetEls.form) return;
    presetFormOpen = false;
    presetEls.form.classList.add("hidden");
    presetEls.newBtn?.setAttribute("aria-expanded", "false");
    if (presetEls.nameInput) presetEls.nameInput.value = "";
    if (focus) presetEls.newBtn?.focus();
  }

  function focusPresetControl() {
    if (presetEls.select && !presetEls.select.disabled) presetEls.select.focus();
    else presetEls.newBtn?.focus();
  }

  function saveNewPreset(rawName) {
    if (presets.length >= MAX_AI_PRESETS) {
      setTestStatus("warn", `Maximum of ${MAX_AI_PRESETS} presets reached. Delete one first.`);
      return;
    }
    const cleanEndpoint = trimSlash(state.endpoint);
    if (!cleanEndpoint) {
      setTestStatus("warn", "Enter an endpoint URL before saving a preset.");
      els.endpointInput.focus();
      return;
    }
    const fallbackName = formatDefaultPresetName(state.provider, state.model);
    const name = uniquePresetName(sanitizePresetName(rawName, fallbackName));
    const rec = sanitizePresetRecord({
      id: makePresetId(),
      name,
      provider: state.provider,
      endpoint: cleanEndpoint,
      model: state.model.trim(),
      toolsEnabled: state.toolsEnabled,
      includeContext: state.includeContext,
      updatedAt: Date.now(),
    });
    if (!rec) return;
    state.endpoint = cleanEndpoint;
    els.endpointInput.value = cleanEndpoint;
    presets.unshift(rec);
    state.activePresetId = rec.id;
    savePresetsToStorage(presets);
    saveConfigToStorage(state);
    closePresetForm();
    updateStatusIndicators();
    focusPresetControl();
    setTestStatus("ok", `Saved preset "${rec.name}".`);
  }

  function updateActivePreset() {
    const active = getActivePreset();
    if (!active) {
      openPresetForm();
      return;
    }
    const cleanEndpoint = trimSlash(state.endpoint);
    if (!cleanEndpoint) {
      setTestStatus("warn", "Enter an endpoint URL before updating this preset.");
      els.endpointInput.focus();
      return;
    }
    state.endpoint = cleanEndpoint;
    els.endpointInput.value = cleanEndpoint;
    active.provider = state.provider;
    active.endpoint = cleanEndpoint;
    active.model = state.model.trim();
    active.toolsEnabled = state.toolsEnabled;
    active.includeContext = state.includeContext;
    active.updatedAt = Date.now();
    savePresetsToStorage(presets);
    saveConfigToStorage(state);
    updateStatusIndicators();
    focusPresetControl();
    setTestStatus("ok", `Updated preset "${active.name}".`);
  }

  function deleteActivePreset() {
    const active = getActivePreset();
    if (!active) return;
    presets = presets.filter((p) => p.id !== active.id);
    state.activePresetId = "";
    savePresetsToStorage(presets);
    saveConfigToStorage(state);
    updateStatusIndicators();
    focusPresetControl();
    setTestStatus("muted", `Deleted preset "${active.name}".`);
  }

  function applyPresetById(id, { fromQuickMenu = false } = {}) {
    const target = presets.find((p) => p.id === id);
    if (!target) {
      state.activePresetId = "";
      saveConfigToStorage(state);
      updateStatusIndicators();
      return;
    }
    const prevSlot = keySlot(state.provider, state.endpoint);
    state.provider = target.provider;
    state.endpoint = trimSlash(target.endpoint);
    state.model = target.model;
    state.toolsEnabled = target.toolsEnabled;
    state.includeContext = target.includeContext;
    state.activePresetId = target.id;
    state.configured = true;
    const nextSlot = keySlot(state.provider, state.endpoint);
    switchKeySlot(nextSlot);
    if (prevSlot !== nextSlot) resetAvailableModels();
    saveConfigToStorage(state);
    closePresetForm();
    syncFormFromState();
    if (fromQuickMenu) setModelMenuOpen(false, { focus: false });

    const readiness = isReadyToSend();
    if (!readiness.ok) {
      setSetupOpen(true);
      setTestStatus("warn", `Loaded "${target.name}". ${readiness.reason}`);
      const prov = AI_PROVIDERS[state.provider] || AI_PROVIDERS.custom;
      if (!state.endpoint.trim()) els.endpointInput.focus();
      else if (prov.needsKey && !apiKey.trim()) els.keyInput.focus();
      else els.modelInput.focus();
    } else {
      setTestStatus("ok", `Switched to preset "${target.name}".`);
      if (state.open) autoDiscoverLocalModels();
      if (fromQuickMenu) hud.quickModel?.focus();
    }
  }

  function isReadyToSend() {
    const preset = AI_PROVIDERS[state.provider] || AI_PROVIDERS.custom;
    if (!state.endpoint.trim()) return { ok: false, reason: "Enter an endpoint URL in Setup." };
    if (preset.needsKey && !apiKey.trim()) {
      return {
        ok: false,
        reason: preset.supportsPkce
          ? "Sign in with OpenRouter or paste an API key in Setup."
          : `Enter your ${preset.label} API key in Setup.`,
      };
    }
    if (!state.model.trim()) {
      return { ok: false, reason: "Choose or fetch a model name in Setup." };
    }
    return { ok: true };
  }

  function setModelMenuOpen(open, { focus = false } = {}) {
    if (!hud.quickModel || !hud.quickModelMenu) return;
    modelMenuOpen = Boolean(open);
    hud.quickModelMenu.classList.toggle("hidden", !modelMenuOpen);
    hud.quickModel.setAttribute("aria-expanded", String(modelMenuOpen));
    if (modelMenuOpen) {
      if (focus) {
        const selected =
          hud.quickModelMenu.querySelector(".ai-preset-option.is-selected") ||
          hud.quickModelMenu.querySelector(".ai-model-option.is-selected") ||
          hud.quickModelMenu.querySelector(".ai-preset-option, .ai-model-option") ||
          hud.quickModelMenu.querySelector("button");
        selected?.focus();
      }
    } else if (focus) {
      hud.quickModel.focus();
    }
  }

  function makeMenuOption({ className, selected, ariaSelected, dataKey, dataVal, labelText, title, metaText }) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `${className}${selected ? " is-selected" : ""}`;
    btn.setAttribute("role", "option");
    btn.setAttribute("aria-selected", String(ariaSelected));
    btn.dataset[dataKey] = dataVal;
    btn.title = title;
    const check = document.createElement("span");
    check.className = "ai-model-option-check";
    check.setAttribute("aria-hidden", "true");
    check.textContent = "\u2713";
    const label = document.createElement("span");
    label.className = "ai-model-option-label";
    label.textContent = labelText;
    btn.append(check, label);
    if (metaText) {
      const meta = document.createElement("span");
      meta.className = "ai-preset-option-meta";
      meta.textContent = metaText;
      btn.appendChild(meta);
    }
    return btn;
  }

  function selectQuickModel(id) {
    const next = String(id || "").trim();
    if (!next) return;
    state.model = next;
    els.modelInput.value = next;
    saveConfigToStorage(state);
    updateStatusIndicators();
    setModelMenuOpen(false, { focus: true });
  }

  function syncQuickModelSelect() {
    if (!hud.quickModel || !hud.quickModelMenu) return;
    const cur = state.model.trim();
    const activePreset = getActivePreset();
    const exactPreset = activePreset && !isPresetDirty(activePreset) ? activePreset : null;
    if (hud.quickModelText) {
      hud.quickModelText.textContent = exactPreset ? exactPreset.name : cur || "No model selected";
    }
    hud.quickModel.title = exactPreset
      ? `Preset: ${exactPreset.name} (${cur || "no model"}) \u2014 click to switch`
      : cur
        ? `Active AI model: ${cur} (click to switch)`
        : "Switch active AI preset or model";

    const list = [];
    const seen = new Set();
    if (cur) {
      list.push(cur);
      seen.add(cur);
    }
    for (const id of availableModels) {
      if (id && !seen.has(id)) {
        list.push(id);
        seen.add(id);
      }
    }

    hud.quickModelMenu.innerHTML = "";
    const listbox = document.createElement("div");
    listbox.className = "ai-model-menu-list";
    listbox.setAttribute("role", "listbox");
    listbox.setAttribute("aria-label", "Saved presets and endpoint models");

    if (presets.length) {
      const presetGroup = document.createElement("div");
      presetGroup.className = "ai-model-menu-group";
      presetGroup.setAttribute("role", "group");
      presetGroup.setAttribute("aria-labelledby", "ai-menu-presets-label");
      const presetHeading = document.createElement("div");
      presetHeading.id = "ai-menu-presets-label";
      presetHeading.className = "ai-menu-section-label";
      presetHeading.textContent = "Saved presets";
      presetGroup.appendChild(presetHeading);

      for (const p of presets) {
        const isSel = exactPreset?.id === p.id;
        const prov = AI_PROVIDERS[p.provider] || AI_PROVIDERS.custom;
        presetGroup.appendChild(
          makeMenuOption({
            className: "ai-preset-option",
            selected: isSel,
            ariaSelected: isSel,
            dataKey: "presetId",
            dataVal: p.id,
            labelText: p.name,
            title: `${p.name} \u00b7 ${prov.label}${p.model ? ` \u00b7 ${p.model}` : ""}`,
            metaText: isLocalEndpoint(p.endpoint) ? "Local" : "Cloud",
          })
        );
      }
      listbox.appendChild(presetGroup);
    }

    if (list.length) {
      const modelContainer = presets.length ? document.createElement("div") : listbox;
      if (presets.length) {
        modelContainer.className = "ai-model-menu-group";
        modelContainer.setAttribute("role", "group");
        modelContainer.setAttribute("aria-labelledby", "ai-menu-models-label");
        const modelHeading = document.createElement("div");
        modelHeading.id = "ai-menu-models-label";
        modelHeading.className = "ai-menu-section-label";
        modelHeading.textContent = "Endpoint models";
        modelContainer.appendChild(modelHeading);
      }
      for (const id of list) {
        const isCur = id === cur;
        modelContainer.appendChild(
          makeMenuOption({
            className: "ai-model-option",
            selected: isCur,
            ariaSelected: !exactPreset && isCur,
            dataKey: "modelId",
            dataVal: id,
            labelText: id,
            title: id,
          })
        );
      }
      if (presets.length) listbox.appendChild(modelContainer);
    }

    if (listbox.childNodes.length) hud.quickModelMenu.appendChild(listbox);

    const foot = document.createElement("div");
    foot.className = "ai-model-menu-foot";
    const savePresetBtn = document.createElement("button");
    savePresetBtn.type = "button";
    savePresetBtn.className = "btn btn-xs btn-ghost ai-preset-quick-save";
    savePresetBtn.textContent = "Save preset\u2026";
    const refreshBtn = document.createElement("button");
    refreshBtn.type = "button";
    refreshBtn.className = "btn btn-xs btn-ghost ai-model-refresh";
    refreshBtn.textContent = "Refresh list";
    foot.append(savePresetBtn, refreshBtn);
    hud.quickModelMenu.appendChild(foot);
  }

  function updateStatusIndicators() {
    const preset = AI_PROVIDERS[state.provider] || AI_PROVIDERS.custom;
    const local = isLocalEndpoint(state.endpoint);
    const ready = isReadyToSend().ok;

    if (!ready) {
      els.modeBadge.textContent = "Setup needed";
      els.modeBadge.className = "badge badge-muted";
      els.statusDot.className = "ai-dot";
      els.toggleBtn.title = "Open AI coding assistant (configure local AI or your own API key)";
    } else if (local) {
      els.modeBadge.textContent = "Local";
      els.modeBadge.className = "badge badge-ok";
      els.statusDot.className = "ai-dot is-local";
      els.toggleBtn.title = `AI assistant connected to local server (${state.model})`;
    } else {
      els.modeBadge.textContent = "Cloud";
      els.modeBadge.className = "badge badge-warn";
      els.statusDot.className = "ai-dot is-cloud";
      els.toggleBtn.title = `AI assistant connected to ${preset.label} (${state.model})`;
    }

    els.keyWrap.classList.toggle("ai-field-optional", !preset.needsKey);
    els.keyLabel.textContent = preset.needsKey ? "API key" : "API key (optional)";
    els.pkceBtn.classList.toggle("hidden", !preset.supportsPkce);

    if (preset.corsHint) {
      els.corsHint.textContent = preset.corsHint;
      els.corsHint.classList.remove("hidden");
    } else {
      els.corsHint.textContent = "";
      els.corsHint.classList.add("hidden");
    }
    renderPresetControls();
    syncQuickModelSelect();
  }

  function syncFormFromState() {
    els.providerSelect.value = state.provider;
    els.endpointInput.value = state.endpoint;
    els.modelInput.value = state.model;
    els.keyInput.value = apiKey;
    els.rememberKeyCheck.checked = state.rememberKey;
    els.toolsCheck.checked = state.toolsEnabled;
    els.contextCheck.checked = state.includeContext;
    updateStatusIndicators();
  }

  function setSetupOpen(open) {
    setupOpen = Boolean(open);
    if (!setupOpen && presetFormOpen) closePresetForm();
    els.setupPanel.classList.toggle("hidden", !setupOpen);
    els.setupToggleBtn.setAttribute("aria-expanded", String(setupOpen));
    els.setupToggleBtn.classList.toggle("active", setupOpen);
  }

  function setBenchOpen(open) {
    benchOpen = Boolean(open);
    if (hud.benchPanel) hud.benchPanel.classList.toggle("hidden", !benchOpen);
    if (hud.benchToggleBtn) {
      hud.benchToggleBtn.setAttribute("aria-expanded", String(benchOpen));
      hud.benchToggleBtn.classList.toggle("active", benchOpen);
    }
  }

  function updateHudLive({ genRate = "", promptRate = "", ttft = "", verdict = null, show = true } = {}) {
    if (!hud.statsWrap) return;
    hud.statsWrap.classList.toggle("hidden", !show);
    if (!show) return;
    if (hud.genVal) hud.genVal.textContent = genRate || "\u2014";
    if (hud.promptVal) hud.promptVal.textContent = promptRate || "\u2014";
    if (hud.ttftVal) hud.ttftVal.textContent = ttft || "\u2014";
    if (hud.verifyEl && verdict) {
      hud.verifyEl.textContent = verdict.label || "\u2014";
      hud.verifyEl.title = verdict.detail || "Objective badc compiler/runtime verification";
      hud.verifyEl.className = `ai-hud-verify${verdict.status && verdict.status !== "none" ? ` is-${verdict.status}` : ""}`;
    }
  }

  function renderBenchTable() {
    if (hud.benchToggleBtn) {
      hud.benchToggleBtn.textContent = benchRuns.length ? `Bench (${benchRuns.length})` : "Bench";
    }
    if (hud.benchTitle) {
      hud.benchTitle.textContent = benchRuns.length
        ? `Session benchmark (${benchRuns.length} run${benchRuns.length === 1 ? "" : "s"})`
        : "Session benchmark";
    }
    if (!hud.benchBody) return;
    if (!benchRuns.length) {
      hud.benchBody.innerHTML =
        `<div class="ai-bench-empty">Run prompts across models to compare tok/s, TTFT, and badc pass/fail side by side.</div>`;
      return;
    }

    // Identify fastest passing (or overall) tok/s for subtle highlight.
    const passingRates = benchRuns
      .filter((r) => r.verdict?.status === "ok" && r.tokPerSec > 0)
      .map((r) => r.tokPerSec);
    const allRates = benchRuns.filter((r) => r.tokPerSec > 0).map((r) => r.tokPerSec);
    const bestRate = Math.max(0, ...(passingRates.length ? passingRates : allRates));

    const rowsHtml = benchRuns
      .map((r, i) => {
        const genText = r.tokPerSec ? `${r.exact ? "" : "~"}${formatTokRate(r.tokPerSec)}` : "\u2014";
        const ttftText = r.ttftMs != null ? formatMs(r.ttftMs) : "\u2014";
        const wallText = r.totalMs != null ? formatMs(r.totalMs) : "\u2014";
        const isBest = bestRate > 0 && r.tokPerSec === bestRate && benchRuns.length > 1;
        const vStatus = r.verdict?.status || "none";
        const tipBits = [
          `#${i + 1} ${r.model}`,
          r.promptTokPerSec ? `Prefill: ${formatTokRate(r.promptTokPerSec)} tok/s` : "",
          r.completionTokens || r.promptTokens ? `Tokens: ${r.completionTokens} out / ${r.promptTokens} in` : "",
          r.verdict?.detail || "",
          r.prompt || "",
        ].filter(Boolean);
        return (
          `<tr title="${escapeHtml(tipBits.join(" \u00b7 "))}">` +
          `<td class="ai-bench-model" title="${escapeHtml(r.model)}">${escapeHtml(r.model)}</td>` +
          `<td class="num${isBest ? " ai-bench-best" : ""}">${escapeHtml(genText)}</td>` +
          `<td class="num">${escapeHtml(ttftText)}</td>` +
          `<td class="ai-bench-v-${escapeHtml(vStatus)}" title="${escapeHtml(r.verdict?.detail || "")}">${escapeHtml(r.verdict?.label || "\u2014")}</td>` +
          `<td class="num">${escapeHtml(wallText)}</td>` +
          `</tr>`
        );
      })
      .join("");

    hud.benchBody.innerHTML =
      `<table class="ai-bench-table"><thead><tr>` +
      `<th>Model</th><th class="num" title="Generation tokens/sec">Gen</th><th class="num" title="Time to first token">TTFT</th><th>Verify</th><th class="num">Wall</th>` +
      `</tr></thead><tbody>${rowsHtml}</tbody></table>`;
  }

  async function autoDiscoverLocalModels() {
    const endpoint = trimSlash(state.endpoint);
    const reqSlot = keySlot(state.provider, endpoint);
    if (!endpoint || !isLocalEndpoint(endpoint) || reqSlot === autoFetchedSlot) return;
    autoFetchedSlot = reqSlot;
    const ctrl = new AbortController();
    const timer = setTimeout(() => ctrl.abort(), 2500);
    try {
      const models = await fetchModels(currentConfig(), ctrl.signal);
      if (keySlot(state.provider, state.endpoint) !== reqSlot) return;
      if (models.length) populateModelList(models, { autoSelect: !getActivePreset() });
    } catch {
      if (autoFetchedSlot === reqSlot) autoFetchedSlot = "";
    } finally {
      clearTimeout(timer);
    }
  }

  function setOpen(open, { persist = true, focus = false } = {}) {
    state.open = Boolean(open);
    els.panel.classList.toggle("hidden", !state.open);
    els.workspace.classList.toggle("ai-open", state.open);
    els.toggleBtn.setAttribute("aria-expanded", String(state.open));
    els.toggleBtn.classList.toggle("active", state.open);
    if (state.open) {
      if (!isReadyToSend().ok) setSetupOpen(true);
      autoDiscoverLocalModels();
    }
    if (persist) saveConfigToStorage(state);
    if (focus) {
      if (state.open) {
        (setupOpen && !isReadyToSend().ok ? els.providerSelect : els.input).focus();
      } else {
        els.toggleBtn.focus();
      }
    }
  }

  function setTestStatus(kind, text) {
    els.testStatus.textContent = text || "";
    els.testStatus.className = `ai-test-status${kind ? ` is-${kind}` : ""}`;
    els.testStatus.classList.toggle("hidden", !text);
  }

  function populateModelList(models, { autoSelect = true } = {}) {
    availableModels = Array.isArray(models) ? [...models] : [];
    els.modelList.innerHTML = "";
    for (const id of availableModels) {
      const opt = document.createElement("option");
      opt.value = id;
      els.modelList.appendChild(opt);
    }
    if (autoSelect && availableModels.length && !state.model.trim()) {
      state.model = availableModels[0];
      els.modelInput.value = state.model;
      saveConfigToStorage(state);
    }
    updateStatusIndicators();
  }

  function setBusy(nextBusy) {
    busy = nextBusy;
    els.sendBtn.classList.toggle("hidden", busy);
    els.stopBtn.classList.toggle("hidden", !busy);
    els.input.disabled = busy;
    els.clearBtn.disabled = busy;
    if (hud.quickModel) hud.quickModel.disabled = busy;
    if (busy && modelMenuOpen) setModelMenuOpen(false);
    if (busy && presetFormOpen) closePresetForm();
    if (hud.replayBtn) hud.replayBtn.disabled = busy;
    for (const chip of els.quickChips) chip.disabled = busy;
    renderPresetControls();
  }

  function updateEmptyState() {
    els.emptyState.classList.toggle("hidden", history.length > 0);
  }

  function scrollMessagesToBottom() {
    els.messages.scrollTop = els.messages.scrollHeight;
  }

  function appendUserBubble(text) {
    const article = document.createElement("article");
    article.className = "ai-msg ai-msg-user";
    const body = document.createElement("div");
    body.className = "ai-msg-body";
    body.textContent = text;
    article.appendChild(body);
    els.messages.appendChild(article);
    scrollMessagesToBottom();
    return article;
  }

  function createAssistantBubble() {
    const article = document.createElement("article");
    article.className = "ai-msg ai-msg-assistant";

    const reasoningEl = document.createElement("details");
    reasoningEl.className = "ai-reasoning hidden";
    const reasoningSummary = document.createElement("summary");
    reasoningSummary.textContent = "Reasoning";
    const reasoningPre = document.createElement("pre");
    reasoningPre.className = "ai-reasoning-body";
    reasoningEl.append(reasoningSummary, reasoningPre);

    const toolsEl = document.createElement("div");
    toolsEl.className = "ai-tools hidden";

    const progressEl = document.createElement("div");
    progressEl.className = "ai-tool-progress hidden";
    const pulseDot = document.createElement("span");
    pulseDot.className = "ai-pulse";
    pulseDot.setAttribute("aria-hidden", "true");
    const progressText = document.createElement("span");
    progressEl.append(pulseDot, progressText);

    const bodyEl = document.createElement("div");
    bodyEl.className = "ai-msg-body";

    const metricsEl = document.createElement("div");
    metricsEl.className = "ai-msg-metrics hidden";

    const actionsEl = document.createElement("div");
    actionsEl.className = "ai-msg-actions hidden";

    article.append(reasoningEl, toolsEl, bodyEl, progressEl, metricsEl, actionsEl);
    els.messages.appendChild(article);
    scrollMessagesToBottom();

    return {
      article,
      reasoningEl,
      reasoningSummary,
      reasoningPre,
      toolsEl,
      progressEl,
      progressText,
      bodyEl,
      metricsEl,
      actionsEl,
    };
  }

  function appendToolChip(toolsEl, ev) {
    toolsEl.classList.remove("hidden");
    const { ok, label, detail } = summarizeToolEvent(ev);
    const chip = document.createElement("div");
    chip.className = `ai-tool-chip ${ok ? "ai-tool-ok" : "ai-tool-err"}`;
    const nameEl = document.createElement("span");
    nameEl.className = "ai-tool-name";
    nameEl.textContent = label;
    chip.appendChild(nameEl);
    if (detail) {
      const detEl = document.createElement("span");
      detEl.className = "ai-tool-detail";
      detEl.textContent = detail;
      chip.appendChild(detEl);
    }
    toolsEl.appendChild(chip);
    scrollMessagesToBottom();
  }

  function attachUndoButton(actionsEl, snapshot, mutationCount) {
    actionsEl.classList.remove("hidden");
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn btn-xs btn-secondary ai-undo-btn";
    btn.textContent = `Undo AI Edits (${mutationCount})`;
    btn.title = "Restore project files and settings to their state before this AI response";
    btn.addEventListener("click", () => {
      actionsEl.querySelector(".ai-inline-err")?.remove();
      const res = bridge.restoreSnapshot(snapshot);
      if (res && res.ok === false) {
        const errSpan = document.createElement("span");
        errSpan.className = "ai-inline-err";
        errSpan.setAttribute("role", "alert");
        errSpan.textContent = res.error || "Could not restore snapshot.";
        actionsEl.appendChild(errSpan);
        return;
      }
      btn.textContent = "Edits Undone";
      btn.disabled = true;
    });
    actionsEl.appendChild(btn);
  }

  function autoResizeInput() {
    els.input.style.height = "auto";
    els.input.style.height = `${Math.min(els.input.scrollHeight, 144)}px`;
  }

  async function sendPrompt(rawPrompt) {
    if (busy) return;
    const text = String(rawPrompt ?? els.input.value).trim();
    if (!text) return;

    const readiness = isReadyToSend();
    if (!readiness.ok) {
      setSetupOpen(true);
      setTestStatus("err", readiness.reason);
      return;
    }

    setTestStatus("", "");
    if (!state.configured) {
      state.configured = true;
      saveConfigToStorage(state);
    }
    if (setupOpen) setSetupOpen(false);
    els.input.value = "";
    autoResizeInput();

    history.push({ role: "user", content: text });
    updateEmptyState();
    appendUserBubble(text);

    const bubble = createAssistantBubble();
    const preSnapshot = bridge.snapshot();
    const turnConfig = currentConfig();
    lastRun = { prompt: text, preSnapshot };
    let mutationCount = 0;

    setBusy(true);
    abortController = new AbortController();

    let committedText = "";
    let stepStream = "";
    let reasoningText = "";
    const turnStartedAt = Date.now();
    let firstTokenMs = null;
    let lastDeltaAt = turnStartedAt;
    let phase = "waiting";
    let activeToolLabel = "";
    let activeToolChars = 0;
    let liveStepTokens = 0;
    let liveStepGenMs = 0;
    const liveToolLog = [];

    updateHudLive({
      genRate: "\u2026",
      promptRate: "\u2014",
      ttft: "\u2026",
      verdict: { status: "none", label: "Running\u2026", detail: "Turn in progress" },
      show: true,
    });

    const recordFirstToken = () => {
      if (firstTokenMs === null) {
        firstTokenMs = Math.max(0, Date.now() - turnStartedAt);
      }
    };

    const liveRate = () => {
      if (liveStepTokens >= 3 && liveStepGenMs >= 200) {
        return liveStepTokens / (liveStepGenMs / 1000);
      }
      return 0;
    };

    const liveRateSuffix = () => {
      const r = liveRate();
      if (r > 0) return ` \u00b7 ~${formatTokRate(r)} tok/s \u00b7 ${liveStepTokens} tok`;
      return liveStepTokens > 0 ? ` \u00b7 ${liveStepTokens} tok` : "";
    };

    const updateLiveStatus = () => {
      const elapsedSec = Math.max(0, Math.floor((Date.now() - turnStartedAt) / 1000));
      const quietMs = Date.now() - lastDeltaAt;
      let label;
      if (phase === "tool_run") {
        label = `Running ${activeToolLabel}\u2026 (${elapsedSec}s)`;
      } else if (phase === "tool_stream") {
        const size = formatBytesCompact(activeToolChars) || "0 B";
        label = `Streaming ${activeToolLabel} (${size})${liveRateSuffix()} \u00b7 ${elapsedSec}s`;
      } else if (phase === "reasoning") {
        label = `Reasoning${liveRateSuffix()} \u00b7 ${elapsedSec}s`;
      } else if (phase === "text" && quietMs >= 1500) {
        label = `Model generating tool call\u2026 (${elapsedSec}s)`;
      } else if (phase === "text") {
        label = `Streaming${liveRateSuffix()} \u00b7 ${elapsedSec}s`;
      } else {
        label = `Waiting for ${turnConfig.model || "model"}\u2026 (${elapsedSec}s)`;
      }
      bubble.progressText.textContent = label;
      bubble.progressEl.classList.remove("hidden");

      const r = liveRate();
      updateHudLive({
        genRate: r > 0 ? `~${formatTokRate(r)} t/s` : "\u2026",
        promptRate: "\u2014",
        ttft: firstTokenMs != null ? formatMs(firstTokenMs) : `${elapsedSec}s`,
        verdict: liveToolLog.length
          ? extractVerificationVerdict(liveToolLog)
          : { status: "none", label: "Running\u2026", detail: label },
        show: true,
      });
    };

    updateLiveStatus();
    const heartbeatTimer = setInterval(updateLiveStatus, 500);

    try {
      const contextStr = turnConfig.includeContext ? bridge.getProjectContext() : "";
      const res = await runAgentTurn({
        config: turnConfig,
        history,
        toolsEnabled: turnConfig.toolsEnabled,
        projectContext: contextStr,
        executeTool: async (name, args) => {
          const out = await bridge.executeTool(name, args);
          if (MUTATING_TOOLS.has(name) && out?.ok !== false) {
            mutationCount++;
          }
          return out;
        },
        onReasoningDelta: (chunk, _step, tokCount, genMs) => {
          recordFirstToken();
          phase = "reasoning";
          lastDeltaAt = Date.now();
          if (typeof tokCount === "number") liveStepTokens = tokCount;
          if (typeof genMs === "number") liveStepGenMs = genMs;
          reasoningText += chunk;
          bubble.reasoningEl.classList.remove("hidden");
          bubble.reasoningSummary.textContent = `Reasoning (${reasoningText.length} chars)`;
          bubble.reasoningPre.textContent = reasoningText;
          updateLiveStatus();
          scrollMessagesToBottom();
        },
        onTextDelta: (chunk, _step, tokCount, genMs) => {
          recordFirstToken();
          phase = "text";
          lastDeltaAt = Date.now();
          if (typeof tokCount === "number") liveStepTokens = tokCount;
          if (typeof genMs === "number") liveStepGenMs = genMs;
          stepStream += chunk;
          const preview = committedText ? `${committedText}\n\n${stepStream}` : stepStream;
          bubble.bodyEl.innerHTML = renderMarkdownSafe(preview);
          scrollMessagesToBottom();
        },
        onToolProgress: ({ name, chars, tokens, genMs }) => {
          recordFirstToken();
          phase = "tool_stream";
          activeToolLabel = name;
          activeToolChars = chars;
          if (typeof tokens === "number") liveStepTokens = tokens;
          if (typeof genMs === "number") liveStepGenMs = genMs;
          lastDeltaAt = Date.now();
          updateLiveStatus();
          scrollMessagesToBottom();
        },
        onToolStart: (name) => {
          phase = "tool_run";
          activeToolLabel = name;
          liveStepTokens = 0;
          liveStepGenMs = 0;
          lastDeltaAt = Date.now();
          updateLiveStatus();
          scrollMessagesToBottom();
        },
        onStepComplete: (cleanSoFar) => {
          committedText = cleanSoFar;
          stepStream = "";
          phase = "waiting";
          liveStepTokens = 0;
          liveStepGenMs = 0;
          lastDeltaAt = Date.now();
          bubble.bodyEl.innerHTML = cleanSoFar ? renderMarkdownSafe(cleanSoFar) : "";
          updateLiveStatus();
          scrollMessagesToBottom();
        },
        onToolEvent: (ev) => {
          phase = "waiting";
          lastDeltaAt = Date.now();
          liveToolLog.push(ev);
          appendToolChip(bubble.toolsEl, ev);
          updateLiveStatus();
        },
        signal: abortController.signal,
      });

      const finalText =
        res.content || (res.toolLog.length ? "Done." : committedText || "(empty response)");
      bubble.bodyEl.innerHTML = renderMarkdownSafe(finalText);
      const metricsInfo = formatMetricsSummary(res.metrics);
      if (metricsInfo?.text) {
        bubble.metricsEl.textContent = metricsInfo.text;
        bubble.metricsEl.title = metricsInfo.tooltip;
        bubble.metricsEl.classList.remove("hidden");
      }

      const entry = buildBenchmarkEntry({
        id: benchRuns.length + 1,
        model: turnConfig.model,
        provider: turnConfig.provider,
        target: typeof bridge.getTarget === "function" ? bridge.getTarget() : "",
        prompt: text,
        metrics: res.metrics,
        toolLog: res.toolLog,
      });
      benchRuns.push(entry);
      renderBenchTable();
      updateHudLive({
        genRate: entry.tokPerSec ? `${entry.exact ? "" : "~"}${formatTokRate(entry.tokPerSec)} t/s` : "\u2014",
        promptRate: entry.promptTokPerSec ? `${formatTokRate(entry.promptTokPerSec)} t/s` : "\u2014",
        ttft: entry.ttftMs != null ? formatMs(entry.ttftMs) : "\u2014",
        verdict: entry.verdict,
        show: true,
      });
      if (hud.replayBtn) hud.replayBtn.classList.remove("hidden");

      history.push({ role: "assistant", content: finalText });
      if (mutationCount > 0) {
        attachUndoButton(bubble.actionsEl, preSnapshot, mutationCount);
      }
    } catch (err) {
      const isAbort = err?.name === "AbortError";
      const msg = isAbort ? "Stopped." : err?.message || String(err);
      const partial = committedText || stepStream;
      if (partial) {
        bubble.bodyEl.innerHTML =
          renderMarkdownSafe(partial) + `<p class="ai-msg-err">${escapeHtml(msg)}</p>`;
        history.push({ role: "assistant", content: partial });
      } else {
        bubble.bodyEl.innerHTML = `<p class="ai-msg-err">${escapeHtml(msg)}</p>`;
        history.pop();
        updateEmptyState();
      }
      updateHudLive({
        genRate: "\u2014",
        promptRate: "\u2014",
        ttft: firstTokenMs != null ? formatMs(firstTokenMs) : "\u2014",
        verdict: { status: "err", label: isAbort ? "STOPPED" : "ERROR", detail: msg },
        show: true,
      });
      if (hud.replayBtn) hud.replayBtn.classList.remove("hidden");
      if (mutationCount > 0) {
        attachUndoButton(bubble.actionsEl, preSnapshot, mutationCount);
      }
    } finally {
      clearInterval(heartbeatTimer);
      bubble.progressEl.classList.add("hidden");
      abortController = null;
      setBusy(false);
      scrollMessagesToBottom();
      els.input.focus();
    }
  }

  // --- Wire UI events ---

  els.toggleBtn.addEventListener("click", () => {
    setOpen(!state.open, { focus: true });
  });

  els.closeBtn.addEventListener("click", () => {
    setOpen(false, { focus: true });
  });

  els.setupToggleBtn.addEventListener("click", () => {
    const next = !setupOpen;
    if (!next && !state.configured) {
      state.configured = true;
      saveConfigToStorage(state);
    }
    setSetupOpen(next);
  });

  els.clearBtn.addEventListener("click", () => {
    if (busy) return;
    history = [];
    els.messages.querySelectorAll(".ai-msg").forEach((n) => n.remove());
    updateEmptyState();
    els.input.focus();
  });

  if (hud.quickModel && hud.quickModelMenu) {
    hud.quickModel.addEventListener("click", () => {
      if (busy) return;
      const next = !modelMenuOpen;
      setModelMenuOpen(next, { focus: next });
      if (next && !availableModels.length) autoDiscoverLocalModels();
    });

    hud.quickModel.addEventListener("keydown", (e) => {
      if (busy) return;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setModelMenuOpen(true, { focus: true });
      }
    });

    hud.quickModelMenu.addEventListener("click", async (e) => {
      const presetOpt = e.target.closest(".ai-preset-option[data-preset-id]");
      if (presetOpt) {
        applyPresetById(presetOpt.dataset.presetId, { fromQuickMenu: true });
        return;
      }
      const opt = e.target.closest(".ai-model-option[data-model-id]");
      if (opt) {
        selectQuickModel(opt.dataset.modelId);
        return;
      }
      const quickSaveBtn = e.target.closest(".ai-preset-quick-save");
      if (quickSaveBtn) {
        setModelMenuOpen(false);
        setSetupOpen(true);
        openPresetForm();
        return;
      }
      const refreshBtn = e.target.closest(".ai-model-refresh");
      if (refreshBtn) {
        const reqSlot = keySlot(state.provider, state.endpoint);
        refreshBtn.disabled = true;
        refreshBtn.textContent = "Refreshing\u2026";
        try {
          const models = await fetchModels(currentConfig());
          if (keySlot(state.provider, state.endpoint) !== reqSlot) return;
          populateModelList(models, { autoSelect: !getActivePreset() });
          if (modelMenuOpen) hud.quickModelMenu.querySelector(".ai-model-refresh")?.focus();
        } catch (err) {
          refreshBtn.disabled = false;
          refreshBtn.textContent = "Refresh list";
          if (keySlot(state.provider, state.endpoint) !== reqSlot) return;
          setSetupOpen(true);
          setTestStatus("err", err?.message || String(err));
          setModelMenuOpen(false, { focus: modelMenuOpen });
        }
      }
    });

    hud.quickModelMenu.addEventListener("keydown", (e) => {
      const opts = Array.from(hud.quickModelMenu.querySelectorAll(".ai-preset-option, .ai-model-option"));
      if (!opts.length) return;
      const idx = opts.indexOf(document.activeElement);
      if (e.key === "ArrowDown") {
        e.preventDefault();
        opts[idx < 0 ? 0 : (idx + 1) % opts.length].focus();
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        opts[idx <= 0 ? opts.length - 1 : idx - 1].focus();
      } else if (e.key === "Home") {
        e.preventDefault();
        opts[0].focus();
      } else if (e.key === "End") {
        e.preventDefault();
        opts[opts.length - 1].focus();
      }
    });

    hud.telemetryTop?.addEventListener("focusout", (e) => {
      if (
        modelMenuOpen &&
        e.relatedTarget &&
        !hud.quickModelMenu.contains(e.relatedTarget) &&
        !hud.quickModel.contains(e.relatedTarget)
      ) {
        setModelMenuOpen(false);
      }
    });

    document.addEventListener("pointerdown", (e) => {
      if (
        modelMenuOpen &&
        !hud.quickModelMenu.contains(e.target) &&
        !hud.quickModel.contains(e.target)
      ) {
        setModelMenuOpen(false);
      }
    });
  }

  if (hud.benchToggleBtn) {
    hud.benchToggleBtn.addEventListener("click", () => {
      setBenchOpen(!benchOpen);
    });
  }

  if (hud.replayBtn) {
    hud.replayBtn.addEventListener("click", () => {
      if (busy || !lastRun) return;
      const readiness = isReadyToSend();
      if (!readiness.ok) {
        setSetupOpen(true);
        setTestStatus("err", readiness.reason);
        return;
      }
      const res = bridge.restoreSnapshot(lastRun.preSnapshot);
      if (res && res.ok === false) {
        updateHudLive({
          genRate: hud.genVal?.textContent || "\u2014",
          promptRate: hud.promptVal?.textContent || "\u2014",
          ttft: hud.ttftVal?.textContent || "\u2014",
          verdict: { status: "err", label: "Restore blocked", detail: res.error || "Cannot restore snapshot" },
          show: true,
        });
        return;
      }
      // Fresh history for an apples-to-apples benchmark comparison across models.
      history = [];
      els.messages.querySelectorAll(".ai-msg").forEach((n) => n.remove());
      updateEmptyState();
      sendPrompt(lastRun.prompt);
    });
  }

  async function copyWithFlash(btn, text, defaultLabel) {
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      btn.textContent = "Copied";
      setTimeout(() => {
        btn.textContent = defaultLabel;
      }, 1400);
    } catch {
      btn.textContent = "Failed";
      setTimeout(() => {
        btn.textContent = defaultLabel;
      }, 1400);
    }
  }

  if (hud.benchCopyMd) {
    hud.benchCopyMd.addEventListener("click", () => {
      copyWithFlash(hud.benchCopyMd, renderBenchmarkMarkdown(benchRuns), "Copy MD");
    });
  }

  if (hud.benchCopyJson) {
    hud.benchCopyJson.addEventListener("click", () => {
      copyWithFlash(hud.benchCopyJson, JSON.stringify(benchRuns, null, 2), "JSON");
    });
  }

  if (hud.benchClear) {
    hud.benchClear.addEventListener("click", () => {
      benchRuns = [];
      renderBenchTable();
    });
  }

  if (presetEls.select) {
    presetEls.select.addEventListener("change", () => {
      if (busy) return;
      const nextId = presetEls.select.value;
      if (nextId) applyPresetById(nextId);
    });
  }

  if (presetEls.saveBtn) {
    presetEls.saveBtn.addEventListener("click", () => {
      if (busy) return;
      updateActivePreset();
    });
  }

  if (presetEls.newBtn) {
    presetEls.newBtn.addEventListener("click", () => {
      if (busy) return;
      if (presetFormOpen) closePresetForm({ focus: true });
      else openPresetForm();
    });
  }

  if (presetEls.deleteBtn) {
    presetEls.deleteBtn.addEventListener("click", () => {
      if (busy) return;
      deleteActivePreset();
    });
  }

  if (presetEls.confirmBtn) {
    presetEls.confirmBtn.addEventListener("click", () => {
      saveNewPreset(presetEls.nameInput?.value || "");
    });
  }

  if (presetEls.cancelBtn) {
    presetEls.cancelBtn.addEventListener("click", () => {
      closePresetForm({ focus: true });
    });
  }

  if (presetEls.nameInput) {
    presetEls.nameInput.addEventListener("keydown", (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        saveNewPreset(presetEls.nameInput.value);
      } else if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closePresetForm({ focus: true });
      }
    });
  }

  els.providerSelect.addEventListener("change", () => {
    const nextId = els.providerSelect.value;
    const preset = AI_PROVIDERS[nextId] || AI_PROVIDERS.custom;
    state.provider = preset.id;
    state.endpoint = preset.endpoint;
    state.model = preset.defaultModel;
    switchKeySlot(keySlot(state.provider, state.endpoint));
    resetAvailableModels();
    saveConfigToStorage(state);
    syncFormFromState();
    setTestStatus("", "");
    if (state.open) autoDiscoverLocalModels();
  });

  els.endpointInput.addEventListener("input", () => {
    state.endpoint = els.endpointInput.value.trim();
    const nextSlot = keySlot(state.provider, state.endpoint);
    if (nextSlot !== activeKeySlot) {
      resetAvailableModels();
      switchKeySlot(nextSlot);
    }
    saveConfigToStorage(state);
    updateStatusIndicators();
  });

  els.modelInput.addEventListener("input", () => {
    state.model = els.modelInput.value.trim();
    saveConfigToStorage(state);
    updateStatusIndicators();
  });

  els.keyInput.addEventListener("input", () => {
    apiKey = els.keyInput.value.trim();
    persistKey();
    updateStatusIndicators();
  });

  els.rememberKeyCheck.addEventListener("change", () => {
    state.rememberKey = els.rememberKeyCheck.checked;
    persistKey();
    saveConfigToStorage(state);
  });

  els.toolsCheck.addEventListener("change", () => {
    state.toolsEnabled = els.toolsCheck.checked;
    saveConfigToStorage(state);
    updateStatusIndicators();
  });

  els.contextCheck.addEventListener("change", () => {
    state.includeContext = els.contextCheck.checked;
    saveConfigToStorage(state);
    updateStatusIndicators();
  });

  els.fetchModelsBtn.addEventListener("click", async () => {
    const reqSlot = keySlot(state.provider, state.endpoint);
    els.fetchModelsBtn.disabled = true;
    setTestStatus("muted", "Fetching models\u2026");
    try {
      const models = await fetchModels(currentConfig());
      if (keySlot(state.provider, state.endpoint) !== reqSlot) return;
      populateModelList(models);
      setTestStatus(
        models.length ? "ok" : "warn",
        models.length ? `Found ${plural(models.length, "model")}.` : "No models returned by endpoint."
      );
    } catch (err) {
      if (keySlot(state.provider, state.endpoint) !== reqSlot) return;
      setTestStatus("err", err?.message || String(err));
    } finally {
      els.fetchModelsBtn.disabled = false;
    }
  });

  els.testBtn.addEventListener("click", async () => {
    const reqSlot = keySlot(state.provider, state.endpoint);
    els.testBtn.disabled = true;
    setTestStatus("muted", "Testing connection\u2026");
    try {
      const res = await testConnection(currentConfig());
      if (keySlot(state.provider, state.endpoint) !== reqSlot) return;
      if (res.models?.length) populateModelList(res.models);
      if (res.ok && !state.configured) {
        state.configured = true;
        saveConfigToStorage(state);
      }
      setTestStatus(res.ok ? "ok" : "err", res.message);
    } finally {
      els.testBtn.disabled = false;
    }
  });

  els.pkceBtn.addEventListener("click", async () => {
    try {
      await startOpenRouterPkce();
    } catch (err) {
      setTestStatus("err", err?.message || String(err));
    }
  });

  els.sendBtn.addEventListener("click", () => sendPrompt());

  els.stopBtn.addEventListener("click", () => {
    if (abortController) abortController.abort();
  });

  els.input.addEventListener("input", autoResizeInput);
  els.input.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      sendPrompt();
    }
  });

  els.panel.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      if (presetFormOpen) {
        e.stopPropagation();
        closePresetForm({ focus: true });
      } else if (modelMenuOpen) {
        e.stopPropagation();
        setModelMenuOpen(false, { focus: true });
      } else if (benchOpen) {
        e.stopPropagation();
        setBenchOpen(false);
        hud.benchToggleBtn?.focus();
      } else if (setupOpen) {
        e.stopPropagation();
        setSetupOpen(false);
        els.setupToggleBtn.focus();
      } else if (state.open) {
        e.stopPropagation();
        setOpen(false, { focus: true });
      }
    }
  });

  els.messages.addEventListener("click", async (e) => {
    const copyBtn = e.target.closest(".ai-copy-code");
    if (copyBtn) {
      const code = copyBtn.closest(".ai-code-block")?.querySelector("pre code")?.textContent || "";
      copyWithFlash(copyBtn, code, "Copy");
      return;
    }
    const chip = e.target.closest(".ai-quick-chip[data-prompt]");
    if (chip && !busy) {
      sendPrompt(chip.dataset.prompt);
    }
  });

  // Initialize UI state + handle OpenRouter OAuth PKCE return.
  syncFormFromState();
  renderBenchTable();
  setSetupOpen(!state.configured || !isReadyToSend().ok);
  setOpen(state.open, { persist: false, focus: false });
  updateEmptyState();

  completeOpenRouterPkceFromUrl()
    .then((key) => {
      if (!key) return;
      const preset = AI_PROVIDERS.openrouter;
      const prevProvider = state.provider;
      state.provider = preset.id;
      state.endpoint = preset.endpoint;
      if (prevProvider !== preset.id || !state.model.trim()) {
        state.model = preset.defaultModel;
      }
      const active = getActivePreset();
      if (!active || active.provider !== preset.id || trimSlash(active.endpoint) !== trimSlash(preset.endpoint)) {
        state.activePresetId = "";
      }
      state.configured = true;
      resetAvailableModels();
      activeKeySlot = keySlot(state.provider, state.endpoint);
      apiKey = key;
      persistKey();
      saveConfigToStorage(state);
      syncFormFromState();
      setOpen(true, { persist: true, focus: false });
      setSetupOpen(false);
      setTestStatus("ok", "Signed in with OpenRouter.");
    })
    .catch((err) => {
      setOpen(true, { persist: false, focus: false });
      setSetupOpen(true);
      setTestStatus("err", err?.message || "OpenRouter sign-in failed.");
    });

  return {
    isOpen: () => state.open,
    setOpen,
    sendPrompt,
    getBenchmarkRuns: () => benchRuns.map((r) => ({ ...r })),
  };
}
