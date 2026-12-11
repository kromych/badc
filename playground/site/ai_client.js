// Zero-dependency multi-provider AI client for badc playground.
// Supports local OpenAI-compatible servers (Ollama, LM Studio, llama.cpp),
// OpenRouter (with client-side OAuth PKCE or API key), OpenAI, Anthropic,
// Google Gemini, and custom OpenAI-compatible endpoints, with tool calling.

export const AI_PROVIDERS = {
  ollama: {
    id: "ollama",
    label: "Ollama (Local)",
    protocol: "openai",
    endpoint: "http://127.0.0.1:11434/v1",
    defaultModel: "qwen2.5-coder:7b",
    needsKey: false,
    local: true,
    corsHint: 'Start Ollama with CORS enabled: OLLAMA_ORIGINS="*" ollama serve',
  },
  lmstudio: {
    id: "lmstudio",
    label: "LM Studio / llama.cpp (Local)",
    protocol: "openai",
    endpoint: "http://127.0.0.1:1234/v1",
    defaultModel: "",
    needsKey: false,
    local: true,
    corsHint: "Enable CORS in LM Studio Developer Server settings (or pass --cors to llama-server).",
  },
  openrouter: {
    id: "openrouter",
    label: "OpenRouter (Account / Key)",
    protocol: "openai",
    endpoint: "https://openrouter.ai/api/v1",
    defaultModel: "anthropic/claude-sonnet-4",
    needsKey: true,
    supportsPkce: true,
    local: false,
    corsHint: "",
  },
  openai: {
    id: "openai",
    label: "OpenAI (API Key)",
    protocol: "openai",
    endpoint: "https://api.openai.com/v1",
    defaultModel: "gpt-4.1-mini",
    needsKey: true,
    local: false,
    corsHint: "",
  },
  anthropic: {
    id: "anthropic",
    label: "Anthropic Claude (API Key)",
    protocol: "anthropic",
    endpoint: "https://api.anthropic.com/v1/messages",
    defaultModel: "claude-sonnet-4-20250514",
    needsKey: true,
    local: false,
    corsHint: "",
  },
  gemini: {
    id: "gemini",
    label: "Google Gemini (API Key)",
    protocol: "gemini",
    endpoint: "https://generativelanguage.googleapis.com/v1beta",
    defaultModel: "gemini-2.5-flash",
    needsKey: true,
    local: false,
    corsHint: "",
  },
  custom: {
    id: "custom",
    label: "Custom OpenAI-Compatible",
    protocol: "openai",
    endpoint: "http://127.0.0.1:8000/v1",
    defaultModel: "",
    needsKey: false,
    local: false,
    corsHint: "Ensure your server sends Access-Control-Allow-Origin and Access-Control-Allow-Headers.",
  },
};

