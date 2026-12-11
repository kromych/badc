// Core badc playground MCP engine (zero external dependencies).
// Implements multi-project workspace & tab management, surgical CLI editing & full
// badc CLI reference, Mach-O CMS / PE32+ Authenticode code signing, timeout-protected
// WASM worker execution, interactive SSA debugging, share links, and live browser sync.
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { Worker } from "node:worker_threads";
import {
  BENCHMARK_TASKS,
  EMBEDDED_HEADERS,
  annotateListingWithLineMap,
  headersForTarget,
} from "./badc_catalog.mjs";
import {
  BADC_CLI_SECTIONS,
  applyCliEdit,
  extractCliConfigOverrides,
  queryCliReference,
} from "./badc_cli_ref.mjs";
import { inspectBinary } from "./binary_inspect.mjs";
import { LANGUAGES } from "./site/highlight.js";
import {
  applySurgicalEdits,
  evaluateDebugCondition,
  formatNumberedLines,
  formatSourceContext,
  resolveBreakpointSpecs,
} from "./site/text_edit.js";
import {
  MAX_PROJECT_FILES,
  MAX_PROJECTS,
  defaultContentForNewFile,
  defaultFilenameForLang,
  getStarterSourceForLang,
  isCompilableFilename,
  langForFilename,
  makeDefaultProject,
  normalizeProjectMode,
  projectTotalBytes,
  sanitizeFilename,
  uniqueProjectName as uniqueProjectNameInList,
  utf8ByteLength,
  validateProjectRecord,
} from "./site/projects.js";
import {
  MAX_SOURCE_BYTES,
  VALID_MODES,
  decodeShareHash,
  encodeShareHash,
} from "./site/share.js";
import {
  SIGNABLE_BINARY_KINDS,
  generateSelfSignedIdentity,
  importPemIdentity,
  signBinary,
  signingKindFor,
} from "./site/sign.js";
import {
  BINARY_KINDS,
  EXAMPLES,
  TARGET_META,
  exampleLanguages,
  exampleVariant,
  isKindCompatible,
  resolveExampleMatch,
  searchExamples,
} from "./site/starters.js";
import {
  buildProjectZip,
  importProjectFile,
  serializeBackupJson,
  serializeProjectJson,
} from "./site/transfer.js";

export const SUPPORTED_PROTOCOL_VERSIONS = ["2025-03-26", "2024-11-05"];
export const SERVER_INFO = {
  name: "badc-playground",
  version: "0.3.0",
};

const WORKER_URL = new URL("./mcp_wasm_worker.mjs", import.meta.url);
const DEFAULT_WASM_URL = new URL("./site/badc_playground.wasm", import.meta.url);
const TARGET_LIST = Object.keys(TARGET_META);
const BINARY_KIND_LIST = Object.keys(BINARY_KINDS);
const EXEC_MODES = ["run", "asm", "ssa", "pp", "build"];
const CLI_TOPICS = ["all", ...Object.keys(BADC_CLI_SECTIONS)];
const UI_THEMES = [
  "system", "dark", "light", "dracula", "github-dark", "github-light",
  "gruvbox-dark", "gruvbox-light", "monokai", "nord", "one-dark",
  "solarized-dark", "solarized-light", "tokyo-night",
  "high-contrast-dark", "high-contrast-light",
];
const UI_SCALES = ["0.9", "1", "1.15", "1.3", "1.5"];
const EDITOR_FONT_SIZES = ["11", "12", "13", "14", "15", "16", "18", "20", "22", "24"];
const DEFAULT_PROBE_MACROS = [
  "__STDC__", "__STDC_VERSION__", "__BADC__", "__GNUC__", "_MSC_VER",
  "__x86_64__", "__aarch64__", "__linux__", "__APPLE__", "_WIN32", "_WIN64",
  "__LP64__", "__LLP64__", "__ELF__", "__MACH__",
  "__OPTIMIZE__", "__SSE2__", "__AVX__", "__AVX2__", "__AVX512F__",
  "__ARM_NEON", "__ARM_FEATURE_CRC32", "__ARM_FEATURE_CRYPTO",
  "__SIZEOF_LONG__", "__SIZEOF_POINTER__", "__SIZEOF_WCHAR_T__", "__BYTE_ORDER__",
];
const DEFAULT_TIMEOUT_SEC = 20;
const DEFAULT_TIMEOUT_MS = DEFAULT_TIMEOUT_SEC * 1000;
const MAX_TIMEOUT_SEC = 120;
const MAX_TIMEOUT_MS = MAX_TIMEOUT_SEC * 1000;

class WasmHost {
  constructor(wasmPath = DEFAULT_WASM_URL) {
    this.wasmPath = wasmPath instanceof URL ? fileURLToPath(wasmPath) : String(wasmPath);
    this.worker = null;
    this.nextId = 1;
    this.pending = new Map();
    this.versionInfo = null;
  }

  _spawn() {
    const w = new Worker(WORKER_URL, { workerData: { wasmPath: this.wasmPath } });
    w.on("message", (msg) => {
      const entry = this.pending.get(msg.id);
      if (!entry) return;
      this.pending.delete(msg.id);
      clearTimeout(entry.timer);
      if (msg.ok) entry.resolve(msg.result);
      else entry.reject(new Error(msg.error || "WASM worker error"));
    });
    w.on("error", (err) => {
      if (this.worker === w) {
        this.worker = null;
        this._rejectForWorker(w, err);
      } else {
        this._rejectForWorker(w, err);
      }
    });
    w.on("exit", (code) => {
      if (this.worker === w) this.worker = null;
      this._rejectForWorker(w, new Error(`WASM worker exited unexpectedly (code ${code})`));
    });
    this.worker = w;
    return w;
  }

  _rejectForWorker(w, err) {
    for (const [id, entry] of this.pending) {
      if (entry.worker !== w) continue;
      this.pending.delete(id);
      clearTimeout(entry.timer);
      entry.reject(err);
    }
  }

  _rejectAll(err) {
    for (const [, entry] of this.pending) {
      clearTimeout(entry.timer);
      entry.reject(err);
    }
    this.pending.clear();
  }

  async call(payload, timeoutMs = DEFAULT_TIMEOUT_MS) {
    const ms = Math.max(250, Math.min(MAX_TIMEOUT_MS, Number(timeoutMs) || DEFAULT_TIMEOUT_MS));
    if (!this.worker) this._spawn();
    const w = this.worker;
    const id = this.nextId++;

    return new Promise((resolve, reject) => {
      const timer = setTimeout(async () => {
        if (!this.pending.has(id)) return;
        this.pending.delete(id);
        try {
          if (this.worker === w) {
            this.worker = null;
            await w.terminate();
          }
        } catch {
          // Ignore termination errors.
        }
        reject(new Error(`Execution timed out after ${(ms / 1000).toFixed(1)}s (possible infinite loop).`));
      }, ms);
      this.pending.set(id, { worker: w, resolve, reject, timer });
      w.postMessage({ id, ...payload });
    });
  }

  stopDebugBestEffort() {
    if (!this.worker) return;
    const id = this.nextId++;
    try {
      this.worker.postMessage({ id, type: "debug_cmd", cmd: { op: "stop" } });
    } catch {
      // Ignore if worker already closing.
    }
  }

  async getVersion() {
    if (this.versionInfo) return this.versionInfo;
    this.versionInfo = await this.call({ type: "version" }, 15000);
    return this.versionInfo;
  }

  async close() {
    this._rejectAll(new Error("MCP server shutting down"));
    if (this.worker) {
      const w = this.worker;
      this.worker = null;
      await w.terminate();
    }
  }
}

