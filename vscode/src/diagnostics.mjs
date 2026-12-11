// Live badc compiler diagnostics (Problems panel) and `--explain` quick-fixes.
import { existsSync } from "node:fs";
import path from "node:path";
import {
  collectDirtyBuffers,
  composeFlags,
  getDocumentBadcLang,
  isSupportedDocument,
  prependCompilerFlags,
  readSettings,
  resolvePathList,
  workspaceRootForUri,
} from "./config.mjs";
import { collectProject } from "./projectCollector.mjs";

export const EXPLAIN_SCHEME = "badc-explain";

export function toVscodeSeverity(vscode, severityWord) {
  switch (severityWord) {
    case "error":
      return vscode.DiagnosticSeverity.Error;
    case "warning":
      return vscode.DiagnosticSeverity.Warning;
    case "note":
      return vscode.DiagnosticSeverity.Information;
    default:
      return vscode.DiagnosticSeverity.Warning;
  }
}

export class BadcDiagnosticsManager {
  constructor({ vscode, wasmClient, getSessionState }) {
    this.vscode = vscode;
    this.wasmClient = wasmClient;
    this.getSessionState = getSessionState;
    this.collection = vscode.languages.createDiagnosticCollection("badc");
    this.timers = new Map();
    this.checkSerial = 0;
  }

  scheduleCheck(doc, delayMs = 400) {
    if (!isSupportedDocument(doc)) return;
    const settings = readSettings(this.vscode);
    if (settings.diagnosticsMode === "off") return;
    const key = doc.uri.toString();
    if (this.timers.has(key)) clearTimeout(this.timers.get(key));
    if (delayMs <= 0) {
      this.timers.delete(key);
      this.checkDocument(doc);
      return;
    }
    this.timers.set(
      key,
      setTimeout(() => {
        this.timers.delete(key);
        this.checkDocument(doc);
      }, delayMs)
    );
  }

  async checkDocument(doc) {
    if (!isSupportedDocument(doc)) return [];
    const settings = readSettings(this.vscode);
    if (settings.diagnosticsMode === "off") return [];

    const serial = ++this.checkSerial;
    const session = this.getSessionState();
    const target = session.target || settings.target;
    const optimize = session.optimize !== undefined ? session.optimize : settings.optimize;
    const lang = getDocumentBadcLang(doc);
    const wsRoot = workspaceRootForUri(this.vscode, doc.uri);
    const baseDir = doc.uri.scheme === "file" ? path.dirname(doc.uri.fsPath) : wsRoot;
    const includePaths = resolvePathList(settings.includePaths, { workspaceRoot: wsRoot, baseDir });

    const project = collectProject({
      activeFilePath: doc.uri.scheme === "file" ? doc.uri.fsPath : null,
      activeContent: doc.getText(),
      activeLanguage: lang,
      workspaceRoot: wsRoot,
      scope: settings.projectScope,
      includePaths,
      dirtyBuffers: collectDirtyBuffers(this.vscode),
      maxFiles: settings.maxProjectFiles,
      maxBytes: settings.maxSourceKiB * 1024,
    });
    const flags = prependCompilerFlags(composeFlags(settings.flags, optimize), {
      virtualIncludeDirs: project.virtualIncludeDirs,
    });

    try {
      const res = await this.wasmClient.run({
        mode: "check",
        target,
        flags,
        binaryKind: "exe",
        files: project.files,
        activeFile: project.activeFile,
        timeoutMs: 10000,
      });
      if (serial !== this.checkSerial) return [];
      const diags = res.meta.diagnostics || [];
      this.applyDiagnostics(project, diags, doc.uri);
      return diags;
    } catch {
      return [];
    }
  }