export const AI_TOOLS = [
  {
    name: "search_examples",
    description: "Search built-in badc playground examples by keyword query (e.g. 'fibonacci', 'minifilter', 'ioctl', 'nqueens', 'uefi', 'wfp', 'macos', 'zig'), hierarchical group ('root', 'Linux', 'macOS', 'Windows', 'Windows/Drivers'), or language.",
    parameters: {
      type: "object",
      properties: {
        query: { type: "string", description: "Keyword search query (omit to list all matching examples)." },
        group: { type: "string", description: "Optional group filter: 'root', 'Linux', 'macOS', 'Windows', or 'Windows/Drivers'." },
        language: { type: "string", enum: ["c", "modula2", "hare", "c3", "zig", "asm"] },
      },
      required: [],
    },
  },
  {
    name: "load_example",
    description: "Find and load a built-in playground example into the editor by exact ID or keyword query (sets the example dropdown, files, target, binary kind, language, and flags). If multiple examples match ambiguously, returns the candidate list.",
    parameters: {
      type: "object",
      properties: {
        id: { type: "string", description: "Exact example ID (e.g. 'hello-fib', 'win-driver-minifilter')." },
        query: { type: "string", description: "Search query to find and load an example if ID is unknown (e.g. 'fibonacci', 'minifilter', 'sudoku')." },
        language: { type: "string", enum: ["c", "modula2", "hare", "c3", "zig", "asm"], description: "Optional language variant to load (e.g. 'c', 'modula2', 'zig')." },
        group: { type: "string", description: "Optional OS/group filter to narrow query matches." },
      },
      required: [],
    },
  },
  {
    name: "list_files",
    description: "List all files in the current playground project along with target, binary kind, mode, flags, and latest diagnostics.",
    parameters: { type: "object", properties: {}, required: [] },
  },
  {
    name: "read_file",
    description: "Read a file in the current playground project. Returns both exact raw `content` (for edit_file) and 1-based line-numbered `numbered_content` (for setting accurate breakpoints).",
    parameters: {
      type: "object",
      properties: {
        name: { type: "string", description: "Exact filename in the project (e.g. main.c, Fibonacci.mod, driver.c)." },
      },
      required: ["name"],
    },
  },
  {
    name: "write_file",
    description: "Create a new file or completely replace a small file in the current playground project (256 KiB total limit across all tabs). For targeted changes to an existing file, prefer `edit_file` instead of rewriting the whole file.",
    parameters: {
      type: "object",
      properties: {
        name: { type: "string", description: "Filename to create or overwrite (e.g. main.c, helper.h)." },
        content: { type: "string", description: "Complete file contents." },
      },
      required: ["name", "content"],
    },
  },
  {
    name: "edit_file",
    description: "Surgically edit an existing file using exact search-and-replace (old_text -> new_text, or an edits array). Much faster and safer than write_file for large files like Windows drivers.",
    parameters: {
      type: "object",
      properties: {
        name: { type: "string", description: "Existing filename to edit (e.g. driver.c, main.c)." },
        old_text: { type: "string", description: "Exact existing snippet to replace (include surrounding lines if needed to match uniquely)." },
        new_text: { type: "string", description: "Replacement text (use '' to delete old_text)." },
        edits: {
          type: "array",
          description: "Optional batch of { old_text, new_text } replacements.",
          items: {
            type: "object",
            properties: {
              old_text: { type: "string" },
              new_text: { type: "string" },
            },
            required: ["old_text", "new_text"],
          },
        },
        replace_all: { type: "boolean", description: "Replace all occurrences of old_text (default false)." },
      },
      required: ["name"],
    },
  },
  {
    name: "rename_file",
    description: "Rename a file tab in the current playground project.",
    parameters: {
      type: "object",
      properties: {
        old_name: { type: "string", description: "Current filename." },
        new_name: { type: "string", description: "New filename." },
      },
      required: ["old_name", "new_name"],
    },
  },
  {
    name: "delete_file",
    description: "Delete a secondary file from the project (cannot delete the last remaining file).",
    parameters: {
      type: "object",
      properties: {
        name: { type: "string", description: "Filename to delete." },
      },
      required: ["name"],
    },
  },
  {
    name: "set_config",
    description: "Update the playground target platform, binary kind, CLI flags, or output mode.",
    parameters: {
      type: "object",
      properties: {
        target: {
          type: "string",
          enum: ["linux-x64", "linux-aarch64", "macos-aarch64", "windows-x64", "windows-arm64"],
        },
        binary_kind: {
          type: "string",
          enum: ["exe", "shared", "obj", "win-gui", "win-driver", "win-native", "efi-app", "efi-boot", "efi-runtime", "efi-rom", "freestanding", "macos-bundle"],
        },
        flags: { type: "string", description: "CLI flags string, e.g. '-O -Wall'." },
        mode: { type: "string", enum: ["run", "asm", "ssa", "pp", "build"] },
      },
      required: [],
    },
  },
  {
    name: "compile_or_run",
    description: "Compile, run in badc's SSA interpreter, emit assembly/SSA/-E, or build the native binary and return diagnostics, stdout, stderr, exit code, and binary size.",
    parameters: {
      type: "object",
      properties: {
        mode: {
          type: "string",
          enum: ["run", "asm", "ssa", "pp", "build"],
          description: "Optional mode override; defaults to the current playground mode.",
        },
      },
      required: [],
    },
  },
  {
    name: "debug_start",
    description: "Set breakpoints (by file+line, line_text substring, or function name) and start badc's live interactive SSA debugger. Supports conditional breakpoints via `condition` (e.g. 'i == 9' or 'n == 5 && a > 3') which automatically continues through loop iterations in milliseconds until the condition holds! Returns call stack frames, parameters, locals, globals, source_context, resolved breakpoints, and stdout/stderr.",
    parameters: {
      type: "object",
      properties: {
        breakpoints: {
          type: "array",
          description: "Breakpoints to set before starting. Each entry can be { file, line }, { file, line_text } (matches first line containing that snippet, e.g. 't := a + b;'), or { function } (e.g. { function: 'Fib' }).",
          items: {
            type: "object",
            properties: {
              file: { type: "string", description: "Optional filename (defaults to active file)." },
              line: { type: "integer", description: "1-based line number (check read_file.numbered_content)." },
              line_text: { type: "string", description: "Exact substring on the target source line (avoids line-counting mistakes, e.g. 't := a + b;')." },
              function: { type: "string", description: "Function/procedure name to break on entry (resolved automatically to its body line)." },
            },
          },
        },
        condition: {
          type: "string",
          description: "Optional pause condition evaluated at each breakpoint hit (e.g. 'i == 9', 'n >= 5 && a > 0', 'Fibonacci.k == 9'). Auto-continues until true or exit.",
        },
        max_hits: {
          type: "integer",
          description: "Maximum breakpoint hits to check when condition is set (default 500, max 2000).",
        },
        start_action: {
          type: "string",
          enum: ["continue", "pause"],
          description: "Whether to run until the first breakpoint ('continue', default when breakpoints are set) or pause at entry ('pause').",
        },
        replace_breakpoints: {
          type: "boolean",
          description: "Replace existing breakpoints when breakpoints are passed (default true).",
        },
      },
      required: [],
    },
  },
  {
    name: "debug_step",
    description: "Control the active SSA debugger: continue (supports `condition` e.g. 'i == 9' or `count`), step_over/step_into/step_out (supports `count`), set_breakpoints, frame_vars (inspect caller frame locals/params), expand (dereference pointer/struct/array handle), or stop.",
    parameters: {
      type: "object",
      properties: {
        op: {
          type: "string",
          enum: ["continue", "step_over", "step_into", "step_out", "set_breakpoints", "frame_vars", "expand", "stop"],
          description: "Debugger command to execute.",
        },
        condition: {
          type: "string",
          description: "For op='continue' or stepping: auto-repeat until this variable expression becomes true (e.g. 'i == 9').",
        },
        count: {
          type: "integer",
          description: "Optional repeat count (1..500, default 1) for continue/step_over/step_into/step_out.",
        },
        max_hits: {
          type: "integer",
          description: "Maximum hits when `condition` is set (default 500, max 2000).",
        },
        breakpoints: {
          type: "array",
          description: "For op='set_breakpoints': full list of breakpoints ({ file, line }, { file, line_text }, or { function }).",
          items: {
            type: "object",
            properties: {
              file: { type: "string" },
              line: { type: "integer" },
              line_text: { type: "string" },
              function: { type: "string" },
            },
          },
        },
        frame_index: {
          type: "integer",
          description: "For op='frame_vars': 0-based call stack frame index to inspect.",
        },
        expand: {
          type: "object",
          description: "For op='expand': the exact 'expand' handle object from a variable returned in variables.",
        },
      },
      required: ["op"],
    },
  },
  {
    name: "debug_get_state",
    description: "Read the current live SSA debugger state: paused/running/faulted/exited/idle status, current file:line, breakpoints, call stack frames, parameters, locals, globals, and stdout/stderr.",
    parameters: { type: "object", properties: {}, required: [] },
  },
];