function parseStructuredArg(raw) {
  if (raw && typeof raw === "object") return raw;
  if (typeof raw !== "string") return null;
  const s = raw.trim();
  if (!s) return null;
  try {
    return JSON.parse(s);
  } catch {
    try {
      return JSON.parse(s.replace(/'/g, '"'));
    } catch {
      return null;
    }
  }
}

function normalizeStringArray(raw) {
  if (Array.isArray(raw)) return raw.map((x) => String(x));
  const parsed = parseStructuredArg(raw);
  return Array.isArray(parsed) ? parsed.map((x) => String(x)) : undefined;
}

function formatHexPreview(bytes, maxLen = 128) {
  const n = Math.min(bytes.length, maxLen);
  const lines = [];
  for (let off = 0; off < n; off += 16) {
    const slice = bytes.subarray(off, Math.min(off + 16, n));
    const hex = Array.from(slice, (b) => b.toString(16).padStart(2, "0")).join(" ");
    const ascii = Array.from(slice, (b) => (b >= 32 && b < 127 ? String.fromCharCode(b) : ".")).join("");
    lines.push(`${off.toString(16).padStart(6, "0")}  ${hex.padEnd(47, " ")}  ${ascii}`);
  }
  return lines.join("\n");
}

function clampText(str, maxChars) {
  const s = String(str ?? "");
  if (s.length <= maxChars) return { text: s, truncated: false };
  return { text: s.slice(0, maxChars) + `\n... [truncated ${s.length - maxChars} chars]`, truncated: true };
}

function okResult(structured, summaryText) {
  const text = summaryText || JSON.stringify(structured, null, 2);
  return {
    content: [{ type: "text", text }],
    structuredContent: structured,
    isError: false,
  };
}

function errResult(message, details = null) {
  const payload = details ? { ok: false, error: message, ...details } : { ok: false, error: message };
  return {
    content: [{ type: "text", text: JSON.stringify(payload, null, 2) }],
    structuredContent: payload,
    isError: true,
  };
}

export const MCP_TOOLS = [
  {
    name: "playground_get_state",
    description:
      "Get the full badc playground state: compiler version, active project + project count, file tabs (with byte counts and 256 KiB total project limit), target, binary_kind, CLI flags & CLI bar visibility, execution timeout (default 20 s / 20000 ms, max 120 s), code-signing status, debug status, live browser count, and latest diagnostics.",
    inputSchema: { type: "object", properties: {}, additionalProperties: false },
  },
  // --- Multi-Project Management ---
  {
    name: "playground_list_projects",
    description: "List all named projects stored in the playground workspace (up to 64 projects).",
    inputSchema: { type: "object", properties: {}, additionalProperties: false },
  },
  {
    name: "playground_create_project",
    description: "Create a new named playground project with optional target, binary_kind, flags, language, and initial files, and optionally switch to it.",
    inputSchema: {
      type: "object",
      properties: {
        name: { type: "string", description: "Project display name (up to 48 chars)." },
        target: { type: "string", enum: TARGET_LIST },
        binary_kind: { type: "string", enum: BINARY_KIND_LIST },
        flags: { type: "string", description: "Initial CLI flags string (default '-O -Wall')." },
        mode: { type: "string", enum: EXEC_MODES },
        language: { type: "string", enum: ["c", "modula2", "hare", "c3", "zig", "asm"] },
        files: {
          type: "array",
          description: "Optional initial files array [{ name, content }]. Defaults to a compiling starter for target/binary_kind.",
          items: {
            type: "object",
            properties: { name: { type: "string" }, content: { type: "string" } },
            required: ["name", "content"],
          },
        },
        switch_to: { type: "boolean", description: "Switch active project to the newly created project (default true)." },
      },
      required: ["name"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_switch_project",
    description: "Switch the active playground project by project ID or name.",
    inputSchema: {
      type: "object",
      properties: {
        project: { type: "string", description: "Project ID (e.g. 'p_default') or project name (case-insensitive)." },
      },
      required: ["project"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_rename_project",
    description: "Rename the active project (or a project specified by ID/name).",
    inputSchema: {
      type: "object",
      properties: {
        new_name: { type: "string", description: "New project name (1..48 chars)." },
        project: { type: "string", description: "Optional project ID or current name; defaults to the active project." },
      },
      required: ["new_name"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_delete_project",
    description: "Delete a project by ID or name (cannot delete the last remaining project).",
    inputSchema: {
      type: "object",
      properties: {
        project: { type: "string", description: "Project ID or name to delete; defaults to active project." },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_export_project",
    description: "Export the active project as .badc.json ('json'), all projects as a backup JSON ('backup'), or the active project as a base64 .zip archive ('zip').",
    inputSchema: {
      type: "object",
      properties: {
        format: { type: "string", enum: ["json", "backup", "zip"], description: "Export format (default 'json')." },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_import_project",
    description: "Import a project or multi-project backup from a JSON string or base64-encoded .zip archive.",
    inputSchema: {
      type: "object",
      properties: {
        json: { type: "string", description: "JSON string in badc-playground-project or badc-playground-backup format." },
        zip_base64: { type: "string", description: "Base64-encoded .zip archive containing project source files (and optional badc-project.json)." },
        filename: { type: "string", description: "Optional source filename used as fallback project name." },
        switch_to: { type: "boolean", description: "Switch to the first imported project (default true)." },
      },
      additionalProperties: false,
    },
  },
  // --- Built-in Examples ---
  {
    name: "playground_list_examples",
    description:
      "Search or list built-in badc playground examples by keyword query, hierarchical OS group (Linux, macOS, Windows, Windows/Drivers), or language.",
    inputSchema: {
      type: "object",
      properties: {
        query: {
          type: "string",
          description: "Optional keyword search query (matches ID, name, OS group, target, binary kind, or language).",
        },
        group: {
          type: "string",
          description: "Optional group filter: 'root', 'Linux', 'macOS', 'Windows', or 'Windows/Drivers'.",
        },
        language: { type: "string", enum: ["c", "modula2", "hare", "c3", "zig", "asm"] },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_load_example",
    description:
      "Search for and load a built-in example into the active project by exact ID or keyword query (replaces active project's files and updates target, binary_kind, flags, and mode). Returns candidate matches if ambiguous.",
    inputSchema: {
      type: "object",
      properties: {
        id: { type: "string", description: "Example ID from playground_list_examples (e.g. 'hello-fib', 'win-driver-ioctl')." },
        query: { type: "string", description: "Optional search query to find and load an example when exact ID is not specified (e.g. 'minifilter', 'fibonacci', 'sudoku')." },
        group: { type: "string", description: "Optional group filter to narrow query matches." },
        language: { type: "string", enum: ["c", "modula2", "hare", "c3", "zig", "asm"] },
        target: { type: "string", enum: TARGET_LIST },
      },
      additionalProperties: false,
    },
  },
  // --- File Tabs ---
  {
    name: "playground_read_file",
    description: "Read a file tab from the active playground project (optionally a 1-based line range).",
    inputSchema: {
      type: "object",
      properties: {
        name: { type: "string", description: "Filename tab in the active project (e.g. 'main.c', 'driver.c', 'ioctl_shared.h')." },
        start_line: { type: "integer", minimum: 1 },
        end_line: { type: "integer", minimum: 1 },
      },
      required: ["name"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_write_file",
    description:
      "Add a new file tab or overwrite an entire file tab in the active project (256 KiB total project limit across all tabs). For targeted changes to an existing file, prefer playground_edit_file instead of rewriting the whole file. Omit 'content' when creating a new tab to initialize it with a language-appropriate template.",
    inputSchema: {
      type: "object",
      properties: {
        name: { type: "string", description: "Filename tab to create or overwrite (e.g. 'main.c', 'helper.h', 'util.zig', 'fast.S')." },
        content: { type: "string", description: "Complete UTF-8 contents (optional when creating a new file)." },
        set_active: { type: "boolean", description: "Make this file the active editor tab (default true)." },
      },
      required: ["name"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_edit_file",
    description:
      "Surgically edit an existing file tab using exact search-and-replace (old_text -> new_text, or an edits array). Much faster and safer than playground_write_file for large files like Windows drivers.",
    inputSchema: {
      type: "object",
      properties: {
        name: { type: "string", description: "Existing filename tab to edit (e.g. 'driver.c', 'main.c')." },
        old_text: { type: "string", description: "Exact existing snippet to replace (must match uniquely unless replace_all=true)." },
        new_text: { type: "string", description: "Replacement text (use empty string '' to delete old_text)." },
        edits: {
          type: "array",
          description: "Optional batch of sequential { old_text, new_text } replacements.",
          items: {
            type: "object",
            properties: {
              old_text: { type: "string" },
              new_text: { type: "string" },
            },
            required: ["old_text", "new_text"],
          },
        },
        replace_all: { type: "boolean", description: "Replace every occurrence of old_text (default false)." },
        set_active: { type: "boolean", description: "Focus this file tab after editing (default true)." },
      },
      required: ["name"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_rename_file",
    description: "Rename a file tab in the active project (updates active tab and inferred language).",
    inputSchema: {
      type: "object",
      properties: {
        old_name: { type: "string", description: "Current filename tab." },
        new_name: { type: "string", description: "New filename (letters, digits, ., _, +, -, /)." },
      },
      required: ["old_name", "new_name"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_delete_file",
    description: "Remove a file tab from the active project (cannot remove the last remaining file).",
    inputSchema: {
      type: "object",
      properties: {
        name: { type: "string", description: "Filename tab to remove." },
      },
      required: ["name"],
      additionalProperties: false,
    },
  },
  // --- Configuration, CLI & Diagnostic Knowledge ---
  {
    name: "playground_set_config",
    description: "Update active project's target platform, binary_kind, CLI flags, output tab mode, active file tab, or CLI bar visibility.",
    inputSchema: {
      type: "object",
      properties: {
        target: { type: "string", enum: TARGET_LIST },
        binary_kind: { type: "string", enum: BINARY_KIND_LIST },
        flags: { type: "string", description: "Full CLI flags string, e.g. '-O -Wall --track-pointers'." },
        mode: { type: "string", enum: EXEC_MODES },
        active_file: { type: "string", description: "Existing file tab to focus." },
        cli_bar_open: { type: "boolean", description: "Show or hide the raw CLI options bar in the live browser UI." },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_update_cli",
    description:
      "Surgically edit badc CLI options on the active project: replace all flags ('set'), add/upsert flags resolving conflicts ('add'), strip flags ('remove'), set guest argv after '--' ('program_args'), toggle the CLI bar ('cli_bar_open'), and validate the resulting command line against badc.",
    inputSchema: {
      type: "object",
      properties: {
        set: { type: "string", description: "Optional full replacement flags string before applying add/remove." },
        add: {
          type: "array",
          items: { type: "string" },
          description: "Flags to add or upsert (e.g. ['-std=c23', '-fsanitize=undefined', '-march=x86-64-v4', '-DFOO=1']). Conflicting flags like -O0/-O are replaced automatically.",
        },
        remove: {
          type: "array",
          items: { type: "string" },
          description: "Flags to remove (e.g. ['-Wall', '-O', '--subsystem=']).",
        },
        program_args: {
          type: "array",
          items: { type: "string" },
          description: "Guest argv[] arguments placed after '--' when running in --interp mode.",
        },
        cli_bar_open: { type: "boolean", description: "Show or hide the CLI options bar in the browser UI." },
        validate: { type: "boolean", description: "Validate the resulting flags against badc WASM (default true)." },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_cli_help",
    description:
      "Browse or search the complete badc command-line reference (all playground-supported flags, sanitizers, warnings, ISA/CPU targets, multi-language frontend options, pragmas, SEH, and native host-only flags) and optionally validate a candidate CLI flags string against badc.",
    inputSchema: {
      type: "object",
      properties: {
        topic: {
          type: "string",
          enum: CLI_TOPICS,
          description: "Reference category to inspect (default 'all').",
        },
        search: {
          type: "string",
          description: "Case-insensitive keyword search across flags and descriptions (e.g. 'sanitizer', 'avx', 'zig', 'subsystem', 'stack-protector').",
        },
        validate_flags: {
          type: "string",
          description: "Optional CLI flags string to test against badc's actual WASM flag parser.",
        },
        target: {
          type: "string",
          enum: TARGET_LIST,
          description: "Target used when validating 'validate_flags' (defaults to active project target).",
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_explain_diagnostic",
    description:
      "Run `badc --explain <selector>` in WebAssembly to get the full compiler catalog documentation for a diagnostic code or warning name (e.g. 'B6010', 'B2020', 'unused-variable', 'int-conversion').",
    inputSchema: {
      type: "object",
      properties: {
        selector: { type: "string", description: "Diagnostic code (e.g. 'B6010') or warning name/alias." },
      },
      required: ["selector"],
      additionalProperties: false,
    },
  },
  // --- Code Signing ---
  {
    name: "playground_configure_signing",
    description:
      "Configure cryptographic code signing for macOS Mach-O (CMS LC_CODE_SIGNATURE) and Windows/UEFI PE32+ (Authenticode SHA-256 PKCS#7) binary builds. Private keys stay strictly in RAM.",
    inputSchema: {
      type: "object",
      properties: {
        mode: {
          type: "string",
          enum: ["off", "self-signed", "existing", "status"],
          description: "'off' disables signing, 'self-signed' generates an RSA-2048 X.509 v3 code-signing pair, 'existing' imports PEM cert+key, 'status' inspects current signing state.",
        },
        common_name: {
          type: "string",
          description: "Certificate Common Name (CN) for mode='self-signed' (default 'badc Playground Code Signing').",
        },
        regenerate: {
          type: "boolean",
          description: "Force generating a fresh RSA-2048 key pair when mode='self-signed'.",
        },
        cert_pem: {
          type: "string",
          description: "X.509 certificate PEM (leaf first, optional chain) for mode='existing'.",
        },
        key_pem: {
          type: "string",
          description: "Unencrypted PKCS#8 or PKCS#1 private key PEM (RSA or ECDSA P-256/P-384) for mode='existing'.",
        },
        clear_keys: {
          type: "boolean",
          description: "When mode='off', also wipe in-memory signing identities.",
        },
        include_private_key_pem: {
          type: "boolean",
          description: "When mode='self-signed', also return the generated PKCS#8 key_pem for local export (default false).",
        },
      },
      required: ["mode"],
      additionalProperties: false,
    },
  },
  // --- Compile, Run, Build & Debug ---
  {
    name: "playground_compile_or_run",
    description:
      "Compile, execute in badc's SSA interpreter, emit assembly (-S) with source line map, dump SSA IR (--dump-ssa) with source line map, preprocess (-E), or build a native binary (automatically signed if code signing is enabled for macOS Mach-O or Windows/UEFI PE32+).",
    inputSchema: {
      type: "object",
      properties: {
        mode: { type: "string", enum: EXEC_MODES },
        timeout_ms: {
          type: "integer",
          minimum: 250,
          maximum: MAX_TIMEOUT_MS,
          default: DEFAULT_TIMEOUT_MS,
          description: `Execution timeout in milliseconds (default ${DEFAULT_TIMEOUT_MS} ms / ${DEFAULT_TIMEOUT_SEC} s, or active run_timeout_sec; max ${MAX_TIMEOUT_MS} ms).`,
        },
        annotate_lines: {
          type: "boolean",
          description: "When mode is 'asm' or 'ssa', annotate emitted instructions with inline '; @ file:line' source-location comments (default false).",
        },
        include_line_map: {
          type: "boolean",
          description: "When mode is 'asm' or 'ssa', include raw asm_line_map / ssa_line_map arrays mapping emitted lines to source file:line (default true).",
        },
        include_binary_base64: {
          type: "boolean",
          description: "When mode='build', include the raw (or signed) binary encoded as base64 (default false). Leave false when inspecting with playground_inspect_binary (which reads the last built binary directly without bloating context).",
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_quick_run",
    description:
      "Stateless one-shot compile/run/asm/ssa/pp/build with inline code or files, without modifying the persistent playground projects.",
    inputSchema: {
      type: "object",
      properties: {
        code: { type: "string", description: "Single-file source code (use either 'code' or 'files')." },
        filename: { type: "string", description: "Filename for 'code' (default 'main.c')." },
        files: {
          type: "array",
          items: {
            type: "object",
            properties: { name: { type: "string" }, content: { type: "string" } },
            required: ["name", "content"],
          },
        },
        target: { type: "string", enum: TARGET_LIST },
        binary_kind: { type: "string", enum: BINARY_KIND_LIST },
        flags: { type: "string" },
        mode: { type: "string", enum: EXEC_MODES },
        annotate_lines: { type: "boolean" },
        include_line_map: { type: "boolean" },
        sign: {
          type: "boolean",
          description: "When mode='build', sign the binary using the configured signing identity (default false).",
        },
        timeout_ms: {
          type: "integer",
          minimum: 250,
          maximum: MAX_TIMEOUT_MS,
          default: DEFAULT_TIMEOUT_MS,
          description: `Execution timeout in milliseconds (default ${DEFAULT_TIMEOUT_MS} ms / ${DEFAULT_TIMEOUT_SEC} s, or active run_timeout_sec; max ${MAX_TIMEOUT_MS} ms).`,
        },
        include_binary_base64: { type: "boolean" },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_inspect_binary",
    description:
      "Structurally inspect a compiled ELF64, Mach-O 64-bit, or PE32+ binary in-process (zero external tools): sections, entry point, subsystem, imported libraries/DLLs & symbols, exports, Windows PE32+ SEH .pdata RUNTIME_FUNCTION + EHANDLER/UHANDLER counts, and Authenticode / Mach-O LC_CODE_SIGNATURE verification. Defaults to the most recently built binary if binary_base64 is omitted.",
    inputSchema: {
      type: "object",
      properties: {
        binary_base64: {
          type: "string",
          description: "Optional base64-encoded binary to inspect. Omit to inspect the last binary built by playground_compile_or_run(mode='build').",
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_probe_target",
    description:
      "Probe a badc target + CLI flags via live WASM preprocessing (-E): returns exact predefined ABI/ISA/OS macros, lists bundled headers for that target, and optionally verifies whether specific <header.h> includes compile or expands requested macros.",
    inputSchema: {
      type: "object",
      properties: {
        target: { type: "string", enum: TARGET_LIST },
        flags: { type: "string", description: "Optional CLI flags to probe under (e.g. '-O -march=x86-64-v3 -std=c23')." },
        check_headers: {
          type: "array",
          items: { type: "string" },
          description: "Optional list of up to 12 header names (e.g. ['excpt.h', 'winioctl.h', 'immintrin.h']) to test via #include <...>.",
        },
        check_macros: {
          type: "array",
          items: { type: "string" },
          description: "Optional extra macro names to inspect (combined with with_headers if provided).",
        },
        with_headers: {
          type: "array",
          items: { type: "string" },
          description: "Optional headers to #include before inspecting check_macros.",
        },
        include_header_catalog: {
          type: "boolean",
          description: "Include the full list of bundled headers for this target (default false).",
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_load_starter",
    description:
      "Load a clean, compiling starter template for any (target, binary_kind, language) combination — C, Assembly, Zig, C3, Hare, Modula-2, Windows Driver (.sys), UEFI (.efi), Freestanding ELF, Shared Library, or macOS Bundle.",
    inputSchema: {
      type: "object",
      properties: {
        target: { type: "string", enum: TARGET_LIST },
        binary_kind: { type: "string", enum: BINARY_KIND_LIST },
        language: { type: "string", enum: ["c", "asm", "zig", "c3", "hare", "modula2"] },
        create_project: { type: "boolean" },
        project_name: { type: "string" },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_set_ui",
    description:
      "Update live playground UI and execution settings (synced to connected browser tabs): color scheme theme, interface scale, editor font size, execution time limit (run_timeout_sec, default 20 s, range 1..120 s), and AI assistant drawer visibility. Ideal for recording presets, longer benchmarks, and demos.",
    inputSchema: {
      type: "object",
      properties: {
        theme: { type: "string", enum: UI_THEMES },
        ui_scale: { type: "string", enum: UI_SCALES },
        editor_font_size: { type: "string", enum: EDITOR_FONT_SIZES },
        run_timeout_sec: {
          type: "integer",
          minimum: 1,
          maximum: MAX_TIMEOUT_SEC,
          description: `Default compile/run/debug execution time limit in seconds (default ${DEFAULT_TIMEOUT_SEC}, range 1..${MAX_TIMEOUT_SEC}).`,
        },
        ai_open: { type: "boolean" },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_debug_start",
    description:
      "Compile the active project for interactive SSA debugging, set optional breakpoints (by file+line, line_text substring, or function name), and begin execution. Supports `condition` (e.g. 'i == 9') to auto-continue through loop iterations until the condition holds! Syncs breakpoints to live browsers and returns call stack frames, parameters, locals, globals, source_context, resolved breakpoints, and stdout/stderr.",
    inputSchema: {
      type: "object",
      properties: {
        start_action: {
          type: "string",
          enum: ["pause", "continue"],
          description: "Defaults to 'continue' when breakpoints are provided, or 'pause' at entry of main otherwise.",
        },
        breakpoints: {
          type: "array",
          items: {
            type: "object",
            properties: {
              file: { type: "string" },
              line: { type: "integer", minimum: 1 },
              line_text: { type: "string", description: "Substring matching the target line (e.g. 't := a + b;')." },
              function: { type: "string", description: "Function/procedure name resolved automatically to its body line." },
            },
          },
        },
        condition: {
          type: "string",
          description: "Optional pause condition expression evaluated against variables at each hit (e.g. 'i == 9', 'n == 5 && a > 3').",
        },
        max_hits: { type: "integer", minimum: 1, maximum: 2000 },
        timeout_ms: {
          type: "integer",
          minimum: 250,
          maximum: MAX_TIMEOUT_MS,
          default: DEFAULT_TIMEOUT_MS,
          description: `Execution timeout in milliseconds (default ${DEFAULT_TIMEOUT_MS} ms / ${DEFAULT_TIMEOUT_SEC} s, or active run_timeout_sec; max ${MAX_TIMEOUT_MS} ms).`,
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_debug_step",
    description:
      "Control an active interactive SSA debug session: continue (supports `condition` e.g. 'i == 9' or `count`), step_over/step_into/step_out (supports `count`), set_breakpoints, frame_vars (read caller frame params & locals), expand (dereference pointer/struct/array handle), or stop.",
    inputSchema: {
      type: "object",
      properties: {
        op: {
          type: "string",
          enum: ["continue", "step_over", "step_into", "step_out", "set_breakpoints", "frame_vars", "expand", "stop"],
        },
        condition: { type: "string" },
        count: { type: "integer", minimum: 1, maximum: 500 },
        max_hits: { type: "integer", minimum: 1, maximum: 2000 },
        breakpoints: {
          type: "array",
          items: {
            type: "object",
            properties: {
              file: { type: "string" },
              line: { type: "integer", minimum: 1 },
              line_text: { type: "string" },
              function: { type: "string" },
            },
          },
        },
        frame_index: { type: "integer", minimum: 0 },
        expand: { type: "object" },
        timeout_ms: {
          type: "integer",
          minimum: 250,
          maximum: MAX_TIMEOUT_MS,
          default: DEFAULT_TIMEOUT_MS,
          description: `Execution timeout in milliseconds (default ${DEFAULT_TIMEOUT_MS} ms / ${DEFAULT_TIMEOUT_SEC} s, or active run_timeout_sec; max ${MAX_TIMEOUT_MS} ms).`,
        },
      },
      required: ["op"],
      additionalProperties: false,
    },
  },
  {
    name: "playground_debug_get_state",
    description:
      "Inspect the current SSA debugger state (status, location, breakpoints, call stack frames, parameters, locals, globals, and stdout/stderr).",
    inputSchema: { type: "object", properties: {}, additionalProperties: false },
  },
  {
    name: "playground_share_url",
    description:
      "Encode the active project into a compressed #v1z=... shareable hash (and full URL when base_url or a live playground URL is configured).",
    inputSchema: {
      type: "object",
      properties: {
        base_url: { type: "string" },
        project_name: { type: "string" },
      },
      additionalProperties: false,
    },
  },
  {
    name: "playground_load_share_url",
    description:
      "Decode a playground share link (#v1z=... or #v1u=..., or full URL) and load its files and settings into the active project (or a new project when create_project=true).",
    inputSchema: {
      type: "object",
      properties: {
        url_or_hash: { type: "string" },
        create_project: { type: "boolean", description: "Create a new named project instead of replacing the active project (default false)." },
      },
      required: ["url_or_hash"],
      additionalProperties: false,
    },
  },
];

export const MCP_RESOURCES = [
  {
    uri: "playground://state",
    name: "Playground State",
    description: "Active project files, target, binary_kind, flags, signing status, compiler version, and latest diagnostics.",
    mimeType: "application/json",
  },
  {
    uri: "playground://projects",
    name: "Playground Projects",
    description: "All named projects in the workspace store with their file lists and targets.",
    mimeType: "application/json",
  },
  {
    uri: "playground://cli",
    name: "badc CLI Reference",
    description: "Complete structured reference of badc's command-line options (playground-supported and native host-only flags, sanitizers, ISA options, frontends, pragmas).",
    mimeType: "application/json",
  },
  {
    uri: "playground://signing",
    name: "Code Signing Status",
    description: "Current Mach-O CMS / PE32+ Authenticode signing mode and certificate metadata (private keys are never exposed).",
    mimeType: "application/json",
  },
  {
    uri: "playground://examples",
    name: "Playground Examples",
    description: "Catalog of all built-in badc playground examples with hierarchical OS/Drivers groups and language variants.",
    mimeType: "application/json",
  },
  {
    uri: "playground://capabilities",
    name: "Playground Capabilities",
    description: "Supported languages, targets, binary kinds, signable formats, UI themes, and project limits.",
    mimeType: "application/json",
  },
  {
    uri: "playground://headers",
    name: "badc Bundled Headers Catalog",
    description: "Complete catalog of C, POSIX, Linux, macOS, Windows, and x86-64/AArch64 intrinsic headers embedded inside badc.",
    mimeType: "application/json",
  },
  {
    uri: "playground://benchmarks",
    name: "badc Systems Benchmark Suite",
    description: "Curated deterministic systems-programming benchmark tasks with objective badc compiler, VM, SEH, and signing pass criteria.",
    mimeType: "application/json",
  },
];

export const MCP_RESOURCE_TEMPLATES = [
  {
    uriTemplate: "playground://file/{name}",
    name: "Active Project File",
    description: "Read the raw contents of a file tab in the active badc playground project.",
    mimeType: "text/plain",
  },
];

export const MCP_PROMPTS = [
  {
    name: "debug_current_project",
    description: "Step through the active playground project using the SSA debugger to inspect variables and diagnose bugs.",
    arguments: [{ name: "symptom", description: "Optional description of the bug or unexpected output.", required: false }],
  },
  {
    name: "port_to_target",
    description: "Port the current playground code to another target platform or binary kind and verify compilation.",
    arguments: [
      { name: "target", description: "Target platform (e.g. windows-x64, macos-aarch64, linux-aarch64).", required: true },
      { name: "binary_kind", description: "Optional binary kind (e.g. win-driver, efi-app, exe).", required: false },
    ],
  },
  {
    name: "explain_generated_asm",
    description: "Compile the current project with -O to assembly and explain the generated machine instructions.",
    arguments: [],
  },
  {
    name: "build_signed_binary",
    description: "Configure code signing (self-signed or existing PEM) and build a cryptographically signed macOS Mach-O or Windows/UEFI PE32+ binary.",
    arguments: [
      { name: "target", description: "windows-x64, windows-arm64, or macos-aarch64.", required: true },
      { name: "common_name", description: "Certificate Common Name for self-signed signing.", required: false },
    ],
  },
  {
    name: "run_benchmark_task",
    description: "Load, solve, and objectively verify one of badc's deterministic systems-programming benchmark tasks.",
    arguments: [
      { name: "task_id", description: "Task id from playground://benchmarks (e.g. c-ringbuf-debug, win-driver-seh-signed, asm-opt-linemap, multilang-c-zig-link, macos-signed-dylib).", required: true },
    ],
  },
];

export function createPlaygroundMcp({ wasmPath = DEFAULT_WASM_URL, baseUrl = null, onStateChange = null } = {}) {
  const host = new WasmHost(wasmPath);

  const initialProject = makeDefaultProject({ id: "p_default", name: "Default" });
  const store = {
    rev: 1,
    cliOpen: false,
    activeProjectId: initialProject.id,
    projects: [initialProject],
    debugActive: false,
    breakpoints: [],
    lastDebugSnapshot: null,
    lastResult: null,
    lastBuiltBinary: null, // { bytes: Uint8Array, name, target, binaryKind, signed, sha256 }
    ui: {
      theme: null,
      uiScale: null,
      editorFontSize: null,
      aiOpen: null,
    },
  };

  const signing = {
    mode: "off", // "off" | "self-signed" | "existing"
    cn: "badc Playground Code Signing",
    selfSignedIdentity: null,
    existingIdentity: null,
  };

  let liveBrowserCount = 0;

  function activeProject() {
    let found = store.projects.find((p) => p.id === store.activeProjectId);
    if (!found) {
      found = store.projects[0];
      store.activeProjectId = found.id;
    }
    return found;
  }

  function findProject(selector) {
    if (!selector) return activeProject();
    const s = String(selector).trim();
    return (
      store.projects.find((p) => p.id === s) ||
      store.projects.find((p) => p.name.toLowerCase() === s.toLowerCase()) ||
      null
    );
  }

  function uniqueProjectName(baseName, excludeId = null) {
    return uniqueProjectNameInList(store.projects, baseName, excludeId);
  }

  function invalidateDebugSession({ clearBreakpoints = false, clearBinary = false } = {}) {
    if (store.debugActive) host.stopDebugBestEffort();
    store.debugActive = false;
    store.lastDebugSnapshot = null;
    if (clearBreakpoints) store.breakpoints = [];
    if (clearBinary) store.lastBuiltBinary = null;
  }

  function activeSigningIdentity() {
    if (signing.mode === "self-signed") return signing.selfSignedIdentity;
    if (signing.mode === "existing") return signing.existingIdentity;
    return null;
  }

  function getSigningSummary() {
    const proj = activeProject();
    const sk = signingKindFor(proj.target, proj.binaryKind);
    const id = activeSigningIdentity();
    return {
      mode: signing.mode,
      common_name: signing.cn,
      key_loaded: Boolean(id),
      identity: id ? { source: id.source, cn: id.cn, key_label: id.keyLabel, key_type: id.keyType } : null,
      current_target_signing_kind: sk,
      current_target_signable: Boolean(sk),
      supported_targets: ["macos-aarch64 (Mach-O CMS)", "windows-x64 / windows-arm64 (PE32+ Authenticode)"],
    };
  }

  function getPublicSnapshot() {
    const active = activeProject();
    return {
      rev: store.rev,
      cliOpen: store.cliOpen,
      activeProjectId: store.activeProjectId,
      projects: store.projects.map((p) => ({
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
        mode: signing.mode,
        cn: signing.cn,
      },
      breakpoints: store.breakpoints.map((b) => ({ file: b.file, line: b.line })),
      ui: {
        ...(store.ui.theme ? { theme: store.ui.theme } : {}),
        ...(store.ui.uiScale ? { uiScale: store.ui.uiScale } : {}),
        ...(store.ui.editorFontSize ? { editorFontSize: store.ui.editorFontSize } : {}),
        ...(typeof store.ui.runTimeoutSec === "number" ? { runTimeoutSec: store.ui.runTimeoutSec } : {}),
        ...(typeof store.ui.aiOpen === "boolean" ? { aiOpen: store.ui.aiOpen } : {}),
      },
      // Flat active-project fields for backwards compatibility
      target: active.target,
      binaryKind: active.binaryKind,
      flags: active.flags,
      mode: active.mode,
      activeFile: active.activeFile,
      files: active.files.map((f) => ({ name: f.name, content: f.content })),
    };
  }

  function emitChange(reason, extra = {}) {
    activeProject().updatedAt = Date.now();
    store.rev++;
    if (onStateChange) {
      onStateChange({
        reason,
        rev: store.rev,
        snapshot: getPublicSnapshot(),
        ...extra,
      });
    }
  }

  function applyExternalState(incoming) {
    if (!incoming || typeof incoming !== "object") return { ok: false, error: "Invalid state payload" };

    if (typeof incoming.cliOpen === "boolean") {
      store.cliOpen = incoming.cliOpen;
    }

    if (incoming.signing && typeof incoming.signing === "object") {
      if (["off", "self-signed", "existing"].includes(incoming.signing.mode)) {
        signing.mode = incoming.signing.mode;
      }
      if (typeof incoming.signing.cn === "string" && incoming.signing.cn.trim()) {
        signing.cn = incoming.signing.cn.trim().slice(0, 64);
      }
    }

    if (incoming.ui && typeof incoming.ui === "object") {
      if (typeof incoming.ui.theme === "string" && UI_THEMES.includes(incoming.ui.theme)) {
        store.ui.theme = incoming.ui.theme;
      }
      if (typeof incoming.ui.uiScale === "string" && UI_SCALES.includes(incoming.ui.uiScale)) {
        store.ui.uiScale = incoming.ui.uiScale;
      }
      if (typeof incoming.ui.editorFontSize === "string" && EDITOR_FONT_SIZES.includes(incoming.ui.editorFontSize)) {
        store.ui.editorFontSize = incoming.ui.editorFontSize;
      }
      if (
        typeof incoming.ui.runTimeoutSec === "number" &&
        Number.isFinite(incoming.ui.runTimeoutSec) &&
        incoming.ui.runTimeoutSec >= 1 &&
        incoming.ui.runTimeoutSec <= MAX_TIMEOUT_SEC
      ) {
        store.ui.runTimeoutSec = Math.round(incoming.ui.runTimeoutSec);
      }
      if (typeof incoming.ui.aiOpen === "boolean") {
        store.ui.aiOpen = incoming.ui.aiOpen;
      }
    }

    if (Array.isArray(incoming.breakpoints)) {
      const out = [];
      for (const b of incoming.breakpoints) {
        if (out.length >= 512) break;
        const cleanFile = sanitizeFilename(b?.file);
        if (!cleanFile || !Number.isInteger(b.line) || b.line < 1) continue;
        out.push({ file: cleanFile, line: b.line });
      }
      store.breakpoints = out;
    }

    if (Array.isArray(incoming.projects) && incoming.projects.length > 0) {
      const valid = [];
      const seenIds = new Set();
      for (const raw of incoming.projects) {
        if (valid.length >= MAX_PROJECTS) break;
        const proj = validateProjectRecord(raw, MAX_SOURCE_BYTES);
        if (!proj || seenIds.has(proj.id)) continue;
        seenIds.add(proj.id);
        valid.push(proj);
      }
      if (valid.length > 0) {
        store.projects = valid;
        store.activeProjectId =
          typeof incoming.activeProjectId === "string" && valid.some((p) => p.id === incoming.activeProjectId)
            ? incoming.activeProjectId
            : valid[0].id;
        invalidateDebugSession();
        store.rev++;
        return { ok: true, rev: store.rev };
      }
    }

    // Flat active-project sync fallback
    const proj = activeProject();
    if (Array.isArray(incoming.files) && incoming.files.length > 0) {
      if (incoming.files.length > MAX_PROJECT_FILES) {
        return { ok: false, error: `Too many files (max ${MAX_PROJECT_FILES})` };
      }
      const cleanFiles = [];
      const seen = new Set();
      let total = 0;
      for (const f of incoming.files) {
        const clean = sanitizeFilename(f?.name);
        if (!clean) return { ok: false, error: `Invalid filename "${f?.name}"` };
        if (seen.has(clean.toLowerCase())) return { ok: false, error: `Duplicate filename "${clean}"` };
        seen.add(clean.toLowerCase());
        const content = String(f?.content ?? "");
        total += utf8ByteLength(content);
        cleanFiles.push({ name: clean, content });
      }
      if (total > MAX_SOURCE_BYTES) {
        return { ok: false, error: `Project exceeds ${MAX_SOURCE_BYTES} B limit` };
      }
      proj.files = cleanFiles;
    }
    if (incoming.target && Object.hasOwn(TARGET_META, incoming.target)) {
      proj.target = incoming.target;
    }
    if (
      incoming.binaryKind &&
      Object.hasOwn(BINARY_KINDS, incoming.binaryKind) &&
      isKindCompatible(incoming.binaryKind, proj.target)
    ) {
      proj.binaryKind = incoming.binaryKind;
    } else if (!isKindCompatible(proj.binaryKind, proj.target)) {
      proj.binaryKind = "exe";
    }
    if (typeof incoming.flags === "string") proj.flags = incoming.flags;
    if (incoming.mode && VALID_MODES.has(incoming.mode)) {
      proj.mode = normalizeProjectMode(incoming.mode);
    }
    const activeMatch = proj.files.find((f) => f.name === incoming.activeFile);
    proj.activeFile = activeMatch ? activeMatch.name : proj.files[0].name;
    proj.lang = langForFilename(proj.activeFile, proj.lang || "c");
    proj.updatedAt = Date.now();
    invalidateDebugSession();
    store.rev++;
    return { ok: true, rev: store.rev };
  }

  function findFile(proj, name) {
    const req = String(name || "").trim();
    return (
      proj.files.find((f) => f.name === req) ||
      proj.files.find((f) => f.name.toLowerCase() === req.toLowerCase()) ||
      null
    );
  }

  function validateCompilable(files) {
    if (!files.some((f) => isCompilableFilename(f.name))) {
      return "Project has no compilable source file (.c, .zig, .c3, .ha, .mod, .s, .S).";
    }
    const bytes = projectTotalBytes(files);
    if (bytes > MAX_SOURCE_BYTES) {
      return `Project size (${bytes} B) exceeds the ${MAX_SOURCE_BYTES} B (256 KiB) limit.`;
    }
    return null;
  }

  async function validateCliFlagsInWasm(flagsStr, target) {
    const res = await host.call(
      {
        type: "run",
        mode: "pp",
        target: target || activeProject().target,
        binaryKind: activeProject().binaryKind,
        flags: flagsStr,
        source: "int _badc_flag_probe;\n",
        activeFile: "probe.c",
        files: [{ name: "probe.c", content: "int _badc_flag_probe;\n" }],
      },
      5000
    );
    const meta = res.meta || {};
    if (!meta.ok) {
      return { valid: false, error: meta.error || "Flag validation failed", diagnostics: meta.diagnostics || [] };
    }
    return { valid: true, error: null, diagnostics: meta.diagnostics || [] };
  }

  function effectiveTimeoutMs(rawMs) {
    const n = Number(rawMs);
    if (Number.isFinite(n) && n > 0) {
      return Math.max(250, Math.min(MAX_TIMEOUT_MS, n));
    }
    return typeof store.ui.runTimeoutSec === "number" ? store.ui.runTimeoutSec * 1000 : DEFAULT_TIMEOUT_MS;
  }

  async function executeCompileOrRun({
    mode,
    target,
    binaryKind,
    flags,
    files,
    activeFile,
    timeoutMs,
    includeBinaryBase64,
    annotateLines = false,
    includeLineMap = true,
    applySigning = false,
    storeBuiltBinary = false,
  }) {
    const err = validateCompilable(files);
    if (err) return { ok: false, mode, target, binary_kind: binaryKind, error: err, diagnostics: [] };

    const active = files.find((f) => f.name === activeFile) || files[0];
    const res = await host.call(
      {
        type: "run",
        mode,
        target,
        binaryKind,
        flags,
        source: active.content,
        activeFile: active.name,
        files,
        includeBinaryBase64: false,
      },
      effectiveTimeoutMs(timeoutMs)
    );
    const meta = res.meta || {};
    const out = {
      ok: Boolean(meta.ok),
      mode: meta.mode || mode,
      target: meta.target || target,
      binary_kind: meta.binary_kind || binaryKind,
      compile_ms: meta.compile_ms ?? 0,
      run_ms: meta.run_ms ?? 0,
      exit_code: meta.exit_code ?? null,
      error: meta.error || null,
      diagnostics: (meta.diagnostics || []).slice(0, 60),
    };
    if (meta.stdout) {
      const c = clampText(meta.stdout, 32768);
      out.stdout = c.text;
      if (c.truncated || res.stdout_truncated) out.stdout_truncated = true;
    } else if (mode === "run") {
      out.stdout = "";
    }
    if (meta.stderr) {
      const c = clampText(meta.stderr, 16384);
      out.stderr = c.text;
      if (c.truncated || res.stderr_truncated) out.stderr_truncated = true;
    }
    if (meta.asm !== undefined) {
      const asmSrc = annotateLines && meta.asm_line_map ? annotateListingWithLineMap(meta.asm, meta.asm_line_map) : meta.asm;
      const c = clampText(asmSrc, 48000);
      out.asm = c.text;
      if (c.truncated) out.asm_truncated = true;
      if (includeLineMap && meta.asm_line_map) out.asm_line_map = meta.asm_line_map;
    }
    if (meta.ssa !== undefined) {
      const ssaSrc = annotateLines && meta.ssa_line_map ? annotateListingWithLineMap(meta.ssa, meta.ssa_line_map) : meta.ssa;
      const c = clampText(ssaSrc, 48000);
      out.ssa = c.text;
      if (c.truncated) out.ssa_truncated = true;
      if (includeLineMap && meta.ssa_line_map) out.ssa_line_map = meta.ssa_line_map;
    }
    if (meta.pp !== undefined) {
      const c = clampText(meta.pp, 32768);
      out.pp = c.text;
      if (c.truncated) out.pp_truncated = true;
    }

    if (res.binary && res.binary.length > 0) {
      let finalBytes = res.binary instanceof Uint8Array ? res.binary : new Uint8Array(res.binary);
      const unsignedBytes = finalBytes.length;
      const effTarget = out.target;
      const effKind = out.binary_kind;
      const sk = signingKindFor(effTarget, effKind);
      let signed = false;
      let signature = sk === "macho" ? "Ad-hoc (linker-signed)" : "Unsigned";

      if (applySigning && sk && signing.mode !== "off") {
        let identity = activeSigningIdentity();
        if (signing.mode === "self-signed" && !identity) {
          signing.selfSignedIdentity = await generateSelfSignedIdentity(signing.cn);
          identity = signing.selfSignedIdentity;
        }
        if (!identity) {
          return {
            ...out,
            ok: false,
            error:
              signing.mode === "existing"
                ? "Code signing is set to 'existing' but no PEM certificate/key is imported. Call playground_configure_signing first."
                : "No signing identity available.",
          };
        }
        const signedRes = await signBinary(finalBytes, effTarget, effKind, identity, meta.binary_name);
        finalBytes = signedRes.bytes;
        signature = signedRes.summary;
        signed = true;
      }

      out.binary_name = meta.binary_name || `playground-${effTarget}`;
      out.binary_format = signed && sk === "macho" ? `${meta.binary_format || "Mach-O"} (CMS signed)` : meta.binary_format || "";
      out.binary_bytes = finalBytes.length;
      out.unsigned_bytes = unsignedBytes;
      out.signed = signed;
      out.signature = signature;
      out.binary_sha256 = createHash("sha256").update(finalBytes).digest("hex");
      out.header_hex = formatHexPreview(finalBytes, 128);
      if (meta.linked_units) out.linked_units = meta.linked_units;
      if (storeBuiltBinary) {
        store.lastBuiltBinary = {
          bytes: finalBytes,
          name: out.binary_name,
          target: effTarget,
          binaryKind: effKind,
          signed,
          signature,
          sha256: out.binary_sha256,
        };
      }
      if (includeBinaryBase64) {
        out.binary_base64 = Buffer.from(finalBytes).toString("base64");
      }
    }
    return out;
  }

  function listExamplesCatalog({ query, group, language } = {}) {
    return searchExamples({ query, group, language }, EXAMPLES);
  }

  function listProjectsSummary() {
    return store.projects.map((p) => ({
      id: p.id,
      name: p.name,
      active: p.id === store.activeProjectId,
      target: p.target,
      binary_kind: p.binaryKind,
      mode: p.mode,
      flags: p.flags,
      active_file: p.activeFile,
      file_count: p.files.length,
      total_bytes: projectTotalBytes(p.files),
      files: p.files.map((f) => f.name),
    }));
  }

  async function buildStateSummary() {
    let version = null;
    try {
      version = await host.getVersion();
    } catch (err) {
      version = { error: err?.message || String(err) };
    }
    const proj = activeProject();
    return {
      rev: store.rev,
      compiler: version,
      active_project: { id: proj.id, name: proj.name },
      project_count: store.projects.length,
      max_projects: MAX_PROJECTS,
      target: proj.target,
      binary_kind: proj.binaryKind,
      flags: proj.flags,
      cli_bar_open: store.cliOpen,
      mode: proj.mode,
      active_file: proj.activeFile,
      total_bytes: projectTotalBytes(proj.files),
      max_bytes: MAX_SOURCE_BYTES,
      run_timeout_sec: store.ui.runTimeoutSec ?? DEFAULT_TIMEOUT_SEC,
      default_timeout_ms: effectiveTimeoutMs(undefined),
      max_timeout_ms: MAX_TIMEOUT_MS,
      signing: getSigningSummary(),
      debug_active: store.debugActive,
      live_browsers: liveBrowserCount,
      live_url: baseUrl || null,
      files: proj.files.map((f) => ({
        name: f.name,
        language: langForFilename(f.name, "c"),
        bytes: utf8ByteLength(f.content),
        lines: f.content ? f.content.split("\n").length : 0,
      })),
      last_result: store.lastResult
        ? {
            ok: store.lastResult.ok,
            mode: store.lastResult.mode,
            exit_code: store.lastResult.exit_code,
            error: store.lastResult.error,
            diagnostics_count: (store.lastResult.diagnostics || []).length,
            binary_bytes: store.lastResult.binary_bytes || 0,
            signed: Boolean(store.lastResult.signed),
            signature: store.lastResult.signature || null,
          }
        : null,
    };
  }

  async function callTool(name, args = {}) {
    try {
      const proj = activeProject();

      if (name === "playground_get_state") {
        return okResult(await buildStateSummary());
      }

      // --- Projects ---
      if (name === "playground_list_projects") {
        const list = listProjectsSummary();
        return okResult({ count: list.length, active_project_id: store.activeProjectId, projects: list });
      }

      if (name === "playground_create_project") {
        if (store.projects.length >= MAX_PROJECTS) {
          return errResult(`Maximum of ${MAX_PROJECTS} projects reached. Delete an unused project first.`);
        }
        const target = args.target && Object.hasOwn(TARGET_META, args.target) ? args.target : "linux-x64";
        const binaryKind = args.binary_kind || "exe";
        if (!Object.hasOwn(BINARY_KINDS, binaryKind) || !isKindCompatible(binaryKind, target)) {
          return errResult(`Binary kind "${binaryKind}" is incompatible with target "${target}".`);
        }
        const lang = args.language || "c";
        if (args.mode && !EXEC_MODES.includes(args.mode)) {
          return errResult(`Unsupported mode "${args.mode}". Valid modes: ${EXEC_MODES.join(", ")}.`);
        }
        let files;
        if (Array.isArray(args.files) && args.files.length > 0) {
          if (args.files.length > MAX_PROJECT_FILES) {
            return errResult(`Too many files (max ${MAX_PROJECT_FILES}).`);
          }
          files = [];
          const seen = new Set();
          let total = 0;
          for (const f of args.files) {
            const clean = sanitizeFilename(f?.name);
            if (!clean) return errResult(`Invalid filename "${f?.name}".`);
            if (seen.has(clean.toLowerCase())) return errResult(`Duplicate filename "${clean}".`);
            seen.add(clean.toLowerCase());
            const content = String(f?.content ?? "");
            total += utf8ByteLength(content);
            files.push({ name: clean, content });
          }
          if (total > MAX_SOURCE_BYTES) return errResult(`Files exceed ${MAX_SOURCE_BYTES} B (256 KiB) project limit.`);
        } else {
          const fname = lang === "c" ? "main.c" : defaultFilenameForLang(lang);
          files = [{ name: fname, content: getStarterSourceForLang(lang, binaryKind, target) }];
        }
        const created = makeDefaultProject({
          name: uniqueProjectName(args.name || "Untitled"),
          target,
          binaryKind,
          flags: typeof args.flags === "string" ? args.flags : "-O -Wall",
          mode: normalizeProjectMode(args.mode, binaryKind === "exe" ? "run" : "build"),
          lang: langForFilename(files[0].name, lang),
          files,
          activeFile: files[0].name,
        });
        store.projects.unshift(created);
        if (args.switch_to !== false) {
          store.activeProjectId = created.id;
          invalidateDebugSession({ clearBreakpoints: true, clearBinary: true });
          store.lastResult = null;
        }
        emitChange("create_project", { autoRun: false });
        return okResult({
          ok: true,
          project: {
            id: created.id,
            name: created.name,
            active: created.id === store.activeProjectId,
            target: created.target,
            binary_kind: created.binaryKind,
            mode: created.mode,
            flags: created.flags,
            files: created.files.map((f) => ({ name: f.name, bytes: utf8ByteLength(f.content) })),
          },
          project_count: store.projects.length,
        });
      }

      if (name === "playground_switch_project") {
        const targetProj = findProject(args.project);
        if (!targetProj) {
          return errResult(`Project "${args.project}" not found. Existing: ${store.projects.map((p) => p.name).join(", ")}`);
        }
        store.activeProjectId = targetProj.id;
        invalidateDebugSession({ clearBreakpoints: true, clearBinary: true });
        store.lastResult = null;
        emitChange("switch_project", { autoRun: false });
        return okResult({
          ok: true,
          active_project: {
            id: targetProj.id,
            name: targetProj.name,
            target: targetProj.target,
            binary_kind: targetProj.binaryKind,
            mode: targetProj.mode,
            flags: targetProj.flags,
            active_file: targetProj.activeFile,
            files: targetProj.files.map((f) => f.name),
          },
        });
      }

      if (name === "playground_rename_project") {
        const targetProj = findProject(args.project);
        if (!targetProj) return errResult(`Project "${args.project}" not found.`);
        const prev = targetProj.name;
        const clean = uniqueProjectName(args.new_name, targetProj.id);
        targetProj.name = clean;
        emitChange("rename_project", { autoRun: false });
        return okResult({ ok: true, id: targetProj.id, old_name: prev, name: clean });
      }

      if (name === "playground_delete_project") {
        if (store.projects.length <= 1) {
          return errResult("Cannot delete the last remaining project.");
        }
        const targetProj = findProject(args.project);
        if (!targetProj) return errResult(`Project "${args.project}" not found.`);
        const idx = store.projects.indexOf(targetProj);
        store.projects.splice(idx, 1);
        if (store.activeProjectId === targetProj.id) {
          store.activeProjectId = store.projects[Math.max(0, idx - 1)].id;
          invalidateDebugSession({ clearBreakpoints: true, clearBinary: true });
          store.lastResult = null;
        }
        emitChange("delete_project", { autoRun: false });
        return okResult({
          ok: true,
          deleted: { id: targetProj.id, name: targetProj.name },
          active_project: { id: activeProject().id, name: activeProject().name },
          remaining_projects: store.projects.map((p) => ({ id: p.id, name: p.name })),
        });
      }

      if (name === "playground_export_project") {
        const fmt = args.format || "json";
        if (fmt === "json") {
          return okResult({ ok: true, format: "json", project: proj.name, json: serializeProjectJson(proj) });
        }
        if (fmt === "backup") {
          return okResult({
            ok: true,
            format: "backup",
            project_count: store.projects.length,
            json: serializeBackupJson(store.projects),
          });
        }
        if (fmt === "zip") {
          const zipBytes = buildProjectZip(proj);
          return okResult({
            ok: true,
            format: "zip",
            project: proj.name,
            bytes: zipBytes.length,
            zip_base64: Buffer.from(zipBytes).toString("base64"),
          });
        }
        return errResult(`Unknown export format "${fmt}".`);
      }

      if (name === "playground_import_project") {
        let bytes;
        let fname;
        if (typeof args.zip_base64 === "string" && args.zip_base64.trim()) {
          bytes = new Uint8Array(Buffer.from(args.zip_base64.trim(), "base64"));
          fname = args.filename || "imported.zip";
        } else if (typeof args.json === "string" && args.json.trim()) {
          bytes = new TextEncoder().encode(args.json);
          fname = args.filename || "imported.badc.json";
        } else {
          return errResult("Provide either 'json' or 'zip_base64' to import.");
        }
        const imported = await importProjectFile(
          {
            name: fname,
            size: bytes.length,
            arrayBuffer: async () => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength),
          },
          MAX_SOURCE_BYTES
        );
        if (!imported.ok) return errResult(imported.error || "Import failed.");
        const added = [];
        for (const rawProj of imported.projects) {
          if (store.projects.length >= MAX_PROJECTS) break;
          rawProj.name = uniqueProjectName(rawProj.name);
          store.projects.unshift(rawProj);
          added.push({ id: rawProj.id, name: rawProj.name, files: rawProj.files.map((f) => f.name) });
        }
        if (!added.length) return errResult(`Project store is full (max ${MAX_PROJECTS} projects).`);
        if (args.switch_to !== false) {
          store.activeProjectId = added[0].id;
          invalidateDebugSession({ clearBreakpoints: true, clearBinary: true });
          store.lastResult = null;
        }
        emitChange("import_project", { autoRun: false });
        return okResult({
          ok: true,
          kind: imported.kind,
          imported: added,
          active_project_id: store.activeProjectId,
        });
      }

      // --- Examples ---
      if (name === "playground_list_examples") {
        const list = listExamplesCatalog({ query: args.query, group: args.group, language: args.language });
        return okResult({ count: list.length, examples: list });
      }

      if (name === "playground_load_example") {
        const resolved = resolveExampleMatch({
          id: args.id,
          query: args.query,
          group: args.group,
          language: args.language,
        });
        if (!resolved.ok) {
          return errResult(resolved.error, {
            ambiguous: Boolean(resolved.ambiguous),
            matches: resolved.matches || [],
          });
        }
        const ex = resolved.example;
        const langs = exampleLanguages(ex);
        const lang = args.language || (langs.includes("c") ? "c" : langs[0]);
        if (!langs.includes(lang)) {
          return errResult(`Example "${ex.id}" does not have a "${lang}" variant (available: ${langs.join(", ")}).`);
        }
        const target = args.target || ex.target || "linux-x64";
        if (!Object.hasOwn(TARGET_META, target)) return errResult(`Unknown target "${target}".`);
        const variant = exampleVariant(ex, lang, target);
        if (!variant) {
          return errResult(`Example "${ex.id}" (${lang}) is not available for target "${target}".`);
        }
        if (!isKindCompatible(variant.binaryKind, target)) {
          return errResult(`Binary kind "${variant.binaryKind}" for "${ex.id}" is incompatible with target "${target}".`);
        }
        proj.files = variant.files.map((f) => ({ name: f.name, content: f.content }));
        proj.activeFile = proj.files[0].name;
        proj.target = target;
        proj.binaryKind = variant.binaryKind;
        proj.flags = variant.flags;
        proj.mode = normalizeProjectMode(variant.mode);
        proj.lang = langForFilename(proj.activeFile, lang);
        invalidateDebugSession({ clearBreakpoints: true, clearBinary: true });
        store.lastResult = null;
        emitChange("load_example", { autoRun: true });
        return okResult({
          ok: true,
          project: proj.name,
          loaded: ex.id,
          name: ex.name,
          language: lang,
          target: proj.target,
          binary_kind: proj.binaryKind,
          flags: proj.flags,
          mode: proj.mode,
          active_file: proj.activeFile,
          files: proj.files.map((f) => ({ name: f.name, bytes: utf8ByteLength(f.content) })),
        });
      }

      // --- File Tabs ---
      if (name === "playground_read_file") {
        const found = findFile(proj, args.name);
        if (!found) {
          return errResult(`File "${args.name}" not found. Existing tabs: ${proj.files.map((f) => f.name).join(", ")}`);
        }
        const allLines = String(found.content ?? "").split("\n");
        const total = allLines.length;
        const from = Math.max(1, Math.min(total, Number(args.start_line) || 1));
        const to = Math.max(from, Math.min(total, Number(args.end_line) || total));
        const numbered = formatNumberedLines(found.content, from, to);
        const structured = {
          ok: true,
          project: proj.name,
          name: found.name,
          language: langForFilename(found.name, "c"),
          bytes: utf8ByteLength(found.content),
          total_lines: total,
          start_line: from,
          end_line: to,
          content: args.start_line || args.end_line ? allLines.slice(from - 1, to).join("\n") : found.content,
        };
        return okResult(
          structured,
          `${found.name} (${structured.bytes} B, lines ${from}-${to} of ${total}):\n${numbered}`
        );
      }

      if (name === "playground_write_file") {
        const clean = sanitizeFilename(args.name);
        if (!clean) return errResult("Invalid filename (use letters, digits, ., _, +, -, /).");
        const existing = findFile(proj, clean);
        if (!existing && proj.files.length >= MAX_PROJECT_FILES) {
          return errResult(`Project already has the maximum ${MAX_PROJECT_FILES} file tabs.`);
        }
        const content =
          typeof args.content === "string"
            ? args.content
            : existing
              ? existing.content
              : defaultContentForNewFile(clean, proj.files);
        const newBytes = utf8ByteLength(content);
        const otherBytes = proj.files
          .filter((f) => f !== existing)
          .reduce((sum, f) => sum + utf8ByteLength(f.content), 0);
        if (otherBytes + newBytes > MAX_SOURCE_BYTES) {
          return errResult(
            `Writing ${clean} (${newBytes} B) would exceed the ${MAX_SOURCE_BYTES} B (256 KiB) total project limit.`
          );
        }
        if (existing) {
          existing.content = content;
          if (args.set_active !== false) proj.activeFile = existing.name;
        } else {
          proj.files.push({ name: clean, content });
          if (args.set_active !== false) proj.activeFile = clean;
        }
        proj.lang = langForFilename(proj.activeFile, proj.lang || "c");
        invalidateDebugSession();
        emitChange("write_file", { autoRun: false });
        return okResult({
          ok: true,
          project: proj.name,
          name: existing ? existing.name : clean,
          created: !existing,
          bytes: newBytes,
          total_bytes: projectTotalBytes(proj.files),
          max_bytes: MAX_SOURCE_BYTES,
          active_file: proj.activeFile,
          files: proj.files.map((f) => f.name),
        });
      }

      if (name === "playground_edit_file") {
        const existing = findFile(proj, args.name);
        if (!existing) {
          return errResult(`File "${args.name}" not found. Existing tabs: ${proj.files.map((f) => f.name).join(", ")}`);
        }
        const parsedEdits = Array.isArray(args.edits) ? args.edits : parseStructuredArg(args.edits);
        const oldBytes = utf8ByteLength(existing.content);
        const patched = applySurgicalEdits(existing.content, {
          old_text: args.old_text,
          new_text: args.new_text,
          edits: Array.isArray(parsedEdits) ? parsedEdits : undefined,
          replace_all: Boolean(args.replace_all),
          fileName: existing.name,
        });
        if (!patched.ok) return errResult(patched.error);
        const newBytes = utf8ByteLength(patched.content);
        const otherBytes = proj.files
          .filter((f) => f !== existing)
          .reduce((sum, f) => sum + utf8ByteLength(f.content), 0);
        if (otherBytes + newBytes > MAX_SOURCE_BYTES) {
          return errResult(
            `Editing ${existing.name} (${newBytes} B) would exceed the ${MAX_SOURCE_BYTES} B (256 KiB) total project limit.`
          );
        }
        existing.content = patched.content;
        if (args.set_active !== false) {
          proj.activeFile = existing.name;
          proj.lang = langForFilename(existing.name, proj.lang || "c");
        }
        invalidateDebugSession();
        emitChange("edit_file", { autoRun: false });
        return okResult({
          ok: true,
          project: proj.name,
          name: existing.name,
          edits_applied: patched.edits_applied,
          old_bytes: oldBytes,
          bytes: newBytes,
          delta_bytes: newBytes - oldBytes,
          total_bytes: projectTotalBytes(proj.files),
          max_bytes: MAX_SOURCE_BYTES,
          active_file: proj.activeFile,
        });
      }

      if (name === "playground_rename_file") {
        const existing = findFile(proj, args.old_name);
        if (!existing) {
          return errResult(`File "${args.old_name}" not found. Existing tabs: ${proj.files.map((f) => f.name).join(", ")}`);
        }
        const clean = sanitizeFilename(args.new_name);
        if (!clean) return errResult("Invalid new_name (use letters, digits, ., _, +, -, /).");
        if (proj.files.some((f) => f !== existing && f.name.toLowerCase() === clean.toLowerCase())) {
          return errResult(`File tab "${clean}" already exists in this project.`);
        }
        const prev = existing.name;
        existing.name = clean;
        store.breakpoints = store.breakpoints.map((b) => (b.file === prev ? { ...b, file: clean } : b));
        if (proj.activeFile === prev) {
          proj.activeFile = clean;
          proj.lang = langForFilename(clean, proj.lang || "c");
        }
        invalidateDebugSession();
        emitChange("rename_file", { autoRun: false });
        return okResult({
          ok: true,
          project: proj.name,
          old_name: prev,
          new_name: clean,
          active_file: proj.activeFile,
          files: proj.files.map((f) => f.name),
        });
      }

      if (name === "playground_delete_file") {
        if (proj.files.length <= 1) {
          return errResult("Cannot remove the last remaining file tab in the project.");
        }
        const found = findFile(proj, args.name);
        if (!found) return errResult(`File "${args.name}" not found.`);
        const idx = proj.files.indexOf(found);
        proj.files.splice(idx, 1);
        store.breakpoints = store.breakpoints.filter((b) => b.file !== found.name);
        if (proj.activeFile === found.name) {
          proj.activeFile = proj.files[Math.max(0, idx - 1)].name;
          proj.lang = langForFilename(proj.activeFile, proj.lang || "c");
        }
        invalidateDebugSession();
        emitChange("delete_file", { autoRun: false });
        return okResult({
          ok: true,
          project: proj.name,
          deleted: found.name,
          active_file: proj.activeFile,
          remaining_files: proj.files.map((f) => f.name),
        });
      }

      // --- Config & CLI ---
      if (name === "playground_set_config") {
        const nextTarget = args.target || proj.target;
        if (args.target && !Object.hasOwn(TARGET_META, args.target)) {
          return errResult(`Unknown target "${args.target}".`);
        }
        if (args.binary_kind) {
          if (!Object.hasOwn(BINARY_KINDS, args.binary_kind)) {
            return errResult(`Unknown binary_kind "${args.binary_kind}".`);
          }
          if (!isKindCompatible(args.binary_kind, nextTarget)) {
            return errResult(`Binary kind "${args.binary_kind}" is not compatible with target "${nextTarget}".`);
          }
        }
        if (args.mode && !EXEC_MODES.includes(args.mode)) {
          return errResult(`Unsupported mode "${args.mode}".`);
        }
        if (args.active_file) {
          const found = findFile(proj, args.active_file);
          if (!found) return errResult(`File "${args.active_file}" not found.`);
          proj.activeFile = found.name;
          proj.lang = langForFilename(found.name, proj.lang || "c");
        }
        if (args.target) {
          proj.target = args.target;
          if (!args.binary_kind && !isKindCompatible(proj.binaryKind, proj.target)) {
            proj.binaryKind = "exe";
          }
        }
        if (args.binary_kind) proj.binaryKind = args.binary_kind;
        if (typeof args.flags === "string") proj.flags = args.flags;
        if (args.mode) proj.mode = args.mode;
        if (typeof args.cli_bar_open === "boolean") store.cliOpen = args.cli_bar_open;
        invalidateDebugSession();
        emitChange("set_config", { autoRun: false });
        return okResult({
          ok: true,
          project: proj.name,
          target: proj.target,
          binary_kind: proj.binaryKind,
          flags: proj.flags,
          cli_bar_open: store.cliOpen,
          mode: proj.mode,
          active_file: proj.activeFile,
        });
      }

      if (name === "playground_update_cli") {
        const edited = applyCliEdit(proj.flags, {
          set: args.set,
          add: normalizeStringArray(args.add),
          remove: normalizeStringArray(args.remove),
          program_args: normalizeStringArray(args.program_args),
        });
        const overrides = extractCliConfigOverrides(edited.flags);
        let nextTarget = proj.target;
        let nextKind = proj.binaryKind;
        let nextMode = proj.mode;
        if (overrides.target && Object.hasOwn(TARGET_META, overrides.target)) {
          nextTarget = overrides.target;
          if (!isKindCompatible(nextKind, nextTarget)) nextKind = "exe";
        }
        if (overrides.binaryKind && Object.hasOwn(BINARY_KINDS, overrides.binaryKind) && isKindCompatible(overrides.binaryKind, nextTarget)) {
          nextKind = overrides.binaryKind;
        }
        if (overrides.mode && EXEC_MODES.includes(overrides.mode)) {
          nextMode = overrides.mode;
        }

        let validation = null;
        if (args.validate !== false) {
          validation = await validateCliFlagsInWasm(edited.flags, nextTarget);
          if (!validation.valid) {
            return errResult(`Invalid badc CLI flags: ${validation.error}`, {
              candidate_flags: edited.flags,
              diagnostics: validation.diagnostics,
            });
          }
        }

        proj.flags = edited.flags;
        proj.target = nextTarget;
        proj.binaryKind = nextKind;
        proj.mode = nextMode;
        if (typeof args.cli_bar_open === "boolean") store.cliOpen = args.cli_bar_open;
        invalidateDebugSession();
        emitChange("update_cli", { autoRun: false });
        return okResult({
          ok: true,
          project: proj.name,
          flags: proj.flags,
          tokens: edited.head,
          program_args: edited.program_args,
          cli_bar_open: store.cliOpen,
          target: proj.target,
          binary_kind: proj.binaryKind,
          mode: proj.mode,
          validated: Boolean(validation?.valid),
        });
      }

      if (name === "playground_cli_help") {
        const ref = queryCliReference({ topic: args.topic || "all", search: args.search || "" });
        let validation = null;
        if (typeof args.validate_flags === "string") {
          validation = await validateCliFlagsInWasm(args.validate_flags, args.target || proj.target);
        }
        return okResult({ ...ref, ...(validation ? { validation } : {}) });
      }

      if (name === "playground_explain_diagnostic") {
        const sel = String(args.selector || "").trim();
        if (!sel) return errResult("Provide a diagnostic code or name (e.g. 'B6010', 'unused-variable').");
        if (/\s/.test(sel)) return errResult("Diagnostic selector must be a single token without whitespace.");
        const res = await host.call(
          {
            type: "run",
            mode: "run",
            target: proj.target,
            binaryKind: "exe",
            flags: `--explain ${sel}`,
            source: "",
            activeFile: "main.c",
            files: [{ name: "main.c", content: "" }],
          },
          5000
        );
        const text = (res.meta?.stdout || "").trim();
        const unknown = !text || text.includes("unknown diagnostic");
        if (unknown) {
          return errResult(text || `Unknown diagnostic "${sel}".`);
        }
        return okResult({ ok: true, selector: sel, explanation: text }, text);
      }

      // --- Code Signing ---
      if (name === "playground_configure_signing") {
        const mode = String(args.mode || "status");
        if (mode === "status") {
          return okResult({ ok: true, ...getSigningSummary() });
        }
        if (mode === "off") {
          signing.mode = "off";
          if (args.clear_keys) {
            signing.selfSignedIdentity = null;
            signing.existingIdentity = null;
          }
          emitChange("configure_signing", { autoRun: false });
          return okResult({ ok: true, ...getSigningSummary() });
        }
        if (mode === "self-signed") {
          const nextCn =
            typeof args.common_name === "string" && args.common_name.trim()
              ? args.common_name.trim().slice(0, 64)
              : signing.cn;
          const needGen =
            Boolean(args.regenerate) || !signing.selfSignedIdentity || signing.selfSignedIdentity.cn !== nextCn;
          signing.cn = nextCn;
          signing.mode = "self-signed";
          if (needGen) {
            signing.selfSignedIdentity = await generateSelfSignedIdentity(nextCn);
          }
          emitChange("configure_signing", { autoRun: false });
          const out = {
            ok: true,
            ...getSigningSummary(),
            cert_pem: signing.selfSignedIdentity.certPem,
          };
          if (args.include_private_key_pem) {
            out.key_pem = signing.selfSignedIdentity.keyPem;
          }
          return okResult(out);
        }
        if (mode === "existing") {
          if (typeof args.cert_pem !== "string" || typeof args.key_pem !== "string") {
            return errResult("mode='existing' requires both 'cert_pem' and 'key_pem' PEM strings.");
          }
          const imported = await importPemIdentity(args.cert_pem, args.key_pem);
          signing.existingIdentity = imported;
          signing.mode = "existing";
          emitChange("configure_signing", { autoRun: false });
          return okResult({ ok: true, ...getSigningSummary() });
        }
        return errResult(`Unknown signing mode "${mode}".`);
      }

      // --- Compile / Run / Build ---
      if (name === "playground_compile_or_run") {
        const mode = args.mode || proj.mode || "run";
        if (!EXEC_MODES.includes(mode)) return errResult(`Unsupported mode "${mode}".`);
        proj.mode = mode;
        const out = await executeCompileOrRun({
          mode,
          target: proj.target,
          binaryKind: proj.binaryKind,
          flags: proj.flags,
          files: proj.files,
          activeFile: proj.activeFile,
          timeoutMs: args.timeout_ms,
          includeBinaryBase64: args.include_binary_base64,
          annotateLines: Boolean(args.annotate_lines),
          includeLineMap: args.include_line_map !== false,
          applySigning: mode === "build" && signing.mode !== "off",
          storeBuiltBinary: mode === "build",
        });
        store.lastResult = out;
        emitChange("compile_or_run", { autoRun: true });
        return okResult(out);
      }

      if (name === "playground_quick_run") {
        const mode = args.mode || "run";
        const target = args.target || "linux-x64";
        const binaryKind = args.binary_kind || "exe";
        const flags = typeof args.flags === "string" ? args.flags : "-O -Wall";
        if (!EXEC_MODES.includes(mode)) return errResult(`Unsupported mode "${mode}".`);
        if (!Object.hasOwn(TARGET_META, target)) return errResult(`Unknown target "${target}".`);
        if (!Object.hasOwn(BINARY_KINDS, binaryKind) || !isKindCompatible(binaryKind, target)) {
          return errResult(`Binary kind "${binaryKind}" is incompatible with target "${target}".`);
        }
        let files;
        if (Array.isArray(args.files) && args.files.length > 0) {
          if (args.files.length > MAX_PROJECT_FILES) return errResult(`Too many files (max ${MAX_PROJECT_FILES}).`);
          files = [];
          for (const f of args.files) {
            const clean = sanitizeFilename(f?.name);
            if (!clean) return errResult(`Invalid filename "${f?.name}".`);
            files.push({ name: clean, content: String(f?.content ?? "") });
          }
        } else if (typeof args.code === "string") {
          const clean = sanitizeFilename(args.filename || "main.c") || "main.c";
          files = [{ name: clean, content: args.code }];
        } else {
          return errResult("Provide either 'code' or a non-empty 'files' array.");
        }
        const out = await executeCompileOrRun({
          mode,
          target,
          binaryKind,
          flags,
          files,
          activeFile: files[0].name,
          timeoutMs: args.timeout_ms,
          includeBinaryBase64: args.include_binary_base64,
          annotateLines: Boolean(args.annotate_lines),
          includeLineMap: args.include_line_map !== false,
          applySigning: Boolean(args.sign) && mode === "build",
          storeBuiltBinary: false,
        });
        return okResult(out);
      }

      if (name === "playground_inspect_binary") {
        let bytes;
        let metaExtra = {};
        if (typeof args.binary_base64 === "string" && args.binary_base64.trim()) {
          bytes = new Uint8Array(Buffer.from(args.binary_base64.trim(), "base64"));
          metaExtra = { source: "binary_base64", sha256: createHash("sha256").update(bytes).digest("hex") };
        } else if (store.lastBuiltBinary?.bytes) {
          bytes = store.lastBuiltBinary.bytes;
          metaExtra = {
            source: "last_build",
            binary_name: store.lastBuiltBinary.name,
            target: store.lastBuiltBinary.target,
            binary_kind: store.lastBuiltBinary.binaryKind,
            sha256: store.lastBuiltBinary.sha256,
          };
        } else {
          return errResult(
            "No binary available to inspect. Run playground_compile_or_run(mode='build') first or pass binary_base64."
          );
        }
        const report = inspectBinary(bytes);
        if (!report.ok) return errResult(report.error || "Failed to inspect binary");
        return okResult({ ...metaExtra, ...report });
      }

      if (name === "playground_probe_target") {
        const target = args.target || proj.target || "linux-x64";
        if (!Object.hasOwn(TARGET_META, target)) return errResult(`Unknown target "${target}".`);
        const flags = typeof args.flags === "string" ? args.flags : proj.flags || "-O";
        const sanitizeHdr = (h) => String(h || "").trim().replace(/[\r\n<>"]/g, "");
        const sanitizeIdent = (id) => String(id || "").trim().replace(/[^A-Za-z0-9_]/g, "");

        const withHeaders = (normalizeStringArray(args.with_headers) || []).map(sanitizeHdr).filter(Boolean).slice(0, 8);
        const extraMacros = (normalizeStringArray(args.check_macros) || []).map(sanitizeIdent).filter(Boolean).slice(0, 24);
        const macroNames = [...new Set([...DEFAULT_PROBE_MACROS, ...extraMacros])];

        const probeLines = [
          "#define _BADC_P_STR(x) #x",
          "#define _BADC_P_EXP(x) _BADC_P_STR(x)",
          ...withHeaders.map((h) => `#include <${h}>`),
          ...macroNames.flatMap((m) => [
            `#ifdef ${m}`,
            `__BADC_PROBE__ "${m}" = _BADC_P_EXP(${m})`,
            "#endif",
          ]),
          "int _badc_probe_sentinel;",
        ];
        const probeSrc = probeLines.join("\n") + "\n";
        const ppRes = await host.call(
          {
            type: "run",
            mode: "pp",
            target,
            binaryKind: "exe",
            flags,
            source: probeSrc,
            activeFile: "probe.c",
            files: [{ name: "probe.c", content: probeSrc }],
          },
          6000
        );
        const meta = ppRes.meta || {};
        if (!meta.ok) {
          return errResult(`Target probe failed: ${meta.error || "preprocess error"}`, {
            target,
            flags,
            diagnostics: meta.diagnostics || [],
          });
        }

        const macros = {};
        for (const line of String(meta.pp || "").split("\n")) {
          const m = line.match(/__BADC_PROBE__\s+"([A-Za-z0-9_]+)"\s*=\s*"([\s\S]*)"\s*$/);
          if (m) macros[m[1]] = m[2];
        }

        const checkHeaders = (normalizeStringArray(args.check_headers) || []).map(sanitizeHdr).filter(Boolean).slice(0, 12);
        const targetCatalog = headersForTarget(target);
        const allCatalogSet = new Set(Object.values(targetCatalog).flatMap((v) => (Array.isArray(v) ? v : [])));
        const headerResults = [];
        for (const hdr of checkHeaders) {
          const hSrc = `#include <${hdr}>\nint _badc_hdr_ok;\n`;
          const hRes = await host.call(
            {
              type: "run",
              mode: "pp",
              target,
              binaryKind: "exe",
              flags,
              source: hSrc,
              activeFile: "hdr_probe.c",
              files: [{ name: "hdr_probe.c", content: hSrc }],
            },
            4000
          );
          const hm = hRes.meta || {};
          headerResults.push({
            header: hdr,
            available: Boolean(hm.ok),
            in_embedded_catalog: allCatalogSet.has(hdr),
            ...(hm.ok ? {} : { error: hm.error || "include failed" }),
          });
        }

        return okResult({
          ok: true,
          target,
          target_meta: TARGET_META[target],
          flags,
          macros,
          ...(headerResults.length ? { checked_headers: headerResults } : {}),
          ...(args.include_header_catalog ? { header_catalog: targetCatalog } : { header_count: allCatalogSet.size }),
        });
      }

      if (name === "playground_load_starter") {
        const target = args.target || proj.target || "linux-x64";
        if (!Object.hasOwn(TARGET_META, target)) return errResult(`Unknown target "${target}".`);
        const lang = args.language || "c";
        let kind = args.binary_kind || (lang === "c" ? proj.binaryKind : lang === "asm" ? "obj" : "exe");
        if (!Object.hasOwn(BINARY_KINDS, kind)) return errResult(`Unknown binary_kind "${kind}".`);
        if (!isKindCompatible(kind, target)) {
          if (args.binary_kind) {
            return errResult(`Binary kind "${kind}" is incompatible with target "${target}".`);
          }
          kind = "exe";
        }

        if (!Object.hasOwn(LANGUAGES, lang)) {
          return errResult(`Unsupported language "${lang}".`);
        }
        const activeFile = lang === "c" ? "main.c" : lang === "asm" ? "main.s" : defaultFilenameForLang(lang);
        const files = [{ name: activeFile, content: getStarterSourceForLang(lang, kind, target) }];

        const mode = lang === "asm" || kind !== "exe" ? "build" : "run";
        let dest = proj;
        if (args.create_project) {
          if (store.projects.length >= MAX_PROJECTS) {
            return errResult(`Maximum of ${MAX_PROJECTS} projects reached.`);
          }
          dest = makeDefaultProject({
            name: uniqueProjectName(args.project_name || `${lang}-${target}-${kind}`),
            files,
            activeFile,
            target,
            binaryKind: kind,
            flags: "-O -Wall",
            mode,
            lang,
          });
          store.projects.unshift(dest);
          store.activeProjectId = dest.id;
        } else {
          dest.files = files;
          dest.activeFile = activeFile;
          dest.target = target;
          dest.binaryKind = kind;
          dest.flags = "-O -Wall";
          dest.mode = mode;
          dest.lang = lang;
        }
        invalidateDebugSession({ clearBreakpoints: true, clearBinary: true });
        store.lastResult = null;
        emitChange("load_starter", { autoRun: false });
        return okResult({
          ok: true,
          project: { id: dest.id, name: dest.name },
          target: dest.target,
          binary_kind: dest.binaryKind,
          language: lang,
          mode: dest.mode,
          active_file: dest.activeFile,
          files: dest.files.map((f) => ({ name: f.name, bytes: utf8ByteLength(f.content) })),
        });
      }

      if (name === "playground_set_ui") {
        if (args.theme !== undefined) {
          if (!UI_THEMES.includes(args.theme)) return errResult(`Unknown theme "${args.theme}".`);
          store.ui.theme = args.theme;
        }
        if (args.ui_scale !== undefined) {
          if (!UI_SCALES.includes(String(args.ui_scale))) return errResult(`Unsupported ui_scale "${args.ui_scale}".`);
          store.ui.uiScale = String(args.ui_scale);
        }
        if (args.editor_font_size !== undefined) {
          if (!EDITOR_FONT_SIZES.includes(String(args.editor_font_size))) {
            return errResult(`Unsupported editor_font_size "${args.editor_font_size}".`);
          }
          store.ui.editorFontSize = String(args.editor_font_size);
        }
        if (args.run_timeout_sec !== undefined) {
          const secs = Number(args.run_timeout_sec);
          if (!Number.isInteger(secs) || secs < 1 || secs > MAX_TIMEOUT_SEC) {
            return errResult(`Unsupported run_timeout_sec "${args.run_timeout_sec}" (must be integer 1..${MAX_TIMEOUT_SEC}).`);
          }
          store.ui.runTimeoutSec = secs;
        }
        if (typeof args.ai_open === "boolean") {
          store.ui.aiOpen = args.ai_open;
        }
        emitChange("set_ui", { autoRun: false });
        return okResult({
          ok: true,
          ui: { ...store.ui },
          live_browsers: liveBrowserCount,
        });
      }

      // --- Debugger ---
      if (name === "playground_debug_get_state") {
        const snap = store.lastDebugSnapshot;
        return okResult({
          ok: true,
          debug_active: store.debugActive,
          status: snap?.status || "idle",
          reason: snap?.reason || null,
          location: snap?.location || null,
          steps: snap?.steps ?? 0,
          exit_code: snap?.exit_code ?? null,
          error: snap?.error || null,
          breakpoints: snap?.breakpoints || store.breakpoints,
          frames: snap?.frames || [],
          variables: snap?.variables || null,
          stdout: snap?.stdout || "",
          stderr: snap?.stderr || "",
        });
      }

      const runMcpDebugLoop = async ({ cmd, condition, maxHits, count, timeoutMs, initialRes = null }) => {
        const totalBudgetMs = effectiveTimeoutMs(timeoutMs);
        const deadline = Date.now() + totalBudgetMs;
        let accStdout = initialRes?.stdout || "";
        let accStderr = initialRes?.stderr || "";
        const callStep = async () => {
          const rem = deadline - Date.now();
          if (rem <= 0) {
            invalidateDebugSession();
            throw new Error(`Debug loop timed out after ${(totalBudgetMs / 1000).toFixed(1)}s.`);
          }
          const stepRes = await host.call({ type: "debug_cmd", cmd }, rem);
          accStdout += stepRes.stdout || "";
          accStderr += stepRes.stderr || "";
          return stepRes;
        };

        if (condition) {
          let hits = initialRes ? 1 : 0;
          let res = initialRes;
          let condMeta = {};
          while (true) {
            if (!res) {
              res = await callStep();
              hits++;
            }
            if (!res.ok || res.status !== "paused") {
              condMeta = {
                condition,
                condition_matched: false,
                hits,
                note: `Program ${res.status || "failed"} before condition "${condition}" matched.`,
              };
              break;
            }
            const ev = evaluateDebugCondition(condition, { ...res, hits });
            if (!ev.ok) {
              const merged = { ...res, stdout: accStdout, stderr: accStderr };
              store.debugActive = true;
              store.lastDebugSnapshot = merged;
              return { error: errResult(ev.error, { condition, hits }) };
            }
            if (ev.matched) {
              condMeta = { condition, condition_matched: true, hits };
              break;
            }
            if (hits >= maxHits) {
              condMeta = {
                condition,
                condition_matched: false,
                hits,
                note: `Condition "${condition}" did not match within ${maxHits} ${initialRes ? "hits" : "steps"}.`,
              };
              break;
            }
            res = null;
          }
          return { res: { ...res, stdout: accStdout, stderr: accStderr }, extra: condMeta };
        }

        let res = initialRes;
        let doneCount = 0;
        for (let k = 0; k < count; k++) {
          res = await callStep();
          doneCount++;
          if (!res.ok || res.status !== "paused") break;
        }
        return {
          res: count > 1 ? { ...res, stdout: accStdout, stderr: accStderr } : res,
          extra: count > 1 ? { hits: doneCount } : {},
        };
      };

      if (name === "playground_debug_start") {
        const err = validateCompilable(proj.files);
        if (err) return errResult(err);
        let bps = store.breakpoints;
        let resolvedFunctions = [];
        if (args.breakpoints !== undefined) {
          const resolved = resolveBreakpointSpecs(proj.files, args.breakpoints, proj.activeFile);
          if (resolved.errors.length && !resolved.breakpoints.length) {
            return errResult(resolved.errors.join(" "));
          }
          bps = resolved.breakpoints;
          resolvedFunctions = resolved.resolved_functions;
          store.breakpoints = bps;
        }
        const startAction =
          args.start_action === "pause" || args.start_action === "continue"
            ? args.start_action
            : bps.length > 0
              ? "continue"
              : "pause";
        let res = await host.call(
          {
            type: "debug_start",
            target: proj.target,
            flags: proj.flags,
            files: proj.files,
            startAction,
            breakpoints: bps,
          },
          effectiveTimeoutMs(args.timeout_ms)
        );
        const cond = typeof args.condition === "string" ? args.condition.trim() : "";
        let condMeta = {};
        if (cond && res.ok && res.status === "paused") {
          const looped = await runMcpDebugLoop({
            cmd: { op: "continue" },
            condition: cond,
            maxHits: Math.max(1, Math.min(2000, Number(args.max_hits) || 500)),
            count: 1,
            timeoutMs: args.timeout_ms,
            initialRes: res,
          });
          if (looped.error) return looped.error;
          res = looped.res;
          condMeta = looped.extra;
        }
        const srcCtx = formatSourceContext(proj.files, res.location, 2) || null;
        const finalRes = {
          ...res,
          ...(srcCtx ? { source_context: srcCtx } : {}),
          ...condMeta,
          ...(resolvedFunctions.length ? { resolved_functions: resolvedFunctions } : {}),
        };
        store.debugActive = Boolean(res.ok && (res.status === "paused" || res.status === "yielded"));
        store.lastDebugSnapshot = finalRes;
        emitChange("debug_start", { autoRun: false });
        return okResult(finalRes);
      }

      if (name === "playground_debug_step") {
        const op = String(args.op || "");
        if (!["continue", "step_over", "step_into", "step_out", "set_breakpoints", "frame_vars", "expand", "stop"].includes(op)) {
          return errResult(`Unknown debug op "${op}".`);
        }
        const cmd = { op };
        let resolvedFunctions = [];
        if (op === "set_breakpoints") {
          const resolved = resolveBreakpointSpecs(proj.files, args.breakpoints ?? [], proj.activeFile);
          if (resolved.errors.length && !resolved.breakpoints.length) {
            return errResult(resolved.errors.join(" "));
          }
          cmd.breakpoints = resolved.breakpoints;
          resolvedFunctions = resolved.resolved_functions;
          store.breakpoints = resolved.breakpoints;
        }
        if (op === "frame_vars") cmd.frameIndex = Number(args.frame_index) || 0;
        if (op === "expand") cmd.expand = parseStructuredArg(args.expand) || {};

        const isStepOp = ["continue", "step_over", "step_into", "step_out"].includes(op);
        const cond = isStepOp && typeof args.condition === "string" ? args.condition.trim() : "";
        const repeat = isStepOp && !cond ? Math.max(1, Math.min(500, Number(args.count) || 1)) : 1;

        let res;
        let extra = {};
        if (isStepOp && (cond || repeat > 1)) {
          const looped = await runMcpDebugLoop({
            cmd,
            condition: cond,
            maxHits: Math.max(1, Math.min(2000, Number(args.max_hits) || 500)),
            count: repeat,
            timeoutMs: args.timeout_ms,
          });
          if (looped.error) return looped.error;
          res = looped.res;
          extra = looped.extra;
        } else {
          res = await host.call({ type: "debug_cmd", cmd }, effectiveTimeoutMs(args.timeout_ms));
        }

        if (op === "stop" || res.status === "exited" || res.status === "faulted" || (!res.ok && isStepOp)) {
          store.debugActive = false;
        } else if (res.status === "paused" || res.status === "yielded") {
          store.debugActive = true;
        }
        const srcCtx = res.location ? formatSourceContext(proj.files, res.location, 2) || null : null;
        const finalRes = {
          ...res,
          ...(srcCtx ? { source_context: srcCtx } : {}),
          ...extra,
          ...(resolvedFunctions.length ? { resolved_functions: resolvedFunctions } : {}),
        };
        if (op === "frame_vars") {
          if (res.ok && store.lastDebugSnapshot) {
            store.lastDebugSnapshot = { ...store.lastDebugSnapshot, variables: res.variables || null };
          }
        } else if (op === "set_breakpoints") {
          if (res.ok && store.lastDebugSnapshot) {
            store.lastDebugSnapshot = {
              ...store.lastDebugSnapshot,
              breakpoints: res.breakpoints || store.breakpoints,
            };
          }
        } else if (op !== "expand") {
          store.lastDebugSnapshot = finalRes;
        }
        if (op === "set_breakpoints") {
          emitChange("debug_breakpoints", { autoRun: false });
        }
        return okResult(finalRes);
      }

      // --- Share Links ---
      if (name === "playground_share_url") {
        const hash = await encodeShareHash({
          files: proj.files,
          activeFile: proj.activeFile,
          target: proj.target,
          binaryKind: proj.binaryKind,
          flags: proj.flags,
          mode: proj.mode,
          lang: langForFilename(proj.activeFile, "c"),
          projectName: args.project_name || proj.name,
        });
        const base = String(args.base_url || baseUrl || "").trim();
        const url = base ? `${base.replace(/#.*$/, "")}${hash}` : null;
        return okResult({ ok: true, hash, url });
      }

      if (name === "playground_load_share_url") {
        const raw = String(args.url_or_hash || "").trim();
        const hashIdx = raw.indexOf("#");
        const hash = hashIdx >= 0 ? raw.slice(hashIdx) : raw;
        const decoded = await decodeShareHash(hash);
        if (!decoded) return errResult("Input does not contain a valid #v1z=... or #v1u=... share hash.");
        if (!decoded.ok) return errResult(decoded.reason || "Failed to decode share link.");
        const st = decoded.state;
        let dest = proj;
        if (args.create_project) {
          if (store.projects.length >= MAX_PROJECTS) {
            return errResult(`Maximum of ${MAX_PROJECTS} projects reached.`);
          }
          const activeFile = st.activeFile || st.files[0].name;
          dest = makeDefaultProject({
            name: uniqueProjectName(st.projectName || "Shared Project"),
            files: st.files.map((f) => ({ name: f.name, content: f.content })),
            activeFile,
            target: st.target || "linux-x64",
            binaryKind: st.binaryKind || "exe",
            flags: st.flags ?? "-O -Wall",
            mode: normalizeProjectMode(st.mode),
            lang: langForFilename(activeFile, st.lang || "c"),
          });
          store.projects.unshift(dest);
          store.activeProjectId = dest.id;
        } else {
          dest.files = st.files.map((f) => ({ name: f.name, content: f.content }));
          dest.activeFile = st.activeFile || dest.files[0].name;
          dest.target = st.target || "linux-x64";
          dest.binaryKind = st.binaryKind || "exe";
          dest.flags = st.flags ?? "-O -Wall";
          dest.mode = normalizeProjectMode(st.mode);
          dest.lang = langForFilename(dest.activeFile, st.lang || "c");
        }
        invalidateDebugSession({ clearBreakpoints: true, clearBinary: true });
        store.lastResult = null;
        emitChange("load_share_url", { autoRun: false });
        return okResult({
          ok: true,
          project: { id: dest.id, name: dest.name },
          project_name: st.projectName || dest.name,
          target: dest.target,
          binary_kind: dest.binaryKind,
          flags: dest.flags,
          mode: dest.mode,
          active_file: dest.activeFile,
          files: dest.files.map((f) => ({ name: f.name, bytes: utf8ByteLength(f.content) })),
        });
      }

      return errResult(`Unknown tool "${name}".`);
    } catch (err) {
      if (name === "playground_debug_start" || name === "playground_debug_step") {
        invalidateDebugSession();
      }
      return errResult(err?.message || String(err));
    }
  }

  async function readResource(uri) {
    if (uri === "playground://state") {
      return {
        contents: [{ uri, mimeType: "application/json", text: JSON.stringify(await buildStateSummary(), null, 2) }],
      };
    }
    if (uri === "playground://projects") {
      return {
        contents: [{ uri, mimeType: "application/json", text: JSON.stringify(listProjectsSummary(), null, 2) }],
      };
    }
    if (uri === "playground://cli") {
      return {
        contents: [{ uri, mimeType: "application/json", text: JSON.stringify(queryCliReference(), null, 2) }],
      };
    }
    if (uri === "playground://signing") {
      return {
        contents: [{ uri, mimeType: "application/json", text: JSON.stringify(getSigningSummary(), null, 2) }],
      };
    }
    if (uri === "playground://examples") {
      return {
        contents: [{ uri, mimeType: "application/json", text: JSON.stringify(listExamplesCatalog(), null, 2) }],
      };
    }
    if (uri === "playground://capabilities") {
      const caps = {
        languages: Object.entries(LANGUAGES).map(([id, meta]) => ({ id, label: meta.label })),
        targets: TARGET_META,
        binary_kinds: BINARY_KINDS,
        signable_binary_kinds: [...SIGNABLE_BINARY_KINDS],
        modes: EXEC_MODES,
        ui_themes: UI_THEMES,
        ui_scales: UI_SCALES,
        editor_font_sizes: EDITOR_FONT_SIZES,
        max_projects: MAX_PROJECTS,
        max_project_files: MAX_PROJECT_FILES,
        max_source_bytes: MAX_SOURCE_BYTES,
        max_source_kib: MAX_SOURCE_BYTES / 1024,
        default_timeout_ms: DEFAULT_TIMEOUT_MS,
        default_timeout_sec: DEFAULT_TIMEOUT_SEC,
        max_timeout_ms: MAX_TIMEOUT_MS,
        max_timeout_sec: MAX_TIMEOUT_SEC,
      };
      return {
        contents: [{ uri, mimeType: "application/json", text: JSON.stringify(caps, null, 2) }],
      };
    }
    if (uri === "playground://headers") {
      return {
        contents: [
          {
            uri,
            mimeType: "application/json",
            text: JSON.stringify(
              {
                groups: EMBEDDED_HEADERS,
                by_target: Object.fromEntries(TARGET_LIST.map((t) => [t, headersForTarget(t)])),
              },
              null,
              2
            ),
          },
        ],
      };
    }
    if (uri === "playground://benchmarks") {
      return {
        contents: [
          {
            uri,
            mimeType: "application/json",
            text: JSON.stringify({ count: BENCHMARK_TASKS.length, tasks: BENCHMARK_TASKS }, null, 2),
          },
        ],
      };
    }
    if (uri.startsWith("playground://file/")) {
      const reqName = decodeURIComponent(uri.slice("playground://file/".length));
      const found = findFile(activeProject(), reqName);
      if (!found) {
        const err = new Error(`Active project file "${reqName}" not found`);
        err.code = -32002;
        throw err;
      }
      return { contents: [{ uri, mimeType: "text/plain", text: found.content }] };
    }
    const err = new Error(`Unknown resource URI "${uri}"`);
    err.code = -32002;
    throw err;
  }

  function getPrompt(name, args = {}) {
    if (name === "debug_current_project") {
      const extra = args.symptom ? ` Reported symptom: ${args.symptom}` : "";
      return {
        description: "Debug the active playground project using badc's interactive SSA debugger.",
        messages: [
          {
            role: "user",
            content: {
              type: "text",
              text:
                "Inspect the active project with `playground_get_state` and `playground_read_file`, " +
                "then call `playground_debug_start` with breakpoints on suspicious lines. Use `playground_debug_step` " +
                "(step_over/step_into/frame_vars/expand) to inspect variables, fix the bug with `playground_write_file`, " +
                "and verify with `playground_compile_or_run`." +
                extra,
            },
          },
        ],
      };
    }
    if (name === "port_to_target") {
      const target = args.target || "windows-x64";
      const kindClause = args.binary_kind ? ` and binary_kind '${args.binary_kind}'` : "";
      return {
        description: `Port the current playground code to ${target}.`,
        messages: [
          {
            role: "user",
            content: {
              type: "text",
              text:
                `Read the active project, switch target to '${target}'${kindClause} via \`playground_set_config\` ` +
                `or \`playground_update_cli\`, adapt platform headers/pragmas via \`playground_write_file\`, and verify a clean ` +
                `build with \`playground_compile_or_run(mode='build')\`.`,
            },
          },
        ],
      };
    }
    if (name === "explain_generated_asm") {
      return {
        description: "Inspect and explain the optimized assembly emitted by badc.",
        messages: [
          {
            role: "user",
            content: {
              type: "text",
              text:
                "Read the active project files, ensure `-O` is enabled with `playground_update_cli(add=['-O'])`, run " +
                "`playground_compile_or_run(mode='asm')`, and explain the generated instructions, calling convention, and register allocation.",
            },
          },
        ],
      };
    }
    if (name === "build_signed_binary") {
      const target = args.target || "windows-x64";
      const cn = args.common_name || "badc Playground Code Signing";
      return {
        description: `Build a cryptographically signed ${target} binary.`,
        messages: [
          {
            role: "user",
            content: {
              type: "text",
              text:
                `Set target to '${target}' via \`playground_set_config\`, enable self-signed signing with ` +
                `\`playground_configure_signing(mode='self-signed', common_name='${cn}')\`, run ` +
                `\`playground_compile_or_run(mode='build')\`, and verify the binary structure & signature via \`playground_inspect_binary\`.`,
            },
          },
        ],
      };
    }
    if (name === "run_benchmark_task") {
      const task = BENCHMARK_TASKS.find((t) => t.id === args.task_id) || BENCHMARK_TASKS[0];
      return {
        description: `Run deterministic badc benchmark task: ${task.title}`,
        messages: [
          {
            role: "user",
            content: {
              type: "text",
              text:
                `Benchmark task [${task.id}] (${task.difficulty}): ${task.title}\n` +
                `Target: ${task.target}, Binary kind: ${task.binary_kind}, Flags: ${task.flags}\n\n` +
                `Goal: ${task.prompt}\n\n` +
                `Objective verification criteria:\n` +
                task.verification.map((v) => `- ${v}`).join("\n") +
                `\n\nRead \`playground://benchmarks\` for any starter files, prefer \`playground_edit_file\` for targeted changes, and prove every criterion using badc's MCP tools.`,
            },
          },
        ],
      };
    }
    const err = new Error(`Unknown prompt "${name}"`);
    err.code = -32602;
    throw err;
  }

  async function handleJsonRpc(msg) {
    if (!msg || typeof msg !== "object" || msg.jsonrpc !== "2.0" || typeof msg.method !== "string") {
      return {
        jsonrpc: "2.0",
        id: msg?.id ?? null,
        error: { code: -32600, message: "Invalid JSON-RPC 2.0 request" },
      };
    }

    const isNotification = !Object.hasOwn(msg, "id") || msg.id === undefined;
    const { id, method, params = {} } = msg;

    if (method === "notifications/initialized" || method === "notifications/cancelled") {
      return null;
    }

    try {
      let result;
      if (method === "initialize") {
        const requested = params?.protocolVersion;
        const protocolVersion = SUPPORTED_PROTOCOL_VERSIONS.includes(requested)
          ? requested
          : SUPPORTED_PROTOCOL_VERSIONS[0];
        result = {
          protocolVersion,
          capabilities: {
            tools: { listChanged: false },
            resources: { subscribe: false, listChanged: false },
            prompts: { listChanged: false },
          },
          serverInfo: SERVER_INFO,
          instructions:
            "Use the badc playground MCP tools to manage named multi-file projects and file tabs (up to 256 KiB / 262,144 UTF-8 bytes total across all tabs, default execution timeout 20 s / 20000 ms, configurable up to 120 s via `timeout_ms` or `playground_set_ui`), load clean starters (`playground_load_starter`), " +
            "probe target ABI macros & bundled headers (`playground_probe_target` / `playground://headers`), edit & validate badc CLI flags " +
            "(`playground_cli_help` / `playground_explain_diagnostic`), prefer `playground_edit_file` over `playground_write_file` for targeted edits, " +
            "configure Mach-O CMS or PE32+ Authenticode signing, compile/run/inspect source-mapped asm & SSA (`annotate_lines=true`), " +
            "build & structurally inspect ELF64/Mach-O/PE32+ binaries (`playground_inspect_binary` for imports, SEH .pdata, signatures), " +
            "debug interactively with the SSA debugger, control live UI themes/scale/timeout (`playground_set_ui`), and run benchmarks from `playground://benchmarks`.",
        };
      } else if (method === "ping") {
        result = {};
      } else if (method === "tools/list") {
        result = { tools: MCP_TOOLS };
      } else if (method === "tools/call") {
        if (!params || typeof params.name !== "string") {
          return { jsonrpc: "2.0", id, error: { code: -32602, message: "Missing tool name" } };
        }
        result = await callTool(params.name, params.arguments || {});
      } else if (method === "resources/list") {
        result = { resources: MCP_RESOURCES };
      } else if (method === "resources/templates/list") {
        result = { resourceTemplates: MCP_RESOURCE_TEMPLATES };
      } else if (method === "resources/read") {
        if (!params || typeof params.uri !== "string") {
          return { jsonrpc: "2.0", id, error: { code: -32602, message: "Missing resource uri" } };
        }
        result = await readResource(params.uri);
      } else if (method === "prompts/list") {
        result = { prompts: MCP_PROMPTS };
      } else if (method === "prompts/get") {
        if (!params || typeof params.name !== "string") {
          return { jsonrpc: "2.0", id, error: { code: -32602, message: "Missing prompt name" } };
        }
        result = getPrompt(params.name, params.arguments || {});
      } else {
        if (isNotification) return null;
        return { jsonrpc: "2.0", id, error: { code: -32601, message: `Method not found: ${method}` } };
      }

      if (isNotification) return null;
      return { jsonrpc: "2.0", id, result };
    } catch (err) {
      if (isNotification) return null;
      return {
        jsonrpc: "2.0",
        id,
        error: {
          code: typeof err?.code === "number" ? err.code : -32603,
          message: err?.message || String(err),
        },
      };
    }
  }

  return {
    handleJsonRpc,
    callTool,
    getPublicSnapshot,
    applyExternalState,
    setLiveBrowserCount: (n) => {
      liveBrowserCount = Math.max(0, Number(n) || 0);
    },
    setBaseUrl: (u) => {
      baseUrl = u;
    },
    close: () => host.close(),
  };
}