  applyDiagnostics(project, rawDiagnostics, fallbackUri) {
    const byUri = new Map();
    const ensureBucket = (uri) => {
      const key = uri.toString();
      if (!byUri.has(key)) byUri.set(key, { uri, list: [] });
      return byUri.get(key).list;
    };

    // Clear previous diagnostics for all project files so fixed errors disappear.
    if (fallbackUri) ensureBucket(fallbackUri);
    for (const fsPath of project.virtualToFs.values()) {
      ensureBucket(this.vscode.Uri.file(fsPath));
    }

    for (const d of rawDiagnostics || []) {
      let uri = fallbackUri;
      if (d.file) {
        const mapped = project.virtualToFs.get(d.file);
        if (mapped) {
          uri = this.vscode.Uri.file(mapped);
        } else {
          const cand = path.resolve(project.baseDir, d.file);
          if (existsSync(cand)) uri = this.vscode.Uri.file(cand);
        }
      }
      if (!uri) continue;

      const lineIdx = Math.max(0, (Number(d.line) || 1) - 1);
      let endCol = 1000;
      const openDoc = (this.vscode.workspace.textDocuments || []).find(
        (td) => td.uri.toString() === uri.toString()
      );
      if (openDoc && lineIdx < openDoc.lineCount) {
        endCol = openDoc.lineAt(lineIdx).text.length;
      }
      const range = new this.vscode.Range(lineIdx, 0, lineIdx, Math.max(1, endCol));
      const diag = new this.vscode.Diagnostic(
        range,
        d.text || d.rendered || "badc diagnostic",
        toVscodeSeverity(this.vscode, d.severity)
      );
      diag.source = "badc";
      if (d.code && d.name) {
        diag.code = `${d.code} (${d.name})`;
      } else if (d.code || d.name) {
        diag.code = d.code || d.name;
      }
      ensureBucket(uri).push(diag);
    }

    for (const { uri, list } of byUri.values()) {
      this.collection.set(uri, list);
    }
  }

  clearUri(uri) {
    if (uri) this.collection.delete(uri);
  }

  clearAll() {
    this.collection.clear();
  }

  dispose() {
    for (const t of this.timers.values()) clearTimeout(t);
    this.timers.clear();
    this.collection.dispose();
  }
}

export function extractSelectorFromDiagnostic(diag) {
  if (!diag || diag.source !== "badc") return null;
  const raw = typeof diag.code === "object" && diag.code !== null ? String(diag.code.value || "") : String(diag.code || "");
  const codeMatch = /\b(B\d{4})\b/.exec(raw);
  if (codeMatch) return codeMatch[1];
  const nameMatch = /^([a-z0-9-]+)$/.exec(raw.trim());
  if (nameMatch) return nameMatch[1];
  return null;
}

export class BadcExplainCodeActionProvider {
  constructor(vscode) {
    this.vscode = vscode;
  }

  provideCodeActions(_document, _range, context) {
    const actions = [];
    const seen = new Set();
    for (const diag of context?.diagnostics || []) {
      const sel = extractSelectorFromDiagnostic(diag);
      if (!sel || seen.has(sel)) continue;
      seen.add(sel);
      const action = new this.vscode.CodeAction(
        `Explain badc diagnostic ${sel}`,
        this.vscode.CodeActionKind.QuickFix
      );
      action.diagnostics = [diag];
      action.command = {
        command: "badc.explainDiagnostic",
        title: `Explain badc diagnostic ${sel}`,
        arguments: [sel],
      };
      actions.push(action);
    }
    return actions;
  }
}

export class BadcExplainContentProvider {
  constructor(vscode, wasmClient) {
    this.vscode = vscode;
    this.wasmClient = wasmClient;
    this.cache = new Map();
    this.onDidChangeEmitter = new vscode.EventEmitter();
    this.onDidChange = this.onDidChangeEmitter.event;
  }

  async explain(selector) {
    const clean = String(selector || "").trim();
    if (!clean) return "";
    const res = await this.wasmClient.run({
      mode: "run",
      target: "linux-x64",
      flags: `--explain ${clean}`,
      source: "",
      timeoutMs: 5000,
    });
    const text = (res.meta.stdout || res.stdout || res.meta.error || "").trim();
    const content = `# badc diagnostic: ${clean}\n\n\`\`\`text\n${text}\n\`\`\`\n`;
    const uri = this.vscode.Uri.parse(`${EXPLAIN_SCHEME}:${encodeURIComponent(clean)}.md`);
    this.cache.set(uri.toString(), content);
    this.onDidChangeEmitter.fire(uri);
    const doc = await this.vscode.workspace.openTextDocument(uri);
    await this.vscode.window.showTextDocument(doc, {
      viewColumn: this.vscode.ViewColumn.Beside,
      preserveFocus: true,
      preview: true,
    });
    return text;
  }

  provideTextDocumentContent(uri) {
    return this.cache.get(uri.toString()) || "";
  }

  dispose() {
    this.onDidChangeEmitter.dispose();
  }
}