export function isLocalEndpoint(url) {
  try {
    const u = new URL(url);
    return u.hostname === "localhost" || u.hostname === "127.0.0.1" || u.hostname === "::1" || u.hostname === "[::1]";
  } catch {
    return false;
  }
}

export function trimSlash(url) {
  return String(url || "").trim().replace(/\/+$/, "");
}

function formatFetchError(err, config) {
  if (err?.name === "AbortError") return "Request canceled.";
  const preset = AI_PROVIDERS[config.provider] || AI_PROVIDERS.custom;
  const msg = err?.message || String(err);
  if (err instanceof TypeError || /failed to fetch|networkerror|load failed/i.test(msg)) {
    const hint = preset.corsHint
      ? ` ${preset.corsHint}`
      : " Check that the endpoint is reachable and allows browser CORS.";
    return `Could not reach ${config.endpoint}.${hint}`;
  }
  return msg;
}

// --- OpenRouter OAuth PKCE (zero-backend client-side account login) ---

const PKCE_VERIFIER_KEY = "badc_playground_openrouter_pkce_v1";

function base64Url(bytes) {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export async function startOpenRouterPkce() {
  if (!globalThis.crypto?.subtle) {
    throw new Error("WebCrypto is required for OAuth PKCE (open over https:// or http://127.0.0.1).");
  }
  const verifierBytes = new Uint8Array(32);
  crypto.getRandomValues(verifierBytes);
  const verifier = base64Url(verifierBytes);
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier)));
  const challenge = base64Url(digest);
  sessionStorage.setItem(PKCE_VERIFIER_KEY, verifier);

  const callbackUrl = `${location.origin}${location.pathname}`;
  const authUrl =
    `https://openrouter.ai/auth?callback_url=${encodeURIComponent(callbackUrl)}` +
    `&code_challenge=${encodeURIComponent(challenge)}&code_challenge_method=S256`;
  location.assign(authUrl);
}

export async function completeOpenRouterPkceFromUrl() {
  const params = new URLSearchParams(location.search);
  const code = params.get("code");
  if (!code) return null;
  const verifier = sessionStorage.getItem(PKCE_VERIFIER_KEY);
  sessionStorage.removeItem(PKCE_VERIFIER_KEY);

  // Remove `?code=...` from the address bar immediately.
  params.delete("code");
  const qs = params.toString();
  history.replaceState(null, "", `${location.pathname}${qs ? `?${qs}` : ""}${location.hash}`);

  if (!verifier) return null;
  const res = await fetch("https://openrouter.ai/api/v1/auth/keys", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ code, code_verifier: verifier, code_challenge_method: "S256" }),
  });
  if (!res.ok) {
    throw new Error(`OpenRouter OAuth exchange failed (HTTP ${res.status})`);
  }
  const data = await res.json();
  return data.key || null;
}

// --- Model discovery & connection test ---

export async function fetchModels(config, signal) {
  const preset = AI_PROVIDERS[config.provider] || AI_PROVIDERS.custom;
  const base = trimSlash(config.endpoint || preset.endpoint);

  if (preset.protocol === "anthropic") {
    return [
      "claude-sonnet-4-20250514",
      "claude-opus-4-20250514",
      "claude-3-5-haiku-20241022",
    ];
  }

  if (preset.protocol === "gemini") {
    if (!config.apiKey) {
      return ["gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash"];
    }
    const res = await fetch(`${base}/models`, {
      headers: { "x-goog-api-key": config.apiKey },
      signal,
    });
    if (!res.ok) throw new Error(`HTTP ${res.status} listing Gemini models`);
    const data = await res.json();
    const list = (data.models || [])
      .filter((m) => (m.supportedGenerationMethods || []).includes("generateContent"))
      .map((m) => String(m.name || "").replace(/^models\//, ""))
      .filter(Boolean);
    return list.length ? list : ["gemini-2.5-flash", "gemini-2.5-pro"];
  }

  // OpenAI-compatible `/models` (works for Ollama, LM Studio, llama.cpp, OpenAI, OpenRouter, Custom)
  const headers = {};
  if (config.apiKey) headers.authorization = `Bearer ${config.apiKey}`;
  const tryOllamaTags = async () => {
    if (config.provider !== "ollama") return null;
    const root = base.replace(/\/v1$/, "");
    const tagRes = await fetch(`${root}/api/tags`, { signal });
    if (!tagRes.ok) return null;
    const data = await tagRes.json();
    return (data.models || []).map((m) => m.name).filter(Boolean).sort();
  };
  try {
    const res = await fetch(`${base}/models`, { headers, signal });
    if (res.ok) {
      const data = await res.json();
      const ids = (data.data || data.models || [])
        .map((m) => m.id || m.name)
        .filter(Boolean)
        .sort();
      if (ids.length) return ids;
      const tags = await tryOllamaTags().catch(() => null);
      return tags || [];
    }
    const tags = await tryOllamaTags().catch(() => null);
    if (tags) return tags;
    const errText = await res.text().catch(() => "");
    throw new Error(`HTTP ${res.status}: ${errText.slice(0, 180) || res.statusText}`);
  } catch (err) {
    if (err?.name === "AbortError") throw err;
    try {
      const tags = await tryOllamaTags();
      if (tags) return tags;
    } catch (tagErr) {
      if (tagErr?.name === "AbortError") throw tagErr;
    }
    throw new Error(formatFetchError(err, config));
  }
}

export async function testConnection(config, signal) {
  const preset = AI_PROVIDERS[config.provider] || AI_PROVIDERS.custom;
  if (preset.needsKey && !config.apiKey) {
    return { ok: false, message: "Enter an API key first." };
  }
  try {
    if (preset.protocol === "anthropic") {
      const res = await fetch(trimSlash(config.endpoint || preset.endpoint), {
        method: "POST",
        signal,
        headers: {
          "content-type": "application/json",
          "x-api-key": config.apiKey,
          "anthropic-version": "2023-06-01",
          "anthropic-dangerous-direct-browser-access": "true",
        },
        body: JSON.stringify({
          model: config.model || preset.defaultModel,
          max_tokens: 1,
          messages: [{ role: "user", content: "hi" }],
        }),
      });
      if (!res.ok) {
        const txt = await res.text().catch(() => "");
        return { ok: false, message: `Anthropic HTTP ${res.status}: ${txt.slice(0, 140)}` };
      }
      return { ok: true, message: "Connected to Anthropic API." };
    }
    const models = await fetchModels(config, signal);
    return {
      ok: true,
      models,
      message: models.length
        ? `Connected (${models.length} model${models.length === 1 ? "" : "s"} available).`
        : "Connected.",
    };
  } catch (err) {
    return { ok: false, message: formatFetchError(err, config) };
  }
}

// --- Protocol adapters (OpenAI-compatible, Anthropic, Gemini) ---

function openaiTools() {
  return AI_TOOLS.map((t) => ({
    type: "function",
    function: { name: t.name, description: t.description, parameters: t.parameters },
  }));
}

const TOOL_MAP = new Map(AI_TOOLS.map((t) => [t.name, t]));
let syntheticToolCallSeq = 0;

function nextSyntheticCallId(prefix) {
  syntheticToolCallSeq += 1;
  return `${prefix}_${syntheticToolCallSeq}`;
}

function buildSimpleMetrics({ exact, promptTokens, completionTokens, cachedTokens, durationMs }) {
  return {
    exact: Boolean(exact),
    promptTokens,
    completionTokens,
    cachedTokens,
    durationMs,
    predictedMs: durationMs,
    promptMs: 0,
    ttftMs: durationMs,
    tokPerSec: completionTokens > 0 && durationMs > 0 ? completionTokens / (durationMs / 1000) : 0,
    promptTokPerSec: 0,
  };
}

// Some local models (e.g. qwen2.5-coder:7b in Ollama) occasionally emit tool
// calls as `<tool_call>{...}</tool_call>` or a fenced JSON block inside text
// content instead of populating `delta.tool_calls`. Extract valid calls only
// when tools are enabled and the structured array came back empty.
function extractFallbackToolCalls(text) {
  if (!text || typeof text !== "string") return { cleanedText: text || "", toolCalls: [] };
  const calls = [];
  let cleaned = text;

  const tryPush = (obj) => {
    if (!obj || typeof obj !== "object") return false;
    const name = typeof obj.name === "string" ? obj.name.trim() : "";
    if (!TOOL_MAP.has(name)) return false;
    const rawArgs = obj.arguments ?? obj.args ?? obj.parameters ?? {};
    const args = typeof rawArgs === "string" ? safeJsonParse(rawArgs) : rawArgs && typeof rawArgs === "object" ? rawArgs : {};
    calls.push({ id: nextSyntheticCallId("fallback"), name, args });
    return true;
  };

  // Handle Qwen3-Coder XML tool syntax: `<function=NAME><parameter=K>V</parameter></function>`
  cleaned = cleaned.replace(
    /(?:<tool_call>\s*)?<function=([A-Za-z0-9_]+)>\s*([\s\S]*?)<\/function>(?:\s*<\/tool_call>)?/gi,
    (whole, fnName, body) => {
      const name = String(fnName || "").trim();
      const toolDef = TOOL_MAP.get(name);
      if (!toolDef) return whole;
      const propSchemas = toolDef.parameters?.properties || {};
      const args = {};
      const paramRe = /<parameter=([A-Za-z0-9_]+)>([\s\S]*?)<\/parameter>/gi;
      let pm;
      while ((pm = paramRe.exec(body)) !== null) {
        const key = pm[1].trim();
        const schemaType = propSchemas[key]?.type;
        // Preserve leading indentation inside string parameters (old_text/new_text/content);
        // strip at most one outer wrapper newline emitted around XML parameter bodies.
        if (schemaType === "string") {
          args[key] = pm[2].replace(/^\r?\n/, "").replace(/\r?\n$/, "");
          continue;
        }
        const rawVal = pm[2].trim();
        if (
          rawVal === "true" ||
          rawVal === "false" ||
          rawVal === "null" ||
          /^-?\d+(?:\.\d+)?$/.test(rawVal) ||
          (rawVal.startsWith("{") && rawVal.endsWith("}")) ||
          (rawVal.startsWith("[") && rawVal.endsWith("]"))
        ) {
          try {
            args[key] = JSON.parse(rawVal);
            continue;
          } catch {
            // Keep as string if not strict JSON.
          }
        }
        args[key] = rawVal;
      }
      calls.push({ id: nextSyntheticCallId("fallback"), name, args });
      return "";
    }
  );

  cleaned = cleaned.replace(/<tool_call>\s*([\s\S]*?)\s*<\/tool_call>/gi, (whole, inner) => {
    try {
      const parsed = JSON.parse(inner.trim());
      return tryPush(parsed) ? "" : whole;
    } catch {
      return whole;
    }
  });

  if (!calls.length) {
    cleaned = cleaned.replace(/```(?:json)?\s*\n?(\{[\s\S]*?\})\s*```/gi, (whole, inner) => {
      try {
        const parsed = JSON.parse(inner.trim());
        return tryPush(parsed) ? "" : whole;
      } catch {
        return whole;
      }
    });
  }

  // Also handle bare JSON object(s) when a local model emits raw `{"name": "...", "arguments": {...}}`.
  if (!calls.length) {
    const trimmed = cleaned.trim();
    if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
      try {
        const parsed = JSON.parse(trimmed);
        const list = Array.isArray(parsed) ? parsed : [parsed];
        if (list.length && list.every((item) => tryPush(item))) {
          cleaned = "";
        }
      } catch {
        // Try line/object-separated JSON blocks (e.g. two tool calls back-to-back).
        const extractedRanges = [];
        let depth = 0;
        let inStr = false;
        let esc = false;
        let start = -1;
        for (let i = 0; i < trimmed.length; i++) {
          const ch = trimmed[i];
          if (inStr) {
            if (esc) esc = false;
            else if (ch === "\\") esc = true;
            else if (ch === '"') inStr = false;
            continue;
          }
          if (ch === '"') {
            inStr = true;
          } else if (ch === "{") {
            if (depth === 0) start = i;
            depth++;
          } else if (ch === "}") {
            depth--;
            if (depth === 0 && start >= 0) {
              const slice = trimmed.slice(start, i + 1);
              try {
                if (tryPush(JSON.parse(slice))) extractedRanges.push([start, i + 1]);
              } catch {
                // Ignore non-JSON brace blocks.
              }
              start = -1;
            }
          }
        }
        if (extractedRanges.length) {
          let rebuilt = "";
          let cur = 0;
          for (const [s, e] of extractedRanges) {
            rebuilt += trimmed.slice(cur, s);
            cur = e;
          }
          rebuilt += trimmed.slice(cur);
          cleaned = rebuilt;
        }
      }
    }
  }

  return {
    cleanedText: calls.length ? cleaned.replace(/<\/?tool_call>/gi, "").trim() : text,
    toolCalls: calls,
  };
}

async function callOpenAI({ config, systemPrompt, messages, tools, onDelta, onReasoning, onToolProgress, signal }) {
  const preset = AI_PROVIDERS[config.provider] || AI_PROVIDERS.custom;
  const base = trimSlash(config.endpoint || preset.endpoint);
  const url = base.endsWith("/chat/completions") ? base : `${base}/chat/completions`;

  const apiMessages = [{ role: "system", content: systemPrompt }];
  for (const m of messages) {
    if (m.role === "user") {
      apiMessages.push({ role: "user", content: m.content });
    } else if (m.role === "assistant") {
      const entry = { role: "assistant", content: m.content || null };
      if (m.toolCalls?.length) {
        entry.tool_calls = m.toolCalls.map((tc) => ({
          id: tc.id,
          type: "function",
          function: { name: tc.name, arguments: JSON.stringify(tc.args || {}) },
        }));
      }
      apiMessages.push(entry);
    } else if (m.role === "tool") {
      apiMessages.push({
        role: "tool",
        tool_call_id: m.toolCallId,
        content: typeof m.content === "string" ? m.content : JSON.stringify(m.content),
      });
    }
  }

  const headers = { "content-type": "application/json" };
  if (config.apiKey) headers.authorization = `Bearer ${config.apiKey}`;
  if (config.provider === "openrouter") {
    headers["HTTP-Referer"] = location.origin;
    headers["X-Title"] = "badc playground";
  }

  const body = {
    model: config.model || preset.defaultModel,
    messages: apiMessages,
    stream: true,
    stream_options: { include_usage: true },
  };
  if (tools) body.tools = openaiTools();

  const tReq = performance.now();
  let res;
  try {
    res = await fetch(url, { method: "POST", headers, body: JSON.stringify(body), signal });
    if (res.status === 400) {
      const errPreview = await res.clone().text().catch(() => "");
      if (/stream_options/i.test(errPreview)) {
        delete body.stream_options;
        res = await fetch(url, { method: "POST", headers, body: JSON.stringify(body), signal });
      }
    }
  } catch (err) {
    if (err?.name === "AbortError") throw err;
    throw new Error(formatFetchError(err, config));
  }
  if (!res.ok) {
    const errText = await res.text().catch(() => "");
    throw new Error(`HTTP ${res.status}: ${errText.slice(0, 260) || res.statusText}`);
  }

  const ct = (res.headers.get("content-type") || "").toLowerCase();
  if (!ct.includes("text/event-stream") || !res.body) {
    const data = await res.json();
    const durationMs = performance.now() - tReq;
    const msg = data.choices?.[0]?.message || {};
    const reasoning = msg.reasoning || msg.reasoning_content || "";
    if (reasoning && onReasoning) onReasoning(reasoning);
    let text = msg.content || "";
    let toolCalls = (msg.tool_calls || []).map((tc) => ({
      id: tc.id || nextSyntheticCallId("call"),
      name: tc.function?.name || "",
      args: typeof tc.function?.arguments === "string" ? safeJsonParse(tc.function.arguments) : tc.function?.arguments || {},
    }));
    if (tools && !toolCalls.length && text) {
      const fb = extractFallbackToolCalls(text);
      if (fb.toolCalls.length) {
        toolCalls = fb.toolCalls;
        text = fb.cleanedText;
      }
    }
    if (text && onDelta) onDelta(text);
    const metrics = extractOpenAiMetrics(data.usage, data.timings, {
      durationMs,
      ttftMs: durationMs,
      estCompletionTokens: Math.max(1, Math.round((text.length + reasoning.length) / 4)),
    });
    return { content: text, toolCalls, metrics };
  }

  // Parse SSE stream incrementally (text deltas, reasoning deltas, streamed tool_calls, usage & timings)
  const reader = res.body.getReader();
  const dec = new TextDecoder("utf-8");
  let buf = "";
  let content = "";
  const tcByIdx = new Map();
  let ttftMs = null;
  let firstTokenAt = null;
  let streamedTokens = 0;
  let lastUsage = null;
  let lastTimings = null;

  const processSseLine = (rawLine) => {
    const line = rawLine.trim();
    if (!line.startsWith("data:")) return;
    const payload = line.slice(5).trim();
    if (!payload || payload === "[DONE]") return;
    let chunk;
    try {
      chunk = JSON.parse(payload);
    } catch {
      return;
    }
    if (chunk.usage) lastUsage = chunk.usage;
    if (chunk.timings) lastTimings = chunk.timings;
    const delta = chunk.choices?.[0]?.delta;
    if (!delta) return;
    const now = performance.now();
    const rChunk = delta.reasoning || delta.reasoning_content;
    if (rChunk) {
      if (ttftMs === null) {
        ttftMs = now - tReq;
        firstTokenAt = now;
      }
      streamedTokens++;
      if (onReasoning) onReasoning(rChunk, streamedTokens, firstTokenAt ? now - firstTokenAt : 0);
    }
    if (delta.content) {
      if (ttftMs === null) {
        ttftMs = now - tReq;
        firstTokenAt = now;
      }
      streamedTokens++;
      content += delta.content;
      if (onDelta) onDelta(delta.content, streamedTokens, firstTokenAt ? now - firstTokenAt : 0);
    }
    if (Array.isArray(delta.tool_calls)) {
      for (const part of delta.tool_calls) {
        if (ttftMs === null) {
          ttftMs = now - tReq;
          firstTokenAt = now;
        }
        streamedTokens++;
        const idx = part.index ?? 0;
        let slot = tcByIdx.get(idx);
        if (!slot) {
          slot = { id: part.id || nextSyntheticCallId("call"), name: "", rawArgs: "" };
          tcByIdx.set(idx, slot);
        }
        if (part.id) slot.id = part.id;
        if (part.function?.name) slot.name += part.function.name;
        if (part.function?.arguments) slot.rawArgs += part.function.arguments;
        if (onToolProgress && slot.name) {
          onToolProgress({
            name: slot.name,
            chars: slot.rawArgs.length,
            count: tcByIdx.size,
            tokens: streamedTokens,
            genMs: firstTokenAt ? now - firstTokenAt : 0,
          });
        }
      }
    }
  };

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buf += dec.decode(value, { stream: true });
    let nl;
    while ((nl = buf.indexOf("\n")) !== -1) {
      processSseLine(buf.slice(0, nl));
      buf = buf.slice(nl + 1);
    }
  }
  buf += dec.decode();
  if (buf.trim()) processSseLine(buf);

  const durationMs = performance.now() - tReq;
  const genMs = firstTokenAt !== null ? Math.max(1, performance.now() - firstTokenAt) : durationMs;

  let toolCalls = [...tcByIdx.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([, slot]) => ({ id: slot.id, name: slot.name, args: safeJsonParse(slot.rawArgs) }));
  if (tools && !toolCalls.length && content) {
    const fb = extractFallbackToolCalls(content);
    if (fb.toolCalls.length) {
      toolCalls = fb.toolCalls;
      content = fb.cleanedText;
    }
  }
  const metrics = extractOpenAiMetrics(lastUsage, lastTimings, {
    durationMs,
    genMs,
    ttftMs: ttftMs ?? durationMs,
    estCompletionTokens: streamedTokens,
  });
  return { content, toolCalls, metrics };
}

function extractOpenAiMetrics(usage, timings, { durationMs, genMs, ttftMs, estCompletionTokens }) {
  const promptTokens = Number(usage?.prompt_tokens ?? timings?.prompt_n ?? 0) || 0;
  const completionTokens = Number(usage?.completion_tokens ?? timings?.predicted_n ?? estCompletionTokens ?? 0) || 0;
  const cachedTokens = Number(usage?.prompt_tokens_details?.cached_tokens ?? 0) || 0;
  const predictedMs = Number(timings?.predicted_ms ?? 0) || (genMs || durationMs);
  const promptMs = Number(timings?.prompt_ms ?? 0) || 0;
  const exact = Boolean(
    (Number(usage?.completion_tokens) || 0) > 0 ||
    (Number(timings?.predicted_n) || 0) > 0 ||
    (Number(timings?.predicted_per_second) || 0) > 0
  );
  const tokPerSec =
    Number(timings?.predicted_per_second) ||
    (completionTokens > 0 && predictedMs > 0 ? completionTokens / (predictedMs / 1000) : 0);
  const promptTokPerSec =
    Number(timings?.prompt_per_second) ||
    (promptTokens > 0 && promptMs > 0 ? promptTokens / (promptMs / 1000) : 0);
  return {
    exact,
    promptTokens,
    completionTokens,
    cachedTokens,
    durationMs,
    predictedMs,
    promptMs,
    ttftMs,
    tokPerSec,
    promptTokPerSec,
  };
}

async function callAnthropic({ config, systemPrompt, messages, tools, onDelta, signal }) {
  const preset = AI_PROVIDERS.anthropic;
  const url = trimSlash(config.endpoint || preset.endpoint);
  const apiMessages = [];
  for (const m of messages) {
    if (m.role === "user") {
      apiMessages.push({ role: "user", content: m.content });
    } else if (m.role === "assistant") {
      const blocks = [];
      if (m.content) blocks.push({ type: "text", text: m.content });
      for (const tc of m.toolCalls || []) {
        blocks.push({ type: "tool_use", id: tc.id, name: tc.name, input: tc.args || {} });
      }
      apiMessages.push({ role: "assistant", content: blocks });
    } else if (m.role === "tool") {
      const block = {
        type: "tool_result",
        tool_use_id: m.toolCallId,
        content: typeof m.content === "string" ? m.content : JSON.stringify(m.content),
      };
      const prev = apiMessages[apiMessages.length - 1];
      if (prev && prev.role === "user" && Array.isArray(prev.content)) {
        prev.content.push(block);
      } else {
        apiMessages.push({ role: "user", content: [block] });
      }
    }
  }

  const body = {
    model: config.model || preset.defaultModel,
    max_tokens: 4096,
    system: systemPrompt,
    messages: apiMessages,
  };
  if (tools) {
    body.tools = AI_TOOLS.map((t) => ({
      name: t.name,
      description: t.description,
      input_schema: t.parameters,
    }));
  }

  const tReq = performance.now();
  let res;
  try {
    res = await fetch(url, {
      method: "POST",
      signal,
      headers: {
        "content-type": "application/json",
        "x-api-key": config.apiKey || "",
        "anthropic-version": "2023-06-01",
        "anthropic-dangerous-direct-browser-access": "true",
      },
      body: JSON.stringify(body),
    });
  } catch (err) {
    if (err?.name === "AbortError") throw err;
    throw new Error(formatFetchError(err, config));
  }
  if (!res.ok) {
    const errText = await res.text().catch(() => "");
    throw new Error(`Anthropic HTTP ${res.status}: ${errText.slice(0, 260)}`);
  }
  const data = await res.json();
  const durationMs = performance.now() - tReq;
  let content = "";
  const toolCalls = [];
  for (const b of data.content || []) {
    if (b.type === "text" && b.text) {
      content += b.text;
    } else if (b.type === "tool_use") {
      toolCalls.push({ id: b.id, name: b.name, args: b.input || {} });
    }
  }
  if (content && onDelta) onDelta(content);
  const metrics = buildSimpleMetrics({
    exact: (Number(data.usage?.output_tokens) || 0) > 0,
    promptTokens: Number(data.usage?.input_tokens ?? 0) || 0,
    completionTokens: Number(data.usage?.output_tokens ?? 0) || 0,
    cachedTokens: Number(data.usage?.cache_read_input_tokens ?? 0) || 0,
    durationMs,
  });
  return { content, toolCalls, metrics };
}

async function callGemini({ config, systemPrompt, messages, tools, onDelta, signal }) {
  const preset = AI_PROVIDERS.gemini;
  const base = trimSlash(config.endpoint || preset.endpoint);
  const model = encodeURIComponent(config.model || preset.defaultModel);
  const url = `${base}/models/${model}:generateContent`;

  const contents = [];
  for (const m of messages) {
    if (m.role === "user") {
      contents.push({ role: "user", parts: [{ text: m.content }] });
    } else if (m.role === "assistant") {
      const parts = [];
      if (m.content) parts.push({ text: m.content });
      for (const tc of m.toolCalls || []) {
        parts.push({ functionCall: { name: tc.name, args: tc.args || {} } });
      }
      contents.push({ role: "model", parts });
    } else if (m.role === "tool") {
      const part = {
        functionResponse: {
          name: m.toolName || "tool",
          response:
            typeof m.content === "object" && m.content !== null && !Array.isArray(m.content)
              ? m.content
              : { result: m.content },
        },
      };
      const prev = contents[contents.length - 1];
      if (prev && prev.role === "user" && prev.parts?.[0]?.functionResponse) {
        prev.parts.push(part);
      } else {
        contents.push({ role: "user", parts: [part] });
      }
    }
  }

  const body = {
    systemInstruction: { parts: [{ text: systemPrompt }] },
    contents,
  };
  if (tools) {
    body.tools = [{ functionDeclarations: AI_TOOLS }];
  }

  const tReq = performance.now();
  let res;
  try {
    res = await fetch(url, {
      method: "POST",
      signal,
      headers: {
        "content-type": "application/json",
        "x-goog-api-key": config.apiKey || "",
      },
      body: JSON.stringify(body),
    });
  } catch (err) {
    if (err?.name === "AbortError") throw err;
    throw new Error(formatFetchError(err, config));
  }
  if (!res.ok) {
    const errText = await res.text().catch(() => "");
    throw new Error(`Gemini HTTP ${res.status}: ${errText.slice(0, 260)}`);
  }
  const data = await res.json();
  const durationMs = performance.now() - tReq;
  const parts = data.candidates?.[0]?.content?.parts || [];
  let content = "";
  const toolCalls = [];
  for (const p of parts) {
    if (p.text) content += p.text;
    if (p.functionCall) {
      toolCalls.push({
        id: nextSyntheticCallId("gem"),
        name: p.functionCall.name,
        args: p.functionCall.args || {},
      });
    }
  }
  if (content && onDelta) onDelta(content);
  const um = data.usageMetadata;
  const metrics = buildSimpleMetrics({
    exact: (Number(um?.candidatesTokenCount) || 0) > 0,
    promptTokens: Number(um?.promptTokenCount ?? 0) || 0,
    completionTokens: Number(um?.candidatesTokenCount ?? 0) || 0,
    cachedTokens: Number(um?.cachedContentTokenCount ?? 0) || 0,
    durationMs,
  });
  return { content, toolCalls, metrics };
}

function safeJsonParse(raw) {
  if (!raw || typeof raw !== "string") return {};
  try {
    return JSON.parse(raw);
  } catch {
    return {};
  }
}

export function buildSystemPrompt(projectContext, toolsEnabled) {
  const base = [
    "You are an AI coding assistant embedded in the badc compiler playground (running badc in WebAssembly).",
    "badc compiles C17/C23 (with MSVC SEH __try/__except/__finally/__leave on PE targets, #pragma subsystem(driver), #pragma entrypoint(...), #pragma dylib(...), #pragma binding(...)), Modula-2, Hare, C3, Zig, and x86-64/AArch64 assembly.",
    "Targets: linux-x64, linux-aarch64, macos-aarch64, windows-x64, windows-arm64. Project total source limit across all tabs is 256 KiB; default execution timeout is 20 s (1..120 s in Settings).",
    "Be concise, accurate, and directly solve the user's coding request.",
  ];
  if (toolsEnabled) {
    base.push(
      "You have live playground tools (`search_examples`, `load_example`, `list_files`, `read_file`, `edit_file`, `write_file`, `rename_file`, `delete_file`, `set_config`, `compile_or_run`) AND full interactive SSA debugger tools (`debug_start`, `debug_step`, `debug_get_state`). " +
      "When the user asks to find, open, or load an example (e.g. Fibonacci, Sudoku, N-Queens, Windows Drivers/Minifilter/IOCTL/WFP, UEFI, macOS Cocoa, Modula-2, Zig), use `search_examples` and/or `load_example`! " +
      "When the user asks to set breakpoints, debug, step through code, or inspect stack frames, locals, parameters, globals, or pointers, ALWAYS use `debug_start` / `debug_step` / `debug_get_state` — badc has a real interactive SSA debugger supporting C, Modula-2, Hare, C3, and Zig! " +
      "For breakpoints on a specific statement (such as inside a loop), use `read_file`'s `numbered_content` OR pass `{ file, line_text: '...' }` to avoid line-number mistakes. " +
      "To run until a variable reaches a target value (e.g. 'until i == 9'), ALWAYS pass `condition: 'i == 9'` directly to `debug_start` or `debug_step(op='continue', condition='i == 9')` — never step manually through dozens of loop iterations! " +
      "Note: the editor is read-only while a debug session is paused; call `debug_step(op='stop')` before modifying files. " +
      "CRITICAL: NEVER rewrite a large existing file (>60 lines) with `write_file`—rewriting 15 KiB takes minutes on local models. " +
      "ALWAYS use `edit_file` (exact `old_text` -> `new_text`) for changes to existing files, and reserve `write_file` for brand-new or short files. " +
      "Verify edits by calling `compile_or_run` until diagnostics are clean."
    );
  }
  if (projectContext) {
    base.push("\nCurrent playground state:\n" + projectContext);
  }
  return base.join("\n");
}

export async function runAgentTurn({
  config,
  history,
  toolsEnabled,
  projectContext,
  executeTool,
  onTextDelta,
  onReasoningDelta,
  onToolProgress,
  onToolStart,
  onStepComplete,
  onToolEvent,
  signal,
  maxSteps = 16,
}) {
  const preset = AI_PROVIDERS[config.provider] || AI_PROVIDERS.custom;
  const caller =
    preset.protocol === "anthropic"
      ? callAnthropic
      : preset.protocol === "gemini"
        ? callGemini
        : callOpenAI;

  const systemPrompt = buildSystemPrompt(projectContext, toolsEnabled);
  const working = history.map((m) => ({ ...m }));
  const textParts = [];
  const toolLog = [];
  let hitMaxSteps = false;
  const tTurnStart = performance.now();
  const agg = {
    model: config.model || preset.defaultModel || "",
    steps: 0,
    exact: true,
    sawMetrics: false,
    promptTokens: 0,
    lastPromptTokens: 0,
    lastCachedTokens: 0,
    completionTokens: 0,
    cachedTokens: 0,
    predictedMs: 0,
    promptMs: 0,
    ttftMs: null,
    toolMs: 0,
  };

  for (let step = 0; step < maxSteps; step++) {
    let stepText = "";
    const reply = await caller({
      config,
      systemPrompt,
      messages: working,
      tools: toolsEnabled,
      onDelta: (chunk, tokCount, genMs) => {
        stepText += chunk;
        if (onTextDelta) onTextDelta(chunk, step, tokCount, genMs);
      },
      onReasoning: (chunk, tokCount, genMs) => {
        if (onReasoningDelta) onReasoningDelta(chunk, step, tokCount, genMs);
      },
      onToolProgress: (info) => {
        if (onToolProgress) onToolProgress(info, step);
      },
      signal,
    });

    agg.steps++;
    if (reply.metrics) {
      const m = reply.metrics;
      agg.sawMetrics = true;
      if (!m.exact) agg.exact = false;
      agg.promptTokens += m.promptTokens || 0;
      if (m.promptTokens) {
        agg.lastPromptTokens = m.promptTokens;
        agg.lastCachedTokens = m.cachedTokens || 0;
      }
      agg.completionTokens += m.completionTokens || 0;
      agg.cachedTokens += m.cachedTokens || 0;
      agg.predictedMs += m.predictedMs || 0;
      agg.promptMs += m.promptMs || 0;
      if (agg.ttftMs === null && typeof m.ttftMs === "number") agg.ttftMs = m.ttftMs;
    } else {
      agg.exact = false;
    }

    const assistantMsg = {
      role: "assistant",
      content: reply.content !== undefined ? reply.content : stepText || "",
      toolCalls: reply.toolCalls || [],
    };
    working.push(assistantMsg);
    if (assistantMsg.content) textParts.push(assistantMsg.content);
    if (onStepComplete) onStepComplete(textParts.join("\n\n"));

    if (!toolsEnabled || !assistantMsg.toolCalls.length) {
      break;
    }

    if (step === maxSteps - 1) {
      hitMaxSteps = true;
      break;
    }

    for (const tc of assistantMsg.toolCalls) {
      if (signal?.aborted) throw new DOMException("Aborted", "AbortError");
      if (onToolStart) onToolStart(tc.name, tc.args || {});
      const tTool = performance.now();
      let result;
      try {
        result = await executeTool(tc.name, tc.args || {});
      } catch (err) {
        result = { ok: false, error: err?.message || String(err) };
      }
      agg.toolMs += performance.now() - tTool;
      const ev = { name: tc.name, args: tc.args || {}, result };
      toolLog.push(ev);
      if (onToolEvent) onToolEvent(ev);
      working.push({
        role: "tool",
        toolCallId: tc.id,
        toolName: tc.name,
        content: result,
      });
    }
  }

  if (hitMaxSteps) {
    const note = `(Stopped after ${maxSteps} tool steps.)`;
    textParts.push(note);
    if (onTextDelta) onTextDelta(`\n\n${note}`, maxSteps);
  }

  agg.exact = agg.sawMetrics && agg.exact;

  const totalMs = performance.now() - tTurnStart;
  const tokPerSec =
    agg.completionTokens > 0 && agg.predictedMs > 0
      ? agg.completionTokens / (agg.predictedMs / 1000)
      : 0;
  const promptTokPerSec =
    agg.promptTokens > 0 && agg.promptMs > 0 ? agg.promptTokens / (agg.promptMs / 1000) : 0;

  return {
    content: textParts.join("\n\n").trim(),
    toolLog,
    metrics: {
      ...agg,
      totalMs,
      tokPerSec,
      promptTokPerSec,
    },
  };
}
